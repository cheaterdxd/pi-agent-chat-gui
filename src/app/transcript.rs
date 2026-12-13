//! Runtime-only reading intent. Geometry may move an anchor, but never selects
//! Following again; only explicit navigation to the end or Jump to latest does.

use super::*;

mod layout;
mod markdown;
pub(super) use layout::LayoutCache;

#[cfg(test)]
mod tests;

const EPSILON: f32 = 1.0;
const JUMP_HEIGHT: f32 = 32.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Intent {
    #[default]
    Following,
    Reading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RowKey {
    Message(u64),
    Tool(String),
    Empty,
    Working,
}

#[derive(Debug)]
pub(super) struct Row {
    pub key: RowKey,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug)]
struct Anchor {
    key: RowKey,
    inset: f32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ViewState {
    intent: Intent,
    // Primary plus its next/previous neighbours; never cache a whole transcript.
    anchors: Vec<Anchor>,
    offset: f32,
}

impl ViewState {
    fn target(&self, rows: &[Row], maximum: f32) -> f32 {
        if self.intent == Intent::Following {
            return maximum;
        }
        self.anchors
            .iter()
            .enumerate()
            .find_map(|(index, anchor)| {
                rows.iter().find(|row| row.key == anchor.key).map(|row| {
                    // If the anchored item shrinks, keep the viewport in that
                    // item. Neighbour fallbacks preserve their screen position.
                    let inset = if index == 0 {
                        anchor.inset.min((row.bottom - row.top - EPSILON).max(0.0))
                    } else {
                        anchor.inset
                    };
                    row.top + inset
                })
            })
            .unwrap_or(self.offset)
            .clamp(0.0, maximum)
    }

    fn observe(&mut self, rows: &[Row], offset: f32, maximum: f32, navigated: bool) {
        if navigated {
            self.intent = if maximum - offset <= EPSILON {
                Intent::Following
            } else {
                Intent::Reading
            };
        }
        self.offset = offset;
        self.anchors.clear();
        if let Some(index) = rows.iter().position(|row| row.bottom > offset) {
            for index in [Some(index), index.checked_add(1), index.checked_sub(1)]
                .into_iter()
                .flatten()
            {
                if let Some(row) = rows.get(index) {
                    self.anchors.push(Anchor {
                        key: row.key.clone(),
                        inset: offset - row.top,
                    });
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Navigation {
    Up,
    Down,
    Start,
    Latest,
}

fn navigation(ui: &egui::Ui, focused: bool) -> Option<Navigation> {
    if !focused || !ui.is_enabled() {
        return None;
    }
    ui.input_mut(|input| {
        for (key, navigation) in [
            (egui::Key::PageUp, Navigation::Up),
            (egui::Key::PageDown, Navigation::Down),
            (egui::Key::Home, Navigation::Start),
            (egui::Key::End, Navigation::Latest),
        ] {
            if input.consume_key(egui::Modifiers::NONE, key)
                || input.consume_key(egui::Modifiers::CTRL, key)
            {
                return Some(navigation);
            }
        }
        None
    })
}

impl HarnessApp {
    pub(super) fn conversation(&mut self, ui: &mut egui::Ui) {
        let session_id = self.sessions[self.active].id.clone();
        let mut state = self
            .transcripts
            .get(&session_id)
            .cloned()
            .unwrap_or_default();
        let paused = state.intent == Intent::Reading;
        let available = (ui.available_height()
            - if paused {
                JUMP_HEIGHT + ui.spacing().item_spacing.y
            } else {
                0.0
            })
        .max(0.0);
        let rect = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            Vec2::new(ui.available_width(), available),
        );
        let id = ui.make_persistent_id(egui::Id::new(("transcript", &session_id)));
        // A Tab stop and blank-space click target behind selectable labels.
        // Page/Home/End shortcuts are scoped here, never to the composer.
        let focus = ui.interact(rect, id.with("keyboard"), egui::Sense::click());
        focus.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, ui.is_enabled(), "Conversation")
        });
        if focus.clicked() {
            focus.request_focus();
        }
        let navigation = navigation(ui, focus.has_focus());
        if let Some(navigation) = navigation {
            state.intent = match navigation {
                Navigation::Latest => Intent::Following,
                _ => Intent::Reading,
            };
        }
        let wheel = ui.input(|input| {
            if ui.style().always_scroll_the_only_direction {
                input.smooth_scroll_delta.x + input.smooth_scroll_delta.y
            } else {
                input.smooth_scroll_delta.y
            }
        });
        let wheel_navigation = wheel != 0.0 && ui.rect_contains_pointer(rect);
        let mut cache = std::mem::take(&mut self.transcript_layout);
        let output = egui::ScrollArea::vertical()
            .id_salt(("transcript", &session_id))
            .max_height(available)
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .drag_to_scroll(false)
            .animated(false)
            .show_viewport(ui, |ui, viewport| {
                ui.set_min_height(available);
                let origin = ui.min_rect().top();
                let rows = self.transcript_rows(ui, origin, &mut cache);
                let maximum = (ui.min_size().y - viewport.height()).max(0.0);
                let mut target = state.target(&rows, maximum);
                if let Some(navigation) = navigation {
                    target = match navigation {
                        Navigation::Up => target - viewport.height() * 0.9,
                        Navigation::Down => target + viewport.height() * 0.9,
                        Navigation::Start => 0.0,
                        Navigation::Latest => maximum,
                    }
                    .clamp(0.0, maximum);
                }
                let delta = target - viewport.top();
                if delta.abs() > 0.5 {
                    // egui applies this before wheel/scrollbar input, so layout
                    // compensation and input arriving together both survive.
                    ui.scroll_with_delta(Vec2::new(0.0, -delta));
                }
                (rows, target)
            });
        self.transcript_layout = cache;
        let (rows, target) = output.inner;
        let maximum = (output.content_size.y - output.inner_rect.height()).max(0.0);
        // egui 0.31's vertical scrollbar uses ScrollArea ID.with(1_usize).
        let scrollbar_navigation =
            ui.ctx()
                .read_response(output.id.with(1_usize))
                .is_some_and(|response| {
                    response.dragged() || response.clicked() || response.is_pointer_button_down_on()
                });
        let navigated = navigation.is_some()
            || wheel_navigation
            || scrollbar_navigation
            || (output.state.offset.y - target).abs() > EPSILON;
        state.observe(&rows, output.state.offset.y, maximum, navigated);
        if focus.has_focus() {
            ui.painter().rect_stroke(
                output.inner_rect.shrink(1.0),
                theme::CONTROL_RADIUS,
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        if paused {
            ui.add_space(ui.spacing().item_spacing.y);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), JUMP_HEIGHT),
                Layout::right_to_left(Align::Center),
                |ui| {
                    let response = ui
                        .push_id(("jump-to-latest", &session_id), |ui| {
                            ui.add(
                                egui::Button::new("Jump to latest")
                                    .min_size(Vec2::new(0.0, JUMP_HEIGHT))
                                    .corner_radius(theme::CONTROL_RADIUS),
                            )
                        })
                        .inner
                        .on_hover_text(
                            "Resume following new messages. Enter or Space when focused.",
                        );
                    theme::paint_button_feedback(ui, &response);
                    if response.clicked() {
                        state.intent = Intent::Following;
                        // The focused control is about to disappear. Keep
                        // keyboard navigation in the conversation, not Send.
                        focus.request_focus();
                        ui.ctx().request_repaint();
                    }
                    ui.label(
                        RichText::new("Auto-follow paused")
                            .size(12.0)
                            .color(theme::muted(self.dark)),
                    );
                },
            );
        }
        if paused != (state.intent == Intent::Reading) {
            ui.ctx().request_repaint();
        }
        if !paused
            && state.intent == Intent::Following
            && ui.input(|input| input.focused)
            && ui.is_enabled()
            && !self.settings
            && !self.setup_expanded
            && !self.applied_config
            && !self.palette.open
            && self.management.is_none()
            && !self.notice_details
            && self.live.dialog.is_none()
            && ui.ctx().memory(|memory| memory.top_modal_layer().is_none())
        {
            self.sessions[self.active].unseen = false;
        }
        self.transcripts.insert(session_id, state);
    }

    fn transcript_rows(&self, ui: &mut egui::Ui, origin: f32, cache: &mut LayoutCache) -> Vec<Row> {
        let session = &self.sessions[self.active];
        cache.begin(ui, &session.id);
        let mut rows = Vec::with_capacity(session.messages.len() + session.tools.len() + 2);
        ui.add_space(12.0);
        let messages = &session.messages;
        // Keep native selectable labels throughout the viewport and overscan.
        // Cached spacers consume the same parent auto-ID as the original scope.
        let visible = ui
            .clip_rect()
            .expand2(Vec2::new(0.0, ui.clip_rect().height()));
        if messages.is_empty() {
            let top = ui.next_widget_position().y - origin;
            ui.add_space(12.0);
            ui.label(theme::title("What are we working on?"));
            ui.label(
                RichText::new(if self.preview {
                    "Send a task to try the preview. No model is connected."
                } else if self.sessions[self.active].pi_file.is_some() && !self.live.connected() {
                    "Saved conversation reference. Connect PI to load its history; your draft stays here."
                } else if self.live.ready() {
                    "Send a task to PI below."
                } else {
                    "Connect PI, then send your first task."
                })
                .color(theme::muted(self.dark)),
            );
            rows.push(Row {
                key: RowKey::Empty,
                top,
                bottom: ui.next_widget_position().y - origin,
            });
        }
        let mut calls = std::collections::HashMap::new();
        let mut fallback = std::collections::BTreeMap::<usize, Vec<_>>::new();
        if self.show_tools && !session.tools.is_empty() {
            for tool in &session.tools {
                calls.insert(tool.id.as_str(), tool);
            }
            for part in messages.iter().flat_map(|m| &m.parts) {
                if let Some(id) = &part.tool_id {
                    calls.remove(id.as_str());
                }
            }
            for tool in &session.tools {
                if calls.contains_key(tool.id.as_str()) {
                    fallback
                        .entry(
                            tool.after_message
                                .unwrap_or(messages.len())
                                .min(messages.len()),
                        )
                        .or_default()
                        .push(tool);
                }
                calls.insert(tool.id.as_str(), tool);
            }
        }
        let mut first = true;
        for position in 0..=messages.len() {
            if let Some(tools) = fallback.remove(&position) {
                for tool in tools {
                    self.render_tools(ui, origin, &mut rows, std::slice::from_ref(tool), first);
                    first = false;
                }
            }
            let Some(parent) = messages.get(position) else {
                break;
            };
            let parts = if parent.parts.is_empty() {
                std::slice::from_ref(parent)
            } else {
                &parent.parts
            };
            for message in parts {
                if let Some(id) = &message.tool_id {
                    if let Some(tool) = calls.remove(id.as_str()) {
                        self.render_tools(ui, origin, &mut rows, std::slice::from_ref(tool), first);
                        first = false;
                    }
                    continue;
                }
                if message.thinking && !self.show_thinking {
                    continue;
                }
                if !message.user && message.text.trim().is_empty() {
                    continue;
                }
                let top = ui.next_widget_position().y - origin;
                let fingerprint = LayoutCache::fingerprint(message);
                let cached = cache.height(message.id, fingerprint);
                if let Some(height) = cached
                    && !cache.keeps_focus(message.id)
                    && (top + origin > visible.bottom() || top + origin + height < visible.top())
                {
                    cache.skip(ui, height);
                    rows.push(Row {
                        key: RowKey::Message(message.id),
                        top,
                        bottom: ui.next_widget_position().y - origin,
                    });
                    continue;
                }
                ui.push_id(("message", message.id), |ui| {
                    if message.user {
                        Frame::new()
                            .fill(theme::paper(self.dark))
                            .stroke(Stroke::new(1.0_f32, theme::line(self.dark)))
                            .corner_radius(10)
                            .inner_margin(16)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("You")
                                        .small()
                                        .strong()
                                        .color(theme::muted(self.dark)),
                                );
                                ui.add(egui::Label::new(&message.text).selectable(true).wrap());
                                if message.image_count > 0 {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} image{} sent to PI",
                                            message.image_count,
                                            if message.image_count == 1 { "" } else { "s" }
                                        ))
                                        .small()
                                        .color(theme::muted(self.dark)),
                                    );
                                }
                            });
                    } else if message.thinking {
                        ui.label(
                            RichText::new("Thinking")
                                .small()
                                .family(theme::semibold())
                                .color(theme::muted(self.dark)),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&message.text)
                                    .size(14.0)
                                    .color(theme::muted(self.dark)),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if self.preview { "Preview" } else { "PI" })
                                    .small()
                                    .strong()
                                    .color(theme::muted(self.dark)),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let copy = theme::icon_button(
                                    ui,
                                    &format!(
                                        "copy-response-{}-{}",
                                        self.sessions[self.active].id, message.id
                                    ),
                                    theme::Icon::Copy,
                                    "Copy response",
                                    false,
                                );
                                cache.observe_copy(message.id, &copy);
                                if copy.clicked() {
                                    ui.ctx().copy_text(parent.text.clone());
                                }
                            });
                        });
                        ui.add(
                            egui::Label::new(markdown::response(&message.text, self.dark))
                                .selectable(true)
                                .wrap(),
                        );
                    }
                    ui.add_space(16.0);
                });
                let bottom = ui.next_widget_position().y - origin;
                cache.measured(message.id, fingerprint, bottom - top);
                rows.push(Row {
                    key: RowKey::Message(message.id),
                    top,
                    bottom,
                });
            }
        }
        cache.finish();
        if self.viewed_running() {
            let top = ui.next_widget_position().y - origin;
            ui.label(
                RichText::new(if self.preview {
                    "Preparing a preview reply…"
                } else {
                    "PI is working…"
                })
                .color(theme::foreground(theme::ACCENT, self.dark)),
            );
            rows.push(Row {
                key: RowKey::Working,
                top,
                bottom: ui.next_widget_position().y - origin,
            });
        }
        rows
    }
}
