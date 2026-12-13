use super::*;
use crate::workspace::{
    self, Snapshot,
    storage::{self, Event, Worker},
};
use std::{collections::HashMap, path::PathBuf};

#[cfg(test)]
mod tests;

const DEBOUNCE: Duration = Duration::from_millis(350);
const MAX_DIRTY: Duration = Duration::from_secs(2);

pub(super) struct Persistence {
    directory: Option<PathBuf>,
    worker: Option<Worker>,
    loading: bool,
    read_only: bool,
    error: Option<(u64, String)>,
    warning: Option<String>,
    revision: u64,
    saved: u64,
    dirty_since: Option<Instant>,
    due: Option<Instant>,
    last: Option<Snapshot>,
    closing: bool,
    allow_close: bool,
}
impl Persistence {
    fn new(directory: Result<PathBuf, String>, ctx: &egui::Context) -> Self {
        let (directory, worker, error) = match directory {
            Ok(path) => match Worker::start(path.clone(), ctx.clone()) {
                Ok(worker) => (Some(path), Some(worker), None),
                Err(error) => (
                    Some(path),
                    None,
                    Some(format!(
                        "Cannot start GUI storage worker: {error}. Drafts are only in memory."
                    )),
                ),
            },
            Err(error) => (None, None, Some(error)),
        };
        Self {
            directory,
            loading: worker.is_some(),
            read_only: worker.is_none(),
            worker,
            error: error.map(|e| (0, e)),
            warning: None,
            revision: 0,
            saved: 0,
            dirty_since: None,
            due: None,
            last: None,
            closing: false,
            allow_close: false,
        }
    }
    fn changed(&mut self) {
        let now = Instant::now();
        let first = *self.dirty_since.get_or_insert(now);
        self.due = Some((now + DEBOUNCE).min(first + MAX_DIRTY));
    }
    fn saved(&self) -> bool {
        !self.loading
            && !self.read_only
            && self.error.is_none()
            && self.dirty_since.is_none()
            && self.saved == self.revision
    }
}

impl HarnessApp {
    /// Only the product entry opts into disk I/O. Demo and ordinary unit-test
    /// constructors never access the user's workspace directory.
    pub fn with_workspace_directory(
        mut self,
        ctx: &egui::Context,
        directory: Result<PathBuf, String>,
    ) -> Self {
        if !self.preview {
            self.persistence = Some(Persistence::new(directory, ctx));
        }
        self
    }
    pub(super) fn workspace_read_only(&self) -> bool {
        self.persistence.as_ref().is_some_and(|p| p.read_only)
    }
    pub(super) fn workspace_settings(&self) -> workspace::Settings {
        workspace::Settings {
            dark: self.dark,
            sidebar_open: self.navigation_open,
            pi_path: self.pi_path.clone(),
            read_only: self.launch_read_only,
            skip_project: self.launch_skip_project,
        }
    }
    fn workspace_snapshot(&self) -> Snapshot {
        Snapshot {
            version: workspace::VERSION,
            revision: 0,
            projects: self
                .projects
                .iter()
                .map(|p| workspace::Project {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    folder: p.folder.clone(),
                    default_profile: self.profiles[p.default_profile].name.clone(),
                    last_session: self.sessions[p.last_session].id.clone(),
                })
                .collect(),
            sessions: self
                .sessions
                .iter()
                .map(|s| workspace::Session {
                    id: s.id.clone(),
                    project: self.projects[s.project].id.clone(),
                    title: s.title.clone(),
                    title_locked: s.title_locked,
                    folder: s.folder.clone(),
                    profile: self.profiles[s.profile_id].name.clone(),
                    pi_file: s.pi_file.clone(),
                    draft: s.draft.clone(),
                    recovered: s.recovered.clone(),
                    pinned: s.pinned,
                    archived: s.archived,
                })
                .collect(),
            active_session: self.sessions[self.active].id.clone(),
            settings: self.workspace_settings(),
        }
    }
    fn restore_workspace(
        &mut self,
        snapshot: &Snapshot,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        snapshot.validate()?;
        if self.preview || self.owned_runtime_count() > 0 || self.running.is_some() {
            return Err(
                "Workspace restore is only allowed before a live connection starts.".into(),
            );
        }
        let project_ids: HashMap<_, _> = snapshot
            .projects
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.as_str(), i))
            .collect();
        let session_ids: HashMap<_, _> = snapshot
            .sessions
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.as_str(), i))
            .collect();
        let mut unknown_profile = false;
        let mut profile_id = |name: &str| {
            self.profiles
                .iter()
                .position(|p| p.name == name)
                .unwrap_or_else(|| {
                    unknown_profile = true;
                    0
                })
        };
        let projects = snapshot
            .projects
            .iter()
            .map(|p| Project {
                id: p.id.clone(),
                name: p.name.clone(),
                folder: p.folder.clone(),
                default_profile: profile_id(&p.default_profile),
                last_session: session_ids[p.last_session.as_str()],
            })
            .collect();
        let sessions = snapshot
            .sessions
            .iter()
            .map(|s| {
                let profile = profile_id(&s.profile);
                let mut session = Session::in_project(
                    project_ids[s.project.as_str()],
                    &s.folder,
                    profile,
                    &self.profiles[profile],
                );
                session.id = s.id.clone();
                session.title = s.title.clone();
                session.title_locked = s.title_locked;
                session.pi_file = s.pi_file.clone();
                session.draft = s.draft.clone();
                session.recovered = s.recovered.clone();
                session.pinned = s.pinned;
                session.archived = s.archived;
                session
            })
            .collect();
        self.projects = projects;
        self.sessions = sessions;
        self.transcripts.clear();
        self.transcript_layout = super::transcript::LayoutCache::default();
        self.active = session_ids[snapshot.active_session.as_str()];
        self.dark = snapshot.settings.dark;
        self.navigation_open = snapshot.settings.sidebar_open;
        self.pi_path = snapshot.settings.pi_path.clone();
        self.launch_read_only = snapshot.settings.read_only;
        self.launch_skip_project = snapshot.settings.skip_project;
        self.live = live::Live::for_session(
            self.sessions[self.active].id.clone(),
            self.launch_read_only,
            self.launch_skip_project,
        );
        self.runtimes.by_session.clear();
        self.mode = SendMode::Message;
        self.inspector = false;
        let project = self.project_id();
        self.editing_project = Some(project);
        self.project_name = self.projects[project].name.clone();
        self.project_folder = self.projects[project].folder.clone();
        self.project_profile = self.projects[project].default_profile;
        self.selected_profile = self.sessions[self.active].profile_id;
        self.selected_provider = self.sessions[self.active].engine.provider;
        self.provider_draft = ProviderDraft::from(&self.providers[self.selected_provider]);
        theme::apply(ctx, self.dark);
        self.notice = if unknown_profile {
            "GUI workspace restored; an unavailable example profile was replaced with Development. PI is disconnected and no request was replayed."
        } else {
            "GUI workspace and drafts restored. PI is disconnected; Connect PI explicitly to read the saved conversation. No request was replayed."
        }.into();
        Ok(())
    }
    pub(super) fn workspace_changed(&mut self) {
        if let Some(storage) = &mut self.persistence {
            storage.changed();
        }
    }
    /// Capture at the debounce deadline or an explicit barrier, not per frame/key.
    pub(super) fn flush_workspace(&mut self, force: bool) {
        let Some(storage) = &self.persistence else {
            return;
        };
        if storage.loading || storage.read_only || (!force && storage.dirty_since.is_none()) {
            return;
        }
        let mut snapshot = self.workspace_snapshot();
        let storage = self.persistence.as_mut().unwrap();
        snapshot.revision = storage.revision;
        if !force && storage.error.is_none() && storage.last.as_ref() == Some(&snapshot) {
            storage.dirty_since = None;
            storage.due = None;
            return;
        }
        let Some(revision) = storage.revision.checked_add(1).filter(|r| *r < u64::MAX) else {
            storage.error = Some((storage.revision, "GUI save revision exhausted. Keep/copy your drafts and use a fresh data directory.".into()));
            storage.read_only = true;
            return;
        };
        snapshot.revision = revision;
        storage.revision = revision;
        storage.last = Some(snapshot.clone());
        storage.dirty_since = None;
        storage.due = None;
        if let Some(worker) = &storage.worker {
            worker.submit(snapshot);
        }
    }
    pub(super) fn poll_workspace(&mut self, ctx: &egui::Context) {
        let events: Vec<_> = self
            .persistence
            .as_ref()
            .and_then(|s| s.worker.as_ref())
            .map(|w| w.poll().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::Loaded(Ok(loaded)) => {
                    let restored = loaded
                        .snapshot
                        .as_ref()
                        .map(|s| self.restore_workspace(s, ctx))
                        .transpose();
                    let storage = self.persistence.as_mut().unwrap();
                    storage.loading = false;
                    if let Err(error) = restored {
                        storage.read_only = true;
                        storage.error = Some((0, error));
                    } else {
                        storage.revision = loaded.snapshot.as_ref().map_or(0, |s| s.revision);
                        storage.saved = storage.revision;
                        storage.last = loaded.snapshot;
                        storage.warning = loaded.warning;
                        // Fresh workspace or normalized, unavailable example profile.
                        storage.changed();
                    }
                }
                Event::Loaded(Err(error)) => {
                    let storage = self.persistence.as_mut().unwrap();
                    storage.loading = false;
                    storage.read_only = true;
                    storage.error = Some((0, error));
                }
                Event::Saved(revision) => {
                    let storage = self.persistence.as_mut().unwrap();
                    storage.saved = storage.saved.max(revision);
                    if storage
                        .error
                        .as_ref()
                        .is_some_and(|(failed, _)| revision >= *failed)
                    {
                        storage.error = None;
                    }
                }
                Event::Failed { revision, message } => {
                    self.persistence.as_mut().unwrap().error = Some((
                        revision,
                        format!("GUI save failed: {message}. Current drafts remain in memory."),
                    ));
                }
            }
        }
        if let Some(storage) = &mut self.persistence
            && !storage.read_only
            && storage.worker.as_ref().is_some_and(Worker::finished)
        {
            storage.loading = false;
            storage.read_only = true;
            storage.error = Some((storage.revision, "GUI storage worker stopped unexpectedly. Drafts remain in memory; copy them before reopening.".into()));
        }
    }
    pub(super) fn tick_workspace(&mut self, ctx: &egui::Context) {
        let due = self
            .persistence
            .as_ref()
            .and_then(|s| (!s.loading && !s.read_only).then_some(s.due).flatten());
        if let Some(due) = due {
            if Instant::now() >= due {
                self.flush_workspace(false);
            } else {
                ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
            }
        }
    }
    pub(super) fn workspace_loading(&self) -> bool {
        self.persistence.as_ref().is_some_and(|s| s.loading)
    }
    pub(super) fn workspace_allow_close(&self) -> bool {
        self.runtimes.shutdown.allow_close
            || self.persistence.as_ref().is_some_and(|s| s.allow_close)
    }
    pub(super) fn workspace_closing(&self) -> bool {
        self.persistence
            .as_ref()
            .map_or(self.runtimes.shutdown.requested, |s| s.closing)
    }
    pub(super) fn begin_workspace_close(&mut self, ctx: &egui::Context) {
        if self.preview {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if !self.workspace_closing() {
            self.runtimes.shutdown = runtime::Shutdown {
                requested: true,
                consent: !self.needs_stop_before_close(),
                ..runtime::Shutdown::default()
            };
            if let Some(storage) = &mut self.persistence {
                storage.closing = true;
            }
            self.cancel_attachment_send();
            self.image_paste_pending = None;
            self.autocomplete.close();
            self.workspace_changed();
            if self.owned_runtime_count() == 0 && !self.workspace_loading() {
                self.flush_workspace(true);
                self.runtimes.shutdown.final_revision =
                    self.persistence.as_ref().map(|storage| storage.revision);
            }
        }
    }
    pub(super) fn workspace_loading_screen(&self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spinner();
            ui.label("Loading saved GUI workspace…");
            ui.label("PI stays disconnected. Drafts and projects will appear after loading.");
        });
    }
    pub(super) fn workspace_close_screen(&mut self, ctx: &egui::Context) {
        let consent = self.runtimes.shutdown.consent;
        let failures = if consent {
            self.advance_owned_shutdown(false)
        } else {
            Vec::new()
        };
        let drained = self.owned_runtime_count() == 0 && !self.workspace_loading();
        if drained && self.runtimes.shutdown.final_revision.is_none() {
            self.flush_workspace(true);
            self.runtimes.shutdown.final_revision =
                self.persistence.as_ref().map(|storage| storage.revision);
        }
        let saved = drained
            && self.persistence.as_ref().is_none_or(|storage| {
                storage.saved() && Some(storage.revision) == self.runtimes.shutdown.final_revision
            });
        if saved {
            self.runtimes.shutdown.allow_close = true;
            if let Some(storage) = &mut self.persistence {
                storage.allow_close = true;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let mut retry = false;
        let mut discard = false;
        let mut cancel = false;
        let mut stop = false;
        let mut force = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(if drained { "Saving GUI workspace before closing" } else { "Closing owned PI connections" });
            if !drained {
                if !consent {
                    ui.label("Some sessions are running or waiting for a request. Closing stops every owned connection. Accepted tasks will never be replayed.");
                    stop = ui.button("Stop runs and close").clicked();
                } else {
                    ui.spinner();
                    ui.label("Clearing queues, waiting for settlement, then closing and draining every owned PI process…");
                }
                for error in &failures { ui.colored_label(theme::foreground(theme::AMBER, self.dark), error); }
                if !failures.is_empty() {
                    ui.label("Disconnecting may interrupt unfinished work. Queue recovery is limited to text PI actually returned.");
                    force = ui.button("Disconnect remaining PI processes and close").clicked();
                }
            }
            if drained && let Some(storage) = &self.persistence {
                if let Some((_, error)) = &storage.error {
                    ui.colored_label(theme::foreground(theme::AMBER, self.dark), error);
                    if !storage.read_only {
                        retry = ui.button("Retry saving").clicked();
                    }
                } else {
                    ui.spinner();
                    ui.label("Waiting for the latest draft and metadata to finish saving…");
                }
            }
            ui.horizontal_wrapped(|ui| {
                cancel = ui.button("Keep app open").clicked();
                discard = ui.add_enabled(drained, egui::Button::new("Close without waiting for save")).clicked();
            });
        });
        if stop {
            self.runtimes.shutdown.consent = true;
        }
        if force {
            self.advance_owned_shutdown(true);
        }
        if retry {
            self.flush_workspace(true);
            self.runtimes.shutdown.final_revision =
                self.persistence.as_ref().map(|storage| storage.revision);
        }
        if cancel {
            if let Some(storage) = &mut self.persistence {
                storage.closing = false;
            }
            self.keep_open_after_shutdown();
        }
        if discard && drained {
            if let Some(storage) = &mut self.persistence {
                storage.allow_close = true;
            }
            self.runtimes.shutdown.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(20));
        // A close request can arrive during startup; snapshot the restored state,
        // never the temporary default workspace shown while loading.
        self.tick_workspace(ctx);
    }
    pub(super) fn workspace_status(&self) -> &'static str {
        match self.persistence.as_ref() {
            None if self.preview => "Preview · memory only",
            None => "GUI storage disabled",
            Some(s) if s.loading => "Loading GUI workspace…",
            Some(s) if s.error.is_some() => "GUI save unavailable",
            Some(s) if s.warning.is_some() => "GUI backup recovered",
            Some(s) if s.saved() => "GUI workspace saved",
            Some(_) => "Saving GUI workspace…",
        }
    }
    pub(super) fn workspace_attention(&self) -> bool {
        self.persistence
            .as_ref()
            .is_some_and(|s| s.error.is_some() || s.warning.is_some())
    }
    pub(super) fn workspace_settings_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Save status");
        ui.label(self.workspace_status());
        if self.preview {
            ui.label(
                "Demo workspace and drafts stay in memory. No live GUI data is read or written.",
            );
        }
        let mut retry = false;
        if let Some(storage) = &mut self.persistence {
            if let Some(directory) = &storage.directory {
                ui.add(
                    egui::Label::new(format!(
                        "File: {}",
                        directory.join(storage::FILE_NAME).display()
                    ))
                    .selectable(true)
                    .wrap(),
                );
            }
            ui.label("Stores projects, session references, appearance, connection choices and drafts as plain UTF-8 JSON. PI owns conversation history, queues, auth and model configuration. Restoring never connects or sends a task.");
            ui.label("Drafts are local plain text, not encrypted. Recent saves also exist in workspace.json.bak. Demo data is never saved here.");
            if let Some((_, error)) = &storage.error {
                ui.colored_label(theme::foreground(theme::AMBER, self.dark), error);
                if !storage.read_only {
                    retry = ui.button("Retry saving current workspace").clicked();
                }
            }
            if let Some(warning) = &storage.warning {
                ui.colored_label(theme::foreground(theme::AMBER, self.dark), warning);
                if ui.button("Dismiss recovery notice").clicked() {
                    storage.warning = None;
                }
            }
        }
        if retry {
            self.flush_workspace(true);
        }
    }
}
