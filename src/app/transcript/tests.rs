use super::*;
use crate::pi::ToolRun;
use egui::{Event, Key, Modifiers, Pos2, Rect};

mod long_history;
#[cfg(windows)]
#[allow(
    clippy::assertions_on_constants,
    reason = "The ignored measurement rejects debug execution at runtime."
)]
mod performance;

const SIZE: Vec2 = Vec2::new(720.0, 500.0);

fn fixture() -> (egui::Context, HarnessApp) {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.0);
    let mut app = HarnessApp::live(&ctx);
    app.sessions[0].messages = (0..48)
        .map(|index| {
            Message::new(
                index % 2 == 0,
                format!(
                    "Message {index}: Giữ vị trí đang đọc khi câu trả lời tiếp tục.\n{}",
                    "Nội dung dài và thay đổi chiều cao. ".repeat(index % 5 + 1)
                ),
            )
        })
        .collect();
    (ctx, app)
}

struct FrameResult {
    output: egui::FullOutput,
    id: egui::Id,
    rect: Rect,
}

fn step(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2, events: Vec<Event>) -> FrameResult {
    let mut id = egui::Id::NULL;
    let mut rect = Rect::NOTHING;
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                id = ui.make_persistent_id(egui::Id::new((
                    "transcript",
                    &app.sessions[app.active].id,
                )));
                app.conversation(ui);
                rect = ctx.read_response(id.with("keyboard")).unwrap().rect;
            });
        },
    );
    FrameResult { output, id, rect }
}

fn settle(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2) -> FrameResult {
    for _ in 0..23 {
        let _ = step(ctx, app, size, vec![]);
    }
    step(ctx, app, size, vec![])
}

fn key(key: Key) -> Vec<Event> {
    [true, false]
        .into_iter()
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
        .collect()
}

fn wheel(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2, delta: f32) {
    let probe = step(ctx, app, size, vec![]);
    let _ = step(
        ctx,
        app,
        size,
        vec![
            Event::PointerMoved(probe.rect.center()),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, delta),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = settle(ctx, app, size);
}

fn state(app: &HarnessApp) -> &ViewState {
    &app.transcripts[&app.sessions[app.active].id]
}

fn assert_anchor(before: &ViewState, after: &ViewState) {
    assert_eq!(before.anchors[0].key, after.anchors[0].key);
    assert!(
        (before.anchors[0].inset - after.anchors[0].inset).abs() <= 1.5,
        "anchor shifted: {before:?} -> {after:?}"
    );
    assert_eq!(after.intent, Intent::Reading);
}

fn row(key: u64, top: f32, bottom: f32) -> Row {
    Row {
        key: RowKey::Message(key),
        top,
        bottom,
    }
}

#[test]
fn layout_clamps_never_reenable_following_and_missing_anchors_have_safe_fallbacks() {
    let mut state = ViewState::default();
    let rows = [
        row(1, 0.0, 100.0),
        row(2, 100.0, 300.0),
        row(3, 300.0, 500.0),
    ];
    state.observe(&rows, 150.0, 400.0, true);
    assert_eq!(state.intent, Intent::Reading);
    assert_eq!(state.target(&[row(2, 200.0, 400.0)], 600.0), 250.0);
    // Primary removed: the next surviving neighbour retains its screen offset.
    assert_eq!(state.target(&[row(3, 500.0, 700.0)], 600.0), 350.0);
    assert_eq!(state.target(&[row(99, 0.0, 300.0)], 200.0), 150.0);
    // A shorter item cannot leave the primary inset beyond its end.
    assert_eq!(state.target(&[row(2, 100.0, 120.0)], 400.0), 119.0);
    state.observe(&rows, 0.0, 0.0, false);
    assert_eq!(state.intent, Intent::Reading);
    assert_eq!(state.target(&rows, 500.0), 0.0);
    state.observe(&rows, 500.0, 500.0, true);
    assert_eq!(state.intent, Intent::Following);
    assert_eq!(state.target(&rows, 750.0), 750.0);
    assert!(state.anchors.len() <= 3);
}

#[test]
fn follow_stream_then_wheel_away_keeps_anchor_through_append_and_earlier_growth() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    let bottom = state(&app).offset;
    app.sessions[0]
        .messages
        .last_mut()
        .unwrap()
        .text
        .push_str(&"\nStreaming update".repeat(16));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Following);
    assert!(state(&app).offset > bottom + 100.0);
    wheel(&ctx, &mut app, SIZE, 800.0);
    let reading = state(&app).clone();
    assert_eq!(reading.intent, Intent::Reading);
    app.sessions[0]
        .messages
        .push(Message::new(false, "New response\n".repeat(18)));
    app.sessions[0].messages[0]
        .text
        .push_str(&"\nEarlier content grew".repeat(12));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_anchor(&reading, state(&app));
    assert!(state(&app).offset > reading.offset + 100.0);
    assert!(app.sessions[0].draft.is_empty());
    assert!(!app.live.connected());
}

#[test]
fn resize_sidebar_and_composer_changes_preserve_reading_intent_including_content_that_fits() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    wheel(&ctx, &mut app, SIZE, 1400.0);
    let reading = state(&app).clone();
    let narrow = Vec2::new(430.0, 370.0);
    let _ = settle(&ctx, &mut app, narrow);
    assert_anchor(&reading, state(&app));
    // Growing the viewport until all content fits is geometry, not navigation.
    let huge = Vec2::new(1400.0, 30000.0);
    let _ = settle(&ctx, &mut app, huge);
    assert_eq!(state(&app).offset, 0.0);
    assert_eq!(state(&app).intent, Intent::Reading);
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).offset, 0.0);
    assert_eq!(state(&app).intent, Intent::Reading);
}

#[test]
fn reading_positions_follow_stable_session_ids_after_switch_and_reorder() {
    let (ctx, mut app) = fixture();
    app.sessions
        .push(Session::in_project(0, "D:/synthetic", 0, &app.profiles[0]));
    app.sessions[1].messages = (0..32)
        .map(|i| {
            Message::new(
                false,
                format!("Other session {i}\n{}", "Other line\n".repeat(3)),
            )
        })
        .collect();
    let _ = settle(&ctx, &mut app, SIZE);
    wheel(&ctx, &mut app, SIZE, 900.0);
    let first_id = app.sessions[0].id.clone();
    let first = state(&app).clone();
    app.select_session(1);
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Following);
    wheel(&ctx, &mut app, SIZE, 400.0);
    let second = state(&app).clone();
    app.sessions.swap(0, 1);
    app.select_session(1);
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(app.sessions[app.active].id, first_id);
    assert_anchor(&first, state(&app));
    app.select_session(0);
    let _ = settle(&ctx, &mut app, SIZE);
    assert_anchor(&second, state(&app));
}

#[test]
fn page_home_end_navigation_is_scoped_to_transcript_focus() {
    let (ctx, mut app) = fixture();
    let probe = settle(&ctx, &mut app, SIZE);
    let bottom = state(&app).offset;
    // No transcript focus: a key from another control cannot select an intent.
    let _ = step(&ctx, &mut app, SIZE, key(Key::Home));
    assert_eq!(state(&app).intent, Intent::Following);
    ctx.memory_mut(|memory| memory.request_focus(probe.id.with("keyboard")));
    let _ = step(&ctx, &mut app, SIZE, key(Key::PageUp));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Reading);
    assert!(state(&app).offset < bottom - 100.0);
    let _ = step(&ctx, &mut app, SIZE, key(Key::Home));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).offset, 0.0);
    let _ = step(&ctx, &mut app, SIZE, key(Key::End));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Following);
    assert!((state(&app).offset - bottom).abs() < 1.5);
}

#[test]
fn downward_wheel_or_scrollbar_can_resume_following() {
    let (ctx, mut app) = fixture();
    let probe = settle(&ctx, &mut app, SIZE);
    let bottom = state(&app).offset;
    wheel(&ctx, &mut app, SIZE, 350.0);
    assert_eq!(state(&app).intent, Intent::Reading);
    wheel(&ctx, &mut app, SIZE, -100000.0);
    assert_eq!(state(&app).intent, Intent::Following);
    assert!((state(&app).offset - bottom).abs() < 1.5);
    // Real egui scrollbar interaction, not an injected application state.
    let bar = ctx.read_response(probe.id.with(1_usize)).unwrap().rect;
    let pos = Pos2::new(bar.center().x, bar.top() + 10.0);
    let _ = step(
        &ctx,
        &mut app,
        SIZE,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = step(
        &ctx,
        &mut app,
        SIZE,
        vec![Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Reading);
    assert!(state(&app).offset < bottom - 100.0);
}

fn text_rect(output: &egui::FullOutput, needle: &str) -> Rect {
    fn find(shape: &egui::Shape, needle: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == needle => {
                Some(Rect::from_min_size(text.pos, text.galley.size()))
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, needle)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|shape| find(&shape.shape, needle))
        .unwrap_or_else(|| panic!("missing text: {needle}"))
}

#[test]
fn jump_button_is_keyboard_accessible_and_composer_geometry_is_unchanged() {
    for dark in [false, true] {
        for size in [
            Vec2::new(860.0, 620.0),
            Vec2::new(960.0, 680.0),
            Vec2::new(1440.0, 900.0),
        ] {
            let (ctx, mut app) = fixture();
            app.dark = dark;
            theme::apply(&ctx, dark);
            let before = super::super::tests::painted_text(&ctx, &mut app, size, vec![]);
            let composer = before
                .iter()
                .find(|(text, _)| text == "Message agent")
                .unwrap()
                .1;
            let _ = super::super::tests::frame(&ctx, &mut app, size, vec![]);
            // Render the full app and locate a visible chat heading for wheel input.
            let chat_pos = Pos2::new(composer.left() + 70.0, composer.top() - 100.0);
            let _ = super::super::tests::frame(
                &ctx,
                &mut app,
                size,
                vec![
                    Event::PointerMoved(chat_pos),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, 700.0),
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
            for _ in 0..24 {
                let _ = super::super::tests::frame(&ctx, &mut app, size, vec![]);
            }
            assert_eq!(state(&app).intent, Intent::Reading);
            let text = super::super::tests::painted_text(&ctx, &mut app, size, vec![]);
            assert_eq!(
                composer,
                text.iter()
                    .find(|(text, _)| text == "Message agent")
                    .unwrap()
                    .1
            );
            let button_text = text
                .iter()
                .find(|(text, _)| text == "Jump to latest")
                .unwrap()
                .1;
            assert!(button_text.bottom() < composer.top());
            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(button_text));
            let pos = button_text.center();
            let _ =
                super::super::tests::frame(&ctx, &mut app, size, vec![Event::PointerMoved(pos)]);
            if size.x < 1000.0 {
                ctx.memory_mut(|memory| memory.request_focus(theme::icon_id("sidebar")));
                let mut reached = false;
                for _ in 0..80 {
                    let events = key(Key::Tab)
                        .into_iter()
                        .map(|event| match event {
                            Event::Key {
                                key,
                                physical_key,
                                pressed,
                                repeat,
                                ..
                            } => Event::Key {
                                key,
                                physical_key,
                                pressed,
                                repeat,
                                modifiers: Modifiers::SHIFT,
                            },
                            other => other,
                        })
                        .collect();
                    let _ = super::super::tests::frame(&ctx, &mut app, size, events);
                    // egui defers reverse focus traversal until the next frame.
                    let output = super::super::tests::frame(&ctx, &mut app, size, vec![]);
                    if output.platform_output.events.iter().any(|event| {
                        matches!(
                            event, egui::output::OutputEvent::FocusGained(info)
                                if info.label.as_deref() == Some("Jump to latest")
                        )
                    }) {
                        reached = true;
                        break;
                    }
                }
                assert!(reached, "Shift+Tab never reached Jump to latest");
                let output = super::super::tests::frame(
                    &ctx,
                    &mut app,
                    size,
                    key(if dark { Key::Space } else { Key::Enter }),
                );
                assert!(
                    output.platform_output.events.iter().any(|event| matches!(
                        event, egui::output::OutputEvent::Clicked(info)
                            if info.label.as_deref() == Some("Jump to latest")
                    )),
                    "jump activation failed: dark={dark} size={size:?} focus={:?} state={:?} events={:?}",
                    ctx.memory(|memory| memory.focused()),
                    state(&app),
                    output.platform_output.events
                );
            } else {
                for pressed in [true, false] {
                    let _ = super::super::tests::frame(
                        &ctx,
                        &mut app,
                        size,
                        vec![Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                }
            }
            let _ = super::super::tests::painted_text(&ctx, &mut app, size, vec![]);
            assert_eq!(state(&app).intent, Intent::Following);
            assert!(ctx.memory(|memory| memory.focused()).is_some());
            assert!(!app.live.connected());
        }
    }
}

#[test]
fn selection_and_copy_survive_streaming_updates_below_the_reading_anchor() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    let probe = step(&ctx, &mut app, SIZE, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(probe.id.with("keyboard")));
    let _ = step(&ctx, &mut app, SIZE, key(Key::Home));
    let _ = settle(&ctx, &mut app, SIZE);
    let text = "SELECTABLE SENTINEL: Nội dung cần sao chép.";
    app.sessions[0].messages[0].text = text.into();
    let probe = settle(&ctx, &mut app, SIZE);
    let bounds = text_rect(&probe.output, text);
    let start = Pos2::new(bounds.left() + 1.0, bounds.center().y);
    let end = Pos2::new(bounds.right() - 1.0, bounds.center().y);
    let _ = step(
        &ctx,
        &mut app,
        SIZE,
        vec![
            Event::PointerMoved(start),
            Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = step(&ctx, &mut app, SIZE, vec![Event::PointerMoved(end)]);
    let _ = step(
        &ctx,
        &mut app,
        SIZE,
        vec![Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let reading = state(&app).clone();
    app.sessions[0]
        .messages
        .last_mut()
        .unwrap()
        .text
        .push_str("\nNew streamed line.");
    let _ = settle(&ctx, &mut app, SIZE);
    let copied = step(&ctx, &mut app, SIZE, vec![Event::Copy]);
    assert_anchor(&reading, state(&app));
    assert!(copied.output.platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(value) if value.contains("SELECTABLE SENTINEL") && value.contains("Nội dung"))
    }), "selection was lost: {:?}", copied.output.platform_output.commands);
    assert!(app.transcript_layout.skipped > 0);
    assert!(egui::text_selection::LabelSelectionState::load(&ctx).has_selection());
    // egui 0.31 only registers visible labels for selection. Preserve its
    // existing behavior: scrolling both endpoints out clears the selection.
    wheel(&ctx, &mut app, SIZE, -1600.0);
    assert!(!egui::text_selection::LabelSelectionState::load(&ctx).has_selection());
    let copied = step(&ctx, &mut app, SIZE, vec![Event::Copy]);
    assert!(!copied.output.platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(value) if value.contains("SELECTABLE SENTINEL"))
    }));
}

#[test]
fn reload_reuses_only_unchanged_prefix_suffix_and_identity_is_not_message_text() {
    let mut session = Session::empty();
    session.messages = ["repeat", "changed", "repeat"]
        .into_iter()
        .map(|text| Message::new(false, text))
        .collect();
    let ids: Vec<_> = session.messages.iter().map(|message| message.id).collect();
    assert_ne!(ids[0], ids[2]);
    session.replace_messages(
        ["repeat", "new middle", "repeat"]
            .into_iter()
            .map(|text| Message::new(false, text))
            .collect(),
    );
    assert_eq!(session.messages[0].id, ids[0]);
    assert_ne!(session.messages[1].id, ids[1]);
    assert_eq!(session.messages[2].id, ids[2]);
    let middle_id = session.messages[1].id;
    session.messages[1].text.push_str(" streamed");
    assert_eq!(session.messages[1].id, middle_id);
    session.replace_messages(vec![]);
    assert!(session.messages.is_empty());
}

#[test]
fn anchor_compensation_does_not_cancel_wheel_input_in_the_same_frame() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    wheel(&ctx, &mut app, SIZE, 1000.0);
    let before = state(&app).clone();
    let ordinal = |key: &RowKey| {
        app.sessions[0]
            .messages
            .iter()
            .position(|message| *key == RowKey::Message(message.id))
            .unwrap()
    };
    let old_index = ordinal(&before.anchors[0].key);
    let probe = step(&ctx, &mut app, SIZE, vec![]);
    app.sessions[0].messages[0]
        .text
        .push_str(&"\nHeight changed above the viewport".repeat(40));
    let _ = step(
        &ctx,
        &mut app,
        SIZE,
        vec![
            Event::PointerMoved(probe.rect.center()),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 180.0),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = settle(&ctx, &mut app, SIZE);
    let after = state(&app);
    let new_index = app.sessions[0]
        .messages
        .iter()
        .position(|message| after.anchors[0].key == RowKey::Message(message.id))
        .unwrap();
    assert!(
        new_index < old_index
            || (new_index == old_index && after.anchors[0].inset < before.anchors[0].inset - 10.0)
    );
    assert!(after.offset > before.offset + 100.0);
    assert_eq!(after.intent, Intent::Reading);
}

#[test]
fn expanded_tool_output_growth_preserves_a_later_tool_anchor() {
    let (ctx, mut app) = fixture();
    app.sessions[0].messages.clear();
    app.sessions[0].tools = (0..3)
        .map(|index| ToolRun {
            id: format!("tool-{index}"),
            name: format!("read-{index}"),
            input: "synthetic input".into(),
            output: "synthetic output\n".repeat(if index == 2 { 24 } else { 2 }),
            finished: true,
            ..Default::default()
        })
        .collect();
    for index in 0..3 {
        let probe = settle(&ctx, &mut app, SIZE);
        let bounds = text_rect(&probe.output, &format!("Tool: read-{index}"));
        assert!(probe.rect.intersects(bounds));
        let pos = bounds.center();
        let _ = step(
            &ctx,
            &mut app,
            SIZE,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = step(
            &ctx,
            &mut app,
            SIZE,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    let _ = settle(&ctx, &mut app, SIZE);
    wheel(&ctx, &mut app, SIZE, 120.0);
    let reading = state(&app).clone();
    assert!(matches!(&reading.anchors[0].key, RowKey::Tool(id) if id != "tool-0"));
    app.sessions[0].tools[0]
        .output
        .push_str(&"\nEarlier tool streamed another line".repeat(30));
    let _ = settle(&ctx, &mut app, SIZE);
    assert_anchor(&reading, state(&app));
    assert!(state(&app).offset > reading.offset + 100.0);
}

#[test]
fn settled_transcript_does_not_schedule_an_idle_repaint_loop() {
    let (ctx, mut app) = fixture();
    let probe = settle(&ctx, &mut app, SIZE);
    assert!(
        probe.output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            > Duration::from_secs(10)
    );
    wheel(&ctx, &mut app, SIZE, 300.0);
    let probe = settle(&ctx, &mut app, SIZE);
    assert_eq!(state(&app).intent, Intent::Reading);
    assert!(
        probe.output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            > Duration::from_secs(10)
    );
}
