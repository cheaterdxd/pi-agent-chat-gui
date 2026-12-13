use super::*;

#[test]
fn a_dialog_delayed_in_transport_expires_from_receipt_without_a_response() {
    let mut live = Live::default();
    let received = Instant::now() - Duration::from_secs(2);
    live.push_dialog_at(
        json!({"id":"delayed", "method":"confirm", "timeout":1000}),
        received,
    )
    .unwrap();
    live.expire_dialogs();
    assert!(live.dialog.is_none());
    assert!(live.dialog_queue.is_empty());
    assert!(live.notice.contains("deadline passed"));
}

#[test]
fn input_retention_keeps_control_slots_and_preserves_rejected_drafts() {
    let mut app = super::tests::fake_app("hold");
    app.live.pending.clear();
    let prompt = |text: String| Pending::Prompt {
        wire_text: text.clone(),
        text,
        during_run: true,
        revision: 0,
        after_message: 0,
        image_ids: vec![],
    };
    for index in 0..56 {
        app.live.pending.insert(
            format!("synthetic-{index}"),
            prompt("unacknowledged".into()),
        );
    }
    app.live.phase = Phase::Busy;
    app.mode = SendMode::FollowUp;
    app.sessions[0].draft = "Rejected draft remains manual".into();
    app.submit_live();
    assert_eq!(app.sessions[0].draft, "Rejected draft remains manual");
    assert!(app.notice.contains("too much unacknowledged input"));
    app.stop_live();
    assert_eq!(app.live.phase, Phase::Stopping);
    assert!(
        app.live
            .pending
            .values()
            .any(|pending| matches!(pending, Pending::ClearStop))
    );
    app.live.pending.clear();
    app.live.phase = Phase::Busy;
    app.live.pending.insert(
        "full-retained-text".into(),
        prompt("x".repeat(8 * 1024 * 1024)),
    );
    app.submit_live();
    assert_eq!(app.sessions[0].draft, "Rejected draft remains manual");
    assert!(app.notice.contains("too much unacknowledged input"));
}

#[test]
fn identity_verification_rechecks_history_and_rejects_a_changed_file_without_committing_it() {
    let root =
        std::env::temp_dir().join(format!("pi-verify-history-{}", crate::workspace::new_id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("not-created.jsonl");
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.live.generation = 7;
    app.live.leases = Some(super::super::runtime::IdentityLeases::default());
    app.live
        .leases
        .as_ref()
        .unwrap()
        .reserve(7, &root, None)
        .unwrap();
    assert!(
        !app.live
            .check_reported_file(file.to_str().unwrap(), false)
            .unwrap()
    );
    // An empty state can be followed by get_messages before the worker completes.
    assert!(
        !app.live
            .check_reported_file(file.to_str().unwrap(), true)
            .unwrap()
    );
    for _ in 0..2 {
        let result = app
            .live
            .identity_check
            .as_ref()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .unwrap();
        app.reduce_viewed(|reducer| reducer.complete_identity(result));
    }
    assert_eq!(app.live.phase, Phase::Error);
    assert!(app.sessions[0].pi_file.is_none());
    assert!(!app.live.committed);
    app.live.leases.as_ref().unwrap().release(7);
    app.live.phase = Phase::Starting;
    app.live.validated_file = None;
    app.live
        .leases
        .as_ref()
        .unwrap()
        .reserve(8, &root, None)
        .unwrap();
    app.live.generation = 8;
    app.live
        .check_reported_file(file.to_str().unwrap(), false)
        .unwrap();
    assert!(
        app.live
            .check_reported_file(root.join("different.jsonl").to_str().unwrap(), false)
            .unwrap_err()
            .contains("changed its conversation file")
    );
    let result = app
        .live
        .identity_check
        .as_ref()
        .unwrap()
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    app.reduce_viewed(|reducer| reducer.complete_identity(result));
    app.live.leases.as_ref().unwrap().release(8);
    std::fs::remove_dir_all(root).unwrap();
}
