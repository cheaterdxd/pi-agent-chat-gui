use super::*;

#[test]
fn replaced_deleted_and_uncreated_conversation_files_never_validate_as_existing_history() {
    let root = std::env::temp_dir().join(format!("pi-identity-{}", crate::workspace::new_id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("conversation.jsonl");
    let leases = IdentityLeases::default();
    assert!(
        leases
            .reserve(1, &root, Some(file.to_str().unwrap()))
            .is_err()
    );
    assert!(leases.0.lock().unwrap().is_empty());
    leases.reserve(1, &root, None).unwrap();
    assert!(
        leases
            .reported_file(1, file.to_str().unwrap(), true)
            .is_err()
    );
    leases
        .reported_file(1, file.to_str().unwrap(), false)
        .unwrap();
    std::fs::write(&file, "synthetic original").unwrap();
    leases
        .reported_file(1, file.to_str().unwrap(), true)
        .unwrap();
    let alias = root.join("alias.jsonl");
    std::fs::hard_link(&file, &alias).unwrap();
    leases
        .reported_file(1, alias.to_str().unwrap(), true)
        .unwrap();
    std::fs::remove_file(&alias).unwrap();
    assert!(
        leases
            .reported_file(1, alias.to_str().unwrap(), false)
            .is_err()
    );
    // Hold the previous object at a second path so an allocator cannot reuse its ID.
    std::fs::rename(&file, root.join("original-held.jsonl")).unwrap();
    std::fs::write(&file, "synthetic replacement").unwrap();
    assert!(
        leases
            .reported_file(1, file.to_str().unwrap(), true)
            .is_err()
    );
    leases.release(1);
    leases
        .reserve(2, &root, Some(file.to_str().unwrap()))
        .unwrap();
    leases.release(2);
    assert!(leases.0.lock().unwrap().is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn launch_error_releases_its_identity_reservation_only_after_the_worker_drains() {
    let root = std::env::temp_dir().join(format!("pi-launch-error-{}", crate::workspace::new_id()));
    std::fs::create_dir_all(&root).unwrap();
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.sessions[0].folder = root.display().to_string();
    app.pi_path = root.join("missing-pi.exe").display().to_string();
    app.sessions[0].draft = "Preserve failed launch input".into();
    app.connect_live(&ctx);
    super::tests::pump(&mut app, |app| {
        app.live.phase == live::Phase::Error && !app.live.connected()
    });
    assert!(app.runtimes.leases.0.lock().unwrap().is_empty());
    assert_eq!(app.owned_runtime_count(), 0);
    assert_eq!(app.sessions[0].draft, "Preserve failed launch input");
    assert!(app.sessions[0].pi_file.is_none());
    std::fs::remove_dir_all(root).unwrap();
}
