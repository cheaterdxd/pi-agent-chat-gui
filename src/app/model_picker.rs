//! Composer-local model selection. Live choices remain owned by PI.
use super::*;
use egui::{FontId, Id, Key, Response, WidgetInfo, WidgetType, pos2, vec2};

#[derive(Default)]
pub(super) struct PickerState {
    query: String,
    highlighted: Option<usize>,
    pub request_open: bool,
}

#[derive(Clone)]
struct Choice {
    name: String,
    provider: String,
    id: String,
    demo_engine: Option<Engine>,
}
impl Choice {
    fn key(&self) -> String {
        format!("{}/{}", self.provider, self.id)
    }
    fn matches(&self, query: &str) -> bool {
        [&self.name, &self.provider, &self.id]
            .iter()
            .any(|value| value.to_lowercase().contains(query))
    }
}

enum Action {
    Model(Choice),
    Thinking(String),
    Connect,
}
struct PickerView<'a> {
    choices: &'a [Choice],
    selected: Option<usize>,
    name: &'a str,
    tooltip: &'a str,
    levels: &'a [String],
    thinking: &'a str,
    enabled: bool,
    offline: bool,
    preview: bool,
    status: &'a str,
}

impl HarnessApp {
    fn model_choices(&self) -> Vec<Choice> {
        if self.preview {
            self.providers
                .iter()
                .enumerate()
                .flat_map(|(p, provider)| {
                    provider
                        .models
                        .iter()
                        .enumerate()
                        .map(move |(m, model)| Choice {
                            name: model.name.clone(),
                            provider: provider.name.clone(),
                            id: model.id.clone(),
                            demo_engine: Some(Engine {
                                provider: p,
                                model: m,
                                thinking: self.sessions[self.active].engine.thinking,
                            }),
                        })
                })
                .collect()
        } else {
            let mut seen = std::collections::BTreeSet::new();
            self.live
                .models
                .iter()
                .filter_map(|model| {
                    let provider = model["provider"].as_str()?.trim();
                    let id = model["id"].as_str()?.trim();
                    if provider.is_empty() || id.is_empty() || !seen.insert((provider, id)) {
                        return None;
                    }
                    Some(Choice {
                        name: model["name"]
                            .as_str()
                            .filter(|name| !name.trim().is_empty())
                            .unwrap_or(id)
                            .into(),
                        provider: provider.into(),
                        id: id.into(),
                        demo_engine: None,
                    })
                })
                .collect()
        }
    }

    pub(super) fn model_button(&mut self, ui: &mut egui::Ui) {
        let choices = self.model_choices();
        let engine = self.sessions[self.active].engine;
        let selected = choices.iter().position(|choice| {
            if let Some(candidate) = choice.demo_engine {
                engine.provider == candidate.provider && engine.model == candidate.model
            } else {
                choice.key() == self.live.model
            }
        });
        let name = selected
            .map(|i| choices[i].name.as_str())
            .unwrap_or_else(|| {
                if self.live.model.is_empty() || self.live.model == "No model selected" {
                    "Choose model"
                } else {
                    self.live
                        .model
                        .split_once('/')
                        .map_or(self.live.model.as_str(), |(_, id)| id)
                }
            })
            .to_owned();
        let thinking = if self.preview {
            engine.thinking.label()
        } else {
            &self.live.thinking
        }
        .to_owned();
        let levels: Vec<String> = if self.preview {
            self.providers[engine.provider].models[engine.model]
                .thinking
                .iter()
                .map(|level| level.label().into())
                .collect()
        } else {
            self.live.levels.clone()
        };
        let tooltip = format!(
            "Choose model and thinking\n{}\nThinking: {thinking}",
            selected
                .map(|i| choices[i].key())
                .unwrap_or_else(|| self.live.model.clone())
        );
        let view = PickerView {
            choices: &choices,
            selected,
            name: &name,
            tooltip: &tooltip,
            levels: &levels,
            thinking: &thinking,
            enabled: if self.preview {
                self.running.is_none()
            } else {
                self.live.ready()
            },
            offline: !self.preview && !self.live.connected(),
            preview: self.preview,
            status: if self.preview {
                "Stop the demo to change model or thinking."
            } else if self.running.is_some() {
                "Stop the task to change model or thinking."
            } else {
                "Wait for PI to finish updating."
            },
        };
        match picker(ui, &mut self.model_picker, &view, self.active) {
            Some(Action::Model(choice)) => {
                if self.preview && self.running.is_none() {
                    if let Some(engine) = choice.demo_engine {
                        self.sessions[self.active].engine =
                            demo::normalize_engine(engine, &self.providers);
                        self.notice =
                            "Demo model changed locally. No provider was contacted.".into();
                    }
                } else if !self.preview {
                    self.choose_live_model(&choice.provider, &choice.id);
                }
            }
            Some(Action::Thinking(level)) => {
                if self.preview && self.running.is_none() {
                    if let Some(value) = self.providers[engine.provider].models[engine.model]
                        .thinking
                        .iter()
                        .find(|value| value.label() == level)
                    {
                        self.sessions[self.active].engine.thinking = *value;
                    }
                } else if !self.preview {
                    self.choose_live_thinking(&level);
                }
            }
            Some(Action::Connect) => self.connect_live(ui.ctx()),
            None => {}
        }
    }
}

fn picker(
    ui: &mut egui::Ui,
    state: &mut PickerState,
    view: &PickerView<'_>,
    session: usize,
) -> Option<Action> {
    let popup_id = ui.make_persistent_id(("composer-model-menu", session));
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_width = ui
        .painter()
        .layout_no_wrap(view.name.into(), font, ui.visuals().text_color())
        .size()
        .x;
    let width = (text_width + 42.0)
        .min(230.0)
        .min(ui.available_width().max(60.0));
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = 20.0;
            ui.add_sized([width, 32.0], egui::Button::new(view.name).truncate())
        })
        .inner
        .on_hover_text(view.tooltip);
    response.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::ComboBox,
            ui.is_enabled(),
            format!("Choose model: {}", view.name),
        )
    });
    let open_requested = std::mem::take(&mut state.request_open);
    if response.clicked() || open_requested {
        state.query.clear();
        state.highlighted = None;
        ui.memory_mut(|memory| {
            if open_requested {
                memory.open_popup(popup_id);
            } else {
                memory.toggle_popup(popup_id);
            }
        });
    }
    let open = ui.memory(|memory| memory.is_popup_open(popup_id));
    let color = ui.visuals().widgets.noninteractive.fg_stroke.color;
    let center = pos2(response.rect.right() - 12.0, response.rect.center().y);
    let dy = if open { -1.0 } else { 1.0 };
    ui.painter().add(egui::Shape::line(
        vec![
            center + vec2(-3.0, -2.0 * dy),
            center + vec2(0.0, 2.0 * dy),
            center + vec2(3.0, -2.0 * dy),
        ],
        Stroke::new(1.5_f32, color),
    ));
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            theme::CONTROL_RADIUS + 2,
            Stroke::new(
                2.0_f32,
                theme::foreground(theme::ACCENT, ui.visuals().dark_mode),
            ),
            egui::StrokeKind::Outside,
        );
    }
    let mut action = None;
    egui::popup::popup_above_or_below_widget(
        ui,
        popup_id,
        &response,
        egui::AboveOrBelow::Above,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width(340.0_f32.min(ui.ctx().screen_rect().width() - 48.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Models").family(theme::semibold()).size(14.0));
                if view.preview {
                    ui.label(
                        RichText::new("Demo catalog")
                            .small()
                            .color(theme::muted(ui.visuals().dark_mode)),
                    );
                }
            });
            if view.offline {
                ui.label("Connect PI to choose from its configured models.");
                if ui.add(theme::primary("Connect PI")).clicked() {
                    action = Some(Action::Connect);
                }
            } else {
                action = model_menu(
                    ui,
                    popup_id,
                    state,
                    view,
                    response.clicked() || open_requested,
                );
            }
        },
    );
    if action.is_some() || (open && ui.input(|input| input.key_pressed(Key::Escape))) {
        ui.memory_mut(|memory| memory.close_popup());
        response.request_focus();
    }
    action
}

fn model_menu(
    ui: &mut egui::Ui,
    popup_id: Id,
    state: &mut PickerState,
    view: &PickerView<'_>,
    just_opened: bool,
) -> Option<Action> {
    let mut action = None;
    let search_id = popup_id.with("search");
    let search_focused = ui.memory(|memory| memory.has_focus(search_id));
    let (down, up, enter) = if search_focused {
        ui.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                input.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                input.consume_key(egui::Modifiers::NONE, Key::Enter),
            )
        })
    } else {
        (false, false, false)
    };
    let search = ui.add(
        egui::TextEdit::singleline(&mut state.query)
            .id(search_id)
            .hint_text("Search models…")
            .desired_width(f32::INFINITY),
    );
    search.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, "Search models"));
    if just_opened {
        search.request_focus();
    }
    if search.changed() {
        state.highlighted = None;
    }
    let query = state.query.trim().to_lowercase();
    let filtered: Vec<_> = view
        .choices
        .iter()
        .enumerate()
        .filter(|(_, choice)| choice.matches(&query))
        .collect();
    if !filtered.is_empty() && (down || up) {
        state.highlighted = Some(match state.highlighted {
            Some(index) if down => (index + 1) % filtered.len(),
            Some(index) => (index + filtered.len() - 1) % filtered.len(),
            None if up => filtered.len() - 1,
            None => 0,
        });
    }
    if enter
        && view.enabled
        && let Some((_, choice)) = filtered.get(state.highlighted.unwrap_or(0))
    {
        action = Some(Action::Model((*choice).clone()));
    }
    if filtered.is_empty() {
        ui.label(if view.choices.is_empty() {
            "PI returned no models."
        } else {
            "No matching models. Try another name or provider."
        });
    }
    let max_height = (ui.ctx().screen_rect().height() - 340.0).clamp(120.0, 290.0);
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(popup_id.with("models"))
        .max_height(max_height)
        .auto_shrink([false, true]);
    let scroll_to = if down || up {
        state.highlighted
    } else if just_opened {
        filtered
            .iter()
            .position(|(index, _)| Some(*index) == view.selected)
    } else {
        None
    };
    if let Some(index) = scroll_to {
        scroll = scroll.vertical_scroll_offset((index as f32 * 60.0 - max_height * 0.4).max(0.0));
    }
    scroll.show_rows(ui, 54.0, filtered.len(), |ui, rows| {
        for index in rows {
            let (original, choice) = filtered[index];
            let selected = Some(original) == view.selected;
            let highlighted = state.highlighted == Some(index);
            let response = ui
                .add_enabled_ui(view.enabled, |ui| {
                    model_row(ui, choice, selected, highlighted)
                })
                .inner;
            if response.clicked() {
                action = Some(Action::Model(choice.clone()));
            }
        }
    });
    if !view.enabled {
        ui.label(
            RichText::new(view.status)
                .small()
                .color(theme::muted(ui.visuals().dark_mode)),
        );
    }
    if view.levels.len() > 1 {
        ui.separator();
        ui.label(
            RichText::new("Thinking")
                .small()
                .color(theme::muted(ui.visuals().dark_mode)),
        );
        ui.add_enabled_ui(view.enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                for level in view.levels {
                    let label = match level.as_str() {
                        "off" => "Off",
                        "minimal" => "Minimal",
                        "low" => "Low",
                        "medium" => "Medium",
                        "high" => "High",
                        "xhigh" => "Extra high",
                        _ => level,
                    };
                    if ui
                        .add(theme::toggle(label, level == view.thinking))
                        .clicked()
                    {
                        action = Some(Action::Thinking(level.clone()));
                    }
                }
            });
        });
    }
    action
}

fn model_row(ui: &mut egui::Ui, choice: &Choice, selected: bool, highlighted: bool) -> Response {
    let response = ui.add_sized(
        [ui.available_width(), 54.0],
        egui::Button::new("").frame(false),
    );
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            format!("{}, {}", choice.name, choice.provider),
        )
    });
    if ui.is_rect_visible(response.rect) {
        let dark = ui.visuals().dark_mode;
        let accent = theme::foreground(theme::ACCENT, dark);
        let fill = if selected {
            accent.gamma_multiply(0.12)
        } else if highlighted || response.hovered() {
            theme::line(dark)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(response.rect, theme::CONTROL_RADIUS, fill);
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect.shrink(1.0),
                theme::CONTROL_RADIUS,
                Stroke::new(2.0_f32, accent),
                egui::StrokeKind::Inside,
            );
        }
        let color = if ui.is_enabled() {
            theme::ink(dark)
        } else {
            theme::muted(dark)
        };
        let left = response.rect.left() + 12.0;
        let text_width = response.rect.width() - 52.0;
        for (text, font, color, top) in [
            (
                choice.name.as_str(),
                FontId::new(14.0, theme::semibold()),
                color,
                7.0,
            ),
            (
                choice.provider.as_str(),
                FontId::proportional(12.0),
                theme::muted(dark),
                29.0,
            ),
        ] {
            let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
            job.wrap.max_width = text_width;
            job.wrap.max_rows = 1;
            let galley = ui.painter().layout_job(job);
            ui.painter()
                .galley(pos2(left, response.rect.top() + top), galley, color);
        }
        if selected {
            let center = pos2(response.rect.right() - 18.0, response.rect.center().y);
            ui.painter().add(egui::Shape::line(
                vec![
                    center + vec2(-5.0, 0.0),
                    center + vec2(-1.0, 4.0),
                    center + vec2(6.0, -4.0),
                ],
                Stroke::new(2.0_f32, accent),
            ));
        }
    }
    response.on_hover_text(choice.key())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_catalog_uses_names_retains_ids_and_rejects_invalid_or_duplicate_rows() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.live.models = vec![
            serde_json::json!({"provider":"vendor", "id":"model/variant", "name":"Mô hình tiếng Việt"}),
            serde_json::json!({"provider":"vendor", "id":"model/variant", "name":"Duplicate"}),
            serde_json::json!({"provider":"other", "id":"fallback"}),
            serde_json::json!({"id":"invalid"}),
        ];
        let choices = app.model_choices();
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].name, "Mô hình tiếng Việt");
        assert_eq!(choices[0].key(), "vendor/model/variant");
        assert_eq!(choices[1].name, "fallback");
        assert!(choices[0].matches("tiếng việt"));
        assert!(choices[0].matches("vendor"));
        assert!(choices[0].matches("model/variant"));
    }
}
