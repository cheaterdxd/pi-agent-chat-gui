use super::*;
use crate::workspace::tests::Temp;
use serde_json::json;

fn fixture(directory: &Path, name: &str, cwd: &Path, date: &str, title: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join(name);
    let header = json!({"type":"session","version":3,"id":name,"timestamp":date,"cwd":cwd});
    fs::write(&path, format!("\u{feff}{header}\r\n{}\r\n{{broken\r\n{}\r\n",
        json!({"type":"message","message":{"role":"user","content":[{"type":"text","text":"First prompt 😀"}]}}),
        json!({"type":"session_info","name":title}))).unwrap();
    path
}

#[test]
fn discovery_is_read_only_deduplicates_overlapping_roots_and_keeps_original_folder() {
    let temp = Temp::new();
    let sessions = temp.0.join("sessions");
    let older = fixture(
        &sessions,
        "older.jsonl",
        &temp.0,
        "2026-12-01T00:00:00Z",
        "Ghi chú 😀",
    );
    let newer = fixture(
        &sessions.join("encoded-cwd"),
        "newer.jsonl",
        &temp.0,
        "2026-12-03T00:00:00Z",
        "Newest",
    );
    fs::write(
        sessions.join("invalid.jsonl"),
        "{\"type\":\"session\",\"cwd\":\"relative\"}\n",
    )
    .unwrap();
    fs::write(sessions.join("not-a-session.txt"), "ignored").unwrap();
    let bytes = fs::read(&older).unwrap();
    let report = scan(
        &[sessions.clone(), sessions.join("encoded-cwd")],
        &[newer.to_string_lossy().into()],
        &AtomicBool::new(false),
    );
    assert_eq!(report.candidates.len(), 2);
    assert_eq!(report.skipped, 1);
    assert!(report.candidates[0].linked);
    assert_eq!(report.candidates[1].title, "Ghi chú 😀");
    assert_eq!(report.candidates[1].folder, temp.0.to_string_lossy());
    assert_eq!(fs::read(&older).unwrap(), bytes);
    assert!(!report.limited);
}

#[test]
fn bounded_metadata_handles_large_messages_and_latest_tail_name_without_transcript_retention() {
    let temp = Temp::new();
    let path = fixture(&temp.0, "large.jsonl", &temp.0, "2026-12-03", "Old name");
    let mut bytes = fs::read(&path).unwrap();
    bytes.extend_from_slice(format!("{}\n{}\n", json!({"type":"message","message":{"role":"assistant","content":"x".repeat(WINDOW * 4)}}), json!({"type":"session_info","name":"Tail name 😀"})).as_bytes());
    fs::write(&path, &bytes).unwrap();
    let mut budget = MAX_BYTES;
    let candidate = inspect(&path, &mut budget).unwrap();
    assert_eq!(candidate.title, "Tail name 😀");
    assert_eq!(MAX_BYTES - budget, WINDOW * 2);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn discovery_rejects_invalid_headers_and_future_versions_and_obeys_cancel_and_depth_limits() {
    let temp = Temp::new();
    for (name, value) in [
        (
            "future",
            json!({"type":"session","version":4,"id":"x","timestamp":"now","cwd":temp.0}),
        ),
        (
            "wrong",
            json!({"type":"message","version":3,"id":"x","timestamp":"now","cwd":temp.0}),
        ),
        (
            "relative",
            json!({"type":"session","id":"x","timestamp":"now","cwd":"relative"}),
        ),
        (
            "nul",
            json!({"type":"session","id":"x","timestamp":"now","cwd":format!("{}\0bad",temp.0.display())}),
        ),
    ] {
        fs::write(temp.0.join(format!("{name}.jsonl")), format!("{value}\n")).unwrap();
    }
    fs::write(
        temp.0.join("invalid-version.jsonl"),
        format!(
            "{}\n",
            json!({"type":"session","version":"future","id":"x","timestamp":"now","cwd":temp.0})
        ),
    )
    .unwrap();
    fixture(
        &temp.0.join("a/b/c"),
        "too-deep.jsonl",
        &temp.0,
        "now",
        "Deep",
    );
    let report = scan(std::slice::from_ref(&temp.0), &[], &AtomicBool::new(false));
    assert_eq!(report.skipped, 5);
    assert!(report.candidates.is_empty());
    assert!(report.limited);
    let cancelled = scan(std::slice::from_ref(&temp.0), &[], &AtomicBool::new(true));
    assert!(cancelled.candidates.is_empty());
    assert_eq!(cancelled.skipped, 0);
}

#[test]
fn discovery_caps_result_count_and_can_be_cancelled_without_joining_the_ui_thread() {
    let temp = Temp::new();
    for index in 0..=MAX_RESULTS {
        fixture(
            &temp.0,
            &format!("{index}.jsonl"),
            &temp.0,
            "2026-12-03",
            "Synthetic",
        );
    }
    let report = scan(std::slice::from_ref(&temp.0), &[], &AtomicBool::new(false));
    assert_eq!(report.candidates.len(), MAX_RESULTS);
    assert!(report.limited);
    let ctx = egui::Context::default();
    let job = Job::start(vec![], vec![], ctx).unwrap();
    let cancelled = job.cancel.clone();
    drop(job);
    assert!(cancelled.load(Ordering::Relaxed));
}

#[cfg(windows)]
#[test]
fn windows_path_keys_match_casing_separator_and_extended_unc_aliases() {
    assert_eq!(
        path_key(r"C:\Sessions\File.jsonl"),
        path_key("c:/sessions/file.jsonl")
    );
    assert_eq!(
        path_key(r"\\?\C:\Sessions\File.jsonl"),
        path_key("c:/sessions/file.jsonl")
    );
    assert_eq!(
        path_key(r"\\?\UNC\Server\Share\File.jsonl"),
        path_key(r"\\server\share\file.jsonl")
    );
}
