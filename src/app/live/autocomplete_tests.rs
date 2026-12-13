use super::{
    tests::{fake_app, pump},
    *,
};

#[test]
fn refresh_stays_with_background_owner_after_navigation() {
    let mut app = fake_app("extension-text");
    let owner = app.sessions[0].id.clone();
    app.live.read_only = false;
    app.retry_live_commands();
    assert!(!app.live.commands_loaded);
    app.new_session();
    assert_eq!(app.active, 1);
    app.sessions[1].draft = "foreground".into();
    pump(&mut app, |app| {
        app.runtime_for(&owner).unwrap().commands_loaded
    });
    assert!(app.live.commands.is_empty());
    assert!(app.live.extension_text.statuses.is_empty());
    assert!(app.live.extension_text.widgets.is_empty());
    assert_eq!(app.sessions[1].draft, "foreground");
    app.select_session(0);
    assert_eq!(app.live.commands.len(), 3);
    assert_eq!(app.live.extension_text.statuses["index"], "Ready to search");
    app.disconnect_live();
}

#[test]
fn extension_updates_preserve_input_and_clear_on_disconnect() {
    let mut app = fake_app("extension-text");
    app.sessions[0].draft = "unchanged".into();
    app.live.read_only = true;
    app.consume_live(json!({"type":"extension_ui_request","method":"setStatus","statusKey":"ignored","statusText":"hidden"}));
    assert!(app.live.extension_text.statuses.is_empty());
    app.live.read_only = false;
    app.retry_live_commands();
    pump(&mut app, |app| app.live.commands_loaded);
    assert_eq!(app.live.extension_text.statuses["index"], "Ready to search");
    assert_eq!(
        app.live.extension_text.widgets["review"],
        "Review pending\nTwo items"
    );
    assert_eq!(app.live.commands[0].scope, "Project");
    assert_eq!(app.sessions[0].draft, "unchanged");
    assert!(!app.live.has_pending_dialog());
    app.disconnect_live();
    assert!(app.live.extension_text.statuses.is_empty());
    assert!(app.live.extension_text.widgets.is_empty());
}

#[test]
fn optional_catalog_failure_malformed_and_late_responses_preserve_ready_draft() {
    for case in [
        "normal",
        "commands-empty",
        "commands-error",
        "commands-malformed",
        "commands-timeout",
    ] {
        let mut app = fake_app(case);
        app.live.read_only = false;
        app.sessions[0].draft = "Manual /command stays intact".into();
        app.retry_live_commands();
        let id = app
            .live
            .pending
            .iter()
            .find_map(|(id, pending)| matches!(pending, Pending::Commands).then_some(id.clone()))
            .unwrap();
        assert!(
            app.live.ready(),
            "optional discovery must not block sending"
        );
        pump(&mut app, |app| app.live.commands_loaded);
        assert!(app.live.ready());
        assert_eq!(app.sessions[0].draft, "Manual /command stays intact");
        if case == "normal" {
            assert_eq!(app.live.commands.len(), 3);
            assert!(app.live.commands_error.is_none());
        } else if case == "commands-empty" {
            assert!(app.live.commands.is_empty());
            assert!(app.live.commands_error.is_none());
        } else {
            assert!(app.live.commands_error.is_some());
            assert!(app.live.commands.is_empty());
        }
        app.consume_live(
            json!({"type":"response","id":id,"success":true,"data":{"commands":[{"name":"late"}]}}),
        );
        assert!(
            !app.live
                .commands
                .iter()
                .any(|command| command.name == "late")
        );
        app.disconnect_live();
        assert!(app.live.commands.is_empty());
    }
}

fn prepare_files(app: &mut HarnessApp) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while app
        .attachment_send
        .as_ref()
        .is_some_and(|pending| pending.prepared.is_none())
    {
        app.poll_attachment_send();
        assert!(Instant::now() < deadline, "{}", app.notice);
        std::thread::sleep(Duration::from_millis(2));
    }
}

struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("pi-gui-attachment-{}", crate::workspace::new_id()));
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join("note.txt"),
            "Synthetic UTF-8 context: tiếng Việt & <data>",
        )
        .unwrap();
        Self(path)
    }
    fn bind(&self, app: &mut HarnessApp) {
        app.sessions[0].folder = self.0.to_string_lossy().into_owned();
        // A moved session uses its own cwd, not its current project's folder.
        app.projects[0].folder = "Z:/not-the-session-cwd".into();
        app.sessions[0].draft = "Review @[\"note.txt\"]".into();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn attachment_wire_contains_context_but_queue_recovery_keeps_only_references() {
    let fixture = Fixture::new();
    let mut app = fake_app("hold");
    app.sessions[0].draft = "Start synthetic run".into();
    app.submit_live();
    pump(&mut app, |app| app.live.pending.is_empty());
    fixture.bind(&mut app);
    app.mode = SendMode::FollowUp;
    let original = app.sessions[0].draft.clone();
    app.submit_live();
    assert_eq!(app.sessions[0].draft, original);
    prepare_files(&mut app);
    app.finish_attachment_send();
    pump(&mut app, |app| {
        app.sessions[0].queue.len() == 1 && app.live.pending.is_empty()
    });
    let wire = &app.sessions[0].queue[0].text;
    assert!(wire.contains("tiếng Việt &amp; &lt;data&gt;"));
    assert!(wire.contains("<attached_file path=\"note.txt\">"));
    app.clear_live_queue();
    pump(&mut app, |app| app.sessions[0].recovered.len() == 1);
    assert_eq!(app.sessions[0].recovered, [original]);
    assert!(!app.sessions[0].recovered[0].contains("Synthetic UTF-8"));
}

#[test]
fn file_context_larger_than_one_mib_reaches_pi_without_closing_the_connection() {
    let fixture = Fixture::new();
    let contents = "x".repeat(crate::file_search::MAX_FILE_BYTES);
    std::fs::write(fixture.0.join("note.txt"), &contents).unwrap();
    let mut app = fake_app("hold");
    app.sessions[0].draft = "Start synthetic run".into();
    app.submit_live();
    pump(&mut app, |app| app.live.pending.is_empty());
    fixture.bind(&mut app);
    app.mode = SendMode::FollowUp;
    app.submit_live();
    prepare_files(&mut app);
    app.finish_attachment_send();
    pump(&mut app, |app| {
        app.sessions[0].queue.len() == 1 && app.live.pending.is_empty()
    });
    let wire = &app.sessions[0].queue[0].text;
    assert!(wire.len() > 1024 * 1024);
    assert!(wire.contains(&contents));
    assert!(app.sessions[0].draft.is_empty());
    assert!(app.live.run_started.is_some());
}

#[test]
fn attachment_preparation_rejects_draft_cwd_generation_run_and_mode_changes() {
    for change in 0..5 {
        let fixture = Fixture::new();
        let mut app = fake_app("normal");
        fixture.bind(&mut app);
        app.submit_live();
        prepare_files(&mut app);
        match change {
            0 => app.sessions[0].draft.push_str(" changed"),
            1 => app.sessions[0].folder.push_str("-changed"),
            2 => app.live.generation += 1,
            3 => app.live.run_revision += 1,
            _ => app.mode = SendMode::FollowUp,
        }
        let draft = app.sessions[0].draft.clone();
        app.finish_attachment_send();
        assert_eq!(app.sessions[0].draft, draft);
        assert!(app.attachment_send.is_none());
        assert!(app.live.pending.is_empty());
        assert!(app.sessions[0].messages.is_empty());
    }
}

#[test]
fn failed_attachment_preserves_draft_and_manual_retry_reads_current_file() {
    let fixture = Fixture::new();
    let mut app = fake_app("normal");
    fixture.bind(&mut app);
    std::fs::remove_file(fixture.0.join("note.txt")).unwrap();
    app.submit_live();
    prepare_files(&mut app);
    assert!(app.attachment_send.is_none());
    assert_eq!(app.sessions[0].draft, "Review @[\"note.txt\"]");
    std::fs::write(fixture.0.join("note.txt"), "updated synthetic contents").unwrap();
    app.submit_live();
    prepare_files(&mut app);
    app.finish_attachment_send();
    pump(&mut app, |app| {
        app.live.ready() && app.sessions[0].messages.len() == 2
    });
    assert!(
        app.sessions[0].messages[0]
            .text
            .contains("updated synthetic contents")
    );
    assert!(app.sessions[0].recovered.is_empty());
}

#[test]
fn automatic_title_and_returned_editor_text_do_not_copy_attachment_contents() {
    let fixture = Fixture::new();
    let mut app = fake_app("normal");
    fixture.bind(&mut app);
    app.sessions[0].draft = "@[\"note.txt\"]".into();
    app.submit_live();
    prepare_files(&mut app);
    app.finish_attachment_send();
    pump(&mut app, |app| {
        app.live.ready() && app.sessions[0].messages.len() == 2
    });
    assert_eq!(app.sessions[0].title, "@[\"note.txt\"]");
    let wire = app.sessions[0].messages[0].text.clone();
    app.consume_live(
        json!({"type":"extension_ui_request", "method":"set_editor_text", "text":wire}),
    );
    assert_eq!(app.sessions[0].draft, "@[\"note.txt\"]");
}

#[test]
fn busy_extension_command_is_not_silently_routed_into_a_queue_lane() {
    let mut app = fake_app("hold");
    app.live.commands =
        pi::commands::parse_catalog(&json!({"commands":[{"name":"action","source":"extension"}]}))
            .unwrap();
    app.live.phase = Phase::Busy;
    app.mode = SendMode::FollowUp;
    app.sessions[0].draft = "/action argument".into();
    app.submit_live();
    assert!(app.live.pending.is_empty());
    assert_eq!(app.sessions[0].draft, "/action argument");
    assert!(app.notice.contains("Extension commands require"));
}
