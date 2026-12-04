use super::settings::SettingsTab;
use super::*;

impl HarnessApp {
    pub(super) fn sidebar(&mut self, ctx: &egui::Context) {
        if !self.navigation_open {
            return;
        }
        egui::SidePanel::left("projects-sessions")
            .exact_width(216.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::sidebar(self.dark))
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                ui.label(theme::title("PI GUI"));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Project")
                            .family(theme::semibold())
                            .size(13.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(
                            ui,
                            "manage-projects",
                            theme::Icon::Projects,
                            "Manage projects",
                            false,
                        )
                        .clicked()
                        {
                            self.open_settings(SettingsTab::Projects);
                        }
                    });
                });
                let project_id = self.project_id();
                let mut project = project_id;
                egui::ComboBox::from_id_salt("project-picker")
                    .width(ui.available_width())
                    .selected_text(&self.projects[project].name)
                    .show_ui(ui, |ui| {
                        for (id, item) in self.projects.iter().enumerate() {
                            ui.selectable_value(&mut project, id, &item.name)
                                .on_hover_text(&item.folder);
                        }
                    })
                    .response
                    .on_hover_text(&self.projects[project_id].folder);
                if project != project_id {
                    self.select_session(self.projects[project].last_session);
                }
                ui.add_space(8.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 34.0],
                        egui::Button::new("+ New session"),
                    )
                    .on_hover_text("Start a separate conversation in this project")
                    .clicked()
                {
                    self.new_session();
                }
                if !self.preview && ui.add_sized([ui.available_width(), 32.0], egui::Button::new("Import PI conversations…"))
                    .on_hover_text("Find existing PI conversations and add selected references to this project").clicked() {
                    self.open_import(project_id);
                }
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Sessions")
                        .family(theme::semibold())
                        .size(13.0),
                );
                // Reserve the footer before the scrollable session list.
                egui::TopBottomPanel::bottom("navigation-footer")
                    .frame(Frame::new())
                    .show_inside(ui, |ui| {
                        ui.add_space(8.0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            if theme::icon_button(
                                ui,
                                "app-settings",
                                theme::Icon::Settings,
                                "App settings",
                                false,
                            )
                            .clicked()
                            {
                                self.open_settings(SettingsTab::Connection);
                            }
                            if theme::icon_button(
                                ui,
                                "appearance",
                                if self.dark {
                                    theme::Icon::Sun
                                } else {
                                    theme::Icon::Moon
                                },
                                if self.dark {
                                    "Switch to light theme"
                                } else {
                                    "Switch to dark theme"
                                },
                                false,
                            )
                            .clicked()
                            {
                                self.dark = !self.dark;
                                theme::apply(ctx, self.dark);
                            }
                        });
                        ui.label(
                            RichText::new(self.workspace_status())
                                .small()
                                .color(theme::muted(self.dark)),
                        );
                    });
                self.session_list_ui(ui);
            });
    }

    pub(super) fn inspector(&mut self, ctx: &egui::Context) {
        if !self.inspector || ctx.screen_rect().width() < 1160.0 {
            return;
        }
        egui::SidePanel::right("run-inspector")
            .exact_width(250.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::paper(self.dark))
                    .inner_margin(Margin::symmetric(16, 18)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Run & queue")
                            .family(theme::semibold())
                            .size(16.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(
                            ui,
                            "close-run-queue",
                            theme::Icon::Close,
                            "Close run & queue",
                            false,
                        )
                        .clicked()
                        {
                            self.inspector = false;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| self.run_details_contents(ui));
            });
    }

    pub(super) fn run_details_window(&mut self, ctx: &egui::Context) {
        if !self.inspector || ctx.screen_rect().width() >= 1160.0 {
            return;
        }
        let mut open = self.inspector;
        egui::Window::new("Run & queue")
            .open(&mut open)
            .collapsible(false)
            .default_width(340.0)
            .max_height((ctx.screen_rect().height() - 156.0).max(160.0))
            // Leave the header's queue toggle available to close this window.
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-16.0, 88.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.run_details_contents(ui));
            });
        self.inspector = open;
    }

    fn run_details_contents(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Last event").show(ui, |ui| {
            ui.add(egui::Label::new(&self.notice).selectable(true).wrap());
        });
        ui.separator();
        if !self.preview {
            self.live_run_details(ui);
            return;
        }
        ui.label(RichText::new("Run status").family(theme::semibold()));
        Self::badge(
            ui,
            if self.running.is_some() {
                "Simulating a reply"
            } else {
                "Idle · preview only"
            },
            if self.running.is_some() {
                theme::GREEN
            } else {
                theme::AMBER
            },
        );
        ui.add_space(10.0);
        ui.separator();
        ui.label(RichText::new("Context & usage").family(theme::semibold()));
        ui.label(
            RichText::new("Unavailable in preview.")
                .small()
                .color(theme::muted(self.dark)),
        );
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Follow-up queue").family(theme::semibold()));
            Self::badge(
                ui,
                &self.sessions[self.active].queue.len().to_string(),
                theme::ACCENT,
            );
        });
        ui.label(
            RichText::new("Preview tasks are not executed.")
                .small()
                .color(theme::muted(self.dark)),
        );
        let mut remove = None;
        for (index, text) in self.sessions[self.active].queue.iter().enumerate() {
            Frame::new()
                .fill(theme::canvas(self.dark))
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!("{} · {}", text.lane.label(), text.text)).size(13.0),
                    );
                    if ui.button("Remove from queue").clicked() {
                        remove = Some(index);
                    }
                });
        }
        if let Some(index) = remove {
            self.sessions[self.active].queue.remove(index);
        }
        if self.sessions[self.active].queue.is_empty() {
            ui.label(
                RichText::new("Queue is empty.")
                    .small()
                    .color(theme::muted(self.dark)),
            );
        }
    }
}
