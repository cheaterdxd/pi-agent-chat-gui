use super::*;
use crate::app::tests::{frame, painted_text};

fn image() -> ClipboardImage {
    image_paste::encode_rgba(240, 120, [15, 120, 220, 255].repeat(240 * 120)).unwrap()
}

#[test]
fn asynchronous_paste_stays_with_original_session_and_discards_deleted_session() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    let first = app.sessions[0].id.clone();
    app.image_paste_pending = Some(first.clone());
    app.new_session();
    assert!(!app.active_image_paste_pending());
    app.autocomplete.open = true;
    app.notice = "B foreground notice".into();
    app.receive_image_paste(
        &ctx,
        ResultImage {
            session_id: first.clone(),
            result: Ok(image()),
        },
    );
    assert!(app.image_paste_pending.is_none());
    assert!(
        app.autocomplete.open,
        "background paste must not dismiss B's completion"
    );
    assert_eq!(app.notice, "B foreground notice");
    assert_eq!(app.composer_images[&first].len(), 1);
    assert!(
        !app.composer_images
            .contains_key(&app.sessions[app.active].id)
    );
    app.delete_session(&first).unwrap();
    assert!(!app.composer_images.contains_key(&first));
    app.image_paste_pending = Some(first.clone());
    app.receive_image_paste(
        &ctx,
        ResultImage {
            session_id: first,
            result: Ok(image()),
        },
    );
    assert!(app.composer_images.is_empty());
    assert!(app.image_paste_pending.is_none());
}

#[test]
fn preparation_failure_and_stale_result_preserve_existing_images() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    let id = app.sessions[0].id.clone();
    app.add_composer_image(&ctx, id.clone(), image()).unwrap();
    app.image_paste_pending = Some(id.clone());
    app.receive_image_paste(
        &ctx,
        ResultImage {
            session_id: "stale-session".into(),
            result: Ok(image()),
        },
    );
    assert_eq!(app.image_paste_pending.as_ref(), Some(&id));
    app.receive_image_paste(
        &ctx,
        ResultImage {
            session_id: id.clone(),
            result: Err("Synthetic unreadable clipboard".into()),
        },
    );
    assert_eq!(app.composer_images[&id].len(), 1);
    assert!(app.image_paste_pending.is_none());
    assert!(app.notice.contains("Synthetic unreadable"));
}

#[test]
fn drafts_enforce_per_message_and_global_memory_limits() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    let first = app.sessions[0].id.clone();
    let mut large = image();
    large.png.resize(image_paste::MAX_TOTAL_IMAGE_BYTES, 0);
    app.add_composer_image(&ctx, first.clone(), large).unwrap();
    assert!(
        app.add_composer_image(&ctx, first.clone(), image())
            .unwrap_err()
            .contains("combined PNG limit")
    );
    app.composer_images.clear();
    for _ in 0..image_paste::MAX_DRAFT_IMAGES / image_paste::MAX_IMAGES {
        let id = app.sessions[app.active].id.clone();
        for _ in 0..image_paste::MAX_IMAGES {
            app.add_composer_image(&ctx, id.clone(), image()).unwrap();
        }
        assert!(
            app.add_composer_image(&ctx, id, image())
                .unwrap_err()
                .contains("no more than")
        );
        app.new_session();
    }
    let active = app.sessions[app.active].id.clone();
    assert!(
        app.add_composer_image(&ctx, active.clone(), image())
            .unwrap_err()
            .contains("memory is full")
    );
    let image_id = app.composer_images[&first][0].id;
    app.remove_composer_images(&first, &[image_id]);
    app.add_composer_image(&ctx, active, image()).unwrap();
}

#[test]
fn image_shortcut_requires_current_composer_focus_without_overlays() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    let size = Vec2::new(960.0, 680.0);
    theme::load_font(&ctx);
    let _ = frame(&ctx, &mut app, size, vec![]);
    let (_, input) = app.composer_input.clone().unwrap();
    ctx.memory_mut(|memory| memory.request_focus(input));
    assert!(app.composer_image_shortcut_enabled(&ctx));
    app.settings = true;
    assert!(!app.composer_image_shortcut_enabled(&ctx));
    app.settings = false;
    app.palette.open = true;
    assert!(!app.composer_image_shortcut_enabled(&ctx));
    app.palette.open = false;
    app.live
        .push_dialog(serde_json::json!({"method":"input", "id":"synthetic-dialog"}))
        .unwrap();
    assert!(!app.composer_image_shortcut_enabled(&ctx));
    app.live.dialog = None;
    ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("other-text-field")));
    assert!(!app.composer_image_shortcut_enabled(&ctx));
    ctx.memory_mut(|memory| memory.request_focus(input));
    app.new_session();
    assert!(!app.composer_image_shortcut_enabled(&ctx));
}

#[test]
fn four_thumbnails_keep_chat_controls_visible_and_remove_with_keyboard() {
    for dark in [false, true] {
        for size in [Vec2::new(860.0, 620.0), Vec2::new(1440.0, 900.0)] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            theme::apply(&ctx, dark);
            let mut app = HarnessApp::live(&ctx);
            app.dark = dark;
            let id = app.sessions[0].id.clone();
            for _ in 0..4 {
                app.add_composer_image(&ctx, id.clone(), image()).unwrap();
            }
            let text = painted_text(&ctx, &mut app, size, vec![]);
            let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for label in [
                "Message agent",
                "Send to PI",
                "Images aren't saved when you close PI GUI.",
            ] {
                let rect = text
                    .iter()
                    .find(|(value, _)| value == label)
                    .unwrap_or_else(|| panic!("missing {label}"))
                    .1;
                assert!(viewport.contains_rect(rect), "{label}: {rect:?}, {size:?}");
            }
            let key = theme::icon_id(&format!("remove-image-{}", app.composer_images[&id][0].id));
            assert!(viewport.contains_rect(ctx.read_response(key).unwrap().rect));
            ctx.memory_mut(|memory| memory.request_focus(key));
            let _ = frame(
                &ctx,
                &mut app,
                size,
                vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(app.composer_images[&id].len(), 3);
        }
    }
}
