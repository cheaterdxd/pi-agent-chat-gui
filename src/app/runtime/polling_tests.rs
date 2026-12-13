use super::*;
use serde_json::json;

#[test]
fn pending_requests_survive_history_capacity_and_expired_entries_disappear() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    let owner = app.sessions[0].id.clone();
    app.live
        .push_dialog(json!({"id":"one","method":"input"}))
        .unwrap();
    for revision in 0..70 {
        app.runtimes
            .mark_attention(&owner, 1, revision, ActivityKind::Result);
    }
    app.runtimes
        .mark_attention(&owner, 1, 69, ActivityKind::Result);
    assert_eq!(app.runtimes.attention.front().unwrap().revision, 6);
    assert_eq!(app.activity_count(), 65);
    app.sessions[0].unseen = true;
    app.live.generation = 2;
    app.poll_live(&ctx);
    assert_eq!(app.activity_count(), 1);
    app.live.clear_dialogs();
    assert_eq!(app.activity_count(), 0);
}

#[test]
fn bootstrap_while_viewing_a_third_session_never_changes_its_draft_or_selection() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.new_session();
    for index in 0..2 {
        app.select_session(index);
        let generation = app.runtimes.allocate_generation();
        let launch = crate::pi::tests::fake_launch("normal");
        app.live.generation = generation;
        app.live.phase = live::Phase::Starting;
        app.live.bridge = Some(crate::pi::Bridge::start_with_budget(
            generation,
            move || Ok(launch),
            ctx.clone(),
            app.runtimes.transport_budget.clone(),
        ));
    }
    app.new_session();
    app.sessions[2].draft = "C is still being composed".into();
    app.notice = "C foreground notice".into();
    super::tests::pump(&mut app, |app| {
        (0..2).all(|index| app.runtime_for(&app.sessions[index].id).unwrap().ready())
    });
    assert_eq!(app.active, 2);
    assert_eq!(app.sessions[2].draft, "C is still being composed");
    assert_eq!(app.notice, "C foreground notice");
    assert!(!app.live.connected());
    assert_eq!(app.owned_runtime_count(), 2);
}

#[test]
fn a_large_backlog_cannot_overtake_or_starve_another_owners_fault() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.new_session();
    for index in 0..2 {
        app.select_session(index);
        let events = if index == 0 {
            std::iter::once(Event::Record(json!({"type":"message_start", "message":{"role":"assistant", "content":[]}})))
                .chain((0..1000).map(|_| Event::Record(json!({"type":"message_update", "assistantMessageEvent":{"type":"text_delta", "contentIndex":0, "delta":"x"}})))).collect()
        } else {
            vec![Event::Fault("Synthetic B failure".into())]
        };
        let generation = app.runtimes.allocate_generation();
        app.live.generation = generation;
        app.live.phase = live::Phase::Busy;
        app.live.run_started = Some(Instant::now());
        app.live.bridge = Some(crate::pi::Bridge::synthetic_events(
            generation,
            events,
            app.runtimes.transport_budget.clone(),
        ));
    }
    app.new_session();
    app.sessions[2].draft = "C draft".into();
    super::tests::pump(&mut app, |app| {
        app.runtime_for(&app.sessions[1].id).unwrap().phase == live::Phase::Error
    });
    assert!(
        app.runtime_for(&app.sessions[0].id)
            .unwrap()
            .bridge
            .as_ref()
            .unwrap()
            .has_events()
    );
    assert!(
        app.sessions[0]
            .messages
            .first()
            .map_or(0, |message| message.text.len())
            <= EVENTS_PER_FRAME
    );
    assert_eq!(app.active, 2);
    assert_eq!(app.sessions[2].draft, "C draft");
    assert_eq!(
        app.runtime_for(&app.sessions[0].id).unwrap().phase,
        live::Phase::Busy
    );
}

#[test]
fn stale_record_diagnostic_fault_and_exit_envelopes_do_not_touch_a_new_generation() {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.live.generation = 2;
    app.live.phase = live::Phase::Ready;
    app.live.model = "New generation model".into();
    app.sessions[0].draft = "New generation draft".into();
    let events = (0..1000).map(|index| match index % 4 {
        0 => Event::Fault("Stale failure".into()),
        1 => Event::Diagnostic("Stale diagnostic".into()),
        2 => Event::Exited { code: Some(7), requested: false },
        _ => Event::Record(json!({"type":"extension_ui_request", "method":"set_editor_text", "text":"Stale text"})),
    }).collect();
    app.live.bridge = Some(crate::pi::Bridge::synthetic_events(
        1,
        events,
        app.runtimes.transport_budget.clone(),
    ));
    app.poll_live(&ctx);
    assert_eq!(app.live.phase, live::Phase::Ready);
    assert_eq!(app.live.model, "New generation model");
    assert_eq!(app.sessions[0].draft, "New generation draft");
    assert!(app.live.diagnostics.is_empty());
    assert!(app.sessions[0].recovered.is_empty());
    assert_eq!(app.runtimes.attention_count(), 0);
}
