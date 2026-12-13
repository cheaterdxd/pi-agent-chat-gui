//! GUI-only session organization. Never changes PI session files or connection barriers.
use super::*;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct SessionList {
    pub query: String,
    pub show_archived: bool,
}

#[derive(Clone, Copy)]
enum Metadata {
    Pin,
    Archive,
    Rename,
    Move,
    Delete,
}

impl HarnessApp {
    fn visible_sessions(&self) -> Vec<usize> {
        let query = self.session_list.query.to_lowercase();
        let mut sessions: Vec<_> = self
            .sessions
            .iter()
            .enumerate()
            .filter(|(index, session)| {
                if session.project != self.project_id() {
                    return false;
                }
                if query.trim().is_empty() {
                    !session.archived
                        || self.session_list.show_archived
                        || *index == self.active
                        || self.runtimes.has_attention(&session.id)
                        || self.runtime_for(&session.id).is_some_and(|runtime| {
                            runtime.connected()
                                || runtime.run_started.is_some()
                                || runtime.dialog.is_some()
                        })
                } else {
                    let metadata = format!("{} {}", session.title, session.folder).to_lowercase();
                    query.split_whitespace().all(|word| metadata.contains(word))
                }
            })
            .map(|(index, _)| index)
            .collect();
        // Stable sort changes presentation only: no vector/index mutation while PI is bound.
        sessions.sort_by_key(|index| !self.sessions[*index].pinned);
        sessions
    }

    fn session_metadata(&mut self, id: &str, action: Metadata) {
        if self.workspace_loading() || self.workspace_closing() || self.workspace_allow_close() {
            return;
        }
        match action {
            Metadata::Rename => {
                self.open_rename(id);
                return;
            }
            Metadata::Move => {
                self.open_move(id);
                return;
            }
            Metadata::Delete => {
                self.open_management(management::Dialog::DeleteSession(id.into()));
                return;
            }
            _ => {}
        }
        let Some(session) = self.sessions.iter_mut().find(|session| session.id == id) else {
            return;
        };
        match action {
            Metadata::Pin => session.pinned = !session.pinned,
            Metadata::Archive => session.archived = !session.archived,
            _ => unreachable!("dialog actions return before mutating metadata"),
        }
        self.workspace_changed();
        self.flush_workspace(false);
    }

    fn session_status(&self, index: usize) -> String {
        let session = &self.sessions[index];
        let mut labels = Vec::new();
        if session.pinned {
            labels.push("Pinned");
        }
        if session.archived {
            labels.push("Archived");
        }
        let runtime = self.runtime_for(&session.id);
        if self.preview && self.running.is_some_and(|(running, _)| running == index) {
            labels.push("Simulating");
        } else if let Some(runtime) = runtime
            && runtime.run_started.is_some()
        {
            labels.push(if runtime.phase == live::Phase::Stopping {
                "Stopping"
            } else {
                "Running"
            });
        } else if session.last_run_error {
            labels.push("Error");
        }
        if runtime.is_some_and(|runtime| runtime.dialog.is_some()) {
            labels.push("Request");
        }
        if session.unseen {
            labels.push("Unseen");
        }
        labels.join(" · ")
    }

    pub(super) fn session_organization_ui(&mut self, ui: &mut egui::Ui) {
        let session = &self.sessions[self.active];
        let id = session.id.clone();
        let pinned = session.pinned;
        let archived = session.archived;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if pinned {
                    "Unpin session"
                } else {
                    "Pin session"
                })
                .clicked()
            {
                self.session_metadata(&id, Metadata::Pin);
            }
            if ui
                .button(if archived {
                    "Restore session"
                } else {
                    "Archive session"
                })
                .clicked()
            {
                self.session_metadata(&id, Metadata::Archive);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Rename…").clicked() {
                self.open_rename(&id);
            }
            if ui.button("Move to project…").clicked() {
                self.open_move(&id);
            }
            if ui.button("Delete from GUI…").clicked() {
                self.open_management(management::Dialog::DeleteSession(id.clone()));
            }
        });
        ui.label("Archive keeps the conversation and draft. Rename, move and delete require PI disconnected. Delete removes GUI drafts after confirmation; PI files stay on disk.");
        ui.separator();
    }

    pub(super) fn session_list_ui(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.session_list.query)
                .id_salt("session-search")
                .hint_text("Find sessions…")
                .desired_width(ui.available_width()),
        );
        ui.checkbox(&mut self.session_list.show_archived, "Show archived")
            .on_hover_text(
                "Search also includes archived sessions. The active session always stays visible.",
            );
        let visible = self.visible_sessions();
        let mut next = None;
        let mut metadata = None;
        egui::ScrollArea::vertical()
            .id_salt(("project-sessions", &self.projects[self.project_id()].id))
            .max_height(ui.available_height().max(0.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if visible.is_empty() { ui.label("No matching sessions."); }
                for index in visible {
                    let session = &self.sessions[index];
                    ui.push_id(&session.id, |ui| {
                        let response = ui.add_sized([ui.available_width(), 38.0], theme::toggle(&session.title, self.active == index))
                            .on_hover_text(format!("{}\n{} messages · {}\nRight-click for session actions. Archive keeps the conversation and draft.",session.title,session.messages.len(),session.folder));
                        if response.clicked() { next = Some(index); }
                        response.context_menu(|ui| {
                            if ui.button(if session.pinned { "Unpin session" } else { "Pin session" }).clicked() {
                                metadata = Some((session.id.clone(), Metadata::Pin));
                                ui.close_menu();
                            }
                            if ui.button(if session.archived { "Restore session" } else { "Archive session" }).clicked() {
                                metadata = Some((session.id.clone(), Metadata::Archive));
                                ui.close_menu();
                            }
                            ui.separator();
                            for (label, action) in [("Rename…", Metadata::Rename), ("Move to project…", Metadata::Move), ("Delete from GUI…", Metadata::Delete)] {
                                if ui.button(label).clicked() {
                                    metadata = Some((session.id.clone(), action));
                                    ui.close_menu();
                                }
                            }
                        });
                        let status = self.session_status(index);
                        if !status.is_empty() {
                            ui.add(egui::Label::new(RichText::new(status).small().color(theme::muted(self.dark))).truncate());
                        }
                    });
                }
            });
        if let Some(index) = next {
            self.select_session(index);
        }
        if let Some((id, action)) = metadata {
            self.session_metadata(&id, action);
        }
    }
}
