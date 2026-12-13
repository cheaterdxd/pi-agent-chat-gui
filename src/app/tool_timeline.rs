//! A compact, runtime-only view of PI tool calls. Closed rows never touch
//! input/output text; result cloning happens only on an explicit Copy action.
use super::*;
use crate::pi::ToolRun;
use egui::collapsing_header::{CollapsingState, paint_default_icon};

#[cfg(test)]
mod tests;

fn status(tool: &ToolRun, running: bool) -> (&'static str, Color32) {
    if tool.error {
        ("Error", theme::RED)
    } else if !tool.finished && tool.active && running {
        ("Running", theme::ACCENT)
    } else if !tool.finished || tool.result_missing {
        ("No result", theme::AMBER)
    } else {
        ("Completed", theme::GREEN)
    }
}

fn heading(tool: &ToolRun) -> String {
    let name: String = tool
        .name
        .chars()
        .take(48)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let name = if name.is_empty() {
        "Unknown tool"
    } else {
        &name
    };
    if tool.target.is_empty() {
        format!("Tool: {name}")
    } else {
        format!("Tool: {name}  {}", tool.target)
    }
}

fn details(ui: &mut egui::Ui, tool: &ToolRun) {
    ui.strong("Input");
    if tool.input.is_empty() {
        ui.label("No input reported.");
    } else {
        ui.add(
            egui::Label::new(RichText::new(&tool.input).monospace())
                .selectable(true)
                .wrap(),
        );
    }
    ui.strong("Output");
    if !tool.finished || tool.result_missing {
        ui.label(if tool.output.is_empty() {
            "No result recorded."
        } else {
            "Partial output; no final result recorded."
        });
    } else if tool.output.is_empty() && !tool.non_text_output {
        ui.label("Result contains no text output.");
    }
    if tool.non_text_output {
        ui.label("Non-text output is not displayed here. Copy includes text only.");
    }
    if !tool.output.is_empty() {
        ui.add(
            egui::Label::new(RichText::new(&tool.output).monospace())
                .selectable(true)
                .wrap(),
        );
    }
    ui.add_space(8.0);
}

impl HarnessApp {
    #[cfg(test)]
    pub(super) fn tool_timeline_rows(
        &self,
        ui: &mut egui::Ui,
        origin: f32,
        rows: &mut Vec<transcript::Row>,
    ) {
        self.render_tools(ui, origin, rows, &self.sessions[self.active].tools, true);
    }
    pub(super) fn render_tools(
        &self,
        ui: &mut egui::Ui,
        origin: f32,
        rows: &mut Vec<transcript::Row>,
        tools: &[ToolRun],
        first: bool,
    ) {
        let session = &self.sessions[self.active];
        if self.preview && first && !tools.is_empty() {
            ui.label(
                RichText::new("Tool activity · example only. No command was executed.")
                    .small()
                    .color(theme::muted(self.dark)),
            );
        }
        let running = matches!(self.live.phase, live::Phase::Busy | live::Phase::Stopping);
        for tool in tools {
            let top = ui.next_widget_position().y - origin;
            // Same session/tool identity as the earlier CollapsingHeader. Name,
            // summary, status, output growth and vector position cannot change it.
            let id = ui.make_persistent_id(egui::Id::new((&tool.id, &session.id)));
            let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
            let (label, color) = status(tool, running);
            let color = theme::foreground(color, self.dark);
            let title = heading(tool);
            let header = ui.horizontal(|ui| {
                let toggle = state.show_toggle_button(ui, paint_default_icon);
                toggle.widget_info(|| egui::WidgetInfo::selected(
                    egui::WidgetType::CollapsingHeader, ui.is_enabled(), state.is_open(), &title,
                ));
                theme::paint_button_feedback(ui, &toggle);
                // Reserve the status and Copy first: an arbitrarily long path or
                // command must not hide an error or widen the transcript.
                let elapsed = if ui.available_width() >= 400.0 {
                    tool.duration_ms.map(|ms| format!(" · {ms} ms")).unwrap_or_default()
                } else {
                    String::new()
                };
                let label = format!("{label}{elapsed}");
                let font = egui::TextStyle::Small.resolve(ui.style());
                let label_width = ui.fonts(|fonts| fonts.layout_no_wrap(label.clone(), font, color).size().x);
                let width = (ui.available_width() - theme::ICON_BUTTON_SIZE
                    - label_width - 2.0 * ui.spacing().item_spacing.x).max(0.0);
                let open = ui.push_id(("tool-heading", &session.id, &tool.id), |ui| {
                    ui.add_sized([width, theme::ICON_BUTTON_SIZE],
                        egui::Button::new(&title).frame(false).truncate()
                            .corner_radius(theme::CONTROL_RADIUS))
                }).inner;
                open.widget_info(|| egui::WidgetInfo::selected(
                    egui::WidgetType::CollapsingHeader, ui.is_enabled(), state.is_open(), &title,
                ));
                theme::paint_button_feedback(ui, &open);
                if open.clicked() {
                    state.toggle(ui);
                }
                open.on_hover_text(&title);
                let duration = tool.duration_ms.map(|ms| format!("PI reported duration: {ms} ms."))
                    .unwrap_or_else(|| "Duration not reported by PI.".into());
                ui.add(egui::Label::new(RichText::new(label).small().color(color)).selectable(false))
                    .on_hover_text(format!("{duration}\nUnfinished history has no recorded result; it is not an active execution."));
                let copy_label = if !tool.finished || tool.result_missing {
                    "Copy tool output (partial)"
                } else {
                    "Copy tool output"
                };
                let copy = ui.add_enabled_ui(!tool.output.is_empty(), |ui| {
                    theme::icon_button(ui, &format!("copy-tool-{}-{}", session.id, tool.id),
                        theme::Icon::Copy, copy_label, false)
                }).inner;
                if tool.output.is_empty() {
                    copy.on_disabled_hover_text("No text output to copy.");
                } else if copy.clicked() {
                    ui.ctx().copy_text(tool.output.clone());
                }
            });
            state.show_body_indented(&header.response, ui, |ui| details(ui, tool));
            rows.push(transcript::Row {
                key: transcript::RowKey::Tool(tool.id.clone()),
                top,
                bottom: ui.next_widget_position().y - origin,
            });
        }
    }
}
