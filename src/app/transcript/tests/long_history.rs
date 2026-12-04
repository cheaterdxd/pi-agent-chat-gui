use super::*;

#[test]
fn ten_thousand_variable_rows_skip_offscreen_widgets_and_keep_navigation_and_idle_behavior() {
    let (ctx, mut app) = fixture();
    app.sessions[0].messages = (0..10_000)
        .map(|index| {
            Message::new(
                index % 2 == 0,
                format!(
                    "Long history row {index}: Nội dung tổng hợp.\n{}",
                    "Variable height.\n".repeat(index % 7)
                ),
            )
        })
        .collect();
    let _ = step(&ctx, &mut app, SIZE, vec![]);
    let _ = step(&ctx, &mut app, SIZE, vec![]);
    let probe = step(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.transcript_layout.len(), 10_000);
    assert!(app.transcript_layout.skipped > 9_950);
    assert!(app.transcript_layout.measured < 50);
    assert_eq!(state(&app).intent, Intent::Following);
    ctx.memory_mut(|memory| memory.request_focus(probe.id.with("keyboard")));
    let _ = step(&ctx, &mut app, SIZE, key(Key::Home));
    for _ in 0..3 {
        let _ = step(&ctx, &mut app, SIZE, vec![]);
    }
    assert_eq!(state(&app).intent, Intent::Reading);
    assert!(state(&app).offset < 1.0);
    let probe = step(&ctx, &mut app, SIZE, vec![]);
    assert!(
        probe
            .rect
            .intersects(text_rect(&probe.output, &app.sessions[0].messages[0].text))
    );
    assert!(app.transcript_layout.skipped > 9_950);
    assert!(
        probe.output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            > Duration::from_secs(10)
    );
    let _ = step(&ctx, &mut app, SIZE, key(Key::End));
    for _ in 0..3 {
        let _ = step(&ctx, &mut app, SIZE, vec![]);
    }
    assert_eq!(state(&app).intent, Intent::Following);
    assert!(app.transcript_layout.skipped > 9_950);
    assert_eq!(app.sessions[0].messages.len(), 10_000);
}

#[test]
fn focused_copy_response_keeps_keyboard_focus_after_its_row_leaves_the_viewport() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    let message = app.sessions[0].messages.last().unwrap();
    let expected = message.text.clone();
    let id = theme::icon_id(&format!(
        "copy-response-{}-{}",
        app.sessions[0].id, message.id
    ));
    ctx.memory_mut(|memory| memory.request_focus(id));
    let _ = step(&ctx, &mut app, SIZE, vec![]);
    wheel(&ctx, &mut app, SIZE, 1800.0);
    assert_eq!(ctx.memory(|memory| memory.focused()), Some(id));
    let copied = step(&ctx, &mut app, SIZE, key(Key::Enter));
    assert!(app.transcript_layout.skipped > 0);
    assert!(
        copied
            .output
            .platform_output
            .commands
            .iter()
            .any(|command| {
                matches!(command, egui::OutputCommand::CopyText(value) if value == &expected)
            })
    );
}

#[test]
fn same_byte_length_offscreen_replacement_remeasures_and_compensates_the_reading_anchor() {
    let (ctx, mut app) = fixture();
    app.sessions[0].messages[0].text = "X".repeat(512);
    let _ = settle(&ctx, &mut app, SIZE);
    wheel(&ctx, &mut app, SIZE, 500.0);
    let before = state(&app).clone();
    assert!(before.offset > 1000.0);
    // Same ID and byte length, very different line wrapping.
    app.sessions[0].messages[0].text = "\n".repeat(512);
    let _ = settle(&ctx, &mut app, SIZE);
    assert_anchor(&before, state(&app));
    assert!(state(&app).offset > before.offset + 1000.0);
    assert_eq!(state(&app).intent, Intent::Reading);
}

#[test]
fn layout_metadata_has_a_hard_cap_and_reclaims_removed_rows() {
    let ctx = egui::Context::default();
    let mut cache = LayoutCache::default();
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            cache.begin(ui, "synthetic");
            for id in 0..(layout::MAX_CACHED_ROWS * 2) as u64 {
                cache.measured(id, id, 42.0);
            }
            cache.finish();
            assert_eq!(cache.len(), layout::MAX_CACHED_ROWS);
            cache.begin(ui, "synthetic");
            assert_eq!(cache.height(7, 7), Some(42.0));
            cache.finish();
            assert_eq!(cache.len(), 1);
            assert_eq!(cache.height(8, 8), None);
            cache.measured(u64::MAX, 0, f32::NAN);
            cache.measured(u64::MAX - 1, 0, f32::INFINITY);
            assert_eq!(cache.len(), 1);
            cache.begin(ui, "different-session");
            assert_eq!(cache.len(), 0);
        });
    });
}

#[test]
fn theme_scale_width_and_session_changes_invalidate_height_metadata() {
    let (ctx, mut app) = fixture();
    let _ = settle(&ctx, &mut app, SIZE);
    assert!(app.transcript_layout.skipped > 0);
    app.dark = !app.dark;
    theme::apply(&ctx, app.dark);
    ctx.style_mut(|style| style.animation_time = 0.0);
    let _ = step(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.transcript_layout.measured, 48);
    let _ = settle(&ctx, &mut app, SIZE);
    ctx.set_pixels_per_point(1.5);
    let _ = step(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.transcript_layout.measured, 48);
    let _ = settle(&ctx, &mut app, SIZE);
    let narrow = Vec2::new(520.0, 500.0);
    let _ = step(&ctx, &mut app, narrow, vec![]);
    assert_eq!(app.transcript_layout.measured, 48);
    let mut other = Session::empty();
    other.id = "different-stable-session".into();
    other.messages = app.sessions[0].messages[..12].to_vec();
    app.sessions.push(other);
    app.active = app.sessions.len() - 1;
    let _ = step(&ctx, &mut app, narrow, vec![]);
    assert_eq!(app.transcript_layout.measured, 12);
    assert_eq!(app.transcript_layout.len(), 12);
}

#[test]
fn large_collapsed_tool_updates_do_not_relayout_unchanged_offscreen_messages() {
    let (ctx, mut app) = fixture();
    app.sessions[0].tools = (0..64)
        .map(|index| ToolRun {
            id: format!("large-tool-{index}"),
            name: format!("synthetic-{index}"),
            output: "LARGE COLLAPSED OUTPUT MUST STAY CLOSED.\n".repeat(6_000),
            finished: true,
            ..Default::default()
        })
        .collect();
    let _ = settle(&ctx, &mut app, SIZE);
    assert_eq!(app.transcript_layout.measured, 0);
    for tool in &mut app.sessions[0].tools {
        tool.output.push_str("Stream update to collapsed output.");
    }
    let probe = step(&ctx, &mut app, SIZE, vec![]);
    assert_eq!(app.transcript_layout.measured, 0);
    assert_eq!(app.transcript_layout.skipped, 48);
    assert!(
        probe
            .rect
            .intersects(text_rect(&probe.output, "Tool: synthetic-63"))
    );
    assert!(
        probe.output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            > Duration::from_secs(10)
    );
}
