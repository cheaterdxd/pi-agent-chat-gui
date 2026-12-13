use super::*;
use crate::demo::{Model, ResourceKind};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SettingsTab {
    Connection,
    Resources,
    Projects,
    Providers,
    Profiles,
    Appearance,
    Data,
    About,
}

impl SettingsTab {
    const GROUPS: [(&str, &[Self]); 3] = [
        (
            "PI & agent",
            &[
                Self::Connection,
                Self::Resources,
                Self::Providers,
                Self::Profiles,
            ],
        ),
        ("Workspace", &[Self::Projects]),
        ("Application", &[Self::Appearance, Self::Data, Self::About]),
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Connection => "PI connection",
            Self::Resources => "Resource center",
            Self::Projects => "Projects",
            Self::Providers => "Model providers",
            Self::Profiles => "Agent profiles",
            Self::Appearance => "Appearance",
            Self::Data => "Local data",
            Self::About => "About",
        }
    }
}

pub(super) struct ProviderDraft {
    name: String,
    base_url: String,
    key_env: String,
}
impl From<&Provider> for ProviderDraft {
    fn from(p: &Provider) -> Self {
        Self {
            name: p.name.clone(),
            base_url: p.base_url.clone(),
            key_env: p.key_env.clone(),
        }
    }
}

impl HarnessApp {
    pub(super) fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.settings = true;
        self.setup_expanded = false;
        self.load_project_form(self.project_id());
        self.selected_profile = self.sessions[self.active].profile_id;
        self.selected_provider = self.sessions[self.active].engine.provider;
        self.provider_draft = ProviderDraft::from(&self.providers[self.selected_provider]);
        self.new_model.clear();
    }

    fn load_project_form(&mut self, id: usize) {
        let project = &self.projects[id];
        self.editing_project = Some(id);
        self.project_name = project.name.clone();
        self.project_folder = project.folder.clone();
        self.project_profile = project.default_profile;
    }

    pub(super) fn new_project_form(&mut self) {
        self.editing_project = None;
        self.project_name.clear();
        self.project_folder.clear();
        self.project_profile = 0;
    }

    pub(super) fn save_project(&mut self) {
        if self.running.is_some() {
            return;
        }
        let name = self.project_name.trim();
        let folder = self.project_folder.trim();
        if name.is_empty()
            || folder.is_empty()
            || name.len() > 4096
            || folder.len() > 131_072
            || name.chars().any(char::is_control)
            || folder.contains('\0')
        {
            self.notice =
                "A project needs a valid name (up to 4096 bytes) and working folder.".into();
            return;
        }
        if !self.preview && !std::path::Path::new(folder).is_absolute() {
            self.notice = "Use an absolute working-folder path. Existence and access are checked when connecting PI.".into();
            return;
        }
        let folder_key = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
        if self.projects.iter().enumerate().any(|(id, p)| {
            Some(id) != self.editing_project && folder_key(&p.folder) == folder_key(folder)
        }) {
            self.notice = "That working folder already belongs to a project.".into();
            return;
        }
        if let Some(id) = self.editing_project {
            self.projects[id].name = name.into();
            self.projects[id].folder = folder.into();
            self.projects[id].default_profile = self.project_profile;
            self.notice = "Project defaults updated locally. Existing session folders and harness snapshots are unchanged.".into();
        } else {
            if self.projects.len() >= 1024 || self.sessions.len() >= 10_000 {
                self.notice = "Workspace limit reached (1024 projects / 10000 sessions).".into();
                return;
            }
            let id = self.projects.len();
            let session = self.sessions.len();
            self.sessions.push(Session::in_project(
                id,
                folder,
                self.project_profile,
                &self.profiles[self.project_profile],
            ));
            self.projects.push(Project {
                id: crate::workspace::new_id(),
                name: name.into(),
                folder: folder.into(),
                default_profile: self.project_profile,
                last_session: session,
            });
            self.select_session(session);
            self.editing_project = Some(id);
            self.notice =
                "Project and its first session created locally. Folder is not opened or validated."
                    .into();
        }
        self.workspace_changed();
        self.flush_workspace(false);
    }

    fn projects_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Projects");
        ui.label("Choose where the agent works. Each project groups conversations that share a working folder.");
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let mut selected = self.editing_project;
            egui::ComboBox::from_id_salt("edit-project")
                .width(210.0)
                .selected_text(selected.map_or("New project", |id| self.projects[id].name.as_str()))
                .show_ui(ui, |ui| {
                    for (id, project) in self.projects.iter().enumerate() {
                        ui.selectable_value(&mut selected, Some(id), &project.name);
                    }
                });
            if selected != self.editing_project
                && let Some(id) = selected
            {
                self.load_project_form(id);
            }
            if ui.button("+ Add project").clicked() {
                self.new_project_form();
            }
        });
        ui.add_space(14.0);
        ui.label(RichText::new("Project name").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.project_name)
                .desired_width(f32::INFINITY)
                .hint_text("My project"),
        );
        ui.label(RichText::new("Working folder").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.project_folder)
                .desired_width(f32::INFINITY)
                .hint_text("D:/Projects/my-project"),
        );
        ui.label(
            RichText::new(if self.preview {
                "Typed path only in this preview. Folder existence and access are not checked."
            } else {
                "Absolute path stored locally. Existence and access are checked when connecting PI."
            })
            .small()
            .color(theme::muted(self.dark)),
        );
        ui.add_space(8.0);
        if self.preview {
            ui.label(RichText::new("Default agent profile").strong());
            egui::ComboBox::from_id_salt("project-default-profile")
                .width(190.0_f32.min(ui.available_width()))
                .selected_text(&self.profiles[self.project_profile].name)
                .show_ui(ui, |ui| {
                    for (id, profile) in self.profiles.iter().enumerate() {
                        ui.selectable_value(&mut self.project_profile, id, &profile.name);
                    }
                });
        }
        ui.label(RichText::new(if self.preview {
            "Applies to new sessions only. Existing sessions keep their original folder and profile snapshot."
        } else {
            "Folder changes apply to new sessions. Live tools and instructions come from PI, not GUI profile templates."
        }).small().color(theme::muted(self.dark)));
        ui.add_space(12.0);
        if ui
            .button(if self.editing_project.is_some() {
                "Save project defaults locally"
            } else {
                "Create project locally"
            })
            .clicked()
        {
            self.save_project();
        }
        ui.add_space(16.0);
        if let Some(id) = self.editing_project {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.preview, egui::Button::new("Import PI conversations…"))
                    .clicked()
                {
                    self.open_import(id);
                }
                if ui.button("Delete project from GUI…").clicked() {
                    self.open_management(management::Dialog::DeleteProject(
                        self.projects[id].id.clone(),
                    ));
                }
            });
            ui.label("Delete requires PI disconnected and confirmation. PI files and folders stay on disk.");
            ui.label(RichText::new("Sessions in this project").strong());
            let mut target = None;
            for (index, session) in self
                .sessions
                .iter()
                .enumerate()
                .filter(|(_, s)| s.project == id)
            {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(index == self.active, &session.title)
                        .clicked()
                    {
                        target = Some(index);
                    }
                    ui.label(
                        RichText::new(&session.harness.name)
                            .small()
                            .color(theme::muted(self.dark)),
                    );
                });
            }
            if let Some(index) = target {
                self.select_session(index);
            }
        }
    }

    fn providers_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Model providers");
        ui.label("Set up access to AI models: provider endpoint, credential source and available models. Shared across projects.");
        ui.label(
            RichText::new("Example catalog, not fetched from PI. No credentials are read or sent.")
                .small()
                .color(theme::foreground(theme::AMBER, self.dark)),
        );
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let previous = self.selected_provider;
            egui::ComboBox::from_id_salt("edit-provider")
                .width(200.0)
                .selected_text(&self.providers[self.selected_provider].name)
                .show_ui(ui, |ui| {
                    for (id, provider) in self.providers.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_provider, id, &provider.name);
                    }
                });
            if self.selected_provider != previous {
                self.provider_draft = ProviderDraft::from(&self.providers[self.selected_provider]);
                self.new_model.clear();
            }
            if ui.button("+ Custom provider").clicked() {
                self.providers.push(Provider {
                    name: format!("Custom endpoint {}", self.providers.len() - 2),
                    base_url: "http://localhost:8000/v1".into(),
                    key_env: "CUSTOM_API_KEY".into(),
                    models: vec![Model::sample("Custom model", "custom-model", false)],
                });
                self.selected_provider = self.providers.len() - 1;
                self.provider_draft = ProviderDraft::from(&self.providers[self.selected_provider]);
                self.new_model.clear();
            }
        });
        ui.add_space(12.0);
        ui.label(RichText::new("Display name").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.provider_draft.name).desired_width(f32::INFINITY),
        );
        ui.label(RichText::new("API base URL").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.provider_draft.base_url)
                .desired_width(f32::INFINITY),
        );
        ui.label(RichText::new("API key environment variable").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.provider_draft.key_env)
                .desired_width(f32::INFINITY),
        );
        ui.label(RichText::new("Enter the variable name, not a real secret. OAuth / credential storage will use PI's supported auth flow later.").small().color(theme::muted(self.dark)));
        ui.add_space(10.0);
        if ui.button("Save provider locally").clicked() {
            let name = self.provider_draft.name.trim();
            let url = self.provider_draft.base_url.trim();
            let host = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"));
            if name.is_empty()
                || host.is_none_or(|h| h.is_empty() || h.contains(char::is_whitespace))
            {
                self.notice =
                    "Provider needs a name and an http(s) endpoint. No network check is performed."
                        .into();
            } else {
                let provider = &mut self.providers[self.selected_provider];
                provider.name = name.into();
                provider.base_url = url.into();
                provider.key_env = self.provider_draft.key_env.trim().into();
                self.notice = "Provider form saved in memory only. No connection tested and no PI auth/config changed.".into();
            }
        }
        ui.add_space(16.0);
        ui.separator();
        ui.label(RichText::new("Model catalog for this provider").strong());
        let provider = &mut self.providers[self.selected_provider];
        for model in &provider.models {
            ui.horizontal_wrapped(|ui| {
                ui.label(&model.name);
                ui.monospace(&model.id);
                if model.thinking.len() > 1 {
                    ui.label(
                        RichText::new("sample thinking options")
                            .small()
                            .color(theme::muted(self.dark)),
                    );
                }
            });
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_model)
                    .hint_text("Custom model ID")
                    .desired_width(250.0_f32.min(ui.available_width())),
            );
            if ui.button("Add model locally").clicked() {
                let id = self.new_model.trim();
                if !id.is_empty() && !provider.models.iter().any(|m| m.id == id) {
                    provider.models.push(Model::sample(id, id, false));
                    self.new_model.clear();
                    self.notice =
                        "Custom model added to the preview catalog; capabilities are not probed."
                            .into();
                } else {
                    self.notice =
                        "Model ID must be non-empty and unique within this provider.".into();
                }
            }
        });
    }

    fn profiles_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Agent profiles");
        ui.label("Reusable instructions, model defaults and resources that define how the agent works. Also called harness profiles.");
        ui.label(RichText::new("A project sets the default profile. Each session keeps its own copy until you explicitly re-apply it.").small().color(theme::muted(self.dark)));
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("edit-profile")
                .width(220.0_f32.min(ui.available_width()))
                .selected_text(&self.profiles[self.selected_profile].name)
                .show_ui(ui, |ui| {
                    for (id, profile) in self.profiles.iter().enumerate() {
                        ui.selectable_value(&mut self.selected_profile, id, &profile.name);
                    }
                });
            if ui.button("Duplicate profile").clicked() {
                let mut copy = self.profiles[self.selected_profile].clone();
                copy.name = format!("{} copy", copy.name);
                self.profiles.push(copy);
                self.selected_profile = self.profiles.len() - 1;
            }
        });
        ui.add_space(12.0);
        let profile = &mut self.profiles[self.selected_profile];
        ui.label(RichText::new("Profile name").strong());
        ui.add(egui::TextEdit::singleline(&mut profile.name).desired_width(f32::INFINITY));
        ui.add_space(8.0);
        ui.label(RichText::new("Default model & behavior").strong());
        ui.push_id("profile-engine", |ui| {
            Self::engine_controls(ui, &self.providers, &mut profile.default_engine);
        });
        ui.checkbox(&mut profile.auto_compact, "Automatically compact context");
        ui.label(RichText::new("Additional instructions").strong());
        ui.add(
            egui::TextEdit::multiline(&mut profile.instructions)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(14.0);
        ui.separator();
        ui.label(RichText::new("Tools & resources").strong());
        ui.label(RichText::new("Enabling a resource is not installing it. This catalog is illustrative; controls do not enforce a sandbox.").small().color(theme::muted(self.dark)));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for kind in [
                ResourceKind::Tool,
                ResourceKind::Skill,
                ResourceKind::Extension,
                ResourceKind::Mcp,
            ] {
                let count = self
                    .resources
                    .iter()
                    .enumerate()
                    .filter(|(id, r)| r.kind == kind && profile.enabled_resources[*id])
                    .count();
                ui.selectable_value(
                    &mut self.resource_kind,
                    kind,
                    format!("{} ({count})", kind.label()),
                );
            }
        });
        ui.label(
            RichText::new(self.resource_kind.purpose())
                .small()
                .color(theme::muted(self.dark)),
        );
        for (id, resource) in self
            .resources
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kind == self.resource_kind)
        {
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut profile.enabled_resources[id], resource.name);
                    ui.label(
                        RichText::new(resource.source)
                            .small()
                            .color(theme::muted(self.dark)),
                    );
                });
                ui.label(RichText::new(resource.description).small());
                if let Some(project) = resource.project {
                    ui.label(
                        RichText::new(format!(
                            "Project-local: {}. Only effective in that project.",
                            self.projects[project].name
                        ))
                        .small()
                        .color(theme::foreground(theme::AMBER, self.dark)),
                    );
                }
                if let Some(command) = resource.command {
                    ui.label(
                        RichText::new(format!("Example command: {}", command.trim()))
                            .monospace()
                            .small(),
                    );
                }
            });
        }
        ui.add_space(12.0);
        ui.label(RichText::new("Edits stay in this in-memory template. Existing sessions are unchanged; re-apply explicitly while idle to take a new snapshot.").small().color(theme::muted(self.dark)));
    }

    fn connection_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("PI connection");
        ui.label("Executable and launch options used when you connect PI to a session.");
        ui.add_space(16.0);
        if self.preview {
            ui.strong("PI executable");
            ui.add(egui::TextEdit::singleline(&mut self.pi_path).desired_width(f32::INFINITY));
            ui.label("Demo only. Launch without --demo for a real PI connection.");
        } else {
            self.live_connection_settings(ui, ctx);
        }
    }

    fn appearance_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Appearance");
        ui.label("Display preferences for PI GUI.");
        ui.add_space(16.0);
        ui.strong("Theme");
        if ui.checkbox(&mut self.dark, "Dark appearance").changed() {
            theme::apply(ctx, self.dark);
        }
        ui.add_space(16.0);
        ui.separator();
        ui.strong("Conversation layout");
        ui.checkbox(&mut self.inspector, "Show Run & queue");
        ui.label(
            RichText::new("On smaller windows, use Run & queue above the conversation to open it.")
                .small()
                .color(theme::muted(self.dark)),
        );
    }

    fn about_settings(&self, ui: &mut egui::Ui) {
        ui.heading("About PI GUI");
        ui.label(format!("PI GUI {}", env!("CARGO_PKG_VERSION")));
        ui.label("Native desktop client for PI.");
        ui.add_space(16.0);
        ui.strong("Sessions & execution");
        ui.label("One active run at a time. Each project groups sessions by working folder and remembers the last session you viewed.");
        ui.add_space(16.0);
        ui.separator();
        ui.strong("Typography & licenses");
        egui::CollapsingHeader::new("Source Sans 3 · font license").show(ui, |ui| {
            ui.add(
                egui::Label::new(include_str!("../../assets/fonts/OFL.txt"))
                    .selectable(true)
                    .wrap(),
            );
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.settings_tab {
            SettingsTab::Connection => self.connection_settings(ui, ctx),
            SettingsTab::Resources => self.resource_center_settings(ui),
            SettingsTab::Appearance => self.appearance_settings(ui, ctx),
            SettingsTab::Data => {
                ui.heading("Local data");
                ui.label("Saved GUI workspace, drafts and recovery status.");
                ui.add_space(16.0);
                self.workspace_settings_ui(ui);
            }
            SettingsTab::About => self.about_settings(ui),
            SettingsTab::Providers if !self.preview => self.live_provider_catalog(ui),
            SettingsTab::Profiles if !self.preview => {
                ui.heading("Agent profiles");
                ui.label(
                    "Live sessions use the instructions, tools and resources configured in PI.",
                );
                ui.add_space(16.0);
                ui.strong("GUI templates are available in demo only");
                ui.label("They are not applied to live PI. Connection options control read-only tools and project-resource approval; choose the current model beside Send.");
                ui.add_space(12.0);
                if ui.button("Open PI connection").clicked() {
                    self.settings_tab = SettingsTab::Connection;
                }
            }
            tab => {
                if self.running.is_some() {
                    ui.label("Stop the active run to edit configuration.");
                }
                let editable = self.running.is_none()
                    && (self.preview || !self.live.connected() || self.live.ready());
                ui.add_enabled_ui(editable, |ui| match tab {
                    SettingsTab::Projects => self.projects_settings(ui),
                    SettingsTab::Providers => self.providers_settings(ui),
                    SettingsTab::Profiles => self.profiles_settings(ui),
                    _ => unreachable!(),
                });
            }
        }
    }

    fn settings_navigation(&mut self, ui: &mut egui::Ui) {
        for (index, (group, tabs)) in SettingsTab::GROUPS.iter().enumerate() {
            if index > 0 {
                ui.add_space(14.0);
            }
            ui.label(RichText::new(*group).small().color(theme::muted(self.dark)));
            ui.add_space(4.0);
            for &tab in *tabs {
                let response = ui
                    .push_id(("settings-nav", tab as u8), |ui| {
                        ui.add_sized(
                            [ui.available_width(), 32.0],
                            theme::toggle(tab.label(), self.settings_tab == tab),
                        )
                    })
                    .inner;
                if response.clicked() {
                    response.request_focus();
                    self.settings_tab = tab;
                }
            }
        }
    }

    fn settings_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, height: f32) {
        egui::ScrollArea::vertical()
            .id_salt(("settings-body", self.settings_tab as u8))
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(ui.available_width());
                    self.settings_page(ui, ctx);
                });
            });
    }

    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings;
        egui::Window::new("App settings")
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .fixed_size(Vec2::new(
                (ctx.screen_rect().width() - 40.0).clamp(280.0, 900.0),
                (ctx.screen_rect().height() - 64.0).clamp(280.0, 780.0),
            ))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(if self.preview {
                        "Demo · configuration stays in memory"
                    } else {
                        "Live mode"
                    })
                    .small()
                    .color(theme::muted(self.dark)),
                );
                ui.add_space(12.0);
                let body_height = (ui.available_height() - 52.0).max(100.0);
                if ui.available_width() >= 640.0 {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(174.0, body_height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_min_width(174.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("settings-navigation")
                                    .max_height(body_height)
                                    .show(ui, |ui| self.settings_navigation(ui));
                            },
                        );
                        ui.separator();
                        self.settings_body(ui, ctx, body_height);
                    });
                } else {
                    ui.label(RichText::new("Settings section").small());
                    egui::ComboBox::from_id_salt("settings-section")
                        .width(ui.available_width())
                        .height(320.0)
                        .selected_text(self.settings_tab.label())
                        .show_ui(ui, |ui| {
                            for (index, (group, tabs)) in SettingsTab::GROUPS.iter().enumerate() {
                                if index > 0 {
                                    ui.separator();
                                }
                                ui.strong(*group);
                                for &tab in *tabs {
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 32.0],
                                            theme::toggle(tab.label(), self.settings_tab == tab),
                                        )
                                        .clicked()
                                    {
                                        self.settings_tab = tab;
                                        ui.close_menu();
                                    }
                                }
                            }
                        });
                    ui.add_space(12.0);
                    self.settings_body(ui, ctx, (body_height - 64.0).max(80.0));
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("settings-notice")
                    .max_height(32.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&self.notice)
                                .small()
                                .color(theme::muted(self.dark)),
                        );
                    });
            });
        self.settings = open && self.settings;
    }

    pub(super) fn applied_window(&mut self, ctx: &egui::Context) {
        if !self.preview {
            self.live_applied_window(ctx);
            return;
        }
        let mut open = self.applied_config;
        let session = &self.sessions[self.active];
        egui::Window::new("Session setup details").anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open).resizable(false).collapsible(false)
            .fixed_size(Vec2::new(630.0, (ctx.screen_rect().height() - 140.0).min(740.0))).show(ctx, |ui| {
                Self::badge(ui, "Read-only · setup for this session only", theme::AMBER);
                ui.label(RichText::new("Preview values; not applied to PI. Edit reusable defaults in App settings > Agent profiles.").small().color(theme::muted(self.dark)));
                egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ctx.screen_rect().height() - 240.0).max(200.0)).show(ui, |ui| {
                    ui.add_space(10.0);
                    ui.label(format!("Project: {}", self.projects[session.project].name));
                    ui.label(format!("Working folder: {}", session.folder));
                    ui.label(format!("Agent profile (session copy): {}", session.harness.name));
                    let provider = &self.providers[session.engine.provider];
                    ui.label(format!("Session model: {} / {}", provider.name, provider.models[session.engine.model].name));
                    ui.label(format!("Thinking level: {}", session.engine.thinking.label()));
                    ui.label(format!("Auto-compaction: {}", session.harness.auto_compact));
                    ui.add_space(10.0);
                    ui.label(RichText::new("Additional instructions").strong());
                    ui.add(egui::Label::new(&session.harness.instructions).selectable(true).wrap());
                    ui.separator();
                    for kind in [ResourceKind::Tool, ResourceKind::Skill, ResourceKind::Extension, ResourceKind::Mcp] {
                        ui.label(RichText::new(kind.label()).strong());
                        let mut count = 0;
                        for (id, resource) in self.resources.iter().enumerate().filter(|(_, r)| r.kind == kind) {
                            if session.harness.enabled_resources[id] {
                                if resource.visible(session.project) {
                                    ui.label(format!("{} — {}", resource.name, resource.description)); count += 1;
                                } else { ui.label(RichText::new(format!("{}: unavailable in this project", resource.name)).small().color(theme::foreground(theme::AMBER, self.dark))); }
                            }
                        }
                        if count == 0 { ui.label(RichText::new("None in this snapshot").small().color(theme::muted(self.dark))); }
                        ui.add_space(7.0);
                    }
                    ui.label(RichText::new("Profile edits do not change this snapshot. Re-apply a profile explicitly while idle to replace it. Snapshot does not imply OS isolation.").small().color(theme::muted(self.dark)));
                });
            });
        self.applied_config = open;
    }
}
