//! PI-owned usage snapshots and a composer-local, keyboard-accessible meter.
use super::*;
use egui::{Id, Response, Sense, WidgetInfo, WidgetType, pos2, vec2};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ContextUsage {
    tokens: Option<u64>,
    window: Option<u64>,
    percent: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct UsageStats {
    context: Option<ContextUsage>,
    total: Option<u64>,
    input: Option<u64>,
    output: Option<u64>,
    cache_read: Option<u64>,
    cache_write: Option<u64>,
    cost: Option<f64>,
}

fn nonnegative(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

impl UsageStats {
    pub fn parse(value: &Value) -> Option<Self> {
        value.as_object()?;
        Some(Self {
            context: value["contextUsage"].as_object().map(|_| ContextUsage {
                tokens: value["contextUsage"]["tokens"].as_u64(),
                window: value["contextUsage"]["contextWindow"]
                    .as_u64()
                    .filter(|value| *value > 0),
                percent: nonnegative(&value["contextUsage"]["percent"]),
            }),
            total: value["tokens"]["total"].as_u64(),
            input: value["tokens"]["input"].as_u64(),
            output: value["tokens"]["output"].as_u64(),
            cache_read: value["tokens"]["cacheRead"].as_u64(),
            cache_write: value["tokens"]["cacheWrite"].as_u64(),
            cost: nonnegative(&value["cost"]),
        })
    }

    pub fn clear_estimate(&mut self) {
        if let Some(context) = &mut self.context {
            context.tokens = None;
            context.percent = None;
        }
    }

    pub fn percent(&self) -> Option<f64> {
        let context = self.context.as_ref()?;
        context.tokens?;
        context.window?;
        context.percent
    }
}

struct UsageView<'a> {
    stats: Option<&'a UsageStats>,
    reason: &'static str,
}

impl UsageView<'_> {
    fn label(&self) -> String {
        match self.stats.and_then(UsageStats::percent) {
            Some(percent) if percent >= 1000.0 => "Context >999%".into(),
            Some(percent) => format!("Context {percent:.1}%"),
            None if self.stats.is_some_and(|stats| stats.context.is_some()) => {
                "Context unknown".into()
            }
            None => "Context —".into(),
        }
    }

    fn status(&self) -> &'static str {
        match self.stats.and_then(UsageStats::percent) {
            Some(percent) if percent >= 100.0 => "Context limit reached",
            Some(percent) if percent >= 95.0 => "Near context limit",
            Some(percent) if percent >= 80.0 => "High context usage",
            Some(_) => "Current context estimate",
            None => self.reason,
        }
    }

    fn color(&self, ui: &egui::Ui) -> Color32 {
        match self.stats.and_then(UsageStats::percent) {
            Some(percent) if percent >= 95.0 => {
                theme::foreground(theme::RED, ui.visuals().dark_mode)
            }
            Some(percent) if percent >= 80.0 => {
                theme::foreground(theme::AMBER, ui.visuals().dark_mode)
            }
            _ => theme::muted(ui.visuals().dark_mode),
        }
    }

    fn summary(&self) -> String {
        let mut text = self.status().to_owned();
        if let Some(stats) = self.stats {
            if let Some(context) = &stats.context {
                text.push_str(&format!(
                    "\n{} / {} tokens",
                    count(context.tokens),
                    count(context.window)
                ));
                if let Some(percent) = stats.percent() {
                    text.push_str(&format!(" ({percent:.1}%)"));
                }
            }
            text.push_str(&format!(
                "\nSession total: {} tokens\nPI-reported cost: {}",
                count(stats.total),
                cost(stats.cost)
            ));
        }
        text.push_str("\nOpen context and usage details");
        text
    }
}

impl HarnessApp {
    fn context_view(&self) -> UsageView<'_> {
        let reason = if self.preview {
            "Demo mode. No model is connected and no tokens are used."
        } else {
            match self.live.phase {
                live::Phase::Offline => "Connect PI to see context and usage.",
                live::Phase::Error => "PI connection error. Reconnect to read current usage.",
                live::Phase::Starting => "Loading context for the target session…",
                live::Phase::Disconnecting => "Changing or disconnecting the PI session…",
                _ => "PI has not reported usage statistics for this session.",
            }
        };
        let stats = if self.preview {
            None
        } else {
            self.live.visible_stats(&self.sessions[self.active].id)
        };
        let reason = match stats {
            Some(stats) if stats.context.is_none() => {
                "PI has not reported a current context window or estimate."
            }
            Some(stats) if stats.percent().is_none() => {
                "Context is unknown. After compaction, wait for a fresh assistant response."
            }
            _ => reason,
        };
        UsageView { stats, reason }
    }

    pub(super) fn context_meter(&mut self, ui: &mut egui::Ui) {
        if meter(ui, &self.context_view(), self.active) {
            self.inspector = true;
        }
    }

    pub(super) fn context_usage_details(&self, ui: &mut egui::Ui) {
        details(ui, &self.context_view());
    }
}

pub(super) fn meter_id(session: usize) -> Id {
    Id::new(("context-usage-trigger", session))
}

fn meter(ui: &mut egui::Ui, view: &UsageView<'_>, session: usize) -> bool {
    let popup_id = meter_id(session).with("details");
    let response = trigger(ui, view, session);
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(popup_id));
    }
    let open = ui.memory(|memory| memory.is_popup_open(popup_id));
    let mut inspect = false;
    egui::popup::popup_above_or_below_widget(
        ui,
        popup_id,
        &response,
        egui::AboveOrBelow::Above,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width(324.0_f32.min(ui.ctx().screen_rect().width() - 48.0));
            ui.label(
                RichText::new("Context & usage")
                    .family(theme::semibold())
                    .size(14.0),
            );
            let max_height =
                (response.rect.top() - ui.ctx().screen_rect().top() - 70.0).clamp(100.0, 320.0);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .show(ui, |ui| {
                    details(ui, view);
                    ui.separator();
                    if ui.button("Open Run & queue").clicked() {
                        inspect = true;
                    }
                });
        },
    );
    if inspect || (open && ui.input(|input| input.key_pressed(egui::Key::Escape))) {
        ui.memory_mut(|memory| memory.close_popup());
        response.request_focus();
    }
    inspect
}

fn trigger(ui: &mut egui::Ui, view: &UsageView<'_>, session: usize) -> Response {
    // A caption-height control preserves chat space at the 860 × 620 minimum.
    // Model and Send remain full-height 32 pt controls on the action row.
    let (_, rect) = ui.allocate_space(vec2(156.0, 24.0));
    let response = ui.interact(rect, meter_id(session), Sense::click());
    let summary = view.summary();
    response.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Button,
            ui.is_enabled(),
            format!("{}: {summary}", view.label()),
        )
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            theme::CONTROL_RADIUS,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let center = pos2(rect.left() + 16.0, rect.center().y);
        ui.painter().circle_stroke(
            center,
            7.0,
            Stroke::new(2.0_f32, theme::line(ui.visuals().dark_mode)),
        );
        let color = view.color(ui);
        if let Some(percent) = view.stats.and_then(UsageStats::percent) {
            // Only the arc is clamped; the label and details keep PI's actual value.
            let fraction = (percent / 100.0).clamp(0.0, 1.0) as f32;
            if fraction > 0.0 {
                let points: Vec<_> = (0..=32)
                    .map(|index| {
                        let angle = -std::f32::consts::FRAC_PI_2
                            + std::f32::consts::TAU * fraction * index as f32 / 32.0;
                        center + vec2(angle.cos(), angle.sin()) * 7.0
                    })
                    .collect();
                ui.painter()
                    .add(egui::Shape::line(points, Stroke::new(2.0_f32, color)));
            }
        } else {
            ui.painter().line_segment(
                [center - vec2(3.0, 0.0), center + vec2(3.0, 0.0)],
                Stroke::new(1.5_f32, color),
            );
        }
        ui.painter().text(
            pos2(rect.left() + 32.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            view.label(),
            egui::TextStyle::Button.resolve(ui.style()),
            color,
        );
        theme::paint_button_feedback(ui, &response);
    }
    response.on_hover_text(summary)
}

fn details(ui: &mut egui::Ui, view: &UsageView<'_>) {
    ui.add(egui::Label::new(RichText::new(view.status()).color(view.color(ui))).wrap());
    let Some(stats) = view.stats else {
        return;
    };
    if let Some(context) = &stats.context {
        ui.label(format!(
            "Context: {} / {} tokens",
            count(context.tokens),
            count(context.window)
        ));
        if let Some(percent) = stats.percent() {
            ui.label(format!("Window used: {percent:.1}%"));
            ui.add(
                egui::ProgressBar::new((percent / 100.0).clamp(0.0, 1.0) as f32)
                    .desired_height(6.0)
                    .fill(view.color(ui)),
            );
        }
    }
    ui.separator();
    egui::Grid::new(ui.id().with("usage-totals"))
        .num_columns(2)
        .show(ui, |ui| {
            for (label, value) in [
                ("Session total tokens", count(stats.total)),
                ("Input", count(stats.input)),
                ("Output", count(stats.output)),
                ("Cache read", count(stats.cache_read)),
                ("Cache write", count(stats.cache_write)),
                ("Session cost (PI)", cost(stats.cost)),
            ] {
                ui.label(label);
                ui.add(egui::Label::new(value).wrap());
                ui.end_row();
            }
        });
    ui.add(egui::Label::new(RichText::new("Last reported by PI; refreshed after settled runs and compaction. Session totals are not the current context size. Provider billing can differ.").small().color(theme::muted(ui.visuals().dark_mode))).wrap());
}

fn count(value: Option<u64>) -> String {
    let Some(value) = value else {
        return "Not reported".into();
    };
    let raw = value.to_string();
    let mut formatted = String::with_capacity(raw.len() + raw.len() / 3);
    for (index, digit) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(digit);
    }
    formatted
}

fn cost(value: Option<f64>) -> String {
    value.map_or_else(|| "Not reported".into(), |value| format!("${value:.5}"))
}

#[cfg(test)]
mod tests;
