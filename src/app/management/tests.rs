use super::*;
use crate::app::tests::{frame, painted_text};

fn workspace(ctx: &egui::Context) -> HarnessApp {
    let mut app = HarnessApp::live(ctx);
    app.project_name = "Project two".into();
    app.project_folder = std::env::temp_dir().to_string_lossy().into();
    app.editing_project = None;
    app.save_project();
    assert_eq!(app.projects.len(), 2);
    app
}
fn graph(app: &HarnessApp) {
    assert!(!app.projects.is_empty() && app.active < app.sessions.len());
    for (index, project) in app.projects.iter().enumerate() {
        assert_eq!(app.sessions[project.last_session].project, index);
        assert!(app.sessions.iter().any(|session| session.project == index));
    }
    assert!(
        app.sessions
            .iter()
            .all(|session| session.project < app.projects.len())
    );
    let ids: HashSet<_> = app.sessions.iter().map(|session| &session.id).collect();
    assert_eq!(ids.len(), app.sessions.len());
}

#[test]
fn moving_last_session_preserves_identity_draft_history_folder_and_pi_reference() {
    let ctx = egui::Context::default();
    let mut app = workspace(&ctx);
    let active = app.active;
    app.sessions[active].draft = "giữ nguyên\r\n😀".into();
    app.sessions[active].recovered = vec!["duplicate".into(), "duplicate".into()];
    app.sessions[active]
        .messages
        .push(Message::new(true, "history"));
    app.sessions[active].pi_file = Some("D:/synthetic/keep.jsonl".into());
    app.sessions[active].pinned = true;
    app.sessions[active].archived = true;
    let id = app.sessions[active].id.clone();
    let folder = app.sessions[active].folder.clone();
    let message = app.sessions[active].messages[0].id;
    let target = app.projects[0].id.clone();
    app.move_session(&id, &target).unwrap();
    let session = &app.sessions[app.active];
    assert_eq!(session.id, id);
    assert_eq!(session.project, 0);
    assert_eq!(session.folder, folder);
    assert_eq!(session.draft, "giữ nguyên\r\n😀");
    assert_eq!(session.pi_file.as_deref(), Some("D:/synthetic/keep.jsonl"));
    assert_eq!(session.messages[0].id, message);
    assert_eq!(session.recovered, ["duplicate", "duplicate"]);
    assert!(session.pinned && session.archived);
    assert_eq!(app.sessions.len(), 3); // Source project receives one blank session.
    graph(&app);
}

#[test]
fn deleting_active_and_inactive_sessions_repairs_last_references_without_losing_other_drafts() {
    let ctx = egui::Context::default();
    let mut app = workspace(&ctx);
    let keep = app.sessions[app.active].id.clone();
    app.sessions[app.active].draft = "keep this".into();
    app.new_session();
    let remove = app.sessions[app.active].id.clone();
    app.delete_session(&remove).unwrap();
    assert_eq!(app.sessions[app.active].id, keep);
    assert_eq!(app.sessions[app.active].draft, "keep this");
    let first = app.sessions[0].id.clone();
    app.delete_session(&first).unwrap(); // Other project's last session gets a new identity.
    assert_eq!(app.sessions[app.active].id, keep);
    assert_eq!(app.sessions[app.active].draft, "keep this");
    assert!(
        !app.sessions
            .iter()
            .any(|session| session.id == first || session.id == remove)
    );
    graph(&app);
}

#[test]
fn project_deletion_repairs_shifted_indices_keeps_survivors_and_refuses_the_last_project() {
    let ctx = egui::Context::default();
    let mut app = workspace(&ctx);
    let survivor = app.sessions[app.active].id.clone();
    app.sessions[app.active].draft = "survives".into();
    let delete = app.projects[0].id.clone();
    app.delete_project(&delete).unwrap();
    assert_eq!(app.sessions[app.active].id, survivor);
    assert_eq!(app.sessions[app.active].draft, "survives");
    assert_eq!(app.sessions[app.active].project, 0);
    let last = app.projects[0].id.clone();
    assert!(app.delete_project(&last).is_err());
    assert_eq!(app.projects.len(), 1);
    graph(&app);
    // Delete the active project in a separate workspace too.
    let mut app = workspace(&ctx);
    let delete = app.projects[app.project_id()].id.clone();
    app.delete_project(&delete).unwrap();
    graph(&app);
    assert!(!app.projects.iter().any(|project| project.id == delete));
}

#[test]
fn management_rejects_active_runs_connection_transitions_read_only_storage_and_stale_ids() {
    let ctx = egui::Context::default();
    let mut app = workspace(&ctx);
    let session = app.sessions[app.active].id.clone();
    let target = app.projects[0].id.clone();
    let title = app.sessions[app.active].title.clone();
    app.running = Some((app.active, Instant::now()));
    assert!(app.rename_session(&session, "Blocked").is_err());
    assert!(app.move_session(&session, &target).is_err());
    assert!(app.delete_session(&session).is_err());
    assert!(app.delete_project(&target).is_err());
    app.running = None;
    app.live.phase = live::Phase::Starting;
    assert!(app.delete_session(&session).is_err());
    app.live.phase = live::Phase::Offline;
    // The bridge's launch closure fails locally, so no child process or PI is started.
    app.live.bridge = Some(crate::pi::Bridge::start(
        1,
        || Err("synthetic launch refused".into()),
        ctx.clone(),
    ));
    app.live.phase = live::Phase::Ready;
    assert!(app.delete_project(&target).is_err());
    assert_eq!(app.sessions[app.active].title, title);
    drop(app.live.bridge.take());
    app.live.phase = live::Phase::Offline;
    assert!(app.rename_session("missing-id", "No").is_err());
    assert!(app.move_session(&session, "missing-project").is_err());
    let before = app.sessions.len();
    app = app.with_workspace_directory(&ctx, Err("synthetic storage unavailable".into()));
    assert!(app.workspace_read_only());
    assert!(app.delete_session(&session).is_err());
    assert_eq!(app.sessions.len(), before);
    graph(&app);
}

#[test]
fn renaming_before_first_prompt_survives_auto_title_and_rejects_invalid_names() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::new(&ctx);
    app.new_session();
    let id = app.sessions[app.active].id.clone();
    app.rename_session(&id, "  Ghi chú 😀  ").unwrap();
    app.sessions[app.active].draft = "Different prompt".into();
    app.submit();
    assert_eq!(app.sessions[app.active].title, "Ghi chú 😀");
    app.running = None;
    for name in ["", "  ", "bad\nname", "bad\0name", &"x".repeat(4097)] {
        assert!(app.rename_session(&id, name).is_err());
    }
    assert_eq!(app.sessions[app.active].title, "Ghi chú 😀");
}

#[test]
fn import_is_atomic_deduplicates_references_preserves_original_cwd_and_never_connects() {
    let ctx = egui::Context::default();
    let mut app = workspace(&ctx);
    let project = app.projects[0].id.clone();
    let active = app.sessions[app.active].id.clone();
    app.sessions[app.active].draft = "Existing draft".into();
    let cwd = std::env::temp_dir();
    let candidate = Candidate {
        path: cwd.join("synthetic-pi.jsonl").to_string_lossy().into(),
        folder: cwd.to_string_lossy().into(),
        title: "Imported 😀".into(),
        timestamp: "2026-12-03".into(),
        linked: false,
    };
    assert_eq!(
        app.import_sessions(&project, &[candidate.clone(), candidate.clone()])
            .unwrap(),
        1
    );
    assert_eq!(app.sessions[app.active].id, active);
    assert_eq!(app.sessions[app.active].draft, "Existing draft");
    let imported = app.sessions.last().unwrap();
    assert_eq!(imported.title, candidate.title);
    assert_eq!(imported.folder, candidate.folder);
    assert_eq!(imported.pi_file.as_deref(), Some(candidate.path.as_str()));
    assert!(imported.messages.is_empty() && imported.queue.is_empty());
    assert!(!app.live.connected() && app.running.is_none());
    assert!(
        app.import_sessions(&project, std::slice::from_ref(&candidate))
            .is_err()
    );
    let before = app.sessions.len();
    let mut valid = candidate.clone();
    valid.path = cwd.join("another.jsonl").to_string_lossy().into();
    let mut invalid = valid.clone();
    invalid.path = "relative.jsonl".into();
    assert!(app.import_sessions(&project, &[valid, invalid]).is_err());
    assert_eq!(app.sessions.len(), before);
    app.preview = true;
    assert!(app.import_sessions(&project, &[candidate]).is_err());
    app.open_import(0);
    assert!(app.management.is_none());
    graph(&app);
}

#[test]
fn management_dialogs_fit_narrow_and_wide_windows_in_both_themes_and_cancel_preserves_data() {
    for dark in [false, true] {
        for size in [Vec2::new(480.0, 620.0), Vec2::new(1440.0, 900.0)] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            theme::apply(&ctx, dark);
            let mut app = workspace(&ctx);
            app.dark = dark;
            let id = app.sessions[app.active].id.clone();
            app.sessions[app.active].draft = "Cancel keeps this 😀".into();
            let project = app.projects[0].id.clone();
            for dialog in [
                Dialog::Rename {
                    session: id.clone(),
                    name: "Name".into(),
                    focus: true,
                },
                Dialog::Move {
                    session: id.clone(),
                    project: project.clone(),
                },
                Dialog::DeleteSession(id.clone()),
                Dialog::DeleteProject(project.clone()),
            ] {
                app.open_management(dialog);
                let text = painted_text(&ctx, &mut app, size, vec![]);
                for (label, rect) in text.iter().filter(|(label, _)| label == "Cancel") {
                    assert!(
                        rect.min.x >= 0.0
                            && rect.max.x <= size.x
                            && rect.min.y >= 0.0
                            && rect.max.y <= size.y,
                        "{label} {rect:?} outside {size:?}"
                    );
                }
                assert!(text.iter().any(|(label, _)| label == "Cancel"));
                let _ = frame(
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
                assert!(app.management.is_none());
                assert_eq!(app.sessions[app.active].id, id);
                assert_eq!(app.sessions[app.active].draft, "Cancel keeps this 😀");
            }
            app.open_import(0);
            let text = painted_text(&ctx, &mut app, size, vec![]);
            for label in [
                "Import PI conversations",
                "Scan locations",
                "Import selected (0)",
                "Cancel",
            ] {
                let (_, rect) = text
                    .iter()
                    .find(|(text, _)| text == label)
                    .unwrap_or_else(|| panic!("Missing {label}"));
                assert!(
                    rect.min.y >= 0.0 && rect.max.y <= size.y,
                    "{label}: {rect:?}"
                );
            }
            assert!(
                matches!(&app.management, Some(Dialog::Import(import)) if import.job.is_none() && !import.scanned)
            );
        }
    }
}

#[test]
fn import_pages_keep_selections_filter_results_and_require_an_explicit_source() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = workspace(&ctx);
    app.open_import(0);
    let Some(Dialog::Import(import)) = &mut app.management else {
        panic!("Missing import dialog");
    };
    import.roots.clear();
    import.use_defaults = false;
    import.scanned = true;
    import.report.candidates = (0..61)
        .map(|index| Candidate {
            path: format!("D:/synthetic-pi-sessions/{index}.jsonl"),
            folder: "D:/synthetic-cwd".into(),
            title: format!("Conversation {index}"),
            timestamp: "2026-12-03".into(),
            linked: index == 60,
        })
        .collect();
    import
        .selected
        .insert(import.report.candidates[0].path.clone());
    click_label(&ctx, &mut app, "Next page");
    let Some(Dialog::Import(import)) = &mut app.management else {
        panic!("Missing import dialog");
    };
    assert_eq!(import.page, 1);
    assert_eq!(import.selected.len(), 1);
    import.query = "Conversation 60".into();
    let text = painted_text(&ctx, &mut app, Vec2::new(860.0, 620.0), vec![]);
    assert!(text.iter().any(|(text, _)| text == "Conversation 60"));
    assert!(!text.iter().any(|(text, _)| text == "Conversation 30"));
    click_label(&ctx, &mut app, "Conversation 60");
    click_label(&ctx, &mut app, "Scan locations");
    let Some(Dialog::Import(import)) = &app.management else {
        panic!("Missing import dialog");
    };
    assert!(import.job.is_none());
    assert_eq!(import.selected.len(), 1);
    assert_eq!(import.page, 0);
    assert!(import.error.contains("at least one source"));
}

fn click_label(ctx: &egui::Context, app: &mut HarnessApp, label: &str) {
    let size = Vec2::new(860.0, 620.0);
    let text = painted_text(ctx, app, size, vec![]);
    let position = text
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("Missing {label}"))
        .1
        .center();
    let mut events = vec![egui::Event::PointerMoved(position)];
    for pressed in [true, false] {
        events.push(egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    let _ = frame(ctx, app, size, events);
}

#[test]
fn delete_requires_explicit_confirmation_and_modal_blocks_palette_and_send_shortcuts() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = workspace(&ctx);
    let active = app.sessions[app.active].id.clone();
    app.sessions[app.active].draft = "Keep current draft".into();
    let delete = app.sessions[0].id.clone();
    app.open_management(Dialog::DeleteSession(delete.clone()));
    app.submit();
    let count = app.sessions.len();
    let _ = frame(
        &ctx,
        &mut app,
        Vec2::new(860.0, 620.0),
        vec![egui::Event::Key {
            key: egui::Key::K,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        }],
    );
    assert!(!app.palette.open && app.running.is_none());
    assert_eq!(app.sessions.len(), count);
    click_label(&ctx, &mut app, "Cancel");
    assert!(app.management.is_none());
    assert!(app.sessions.iter().any(|session| session.id == delete));
    app.open_management(Dialog::DeleteSession(delete.clone()));
    click_label(&ctx, &mut app, "Delete session");
    assert!(app.management.is_none());
    assert!(!app.sessions.iter().any(|session| session.id == delete));
    assert_eq!(app.sessions[app.active].id, active);
    assert_eq!(app.sessions[app.active].draft, "Keep current draft");
    graph(&app);
}

#[test]
fn rename_validation_is_visible_and_pointer_save_changes_only_the_named_session() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = workspace(&ctx);
    let id = app.sessions[0].id.clone();
    let active = app.sessions[app.active].id.clone();
    app.open_management(Dialog::Rename {
        session: id.clone(),
        name: "bad\nname".into(),
        focus: false,
    });
    click_label(&ctx, &mut app, "Save name");
    assert!(app.management.is_some());
    assert!(app.management_error.contains("single-line"));
    if let Some(Dialog::Rename { name, .. }) = &mut app.management {
        *name = "Tên session 😀".into();
    }
    click_label(&ctx, &mut app, "Save name");
    assert!(app.management.is_none());
    assert_eq!(app.sessions[0].title, "Tên session 😀");
    assert!(app.sessions[0].title_locked);
    assert_eq!(app.sessions[app.active].id, active);
}
