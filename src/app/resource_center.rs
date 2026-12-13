//! Read-only view of capabilities observed from the active PI connection.
//! It never scans PI directories or writes PI configuration.
use super::*;

enum State {
    Connected,
    Known,
    Loading,
    Disabled,
    Unknown,
    Error,
}
impl State {
    fn label(&self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::Known => "Known",
            Self::Loading => "Loading",
            Self::Disabled => "Disabled",
            Self::Unknown => "Unknown",
            Self::Error => "Error",
        }
    }

    fn color(&self, dark: bool) -> Color32 {
        theme::foreground(
            match self {
                Self::Connected | Self::Known => theme::GREEN,
                Self::Loading | Self::Unknown => theme::AMBER,
                Self::Disabled => theme::muted(dark),
                Self::Error => theme::RED,
            },
            dark,
        )
    }
}

impl HarnessApp {
    fn resource_state(ui: &mut egui::Ui, dark: bool, state: &State) {
        let color = state.color(dark);
        Frame::new()
            .fill(color.gamma_multiply(if dark { 0.16 } else { 0.08 }))
            .stroke(Stroke::new(1.0_f32, color))
            .corner_radius(5)
            .inner_margin(Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(state.label()).small().color(color));
            });
    }

    fn resource_row(
        ui: &mut egui::Ui,
        dark: bool,
        title: &str,
        state: State,
        detail: impl Into<String>,
    ) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).family(theme::semibold()));
            ui.add_space(4.0);
            Self::resource_state(ui, dark, &state);
        });
        ui.add(
            egui::Label::new(
                RichText::new(detail.into())
                    .small()
                    .color(theme::muted(dark)),
            )
            .wrap(),
        );
        ui.add_space(9.0);
    }

    fn resource_callout(ui: &mut egui::Ui, dark: bool, title: &str, detail: &str, color: Color32) {
        let color = theme::foreground(color, dark);
        let fill = if dark {
            color.gamma_multiply(0.18)
        } else {
            color.gamma_multiply(0.08)
        };
        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, color))
            .corner_radius(theme::CONTROL_RADIUS)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.label(RichText::new(title).family(theme::semibold()).color(color));
                ui.add(egui::Label::new(RichText::new(detail).color(theme::ink(dark))).wrap());
            });
    }

    fn demo_resource_center(&self, ui: &mut egui::Ui) {
        Self::resource_callout(
            ui,
            self.dark,
            "Illustrative demo data",
            "These entries are examples only. They are not installed, enabled or applied to PI.",
            theme::AMBER,
        );
        ui.add_space(12.0);
        let project = self.project_id();
        for kind in [
            demo::ResourceKind::Tool,
            demo::ResourceKind::Skill,
            demo::ResourceKind::Extension,
            demo::ResourceKind::Mcp,
        ] {
            ui.strong(kind.label());
            ui.label(
                RichText::new(kind.purpose())
                    .small()
                    .color(theme::muted(self.dark)),
            );
            for resource in self
                .resources
                .iter()
                .filter(|resource| resource.kind == kind && resource.visible(project))
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(resource.name).family(theme::semibold()));
                    ui.label(
                        RichText::new(format!("· {}", resource.source))
                            .small()
                            .color(theme::muted(self.dark)),
                    );
                });
                ui.label(RichText::new(resource.description).small());
            }
            ui.add_space(10.0);
        }
    }

    pub(super) fn resource_center_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("Resource center");
        ui.label("Inspect the current connection and manage local PI package declarations.");
        ui.add_space(12.0);
        if self.preview {
            self.demo_resource_center(ui);
            return;
        }

        self.package_settings(ui);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Connection").family(theme::semibold()));
            let state = if self.live.connected() {
                State::Connected
            } else {
                State::Unknown
            };
            Self::resource_state(ui, self.dark, &state);
            ui.label(RichText::new(self.live.label()).small());
        });
        ui.label(
            RichText::new("The GUI does not infer installed resources from filenames or private configuration files.")
                .small()
                .color(theme::muted(self.dark)),
        );
        ui.add_space(12.0);

        if !self.live.connected() {
            Self::resource_callout(
                ui,
                self.dark,
                "Connect PI to inspect resources",
                "No live resource data is available while disconnected. Connect explicitly from the session header; this page will not start a connection.",
                theme::AMBER,
            );
            return;
        }

        let session_id = self.sessions[self.active].id.as_str();
        if !self.live.is_committed() || self.live.owner.as_deref() != Some(session_id) {
            Self::resource_callout(
                ui,
                self.dark,
                "No resource data for this session",
                "The connected PI process has not been verified as the selected session's runtime. No other session's resource data is shown.",
                theme::AMBER,
            );
            return;
        }

        let text = &self.live.extension_text;
        if !self.live.read_only && (!text.statuses.is_empty() || !text.widgets.is_empty()) {
            ui.separator();
            ui.strong("Extension updates");
            for (kind, entries) in [("Status", &text.statuses), ("Widget", &text.widgets)] {
                for (key, value) in entries {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{kind} · {key}"))
                                .small()
                                .color(theme::muted(self.dark)),
                        )
                        .wrap(),
                    );
                    ui.add(egui::Label::new(value.as_str()).wrap());
                    ui.add_space(6.0);
                }
            }
        }
        let mut refresh_commands = false;
        ui.separator();
        ui.strong("Observed capability");
        ui.add_space(8.0);
        let (command_state, command_detail) = if self.live.read_only {
            (
                State::Disabled,
                "Read-only launch disables extensions, MCP, skills, prompts and command discovery.",
            )
        } else if !self.live.commands_loaded {
            (
                State::Loading,
                "PI command metadata is still loading; this does not block manual typing or sending.",
            )
        } else if self.live.commands_error.is_some() {
            (
                State::Error,
                "PI command discovery failed. Manual command entry remains available; refresh when appropriate.",
            )
        } else {
            (
                State::Known,
                "Extensions run with PI's permissions. Check the source before sending a command.",
            )
        };
        Self::resource_row(ui, self.dark, "PI commands", command_state, command_detail);
        if !self.live.read_only {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} command(s) retained in memory",
                        self.live.commands.len()
                    ))
                    .small()
                    .color(theme::muted(self.dark)),
                );
                if ui.small_button("Refresh commands").clicked() {
                    refresh_commands = true;
                }
            });
            ui.add_space(8.0);
            if self.live.commands_loaded
                && self.live.commands_error.is_none()
                && !self.live.commands.is_empty()
            {
                for command in self.live.commands.iter().take(64) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("/{}", command.name)).family(theme::semibold()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {}{}",
                                command.source.label(),
                                command.scope,
                                command
                                    .origin
                                    .map_or_else(String::new, |origin| format!(" · {origin}"))
                            ))
                            .small()
                            .color(theme::muted(self.dark)),
                        );
                        if !command.description.is_empty() {
                            ui.label(RichText::new(&command.description).small());
                        }
                    });
                }
                if self.live.commands.len() > 64 {
                    ui.label(
                        RichText::new(format!(
                            "{} more commands are hidden by the UI display limit.",
                            self.live.commands.len() - 64
                        ))
                        .small()
                        .color(theme::muted(self.dark)),
                    );
                }
            }
        }

        let model_state = if self.live.models.is_empty() {
            State::Unknown
        } else {
            State::Known
        };
        Self::resource_row(
            ui,
            self.dark,
            "Models",
            model_state,
            if self.live.models.is_empty() {
                "The active PI connection has not exposed a model catalog yet.".into()
            } else {
                format!(
                    "{} model(s) exposed; selected: {}.",
                    self.live.models.len(),
                    self.live.model
                )
            },
        );
        let thinking_detail = if self.live.levels.is_empty() {
            "Thinking levels were not exposed by the active PI connection.".into()
        } else {
            format!("Available levels: {}.", self.live.levels.join(", "))
        };
        Self::resource_row(
            ui,
            self.dark,
            "Thinking levels",
            if self.live.levels.is_empty() {
                State::Unknown
            } else {
                State::Known
            },
            thinking_detail,
        );

        if self.live.read_only {
            Self::resource_row(
                ui,
                self.dark,
                "Tools",
                State::Known,
                "Known read-only tools: read, grep, find and ls. Tool selection is not an OS sandbox.",
            );
            Self::resource_row(
                ui,
                self.dark,
                "Extensions, skills, prompts and MCP",
                State::Disabled,
                "Disabled by the read-only launch mode; no installed-resource inventory is inferred.",
            );
        } else {
            Self::resource_row(
                ui,
                self.dark,
                "Tools",
                State::Unknown,
                "PI tool behavior is available to the live process, but this RPC snapshot does not expose a complete tool inventory.",
            );
            Self::resource_row(
                ui,
                self.dark,
                "Extensions, skills, prompts and MCP",
                State::Unknown,
                "The command catalog exposes callable metadata only. Installed packages, activation and connection state are not enumerated here.",
            );
        }

        Self::resource_row(
            ui,
            self.dark,
            "Installed packages and PI version",
            State::Unknown,
            "Command origins describe individual entries. PI has not reported an installed package list or executable version here.",
        );
        if refresh_commands {
            self.retry_live_commands();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_live_resource_center_does_not_connect_or_scan() {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        let mut app = HarnessApp::new(&ctx);
        app.preview = false;
        app.open_settings(SettingsTab::Resources);
        let text =
            crate::app::tests::painted_text(&ctx, &mut app, Vec2::new(1200.0, 900.0), vec![]);
        assert!(!app.live.connected());
        assert!(
            text.iter()
                .any(|(value, _)| value == "Connect PI to inspect resources")
        );
        assert!(
            text.iter()
                .any(|(value, _)| value.contains("will not start a connection"))
        );
    }

    #[test]
    fn demo_resource_center_labels_examples_as_illustrative() {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        let mut app = HarnessApp::new(&ctx);
        app.open_settings(SettingsTab::Resources);
        let text =
            crate::app::tests::painted_text(&ctx, &mut app, Vec2::new(1200.0, 900.0), vec![]);
        assert!(
            text.iter()
                .any(|(value, _)| value == "Illustrative demo data")
        );
        assert!(
            text.iter()
                .any(|(value, _)| value.contains("not installed, enabled or applied to PI"))
        );
        assert!(!app.live.connected());
    }
}
