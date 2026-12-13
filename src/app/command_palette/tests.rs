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

fn live_app(case: &str) -> (egui::Context, HarnessApp) {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::new(&ctx);
    app.preview = false;
    app.live.generation = 1;
    app.live.owner = Some(app.sessions[app.active].id.clone());
    app.live.phase = live::Phase::Starting;
    let launch = crate::pi::tests::fake_launch(case);
    app.live.bridge = Some(crate::pi::Bridge::start(1, move || Ok(launch), ctx.clone()));
    let deadline = Instant::now() + Duration::from_secs(8);
    while !app.live.commands_loaded {
        app.poll_live(&ctx);
        assert_ne!(app.live.phase, live::Phase::Error, "{}", app.live.error);
        assert!(
            Instant::now() < deadline,
            "fake PI did not return its command catalog"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(app.live.is_committed());
    assert!(app.live.ready());
    (ctx, app)
}

#[test]
fn live_pi_commands_are_owner_and_generation_scoped_and_only_fill_an_empty_composer() {
    let (ctx, mut app) = live_app("normal");
    let owner = app.sessions[app.active].id.clone();
    let generation = app.live.generation;
    let actions = app.palette_commands();
    let commands = actions
        .iter()
        .filter(|item| matches!(item.action, Action::PiCommand { .. }))
        .collect::<Vec<_>>();
    assert_eq!(commands.len(), 3);
    assert!(
        commands
            .iter()
            .any(|item| { item.title == "/fixture-action" && item.group == "PI commands" })
    );
    assert!(commands.iter().any(|item| item.title == "/skill:fixture"));
    app.palette.query = "extension".into();
    assert!(app.palette_commands().iter().any(|item| {
        item.title == "/fixture-action" && matches!(item.action, Action::PiCommand { .. })
    }));
    app.palette.query.clear();

    let extension_action = commands
        .iter()
        .find(|item| item.title == "/fixture-action")
        .unwrap()
        .action
        .clone();
    app.run_palette_action(extension_action.clone());
    assert_eq!(app.sessions[app.active].draft, "/fixture-action ");
    assert_eq!(app.live.phase, live::Phase::Ready);
    assert!(app.sessions[app.active].messages.is_empty());
    let _ = painted_text(&ctx, &mut app, SIZE, vec![]);
    let input_id = app.composer_input.as_ref().unwrap().1;
    assert!(ctx.memory(|memory| memory.has_focus(input_id)));
    assert_eq!(
        egui::text_edit::TextEditState::load(&ctx, input_id)
            .unwrap()
            .cursor
            .char_range()
            .unwrap()
            .primary
            .index,
        "/fixture-action ".chars().count()
    );
    assert!(app.notice.contains("selection does not execute"));

    app.sessions[app.active].draft = "Keep this draft 😀".into();
    app.run_palette_action(extension_action);
    assert_eq!(app.sessions[app.active].draft, "Keep this draft 😀");
    assert!(app.notice.contains("preserved"));

    app.sessions[app.active].draft.clear();
    app.run_palette_action(Action::PiCommand {
        name: "fixture-action".into(),
        owner: owner.clone(),
        generation: generation + 1,
    });
    assert!(app.sessions[app.active].draft.is_empty());
    assert!(app.notice.contains("catalog or connection changed"));

    app.live.dialog_deferred = true;
    app.run_palette_action(Action::PiCommand {
        name: "fixture-action".into(),
        owner: owner.clone(),
        generation,
    });
    assert!(app.sessions[app.active].draft.is_empty());
    assert!(app.notice.contains("not idle"));
    app.live.dialog_deferred = false;

    app.live.phase = live::Phase::Busy;
    app.run_palette_action(Action::PiCommand {
        name: "fixture-action".into(),
        owner,
        generation,
    });
    assert!(app.sessions[app.active].draft.is_empty());
    assert!(app.notice.contains("not idle"));
}

#[test]
fn live_command_palette_never_lists_commands_for_read_only_or_unselected_runtime() {
    let (_ctx, mut app) = live_app("normal");
    app.live.read_only = true;
    assert!(
        !app.palette_commands()
            .iter()
            .any(|item| matches!(item.action, Action::PiCommand { .. }))
    );

    app.live.read_only = false;
    app.live.owner = Some("different-session-owner".into());
    assert!(
        !app.palette_commands()
            .iter()
            .any(|item| matches!(item.action, Action::PiCommand { .. }))
    );
}

#[test]
fn live_resource_center_reports_observed_rpc_data_without_claiming_package_inventory() {
    let (ctx, mut app) = live_app("normal");
    app.open_settings(SettingsTab::Resources);
    let text = painted_text(&ctx, &mut app, Vec2::new(1200.0, 900.0), vec![]);
    assert!(text.iter().any(|(value, _)| value == "Resource center"));
    assert!(text.iter().any(|(value, _)| value.contains("PI commands")));
    assert!(
        text.iter()
            .any(|(value, _)| value.contains("Extensions, skills, prompts and MCP"))
    );
    assert!(text.iter().any(|(value, _)| value == "Local packages"));
    let _ = crate::app::tests::frame(
        &ctx,
        &mut app,
        Vec2::new(1200.0, 900.0),
        vec![
            egui::Event::PointerMoved(egui::pos2(800.0, 600.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, -1200.0),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let text = painted_text(&ctx, &mut app, Vec2::new(1200.0, 900.0), vec![]);
    assert!(text.iter().any(|(value, _)| {
        value.contains(
            "Installed packages, activation and connection state are not enumerated here.",
        )
    }));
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
