use super::*;
use egui::{Event, Key, Modifiers, Pos2, Rect};
use serde_json::json;

struct Probe {
    output: egui::FullOutput,
    bounds: Rect,
    ids: Vec<egui::Id>,
    rows: Vec<transcript::Row>,
}

fn fixture() -> (egui::Context, HarnessApp) {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let app = HarnessApp::live(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.0);
    (ctx, app)
}

fn tool(id: &str, name: &str, args: serde_json::Value, text: &str) -> ToolRun {
    let mut tool = ToolRun {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    };
    tool.set_input(&args);
    tool.set_result(&json!({"content":[{"type":"text","text":text}]}), true);
    tool
}

fn step(ctx: &egui::Context, app: &HarnessApp, width: f32, events: Vec<Event>) -> Probe {
    let mut bounds = Rect::NOTHING;
    let mut rows = Vec::new();
    let mut ids = Vec::new();
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 700.0))),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let session = &app.sessions[app.active];
                ids = session
                    .tools
                    .iter()
                    .map(|tool| ui.make_persistent_id(egui::Id::new((&tool.id, &session.id))))
                    .collect();
                app.tool_timeline_rows(ui, ui.min_rect().top(), &mut rows);
                bounds = ui.min_rect();
            });
        },
    );
    Probe {
        output,
        bounds,
        ids,
        rows,
    }
}

fn text(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    fn collect(shape: &egui::Shape, values: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => values.push((
                text.galley.text().into(),
                Rect::from_min_size(text.pos, text.galley.size()),
            )),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, values);
                }
            }
            _ => {}
        }
    }
    let mut values = Vec::new();
    for shape in &output.shapes {
        collect(&shape.shape, &mut values);
    }
    values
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

fn copied(output: &egui::FullOutput) -> Option<&str> {
    output
        .platform_output
        .commands
        .iter()
        .find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.as_str()),
            _ => None,
        })
}

#[test]
fn unfinished_history_is_not_running_and_errors_override_missing_results() {
    let mut tool = ToolRun::default();
    assert_eq!(status(&tool, true), ("No result", theme::AMBER));
    tool.active = true;
    assert_eq!(status(&tool, true), ("Running", theme::ACCENT));
    assert_eq!(status(&tool, false), ("No result", theme::AMBER));
    tool.finished = true;
    tool.active = false;
    tool.result_missing = true;
    assert_eq!(status(&tool, true), ("No result", theme::AMBER));
    tool.error = true;
    assert_eq!(status(&tool, true), ("Error", theme::RED));
    tool.error = false;
    tool.result_missing = false;
    assert_eq!(status(&tool, true), ("Completed", theme::GREEN));
}

#[test]
fn closed_large_results_do_not_build_output_galleys_or_widen_narrow_rows_in_both_themes() {
    for dark in [false, true] {
        for width in [280.0, 600.0, 1000.0] {
            let (ctx, mut app) = fixture();
            app.dark = dark;
            theme::apply(&ctx, dark);
            ctx.style_mut(|style| style.animation_time = 0.0);
            let mut entry = tool(
                "large",
                "read",
                json!({"path":"D:/dự án/😀/".repeat(1000)}),
                "short",
            );
            entry.error = true;
            entry.duration_ms = Some(0);
            app.sessions[0].tools.push(entry);
            let _ = step(&ctx, &app, width, vec![]);
            let before = step(&ctx, &app, width, vec![]);
            app.sessions[0].tools[0].output = "SYNTHETIC LARGE OUTPUT 😀\n".repeat(100_000);
            let after = step(&ctx, &app, width, vec![]);
            assert_eq!(before.rows[0].bottom, after.rows[0].bottom);
            assert!(
                after.bounds.right() <= width + 0.5,
                "row overflow at {width}"
            );
            let labels = text(&after.output);
            assert!(
                !labels
                    .iter()
                    .any(|(value, _)| value.contains("SYNTHETIC LARGE OUTPUT"))
            );
            let (_, error) = labels
                .iter()
                .find(|(value, _)| value.starts_with("Error"))
                .unwrap();
            assert!(error.left() >= 0.0 && error.right() < width);
            let copy = ctx
                .read_response(theme::icon_id(&format!(
                    "copy-tool-{}-large",
                    app.sessions[0].id
                )))
                .unwrap();
            assert!(copy.rect.right() < width && copy.enabled());
            assert!(!CollapsingState::load(&ctx, after.ids[0]).unwrap().is_open());
        }
    }
}

#[test]
fn keyboard_disclosure_keeps_stable_identity_across_updates_reorder_and_sessions() {
    let (ctx, mut app) = fixture();
    app.sessions[0].tools = vec![
        tool(
            "first",
            "read",
            json!({"path":"dự án/a.txt"}),
            "first output",
        ),
        tool(
            "second",
            "bash",
            json!({"command":"printf 😀"}),
            "second output",
        ),
    ];
    let probe = step(&ctx, &app, 700.0, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(probe.ids[0]));
    let opened = step(&ctx, &app, 700.0, key(Key::Space));
    assert!(CollapsingState::load(&ctx, probe.ids[0]).unwrap().is_open());
    assert!(
        text(&opened.output)
            .iter()
            .any(|(value, _)| value == "first output")
    );
    app.sessions[0].tools[0].output = "new authoritative output".into();
    app.sessions[0].tools.swap(0, 1);
    let reordered = step(&ctx, &app, 700.0, vec![]);
    assert_eq!(reordered.ids[1], probe.ids[0]);
    assert!(
        text(&reordered.output)
            .iter()
            .any(|(value, _)| value == "new authoritative output")
    );
    let _ = step(&ctx, &app, 700.0, key(Key::Enter));
    assert!(!CollapsingState::load(&ctx, probe.ids[0]).unwrap().is_open());
    let mut other = Session::empty();
    other.tools = app.sessions[0].tools.clone();
    app.sessions.push(other);
    app.active = 1;
    let other = step(&ctx, &app, 700.0, vec![]);
    assert_ne!(other.ids[1], probe.ids[0]);
    assert!(!CollapsingState::load(&ctx, other.ids[1]).unwrap().is_open());
}

#[test]
fn copy_uses_current_exact_text_from_the_chosen_closed_row_and_empty_output_is_disabled() {
    let (ctx, mut app) = fixture();
    let expected = "Kết quả 😀\r\n  giữ khoảng trắng\n";
    app.sessions[0].tools = vec![
        tool("first", "read", json!({"path":"a.txt"}), "old partial"),
        tool("second", "read", json!({"path":"b.txt"}), "wrong row"),
        tool("empty", "read", json!({"path":"empty.txt"}), ""),
    ];
    let _ = step(&ctx, &app, 600.0, vec![]);
    let id = theme::icon_id(&format!("copy-tool-{}-first", app.sessions[0].id));
    ctx.memory_mut(|memory| memory.request_focus(id));
    app.sessions[0].tools[0].output = expected.into();
    app.sessions[0].tools.swap(0, 1);
    let result = step(&ctx, &app, 600.0, key(Key::Enter));
    assert_eq!(copied(&result.output), Some(expected));
    assert!(ctx.read_response(id).unwrap().has_focus());
    assert!(
        result
            .ids
            .iter()
            .all(|id| !CollapsingState::load(&ctx, *id).unwrap().is_open())
    );
    let empty = theme::icon_id(&format!("copy-tool-{}-empty", app.sessions[0].id));
    assert!(!ctx.read_response(empty).unwrap().enabled());
    ctx.memory_mut(|memory| memory.request_focus(empty));
    assert_eq!(
        copied(&step(&ctx, &app, 600.0, key(Key::Space)).output),
        None
    );
}

#[test]
fn pointer_disclosure_and_space_copy_leave_the_composer_geometry_and_draft_intact() {
    for dark in [false, true] {
        for size in [Vec2::new(860.0, 620.0), Vec2::new(1440.0, 900.0)] {
            let (ctx, mut app) = fixture();
            app.dark = dark;
            theme::apply(&ctx, dark);
            ctx.style_mut(|style| style.animation_time = 0.0);
            app.sessions[0].draft = "Keep this draft 😀".into();
            let before = crate::app::tests::painted_text(&ctx, &mut app, size, vec![]);
            let composer = before
                .iter()
                .find(|(value, _)| value == "Message agent")
                .unwrap()
                .1;
            app.sessions[0].tools = vec![tool(
                "pointer",
                "read",
                json!({"path":"notes.txt"}),
                "Exact output 😀\n",
            )];
            let closed = crate::app::tests::painted_text(&ctx, &mut app, size, vec![]);
            let title = closed
                .iter()
                .find(|(value, _)| value.starts_with("Tool: read"))
                .unwrap()
                .1;
            let pos = title.center();
            let mut events = vec![Event::PointerMoved(pos)];
            for pressed in [true, false] {
                events.push(Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let opened = crate::app::tests::painted_text(&ctx, &mut app, size, events);
            let _ = crate::app::tests::painted_text(&ctx, &mut app, size, vec![]);
            assert!(opened.iter().any(|(value, _)| value == "Exact output 😀\n"));
            let id = theme::icon_id(&format!("copy-tool-{}-pointer", app.sessions[0].id));
            ctx.memory_mut(|memory| memory.request_focus(id));
            let copied_frame = crate::app::tests::frame(&ctx, &mut app, size, key(Key::Space));
            assert_eq!(copied(&copied_frame), Some("Exact output 😀\n"));
            let after = crate::app::tests::painted_text(&ctx, &mut app, size, vec![]);
            let after_composer = after
                .iter()
                .find(|(value, _)| value == "Message agent")
                .unwrap()
                .1;
            assert_eq!(composer, after_composer);
            assert_eq!(app.sessions[0].draft, "Keep this draft 😀");
            assert!(app.sessions[0].queue.is_empty() && app.sessions[0].messages.is_empty());
        }
    }
}

#[test]
fn narrow_duration_tooltip_keeps_missing_time_distinct_from_reported_zero() {
    let (ctx, mut app) = fixture();
    ctx.style_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    app.sessions[0].tools = vec![tool("time", "read", json!({"path":"notes.txt"}), "result")];
    for (duration, expected) in [
        (None, "Duration not reported by PI."),
        (Some(0), "PI reported duration: 0 ms."),
    ] {
        app.sessions[0].tools[0].duration_ms = duration;
        let first = step(&ctx, &app, 280.0, vec![]);
        let pos = text(&first.output)
            .iter()
            .find(|(value, _)| value == "Completed")
            .unwrap()
            .1
            .center();
        let _ = step(&ctx, &app, 280.0, vec![Event::PointerMoved(pos)]);
        let hover = step(&ctx, &app, 280.0, vec![]);
        assert!(
            text(&hover.output)
                .iter()
                .any(|(value, _)| value.contains(expected))
        );
        let _ = step(
            &ctx,
            &app,
            280.0,
            vec![Event::PointerMoved(Pos2::new(2.0, 600.0))],
        );
    }
}

#[test]
fn missing_empty_and_non_text_results_explain_their_contents_when_expanded() {
    let (ctx, mut app) = fixture();
    app.sessions[0].tools = vec![ToolRun {
        id: "missing".into(),
        ..Default::default()
    }];
    let probe = step(&ctx, &app, 600.0, vec![]);
    ctx.memory_mut(|memory| memory.request_focus(probe.ids[0]));
    let _ = step(&ctx, &app, 600.0, key(Key::Enter));
    let labels = text(&step(&ctx, &app, 600.0, vec![]).output);
    assert!(
        labels
            .iter()
            .any(|(value, _)| value == "No input reported.")
    );
    assert!(
        labels
            .iter()
            .any(|(value, _)| value == "No result recorded.")
    );
    app.sessions[0].tools[0].set_result(&json!({"content":[]}), true);
    let labels = text(&step(&ctx, &app, 600.0, vec![]).output);
    assert!(
        labels
            .iter()
            .any(|(value, _)| value == "Result contains no text output.")
    );
    app.sessions[0].tools[0].set_result(
        &json!({"content":[{"type":"image","data":"synthetic"}]}),
        true,
    );
    let labels = text(&step(&ctx, &app, 600.0, vec![]).output);
    assert!(
        labels
            .iter()
            .any(|(value, _)| value.contains("Non-text output is not displayed here"))
    );
}
