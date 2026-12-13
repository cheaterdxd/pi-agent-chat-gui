//! Explicit management of GUI metadata. PI files remain owned by PI.
use super::*;
use crate::session_discovery::{self, Candidate, Job, Report};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

mod import;
#[cfg(test)]
mod tests;

pub(super) enum Dialog {
    Rename {
        session: String,
        name: String,
        focus: bool,
    },
    Move {
        session: String,
        project: String,
    },
    DeleteSession(String),
    DeleteProject(String),
    Import(Box<Import>),
}

pub(super) struct Import {
    roots: Vec<PathBuf>,
    use_defaults: bool,
    extra: String,
    project: String,
    query: String,
    page: usize,
    selected: HashSet<String>,
    report: Report,
    job: Option<Job>,
    scanned: bool,
    error: String,
}

impl HarnessApp {
    fn management_block_reason(&self) -> Option<&'static str> {
        if self.workspace_loading() || self.workspace_closing() || self.workspace_allow_close() {
            Some("Wait for GUI storage to finish loading or closing.")
        } else if self.workspace_read_only() {
            Some(
                "GUI storage is read-only. Preserve your drafts and resolve Local data before managing sessions.",
            )
        } else if self.running.is_some() || self.any_live_run() {
            Some("Stop all runs before managing projects or sessions.")
        } else if self.owned_runtime_count() > 0
            || !matches!(self.live.phase, live::Phase::Offline | live::Phase::Error)
        {
            Some("Disconnect PI and wait for it to close before managing projects or sessions.")
        } else {
            None
        }
    }
    fn management_guard(&self) -> Result<(), String> {
        self.management_block_reason()
            .map_or(Ok(()), |reason| Err(reason.into()))
    }
    pub(super) fn open_management(&mut self, dialog: Dialog) {
        if let Err(error) = self.management_guard() {
            self.notice = error;
            return;
        }
        self.settings = false;
        self.setup_expanded = false;
        self.applied_config = false;
        self.palette.close_for_modal();
        self.notice_details = false;
        self.model_picker.request_open = false;
        self.management_error.clear();
        self.management = Some(dialog);
    }
    pub(super) fn open_rename(&mut self, id: &str) {
        if let Some(session) = self.sessions.iter().find(|session| session.id == id) {
            self.open_management(Dialog::Rename {
                session: id.into(),
                name: session.title.clone(),
                focus: true,
            });
        }
    }
    pub(super) fn open_move(&mut self, id: &str) {
        if let Some(session) = self.sessions.iter().find(|session| session.id == id) {
            self.open_management(Dialog::Move {
                session: id.into(),
                project: self.projects[session.project].id.clone(),
            });
        }
    }
    pub(super) fn open_import(&mut self, project: usize) {
        if project >= self.projects.len() {
            return;
        }
        if self.preview {
            self.notice =
                "Import is available in live mode. Preview never scans real PI sessions.".into();
            return;
        }
        self.open_management(Dialog::Import(Box::new(Import {
            roots: session_discovery::default_roots(),
            use_defaults: true,
            extra: String::new(),
            project: self.projects[project].id.clone(),
            query: String::new(),
            page: 0,
            selected: HashSet::new(),
            report: Report::default(),
            job: None,
            scanned: false,
            error: String::new(),
        })));
    }
    pub(super) fn rename_session(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.management_guard()?;
        let name = name.trim();
        if name.is_empty() || name.len() > 4096 || name.chars().any(char::is_control) {
            return Err("Use a non-empty, single-line session name of at most 4096 bytes.".into());
        }
        let session = self
            .sessions
            .iter_mut()
            .find(|session| session.id == id)
            .ok_or("Session no longer exists.")?;
        session.title = name.into();
        session.title_locked = true;
        self.workspace_changed();
        self.flush_workspace(false);
        self.notice = "Session renamed in this GUI workspace.".into();
        Ok(())
    }
    fn structure_ids(&self) -> (String, String, HashMap<String, String>) {
        (
            self.sessions[self.active].id.clone(),
            self.projects[self.project_id()].id.clone(),
            self.projects
                .iter()
                .map(|project| {
                    (
                        project.id.clone(),
                        self.sessions[project.last_session].id.clone(),
                    )
                })
                .collect(),
        )
    }
    fn finish_structure(
        &mut self,
        active: &str,
        active_project: &str,
        last: &HashMap<String, String>,
    ) {
        // Structural edits require a fully disconnected process: no index held by PI can survive.
        self.live.release_offline_binding();
        self.runtimes.by_session.clear();
        for index in 0..self.projects.len() {
            if !self.sessions.iter().any(|session| session.project == index) {
                let project = &self.projects[index];
                self.sessions.push(Session::in_project(
                    index,
                    &project.folder,
                    project.default_profile,
                    &self.profiles[project.default_profile],
                ));
            }
            let project = &mut self.projects[index];
            project.last_session = self
                .sessions
                .iter()
                .position(|session| {
                    session.project == index && last.get(&project.id) == Some(&session.id)
                })
                .unwrap_or_else(|| {
                    self.sessions
                        .iter()
                        .position(|session| session.project == index)
                        .expect("project has a session")
                });
        }
        self.active = self
            .sessions
            .iter()
            .position(|session| session.id == active)
            .unwrap_or_else(|| {
                self.projects
                    .iter()
                    .find(|project| project.id == active_project)
                    .unwrap_or(&self.projects[0])
                    .last_session
            });
        let current_project = self.project_id();
        self.projects[current_project].last_session = self.active;
        self.transcripts
            .retain(|id, _| self.sessions.iter().any(|session| &session.id == id));
        self.composer_images
            .retain(|id, _| self.sessions.iter().any(|session| &session.id == id));
        self.transcript_layout = transcript::LayoutCache::default();
        self.palette.retain_sessions(&self.sessions);
        self.queue_recovery = None;
        self.session_list.query.clear();
        self.editing_project = Some(self.project_id());
        self.project_name = self.projects[self.project_id()].name.clone();
        self.project_folder = self.projects[self.project_id()].folder.clone();
        self.project_profile = self.projects[self.project_id()].default_profile;
        self.workspace_changed();
        self.flush_workspace(false);
    }
    pub(super) fn move_session(&mut self, id: &str, project: &str) -> Result<(), String> {
        self.management_guard()?;
        let target = self
            .projects
            .iter()
            .position(|item| item.id == project)
            .ok_or("Project no longer exists.")?;
        let index = self
            .sessions
            .iter()
            .position(|session| session.id == id)
            .ok_or("Session no longer exists.")?;
        let source = self.sessions[index].project;
        if source == target {
            return Err("Choose a different project.".into());
        }
        if self.sessions.len() >= 10_000
            && self
                .sessions
                .iter()
                .filter(|session| session.project == source)
                .count()
                == 1
        {
            return Err("The workspace is full. Moving this session needs a new blank session in the source project.".into());
        }
        let (active, project, last) = self.structure_ids();
        self.sessions[index].project = target;
        self.finish_structure(&active, &project, &last);
        self.notice =
            "Session moved. Its working folder, PI conversation and draft are unchanged.".into();
        Ok(())
    }
    pub(super) fn delete_session(&mut self, id: &str) -> Result<(), String> {
        self.management_guard()?;
        if !self.sessions.iter().any(|session| session.id == id) {
            return Err("Session no longer exists.".into());
        }
        let (active, project, last) = self.structure_ids();
        self.sessions.retain(|session| session.id != id);
        self.finish_structure(&active, &project, &last);
        self.notice =
            "Session removed from this GUI workspace. PI conversation files are unchanged.".into();
        Ok(())
    }
    pub(super) fn delete_project(&mut self, id: &str) -> Result<(), String> {
        self.management_guard()?;
        if self.projects.len() <= 1 {
            return Err(
                "Keep at least one project. Create another project before deleting this one."
                    .into(),
            );
        }
        let index = self
            .projects
            .iter()
            .position(|project| project.id == id)
            .ok_or("Project no longer exists.")?;
        let (active, project, last) = self.structure_ids();
        self.sessions.retain(|session| session.project != index);
        for session in &mut self.sessions {
            if session.project > index {
                session.project -= 1;
            }
        }
        self.projects.remove(index);
        self.finish_structure(&active, &project, &last);
        self.notice = "Project and its GUI sessions removed. Working folders and PI conversation files are unchanged.".into();
        Ok(())
    }
    pub(super) fn import_sessions(
        &mut self,
        project: &str,
        candidates: &[Candidate],
    ) -> Result<usize, String> {
        self.management_guard()?;
        if self.preview {
            return Err("Preview never imports real PI sessions.".into());
        }
        let target = self
            .projects
            .iter()
            .position(|item| item.id == project)
            .ok_or("Project no longer exists.")?;
        let mut paths: HashSet<_> = self
            .sessions
            .iter()
            .filter_map(|session| session.pi_file.as_deref())
            .map(session_discovery::path_key)
            .collect();
        let candidates: Vec<_> = candidates
            .iter()
            .filter(|candidate| {
                !candidate.linked && paths.insert(session_discovery::path_key(&candidate.path))
            })
            .collect();
        if candidates.is_empty() {
            return Err("Choose a conversation that has not already been imported.".into());
        }
        if self.sessions.len() + candidates.len() > 10_000 {
            return Err("Import would exceed the workspace limit of 10000 sessions. Select fewer conversations.".into());
        }
        if candidates.iter().any(|candidate| {
            !PathBuf::from(&candidate.path).is_absolute()
                || !PathBuf::from(&candidate.folder).is_absolute()
                || candidate.path.len() > 131_072
                || candidate.folder.len() > 131_072
                || candidate.title.len() > 4096
                || [&candidate.path, &candidate.folder, &candidate.title]
                    .iter()
                    .any(|text| text.contains('\0'))
        }) {
            return Err("Invalid conversation metadata; no conversations were imported.".into());
        }
        let (active, project, last) = self.structure_ids();
        let defaults = &self.projects[target];
        let count = candidates.len();
        for candidate in candidates {
            let mut session = Session::in_project(
                target,
                &candidate.folder,
                defaults.default_profile,
                &self.profiles[defaults.default_profile],
            );
            session.title = candidate.title.clone();
            session.title_locked = true;
            session.pi_file = Some(candidate.path.clone());
            self.sessions.push(session);
        }
        self.finish_structure(&active, &project, &last);
        self.notice = format!(
            "Imported {count} PI conversation reference(s) into {}. Open a session and Connect PI to load it; no task was started.",
            self.projects[target].name
        );
        Ok(count)
    }
    fn deletion_ui(&mut self, ui: &mut egui::Ui, id: &str, project: bool, enabled: bool) -> bool {
        let label = if project {
            "Delete project"
        } else {
            "Delete session"
        };
        ui.heading(format!("{label} from GUI?"));
        let sessions: Vec<_> = if project {
            let Some(index) = self.projects.iter().position(|project| project.id == id) else {
                return true;
            };
            ui.add(egui::Label::new(&self.projects[index].name).truncate())
                .on_hover_text(&self.projects[index].name);
            self.sessions
                .iter()
                .filter(|session| session.project == index)
                .collect()
        } else {
            let Some(session) = self.sessions.iter().find(|session| session.id == id) else {
                return true;
            };
            ui.add(egui::Label::new(&session.title).truncate())
                .on_hover_text(&session.title);
            vec![session]
        };
        let drafts = sessions
            .iter()
            .filter(|session| !session.draft.is_empty())
            .count();
        let recovered: usize = sessions.iter().map(|session| session.recovered.len()).sum();
        let images: usize = sessions
            .iter()
            .filter_map(|session| self.composer_images.get(&session.id))
            .map(Vec::len)
            .sum();
        ui.label(format!("Removes {} GUI session(s), including {drafts} draft(s), {images} unsent image(s) and {recovered} recovered input item(s). Copy anything you want to keep before continuing.", sessions.len()));
        ui.label("PI conversation files and working folders stay on disk. Copies may remain in GUI backups.");
        let can_delete = !project || self.projects.len() > 1;
        if !can_delete {
            ui.label("Keep at least one project. Create another project first.");
        }
        if !project {
            ui.label("If this is the project's last session, a blank session will replace it.");
        }
        let mut closed = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Cancel").clicked() {
                closed = true;
            }
            if ui
                .add_enabled(enabled && can_delete, egui::Button::new(label))
                .clicked()
            {
                let result = if project {
                    self.delete_project(id)
                } else {
                    self.delete_session(id)
                };
                match result {
                    Ok(()) => closed = true,
                    Err(error) => self.management_error = error,
                }
            }
        });
        closed
    }
    pub(super) fn management_window(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.management.take() else {
            return;
        };
        let mut closed = false;
        let response = egui::Modal::new(egui::Id::new("workspace-management")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 72.0).clamp(260.0, 580.0));
            if let Some(reason) = self.management_block_reason() { ui.label(reason); }
            let enabled = self.management_block_reason().is_none();
            match &mut dialog {
                Dialog::Rename { session, name, focus } => {
                    ui.heading("Rename session");
                    ui.label("Display name in this GUI workspace. The PI conversation file is unchanged.");
                    let edit = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY).id_salt("rename-session"));
                    if std::mem::take(focus) { edit.request_focus(); }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Cancel").clicked() { closed = true; }
                        if ui.add_enabled(enabled && !name.trim().is_empty(), egui::Button::new("Save name")).clicked() {
                            match self.rename_session(session, name) { Ok(()) => closed = true, Err(error) => self.management_error = error }
                        }
                    });
                }
                Dialog::Move { session, project } => {
                    ui.heading("Move session to project");
                    ui.label("Only its GUI group changes. The session keeps its original working folder, PI conversation, draft and profile.");
                    if let Some(session) = self.sessions.iter().find(|item| &item.id == session) {
                        ui.add(egui::Label::new(format!("{}\nWorking folder: {}", session.title, session.folder)).truncate()).on_hover_text(&session.folder);
                    }
                    project_picker(ui, &self.projects, project);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Cancel").clicked() { closed = true; }
                        let different = self.sessions.iter().find(|item| &item.id == session).is_some_and(|item| self.projects[item.project].id != *project);
                        if ui.add_enabled(enabled && different, egui::Button::new("Move session")).clicked() {
                            match self.move_session(session, project) { Ok(()) => closed = true, Err(error) => self.management_error = error }
                        }
                    });
                }
                Dialog::DeleteSession(id) => { closed = self.deletion_ui(ui, id, false, enabled); }
                Dialog::DeleteProject(id) => { closed = self.deletion_ui(ui, id, true, enabled); }
                Dialog::Import(import) => {
                    ui.heading("Import PI conversations");
                    ui.label("Add selected file references to a project. Import stays disconnected; Connect PI explicitly to load a conversation.");
                    if let Some(report) = import.job.as_ref().and_then(Job::poll) {
                        import.report = report;
                        import.job = None;
                        import.scanned = true;
                    }
                    import.show_body(ui, ctx, &self.projects, &self.sessions, enabled && !self.preview);
                    ui.label("Imported sessions keep their original working folder, even when it differs from the selected project.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Cancel").clicked() { closed = true; }
                        if ui.add_enabled(enabled && import.job.is_none() && !import.selected.is_empty(), egui::Button::new(format!("Import selected ({})", import.selected.len()))).clicked() {
                            let selected: Vec<_> = import.report.candidates.iter().filter(|candidate| import.selected.contains(&candidate.path)).cloned().collect();
                            match self.import_sessions(&import.project, &selected) { Ok(_) => closed = true, Err(error) => import.error = error }
                        }
                    });
                }
            }
            if !self.management_error.is_empty() { ui.label(&self.management_error); }
        });
        if !closed && !response.should_close() {
            self.management = Some(dialog);
        }
    }
}

fn project_picker(ui: &mut egui::Ui, projects: &[Project], selected: &mut String) {
    ui.label(RichText::new("Destination project").strong());
    egui::ComboBox::from_id_salt("management-project")
        .width(ui.available_width().min(360.0))
        .selected_text(
            projects
                .iter()
                .find(|project| &project.id == selected)
                .map_or("Choose a project", |project| project.name.as_str()),
        )
        .show_ui(ui, |ui| {
            for project in projects {
                ui.selectable_value(selected, project.id.clone(), &project.name)
                    .on_hover_text(&project.folder);
            }
        });
}
