use std::{
    path::Path,
    time::{Duration, Instant},
};

mod command_palette;
mod composer_autocomplete;
mod composer_images;
mod context_meter;
mod live;
mod management;
mod model_picker;
mod navigation;
mod package_settings;
mod persistence;
mod resource_center;
mod runtime;
mod session_list;
mod settings;
#[cfg(test)]
mod tests;
mod tool_timeline;
mod transcript;

use crate::{
    demo::{self, Engine, HarnessProfile, Message, Project, Provider, Resource, SendMode, Session},
    theme,
};
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, Stroke, Vec2};
use settings::{ProviderDraft, SettingsTab};

pub struct HarnessApp {
    window_registration: Option<crate::single_instance::WindowRegistration>,
    preview: bool,
    persistence: Option<persistence::Persistence>,
    live: live::Live,
    runtimes: runtime::RuntimeManager,
    launch_read_only: bool,
    launch_skip_project: bool,
    autocomplete: composer_autocomplete::ComposerAutocomplete,
    image_paste: Option<crate::image_paste::ImagePaste>,
    image_paste_pending: Option<String>,
    composer_input: Option<(String, egui::Id)>,
    focus_composer: bool,
    composer_images: std::collections::HashMap<String, Vec<ComposerImage>>,
    next_image_id: u64,
    attachment_send: Option<PendingAttachmentSend>,
    sessions: Vec<Session>,
    projects: Vec<Project>,
    profiles: Vec<HarnessProfile>,
    providers: Vec<Provider>,
    resources: Vec<Resource>,
    resource_kind: demo::ResourceKind,
    active: usize,
    mode: SendMode,
    dark: bool,
    inspector: bool,
    navigation_open: bool,
    show_thinking: bool,
    show_tools: bool,
    settings: bool,
    settings_tab: SettingsTab,
    selected_profile: usize,
    selected_provider: usize,
    provider_draft: ProviderDraft,
    editing_project: Option<usize>,
    project_name: String,
    project_folder: String,
    project_profile: usize,
    new_model: String,
    applied_config: bool,
    setup_expanded: bool,
    model_picker: model_picker::PickerState,
    palette: command_palette::Palette,
    session_list: session_list::SessionList,
    management: Option<management::Dialog>,
    management_error: String,
    queue_recovery: Option<String>,
    transcripts: std::collections::HashMap<String, transcript::ViewState>,
    transcript_layout: transcript::LayoutCache,
    running: Option<(usize, Instant)>,
    packages: package_settings::Panel,
    pi_path: String,
    notice: String,
    notice_details: bool,
}

#[derive(Clone)]
struct ComposerImage {
    id: u64,
    width: usize,
    height: usize,
    png: std::sync::Arc<[u8]>,
    base64: std::sync::Arc<str>,
    texture: egui::TextureHandle,
}

struct PendingAttachmentSend {
    session_id: String,
    folder: std::path::PathBuf,
    generation: u64,
    run_revision: u64,
    draft: String,
    mode: SendMode,
    busy: bool,
    job: crate::file_search::ResolveJob,
    prepared: Option<String>,
}

impl HarnessApp {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx, false);
        let (projects, sessions) = demo::workspace();
        let providers = demo::providers();
        let provider_draft = ProviderDraft::from(&providers[0]);
        let project_name = projects[0].name.clone();
        let project_folder = projects[0].folder.clone();
        Self {
            window_registration: None,
            preview: true,
            persistence: None,
            live: live::Live::default(),
            runtimes: runtime::RuntimeManager::default(),
            launch_read_only: true,
            launch_skip_project: true,
            autocomplete: composer_autocomplete::ComposerAutocomplete::default(),
            image_paste: None,
            image_paste_pending: None,
            composer_input: None,
            focus_composer: false,
            composer_images: std::collections::HashMap::new(),
            next_image_id: 1,
            attachment_send: None,
            sessions,
            projects,
            profiles: demo::profiles(),
            providers,
            resources: demo::resources(),
            resource_kind: demo::ResourceKind::Tool,
            active: 0,
            mode: SendMode::Message,
            dark: false,
            inspector: false,
            navigation_open: true,
            show_thinking: false,
            show_tools: true,
            settings: false,
            settings_tab: SettingsTab::Connection,
            selected_profile: 0,
            selected_provider: 0,
            provider_draft,
            editing_project: Some(0),
            project_name,
            project_folder,
            project_profile: 0,
            new_model: String::new(),
            applied_config: false,
            setup_expanded: false,
            model_picker: model_picker::PickerState::default(),
            palette: command_palette::Palette::default(),
            session_list: session_list::SessionList::default(),
            management: None,
            management_error: String::new(),
            queue_recovery: None,
            transcripts: std::collections::HashMap::new(),
            transcript_layout: transcript::LayoutCache::default(),
            running: None,
            packages: Default::default(),
            pi_path: "pi.exe".into(),
            notice: "Preview only. PI is disconnected; projects, settings and messages reset when the app closes.".into(),
            notice_details: false,
        }
    }

    pub fn with_window_registration(
        mut self,
        registration: crate::single_instance::WindowRegistration,
    ) -> Self {
        self.window_registration = Some(registration);
        self
    }

    fn project_id(&self) -> usize {
        self.sessions[self.active].project
    }

    fn select_session(&mut self, index: usize) {
        if index >= self.sessions.len() {
            return;
        }
        if self.preview && self.viewed_running() {
            self.notice = "Stop the active preview before switching sessions or projects.".into();
        } else if index < self.sessions.len() {
            if !self.preview {
                self.switch_live_view(index);
            }
            self.active = index;
            self.palette.remember(&self.sessions[index].id);
            self.projects[self.sessions[index].project].last_session = index;
            self.workspace_changed();
            self.flush_workspace(false);
        }
    }

    fn new_session(&mut self) {
        if self.preview && self.viewed_running() {
            self.notice = "Wait until the active run or connection transition finishes before creating a session.".into();
            return;
        }
        if self.sessions.len() >= 10_000 {
            self.notice =
                "The workspace limit is 10000 sessions. Remove a session before creating another."
                    .into();
            return;
        }
        let project_id = self.project_id();
        let project = &self.projects[project_id];
        self.sessions.push(Session::in_project(
            project_id,
            &project.folder,
            project.default_profile,
            &self.profiles[project.default_profile],
        ));
        self.select_session(self.sessions.len() - 1);
        if self.preview || !self.live.connected() {
            self.projects[project_id].last_session = self.active;
        }
    }

    fn apply_profile(&mut self, profile: usize) {
        if !self.preview {
            self.notice = "GUI profile templates are not applied to live PI yet. Use the runtime connection mode and PI configuration.".into();
            return;
        }
        if self.viewed_running() || profile >= self.profiles.len() {
            return;
        }
        let session = &mut self.sessions[self.active];
        session.profile_id = profile;
        session.harness = self.profiles[profile].clone();
        session.engine = demo::normalize_engine(session.harness.default_engine, &self.providers);
        self.notice =
            "Profile snapshot applied locally to this session. No PI configuration changed.".into();
    }

    fn submit(&mut self) {
        if self.management.is_some() {
            return;
        }
        if !self.preview {
            self.submit_live();
            return;
        }
        if self.sessions[self.active].draft.trim().is_empty() {
            return;
        }
        if self.viewed_running() && self.mode == SendMode::Message {
            self.notice =
                "Choose Steer active run or Queue follow-up while the preview is running.".into();
            return;
        }
        let already_running = self.viewed_running();
        if self.sessions[self.active].send(self.mode) && !already_running {
            self.running = Some((self.active, Instant::now()));
            self.notice = "Simulating locally. No model, tool or provider is connected.".into();
        } else if self.mode == SendMode::FollowUp {
            self.notice = "Follow-up added to the local demo queue. It will not execute.".into();
        }
    }

    fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
        let color = theme::foreground(color, ui.visuals().dark_mode);
        Frame::new()
            .fill(color.gamma_multiply(0.09))
            .corner_radius(5)
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(12.0).color(color));
            });
    }

    /// Shared selectors for session overrides and profile defaults. Data is illustrative.
    fn engine_controls(ui: &mut egui::Ui, providers: &[Provider], engine: &mut Engine) {
        *engine = demo::normalize_engine(*engine, providers);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Provider").small());
            let previous = engine.provider;
            egui::ComboBox::from_id_salt("provider")
                .width(100.0)
                .selected_text(&providers[engine.provider].name)
                .show_ui(ui, |ui| {
                    for (id, provider) in providers.iter().enumerate() {
                        ui.selectable_value(&mut engine.provider, id, &provider.name);
                    }
                });
            if engine.provider != previous {
                engine.model = 0;
                engine.thinking = demo::Thinking::Off;
            }
            ui.label(RichText::new("Model").small());
            let provider = &providers[engine.provider];
            egui::ComboBox::from_id_salt("model")
                .width(155.0)
                .selected_text(&provider.models[engine.model].name)
                .show_ui(ui, |ui| {
                    for (id, model) in provider.models.iter().enumerate() {
                        ui.selectable_value(&mut engine.model, id, &model.name)
                            .on_hover_text(&model.id);
                    }
                });
            *engine = demo::normalize_engine(*engine, providers);
            let thinking_label_width = ui
                .painter()
                .layout_no_wrap(
                    "Thinking level".into(),
                    egui::TextStyle::Small.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
                .size()
                .x;
            // Reserve the complete group so the wrapped row moves the label
            // and ComboBox together instead of expanding the settings window.
            ui.allocate_ui_with_layout(
                Vec2::new(
                    thinking_label_width + ui.spacing().item_spacing.x + 78.0,
                    ui.spacing().interact_size.y,
                ),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(RichText::new("Thinking level").small());
                    egui::ComboBox::from_id_salt("thinking")
                        .width(78.0)
                        .selected_text(engine.thinking.label())
                        .show_ui(ui, |ui| {
                            for level in &providers[engine.provider].models[engine.model].thinking {
                                ui.selectable_value(&mut engine.thinking, *level, level.label());
                            }
                        });
                },
            );
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if theme::icon_button(
                ui,
                "sidebar",
                theme::Icon::Sidebar(self.navigation_open),
                if self.navigation_open {
                    "Hide sidebar"
                } else {
                    "Show sidebar"
                },
                self.navigation_open,
            )
            .clicked()
            {
                self.navigation_open = !self.navigation_open;
            }
            let gap = ui.spacing().item_spacing.x;
            let connection_width = if self.preview {
                0.0
            } else {
                let label = if self.live.connected() {
                    self.live.label()
                } else {
                    "Connect PI"
                };
                (ui.painter()
                    .layout_no_wrap(
                        label.into(),
                        egui::TextStyle::Button.resolve(ui.style()),
                        ui.visuals().text_color(),
                    )
                    .size()
                    .x
                    + 2.0 * ui.spacing().button_padding.x)
                    .max(80.0)
                    + gap
            };
            let controls = 2.0 * (theme::ICON_BUTTON_SIZE + gap) + connection_width;
            let title_width = (ui.available_width() - controls).max(60.0);
            ui.allocate_ui_with_layout(
                Vec2::new(title_width, 32.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(Vec2::new(title_width, 32.0));
                    ui.add(
                        egui::Label::new(theme::title(&self.sessions[self.active].title))
                            .truncate(),
                    )
                    .on_hover_text(&self.sessions[self.active].title);
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = self.sessions[self.active].queue.len();
                let queue = if count == 0 {
                    "Run & queue".into()
                } else {
                    format!("Run & queue ({count})")
                };
                let activity = if self.preview {
                    0
                } else {
                    self.activity_count()
                };
                let queue = if activity > 0 {
                    format!("{queue} · Activity ({activity})")
                } else {
                    queue
                };
                let queue_button =
                    theme::icon_button(ui, "run-queue", theme::Icon::Queue, &queue, self.inspector);
                if count.max(activity) > 0 {
                    theme::icon_badge(ui, &queue_button, count.max(activity));
                }
                if queue_button.clicked() {
                    self.inspector = !self.inspector;
                }
                if theme::icon_button(
                    ui,
                    "session-settings",
                    theme::Icon::Sliders,
                    "Session settings",
                    self.setup_expanded,
                )
                .clicked()
                {
                    self.setup_expanded = true;
                }
                if !self.preview {
                    if !self.live.connected() {
                        if ui.add(theme::primary("Connect PI")).clicked() {
                            self.connect_live(ui.ctx());
                        }
                    } else if ui
                        .button(self.live.label())
                        .on_hover_text("Connection details and runtime settings")
                        .clicked()
                    {
                        self.setup_expanded = true;
                    }
                }
            });
        });
        let session = &self.sessions[self.active];
        let summary = if self.preview {
            "Preview"
        } else if self.live.read_only {
            "Read-only tools"
        } else {
            "Installed PI configuration"
        };
        ui.horizontal(|ui| {
        let width = (ui.available_width() - 168.0 - 2.0 * ui.spacing().item_spacing.x).max(0.0);
        ui.add_sized([width, 28.0],
            egui::Label::new(
                RichText::new(format!(
                    "{}  /  {summary}",
                    self.projects[session.project].name
                ))
                .small()
                .color(theme::muted(self.dark)),
            )
            .truncate(),
        )
        .on_hover_text(format!("Working folder: {}\n{summary}", session.folder));
        for (label, visible, hint) in [
            ("Thinking", &mut self.show_thinking, "Show thinking shared by PI when available. Model settings stay unchanged."),
            ("Tool calls", &mut self.show_tools, "Show tool calls and results in the conversation. Tools can still run while hidden."),
        ] {
            if ui.add_sized([84.0, 28.0], theme::toggle(label, *visible)).on_hover_text(hint).clicked() {
                *visible = !*visible;
            }
        }
        });
        ui.add_space(4.0);
        ui.separator();
    }

    fn session_setup_window(&mut self, ctx: &egui::Context) {
        if !self.setup_expanded {
            return;
        }
        let response = egui::Modal::new(egui::Id::new("session-controls")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 80.0).clamp(280.0, 560.0));
            ui.horizontal(|ui| {
                ui.heading("Session");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::icon_button(
                        ui,
                        "close-session",
                        theme::Icon::Close,
                        "Close session settings",
                        false,
                    )
                    .clicked()
                    {
                        self.setup_expanded = false;
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 200.0).max(160.0))
                .show(ui, |ui| {
                    self.session_organization_ui(ui);
                    if self.preview {
                        self.session_setup(ui);
                    } else {
                        self.live_setup(ui);
                    }
                });
            ui.separator();
            if ui
                .button("Session details")
                .on_hover_text("Read-only model, tools and effective configuration")
                .clicked()
            {
                self.applied_config = true;
                self.setup_expanded = false;
            }
        });
        if response.should_close() {
            self.setup_expanded = false;
        }
    }

    fn session_setup(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Preview settings · this session only")
                .small()
                .color(theme::muted(self.dark)),
        );
        ui.add_enabled_ui(!self.viewed_running(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Agent profile");
                let mut profile = self.sessions[self.active].profile_id;
                egui::ComboBox::from_id_salt("session-harness").width(180.0)
                    .selected_text(&self.sessions[self.active].harness.name).show_ui(ui, |ui| {
                        for (id, item) in self.profiles.iter().enumerate() { ui.selectable_value(&mut profile, id, &item.name); }
                    });
                if profile != self.sessions[self.active].profile_id { self.apply_profile(profile); }
                if ui.button("Re-apply").on_hover_text("Replace this session's snapshot and model overrides with the latest profile template").clicked() { self.apply_profile(profile); }
            });
        });
        if ui.button("Choose model & thinking").clicked() {
            self.setup_expanded = false;
            self.model_picker.request_open = true;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Agent profiles").clicked() {
                self.open_settings(SettingsTab::Profiles);
            }
            if ui.button("Model providers").clicked() {
                self.open_settings(SettingsTab::Providers);
            }
        });
        if self.viewed_running() {
            ui.label("Stop the preview run to change setup.");
        }
    }

    fn composer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let ctx = ui.ctx().clone();
        let input_id = ui.make_persistent_id(("message-draft", &self.sessions[self.active].id));
        let focus_composer = std::mem::take(&mut self.focus_composer);
        if focus_composer {
            ctx.memory_mut(|memory| memory.request_focus(input_id));
        }
        let ime_owns_keys = ctx.input(|input| self.autocomplete.ime_owns_keys(&input.events));
        let completion_enabled = !self.preview
            && !self.settings
            && self.management.is_none()
            && !self.palette.open
            && !self.setup_expanded
            && self.live.dialog.is_none();
        if !completion_enabled {
            self.autocomplete.close();
        }
        if completion_enabled {
            let session = &self.sessions[self.active];
            self.autocomplete
                .set_workspace(&session.id, Path::new(&session.folder));
            if !ime_owns_keys {
                self.autocomplete_keys(&ctx, input_id);
            }
        }

        let mut send = false;
        let mut paste_image = false;
        let mut input_rect = egui::Rect::NOTHING;
        let mut cursor_char = None;
        let focused_before = ui.memory(|memory| memory.has_focus(input_id));
        Frame::new()
            .fill(theme::paper(self.dark))
            .stroke(Stroke::new(
                if focused_before { 2.0_f32 } else { 1.0_f32 },
                if focused_before {
                    theme::foreground(theme::ACCENT, self.dark)
                } else {
                    theme::line(self.dark)
                },
            ))
            .corner_radius(theme::CONTROL_RADIUS)
            .inner_margin(12)
            .show(ui, |ui| {
                let label = ui
                    .allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 24.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let label = ui.label(
                                RichText::new("Message agent")
                                    .family(theme::semibold())
                                    .size(13.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                self.context_meter(ui);
                                let target = &self.sessions[self.active];
                                ui.add(egui::Label::new(RichText::new(format!("To: {} / {}", self.projects[target.project].name, target.title)).small().color(theme::muted(self.dark))).truncate())
                                    .on_hover_text(format!("Send, Stop, model and thinking apply to this session.\nWorking folder: {}", target.folder));
                            });
                            label
                        },
                    )
                    .inner;
                let edit = egui::TextEdit::multiline(&mut self.sessions[self.active].draft)
                    .id(input_id)
                    .hint_text("Describe the task you want the agent to do…")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .min_size(Vec2::new(ui.available_width(), 48.0))
                    .frame(false);
                let output = edit.show(ui);
                let response = output.response.labelled_by(label.id);
                self.composer_input = (completion_enabled && !ime_owns_keys)
                    .then(|| (self.sessions[self.active].id.clone(), input_id));
                input_rect = response.rect;
                cursor_char = output
                    .cursor_range
                    .filter(|_| response.has_focus())
                    .and_then(|range| {
                        (range.primary.ccursor.index == range.secondary.ccursor.index)
                            .then_some(range.primary.ccursor.index)
                    });
                if focus_composer {
                    let end = self.sessions[self.active].draft.chars().count();
                    cursor_char = Some(end);
                    if let Some(mut state) = egui::text_edit::TextEditState::load(&ctx, input_id) {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(end),
                            )));
                        state.store(&ctx, input_id);
                    }
                    ctx.memory_mut(|memory| memory.request_focus(input_id));
                }
                if response.changed() {
                    self.workspace_changed();
                }
                if response.has_focus()
                    && !ime_owns_keys
                    && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                {
                    send = true;
                }
                self.composer_image_tray(ui);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("send-mode")
                        .selected_text(self.mode.label())
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for mode in [SendMode::Message, SendMode::Steer, SendMode::FollowUp] {
                                ui.selectable_value(&mut self.mode, mode, mode.label());
                            }
                        })
                        .response
                        .on_hover_text(self.mode.purpose());
                    if !self.preview {
                        let paste = ui.add_enabled_ui(
                            completion_enabled
                                && self.image_paste_pending.is_none()
                                && self.attachment_send.is_none(),
                            |ui| {
                                theme::icon_button(
                                    ui,
                                    "paste-image",
                                    theme::Icon::Image,
                                    "Paste image from clipboard",
                                    false,
                                )
                            },
                        );
                        if paste.inner.clicked() {
                            paste_image = true;
                        }
                        paste.response.on_hover_text(if self.image_paste_pending.is_some() {
                            "Reading an image from the clipboard…"
                        } else {
                            "Paste image from clipboard (Ctrl+V while this composer is focused)."
                        });
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.viewed_running()
                            && ui
                                .button(if self.preview {
                                    "Stop demo"
                                } else {
                                    "Stop task"
                                })
                                .clicked()
                        {
                            if self.preview {
                                self.running = None;
                                self.notice =
                                    "Simulation stopped. No PI process was involved.".into();
                            } else {
                                self.stop_live();
                            }
                        }
                        let preparing_image = self.active_image_paste_pending();
                        let send_enabled = self.attachment_send.is_none() && !preparing_image;
                        if ui
                            .add_enabled(
                                send_enabled,
                                theme::primary(if preparing_image {
                                    "Preparing image…"
                                } else if self.attachment_send.is_some() {
                                    "Preparing files…"
                                } else if self.mode == SendMode::FollowUp {
                                    "Add to queue"
                                } else if self.preview {
                                    "Send preview"
                                } else {
                                    "Send to PI"
                                }),
                            )
                            .on_hover_text("Ctrl+Enter to send")
                            .clicked()
                        {
                            send = true;
                        }
                        self.model_button(ui);
                    });
                });
                if self.attachment_send.is_some() && ui.button("Cancel file preparation").clicked()
                {
                    self.cancel_attachment_send();
                    self.notice = "File preparation cancelled. Your draft is preserved.".into();
                }
                if !self.preview
                    && let Ok(mentions) =
                        crate::file_search::selected_mentions(&self.sessions[self.active].draft)
                    && !mentions.is_empty()
                {
                    let mut remove = None;
                    ui.horizontal_wrapped(|ui| {
                        for mention in &mentions {
                            if ui
                                .small_button(format!("Remove {}", mention.path))
                                .on_hover_text(
                                    "Remove this file reference; the file is not deleted.",
                                )
                                .clicked()
                            {
                                remove = Some((mention.start, mention.end));
                            }
                        }
                    });
                    if let Some((start, end)) = remove {
                        self.sessions[self.active]
                            .draft
                            .replace_range(start..end, "");
                        self.cancel_attachment_send();
                        self.autocomplete.close();
                        cursor_char = None;
                        self.workspace_changed();
                    }
                }
            });

        if paste_image {
            self.request_image_paste(&ctx);
        }
        if completion_enabled && !ime_owns_keys {
            let keep_open = self.autocomplete.popup_rect().is_some_and(|rect| {
                ctx.input(|input| {
                    input
                        .pointer
                        .hover_pos()
                        .is_some_and(|pos| rect.contains(pos))
                })
            });
            self.autocomplete.observe(
                &self.sessions[self.active].draft,
                cursor_char,
                keep_open,
                Instant::now(),
            );
            self.autocomplete.service_files(&ctx, Instant::now());
            self.autocomplete_overlay(&ctx, input_rect, input_id);
        }
        if send {
            self.submit();
        }
    }

    fn autocomplete_keys(&mut self, ctx: &egui::Context, input_id: egui::Id) {
        if !self.autocomplete.open
            || !ctx.memory(|memory| memory.has_focus(input_id))
            || self.settings
            || self.management.is_some()
            || self.palette.open
            || self.setup_expanded
        {
            return;
        }
        let action = ctx.input_mut(|input| {
            for (key, action) in [
                (egui::Key::Escape, 0_u8),
                (egui::Key::ArrowUp, 1),
                (egui::Key::ArrowDown, 2),
                (egui::Key::Tab, 3),
                (egui::Key::Enter, 4),
            ] {
                if input.key_pressed(key) && input.consume_key(egui::Modifiers::NONE, key) {
                    return Some(action);
                }
            }
            None
        });
        match action {
            Some(0) => self.autocomplete.dismiss(),
            Some(1) => {
                let count = self.autocomplete.item_count(&self.live.commands);
                self.autocomplete.move_selection(false, count);
            }
            Some(2) => {
                let count = self.autocomplete.item_count(&self.live.commands);
                self.autocomplete.move_selection(true, count);
            }
            Some(3 | 4) => {
                let count = self.autocomplete.item_count(&self.live.commands);
                if count == 0 {
                    if action == Some(3) {
                        self.autocomplete.dismiss();
                    }
                    return;
                }
                let draft = &self.sessions[self.active].draft;
                if let Some((replacement, cursor)) = self.autocomplete.replacement(
                    draft,
                    &self.live.commands,
                    self.autocomplete.selected(),
                ) {
                    self.sessions[self.active].draft = replacement;
                    self.workspace_changed();
                    self.autocomplete.close();
                    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, input_id) {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(cursor),
                            )));
                        state.store(ctx, input_id);
                    }
                    ctx.memory_mut(|memory| memory.request_focus(input_id));
                }
            }
            _ => {}
        }
    }

    fn autocomplete_overlay(
        &mut self,
        ctx: &egui::Context,
        input_rect: egui::Rect,
        input_id: egui::Id,
    ) {
        use composer_autocomplete::TriggerKind;
        if !self.autocomplete.open {
            self.autocomplete.set_popup_rect(None);
            return;
        }
        let Some(trigger) = self.autocomplete.active.clone() else {
            return;
        };
        let commands = if trigger.kind == TriggerKind::Slash {
            self.autocomplete.commands(&self.live.commands)
        } else {
            Vec::new()
        };
        let files = if trigger.kind == TriggerKind::File {
            self.autocomplete.files().to_vec()
        } else {
            Vec::new()
        };
        let count = if trigger.kind == TriggerKind::Slash {
            commands.len()
        } else {
            files.len()
        };
        let screen_rect = ctx.screen_rect();
        let width = input_rect
            .width()
            .min(620.0)
            .min((screen_rect.width() - 16.0).max(1.0));
        let height = 292.0_f32.min((screen_rect.height() - 16.0).max(1.0));
        let min_x = screen_rect.left() + 8.0;
        let max_x = (screen_rect.right() - width - 8.0).max(min_x);
        let pos = egui::pos2(
            input_rect.left().clamp(min_x, max_x),
            (input_rect.top() - height - 6.0).max(screen_rect.top() + 8.0),
        );
        let scroll_to_selection = self.autocomplete.take_selection_scroll();
        let pointer_moved = ctx.input(|input| input.pointer.delta() != Vec2::ZERO);
        let mut chosen = None;
        let mut retry_command_discovery = false;
        let response = egui::Area::new(egui::Id::new("composer-autocomplete"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                ui.set_width(width);
                Frame::new()
                    .fill(theme::paper(self.dark))
                    .stroke(Stroke::new(1.0_f32, theme::line(self.dark)))
                    .corner_radius(theme::CONTROL_RADIUS)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if trigger.kind == TriggerKind::Slash {
                                "PI commands"
                            } else {
                                "Session files"
                            }).family(theme::semibold()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new("↑ ↓ · Tab/Enter select · Esc close").size(10.0).color(theme::muted(self.dark)));
                            });
                        });
                        ui.separator();
                        if trigger.kind == TriggerKind::Slash {
                            if !self.live.connected() {
                                ui.label("Connect PI to discover commands. You can type commands manually while disconnected.");
                            } else if self.live.read_only {
                                let warning = theme::foreground(theme::AMBER, self.dark);
                                let fill = if self.dark {
                                    Color32::from_rgb(61, 52, 38)
                                } else {
                                    Color32::from_rgb(255, 247, 230)
                                };
                                Frame::new()
                                    .fill(fill)
                                    .stroke(Stroke::new(1.0_f32, warning))
                                    .corner_radius(theme::CONTROL_RADIUS)
                                    .inner_margin(8)
                                    .show(ui, |ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new("Read-only connection")
                                                    .family(theme::semibold())
                                                    .color(warning),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new("PI command discovery is disabled for this connection.")
                                                        .color(theme::ink(self.dark)),
                                                )
                                                .wrap(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new("You can still type a command manually.")
                                                        .color(theme::muted(self.dark)),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    });
                            } else if !self.live.commands_loaded {
                                ui.label("Loading PI command catalog… You can keep typing or send a command manually.");
                            } else if let Some(error) = &self.live.commands_error {
                                ui.add(egui::Label::new(RichText::new(error).color(theme::muted(self.dark))).wrap());
                                ui.label("You can still type a command manually.");
                                if ui.button("Retry command discovery").clicked() {
                                    retry_command_discovery = true;
                                }
                            } else if commands.is_empty() {
                                ui.label("No matching PI commands. Continue typing to send a command manually.");
                            } else {
                                egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                                    for (index, command) in commands.iter().enumerate() {
                                        let label = format!("/{}   ·   {}", command.name, command.source.label());
                                        let response = ui.add_sized(
                                            [ui.available_width(), 28.0],
                                            theme::toggle(&label, index == self.autocomplete.selected()),
                                        );
                                        if response.hovered() && pointer_moved {
                                            self.autocomplete.set_selected(index, count);
                                        }
                                        if scroll_to_selection && index == self.autocomplete.selected() {
                                            response.scroll_to_me(Some(Align::Center));
                                        }
                                        if response.clicked()
                                            && let Some(value) = self.autocomplete.replacement(
                                                &self.sessions[self.active].draft,
                                                &self.live.commands,
                                                index,
                                            ) {
                                                chosen = Some(value);
                                        }
                                        if !command.description.is_empty() {
                                            ui.add(egui::Label::new(
                                                RichText::new(&command.description).size(11.0).color(theme::muted(self.dark)),
                                            ).wrap());
                                        }
                                    }
                                });
                            }
                            if self.live.connected() && !self.live.read_only && self.live.commands_loaded && self.live.commands_error.is_none()
                                && ui.small_button("Refresh commands").clicked() {
                                retry_command_discovery = true;
                            }
                        } else {
                            match self.autocomplete.file_status() {
                                crate::file_search::IndexStatus::Idle => { ui.label("Waiting to search this session's working folder…"); }
                                crate::file_search::IndexStatus::Loading => { ui.label("Searching this session's working folder…"); }
                                crate::file_search::IndexStatus::Failed(error) => {
                                    ui.add(egui::Label::new(RichText::new(error).color(theme::muted(self.dark))).wrap());
                                    if ui.button("Retry file search").clicked() {
                                        self.autocomplete.retry_files();
                                    }
                                    ui.label("You can still type without attaching a file.");
                                }
                                crate::file_search::IndexStatus::Ready { truncated } => {
                                    if *truncated {
                                        ui.label("Search results are bounded; some files may be omitted.");
                                    }
                                    if files.is_empty() {
                                        ui.label("No matching files. Keep typing or send without an attachment.");
                                    } else {
                                        egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                                            for (index, path) in files.iter().enumerate() {
                                                let response = ui.add_sized(
                                                    [ui.available_width(), 28.0],
                                                    theme::toggle(path, index == self.autocomplete.selected()),
                                                );
                                                if response.hovered() && pointer_moved {
                                                    self.autocomplete.set_selected(index, count);
                                                }
                                                if scroll_to_selection && index == self.autocomplete.selected() {
                                                    response.scroll_to_me(Some(Align::Center));
                                                }
                                                if response.clicked()
                                                    && let Some(value) = self.autocomplete.replacement(
                                                        &self.sessions[self.active].draft,
                                                        &self.live.commands,
                                                        index,
                                                    ) {
                                                        chosen = Some(value);
                                                }
                                            }
                                        });
                                    }
                                    ui.add(egui::Label::new(RichText::new("Send reads current file contents. PI stores sent context; GUI attachment recovery keeps references.").size(10.0).color(theme::muted(self.dark))).wrap());
                                    if ui.small_button("Refresh file search").clicked() {
                                        self.autocomplete.retry_files();
                                    }
                                }
                            }
                        }
                    });
            });
        self.autocomplete
            .set_popup_rect(Some(response.response.rect));
        if retry_command_discovery {
            self.retry_live_commands();
        }
        if let Some((draft, cursor)) = chosen {
            self.sessions[self.active].draft = draft;
            self.workspace_changed();
            self.autocomplete.close();
            if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, input_id) {
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(cursor),
                    )));
                state.store(ctx, input_id);
            }
            ctx.memory_mut(|memory| memory.request_focus(input_id));
        }
    }
}

impl eframe::App for HarnessApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Remove our Win32 property before eframe destroys the native window.
        self.window_registration = None;
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Once the final acknowledged snapshot is accepted for close, stop mutating
        // GUI metadata while eframe processes the explicit Close command.
        if self.workspace_allow_close() {
            return;
        }
        let paste_requested = self
            .window_registration
            .as_ref()
            .is_some_and(|registration| registration.take_image_paste_requests() > 0);
        if paste_requested && self.composer_image_shortcut_enabled(ctx) {
            self.request_image_paste(ctx);
        }
        self.poll_image_paste(ctx);
        self.poll_workspace(ctx);
        self.poll_packages(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.packages.busy() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.notice = "Wait for package settings to finish, then close again.".into();
            } else {
                self.begin_workspace_close(ctx);
            }
        }
        if self.workspace_loading() && !self.workspace_closing() {
            if let Some(registration) = &self.window_registration {
                registration.set_composer_focused(false);
            }
            self.workspace_loading_screen(ctx);
            return;
        }
        if !self.preview && !self.workspace_loading() {
            self.poll_live(ctx);
            if self.autocomplete.poll_files() {
                ctx.request_repaint();
            }
            self.poll_attachment_send();
        }
        if self.preview
            && let Some((index, started)) = self.running
        {
            if started.elapsed() > Duration::from_millis(1800) {
                self.sessions[index].messages.push(Message::new(false, "This is a local preview response. Nothing was sent to PI or to the selected provider. Model and harness choices are in-memory demo settings."));
                self.running = None;
                self.notice = "Demo complete. No tokens used and no tools executed.".into();
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.workspace_closing() {
            self.cancel_attachment_send();
            self.autocomplete.close();
            if let Some(registration) = &self.window_registration {
                registration.set_composer_focused(false);
            }
            self.workspace_close_screen(ctx);
            return;
        }
        let settings = self.workspace_settings();
        self.show(ctx);
        if self.attachment_send.is_some() {
            self.finish_attachment_send();
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.workspace_settings() != settings {
            self.workspace_changed();
        }
        self.tick_workspace(ctx);
    }
}

impl HarnessApp {
    fn show(&mut self, ctx: &egui::Context) {
        self.management_window(ctx);
        let palette_action = self.command_palette(ctx);
        egui::TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(theme::sidebar(self.dark)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if self.workspace_attention()
                        && ui
                            .small_button("GUI save")
                            .on_hover_text(self.workspace_status())
                            .clicked()
                    {
                        self.open_settings(SettingsTab::Connection);
                    }
                    if ui
                        .small_button("Details")
                        .on_hover_text("Read the full last event")
                        .clicked()
                    {
                        self.notice_details = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.notice)
                                .size(12.0)
                                .color(theme::muted(self.dark)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.notice);
                });
            });
        self.sidebar(ctx);
        self.inspector(ctx);
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::canvas(self.dark))
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                self.runtime_navigation(ui);
                self.header(ui);
                egui::TopBottomPanel::bottom("message-panel")
                    .frame(Frame::new())
                    .show_inside(ui, |ui| self.composer(ui));
                self.conversation(ui);
            });
        self.run_details_window(ctx);
        self.session_setup_window(ctx);
        if self.notice_details {
            egui::Window::new("Last event")
                .open(&mut self.notice_details)
                .collapsible(false)
                .default_width(480.0)
                .max_width((ctx.screen_rect().width() - 80.0).max(280.0))
                .show(ctx, |ui| {
                    ui.add(egui::Label::new(&self.notice).selectable(true).wrap());
                });
        }
        if !self.preview {
            self.live_dialog(ctx);
        }
        if self.settings {
            self.settings_window(ctx);
        }
        if self.applied_config {
            self.applied_window(ctx);
        }
        if let Some(action) = palette_action {
            self.run_palette_action(action);
        }
        self.finish_palette(ctx);
        if let Some(registration) = &self.window_registration {
            registration.set_composer_focused(self.composer_image_shortcut_enabled(ctx));
        }
    }
}
