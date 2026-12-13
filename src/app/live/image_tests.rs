use super::super::*;
use super::tests::{fake_app, pump};

fn attach(app: &mut HarnessApp, id: u64) -> String {
    let image =
        crate::image_paste::encode_rgba(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
    attach_image(app, id, image)
}

fn attach_image(
    app: &mut HarnessApp,
    id: u64,
    image: crate::image_paste::ClipboardImage,
) -> String {
    let payload = image.base64.clone();
    let texture = egui::Context::default().load_texture(
        format!("test-image-{id}"),
        image.thumbnail,
        egui::TextureOptions::LINEAR,
    );
    app.composer_images
        .entry(app.sessions[0].id.clone())
        .or_default()
        .push(ComposerImage {
            id,
            width: image.width,
            height: image.height,
            png: std::sync::Arc::from(image.png),
            base64: std::sync::Arc::from(image.base64),
            texture,
        });
    payload
}

#[test]
fn image_prompt_sends_actual_png_payload_and_keeps_transcript_marker() {
    let mut app = fake_app("images");
    app.sessions[0].draft = "Describe this synthetic image".into();
    let payload = attach(&mut app, 1);
    app.submit_live();
    pump(&mut app, |app| {
        app.live.ready() && app.sessions[0].messages.len() >= 2
    });
    assert_eq!(app.sessions[0].messages[0].image_count, 1);
    assert!(app.sessions[0].messages[0].user);
    assert!(app.composer_images.is_empty());
    assert!(
        app.sessions[0].messages[1]
            .text
            .contains("1 image(s); mime=image/png")
    );
    assert!(
        app.sessions[0].messages[1]
            .text
            .contains(&format!("data={payload}"))
    );
}

#[test]
fn image_prompt_larger_than_one_mib_reaches_pi_with_its_original_payload() {
    let mut noise = 0x1234_5678_u32;
    let rgba = (0..640 * 480 * 4)
        .map(|_| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            noise as u8
        })
        .collect();
    let image = crate::image_paste::encode_rgba(640, 480, rgba).unwrap();
    assert!(image.png.len() > 1024 * 1024);
    let mut app = fake_app("images");
    let payload = attach_image(&mut app, 9, image);
    app.sessions[0].draft = "Describe this synthetic large image".into();
    app.submit_live();
    pump(&mut app, |app| {
        app.live.ready() && app.live.pending.is_empty() && app.sessions[0].messages.len() == 2
    });
    assert!(app.sessions[0].draft.is_empty());
    assert!(app.composer_images.is_empty());
    assert_eq!(app.sessions[0].messages[0].image_count, 1);
    assert!(
        app.sessions[0].messages[1]
            .text
            .contains(&format!("mime=image/png; data={payload}"))
    );
}

#[test]
fn oversize_image_prompt_preserves_draft_and_images_and_allows_a_manual_retry() {
    let mut app = fake_app("images");
    let payload = attach(&mut app, 10);
    let draft = "x".repeat(crate::pi::MAX_JSONL_RECORD_BYTES);
    app.sessions[0].draft = draft.clone();
    app.submit_live();
    assert!(app.live.ready());
    assert!(app.live.run_started.is_none());
    assert!(app.sessions[0].draft == draft);
    assert!(app.sessions[0].recovered.is_empty());
    assert!(app.sessions[0].messages.is_empty());
    assert_eq!(app.composer_images[&app.sessions[0].id][0].id, 10);
    assert_eq!(
        app.composer_images[&app.sessions[0].id][0].base64.as_ref(),
        payload
    );
    assert!(app.live.pending.is_empty());
    assert!(app.notice.contains("8 MiB"));

    app.sessions[0].draft = "Retry the preserved image with a shorter prompt".into();
    app.submit_live();
    pump(&mut app, |app| {
        app.live.ready() && app.live.pending.is_empty() && app.sessions[0].messages.len() == 2
    });
    assert!(app.composer_images.is_empty());
    assert_eq!(app.sessions[0].messages[0].image_count, 1);
    assert!(
        app.sessions[0].messages[1]
            .text
            .contains(&format!("data={payload}"))
    );
}

#[test]
fn image_only_prompt_has_a_nonempty_session_title() {
    let mut app = fake_app("images");
    attach(&mut app, 7);
    app.submit_live();
    pump(&mut app, |app| app.live.ready());
    assert!(app.composer_images.is_empty());
    assert_eq!(app.sessions[0].title, "Image message");
    assert!(app.sessions[0].title_locked);
    assert!(app.sessions[0].messages[0].text.is_empty());
    assert_eq!(app.sessions[0].messages[0].image_count, 1);
}

#[test]
fn failed_prompt_preserves_image_and_text_for_manual_retry() {
    let mut app = fake_app("reject");
    app.sessions[0].draft = "Synthetic rejected image prompt".into();
    let payload = attach(&mut app, 8);
    app.submit_live();
    pump(&mut app, |app| app.live.ready());
    let images = &app.composer_images[&app.sessions[0].id];
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].base64.as_ref(), payload);
    assert_eq!(
        app.sessions[0].recovered,
        ["Synthetic rejected image prompt"]
    );
    assert!(app.notice.contains("Fixture rejected input"));
    assert!(app.sessions[0].messages.is_empty());
}

#[test]
fn preparing_image_blocks_submission_without_losing_draft() {
    let mut app = fake_app("images");
    app.sessions[0].draft = "Wait for intended attachment".into();
    app.image_paste_pending = Some(app.sessions[0].id.clone());
    app.submit_live();
    assert!(app.live.ready());
    assert_eq!(app.sessions[0].draft, "Wait for intended attachment");
    assert!(app.live.run_started.is_none());
    assert!(
        !app.live
            .pending
            .values()
            .any(|pending| matches!(pending, live::Pending::Prompt { .. }))
    );
    assert!(app.notice.contains("preparation to finish"));
    app.image_paste_pending = None;
    attach(&mut app, 1);
    app.submit_live();
    pump(&mut app, |app| app.live.ready());
    assert_eq!(app.sessions[0].messages[0].image_count, 1);
}

#[test]
fn prompt_ack_clears_only_submitted_images_and_does_not_settle_run() {
    let mut app = fake_app("hold");
    let session = app.sessions[0].id.clone();
    attach(&mut app, 1);
    app.submit_live();
    attach(&mut app, 2); // Another paste completes while the prompt ACK is in flight.
    pump(&mut app, |app| {
        app.live.phase == live::Phase::Busy && app.live.pending.is_empty()
    });
    assert!(app.live.run_started.is_some());
    assert_eq!(app.composer_images[&session].len(), 1);
    assert_eq!(app.composer_images[&session][0].id, 2);
    app.sessions[0].draft = "Keep the next image".into();
    for mode in [SendMode::Message, SendMode::Steer, SendMode::FollowUp] {
        app.mode = mode;
        app.submit_live();
        assert_eq!(app.sessions[0].draft, "Keep the next image");
        assert_eq!(app.composer_images[&session][0].id, 2);
        assert!(app.notice.contains("while PI is idle"));
        assert!(app.live.pending.is_empty());
    }
}

#[test]
fn transport_crash_preserves_unsent_images_without_replaying() {
    let mut app = fake_app("crash");
    let payload = attach(&mut app, 1);
    app.sessions[0].draft = "Synthetic crash image".into();
    app.submit_live();
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(8);
    while app.live.phase != live::Phase::Error {
        app.poll_live(&ctx);
        assert!(Instant::now() < deadline, "fixture did not crash");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        app.composer_images[&app.sessions[0].id][0].base64.as_ref(),
        payload
    );
    assert_eq!(app.sessions[0].recovered, ["Synthetic crash image"]);
    assert!(app.live.run_started.is_none());
}
