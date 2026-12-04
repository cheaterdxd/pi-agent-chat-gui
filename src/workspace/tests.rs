use super::*;

#[test]
fn legacy_versions_migrate_all_or_nothing_and_current_schema_requires_explicit_metadata() {
    let temp = Temp::new();
    let expected = sample(&temp.0);
    let mut legacy = serde_json::to_value(&expected).unwrap();
    legacy["version"] = 1.into();
    let session = legacy["sessions"][0].as_object_mut().unwrap();
    session.remove("pinned");
    session.remove("archived");
    session.remove("title_locked");
    let original = serde_json::to_vec(&legacy).unwrap();
    assert_eq!(Snapshot::decode(&original).unwrap(), expected);
    assert_eq!(legacy["version"], 1); // Source bytes/value are never rewritten during decode.
    legacy["sessions"][0]["pinned"] = true.into();
    assert!(Snapshot::decode(&serde_json::to_vec(&legacy).unwrap()).is_err());
    let mut current = serde_json::to_value(&expected).unwrap();
    current["sessions"][0]
        .as_object_mut()
        .unwrap()
        .remove("archived");
    assert!(Snapshot::decode(&serde_json::to_vec(&current).unwrap()).is_err());
    current["version"] = (VERSION + 1).into();
    assert!(matches!(
        Snapshot::decode(&serde_json::to_vec(&current).unwrap()),
        Err(DecodeError::Unsupported(_))
    ));
}
#[test]
fn version_two_migration_preserves_original_bytes_and_strict_title_metadata() {
    let temp = Temp::new();
    let mut expected = sample(&temp.0);
    let mut legacy = serde_json::to_value(&expected).unwrap();
    legacy["version"] = 2.into();
    legacy["sessions"][0]
        .as_object_mut()
        .unwrap()
        .remove("title_locked");
    let original = serde_json::to_vec(&legacy).unwrap();
    fs::write(temp.0.join("workspace.json"), &original).unwrap();
    let (mut files, loaded) = Files::open(&temp.0).unwrap();
    assert_eq!(loaded.snapshot, Some(expected.clone()));
    assert_eq!(fs::read(temp.0.join("workspace.json")).unwrap(), original);
    expected.revision += 1;
    files.commit(&expected).unwrap();
    assert_eq!(
        fs::read(temp.0.join("workspace.json.bak")).unwrap(),
        original
    );
    assert_eq!(read(&temp.0, "workspace.json"), expected);
    legacy["sessions"][0]["title_locked"] = true.into();
    assert!(Snapshot::decode(&serde_json::to_vec(&legacy).unwrap()).is_err());
    let mut current = serde_json::to_value(&expected).unwrap();
    current["sessions"][0]
        .as_object_mut()
        .unwrap()
        .remove("title_locked");
    assert!(Snapshot::decode(&serde_json::to_vec(&current).unwrap()).is_err());
    legacy["sessions"][0]
        .as_object_mut()
        .unwrap()
        .remove("title_locked");
    legacy["sessions"][0]["title"] = "New session".into();
    assert!(
        !Snapshot::decode(&serde_json::to_vec(&legacy).unwrap())
            .unwrap()
            .sessions[0]
            .title_locked
    );
    legacy["sessions"][0]["pi_file"] = temp
        .0
        .join("saved.jsonl")
        .to_string_lossy()
        .into_owned()
        .into();
    assert!(
        Snapshot::decode(&serde_json::to_vec(&legacy).unwrap())
            .unwrap()
            .sessions[0]
            .title_locked
    );
    legacy["sessions"][0]
        .as_object_mut()
        .unwrap()
        .remove("archived");
    assert!(Snapshot::decode(&serde_json::to_vec(&legacy).unwrap()).is_err());
}
use std::{
    fs, io,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use storage::{Event, Files, Worker};

pub(crate) struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!("pi-gui-workspace-{}", new_id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while fs::remove_dir_all(&self.0).is_err() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
}
pub(crate) fn sample(directory: &Path) -> Snapshot {
    let folder = directory.to_string_lossy().into_owned();
    Snapshot {
        version: VERSION,
        revision: 1,
        projects: vec![Project {
            id: "project-a".into(),
            name: "Dự án tiếng Việt".into(),
            folder: folder.clone(),
            default_profile: "Development".into(),
            last_session: "session-a".into(),
        }],
        sessions: vec![Session {
            id: "session-a".into(),
            project: "project-a".into(),
            title: "Bản nháp riêng".into(),
            title_locked: true,
            folder,
            profile: "Development".into(),
            pi_file: None,
            draft: "Giữ nguyên bản nháp\nChưa gửi tới PI".into(),
            recovered: vec!["Tự khôi phục bằng tay".into()],
            pinned: false,
            archived: false,
        }],
        active_session: "session-a".into(),
        settings: Settings {
            dark: true,
            sidebar_open: false,
            pi_path: "auto".into(),
            read_only: true,
            skip_project: true,
        },
    }
}
pub(crate) fn wait_unlocked(directory: &Path) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if Files::open(directory).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
}
pub(crate) fn wait_event(worker: &Worker, test: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        for event in worker.poll() {
            if test(&event) {
                return event;
            }
        }
        assert!(
            Instant::now() < deadline,
            "storage worker deadline exceeded"
        );
        thread::sleep(Duration::from_millis(5));
    }
}
fn read(directory: &Path, name: &str) -> Snapshot {
    Snapshot::decode(&fs::read(directory.join(name)).unwrap()).unwrap()
}

#[test]
fn schema_roundtrip_rejects_duplicate_ids_broken_references_and_extra_pi_state() {
    let temp = Temp::new();
    let good = sample(&temp.0);
    assert_eq!(
        Snapshot::decode(&serde_json::to_vec(&good).unwrap()).unwrap(),
        good
    );
    let mut bad = good.clone();
    bad.sessions[0].id = bad.projects[0].id.clone();
    assert!(bad.validate().is_err());
    let mut bad = good.clone();
    bad.projects[0].last_session = "missing".into();
    assert!(bad.validate().is_err());
    let mut bad = good.clone();
    bad.sessions[0].project = "missing".into();
    assert!(bad.validate().is_err());
    let mut bad = good.clone();
    bad.active_session = "missing".into();
    assert!(bad.validate().is_err());
    let mut bad = good.clone();
    bad.sessions[0].draft = "x".repeat(MAX_TEXT_BYTES + 1);
    assert!(bad.validate().is_err());
    let mut bad = serde_json::to_value(good).unwrap();
    bad["queue"] = serde_json::json!(["never replay"]);
    assert!(Snapshot::decode(&serde_json::to_vec(&bad).unwrap()).is_err());
}

#[test]
fn atomic_commit_keeps_previous_good_backup_and_does_not_touch_pi_files() {
    let temp = Temp::new();
    let mut snap = sample(&temp.0);
    let pi = temp.0.join("pi-session.jsonl");
    let config = temp.0.join("auth.json");
    fs::write(&pi, b"PI conversation sentinel").unwrap();
    fs::write(&config, b"credential sentinel").unwrap();
    snap.sessions[0].pi_file = Some(pi.to_string_lossy().into_owned());
    let (mut files, loaded) = Files::open(&temp.0).unwrap();
    assert!(loaded.snapshot.is_none());
    files.commit(&snap).unwrap();
    let old = snap.clone();
    snap.revision = 2;
    snap.sessions[0].draft = "Mới hơn — không tự gửi".into();
    files.commit(&snap).unwrap();
    assert_eq!(read(&temp.0, "workspace.json"), snap);
    assert_eq!(read(&temp.0, "workspace.json.bak"), old);
    assert_eq!(fs::read(pi).unwrap(), b"PI conversation sentinel");
    assert_eq!(fs::read(config).unwrap(), b"credential sentinel");
    assert!(!temp.0.join("workspace.json.tmp").exists());
}

#[test]
fn corrupt_primary_recovers_backup_and_preserves_corrupt_bytes() {
    let temp = Temp::new();
    let snap = sample(&temp.0);
    fs::write(temp.0.join("workspace.json"), b"{partial write").unwrap();
    fs::write(
        temp.0.join("workspace.json.bak"),
        serde_json::to_vec(&snap).unwrap(),
    )
    .unwrap();
    let (mut files, loaded) = Files::open(&temp.0).unwrap();
    assert_eq!(loaded.snapshot, Some(snap.clone()));
    assert!(loaded.warning.is_some());
    let preserved: Vec<_> = fs::read_dir(&temp.0)
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("workspace.corrupt-")
        })
        .collect();
    assert_eq!(preserved.len(), 1);
    assert_eq!(fs::read(preserved[0].path()).unwrap(), b"{partial write");
    assert_eq!(read(&temp.0, "workspace.json"), snap);
    let mut fresh = snap;
    fresh.revision = 2;
    files.commit(&fresh).unwrap();
    assert_eq!(read(&temp.0, "workspace.json.bak").revision, 1);
}

#[test]
fn future_schema_and_unrecoverable_corruption_are_never_overwritten() {
    let temp = Temp::new();
    let snap = sample(&temp.0);
    fs::write(
        temp.0.join("workspace.json.bak"),
        serde_json::to_vec(&snap).unwrap(),
    )
    .unwrap();
    let future = br#"{"version":999,"future":"do not downgrade"}"#;
    fs::write(temp.0.join("workspace.json"), future).unwrap();
    assert!(Files::open(&temp.0).is_err());
    assert_eq!(fs::read(temp.0.join("workspace.json")).unwrap(), future);
    fs::write(temp.0.join("workspace.json"), b"broken primary").unwrap();
    fs::write(temp.0.join("workspace.json.bak"), b"broken backup").unwrap();
    assert!(Files::open(&temp.0).is_err());
    assert_eq!(
        fs::read(temp.0.join("workspace.json")).unwrap(),
        b"broken primary"
    );
    assert_eq!(
        fs::read(temp.0.join("workspace.json.bak")).unwrap(),
        b"broken backup"
    );
}

#[test]
fn failed_write_and_external_change_preserve_the_last_committed_snapshot() {
    let temp = Temp::new();
    let mut snap = sample(&temp.0);
    let (mut files, _) = Files::open(&temp.0).unwrap();
    files.commit(&snap).unwrap();
    fs::create_dir(temp.0.join("workspace.json.tmp")).unwrap();
    snap.revision = 2;
    snap.sessions[0].draft = "new draft".into();
    assert!(files.commit(&snap).is_err());
    assert_eq!(read(&temp.0, "workspace.json").revision, 1);
    fs::remove_dir(temp.0.join("workspace.json.tmp")).unwrap();
    files.commit(&snap).unwrap();
    let mut external = snap.clone();
    external.revision = 42;
    external.sessions[0].draft = "external edit".into();
    fs::write(
        temp.0.join("workspace.json"),
        serde_json::to_vec(&external).unwrap(),
    )
    .unwrap();
    snap.revision = 3;
    assert!(files.commit(&snap).is_err());
    assert_eq!(read(&temp.0, "workspace.json"), external);
}

#[test]
fn exclusive_file_lock_rejects_another_owner_and_releases_on_drop() {
    let temp = Temp::new();
    let (files, _) = Files::open(&temp.0).unwrap();
    assert!(Files::open(&temp.0).is_err());
    drop(files);
    assert!(Files::open(&temp.0).is_ok());
}

#[test]
fn bounded_worker_coalesces_pending_writes_and_rejects_an_older_revision() {
    let temp = Temp::new();
    let (entered, wait_entered) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let worker = Worker::start_with(temp.0.clone(), eframe::egui::Context::default(), move |s| {
        if s.revision == 1 {
            entered.send(()).unwrap();
            gate.recv_timeout(Duration::from_secs(5))
                .map_err(io::Error::other)?;
        }
        Ok(())
    })
    .unwrap();
    assert!(matches!(
        wait_event(&worker, |e| matches!(e, Event::Loaded(_))),
        Event::Loaded(Ok(_))
    ));
    let mut snap = sample(&temp.0);
    worker.submit(snap.clone());
    wait_entered.recv_timeout(Duration::from_secs(5)).unwrap();
    snap.revision = 3;
    snap.sessions[0].draft = "newest".into();
    worker.submit(snap.clone());
    let mut stale = snap.clone();
    stale.revision = 2;
    stale.sessions[0].draft = "stale".into();
    worker.submit(stale);
    release.send(()).unwrap();
    wait_event(&worker, |e| matches!(e, Event::Saved(3)));
    assert_eq!(read(&temp.0, "workspace.json"), snap);
    assert_eq!(read(&temp.0, "workspace.json.bak").revision, 1);
}

#[test]
fn worker_reports_disk_failure_and_accepts_a_newer_retry() {
    let temp = Temp::new();
    let worker = Worker::start_with(temp.0.clone(), eframe::egui::Context::default(), |s| {
        if s.revision == 1 {
            Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "simulated disk full",
            ))
        } else {
            Ok(())
        }
    })
    .unwrap();
    wait_event(&worker, |e| matches!(e, Event::Loaded(_)));
    let mut snap = sample(&temp.0);
    worker.submit(snap.clone());
    assert!(matches!(
        wait_event(&worker, |e| matches!(e, Event::Failed { .. })),
        Event::Failed { revision: 1, .. }
    ));
    assert!(!temp.0.join("workspace.json").exists());
    snap.revision = 2;
    worker.submit(snap.clone());
    wait_event(&worker, |e| matches!(e, Event::Saved(2)));
    assert_eq!(read(&temp.0, "workspace.json"), snap);
}

#[test]
fn readers_observe_complete_snapshots_while_windows_replaces_the_file() {
    let temp = Temp::new();
    let (mut files, _) = Files::open(&temp.0).unwrap();
    let mut snap = sample(&temp.0);
    files.commit(&snap).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let reader_stop = Arc::clone(&stop);
    let directory = temp.0.clone();
    let reader = thread::spawn(move || {
        let mut observed = 0;
        while !reader_stop.load(Ordering::Relaxed) {
            let bytes = fs::read(directory.join("workspace.json")).unwrap();
            let snap = Snapshot::decode(&bytes).unwrap();
            assert!(
                snap.sessions[0].draft.starts_with("Giữ nguyên")
                    || snap.sessions[0].draft.starts_with("revision ")
            );
            observed += 1;
        }
        observed
    });
    let result = (|| -> io::Result<()> {
        for revision in 2..18 {
            snap.revision = revision;
            snap.sessions[0].draft =
                format!("revision {revision}: {}", "Tiếng Việt\n".repeat(4096));
            files.commit(&snap)?;
        }
        Ok(())
    })();
    stop.store(true, Ordering::Relaxed);
    assert!(reader.join().unwrap() > 0);
    let current = read(&temp.0, "workspace.json"); // Still a valid save even if replacement failed.
    result.unwrap();
    assert_eq!(current, snap);
}

#[cfg(windows)]
#[test]
fn windows_sharing_denial_keeps_the_primary_and_retry_succeeds_after_unlock() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Temp::new();
    let (mut files, _) = Files::open(&temp.0).unwrap();
    let mut snap = sample(&temp.0);
    files.commit(&snap).unwrap();
    // A real Windows handle that denies FILE_SHARE_DELETE blocks replacement.
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(temp.0.join("workspace.json"))
        .unwrap();
    snap.revision = 2;
    snap.sessions[0].draft = "retry after access denial".into();
    assert!(files.commit(&snap).is_err());
    assert_eq!(read(&temp.0, "workspace.json").revision, 1);
    assert!(!temp.0.join("workspace.json.tmp").exists());
    drop(reader);
    files.commit(&snap).unwrap();
    assert_eq!(read(&temp.0, "workspace.json"), snap);
}

#[test]
fn missing_schema_metadata_recovers_backup_while_bad_paths_and_nuls_are_rejected() {
    let temp = Temp::new();
    let good = sample(&temp.0);
    fs::write(temp.0.join("workspace.json"), b"{}").unwrap();
    fs::write(
        temp.0.join("workspace.json.bak"),
        serde_json::to_vec(&good).unwrap(),
    )
    .unwrap();
    let (_files, loaded) = Files::open(&temp.0).unwrap();
    assert_eq!(loaded.snapshot, Some(good.clone()));
    let mut bad = good.clone();
    bad.sessions[0].folder = "relative/path".into();
    assert!(bad.validate().is_err());
    let mut bad = good.clone();
    bad.sessions[0].pi_file = Some("relative.jsonl".into());
    assert!(bad.validate().is_err());
    let mut bad = good;
    bad.sessions[0].draft = "embedded\0NUL".into();
    assert!(bad.validate().is_err());
}

#[test]
fn crash_probe() {
    let Some(directory) = std::env::var_os("PI_GUI_WORKSPACE_CRASH_TEST") else {
        return;
    };
    let directory = PathBuf::from(directory);
    let (mut files, _) = Files::open(&directory).unwrap();
    let mut snap = sample(&directory);
    files.commit(&snap).unwrap();
    if std::env::var("PI_GUI_WORKSPACE_CRASH_STAGE").unwrap() == "partial" {
        fs::write(
            directory.join("workspace.json.tmp"),
            b"{uncommitted partial",
        )
        .unwrap();
    } else {
        snap.revision = 2;
        snap.sessions[0].draft = "committed before crash".into();
        files.commit(&snap).unwrap();
    }
    // Deliberately bypass Drop: tests OS lock cleanup and reopening real files.
    std::process::exit(0);
}
#[test]
fn restart_after_process_crash_uses_last_complete_save_and_releases_lock() {
    for stage in ["partial", "committed"] {
        let temp = Temp::new();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "workspace::tests::crash_probe", "--nocapture"])
            .env("PI_GUI_WORKSPACE_CRASH_TEST", &temp.0)
            .env("PI_GUI_WORKSPACE_CRASH_STAGE", stage)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("crash probe deadline exceeded");
            }
            thread::sleep(Duration::from_millis(10));
        }
        let (mut files, loaded) = Files::open(&temp.0).unwrap();
        let mut snap = loaded.snapshot.unwrap();
        assert_eq!(snap.revision, if stage == "partial" { 1 } else { 2 });
        snap.revision += 1;
        files.commit(&snap).unwrap();
        assert_eq!(read(&temp.0, "workspace.json"), snap);
    }
}

#[test]
fn missing_primary_recovers_backup_and_oversized_input_is_bounded() {
    let temp = Temp::new();
    let snap = sample(&temp.0);
    fs::write(
        temp.0.join("workspace.json.bak"),
        serde_json::to_vec(&snap).unwrap(),
    )
    .unwrap();
    let (files, loaded) = Files::open(&temp.0).unwrap();
    assert_eq!(loaded.snapshot, Some(snap));
    assert!(loaded.warning.is_some());
    drop(files);
    fs::write(
        temp.0.join("workspace.json"),
        vec![b' '; MAX_FILE_BYTES + 1],
    )
    .unwrap();
    assert!(Files::open(&temp.0).is_err());
    assert_eq!(
        fs::metadata(temp.0.join("workspace.json")).unwrap().len(),
        (MAX_FILE_BYTES + 1) as u64
    );
}

#[test]
fn explicit_data_directory_is_absolute_and_does_not_modify_the_environment() {
    let temp = Temp::new();
    let args = vec![
        "app".into(),
        "--gui-data-dir".into(),
        temp.0.to_string_lossy().into_owned(),
    ];
    assert_eq!(data_directory(&args).unwrap(), temp.0);
    assert!(data_directory(&["--gui-data-dir".into()]).is_err());
    assert!(data_directory(&["--gui-data-dir".into(), "relative".into()]).is_err());
    assert!(data_directory(&[args.clone(), args].concat()).is_err());
}
