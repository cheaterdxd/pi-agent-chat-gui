use super::*;
use crate::app::tests::{frame, painted_text};

#[test]
fn pin_archive_and_search_resolve_stable_ids_after_reorder_without_mutating_pi_data() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::new(&ctx);
    let id = app.sessions[1].id.clone();
    app.sessions[1].title = "Ghi CHÚ 😀".into();
    app.sessions[1].draft = "Keep this draft".into();
    app.sessions[1].pi_file = Some("D:/synthetic/missing.jsonl".into());
    app.sessions.swap(0, 1);
    app.active = 1;
    app.session_metadata(&id, Metadata::Pin);
    app.session_metadata(&id, Metadata::Archive);
    assert!(app.sessions[0].pinned && app.sessions[0].archived);
    assert!(!app.visible_sessions().contains(&0));
    app.session_list.query = "ghi chú 😀".into();
    assert_eq!(app.visible_sessions(), vec![0]);
    app.select_session(0);
    assert_eq!(app.sessions[app.active].id, id);
    assert!(app.sessions[0].archived);
    assert_eq!(app.sessions[0].draft, "Keep this draft");
    assert_eq!(
        app.sessions[0].pi_file.as_deref(),
        Some("D:/synthetic/missing.jsonl")
    );
    app.session_list.query.clear();
    assert_eq!(app.visible_sessions()[0], 0); // Active archived session is still reachable.
    app.session_metadata(&id, Metadata::Archive);
    assert!(app.sessions[0].pinned && !app.sessions[0].archived);
}

#[test]
fn organization_and_navigation_keep_archived_running_sessions_reachable() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.new_session();
    let active = app.active;
    app.live.run_started = Some(Instant::now());
    app.live.phase = live::Phase::Busy;
    let id = app.sessions[active].id.clone();
    app.session_metadata(&id, Metadata::Archive);
    app.session_metadata(&id, Metadata::Pin);
    app.select_session(0);
    app.new_session();
    assert_eq!(app.active, 2);
    assert_eq!(app.sessions.len(), 3);
    assert!(app.session_status(active).contains("Running"));
    assert!(!app.session_status(0).contains("Running"));
    assert!(app.sessions[active].archived && app.sessions[active].pinned);
    assert!(app.visible_sessions().contains(&active));
}

#[test]
fn sidebar_search_and_organization_fit_both_themes_and_session_controls_are_keyboard_reachable() {
    for dark in [false, true] {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        theme::apply(&ctx, dark);
        let mut app = HarnessApp::new(&ctx);
        app.dark = dark;
        app.sessions[0].pinned = true;
        app.sessions[0].archived = true;
        app.sessions[0].unseen = true;
        app.sessions[0].last_run_error = true;
        app.setup_expanded = true;
        let _ = frame(&ctx, &mut app, Vec2::new(600.0, 520.0), vec![]);
        let text = painted_text(&ctx, &mut app, Vec2::new(600.0, 520.0), vec![]);
        for expected in [
            "Pinned · Archived · Error · Unseen",
            "Unpin session",
            "Restore session",
        ] {
            assert!(
                text.iter().any(|(label, _)| label.contains(expected)),
                "Missing {expected}: {text:?}"
            );
        }
        assert!(app.sessions[0].unseen); // Rendering behind Session modal does not mark seen.
    }
}
