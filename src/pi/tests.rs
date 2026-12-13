use super::{MAX_JSONL_RECORD_BYTES, transport::read_records};
use serde_json::json;
use std::io::{self, Read};

struct Chunks {
    bytes: Vec<u8>,
    offset: usize,
    size: usize,
}
impl Read for Chunks {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        let count = self
            .size
            .min(output.len())
            .min(self.bytes.len() - self.offset);
        output[..count].copy_from_slice(&self.bytes[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}
pub(crate) fn fake_launch(case: &str) -> super::launcher::Launch {
    use std::path::PathBuf;
    let mut executable = super::launcher::locate(if cfg!(windows) { "node.exe" } else { "node" })
        .expect("Node is required for offline process fixtures");
    executable.prefix = vec![
        format!("{}/tests/fixtures/fake-pi.mjs", env!("CARGO_MANIFEST_DIR")),
        "--fixture-case".into(),
        case.into(),
    ];
    super::launcher::Launch {
        executable,
        cwd: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        session_file: None,
        read_only: true,
        skip_project_resources: true,
        session_dir: std::env::temp_dir().join("pi-gui-fixture-sessions"),
    }
}
fn wait_for(bridge: &mut super::Bridge, mut predicate: impl FnMut(&super::Event) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        for envelope in bridge.poll() {
            assert_eq!(envelope.generation, bridge.generation);
            if predicate(&envelope.event) {
                return;
            }
            if let super::Event::Fault(error) = envelope.event {
                panic!("{error}");
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Timed out waiting for fake PI"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
#[test]
fn managed_pi_cmd_uses_its_node_launcher() {
    let root = std::env::temp_dir().join(format!("pi-managed-test-{}", std::process::id()));
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(root.join("install")).unwrap();
    std::fs::write(root.join("install/current-version"), "1.10.0").unwrap();
    let shim = bin.join("pi.cmd");
    std::fs::write(&shim, "@echo fixture").unwrap();
    let launcher = bin.join("pi-launcher.js");
    std::fs::write(&launcher, "console.log('managed fixture')").unwrap();
    let exe = super::launcher::locate(shim.to_str().unwrap()).unwrap();
    assert_eq!(exe.prefix, vec![super::launcher::display_path(&launcher)]);
    let output = std::process::Command::new(exe.program)
        .args(exe.prefix)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "managed fixture"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn installed_npm_shim_handles_spaces_unicode_and_windows_canonical_paths() {
    let folder = std::env::temp_dir().join(format!("pi-gui-npm-đường dẫn-{}", std::process::id()));
    let package = folder.join("node_modules/@earendil-works/pi-coding-agent");
    std::fs::create_dir_all(package.join("dist")).unwrap();
    std::fs::write(
        folder.join("pi.cmd"),
        "@echo fixture shim must never be executed",
    )
    .unwrap();
    std::fs::write(
        package.join("package.json"),
        r#"{"bin":{"pi":"dist/fixture.mjs"}}"#,
    )
    .unwrap();
    std::fs::copy(
        format!("{}/tests/fixtures/fake-pi.mjs", env!("CARGO_MANIFEST_DIR")),
        package.join("dist/fixture.mjs"),
    )
    .unwrap();
    let executable = super::launcher::locate(&folder.join("pi.cmd").display().to_string()).unwrap();
    assert!(!executable.prefix[0].starts_with(r"\\?\"));
    let mut launch = fake_launch("normal");
    launch.executable = executable;
    let mut bridge = super::Bridge::start(44, move || Ok(launch), eframe::egui::Context::default());
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    let id = bridge.request(json!({"type":"get_state"})).unwrap();
    wait_for(
        &mut bridge,
        |event| matches!(event,super::Event::Record(v) if v["id"]==id && v["success"]==true),
    );
    bridge.disconnect();
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Exited { .. })
    });
    drop(bridge);
    std::fs::remove_dir_all(folder).unwrap();
}
#[test]
fn bridge_correlates_ids_and_retains_fast_completion() {
    let mut bridge = super::Bridge::start(
        41,
        || Ok(fake_launch("normal")),
        eframe::egui::Context::default(),
    );
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    let first = bridge.request(json!({"type":"get_state"})).unwrap();
    wait_for(
        &mut bridge,
        |event| matches!(event, super::Event::Record(v) if v["id"] == first && v["success"] == true),
    );
    let second = bridge
        .request(json!({"type":"prompt","message":"Đọc thử"}))
        .unwrap();
    let mut settled = false;
    wait_for(&mut bridge, |event| {
        if let super::Event::Record(value) = event {
            if value["type"] == "agent_settled" {
                settled = true;
            }
            if value["id"] == second {
                assert!(settled, "The fixture settles before acknowledging");
                return true;
            }
        }
        false
    });
    bridge.disconnect();
    wait_for(&mut bridge, |event| {
        matches!(
            event,
            super::Event::Exited {
                requested: true,
                ..
            }
        )
    });
}
#[test]
fn unexpected_exit_does_not_replay_prompt() {
    let mut bridge = super::Bridge::start(
        42,
        || Ok(fake_launch("crash")),
        eframe::egui::Context::default(),
    );
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    bridge
        .request(json!({"type":"prompt","message":"Crash once"}))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let mut fault = false;
    let mut exited = false;
    let mut diagnostics = false;
    while !exited {
        for envelope in bridge.poll() {
            match envelope.event {
                super::Event::Fault(_) => fault = true,
                super::Event::Diagnostic(text) => diagnostics = text.contains("Fixture diagnostic"),
                super::Event::Exited { code, requested } => {
                    assert_eq!(code, Some(7));
                    assert!(!requested);
                    exited = true;
                }
                super::Event::Record(value) => assert_ne!(value["type"], "agent_settled"),
                _ => {}
            }
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(fault && diagnostics);
}
#[cfg(windows)]
#[test]
fn closing_owned_windows_job_terminates_descendants() {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    let mut launch = fake_launch("descendant");
    let file = std::env::temp_dir().join(format!("pi-gui-child-{}.pid", std::process::id()));
    let _ = std::fs::remove_file(&file);
    launch
        .executable
        .prefix
        .extend(["--child-pid".into(), file.display().to_string()]);
    let mut bridge = super::Bridge::start(43, move || Ok(launch), eframe::egui::Context::default());
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    bridge.request(json!({"type":"get_state"})).unwrap();
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Record(_))
    });
    let pid = std::fs::read_to_string(&file)
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    assert!(!handle.is_null());
    bridge.disconnect();
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Exited { .. })
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let mut code = 0;
        assert_ne!(unsafe { GetExitCodeProcess(handle, &mut code) }, 0);
        if code != 259 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Owned descendant survived shutdown"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    unsafe {
        CloseHandle(handle);
    }
    let _ = std::fs::remove_file(file);
}

#[test]
fn jsonl_handles_crlf_split_utf8_and_unicode_separators() {
    let value =
        json!({"type":"message_update","text":"Tiếng Việt 😀\u{2028}line\u{2029}paragraph"});
    for size in 1..24 {
        let bytes = format!("{value}\r\n\n{value}\n").into_bytes();
        let mut values = Vec::new();
        read_records(
            Chunks {
                bytes,
                offset: 0,
                size,
            },
            |v| {
                values.push(v);
                true
            },
        )
        .unwrap();
        assert_eq!(values, vec![value.clone(), value.clone()]);
    }
}
#[test]
fn malformed_and_truncated_records_fail_closed() {
    assert!(read_records(&b"not json\n"[..], |_| true).is_err());
    assert!(read_records(&b"{\"type\":\"response\"}"[..], |_| true).is_err());
}
#[test]
fn oversize_record_has_a_hard_limit() {
    let bytes = vec![b'x'; MAX_JSONL_RECORD_BYTES + 1];
    assert!(
        read_records(bytes.as_slice(), |_| true)
            .unwrap_err()
            .contains("8 MiB")
    );
}

#[test]
fn outgoing_requests_use_the_full_record_limit_and_reject_oversize_without_disconnect() {
    let mut bridge = super::Bridge::start(
        47,
        || Ok(fake_launch("record-limits")),
        eframe::egui::Context::default(),
    );
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    let mut value = json!({"type":"prompt","id":"g47-1","message":""});
    let overhead = serde_json::to_vec(&value).unwrap().len() + 1;
    let text_bytes = MAX_JSONL_RECORD_BYTES - overhead;
    value["message"] = "x".repeat(text_bytes).into();
    let id = bridge.request(value).unwrap();
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Record(value)
            if value["id"] == id && value["success"] == true
                && value["data"]["recordBytes"] == MAX_JSONL_RECORD_BYTES
                && value["data"]["textBytes"] == text_bytes)
    });

    let error = bridge
        .request(json!({"type":"prompt","message":"x".repeat(text_bytes + 1)}))
        .unwrap_err();
    assert!(error.contains("8 MiB"));
    let id = bridge.request(json!({"type":"get_state"})).unwrap();
    wait_for(
        &mut bridge,
        |event| matches!(event, super::Event::Record(value) if value["id"] == id && value["success"] == true),
    );
}

#[test]
fn extension_responses_use_the_full_record_limit_and_reject_oversize_without_disconnect() {
    let mut bridge = super::Bridge::start(
        48,
        || Ok(fake_launch("record-limits")),
        eframe::egui::Context::default(),
    );
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Started { .. })
    });
    let mut value = json!({"type":"extension_ui_response","id":"large-dialog","text":""});
    let overhead = serde_json::to_vec(&value).unwrap().len() + 1;
    let text_bytes = MAX_JSONL_RECORD_BYTES - overhead;
    value["text"] = "x".repeat(text_bytes).into();
    bridge.reply(value).unwrap();
    wait_for(&mut bridge, |event| {
        matches!(event, super::Event::Record(value)
            if value["id"] == "large-dialog" && value["success"] == true
                && value["data"]["recordBytes"] == MAX_JSONL_RECORD_BYTES
                && value["data"]["textBytes"] == text_bytes)
    });

    let error = bridge
        .reply(json!({"type":"extension_ui_response","id":"large-dialog","text":"x".repeat(text_bytes + 1)}))
        .unwrap_err();
    assert!(error.contains("8 MiB"));
    let id = bridge.request(json!({"type":"get_state"})).unwrap();
    wait_for(
        &mut bridge,
        |event| matches!(event, super::Event::Record(value) if value["id"] == id && value["success"] == true),
    );
}

#[test]
fn jsonl_record_limit_counts_the_newline_and_accepts_the_exact_boundary() {
    for newline in ["\n", "\r\n"] {
        let mut value = json!({"type":"response","text":""});
        let overhead = serde_json::to_vec(&value).unwrap().len() + newline.len();
        value["text"] = "x".repeat(MAX_JSONL_RECORD_BYTES - overhead).into();
        let mut record = serde_json::to_vec(&value).unwrap();
        record.extend_from_slice(newline.as_bytes());
        assert_eq!(record.len(), MAX_JSONL_RECORD_BYTES);
        let mut received = 0;
        read_records(record.as_slice(), |actual| {
            assert!(actual == value);
            received += 1;
            true
        })
        .unwrap();
        assert_eq!(received, 1);

        record.insert(record.len() - newline.len() - 2, b'x');
        assert_eq!(record.len(), MAX_JSONL_RECORD_BYTES + 1);
        assert!(
            read_records(record.as_slice(), |_| panic!(
                "oversize record reached consumer"
            ))
            .unwrap_err()
            .contains("8 MiB")
        );
    }
}

#[test]
fn outgoing_extension_responses_obey_the_jsonl_record_limit() {
    let bridge = super::Bridge::start(
        99,
        || Err("synthetic launch; no process".into()),
        eframe::egui::Context::default(),
    );
    let value = serde_json::json!({
        "type": "extension_ui_response",
        "text": "x".repeat(MAX_JSONL_RECORD_BYTES)
    });
    assert!(bridge.reply(value).unwrap_err().contains("8 MiB"));
}
