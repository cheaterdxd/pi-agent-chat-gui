use std::time::{Duration, Instant};

mod command_palette;
mod context_meter;
mod live;
mod management;
mod model_picker;
mod navigation;
mod persistence;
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
    pi_path: String,
    notice: String,
    notice_details: bool,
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
        if self.running.is_some() {
            self.notice = "Stop the active run before switching sessions or projects.".into();
        } else if !self.preview && self.live.connected() && index != self.active {
            if !self.live.ready() {
                self.notice = "Wait for the PI connection transition to finish.".into();
                return;
            }
            self.flush_workspace(true);
            self.live.next_session = Some(index);
            self.disconnect_live();
        } else if index < self.sessions.len() {
            self.active = index;
            self.palette.remember(&self.sessions[index].id);
            self.projects[self.sessions[index].project].last_session = index;
            self.workspace_changed();
            self.flush_workspace(false);
        }
    }

    fn new_session(&mut self) {
        if self.running.is_some() || (!self.preview && self.live.connected() && !self.live.ready())
        {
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
        if self.running.is_some() || profile >= self.profiles.len() {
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
        if self.running.is_some() && self.mode == SendMode::Message {
            self.notice =
                "Choose Steer active run or Queue follow-up while the preview is running.".into();
            return;
        }
        let already_running = self.running.is_some();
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
            ui.label(RichText::new("Thinking level").small());
            egui::ComboBox::from_id_salt("thinking")
                .width(78.0)
                .selected_text(engine.thinking.label())
                .show_ui(ui, |ui| {
                    for level in &providers[engine.provider].models[engine.model].thinking {
                        ui.selectable_value(&mut engine.thinking, *level, level.label());
                    }
                });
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
                let queue_button =
                    theme::icon_button(ui, "run-queue", theme::Icon::Queue, &queue, self.inspector);
                if count > 0 {
                    theme::icon_badge(ui, &queue_button, count);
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
        ui.add(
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
        ui.add_enabled_ui(self.running.is_none(), |ui| {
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
        if self.running.is_some() {
            ui.label("Stop the preview run to change setup.");
        }
    }

    fn composer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let mut send = false;
        let input_id = ui.make_persistent_id(("message-draft", self.active));
        let focused = ui.memory(|memory| memory.has_focus(input_id));
        Frame::new()
            .fill(theme::paper(self.dark))
            .stroke(Stroke::new(
                if focused { 2.0_f32 } else { 1.0_f32 },
                if focused {
                    theme::foreground(theme::ACCENT, self.dark)
                } else {
                    theme::line(self.dark)
                },
            ))
            .corner_radius(10)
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
                    .frame(false);
                let response = ui
                    .add_sized([ui.available_width(), 48.0], edit)
                    .labelled_by(label.id);
                if response.changed() {
                    self.workspace_changed();
                }
                if response.has_focus()
                    && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                {
                    send = true;
                }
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.running.is_some()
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
                        if ui
                            .add(theme::primary(if self.mode == SendMode::FollowUp {
                                "Add to queue"
                            } else if self.preview {
                                "Send preview"
                            } else {
                                "Send to PI"
                            }))
                            .on_hover_text("Ctrl+Enter to send")
                            .clicked()
                        {
                            send = true;
                        }
                        self.model_button(ui);
                    });
                });
            });
        if send {
            self.submit();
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
        self.poll_workspace(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.begin_workspace_close(ctx);
        }
        if self.workspace_loading() && !self.workspace_closing() {
            self.workspace_loading_screen(ctx);
            return;
        }
        if !self.preview && !self.workspace_loading() {
            self.poll_live(ctx);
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
            self.workspace_close_screen(ctx);
            return;
        }
        let settings = self.workspace_settings();
        self.show(ctx);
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
    }
}
