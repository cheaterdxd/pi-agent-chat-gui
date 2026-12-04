use super::*;

fn preview() -> HarnessApp {
    HarnessApp::new(&egui::Context::default())
}

pub(super) fn frame(
    ctx: &egui::Context,
    app: &mut HarnessApp,
    size: Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| app.show(ctx),
    )
}

fn icon_rect(ctx: &egui::Context, key: &str) -> egui::Rect {
    ctx.read_response(theme::icon_id(key))
        .unwrap_or_else(|| panic!("missing icon: {key}"))
        .rect
}

fn click_icon(
    ctx: &egui::Context,
    app: &mut HarnessApp,
    size: Vec2,
    key: &str,
) -> egui::FullOutput {
    let _ = painted_text(ctx, app, size, vec![]);
    let pos = icon_rect(ctx, key).center();
    let mut events = vec![egui::Event::PointerMoved(pos)];
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    frame(ctx, app, size, events)
}

pub(super) fn painted_text(
    ctx: &egui::Context,
    app: &mut HarnessApp,
    size: Vec2,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    // egui sizes bottom panels and newly opened Areas over successive frames.
    for _ in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.show(ctx),
        );
    }
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| app.show(ctx),
    );
    fn collect(shape: &egui::Shape, result: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => result.push((
                text.galley.text().into(),
                egui::Rect::from_min_size(text.pos, text.galley.size()),
            )),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, result);
                }
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    for shape in output.shapes {
        collect(&shape.shape, &mut result);
    }
    result
}

#[test]
fn essential_chat_controls_fit_compact_and_wide_windows_in_both_themes() {
    for size in [
        Vec2::new(860.0, 620.0),
        Vec2::new(960.0, 680.0),
        Vec2::new(1440.0, 900.0),
    ] {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            let mut app = HarnessApp::live(&ctx);
            app.dark = dark;
            theme::apply(&ctx, dark);
            let text = painted_text(&ctx, &mut app, size, vec![]);
            let find = |label: &str| {
                text.iter()
                    .find(|(value, _)| value == label)
                    .unwrap_or_else(|| panic!("missing {label}, {size:?}, dark={dark}"))
                    .1
            };
            for key in [
                "sidebar",
                "session-settings",
                "run-queue",
                "app-settings",
                "appearance",
            ] {
                let rect = icon_rect(&ctx, key);
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
                assert_eq!(rect.size(), Vec2::splat(theme::ICON_BUTTON_SIZE));
            }
            for label in ["Connect PI", "Message agent", "Send to PI"] {
                let rect = find(label);
                assert!(
                    rect.min.x >= 0.0
                        && rect.max.x <= size.x
                        && rect.min.y >= 0.0
                        && rect.max.y <= size.y,
                    "{label} outside viewport: {rect:?}, {size:?}, dark={dark}"
                );
            }
            assert!(
                find("Message agent").top() - find("What are we working on?").top() > size.y * 0.5,
                "configuration consumes chat height at {size:?}: heading={:?}, composer={:?}",
                find("What are we working on?"),
                find("Message agent")
            );
            assert!(find("Connect PI").right() < icon_rect(&ctx, "session-settings").left());
            assert!(
                icon_rect(&ctx, "session-settings").right() < icon_rect(&ctx, "run-queue").left()
            );
            assert!(!text.iter().any(|(label, _)| matches!(
                label.as_str(),
                "Sidebar" | "Run & queue" | "Session" | "Settings" | "Dark" | "Light" | "Manage"
            )));
        }
    }
}

#[test]
fn navigation_buttons_work_and_selected_controls_keep_rounded_corners() {
    fn click_label(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2, label: &str) {
        if label == "Sidebar" {
            let _ = click_icon(ctx, app, size, "sidebar");
            return;
        }
        let text = painted_text(ctx, app, size, vec![]);
        let pos = text
            .iter()
            .find(|(text, _)| text == label)
            .unwrap()
            .1
            .center();
        let mut events = vec![egui::Event::PointerMoved(pos)];
        for pressed in [true, false] {
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = painted_text(ctx, app, size, events);
    }

    fn assert_rounded_selection(
        ctx: &egui::Context,
        app: &mut HarnessApp,
        size: Vec2,
        label: &str,
        in_sidebar: bool,
    ) {
        let text = painted_text(ctx, app, size, vec![]);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.show(ctx),
        );
        let background = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.fill == theme::ACCENT
                        && (if label == "Sidebar" {
                            rect.rect == icon_rect(ctx, "sidebar")
                        } else {
                            text.iter().any(|(text, bounds)| {
                                text == label
                                    && (!in_sidebar || bounds.right() < 216.0)
                                    && rect.rect.contains(bounds.center())
                            })
                        }) =>
                {
                    Some(rect)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing selected background for {label}"));
        assert_eq!(
            background.corner_radius,
            egui::CornerRadius::same(theme::CONTROL_RADIUS),
            "selected {label}, preview={}, dark={}",
            app.preview,
            app.dark
        );
    }

    for size in [Vec2::new(860.0, 620.0), Vec2::new(1440.0, 900.0)] {
        for dark in [false, true] {
            for preview in [false, true] {
                let ctx = egui::Context::default();
                theme::load_font(&ctx);
                let mut app = if preview {
                    HarnessApp::new(&ctx)
                } else {
                    HarnessApp::live(&ctx)
                };
                app.dark = dark;
                theme::apply(&ctx, dark);
                // Compare settled paint geometry, without popup fade-in tinting.
                ctx.style_mut(|style| style.animation_time = 0.0);
                assert_rounded_selection(&ctx, &mut app, size, "Sidebar", false);

                let previous = app.active;
                app.sessions[previous].draft = "Giữ nguyên bản nháp cũ".into();
                let count = app.sessions.len();
                click_label(&ctx, &mut app, size, "+ New session");
                assert_eq!(app.sessions.len(), count + 1);
                assert_eq!(app.active, count);
                assert!(app.sessions[app.active].draft.is_empty());
                assert_eq!(app.sessions[previous].draft, "Giữ nguyên bản nháp cũ");
                assert_rounded_selection(&ctx, &mut app, size, "New session", true);

                for _ in 0..2 {
                    click_label(&ctx, &mut app, size, "Sidebar");
                    assert!(!app.navigation_open);
                    let hidden = painted_text(&ctx, &mut app, size, vec![]);
                    assert!(!hidden.iter().any(|(text, _)| text == "+ New session"));
                    click_label(&ctx, &mut app, size, "Sidebar");
                    assert!(app.navigation_open);
                }
                assert_eq!(app.active, count);
                assert_eq!(app.sessions.len(), count + 1);
                assert_rounded_selection(&ctx, &mut app, size, "Sidebar", false);
                assert_rounded_selection(&ctx, &mut app, size, "New session", true);

                if preview {
                    app.model_picker.request_open = true;
                    let level = app.sessions[app.active].engine.thinking.label();
                    assert_rounded_selection(&ctx, &mut app, size, level, false);
                }
            }
        }
    }
}

#[test]
fn icon_controls_keep_tooltips_keyboard_actions_and_response_copy() {
    for dark in [false, true] {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        let mut app = HarnessApp::new(&ctx);
        app.dark = dark;
        theme::apply(&ctx, dark);
        ctx.style_mut(|style| {
            style.animation_time = 0.0;
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let size = Vec2::new(960.0, 680.0);
        let _ = painted_text(&ctx, &mut app, size, vec![]);
        for (key, label) in [
            ("sidebar", "Hide sidebar"),
            ("run-queue", "Run & queue (1)"),
            ("session-settings", "Session settings"),
            ("app-settings", "App settings"),
            ("manage-projects", "Manage projects"),
            (
                "appearance",
                if dark {
                    "Switch to light theme"
                } else {
                    "Switch to dark theme"
                },
            ),
        ] {
            let pos = icon_rect(&ctx, key).center();
            let _ = frame(&ctx, &mut app, size, vec![egui::Event::PointerMoved(pos)]);
            let tooltip = painted_text(&ctx, &mut app, size, vec![]);
            assert!(
                tooltip.iter().any(|(text, _)| text == label),
                "Missing tooltip: {label}"
            );
        }
        // The same stable icon remains focusable after changing sidebar state.
        ctx.memory_mut(|memory| memory.request_focus(theme::icon_id("sidebar")));
        let output = frame(&ctx, &mut app, size, press(egui::Key::Enter));
        assert!(!app.navigation_open);
        assert!(output.platform_output.events.iter().any(|event| matches!(
            event, egui::output::OutputEvent::Clicked(info) if info.label.as_deref() == Some("Hide sidebar")
        )));
        let _ = frame(&ctx, &mut app, size, press(egui::Key::Space));
        assert!(app.navigation_open);
        let _ = frame(&ctx, &mut app, size, press(egui::Key::Tab));
        assert!(ctx.memory(|memory| memory.focused()).is_some());
        assert_ne!(
            ctx.memory(|memory| memory.focused()),
            Some(theme::icon_id("sidebar"))
        );
        let _ = click_icon(&ctx, &mut app, size, "appearance");
        assert_eq!(app.dark, !dark);
        let _ = click_icon(&ctx, &mut app, size, "run-queue");
        assert!(app.inspector);
        let _ = click_icon(&ctx, &mut app, size, "run-queue");
        assert!(!app.inspector);
        let _ = click_icon(&ctx, &mut app, size, "session-settings");
        assert!(app.setup_expanded);
        let _ = click_icon(&ctx, &mut app, size, "close-session");
        assert!(!app.setup_expanded);
        let original = app.sessions[app.active].messages[1].text.clone();
        let copy_key = format!(
            "copy-response-{}-{}",
            app.sessions[app.active].id, app.sessions[app.active].messages[1].id
        );
        let output = click_icon(&ctx, &mut app, size, &copy_key);
        assert!(
            output
                .platform_output
                .commands
                .iter()
                .any(|command| matches!(
                    command, egui::OutputCommand::CopyText(text) if text == &original
                ))
        );
        let _ = click_icon(&ctx, &mut app, size, "app-settings");
        assert!(app.settings);
    }
}

#[test]
fn session_overlay_preserves_chat_geometry_and_escape_closes_it() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::live(&ctx);
    let size = Vec2::new(960.0, 680.0);
    let before = painted_text(&ctx, &mut app, size, vec![]);
    let composer = before
        .iter()
        .find(|(text, _)| text == "Message agent")
        .unwrap()
        .1;
    app.setup_expanded = true;
    let _ = painted_text(&ctx, &mut app, size, vec![]);
    let open = painted_text(&ctx, &mut app, size, vec![]);
    assert!(open.iter().any(|(text, _)| text == "Session details"));
    assert_eq!(
        open.iter()
            .find(|(text, _)| text == "Message agent")
            .unwrap()
            .1,
        composer
    );
    let _ = painted_text(
        &ctx,
        &mut app,
        size,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert!(!app.setup_expanded);
}

#[test]
fn composer_context_details_preserve_geometry_drafts_and_keyboard_behavior() {
    for size in [
        Vec2::new(860.0, 620.0),
        Vec2::new(960.0, 680.0),
        Vec2::new(1440.0, 900.0),
    ] {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            theme::apply(&ctx, dark);
            let mut app = HarnessApp::new(&ctx);
            app.dark = dark;
            app.sessions[0].draft = "Giữ nguyên bản nháp khi đọc context".into();
            let messages = app.sessions[0].messages.len();
            let before = painted_text(&ctx, &mut app, size, vec![]);
            let heading = before
                .iter()
                .find(|(text, _)| text == "Message agent")
                .unwrap()
                .1;
            let send = before
                .iter()
                .find(|(text, _)| text == "Send preview")
                .unwrap()
                .1;
            let trigger = ctx.read_response(context_meter::meter_id(0)).unwrap();
            assert_eq!(trigger.rect.height(), 24.0);
            assert!(trigger.rect.left() > heading.right());
            assert!((trigger.rect.center().y - heading.center().y).abs() < 1.0);
            assert!(!app.inspector);
            trigger.request_focus();
            let _ = painted_text(&ctx, &mut app, size, press(egui::Key::Enter));
            let open = painted_text(&ctx, &mut app, size, vec![]);
            assert!(open.iter().any(|(text, _)| text == "Context & usage"));
            assert!(open.iter().any(
                |(text, _)| text == "Demo mode. No model is connected and no tokens are used."
            ));
            assert_eq!(
                open.iter()
                    .find(|(text, _)| text == "Message agent")
                    .unwrap()
                    .1,
                heading
            );
            assert_eq!(
                open.iter()
                    .find(|(text, _)| text == "Send preview")
                    .unwrap()
                    .1,
                send
            );
            let _ = painted_text(&ctx, &mut app, size, press(egui::Key::Escape));
            assert!(
                ctx.read_response(context_meter::meter_id(0))
                    .unwrap()
                    .has_focus()
            );
            let _ = painted_text(&ctx, &mut app, size, press(egui::Key::Space));
            let reopened = painted_text(&ctx, &mut app, size, vec![]);
            let pos = reopened
                .iter()
                .find(|(text, _)| text == "Open Run & queue")
                .unwrap()
                .1
                .center();
            let mut click = vec![egui::Event::PointerMoved(pos)];
            for pressed in [true, false] {
                click.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = painted_text(&ctx, &mut app, size, click);
            assert!(app.inspector);
            assert_eq!(app.sessions[0].draft, "Giữ nguyên bản nháp khi đọc context");
            assert_eq!(app.sessions[0].messages.len(), messages);
            assert!(app.running.is_none());
        }
    }
}

fn press(key: egui::Key) -> Vec<egui::Event> {
    [true, false]
        .into_iter()
        .map(|pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .collect()
}

#[test]
fn model_popup_fits_both_themes_and_does_not_move_the_composer() {
    for size in [
        Vec2::new(860.0, 620.0),
        Vec2::new(960.0, 680.0),
        Vec2::new(1440.0, 900.0),
    ] {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            let mut app = HarnessApp::new(&ctx);
            app.dark = dark;
            theme::apply(&ctx, dark);
            // Untrusted catalog names must not push Send or the popup off-screen.
            app.providers[0].models[0].name =
                "Mô hình tiếng Việt với một tên dài để kiểm tra giới hạn hiển thị ".repeat(3);
            let before = painted_text(&ctx, &mut app, size, vec![]);
            let composer = before
                .iter()
                .find(|(text, _)| text == "Message agent")
                .unwrap()
                .1;
            let send = before
                .iter()
                .find(|(text, _)| text == "Send preview")
                .unwrap()
                .1;
            assert!(send.right() <= size.x && send.left() > 0.0);
            app.model_picker.request_open = true;
            let open = painted_text(&ctx, &mut app, size, vec![]);
            for label in [
                "Models",
                "Demo catalog",
                "Search models…",
                "Thinking",
                "Medium",
            ] {
                let rect = open
                    .iter()
                    .find(|(text, _)| text == label)
                    .unwrap_or_else(|| panic!("Missing {label} at {size:?}, dark={dark}"))
                    .1;
                assert!(
                    rect.min.x >= 0.0
                        && rect.max.x <= size.x
                        && rect.min.y >= 0.0
                        && rect.max.y <= size.y,
                    "{label}: {rect:?}, {size:?}"
                );
                assert!(
                    rect.bottom() < send.top(),
                    "Popup must open above Send: {rect:?}"
                );
            }
            assert_eq!(
                open.iter()
                    .find(|(text, _)| text == "Message agent")
                    .unwrap()
                    .1,
                composer
            );
            let _ = painted_text(&ctx, &mut app, size, press(egui::Key::Escape));
            let closed = painted_text(&ctx, &mut app, size, vec![]);
            assert!(!closed.iter().any(|(text, _)| text == "Models"));
        }
    }
}

#[test]
fn model_search_keyboard_selection_preserves_draft_and_resets_unsupported_thinking() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::new(&ctx);
    let size = Vec2::new(960.0, 680.0);
    app.sessions[0].draft = "Giữ nguyên bản nháp".into();
    let messages = app.sessions[0].messages.len();
    let other_engine = app.sessions[1].engine;
    app.model_picker.request_open = true;
    let _ = painted_text(&ctx, &mut app, size, vec![]);
    let filtered = painted_text(&ctx, &mut app, size, vec![egui::Event::Text("gpt".into())]);
    assert!(filtered.iter().any(|(text, _)| text == "GPT-4.1"));
    assert!(!filtered.iter().any(|(text, _)| text == "Claude Haiku 4.5"));
    for key in [egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Enter] {
        let _ = painted_text(&ctx, &mut app, size, press(key));
    }
    assert_eq!(
        app.sessions[0].engine,
        Engine {
            provider: 1,
            model: 1,
            thinking: demo::Thinking::Off
        }
    );
    assert_eq!(app.sessions[0].draft, "Giữ nguyên bản nháp");
    assert_eq!(app.sessions[0].messages.len(), messages);
    assert_eq!(app.sessions[1].engine, other_engine);
    assert!(app.running.is_none());
    let closed = painted_text(&ctx, &mut app, size, vec![]);
    assert!(!closed.iter().any(|(text, _)| text == "Models"));
}

#[test]
fn session_link_closes_the_modal_and_opens_the_composer_model_picker() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::new(&ctx);
    let size = Vec2::new(960.0, 680.0);
    app.setup_expanded = true;
    let session = painted_text(&ctx, &mut app, size, vec![]);
    let pos = session
        .iter()
        .find(|(text, _)| text == "Choose model & thinking")
        .unwrap()
        .1
        .center();
    let mut click = vec![egui::Event::PointerMoved(pos)];
    for pressed in [true, false] {
        click.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    let _ = painted_text(&ctx, &mut app, size, click);
    assert!(!app.setup_expanded);
    let popup = painted_text(&ctx, &mut app, size, vec![]);
    assert!(popup.iter().any(|(text, _)| text == "Models"));
    assert!(!popup.iter().any(|(text, _)| text == "Session details"));
}

#[test]
fn model_search_cannot_change_engine_while_a_task_is_running() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::new(&ctx);
    let engine = app.sessions[0].engine;
    let size = Vec2::new(960.0, 680.0);
    app.running = Some((0, Instant::now()));
    app.model_picker.request_open = true;
    let _ = painted_text(&ctx, &mut app, size, vec![]);
    let _ = painted_text(&ctx, &mut app, size, vec![egui::Event::Text("gpt".into())]);
    let _ = painted_text(&ctx, &mut app, size, press(egui::Key::Enter));
    assert_eq!(app.sessions[0].engine, engine);
    assert!(app.running.is_some());
}

#[test]
fn session_drafts_are_isolated() {
    let mut app = preview();
    app.sessions[0].draft = "Keep my draft".into();
    app.new_session();
    assert!(app.sessions[app.active].draft.is_empty());
    assert_eq!(app.sessions[0].draft, "Keep my draft");
}

#[test]
fn cannot_switch_to_new_session_during_simulation() {
    let mut app = preview();
    app.running = Some((app.active, Instant::now()));
    let count = app.sessions.len();
    app.new_session();
    assert_eq!(app.sessions.len(), count);
    assert_eq!(app.active, 0);
}

#[test]
fn queued_follow_up_never_starts_a_run() {
    let mut app = preview();
    app.mode = SendMode::FollowUp;
    app.sessions[0].draft = "Do this later".into();
    app.submit();
    assert!(app.running.is_none());
    assert_eq!(app.sessions[0].queue.last().unwrap().text, "Do this later");
}

#[test]
fn concurrent_message_does_not_replace_running_task() {
    let mut app = preview();
    app.running = Some((0, Instant::now()));
    let count = app.sessions[0].messages.len();
    app.sessions[0].draft = "Keep until explicitly submitted".into();
    app.submit();
    assert_eq!(app.sessions[0].messages.len(), count);
    assert_eq!(app.sessions[0].draft, "Keep until explicitly submitted");
}

#[test]
fn new_sessions_inherit_project_profile_and_folder() {
    let mut app = preview();
    app.select_session(3);
    app.new_session();
    let session = &app.sessions[app.active];
    assert_eq!(session.project, 1);
    assert_eq!(session.folder, app.projects[1].folder);
    assert_eq!(session.profile_id, 2);
    assert_eq!(session.engine, app.profiles[2].default_engine);
    assert_eq!(app.projects[1].last_session, app.active);
}

#[test]
fn projects_remember_their_own_last_session() {
    let mut app = preview();
    app.select_session(1);
    app.select_session(3);
    assert_eq!(app.projects[0].last_session, 1);
    assert_eq!(app.projects[1].last_session, 3);
    app.select_session(app.projects[0].last_session);
    assert_eq!(app.active, 1);
}

#[test]
fn editing_template_does_not_mutate_existing_session_snapshots() {
    let mut app = preview();
    let original = app.sessions[0].harness.instructions.clone();
    app.profiles[0].instructions = "Updated instructions".into();
    app.profiles[0].enabled_resources[0] = false;
    assert_eq!(app.sessions[0].harness.instructions, original);
    assert!(app.sessions[0].harness.enabled_resources[0]);
    app.apply_profile(0);
    assert_eq!(app.sessions[0].harness.instructions, "Updated instructions");
    assert!(!app.sessions[0].harness.enabled_resources[0]);
    assert_eq!(app.sessions[1].harness.instructions, original);
}

#[test]
fn running_session_cannot_switch_profile_or_project() {
    let mut app = preview();
    app.running = Some((0, Instant::now()));
    app.apply_profile(2);
    app.select_session(3);
    assert_eq!(app.active, 0);
    assert_eq!(app.sessions[0].profile_id, 0);
}

#[test]
fn project_defaults_only_affect_future_sessions() {
    let mut app = preview();
    let folder = app.sessions[0].folder.clone();
    app.project_folder = "D:/Projects/new-location".into();
    app.project_profile = 1;
    app.save_project();
    assert_eq!(app.sessions[0].folder, folder);
    assert_eq!(app.sessions[0].profile_id, 0);
    app.new_session();
    assert_eq!(app.sessions[app.active].folder, "D:/Projects/new-location");
    assert_eq!(app.sessions[app.active].profile_id, 1);
}

#[test]
fn creating_project_creates_an_isolated_first_session() {
    let mut app = preview();
    app.new_project_form();
    app.project_name = "New workspace".into();
    app.project_folder = "D:/Projects/new-workspace".into();
    app.project_profile = 1;
    app.save_project();
    assert_eq!(app.projects.len(), 3);
    assert_eq!(app.sessions.len(), 5);
    assert_eq!(app.project_id(), 2);
    assert_eq!(app.sessions[app.active].profile_id, 1);
    assert!(app.sessions[app.active].messages.is_empty());
}

#[test]
fn duplicate_project_folder_is_rejected_case_insensitively() {
    let mut app = preview();
    app.new_project_form();
    app.project_name = "Duplicate".into();
    app.project_folder = "c:\\example\\pi-gui\\".into();
    app.save_project();
    assert_eq!(app.projects.len(), 2);
}

#[test]
fn model_overrides_do_not_leak_between_sessions() {
    let mut app = preview();
    app.sessions[0].engine = Engine {
        provider: 1,
        model: 1,
        thinking: demo::Thinking::Off,
    };
    app.select_session(1);
    assert_eq!(app.sessions[1].engine.provider, 0);
    app.select_session(0);
    assert_eq!(app.sessions[0].engine.provider, 1);
    assert_eq!(app.sessions[0].engine.model, 1);
}
