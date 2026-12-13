use super::*;
use crate::pi::tests::fake_launch;
use serde_json::json;

pub(super) fn two_apps() -> HarnessApp {
    two_apps_with(["hold", "hold"])
}
pub(super) fn two_apps_with(cases: [&str; 2]) -> HarnessApp {
    let ctx = egui::Context::default();
    let mut app = HarnessApp::live(&ctx);
    app.new_session();
    app.select_session(0);
    for (index, case) in cases.into_iter().enumerate() {
        app.select_session(index);
        let generation = app.runtimes.allocate_generation();
        let launch = fake_launch(case);
        app.live.owner = Some(app.sessions[index].id.clone());
        app.live.generation = generation;
        app.live.phase = live::Phase::Starting;
        app.live.bridge = Some(crate::pi::Bridge::start_with_budget(
            generation,
            move || Ok(launch),
            ctx.clone(),
            app.runtimes.transport_budget.clone(),
        ));
    }
    pump(&mut app, |app| {
        app.live.ready()
            && app
                .runtimes
                .by_session
                .values()
                .filter(|runtime| runtime.ready())
                .count()
                == 1
    });
    app
}
pub(super) fn pump(app: &mut HarnessApp, ready: impl Fn(&HarnessApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !ready(app) {
        app.poll_live(&egui::Context::default());
        assert!(
            Instant::now() < deadline,
            "timed out: viewed={}, notice={}",
            app.active,
            app.notice
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn two_owned_connections_keep_running_across_navigation_and_stop_only_the_viewed_owner() {
    let mut app = two_apps();
    app.select_session(0);
    app.sessions[0].draft = "Task A".into();
    app.submit_live();
    app.select_session(1);
    app.sessions[1].draft = "Task B".into();
    app.submit_live();
    pump(&mut app, |app| {
        app.sessions
            .iter()
            .all(|session| session.messages.iter().any(|message| message.user))
    });
    assert!(
        app.runtime_for(&app.sessions[0].id)
            .unwrap()
            .run_started
            .is_some()
    );
    assert!(
        app.runtime_for(&app.sessions[1].id)
            .unwrap()
            .run_started
            .is_some()
    );
    for index in 0..2 {
        app.select_session(index);
        app.mode = SendMode::FollowUp;
        for _ in 0..2 {
            app.sessions[index].draft = "Duplicate queue item".into();
            app.submit_live();
        }
        pump(&mut app, |app| app.sessions[index].queue.len() == 2);
    }
    app.sessions[1].draft = "Unsent B draft".into();
    app.select_session(0);
    app.stop_live();
    app.select_session(1);
    pump(&mut app, |app| {
        app.runtime_for(&app.sessions[0].id).unwrap().phase == live::Phase::Ready
    });
    assert_eq!(app.active, 1);
    assert_eq!(app.sessions[1].draft, "Unsent B draft");
    assert_eq!(app.live.phase, live::Phase::Busy);
    assert_eq!(
        app.sessions[0].recovered,
        ["Duplicate queue item", "Duplicate queue item"]
    );
    assert_eq!(app.sessions[1].queue.len(), 2);
    assert!(app.sessions[1].recovered.is_empty());
    assert_eq!(app.owned_runtime_count(), 2);
}
#[test]
fn reducer_cannot_move_selection_or_edit_another_owners_draft_even_with_identical_local_ids() {
    let mut app = two_apps();
    let a = app.sessions[0].id.clone();
    let b = app.sessions[1].id.clone();
    app.sessions[1].draft = "B draft".into();
    let runtime = app.runtimes.by_session.get_mut(&a).unwrap();
    let mut reducer = live::Reducer {
        live: runtime,
        session: &mut app.sessions[0],
        images: &mut app.composer_images,
        dirty: false,
    };
    reducer.consume_live(
        json!({"type":"extension_ui_request","method":"set_editor_text","text":"A editor text"}),
        Instant::now(),
    );
    reducer.consume_live(
        json!({"type":"message_start","message":{"role":"assistant","content":[]}}),
        Instant::now(),
    );
    reducer.consume_live(json!({"type":"message_update","assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Only A"}}), Instant::now());
    reducer.consume_live(json!({"type":"tool_execution_start","toolCallId":"same-local-id","toolName":"read","args":{"path":"A"}}), Instant::now());
    assert_eq!(app.active, 1);
    assert_eq!(app.sessions[1].draft, "B draft");
    assert_eq!(app.sessions[0].draft, "A editor text");
    assert_eq!(app.sessions[0].messages.last().unwrap().text, "Only A");
    assert!(app.sessions[1].messages.is_empty());
    assert_eq!(app.live.owner.as_deref(), Some(b.as_str()));
}
#[test]
fn identity_reservations_reject_directory_aliases_and_transcript_hard_links() {
    let root = std::env::temp_dir().join(format!(
        "pi-runtime-identity-{}",
        crate::workspace::new_id()
    ));
    let a = root.join("a");
    let b = root.join("b");
    let c = root.join("c");
    for path in [&a, &b, &c] {
        std::fs::create_dir_all(path).unwrap();
    }
    let original = root.join("original.jsonl");
    let alias = root.join("alias.jsonl");
    std::fs::write(&original, "synthetic fixture").unwrap();
    std::fs::hard_link(&original, &alias).unwrap();
    let leases = IdentityLeases::default();
    leases
        .reserve(1, &a, Some(original.to_str().unwrap()))
        .unwrap();
    assert!(leases.reserve(2, &a.join("..").join("a"), None).is_err());
    assert!(
        leases
            .reserve(2, &b, Some(alias.to_str().unwrap()))
            .is_err()
    );
    leases.reserve(2, &b, None).unwrap();
    assert!(
        leases
            .reported_file(2, alias.to_str().unwrap(), false)
            .is_err()
    );
    assert!(
        leases
            .reserve(3, &c, Some(root.join("missing.jsonl").to_str().unwrap()))
            .is_err()
    );
    leases.release(1);
    leases
        .reported_file(2, alias.to_str().unwrap(), false)
        .unwrap();
    leases.release(2);
    std::fs::remove_dir_all(root).unwrap();
}
