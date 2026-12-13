use super::*;
use egui::{Event, Key, Modifiers, Pos2, Rect};
use serde_json::json;

fn render(
    ctx: &egui::Context,
    app: &mut HarnessApp,
    size: Vec2,
    events: Vec<Event>,
) -> Vec<(String, Rect)> {
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| app.settings_window(ctx),
    );
    fn collect(shape: &egui::Shape, clip: Rect, result: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let rect = Rect::from_min_size(text.pos, text.galley.size());
                if rect.intersects(clip) {
                    result.push((text.galley.text().into(), rect));
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, clip, result);
                }
            }
            _ => {}
        }
    }
    let mut text = Vec::new();
    for shape in output.shapes {
        collect(&shape.shape, shape.clip_rect, &mut text);
    }
    text
}

fn settled(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2) -> Vec<(String, Rect)> {
    for _ in 0..2 {
        let _ = render(ctx, app, size, vec![]);
    }
    render(ctx, app, size, vec![])
}

fn click(ctx: &egui::Context, app: &mut HarnessApp, size: Vec2, pos: Pos2) {
    let events = [true, false].map(|pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    let _ = render(
        ctx,
        app,
        size,
        vec![
            Event::PointerMoved(pos),
            events[0].clone(),
            events[1].clone(),
        ],
    );
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn position(text: &[(String, Rect)], label: &str) -> Pos2 {
    // Navigation or the compact selector precedes the matching page heading.
    text.iter()
        .filter(|(value, _)| value == label)
        .min_by(|(_, a), (_, b)| a.top().total_cmp(&b.top()))
        .unwrap_or_else(|| panic!("Missing visible settings control: {label}; painted: {text:?}"))
        .1
        .center()
}

#[test]
fn pages_separate_runtime_display_storage_and_license_in_both_modes_and_themes() {
    for size in [
        Vec2::new(480.0, 620.0),
        Vec2::new(860.0, 620.0),
        Vec2::new(1440.0, 900.0),
    ] {
        for preview in [false, true] {
            for dark in [false, true] {
                let ctx = egui::Context::default();
                theme::load_font(&ctx);
                let mut app = if preview {
                    HarnessApp::new(&ctx)
                } else {
                    HarnessApp::live(&ctx)
                };
                app.dark = dark;
                theme::apply(&ctx, dark);
                app.settings = true;
                for (_, tabs) in SettingsTab::GROUPS {
                    for &tab in tabs {
                        app.settings_tab = tab;
                        let text = settled(&ctx, &mut app, size);
                        let contains = |label: &str| text.iter().any(|(value, _)| value == label);
                        for (owner, label) in [
                            (SettingsTab::Connection, "PI executable"),
                            (SettingsTab::Appearance, "Dark appearance"),
                            (SettingsTab::Appearance, "Show Run & queue"),
                            (SettingsTab::Data, "Save status"),
                            (SettingsTab::About, "Source Sans 3 · font license"),
                        ] {
                            assert_eq!(
                                contains(label),
                                tab == owner,
                                "{tab:?} / {size:?} / {preview} / {dark}: {label}"
                            );
                        }
                        let heading = match tab {
                            SettingsTab::About => "About PI GUI",
                            _ => tab.label(),
                        };
                        let heading_rect = text
                            .iter()
                            .rev()
                            .find(|(value, _)| value == heading)
                            .unwrap()
                            .1;
                        assert!(
                            Rect::from_min_size(Pos2::ZERO, size).contains_rect(heading_rect),
                            "Page heading is outside the window: {tab:?}, size={size:?}, preview={preview}, dark={dark}, rect={heading_rect:?}"
                        );
                        assert_eq!(
                            contains("Profile name"),
                            preview && tab == SettingsTab::Profiles
                        );
                        assert_eq!(
                            contains("Default agent profile"),
                            preview && tab == SettingsTab::Projects
                        );
                    }
                }
                assert!(!app.live.connected());
                assert!(app.running.is_none());
            }
        }
    }
}

#[test]
fn pointer_and_keyboard_section_navigation_preserve_launch_options_and_draft() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::live(&ctx);
    app.open_settings(SettingsTab::Connection);
    app.pi_path = "X:/Synthetic PI/pi.exe".into();
    app.live.read_only = false;
    app.live.skip_project = true;
    app.sessions[app.active].draft = "Bản nháp đang viết 😀".into();
    let before = serde_json::to_value(app.workspace_settings()).unwrap();
    let draft = app.sessions[app.active].draft.clone();
    let size = Vec2::new(1100.0, 800.0);
    let text = settled(&ctx, &mut app, size);
    click(&ctx, &mut app, size, position(&text, "Appearance"));
    assert_eq!(app.settings_tab, SettingsTab::Appearance);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Tab)]);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Enter)]);
    assert_eq!(app.settings_tab, SettingsTab::Data);
    let text = settled(&ctx, &mut app, size);
    assert!(text.iter().any(|(value, _)| value == "Save status"));
    click(&ctx, &mut app, size, position(&text, "PI connection"));
    assert_eq!(app.settings_tab, SettingsTab::Connection);
    assert_eq!(
        serde_json::to_value(app.workspace_settings()).unwrap(),
        before
    );
    assert_eq!(app.sessions[app.active].draft, draft);
    assert!(!app.live.connected());
    assert!(app.running.is_none());
}

#[test]
fn compact_section_selector_switches_page_and_keeps_appearance_controls_usable() {
    for dark in [false, true] {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        let mut app = HarnessApp::live(&ctx);
        app.dark = dark;
        theme::apply(&ctx, dark);
        app.open_settings(SettingsTab::Connection);
        let size = Vec2::new(480.0, 620.0);
        let text = settled(&ctx, &mut app, size);
        assert!(text.iter().any(|(value, _)| value == "Settings section"));
        click(&ctx, &mut app, size, position(&text, "PI connection"));
        let text = settled(&ctx, &mut app, size);
        click(&ctx, &mut app, size, position(&text, "Appearance"));
        assert_eq!(app.settings_tab, SettingsTab::Appearance);
        let text = settled(&ctx, &mut app, size);
        click(&ctx, &mut app, size, position(&text, "Dark appearance"));
        assert_eq!(app.dark, !dark);
        let text = settled(&ctx, &mut app, size);
        let inspector = app.inspector;
        click(&ctx, &mut app, size, position(&text, "Show Run & queue"));
        assert_eq!(app.inspector, !inspector);
        assert!(!app.live.connected());
    }
}

#[test]
fn storage_error_is_confined_to_local_data_and_profiles_link_to_connection() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let error = "Synthetic GUI storage error; no filesystem access.";
    let mut app = HarnessApp::live(&ctx).with_workspace_directory(&ctx, Err(error.into()));
    app.open_settings(SettingsTab::Connection);
    let size = Vec2::new(1100.0, 800.0);
    for tab in [
        SettingsTab::Connection,
        SettingsTab::Appearance,
        SettingsTab::Data,
        SettingsTab::About,
    ] {
        app.settings_tab = tab;
        let text = settled(&ctx, &mut app, size);
        assert_eq!(
            text.iter().any(|(value, _)| value == error),
            tab == SettingsTab::Data
        );
    }
    app.settings_tab = SettingsTab::Profiles;
    let text = settled(&ctx, &mut app, size);
    assert!(
        !text
            .iter()
            .any(|(value, _)| value == "Additional instructions")
    );
    click(&ctx, &mut app, size, position(&text, "Open PI connection"));
    assert_eq!(app.settings_tab, SettingsTab::Connection);
    assert!(!app.live.connected());
    assert!(app.running.is_none());
}

#[test]
fn live_models_are_grouped_by_provider_without_mutating_catalog_or_runtime() {
    let ctx = egui::Context::default();
    theme::load_font(&ctx);
    let mut app = HarnessApp::live(&ctx);
    app.live.models = vec![
        json!({"provider":"beta", "id":"model-b"}),
        json!({"provider":"alpha", "id":"model-a1"}),
        json!({"provider":"alpha", "id":"model-a2"}),
    ];
    let catalog = app.live.models.clone();
    app.open_settings(SettingsTab::Providers);
    let text = settled(&ctx, &mut app, Vec2::new(1100.0, 800.0));
    for label in ["alpha (2)", "beta (1)", "model-a1", "model-a2", "model-b"] {
        assert!(
            text.iter().any(|(value, _)| value == label),
            "Missing catalog item: {label}"
        );
    }
    assert_eq!(app.live.models, catalog);
    assert!(!app.live.connected());
    assert!(app.running.is_none());
}
