use super::*;
use serde_json::json;

fn stats(percent: f64) -> UsageStats {
    UsageStats::parse(&json!({
        "tokens": {"input": 100000, "output": 40000, "cacheRead": 650000, "cacheWrite": 10000, "total": 800000},
        "cost": 0.125,
        "contextUsage": {"tokens": 50000, "contextWindow": 200000, "percent": percent}
    })).unwrap()
}

#[test]
fn context_uses_pis_estimate_and_keeps_session_totals_separate() {
    let different_estimate = stats(1.2);
    let stats = stats(25.0);
    let view = UsageView {
        stats: Some(&stats),
        reason: "unknown",
    };
    assert_eq!(view.label(), "Context 25.0%");
    assert_eq!(stats.percent(), Some(25.0));
    assert_eq!(stats.total, Some(800000));
    assert!(view.summary().contains("50,000 / 200,000 tokens (25.0%)"));
    assert!(view.summary().contains("Session total: 800,000 tokens"));
    assert!(view.summary().contains("$0.12500"));
    // Do not recompute either percentage from cumulative tokens or a different estimate.
    assert_eq!(different_estimate.percent(), Some(1.2));
}

#[test]
fn missing_null_and_malformed_values_never_become_zero_usage_or_cost() {
    for context in [
        Value::Null,
        json!({}),
        json!({"tokens":null,"contextWindow":200000,"percent":null}),
        json!({"tokens":100,"contextWindow":0,"percent":0}),
        json!({"tokens":100,"contextWindow":200000,"percent":-1}),
        json!({"tokens":100,"contextWindow":200000,"percent":"30"}),
        json!({"tokens":-1,"contextWindow":200000,"percent":30}),
        json!({"tokens":1.5,"contextWindow":200000,"percent":30}),
        json!({"tokens":100,"contextWindow":200000}),
    ] {
        let stats = UsageStats::parse(
            &json!({"tokens":{"total":9000000},"cost":null,"contextUsage":context}),
        )
        .unwrap();
        let view = UsageView {
            stats: Some(&stats),
            reason: "not reported",
        };
        assert_eq!(stats.percent(), None, "{stats:?}");
        assert!(!view.label().contains("0.0%"));
        assert!(!view.summary().contains("$0.00000"));
        assert!(view.summary().contains("PI-reported cost: Not reported"));
    }
    for cost in [json!(-0.1), json!("0"), Value::Null] {
        assert!(
            UsageStats::parse(&json!({"cost":cost}))
                .unwrap()
                .cost
                .is_none()
        );
    }
    assert!(UsageStats::parse(&Value::Null).is_none());
    assert!(UsageStats::parse(&json!([])).is_none());
}

#[test]
fn zero_is_valid_and_thresholds_and_over_limit_values_remain_explicit() {
    for (percent, status) in [
        (0.0, "Current context estimate"),
        (79.9, "Current context estimate"),
        (80.0, "High context usage"),
        (94.9, "High context usage"),
        (95.0, "Near context limit"),
        (100.0, "Context limit reached"),
        (125.0, "Context limit reached"),
        (1000.0, "Context limit reached"),
    ] {
        let stats = UsageStats::parse(&json!({"cost":0,"tokens":{"total":0},"contextUsage":{"tokens":0,"contextWindow":200000,"percent":percent}})).unwrap();
        let view = UsageView {
            stats: Some(&stats),
            reason: "unknown",
        };
        assert_eq!(stats.percent(), Some(percent));
        assert_eq!(view.status(), status);
        assert!(view.summary().contains("Session total: 0 tokens"));
        assert!(view.summary().contains("$0.00000"));
        if percent >= 1000.0 {
            assert_eq!(view.label(), "Context >999%");
        } else {
            assert_eq!(view.label(), format!("Context {percent:.1}%"));
        }
    }
}

#[test]
fn compaction_preserves_known_window_but_clears_the_old_estimate() {
    let mut stats = stats(25.0);
    stats.clear_estimate();
    let view = UsageView {
        stats: Some(&stats),
        reason: "unknown",
    };
    assert_eq!(view.label(), "Context unknown");
    assert_eq!(stats.context.as_ref().unwrap().window, Some(200000));
    assert_eq!(stats.percent(), None);
    assert_eq!(stats.total, Some(800000));
    assert_eq!(stats.cost, Some(0.125));
}

fn paint(
    ctx: &egui::Context,
    view: &UsageView<'_>,
    size: Vec2,
    events: Vec<egui::Event>,
) -> egui::FullOutput {
    ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ctx| {
            egui::TopBottomPanel::bottom("meter-fixture").show(ctx, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let _ = meter(ui, view, 0);
                });
            });
        },
    )
}

fn text(output: egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn collect(shape: &egui::Shape, result: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => result.push((
                text.galley.text().into(),
                egui::Rect::from_min_size(text.pos, text.galley.size()),
            )),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, result);
                }
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    for shape in output.shapes {
        collect(&shape.shape, &mut result);
    }
    result
}

fn key(key: egui::Key) -> Vec<egui::Event> {
    [true, false]
        .into_iter()
        .map(|pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .collect()
}

#[test]
fn meter_and_details_fit_compact_and_wide_windows_in_both_themes() {
    let known = stats(95.0);
    let mut unknown = known.clone();
    unknown.clear_estimate();
    let missing = UsageStats::parse(&json!({})).unwrap();
    for size in [vec2(860.0, 620.0), vec2(960.0, 680.0), vec2(1440.0, 900.0)] {
        for dark in [false, true] {
            for stats in [Some(&known), Some(&unknown), Some(&missing), None] {
                let ctx = egui::Context::default();
                theme::load_font(&ctx);
                theme::apply(&ctx, dark);
                let view = UsageView {
                    stats,
                    reason: "Context is unknown. After compaction, wait for a fresh assistant response.",
                };
                for _ in 0..3 {
                    let _ = paint(&ctx, &view, size, vec![]);
                }
                let trigger = ctx.read_response(meter_id(0)).unwrap();
                assert_eq!(trigger.rect.size(), vec2(156.0, 24.0));
                let label = text(paint(&ctx, &view, size, vec![]))
                    .into_iter()
                    .find(|(text, _)| text == &view.label())
                    .unwrap()
                    .1;
                assert!(
                    trigger.rect.contains_rect(label),
                    "{label:?} outside {:?}",
                    trigger.rect
                );
                trigger.request_focus();
                let _ = paint(&ctx, &view, size, key(egui::Key::Enter));
                let _ = paint(&ctx, &view, size, vec![]);
                let popup = text(paint(&ctx, &view, size, vec![]));
                for name in ["Context & usage", view.status()] {
                    let rect = popup
                        .iter()
                        .find(|(text, _)| text == name)
                        .unwrap_or_else(|| panic!("Missing {name}: {popup:?}"))
                        .1;
                    assert!(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect),
                        "{name}: {rect:?}, {size:?}"
                    );
                    assert!(
                        rect.bottom() < trigger.rect.top(),
                        "Popup must open above the composer"
                    );
                }
                assert_eq!(ctx.read_response(meter_id(0)).unwrap().rect, trigger.rect);
                let _ = paint(&ctx, &view, size, key(egui::Key::Escape));
                let closed = text(paint(&ctx, &view, size, vec![]));
                assert!(!closed.iter().any(|(text, _)| text == "Context & usage"));
                assert!(ctx.read_response(meter_id(0)).unwrap().has_focus());
            }
        }
    }
}

#[test]
fn warning_colors_remain_readable_on_both_surfaces() {
    fn luminance(color: Color32) -> f64 {
        let [r, g, b, _] = color.to_array();
        let linear = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }
    for dark in [false, true] {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        theme::apply(&ctx, dark);
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for percent in [0.0, 80.0, 95.0, 125.0] {
                    let stats = stats(percent);
                    let view = UsageView {
                        stats: Some(&stats),
                        reason: "unknown",
                    };
                    let fg = luminance(view.color(ui));
                    for bg in [theme::paper(dark), theme::canvas(dark)] {
                        let bg = luminance(bg);
                        let contrast = (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05);
                        assert!(
                            contrast >= 4.5,
                            "dark={dark}, percent={percent}, contrast={contrast}"
                        );
                    }
                }
            });
        });
    }
}
