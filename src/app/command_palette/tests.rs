use super::*;
use crate::app::tests::{frame, painted_text};

const SIZE: Vec2 = Vec2::new(860.0, 620.0);
fn key(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}
fn app() -> (egui::Context, HarnessApp) {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let app = HarnessApp::new(&ctx);
    (ctx, app)
}

#[test]
fn shortcut_search_and_escape_restore_composer_focus_without_sending() {
    let (ctx, mut app) = app();
    app.sessions[0].draft = "Keep draft 😀".into();
    let text = painted_text(&ctx, &mut app, SIZE, vec![]);
    let pos = text
        .iter()
        .find(|(t, _)| t == "Keep draft 😀")
        .unwrap()
        .1
        .center();
    let mut events = vec![egui::Event::PointerMoved(pos)];
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    let _ = frame(&ctx, &mut app, SIZE, events);
    let composer_id = ctx.memory(|m| m.focused()).expect("composer focus");
    let count = app.sessions[0].messages.len();
    let _ = frame(&ctx, &mut app, SIZE, vec![key(Key::K, Modifiers::CTRL)]);
    assert!(app.palette.open);
    assert!(ctx.memory(|m| m.has_focus(search_id())));
    let _ = frame(
        &ctx,
        &mut app,
        SIZE,
        vec![egui::Event::Text("NO SUCH COMMAND 982734".into())],
    );
    let text = painted_text(&ctx, &mut app, SIZE, vec![]);
    assert!(
        text.iter()
            .any(|(t, _)| t.starts_with("No matching commands"))
    );
    let _ = frame(&ctx, &mut app, SIZE, vec![key(Key::Enter, Modifiers::CTRL)]);
    assert!(app.palette.open);
    assert_eq!(app.sessions[0].messages.len(), count);
    assert_eq!(app.sessions[0].draft, "Keep draft 😀");
    let _ = frame(
        &ctx,
        &mut app,
        SIZE,
        vec![key(Key::Escape, Modifiers::NONE)],
    );
    assert!(!app.palette.open);
    assert!(ctx.memory(|m| m.has_focus(composer_id)));
    assert_eq!(app.sessions[0].draft, "Keep draft 😀");
}

#[test]
fn unicode_case_insensitive_filter_and_stable_selection_survive_reorder() {
    let (ctx, mut app) = app();
    app.sessions[0].title = "Ghi CHÚ 😀".into();
    let id = app.sessions[0].id.clone();
    app.open_palette(&ctx);
    app.palette.query = "ghi chú 😀".into();
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.palette.selected, Some(Action::Session(id.clone())));
    app.sessions.swap(0, 1);
    app.active = 1;
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.palette.selected, Some(Action::Session(id.clone())));
    let _ = frame(&ctx, &mut app, SIZE, vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(!app.palette.open);
    assert_eq!(app.sessions[app.active].id, id);
    assert!(app.running.is_none());
}

#[test]
fn filtered_keyboard_actions_reuse_existing_model_picker_and_settings() {
    let (ctx, mut app) = app();
    app.open_palette(&ctx);
    app.palette.query = "choose model".into();
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
    let _ = frame(&ctx, &mut app, SIZE, vec![key(Key::Enter, Modifiers::NONE)]);
    assert!(!app.palette.open);
    assert!(app.model_picker.request_open);
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
    assert!(!app.model_picker.request_open);
    app.run_palette_action(Action::Settings);
    assert!(app.settings);
    assert!(app.settings_tab == SettingsTab::Connection);
    app.run_palette_action(Action::RunQueue);
    assert!(app.inspector);
}

#[test]
fn project_new_session_and_busy_rejection_share_transition_guards() {
    let (ctx, mut app) = app();
    let target = app.projects[1].last_session;
    let project = app.projects[1].id.clone();
    app.run_palette_action(Action::Project(project.clone()));
    assert_eq!(app.active, target);
    let before = app.sessions.len();
    app.run_palette_action(Action::NewSession);
    assert_eq!(app.sessions.len(), before + 1);
    assert_eq!(app.sessions[app.active].project, 1);
    app.running = Some((app.active, Instant::now()));
    let active = app.active;
    app.run_palette_action(Action::Session(app.sessions[0].id.clone()));
    app.run_palette_action(Action::NewSession);
    assert_eq!(app.active, active);
    assert_eq!(app.sessions.len(), before + 1);
    app.running = None;
    app.preview = false;
    app.live.phase = live::Phase::Busy;
    // A real live run also carries running, checked by the same app action.
    app.running = Some((active, Instant::now()));
    app.run_palette_action(Action::Project(project));
    assert_eq!(app.active, active);
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
}

#[test]
fn recent_is_bounded_runtime_metadata_and_search_reaches_beyond_recent() {
    let (ctx, mut app) = app();
    for index in 0..20 {
        app.new_session();
        app.sessions[app.active].title = format!("Task {index}");
    }
    assert_eq!(app.palette.recent.len(), 8);
    let old_id = app.sessions[0].id.clone();
    app.sessions[0].title = "Outside recent unique".into();
    app.open_palette(&ctx);
    let _ = frame(&ctx, &mut app, SIZE, vec![]);
    // Search must reach all known sessions, including those outside recent.
    let _ = frame(
        &ctx,
        &mut app,
        SIZE,
        vec![egui::Event::Text("outside recent unique".into())],
    );
    let _ = frame(&ctx, &mut app, SIZE, vec![key(Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.sessions[app.active].id, old_id);
    assert_eq!(app.palette.recent[0], old_id);
}

#[test]
fn arrow_navigation_and_palette_geometry_fit_both_themes() {
    for dark in [false, true] {
        for size in [SIZE, Vec2::new(600.0, 520.0), Vec2::new(1440.0, 900.0)] {
            let (ctx, mut app) = app();
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.open_palette(&ctx);
            let _ = painted_text(&ctx, &mut app, size, vec![]);
            let initial = app.palette.selected.clone();
            let _ = frame(
                &ctx,
                &mut app,
                size,
                vec![key(Key::ArrowDown, Modifiers::NONE)],
            );
            assert_ne!(app.palette.selected, initial);
            let _ = frame(
                &ctx,
                &mut app,
                size,
                vec![key(Key::ArrowUp, Modifiers::NONE)],
            );
            assert_eq!(app.palette.selected, initial);
            let response = ctx.read_response(Id::new("command-palette")).unwrap();
            assert!(response.rect.width() <= size.x);
            assert!(response.rect.height() <= size.y);
        }
    }
}
