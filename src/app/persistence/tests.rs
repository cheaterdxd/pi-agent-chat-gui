use super::*;
use crate::workspace::tests::{Temp, sample, wait_unlocked};
use std::{fs, io, sync::mpsc, thread};

#[test]
fn organization_roundtrips_by_id_while_unseen_error_and_search_restart_empty() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    app.new_session();
    let id = app.sessions[0].id.clone();
    app.sessions[0].pinned = true;
    app.sessions[0].archived = true;
    app.sessions[0].unseen = true;
    app.sessions[0].last_run_error = true;
    app.sessions[0].draft = "Archived draft 😀".into();
    app.session_list.query = "runtime filter".into();
    app.workspace_changed();
    app.flush_workspace(true);
    pump(&mut app, &ctx, |app| {
        app.persistence.as_ref().unwrap().saved()
    });
    let mut saved = Snapshot::decode(&fs::read(temp.0.join("workspace.json")).unwrap()).unwrap();
    saved.sessions.reverse();
    let mut restored = HarnessApp::live(&ctx);
    restored.restore_workspace(&saved, &ctx).unwrap();
    let session = restored
        .sessions
        .iter()
        .find(|session| session.id == id)
        .unwrap();
    assert!(session.pinned && session.archived);
    assert!(!session.unseen && !session.last_run_error);
    assert_eq!(session.draft, "Archived draft 😀");
    assert!(restored.session_list.query.is_empty());
    assert!(!restored.live.connected());
    let encoded = serde_json::to_string(&saved).unwrap();
    for excluded in ["unseen", "last_run_error", "runtime filter"] {
        assert!(!encoded.contains(excluded));
    }
}

#[test]
fn management_and_import_roundtrip_with_locked_default_title_and_disconnected_restore() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    let original = app.sessions[0].id.clone();
    let source = app.projects[0].id.clone();
    app.rename_session(&original, "New session").unwrap();
    app.sessions[0].draft = "Original draft 😀".into();
    app.editing_project = None;
    app.project_name = "Target".into();
    app.project_folder = temp.0.join("original-cwd").to_string_lossy().into();
    app.save_project();
    let target = app.projects[app.project_id()].id.clone();
    let blank = app.sessions[app.active].id.clone();
    let pi = temp.0.join("pi-owned.jsonl");
    fs::write(
        &pi,
        "PI-owned sentinel; never parsed or changed by metadata operations",
    )
    .unwrap();
    let candidate = crate::session_discovery::Candidate {
        path: pi.to_string_lossy().into(),
        folder: temp.0.to_string_lossy().into(),
        title: "Imported conversation".into(),
        timestamp: "2026-12-03".into(),
        linked: false,
    };
    app.import_sessions(&target, &[candidate]).unwrap();
    app.move_session(&original, &target).unwrap();
    app.delete_session(&blank).unwrap();
    app.delete_project(&source).unwrap();
    app.workspace_changed();
    app.flush_workspace(true);
    pump(&mut app, &ctx, |app| {
        app.persistence.as_ref().unwrap().saved()
    });
    let bytes = fs::read(temp.0.join("workspace.json")).unwrap();
    let saved = Snapshot::decode(&bytes).unwrap();
    assert_eq!(saved.version, 3);
    assert_eq!(saved.projects.len(), 1);
    assert_eq!(saved.sessions.len(), 2);
    drop(app);
    wait_unlocked(&temp.0);
    let mut restored = attach(&ctx, &temp.0);
    let index = restored
        .sessions
        .iter()
        .position(|session| session.id == original)
        .unwrap();
    assert_eq!(restored.sessions[index].title, "New session");
    assert!(restored.sessions[index].title_locked);
    assert_eq!(restored.sessions[index].draft, "Original draft 😀");
    let imported = restored
        .sessions
        .iter()
        .find(|session| session.pi_file.is_some())
        .unwrap();
    assert_eq!(imported.title, "Imported conversation");
    assert_eq!(imported.folder, temp.0.to_string_lossy());
    assert!(imported.title_locked && imported.messages.is_empty() && imported.queue.is_empty());
    assert!(!restored.live.connected() && restored.running.is_none());
    assert_eq!(
        fs::read_to_string(pi).unwrap(),
        "PI-owned sentinel; never parsed or changed by metadata operations"
    );
    restored.active = index;
    restored.preview = true; // Exercise the first-message naming rule without PI/model execution.
    restored.submit();
    assert_eq!(restored.sessions[index].title, "New session");
    for excluded in ["messages", "transcript", "queue", "catalog"] {
        assert!(!String::from_utf8_lossy(&bytes).contains(&format!("\"{excluded}\"")));
    }
}

fn pump(app: &mut HarnessApp, ctx: &egui::Context, predicate: impl Fn(&HarnessApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        app.poll_workspace(ctx);
        app.tick_workspace(ctx);
        if predicate(app) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "workspace app deadline: {}",
            app.workspace_status()
        );
        thread::sleep(Duration::from_millis(5));
    }
}
fn attach(ctx: &egui::Context, directory: &std::path::Path) -> HarnessApp {
    let mut app = HarnessApp::live(ctx).with_workspace_directory(ctx, Ok(directory.into()));
    pump(&mut app, ctx, |app| !app.workspace_loading());
    app
}
fn frame(ctx: &egui::Context, app: &mut HarnessApp, width: f32, height: f32) -> egui::FullOutput {
    theme::load_font(ctx);
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, height),
            )),
            ..Default::default()
        },
        |ctx| {
            app.workspace_close_screen(ctx);
        },
    )
}

fn click_close_action(ctx: &egui::Context, app: &mut HarnessApp, label: &str) {
    fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
            _ => None,
        }
    }
    let output = frame(ctx, app, 860.0, 620.0);
    let pos = output
        .shapes
        .iter()
        .find_map(|s| find(&s.shape, label))
        .expect("close action is visible");
    let mut events = vec![egui::Event::PointerMoved(pos)];
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(860.0, 620.0),
            )),
            events,
            ..Default::default()
        },
        |ctx| app.workspace_close_screen(ctx),
    );
}

#[test]
fn restore_resolves_stable_ids_after_reordering_and_stays_disconnected() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.new_session();
    app.sessions[0].draft = "Bản nháp một".into();
    app.sessions[1].draft = "Bản nháp hai".into();
    app.new_project_form();
    app.project_name = "Dự án hai".into();
    app.project_folder = temp.0.to_string_lossy().into_owned();
    app.save_project();
    let active_id = app.sessions[app.active].id.clone();
    let active_project = app.projects[app.project_id()].id.clone();
    app.sessions[app.active].draft = "Bản nháp ba\nKhông tự chạy".into();
    app.sessions[app.active].pi_file = Some(
        temp.0
            .join("missing-pi-session.jsonl")
            .to_string_lossy()
            .into_owned(),
    );
    app.sessions[app.active]
        .recovered
        .push("Khôi phục thủ công".into());
    app.dark = true;
    app.navigation_open = false;
    app.pi_path = "D:/Portable PI/pi.exe".into();
    app.launch_read_only = false;
    let mut saved = app.workspace_snapshot();
    saved.projects.reverse();
    saved.sessions.reverse();
    let mut restored = HarnessApp::live(&ctx);
    restored.restore_workspace(&saved, &ctx).unwrap();
    assert_eq!(restored.sessions[restored.active].id, active_id);
    assert_eq!(restored.projects[restored.project_id()].id, active_project);
    assert_eq!(
        restored.sessions[restored.active].draft,
        "Bản nháp ba\nKhông tự chạy"
    );
    assert_eq!(
        restored.sessions[restored.active].recovered,
        vec!["Khôi phục thủ công"]
    );
    assert!(restored.dark && !restored.navigation_open && !restored.inspector);
    assert_eq!(restored.pi_path, "D:/Portable PI/pi.exe");
    assert!(!restored.live.read_only);
    assert_eq!(restored.live.phase, live::Phase::Offline);
    assert!(!restored.live.connected());
    assert_eq!(restored.mode, SendMode::Message);
    assert!(restored.running.is_none());
    for project in &restored.projects {
        assert_eq!(
            restored.sessions[project.last_session].project,
            restored
                .projects
                .iter()
                .position(|p| p.id == project.id)
                .unwrap()
        );
    }
    assert!(
        restored
            .sessions
            .iter()
            .all(|s| s.messages.is_empty() && s.queue.is_empty() && s.tools.is_empty())
    );
    let draft = restored.sessions[restored.active].draft.clone();
    restored.submit_live();
    assert_eq!(restored.sessions[restored.active].draft, draft);
    assert!(!restored.live.connected());
}

#[test]
fn snapshot_excludes_pi_history_images_queue_usage_credentials_and_catalog() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.sessions[0]
        .messages
        .push(Message::new(false, "private transcript sentinel"));
    app.sessions[0].queue.push("queued command sentinel".into());
    app.providers[0].key_env = "credential sentinel".into();
    app.profiles[0].instructions = "profile instructions sentinel".into();
    app.sessions[0].live_model = Some("live model sentinel".into());
    app.transcripts
        .insert("reading state sentinel".into(), Default::default());
    let image = crate::image_paste::encode_rgba(1, 1, vec![20, 40, 60, 255]).unwrap();
    let image_payload = image.base64.clone();
    let texture = ctx.load_texture(
        "synthetic image sentinel",
        image.thumbnail,
        Default::default(),
    );
    app.composer_images.insert(
        app.sessions[0].id.clone(),
        vec![ComposerImage {
            id: 1,
            width: 1,
            height: 1,
            png: std::sync::Arc::from(image.png),
            base64: std::sync::Arc::from(image.base64),
            texture,
        }],
    );
    app.image_paste_pending = Some("clipboard preparation sentinel".into());
    let bytes = serde_json::to_string(&app.workspace_snapshot()).unwrap();
    for excluded in [
        image_payload.as_str(),
        "composer_images",
        "image_paste",
        "clipboard preparation sentinel",
        "private transcript sentinel",
        "reading state sentinel",
        "transcripts",
        "transcript_layout",
        "queued command sentinel",
        "credential sentinel",
        "profile instructions sentinel",
        "live model sentinel",
        "contextUsage",
        "diagnostics",
        "messages",
        "queue",
        "models",
    ] {
        assert!(
            !bytes.contains(excluded),
            "unexpected persisted PI data: {excluded}"
        );
    }
    let snapshot = Snapshot::decode(bytes.as_bytes()).unwrap();
    let mut restored = HarnessApp::live(&ctx);
    restored.restore_workspace(&snapshot, &ctx).unwrap();
    assert!(restored.composer_images.is_empty());
    assert!(restored.image_paste_pending.is_none());
    assert!(!restored.live.connected() && restored.running.is_none());
}

#[test]
fn demo_never_opens_the_live_storage_directory() {
    let temp = Temp::new();
    let path = temp.0.join("not-created");
    let ctx = egui::Context::default();
    let mut app = HarnessApp::new(&ctx).with_workspace_directory(&ctx, Ok(path.clone()));
    app.sessions[0].draft = "demo draft".into();
    app.workspace_changed();
    app.flush_workspace(true);
    assert!(app.persistence.is_none());
    assert!(!path.exists());
}

#[test]
fn close_immediately_after_typing_flushes_latest_draft_before_exit_and_restart() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    app.sessions[0].draft = "Đóng ngay sau khi gõ — giữ nguyên!".into();
    let id = app.sessions[0].id.clone();
    app.workspace_changed();
    app.begin_workspace_close(&ctx);
    assert!(app.workspace_closing());
    assert!(!app.workspace_allow_close());
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    let _ = frame(&ctx, &mut app, 860.0, 620.0);
    assert!(app.workspace_allow_close());
    drop(app);
    wait_unlocked(&temp.0);
    let restored = attach(&ctx, &temp.0);
    assert_eq!(restored.sessions[restored.active].id, id);
    assert_eq!(
        restored.sessions[restored.active].draft,
        "Đóng ngay sau khi gõ — giữ nguyên!"
    );
    assert!(!restored.live.connected());
    assert!(restored.sessions[0].messages.is_empty());
}

#[test]
fn session_switch_flushes_without_waiting_for_the_typing_debounce() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    app.sessions[0].draft = "draft before switch".into();
    app.workspace_changed();
    app.new_session();
    let active = app.sessions[app.active].id.clone();
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    let saved = Snapshot::decode(&fs::read(temp.0.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(saved.sessions[0].draft, "draft before switch");
    assert_eq!(saved.active_session, active);
}

#[test]
fn delayed_save_ack_cannot_mark_a_newer_draft_as_saved_or_replace_it() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let (entered, wait_entered) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let worker = Worker::start_with(temp.0.clone(), ctx.clone(), move |s| {
        if s.revision == 1 {
            entered.send(()).unwrap();
            gate.recv_timeout(Duration::from_secs(5))
                .map_err(io::Error::other)?;
        }
        Ok(())
    })
    .unwrap();
    let mut persistence = Persistence::new(Err("unused".into()), &ctx);
    persistence.worker = Some(worker);
    persistence.read_only = false;
    persistence.loading = true;
    persistence.error = None;
    let mut app = HarnessApp::live(&ctx);
    app.persistence = Some(persistence);
    pump(&mut app, &ctx, |a| !a.workspace_loading());
    app.sessions[0].draft = "older".into();
    app.workspace_changed();
    app.flush_workspace(false);
    wait_entered.recv_timeout(Duration::from_secs(5)).unwrap();
    app.sessions[0].draft = "newest draft still typing".into();
    app.workspace_changed();
    release.send(()).unwrap();
    pump(&mut app, &ctx, |a| {
        a.persistence.as_ref().unwrap().saved == 1
    });
    assert!(!app.persistence.as_ref().unwrap().saved());
    assert_eq!(app.sessions[0].draft, "newest draft still typing");
    app.flush_workspace(false);
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    let saved = Snapshot::decode(&fs::read(temp.0.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(saved.revision, 2);
    assert_eq!(saved.sessions[0].draft, "newest draft still typing");
}

#[test]
fn failed_save_stays_visible_and_retry_saves_current_draft_in_both_themes() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = attach(&ctx, &temp.0);
    app.flush_workspace(true);
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    fs::create_dir(temp.0.join("workspace.json.tmp")).unwrap();
    app.sessions[0].draft = "draft during disk failure".into();
    app.workspace_changed();
    app.flush_workspace(false);
    pump(&mut app, &ctx, |a| a.workspace_attention());
    assert_eq!(app.workspace_status(), "GUI save unavailable");
    app.notice = "An unrelated PI event must not hide storage failure".into();
    assert!(app.workspace_attention());
    for dark in [false, true] {
        app.dark = dark;
        theme::apply(&ctx, dark);
        app.begin_workspace_close(&ctx);
        let _ = frame(&ctx, &mut app, 860.0, 620.0);
        assert!(!app.workspace_allow_close());
    }
    fs::remove_dir(temp.0.join("workspace.json.tmp")).unwrap();
    app.sessions[0].draft = "newest draft on retry".into();
    app.workspace_changed();
    click_close_action(&ctx, &mut app, "Retry saving");
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    assert!(!app.workspace_attention());
    let saved = Snapshot::decode(&fs::read(temp.0.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(saved.sessions[0].draft, "newest draft on retry");
}

#[test]
fn corrupt_storage_is_read_only_and_keeps_unsaved_input_without_overwriting_original() {
    let temp = Temp::new();
    fs::write(temp.0.join("workspace.json"), b"corrupt data").unwrap();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    assert!(app.workspace_attention());
    app.sessions[0].draft = "still editable but unsaved".into();
    app.workspace_changed();
    app.flush_workspace(true);
    app.poll_workspace(&ctx);
    assert_eq!(
        fs::read(temp.0.join("workspace.json")).unwrap(),
        b"corrupt data"
    );
    assert_eq!(app.sessions[0].draft, "still editable but unsaved");
    assert!(!app.live.connected());
    app.begin_workspace_close(&ctx);
    let _ = frame(&ctx, &mut app, 960.0, 680.0);
    assert!(!app.workspace_allow_close());
    click_close_action(&ctx, &mut app, "Keep app open");
    assert!(!app.workspace_closing());
    app.begin_workspace_close(&ctx);
    click_close_action(&ctx, &mut app, "Close without waiting for save");
    assert!(app.workspace_allow_close());
    assert_eq!(
        fs::read(temp.0.join("workspace.json")).unwrap(),
        b"corrupt data"
    );
}

#[test]
fn continuous_typing_has_a_flush_deadline_and_invalid_restore_is_all_or_nothing() {
    let temp = Temp::new();
    let ctx = egui::Context::default();
    let mut app = attach(&ctx, &temp.0);
    let before = app.workspace_snapshot();
    let mut invalid = sample(&temp.0);
    invalid.settings.pi_path = "must not partially apply".into();
    invalid.active_session = "missing".into();
    assert!(app.restore_workspace(&invalid, &ctx).is_err());
    assert_eq!(app.workspace_snapshot(), before);
    app.sessions[0].draft = "continuous typing".into();
    app.persistence.as_mut().unwrap().dirty_since = Some(Instant::now() - MAX_DIRTY);
    app.workspace_changed();
    assert!(app.persistence.as_ref().unwrap().due.unwrap() <= Instant::now());
    app.tick_workspace(&ctx);
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    let saved = Snapshot::decode(&fs::read(temp.0.join("workspace.json")).unwrap()).unwrap();
    assert_eq!(saved.sessions[0].draft, "continuous typing");
}

#[test]
fn close_during_async_load_saves_restored_state_and_missing_pi_file_never_starts_pi() {
    let temp = Temp::new();
    let mut saved = sample(&temp.0);
    saved.sessions[0].pi_file = Some(temp.0.join("missing.jsonl").to_string_lossy().into_owned());
    fs::write(
        temp.0.join("workspace.json"),
        serde_json::to_vec(&saved).unwrap(),
    )
    .unwrap();
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx).with_workspace_directory(&ctx, Ok(temp.0.clone()));
    app.begin_workspace_close(&ctx);
    pump(&mut app, &ctx, |a| a.persistence.as_ref().unwrap().saved());
    assert_eq!(app.sessions[0].draft, saved.sessions[0].draft);
    assert!(app.workspace_closing());
    app.persistence.as_mut().unwrap().closing = false;
    app.connect_live(&ctx);
    let deadline = Instant::now() + Duration::from_secs(8);
    while app.live.phase != live::Phase::Error {
        app.poll_live(&ctx);
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(app.live.pid.is_none());
    assert!(app.live.error.contains("missing or inaccessible"));
    assert_eq!(app.sessions[0].draft, saved.sessions[0].draft);
}
