//! Stable session ownership for live connections; selection only changes the view.
use super::*;
use crate::pi::Event;
use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    sync::{Arc, Mutex},
};

pub(super) const MAX_CONNECTIONS: usize = 2;
const EVENTS_PER_FRAME: usize = 128;
const REDUCER_BUDGET: Duration = Duration::from_millis(4);

#[derive(Default)]
pub(super) struct RuntimeManager {
    // The viewed entry lives in HarnessApp.live so rendering can borrow it directly.
    // Navigation moves entries, never process state or protocol ownership.
    pub by_session: HashMap<String, live::Live>,
    pub leases: IdentityLeases,
    pub transport_budget: crate::pi::TransportBudget,
    generation: u64,
    cursor: usize,
    pub shutdown: Shutdown,
    attention: VecDeque<Activity>,
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum ActivityKind {
    Error,
    Result,
}
struct Activity {
    owner: String,
    generation: u64,
    revision: u64,
    kind: ActivityKind,
    at: Instant,
}
#[derive(Default)]
pub(super) struct Shutdown {
    pub requested: bool,
    pub consent: bool,
    pub allow_close: bool,
    pub final_revision: Option<u64>,
}
impl RuntimeManager {
    pub fn has_attention(&self, owner: &str) -> bool {
        self.attention.iter().any(|item| item.owner == owner)
    }
    pub fn attention_count(&self) -> usize {
        self.attention.len()
    }
    fn mark_attention(&mut self, owner: &str, generation: u64, revision: u64, kind: ActivityKind) {
        if self.attention.iter().any(|item| {
            item.owner == owner
                && item.generation == generation
                && item.revision == revision
                && item.kind == kind
        }) {
            return;
        }
        if self.attention.len() == 64 {
            self.attention.pop_front();
        }
        self.attention.push_back(Activity {
            owner: owner.into(),
            generation,
            revision,
            kind,
            at: Instant::now(),
        });
    }
    pub fn allocate_generation(&mut self) -> u64 {
        self.generation = self
            .generation
            .checked_add(1)
            .expect("runtime generation exhausted");
        self.generation
    }
}

#[derive(Clone, Default)]
pub(super) struct IdentityLeases(Arc<Mutex<HashMap<u64, Lease>>>);
struct Lease {
    cwd: FileIdentity,
    file: Option<FileIdentity>,
}
#[derive(PartialEq, Eq)]
struct FileIdentity {
    path: String,
    object: Option<(u64, u64)>,
}
impl FileIdentity {
    fn conflicts(&self, other: &Self) -> bool {
        self.path == other.path || self.object.is_some() && self.object == other.object
    }
    fn same_object(&self, other: &Self) -> bool {
        match (self.object, other.object) {
            (Some(a), Some(b)) => a == b,
            _ => self.path == other.path,
        }
    }
}
fn path_key(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        text.replace('/', "\\").to_lowercase()
    } else {
        text
    }
}
fn file_identity(path: &Path, must_exist: bool) -> Result<FileIdentity, String> {
    if !path.is_absolute() {
        return Err("PI conversation path must be absolute.".into());
    }
    let canonical = match path.canonicalize() {
        Ok(path) => path,
        Err(error) if !must_exist && error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or("PI conversation path has no parent.")?.canonicalize()
                .map_err(|_| "PI conversation directory is missing or inaccessible.".to_owned())?;
            return Ok(FileIdentity { path: path_key(&parent.join(path.file_name().ok_or("Invalid PI conversation filename.")?)), object: None });
        }
        Err(_) => return Err("Saved PI conversation file is missing or inaccessible. Your draft is preserved; no replacement conversation was started.".into()),
    };
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS);
    }
    let file = options
        .open(&canonical)
        .map_err(|_| "PI file or folder identity is inaccessible.".to_owned())?;
    #[cfg(windows)]
    let object = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err("Could not verify PI conversation file identity.".into());
        }
        Some((
            u64::from(info.dwVolumeSerialNumber),
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        ))
    };
    #[cfg(unix)]
    let object = {
        use std::os::unix::fs::MetadataExt;
        let metadata = file
            .metadata()
            .map_err(|_| "Could not verify PI conversation file identity.".to_owned())?;
        Some((metadata.dev(), metadata.ino()))
    };
    #[cfg(not(any(windows, unix)))]
    let object = {
        let _ = file;
        None
    };
    Ok(FileIdentity {
        path: path_key(&canonical),
        object,
    })
}
impl IdentityLeases {
    // Called only by launch/validation workers. The mutex serializes reservation commits.
    pub fn reserve(&self, generation: u64, cwd: &Path, file: Option<&str>) -> Result<(), String> {
        let canonical = cwd
            .canonicalize()
            .map_err(|_| "Working folder is missing or inaccessible.".to_owned())?;
        if !canonical.is_dir() {
            return Err("Working folder must be a directory.".into());
        }
        let cwd = file_identity(&canonical, true)?;
        let file = file
            .map(|path| file_identity(Path::new(path), true))
            .transpose()?;
        let mut leases = self.0.lock().unwrap();
        if leases.values().any(|lease| lease.cwd.conflicts(&cwd)) {
            return Err("Another owned PI connection already uses this working folder. Disconnect it before connecting here.".into());
        }
        if file.as_ref().is_some_and(|file| {
            leases.values().any(|lease| {
                lease
                    .file
                    .as_ref()
                    .is_some_and(|other| file.conflicts(other))
            })
        }) {
            return Err("Another owned PI connection already uses this conversation file.".into());
        }
        leases.insert(generation, Lease { cwd, file });
        Ok(())
    }
    pub fn reported_file(
        &self,
        generation: u64,
        path: &str,
        has_messages: bool,
    ) -> Result<(), String> {
        let require_existing = {
            let leases = self.0.lock().unwrap();
            let own = leases
                .get(&generation)
                .ok_or("PI connection reservation expired.")?;
            has_messages || own.file.as_ref().is_some_and(|file| file.object.is_some())
        };
        let file = file_identity(Path::new(path), require_existing)?;
        let mut leases = self.0.lock().unwrap();
        let own = leases
            .get(&generation)
            .ok_or("PI connection reservation expired.")?;
        if own
            .file
            .as_ref()
            .is_some_and(|expected| !expected.same_object(&file))
        {
            return Err("PI reported a different conversation file. Connection stopped; your draft is preserved.".into());
        }
        if leases.iter().any(|(key, lease)| {
            *key != generation
                && lease
                    .file
                    .as_ref()
                    .is_some_and(|other| file.conflicts(other))
        }) {
            return Err(
                "PI reported a conversation file already owned by another connection.".into(),
            );
        }
        leases.get_mut(&generation).unwrap().file = Some(file);
        Ok(())
    }
    pub fn release(&self, generation: u64) {
        self.0.lock().unwrap().remove(&generation);
    }
}

impl HarnessApp {
    pub(super) fn set_session_notice(&mut self, session_id: &str, notice: String) {
        if self.sessions[self.active].id == session_id {
            self.notice = notice.clone();
            self.live.notice = notice;
        } else if let Some(runtime) = self.runtimes.by_session.get_mut(session_id) {
            runtime.notice = notice;
        }
    }
    pub(super) fn runtime_for(&self, session_id: &str) -> Option<&live::Live> {
        if self.live.owner.as_deref() == Some(session_id) {
            Some(&self.live)
        } else {
            self.runtimes.by_session.get(session_id)
        }
    }
    pub(super) fn owned_runtime_count(&self) -> usize {
        usize::from(self.live.connected())
            + self
                .runtimes
                .by_session
                .values()
                .filter(|live| live.connected())
                .count()
    }
    pub(super) fn needs_stop_before_close(&self) -> bool {
        std::iter::once(&self.live)
            .chain(self.runtimes.by_session.values())
            .any(|runtime| {
                runtime.run_started.is_some()
                    || matches!(runtime.phase, live::Phase::Busy | live::Phase::Stopping)
                    || runtime.dialog.is_some()
            })
    }
    pub(super) fn advance_owned_shutdown(&mut self, force: bool) -> Vec<String> {
        let mut failures = Vec::new();
        for index in 0..self.sessions.len() {
            let owner = &self.sessions[index].id;
            let runtime = if index == self.active {
                &mut self.live
            } else if let Some(runtime) = self.runtimes.by_session.get_mut(owner) {
                runtime
            } else {
                continue;
            };
            if !runtime.connected() {
                continue;
            }
            let mut reducer = live::Reducer {
                live: runtime,
                session: &mut self.sessions[index],
                images: &mut self.composer_images,
                dirty: false,
            };
            if force {
                reducer.live.close_failed = None;
                reducer.live_error("PI connection interrupted during close. No task was replayed. Queued text could only be recovered if PI returned it before disconnect.".into());
            } else if reducer.live.close_failed.is_none() {
                let since = *reducer.live.close_since.get_or_insert(Instant::now());
                if since.elapsed() > Duration::from_secs(12)
                    && !matches!(
                        reducer.live.phase,
                        live::Phase::Disconnecting | live::Phase::Error
                    )
                {
                    reducer.live.close_failed = Some("PI has not settled for close. Keep the app open or explicitly disconnect the remaining processes.".into());
                } else {
                    match reducer.live.phase {
                        live::Phase::Busy if !reducer.live.close_stop_requested => {
                            reducer.live.close_stop_requested = true;
                            reducer.live.phase = live::Phase::Stopping;
                            if let Err(error) = reducer.request_live(
                                serde_json::json!({"type":"clear_queue"}),
                                live::Pending::ClearStop,
                            ) {
                                reducer.live.close_failed = Some(error);
                            }
                        }
                        live::Phase::Ready if reducer.can_disconnect_for_close() => {
                            if reducer.session.queue.is_empty() {
                                reducer.live.phase = live::Phase::Disconnecting;
                                if let Some(bridge) = &reducer.live.bridge {
                                    bridge.disconnect();
                                }
                            } else if let Err(error) = reducer.request_live(
                                serde_json::json!({"type":"clear_queue"}),
                                live::Pending::ClearQueue,
                            ) {
                                reducer.live.close_failed = Some(error);
                            }
                        }
                        live::Phase::Starting | live::Phase::Offline | live::Phase::Error => {
                            reducer.live.phase = if reducer.live.phase == live::Phase::Error {
                                live::Phase::Error
                            } else {
                                live::Phase::Disconnecting
                            };
                            if let Some(bridge) = &reducer.live.bridge {
                                bridge.disconnect();
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(error) = &reducer.live.close_failed {
                failures.push(format!("{}: {error}", reducer.session.title));
            }
            let dirty = reducer.dirty;
            if dirty {
                self.workspace_changed();
            }
        }
        failures
    }
    pub(super) fn keep_open_after_shutdown(&mut self) {
        self.runtimes.shutdown = Shutdown::default();
        for runtime in std::iter::once(&mut self.live).chain(self.runtimes.by_session.values_mut())
        {
            runtime.close_since = None;
            runtime.close_failed = None;
            runtime.close_stop_requested = false;
        }
    }
    pub(super) fn any_live_run(&self) -> bool {
        self.live.run_started.is_some()
            || self
                .runtimes
                .by_session
                .values()
                .any(|live| live.run_started.is_some())
    }
    pub(super) fn viewed_running(&self) -> bool {
        if self.preview {
            self.running.is_some()
        } else {
            self.live.run_started.is_some()
        }
    }
    pub(super) fn reduce_viewed<T>(
        &mut self,
        apply: impl FnOnce(&mut live::Reducer<'_>) -> T,
    ) -> T {
        let old_notice = self.live.notice.clone();
        let mut reducer = live::Reducer {
            live: &mut self.live,
            session: &mut self.sessions[self.active],
            images: &mut self.composer_images,
            dirty: false,
        };
        let result = apply(&mut reducer);
        let dirty = reducer.dirty;
        if self.live.notice != old_notice {
            self.notice = self.live.notice.clone();
        }
        if dirty {
            self.workspace_changed();
        }
        result
    }
    pub(super) fn switch_live_view(&mut self, index: usize) {
        if index == self.active {
            return;
        }
        self.cancel_attachment_send();
        self.autocomplete.close();
        self.model_picker = model_picker::PickerState::default();
        self.setup_expanded = false;
        self.applied_config = false;
        self.notice_details = false;
        self.queue_recovery = None;
        self.composer_input = None;
        if let Some(registration) = &self.window_registration {
            registration.set_composer_focused(false);
        }
        self.live.mode = Some(self.mode);
        self.live.notice = self.notice.clone();
        self.live.owner = Some(self.sessions[self.active].id.clone());
        let id = self.sessions[index].id.clone();
        let next = self.runtimes.by_session.remove(&id).unwrap_or_else(|| {
            let mut live = live::Live::for_session(id, self.launch_read_only, self.launch_skip_project);
            live.notice = "Connect PI explicitly to load this conversation. Your draft stays in this session.".into();
            live
        });
        let old = std::mem::replace(&mut self.live, next);
        self.runtimes
            .by_session
            .insert(self.sessions[self.active].id.clone(), old);
        self.mode = self.live.mode.unwrap_or(SendMode::Message);
        self.notice = self.live.notice.clone();
    }
    pub(super) fn poll_live(&mut self, ctx: &egui::Context) {
        self.runtimes.attention.retain(|item| {
            let runtime = if self.live.owner.as_deref() == Some(&item.owner) {
                Some(&self.live)
            } else {
                self.runtimes.by_session.get(&item.owner)
            };
            runtime.is_some_and(|runtime| runtime.generation == item.generation)
                && self
                    .sessions
                    .iter()
                    .any(|session| session.id == item.owner && session.unseen)
        });
        let mut owners: Vec<_> = self
            .runtimes
            .by_session
            .iter()
            .filter(|(_, runtime)| runtime.connected())
            .map(|(id, _)| id.clone())
            .collect();
        if self.live.connected() {
            owners.push(self.sessions[self.active].id.clone());
        }
        owners.sort();
        if owners.is_empty() {
            return;
        }
        let start = self.runtimes.cursor % owners.len();
        self.runtimes.cursor = start + 1;
        let deadline = Instant::now() + REDUCER_BUDGET;
        for turn in 0..EVENTS_PER_FRAME {
            let owner = &owners[(start + turn) % owners.len()];
            let Some(index) = self
                .sessions
                .iter()
                .position(|session| &session.id == owner)
            else {
                continue;
            };
            let viewed = index == self.active;
            let runtime = if viewed {
                &mut self.live
            } else {
                self.runtimes.by_session.get_mut(owner).unwrap()
            };
            let old_notice = runtime.notice.clone();
            let old_phase = runtime.phase;
            runtime.expire_dialogs();
            let envelope = runtime
                .bridge
                .as_mut()
                .and_then(|bridge| bridge.poll_limit(1).pop());
            let revision = runtime.run_revision;
            let previously_failed = self.sessions[index].last_run_error;
            let settled = envelope.as_ref().is_some_and(|envelope| {
                envelope.generation == runtime.generation
                    && matches!(old_phase, live::Phase::Busy | live::Phase::Stopping)
                    && matches!(&envelope.event, Event::Record(record) if record["type"] == "agent_settled")
            });
            let mut reducer = live::Reducer {
                live: runtime,
                session: &mut self.sessions[index],
                images: &mut self.composer_images,
                dirty: false,
            };
            let identity = reducer
                .live
                .identity_check
                .as_ref()
                .map(|job| job.try_recv());
            if let Some(result) = identity {
                match result {
                    Ok(result) => reducer.complete_identity(result),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => reducer.complete_identity(
                        Err("PI file identity worker stopped unexpectedly.".into()),
                    ),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                }
            }
            if let Some(envelope) = envelope
                && envelope.generation == reducer.live.generation
            {
                match envelope.event {
                    Event::Started { pid, executable } => {
                        reducer.live.pid = Some(pid);
                        reducer.live.executable = executable;
                        if matches!(
                            reducer.live.phase,
                            live::Phase::Error | live::Phase::Disconnecting
                        ) {
                            continue;
                        }
                        for kind in [
                            "get_state",
                            "get_messages",
                            "get_available_models",
                            "get_available_thinking_levels",
                            "get_session_stats",
                        ] {
                            if let Err(error) = reducer.request_live(
                                serde_json::json!({"type":kind}),
                                live::Pending::Bootstrap(kind),
                            ) {
                                reducer.live_error(error);
                                break;
                            }
                        }
                    }
                    Event::Record(record) => reducer.consume_live(record, envelope.received_at),
                    Event::Diagnostic(text) => reducer.live.diagnostics = text,
                    Event::RequestTimeout { id, command } => reducer.command_timeout(&id, &command),
                    Event::Fault(error) => reducer.live_error(error),
                    Event::Exited { code, requested } => {
                        if !requested && reducer.live.phase != live::Phase::Error {
                            reducer.live_error(format!(
                                "PI exited unexpectedly ({code:?}). The task was not replayed."
                            ));
                        }
                        reducer.clear_tool_activity();
                        reducer.live.clear_dialogs();
                        reducer.live.run_started = None;
                        reducer.live.pid = None;
                    }
                }
            }
            let finished = reducer.live.bridge.as_ref().is_some_and(|bridge| {
                bridge.finished() && !bridge.has_events() && reducer.live.identity_check.is_none()
            });
            if finished {
                if !matches!(
                    reducer.live.phase,
                    live::Phase::Error | live::Phase::Disconnecting | live::Phase::Offline
                ) {
                    reducer.live_error("PI worker stopped unexpectedly. Completion is unconfirmed; no task was replayed.".into());
                }
                reducer.clear_tool_activity();
                reducer.live.bridge.take(); // finished and drained: join cannot wait for process IO.
                reducer.live.run_started = None;
                reducer.live.pid = None;
                reducer.live.clear_dialogs();
                if reducer.live.phase != live::Phase::Error {
                    reducer.live.phase = live::Phase::Offline;
                }
                self.runtimes.leases.release(reducer.live.generation);
            }
            let dirty = reducer.dirty;
            if viewed && reducer.live.notice != old_notice {
                self.notice = reducer.live.notice.clone();
            }
            let generation = reducer.live.generation;
            let attention = if old_phase != live::Phase::Error
                && reducer.live.phase == live::Phase::Error
                || !previously_failed && reducer.session.last_run_error
            {
                Some(ActivityKind::Error)
            } else if settled && reducer.live.has_run_output && !reducer.session.last_run_error {
                Some(ActivityKind::Result)
            } else {
                None
            };
            if settled {
                reducer.live.has_run_output = false;
            }
            if dirty {
                self.workspace_changed();
            }
            if let Some(kind) = attention {
                self.runtimes
                    .mark_attention(owner, generation, revision, kind);
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(20));
    }
    pub(super) fn activity_count(&self) -> usize {
        self.runtimes.attention_count()
            + std::iter::once(&self.live)
                .chain(self.runtimes.by_session.values())
                .filter(|runtime| runtime.dialog.is_some())
                .count()
    }
    pub(super) fn runtime_activity(&mut self, ui: &mut egui::Ui) {
        if self.activity_count() == 0 {
            return;
        }
        let row = |index: usize, kind: &str, at: Instant| {
            let session = &self.sessions[index];
            let seconds = at.elapsed().as_secs();
            let age = if seconds < 60 {
                "just now".into()
            } else {
                format!("{} min ago", seconds / 60)
            };
            (
                index,
                format!(
                    "{} / {} · {kind} · {age}",
                    self.projects[session.project].name, session.title
                ),
            )
        };
        // Pending requests come directly from their runtime, outside the bounded history.
        let requests = self
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(index, session)| {
                let dialog = self.runtime_for(&session.id)?.dialog.as_ref()?;
                Some(row(index, "Request", dialog.received_at))
            });
        let history = self.runtimes.attention.iter().rev().filter_map(|item| {
            let index = self
                .sessions
                .iter()
                .position(|session| session.id == item.owner)?;
            if self.runtime_for(&item.owner)?.generation != item.generation {
                return None;
            }
            Some(row(
                index,
                match item.kind {
                    ActivityKind::Error => "Error",
                    ActivityKind::Result => "New result",
                },
                item.at,
            ))
        });
        let entries: Vec<_> = requests.chain(history).collect();
        if entries.is_empty() {
            return;
        }
        let mut selected = None;
        egui::CollapsingHeader::new(format!("Session activity ({})", entries.len()))
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("runtime-activity")
                    .max_height(160.0)
                    .show(ui, |ui| {
                        for (index, label) in entries {
                            if ui
                                .add(theme::toggle(&label, index == self.active))
                                .clicked()
                            {
                                selected = Some(index);
                            }
                        }
                    });
            });
        if let Some(index) = selected {
            self.select_session(index);
            self.live.dialog_deferred = false;
        }
    }
    pub(super) fn runtime_navigation(&mut self, ui: &mut egui::Ui) {
        if self.preview {
            return;
        }
        let entries: Vec<_> = self
            .sessions
            .iter()
            .enumerate()
            .filter_map(|(index, session)| {
                let runtime = self.runtime_for(&session.id)?;
                (runtime.connected() || runtime.run_started.is_some() || runtime.dialog.is_some())
                    .then(|| {
                        (
                            index,
                            format!(
                                "{} / {}: {}{}",
                                self.projects[session.project].name,
                                session.title,
                                runtime.label(),
                                if runtime.dialog.is_some() {
                                    " · Request"
                                } else {
                                    ""
                                }
                            ),
                        )
                    })
            })
            .collect();
        if entries.is_empty() {
            return;
        }
        let mut select = None;
        ui.horizontal_wrapped(|ui| {
            for (index, label) in entries {
                if ui
                    .add(theme::toggle(&label, self.active == index))
                    .clicked()
                {
                    select = Some(index);
                }
            }
        });
        if let Some(index) = select {
            self.select_session(index);
            self.live.dialog_deferred = false;
        }
    }
}

#[cfg(test)]
mod identity_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod polling_tests;
#[cfg(test)]
mod tests;
