//! Runtime-only navigation over GUI metadata; no filesystem or PI command scan.
use super::*;
use egui::{Id, Key, Modifiers};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Session(String),
    Project(String),
    NewSession,
    Settings,
    Model,
    Resources,
    PiCommand {
        name: String,
        owner: String,
        generation: u64,
    },
    RunQueue,
    Sidebar,
}

#[derive(Default)]
pub(super) struct Palette {
    pub open: bool,
    query: String,
    selected: Option<Action>,
    previous_focus: Option<Id>,
    restore_focus: Option<(Id, u8)>,
    just_opened: bool,
    recent: Vec<String>,
}
impl Palette {
    pub fn close_for_modal(&mut self) {
        self.open = false;
        self.restore_focus = None;
        self.previous_focus = None;
    }
    pub fn retain_sessions(&mut self, sessions: &[Session]) {
        self.recent
            .retain(|id| sessions.iter().any(|session| &session.id == id));
        self.selected = None;
    }
    pub fn remember(&mut self, id: &str) {
        self.recent.retain(|item| item != id);
        self.recent.insert(0, id.into());
        self.recent.truncate(8);
    }
}

struct Command {
    action: Action,
    title: String,
    detail: String,
    group: &'static str,
}
impl Command {
    fn matches(&self, query: &str) -> bool {
        let text = format!("{} {} {}", self.title, self.detail, self.group).to_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }
}

fn search_id() -> Id {
    Id::new("command-palette-search")
}

impl HarnessApp {
    pub(super) fn open_palette(&mut self, ctx: &egui::Context) {
        if self.management.is_some() {
            return;
        }
        self.settings = false;
        self.setup_expanded = false;
        self.applied_config = false;
        self.notice_details = false;
        self.palette.previous_focus = ctx.memory(|memory| memory.focused());
        self.palette.open = true;
        self.palette.query.clear();
        self.palette.selected = None;
        self.palette.just_opened = true;
        ctx.memory_mut(|memory| {
            memory.close_popup();
            memory.request_focus(search_id());
        });
    }

    fn palette_commands(&self) -> Vec<Command> {
        let mut commands = Vec::with_capacity(self.sessions.len() + self.projects.len() + 6);
        let query_empty = self.palette.query.trim().is_empty();
        let mut sessions: Vec<_> = self.sessions.iter().collect();
        if query_empty {
            sessions.sort_by_key(|session| {
                self.palette
                    .recent
                    .iter()
                    .position(|id| id == &session.id)
                    .unwrap_or(if session.id == self.sessions[self.active].id {
                        0
                    } else {
                        8
                    })
            });
        }
        for session in sessions {
            commands.push(Command {
                action: Action::Session(session.id.clone()),
                title: session.title.clone(),
                detail: format!(
                    "{} · {}{}{}",
                    self.projects[session.project].name,
                    session.folder,
                    if session.pinned { " · Pinned" } else { "" },
                    if session.archived { " · Archived" } else { "" }
                ),
                group: "Sessions",
            });
        }
        for (action, title, detail) in [
            (
                Action::NewSession,
                "New session",
                "Start a separate conversation in the current project",
            ),
            (
                Action::Model,
                "Choose model & thinking",
                "Open the existing composer model picker",
            ),
            (
                Action::Settings,
                "App settings",
                "Projects, runtime and example profile settings",
            ),
            (
                Action::Resources,
                "Resource center",
                "Inspect capabilities exposed by the active PI connection",
            ),
            (
                Action::RunQueue,
                "Run & queue",
                "Open run details and pending input",
            ),
            (
                Action::Sidebar,
                "Toggle sidebar",
                "Show or hide projects and sessions",
            ),
        ] {
            commands.push(Command {
                action,
                title: title.into(),
                detail: detail.into(),
                group: "Actions",
            });
        }
        for project in &self.projects {
            commands.push(Command {
                action: Action::Project(project.id.clone()),
                title: project.name.clone(),
                detail: project.folder.clone(),
                group: "Projects",
            });
        }
        if !self.preview
            && self.live.connected()
            && !self.live.read_only
            && self.live.is_committed()
            && self.live.ready()
            && !self.live.has_pending_dialog()
            && self.live.commands_loaded
            && self.live.commands_error.is_none()
            && self.live.owner.as_deref() == Some(self.sessions[self.active].id.as_str())
        {
            let owner = self
                .live
                .owner
                .as_ref()
                .expect("validated live owner")
                .clone();
            for command in crate::pi::commands::search(
                &self.live.commands,
                self.palette.query.trim().trim_start_matches('/'),
                8,
            ) {
                commands.push(Command {
                    action: Action::PiCommand {
                        name: command.name.clone(),
                        owner: owner.clone(),
                        generation: self.live.generation,
                    },
                    title: format!("/{}", command.name),
                    detail: if command.description.is_empty() {
                        command.source.label().to_owned()
                    } else {
                        format!("{} · {}", command.source.label(), command.description)
                    },
                    group: "PI commands",
                });
            }
        }
        commands
    }

    /// Render before background widgets so keyboard input belongs to this modal,
    /// including its first/closing frame. Dispatch only after background rendering.
    pub(super) fn command_palette(&mut self, ctx: &egui::Context) -> Option<Action> {
        if self.management.is_some() {
            return None;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::K)) {
            if self.palette.open {
                self.close_palette(ctx, true);
            } else {
                self.open_palette(ctx);
            }
        }
        if !self.palette.open {
            return None;
        }
        let (down, up, enter, escape) = ctx.input_mut(|input| {
            let modifiers = input.modifiers;
            (
                input.consume_key(Modifiers::NONE, Key::ArrowDown),
                input.consume_key(Modifiers::NONE, Key::ArrowUp),
                input.consume_key(modifiers, Key::Enter),
                input.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        let mut action = None;
        let commands = self.palette_commands();
        let just_opened = std::mem::take(&mut self.palette.just_opened);
        let response = egui::Modal::new(Id::new("command-palette")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 64.0).clamp(220.0, 560.0));
            ui.heading("Commands");
            let search = ui.add(
                egui::TextEdit::singleline(&mut self.palette.query)
                    .id(search_id())
                    .hint_text("Search sessions, projects, actions or PI commands…")
                    .desired_width(f32::INFINITY),
            );
            search.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search commands")
            });
            if just_opened {
                search.request_focus();
            }
            let query = self.palette.query.trim().to_lowercase();
            let mut session_count = 0;
            let filtered: Vec<_> = commands
                .iter()
                .filter(|item| {
                    if !item.matches(&query) {
                        return false;
                    }
                    if query.is_empty() && matches!(item.action, Action::Session(_)) {
                        session_count += 1;
                        return session_count <= 8;
                    }
                    true
                })
                .collect();
            let mut index = self
                .palette
                .selected
                .as_ref()
                .and_then(|key| filtered.iter().position(|item| &item.action == key))
                .unwrap_or(0);
            if !filtered.is_empty() {
                if down {
                    index = (index + 1) % filtered.len();
                }
                if up {
                    index = (index + filtered.len() - 1) % filtered.len();
                }
                self.palette.selected = Some(filtered[index].action.clone());
                if enter && !escape && !just_opened {
                    action = self.palette.selected.clone();
                }
            } else {
                self.palette.selected = None;
                ui.label("No matching commands. Try another name or project.");
            }
            egui::ScrollArea::vertical()
                .id_salt("command-palette-results")
                .max_height((ctx.screen_rect().height() - 240.0).clamp(80.0, 360.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut group = "";
                    for item in filtered {
                        if group != item.group {
                            group = item.group;
                            let label = if group == "Sessions" && query.is_empty() {
                                "Recent sessions"
                            } else {
                                group
                            };
                            ui.label(RichText::new(label).small().color(theme::muted(self.dark)));
                        }
                        let selected = self.palette.selected.as_ref() == Some(&item.action);
                        let row = ui
                            .push_id(format!("{:?}", item.action), |ui| {
                                ui.add_sized(
                                    [ui.available_width(), 48.0],
                                    egui::Button::new(format!("{}\n{}", item.title, item.detail))
                                        .selected(selected)
                                        .corner_radius(theme::CONTROL_RADIUS)
                                        .truncate(),
                                )
                            })
                            .inner
                            .on_hover_text(format!("{}\n{}", item.title, item.detail));
                        if selected && (down || up || search.changed()) {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() && !escape {
                            action = Some(item.action.clone());
                        }
                    }
                });
            ui.separator();
            ui.label(
                RichText::new(
                    "↑ ↓ navigate · Enter open · PI command selection fills the composer only; Send remains explicit · Esc close · Ctrl+K",
                )
                    .small()
                    .color(theme::muted(self.dark)),
            );
        });
        if escape || response.backdrop_response.clicked() {
            self.close_palette(ctx, true);
            return None;
        }
        if action.is_some() {
            self.close_palette(ctx, false);
        }
        action
    }

    fn close_palette(&mut self, ctx: &egui::Context, restore_focus: bool) {
        self.palette.open = false;
        if restore_focus && let Some(id) = self.palette.previous_focus.take() {
            self.palette.restore_focus = Some((id, 2));
            ctx.request_repaint();
        }
    }

    pub(super) fn finish_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open
            && let Some((id, frames)) = self.palette.restore_focus
        {
            ctx.memory_mut(|memory| memory.request_focus(id));
            self.palette.restore_focus = (frames > 1).then_some((id, frames.saturating_sub(1)));
            ctx.request_repaint();
        }
    }

    fn prepare_pi_command(&mut self, name: &str, owner: &str, generation: u64) {
        let session_id = &self.sessions[self.active].id;
        let valid = !self.preview
            && self.live.connected()
            && !self.live.read_only
            && self.live.is_committed()
            && self.live.ready()
            && !self.live.has_pending_dialog()
            && self.live.owner.as_deref() == Some(session_id.as_str())
            && self.live.owner.as_deref() == Some(owner)
            && self.live.generation == generation
            && self.live.commands_loaded
            && self.live.commands_error.is_none()
            && self
                .live
                .commands
                .iter()
                .any(|command| command.name == name);
        if !valid {
            self.notice = "PI command catalog or connection changed, or PI is not idle. Refresh Resources when the selected PI session is ready.".into();
            return;
        }
        if !self.sessions[self.active].draft.is_empty() {
            self.notice = "The composer already contains a draft. It was preserved; clear it before choosing a PI command.".into();
            self.focus_composer = true;
            return;
        }
        let has_images = self
            .composer_images
            .get(session_id)
            .is_some_and(|images| !images.is_empty());
        if has_images || self.image_paste_pending.is_some() || self.attachment_send.is_some() {
            self.notice = "The composer has an image or file pending. Send or remove it before choosing a PI command.".into();
            self.focus_composer = true;
            return;
        }
        self.sessions[self.active].draft = format!("/{name} ");
        self.mode = SendMode::Message;
        self.focus_composer = true;
        self.workspace_changed();
        self.flush_workspace(false);
        self.notice = "Command added to the composer. Review it and choose Send to PI; selection does not execute it.".into();
    }

    pub(super) fn run_palette_action(&mut self, action: Action) {
        match action {
            Action::Session(id) => {
                if let Some(index) = self.sessions.iter().position(|session| session.id == id) {
                    self.select_session(index);
                }
            }
            Action::Project(id) => {
                if let Some(project) = self.projects.iter().find(|project| project.id == id) {
                    self.select_session(project.last_session);
                }
            }
            Action::NewSession => self.new_session(),
            Action::Settings => self.open_settings(SettingsTab::Connection),
            Action::Resources => self.open_settings(SettingsTab::Resources),
            Action::PiCommand {
                name,
                owner,
                generation,
            } => self.prepare_pi_command(&name, &owner, generation),
            Action::Model => {
                self.settings = false;
                self.setup_expanded = false;
                self.applied_config = false;
                self.model_picker.request_open = true;
            }
            Action::RunQueue => self.inspector = true,
            Action::Sidebar => self.navigation_open = !self.navigation_open,
        }
    }
}
