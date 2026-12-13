use super::tests::{pump, two_apps, two_apps_with};
use super::*;
use serde_json::json;

#[test]
fn late_ack_handled_and_independent_activity_never_settle_the_other_owner() {
    for (case, expected) in [
        ("normal", live::Phase::Ready),
        ("handled", live::Phase::Ready),
        ("handled-run", live::Phase::Busy),
    ] {
        let mut app = two_apps_with([case, "hold"]);
        app.sessions[1].draft = "B continues".into();
        app.submit_live();
        pump(&mut app, |app| !app.sessions[1].messages.is_empty());
        app.select_session(0);
        app.sessions[0].draft = "A disposition".into();
        app.submit_live();
        app.select_session(1);
        pump(&mut app, |app| {
            app.runtime_for(&app.sessions[0].id).is_some_and(|runtime| {
                runtime.phase == expected
                    && runtime.notice.contains(if case == "normal" {
                        "started"
                    } else {
                        "handled"
                    })
            })
        });
        assert_eq!(app.active, 1);
        assert_eq!(app.live.phase, live::Phase::Busy);
        assert!(app.live.run_started.is_some());
    }
}

#[test]
fn clear_rejection_crash_and_overflow_are_isolated_from_a_running_second_owner() {
    for case in ["clear-reject", "crash", "overflow"] {
        let mut app = two_apps_with([case, "hold"]);
        app.sessions[1].draft = "B continues".into();
        app.submit_live();
        pump(&mut app, |app| !app.sessions[1].messages.is_empty());
        app.sessions[1].draft = "B unsent".into();
        app.select_session(0);
        app.sessions[0].draft = "A synthetic input".into();
        app.submit_live();
        if case == "clear-reject" {
            pump(&mut app, |app| !app.sessions[0].messages.is_empty());
            app.mode = SendMode::FollowUp;
            app.sessions[0].draft = "Do not fabricate recovery".into();
            app.submit_live();
            pump(&mut app, |app| app.sessions[0].queue.len() == 1);
            app.stop_live();
        }
        app.select_session(1);
        pump(&mut app, |app| {
            app.runtime_for(&app.sessions[0].id).is_some_and(|runtime| {
                if case == "clear-reject" {
                    runtime.notice.contains("refused queue clear")
                } else {
                    runtime.phase == live::Phase::Error && !runtime.connected()
                }
            })
        });
        assert_eq!(app.active, 1);
        assert_eq!(app.live.phase, live::Phase::Busy);
        assert_eq!(app.sessions[1].draft, "B unsent");
        assert!(app.sessions[1].recovered.is_empty());
        if case == "clear-reject" {
            assert_eq!(
                app.runtime_for(&app.sessions[0].id).unwrap().phase,
                live::Phase::Busy
            );
            assert_eq!(app.sessions[0].queue.len(), 1);
            assert!(app.sessions[0].recovered.is_empty());
        }
    }
}

#[test]
fn dialogs_with_identical_ids_queue_defer_expire_and_reply_only_to_their_owner() {
    let mut app = two_apps_with(["dialogs", "dialogs"]);
    for index in 0..2 {
        app.select_session(index);
        app.sessions[index].draft = format!("Owner {index}");
        app.submit_live();
    }
    pump(&mut app, |app| {
        (0..2).all(|index| {
            app.runtime_for(&app.sessions[index].id)
                .unwrap()
                .dialog
                .is_some()
        })
    });
    app.sessions[1].draft = "Keep B focused".into();
    let a = app.sessions[0].id.clone();
    let b = app.sessions[1].id.clone();
    let a_generation = app.runtime_for(&a).unwrap().generation;
    let b_generation = app.live.generation;
    app.reply_live_dialog(
        &a,
        a_generation,
        "same-dialog-id",
        json!({"confirmed":true}),
    );
    assert!(
        app.live.dialog.is_some(),
        "stale A response must not answer B"
    );
    app.live.dialog_deferred = true;
    assert!(app.runtime_for(&a).unwrap().dialog.is_some());
    app.live.dialog_deferred = false;
    app.reply_live_dialog(
        &b,
        b_generation,
        "same-dialog-id",
        json!({"confirmed":false}),
    );
    app.reply_live_dialog(
        &b,
        b_generation,
        "same-dialog-id",
        json!({"confirmed":true}),
    );
    pump(&mut app, |app| {
        app.live.notice.contains("same-dialog-id=false")
    });
    assert_eq!(
        app.live.dialog.as_ref().unwrap().request["id"],
        "second-dialog-id"
    );
    assert_eq!(app.live.dialog_text, "fixture prefill");
    assert_eq!(app.sessions[1].draft, "Keep B focused");
    app.select_session(0);
    app.reply_live_dialog(
        &a,
        a_generation,
        "same-dialog-id",
        json!({"confirmed":true}),
    );
    pump(&mut app, |app| {
        app.live.notice.contains("same-dialog-id=true")
    });
    assert_eq!(app.sessions[1].draft, "Keep B focused");
    app.live.clear_dialogs();
    app.live
        .push_dialog(json!({"id":"expired", "method":"input", "timeout":0}))
        .unwrap();
    app.reply_live_dialog(
        &a,
        a_generation,
        "expired",
        json!({"value":"must not send"}),
    );
    assert!(app.live.dialog.is_none());
    assert!(app.live.notice.contains("deadline passed"));
    for index in 0..16 {
        app.live
            .push_dialog(json!({"id":format!("bounded-{index}"), "method":"input"}))
            .unwrap();
    }
    assert!(
        app.live
            .push_dialog(json!({"id":"overflow", "method":"input"}))
            .is_err()
    );
    app.live.clear_dialogs();
    assert!(
        app.live
            .push_dialog(
                json!({"id":"too-large", "method":"input", "prefill":"x".repeat(256*1024)})
            )
            .is_err()
    );
}

#[test]
fn capacity_and_management_guards_include_background_and_closing_owners() {
    let mut app = two_apps();
    app.new_session();
    let id = app.sessions[app.active].id.clone();
    app.sessions[app.active].draft = "C remains manual".into();
    app.connect_live(&egui::Context::default());
    assert_eq!(app.owned_runtime_count(), 2);
    assert!(!app.live.connected());
    assert!(app.notice.contains("Both PI connections"));
    assert_eq!(app.sessions[app.active].draft, "C remains manual");
    assert!(app.rename_session(&id, "Blocked").is_err());
    app.select_session(0);
    app.disconnect_live();
    app.select_session(2);
    app.connect_live(&egui::Context::default());
    assert!(
        app.notice.contains("Both PI connections"),
        "closing owner keeps its slot until worker drain"
    );
    pump(&mut app, |app| app.owned_runtime_count() == 1);
    assert_eq!(app.sessions[2].draft, "C remains manual");
    assert!(
        !app.live.connected(),
        "free capacity never connects or replays C"
    );
}

#[test]
fn model_thinking_catalog_and_usage_follow_viewed_owner_while_another_runs() {
    let mut app = two_apps_with(["usage", "models"]);
    app.select_session(0);
    assert_eq!(
        app.live
            .visible_stats(&app.sessions[0].id)
            .unwrap()
            .percent(),
        Some(95.0)
    );
    app.sessions[0].draft = "A may settle fast".into();
    app.submit_live();
    app.select_session(1);
    app.choose_live_model("fixture", "reasoning/variant");
    pump(&mut app, |app| {
        app.live.ready() && app.live.model == "fixture/reasoning/variant"
    });
    app.choose_live_thinking("high");
    pump(&mut app, |app| {
        app.live.ready() && app.live.thinking == "high"
    });
    assert_eq!(
        app.runtime_for(&app.sessions[0].id).unwrap().model,
        "fixture/offline"
    );
    assert_eq!(
        app.live
            .visible_stats(&app.sessions[1].id)
            .unwrap()
            .percent(),
        Some(1.2)
    );
    app.select_session(0);
    assert_eq!(app.live.model, "fixture/offline");
    assert_eq!(app.live.thinking, "off");
}

#[test]
fn close_drains_both_runs_recovers_exact_duplicates_and_saves_before_disconnected_restore() {
    let directory =
        std::env::temp_dir().join(format!("pi-multi-close-{}", crate::workspace::new_id()));
    let ctx = egui::Context::default();
    let mut app = two_apps().with_workspace_directory(&ctx, Ok(directory.clone()));
    let deadline = Instant::now() + Duration::from_secs(8);
    while app.workspace_loading() {
        app.poll_workspace(&ctx);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    for index in 0..2 {
        app.select_session(index);
        app.sessions[index].draft = format!("Run {index}");
        app.submit_live();
        pump(&mut app, |app| !app.sessions[index].messages.is_empty());
        app.mode = SendMode::FollowUp;
        for _ in 0..2 {
            app.sessions[index].draft = "Exact duplicate".into();
            app.submit_live();
        }
        pump(&mut app, |app| app.sessions[index].queue.len() == 2);
        app.sessions[index].draft = format!("Latest unsent draft {index}");
        app.workspace_changed();
    }
    app.begin_workspace_close(&ctx);
    assert!(!app.runtimes.shutdown.consent);
    assert!(!app.workspace_allow_close());
    app.runtimes.shutdown.consent = true;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app.workspace_allow_close() {
        app.poll_live(&ctx);
        app.poll_workspace(&ctx);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960.0, 680.0),
                )),
                ..Default::default()
            },
            |ctx| app.workspace_close_screen(ctx),
        );
        if app.workspace_allow_close() {
            assert_eq!(app.owned_runtime_count(), 0);
        }
        assert!(Instant::now() < deadline, "{}", app.notice);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app.runtimes.transport_budget.usage(), ([0, 0], [0, 0]));
    let saved = crate::workspace::Snapshot::decode(
        &std::fs::read(directory.join("workspace.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved.version, 3);
    for (index, session) in saved.sessions.iter().enumerate() {
        assert_eq!(session.draft, format!("Latest unsent draft {index}"));
        assert_eq!(session.recovered, ["Exact duplicate", "Exact duplicate"]);
    }
    drop(app);
    // Wait only for our synthetic storage lock to be released before reopening it.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut restored = loop {
        let mut restored =
            HarnessApp::live(&ctx).with_workspace_directory(&ctx, Ok(directory.clone()));
        while restored.workspace_loading() {
            restored.poll_workspace(&ctx);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        if !restored.workspace_read_only() {
            break restored;
        }
        drop(restored);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(restored.owned_runtime_count(), 0);
    assert_eq!(restored.sessions.len(), 2);
    assert!(
        restored
            .sessions
            .iter()
            .all(|session| session.messages.is_empty() && session.queue.is_empty())
    );
    restored.poll_live(&ctx);
    assert_eq!(restored.owned_runtime_count(), 0);
    drop(restored);
    let deadline = Instant::now() + Duration::from_secs(5);
    while std::fs::remove_dir_all(&directory).is_err() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn close_rejected_clear_never_aborts_and_cancel_never_replays_or_reconnects() {
    let mut app = two_apps_with(["clear-reject", "hold"]);
    for index in 0..2 {
        app.select_session(index);
        app.sessions[index].draft = format!("Run {index}");
        app.submit_live();
    }
    pump(&mut app, |app| {
        app.sessions
            .iter()
            .all(|session| !session.messages.is_empty())
    });
    let ctx = egui::Context::default();
    app.begin_workspace_close(&ctx);
    app.runtimes.shutdown.consent = true;
    app.advance_owned_shutdown(false);
    pump(&mut app, |app| {
        app.runtime_for(&app.sessions[0].id)
            .unwrap()
            .notice
            .contains("refused queue clear")
    });
    assert!(!app.workspace_allow_close());
    assert_eq!(
        app.runtime_for(&app.sessions[0].id).unwrap().phase,
        live::Phase::Busy
    );
    assert!(!app.advance_owned_shutdown(false).is_empty());
    app.keep_open_after_shutdown();
    assert!(!app.workspace_closing());
    assert_eq!(
        app.runtime_for(&app.sessions[0].id).unwrap().phase,
        live::Phase::Busy
    );
    assert!(
        app.sessions
            .iter()
            .all(|session| session.recovered.is_empty())
    );
    app.begin_workspace_close(&ctx);
    app.runtimes.shutdown.consent = true;
    app.advance_owned_shutdown(true);
    pump(&mut app, |app| app.owned_runtime_count() == 0);
    assert!(
        app.sessions
            .iter()
            .all(|session| session.recovered.is_empty())
    );
}
