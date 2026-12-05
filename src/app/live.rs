use super::*;
use crate::pi::{self, Bridge, Event, ToolRun, launcher};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Offline,
    Starting,
    Ready,
    Busy,
    Stopping,
    Disconnecting,
    Error,
}
#[derive(Debug)]
enum Pending {
    Bootstrap(&'static str),
    Refresh(&'static str),
    Usage {
        bootstrap: bool,
        revision: u64,
    },
    Prompt {
        text: String,
        wire_text: String,
        during_run: bool,
        after_message: usize,
        image_ids: Vec<u64>,
    },
    ClearStop,
    Abort,
    ClearQueue,
    SetModel,
    SetThinking,
    Commands,
}
#[derive(Default)]
pub(super) struct Live {
    pub bridge: Option<Bridge>,
    pub phase: Phase,
    pub generation: u64,
    pub run_revision: u64,
    pub read_only: bool,
    pub skip_project: bool,
    pub pid: Option<u32>,
    pub executable: String,
    pub model: String,
    pub thinking: String,
    pub models: Vec<Value>,
    pub levels: Vec<String>,
    pub commands: Vec<pi::commands::Command>,
    pub commands_error: Option<String>,
    pub commands_loaded: bool,
    commands_requested: bool,
    // Runtime-only exact wire-to-draft mapping for PI-returned queue recovery.
    attachment_recovery: Vec<(String, String)>,
    pub stats: Option<super::context_meter::UsageStats>,
    usage_revision: u64,
    compacting: bool,
    pub error: String,
    pub diagnostics: String,
    pub next_session: Option<usize>,
    pub dialog: Option<Value>,
    pub dialog_text: String,
    binding: Option<usize>,
    committed: bool,
    pending: HashMap<String, Pending>,
    message_index: Option<usize>,
    blocks: BTreeMap<u64, String>,
}
impl Live {
    pub fn label(&self) -> &'static str {
        match self.phase {
            Phase::Offline => "PI disconnected",
            Phase::Starting => "Connecting to PI…",
            Phase::Ready => "PI connected · idle",
            Phase::Busy => "PI running",
            Phase::Stopping => "Stopping PI task…",
            Phase::Disconnecting => "Disconnecting PI…",
            Phase::Error => "PI connection error",
        }
    }
    pub fn connected(&self) -> bool {
        self.bridge.is_some()
    }
    pub fn ready(&self) -> bool {
        self.phase == Phase::Ready
            && self
                .pending
                .values()
                .all(|pending| matches!(pending, Pending::Commands))
    }
    pub fn visible_stats(&self, session: usize) -> Option<&super::context_meter::UsageStats> {
        if self.committed
            && self.binding == Some(session)
            && matches!(self.phase, Phase::Ready | Phase::Busy | Phase::Stopping)
        {
            self.stats.as_ref()
        } else {
            None
        }
    }
    pub(super) fn release_offline_binding(&mut self) {
        debug_assert!(!self.connected());
        self.binding = None;
        self.committed = false;
        self.next_session = None;
        self.message_index = None;
        self.pending.clear();
        self.commands.clear();
        self.commands_error = None;
        self.commands_loaded = false;
        self.commands_requested = false;
        self.stats = None;
    }
    fn invalidate_usage(&mut self) {
        self.usage_revision += 1;
        if let Some(stats) = &mut self.stats {
            stats.clear_estimate();
        }
    }
}
impl HarnessApp {
    /// Default product entry. The old illustrative workspace remains available with --demo.
    pub fn live(ctx: &egui::Context) -> Self {
        let mut app = Self::new(ctx);
        app.preview = false;
        let folder =
            launcher::display_path(&std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let name = PathBuf::from(&folder)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Project")
            .to_string();
        app.projects = vec![Project {
            id: crate::workspace::new_id(),
            name: name.clone(),
            folder: folder.clone(),
            last_session: 0,
            default_profile: 0,
        }];
        app.sessions = vec![Session::in_project(0, &folder, 0, &app.profiles[0])];
        app.project_name = name;
        app.project_folder = folder;
        app.pi_path = "auto".into();
        app.live.read_only = true;
        app.live.skip_project = true;
        app.notice = "Connect PI to start a real session. Read-only test mode uses your installed PI model/auth configuration.".into();
        app
    }
    fn request_live(&mut self, value: Value, pending: Pending) -> Result<(), String> {
        let bridge = self.live.bridge.as_mut().ok_or("PI is disconnected.")?;
        let id = bridge.request(value)?;
        // A process generation alone cannot reject a pre-compaction/model-change
        // stats reply. Capture the usage revision at request time as well.
        let pending = match pending {
            Pending::Bootstrap("get_session_stats") => Pending::Usage {
                bootstrap: true,
                revision: self.live.usage_revision,
            },
            Pending::Refresh("get_session_stats") => Pending::Usage {
                bootstrap: false,
                revision: self.live.usage_revision,
            },
            pending => pending,
        };
        self.live.pending.insert(id, pending);
        Ok(())
    }
    pub(super) fn connect_live(&mut self, ctx: &egui::Context) {
        self.start_live_for(ctx, self.active);
    }
    fn start_live_for(&mut self, ctx: &egui::Context, target: usize) {
        if self.live.connected() {
            return;
        }
        let selector = self.pi_path.clone();
        let session = &self.sessions[target];
        let cwd = PathBuf::from(&session.folder);
        let session_file = session.pi_file.clone();
        let read_only = self.live.read_only;
        let skip_project_resources = self.live.skip_project;
        self.live.binding = Some(target);
        self.live.committed = false;
        self.live.generation += 1;
        let launch = move || {
            if let Some(file) = &session_file
                && !PathBuf::from(file).is_file()
            {
                return Err(format!(
                    "Saved PI conversation file is missing or inaccessible: {file}. Your draft is preserved. Restore the file or create a new GUI session; no replacement conversation was started."
                ));
            }
            Ok(launcher::Launch {
                executable: launcher::locate(&selector)?,
                cwd,
                session_file,
                read_only,
                skip_project_resources,
                session_dir: launcher::session_directory(),
            })
        };
        self.live.error.clear();
        self.live.diagnostics.clear();
        self.live.pending.clear();
        self.live.models.clear();
        self.live.levels.clear();
        self.live.commands.clear();
        self.live.commands_error = None;
        self.live.commands_loaded = false;
        self.live.commands_requested = false;
        self.live.attachment_recovery.clear();
        self.live.stats = None;
        self.live.compacting = false;
        self.live.usage_revision = 0;
        self.live.pid = None;
        self.live.dialog = None;
        self.live.message_index = None;
        self.live.phase = Phase::Starting;
        self.live.bridge = Some(Bridge::start(self.live.generation, launch, ctx.clone()));
        self.notice = "Starting owned PI process and reading its state…".into();
    }
    pub(super) fn disconnect_live(&mut self) {
        self.cancel_attachment_send();
        self.live.commands.clear();
        self.live.commands_loaded = false;
        self.autocomplete.close();
        if let Some(bridge) = &self.live.bridge {
            bridge.disconnect();
            self.live.phase = Phase::Disconnecting;
            self.notice = "Closing PI stdin and waiting for its owned process tree to exit…".into();
        }
    }
    pub(super) fn submit_live(&mut self) {
        if self.attachment_send.is_some() {
            return;
        }
        let draft = self.sessions[self.active].draft.trim().to_owned();
        let Some(busy) = self.validate_live_submission(&draft) else {
            return;
        };
        match crate::file_search::selected_mentions(&draft) {
            Ok(mentions) if !mentions.is_empty() => {
                let session = &self.sessions[self.active];
                self.attachment_send = Some(PendingAttachmentSend {
                    session_id: session.id.clone(),
                    folder: PathBuf::from(&session.folder),
                    generation: self.live.generation,
                    run_revision: self.live.run_revision,
                    draft: draft.clone(),
                    mode: self.mode,
                    busy,
                    job: crate::file_search::ResolveJob::start(
                        PathBuf::from(&session.folder),
                        draft,
                    ),
                    prepared: None,
                });
                self.notice = format!(
                    "Preparing {} selected file(s) off the UI thread…",
                    mentions.len()
                );
            }
            Ok(_) => self.dispatch_live_prompt(draft.clone(), draft, busy),
            Err(error) => self.notice = error,
        }
    }

    fn validate_live_submission(&mut self, text: &str) -> Option<bool> {
        if self.active_image_paste_pending() {
            self.notice = "Wait for clipboard image preparation to finish, then send again. Your draft is preserved.".into();
            return None;
        }
        let has_images = self
            .composer_images
            .get(&self.sessions[self.active].id)
            .is_some_and(|images| !images.is_empty());
        if text.is_empty() && !has_images {
            return None;
        }
        let busy = self.live.phase == Phase::Busy;
        if has_images && busy {
            self.notice = "Image attachments are supported on New task while PI is idle; remove them or wait for the active run. Your draft is preserved.".into();
            return None;
        }
        if !self.live.ready() && !busy {
            self.notice =
                "Connect PI and wait until it is ready before sending. Your draft is preserved."
                    .into();
            return None;
        }
        let command_name = text
            .trim_start()
            .strip_prefix('/')
            .and_then(|text| text.split_whitespace().next());
        if busy
            && self.live.commands.iter().any(|command| {
                Some(command.name.as_str()) == command_name
                    && command.source == pi::commands::Source::Extension
            })
        {
            self.notice = "Extension commands require New task while PI is idle; Steer/Follow-up do not execute extension commands.".into();
            return None;
        }
        if busy && self.mode == SendMode::Message {
            self.notice = "Choose Steer active run or Queue follow-up while PI is running.".into();
            return None;
        }
        if !busy && self.mode != SendMode::Message {
            self.notice =
                "Steer and follow-up require an active PI run. Choose New task to start.".into();
            return None;
        }
        Some(busy)
    }

    fn dispatch_live_prompt(&mut self, payload: String, recovery: String, busy: bool) {
        let Some(busy_now) = self.validate_live_submission(&recovery) else {
            return;
        };
        if busy != busy_now {
            self.notice =
                "PI run state changed while preparing the prompt. Review and send again.".into();
            return;
        }
        let images = self
            .composer_images
            .get(&self.sessions[self.active].id)
            .cloned()
            .unwrap_or_default();
        if !images.is_empty() && (busy || self.mode != SendMode::Message) {
            self.notice = "Image attachments are supported only for a new task while PI is idle. Remove them or choose New task after the current run.".into();
            return;
        }
        let image_ids = images.iter().map(|image| image.id).collect::<Vec<_>>();
        let wire_images = images
            .iter()
            .map(|image| {
                json!({
                    "type": "image",
                    "data": image.base64.as_ref(),
                    "mimeType": "image/png"
                })
            })
            .collect::<Vec<_>>();
        let kind = match self.mode {
            SendMode::Message => "prompt",
            SendMode::Steer => "steer",
            SendMode::FollowUp => "follow_up",
        };
        let remember = payload != recovery
            && !self
                .live
                .attachment_recovery
                .iter()
                .any(|(wire, _)| wire == &payload);
        if remember
            && (self.live.attachment_recovery.len() >= 32
                || self
                    .live
                    .attachment_recovery
                    .iter()
                    .map(|(wire, draft)| wire.len() + draft.len())
                    .sum::<usize>()
                    .saturating_add(payload.len() + recovery.len())
                    > 16 * 1024 * 1024)
        {
            self.notice = "File recovery memory is full. Reconnect PI before attaching more files. Your draft is preserved.".into();
            return;
        }
        let mut command = json!({"type":kind,"message":payload});
        if !wire_images.is_empty() {
            command["images"] = json!(wire_images);
        }
        match self.request_live(
            command,
            Pending::Prompt {
                // Recovery uses the visible draft reference, while deduplication
                // also recognizes the expanded text PI may already have recorded.
                text: recovery.clone(),
                wire_text: payload.clone(),
                during_run: busy,
                after_message: self.sessions[self.active].messages.len(),
                image_ids,
            },
        ) {
            Ok(()) => {
                if remember {
                    self.live.attachment_recovery.push((payload, recovery));
                }
                self.sessions[self.active].draft.clear();
                self.workspace_changed();
                self.flush_workspace(false);
                self.running = Some((self.active, Instant::now()));
                self.live.phase = Phase::Busy;
                self.notice = "Sent to PI; waiting for acceptance and run events…".into();
            }
            Err(error) => self.notice = error,
        }
    }

    pub(super) fn poll_attachment_send(&mut self) {
        let stale = self.attachment_send.as_ref().is_some_and(|pending| {
            self.sessions.get(self.active).is_none_or(|session| {
                session.id != pending.session_id
                    || Path::new(&session.folder) != pending.folder
                    || self.live.generation != pending.generation
                    || self.live.run_revision != pending.run_revision
                    || session.draft.trim() != pending.draft
                    || self.mode != pending.mode
            })
        });
        if stale {
            self.attachment_send.take();
            self.notice =
                "The draft or session changed while preparing file context. Nothing was sent."
                    .into();
            return;
        }
        let result = self
            .attachment_send
            .as_mut()
            .and_then(|pending| pending.job.poll());
        if let Some(result) = result {
            match result {
                Ok(payload) => {
                    if let Some(pending) = &mut self.attachment_send {
                        pending.prepared = Some(payload);
                    }
                }
                Err(error) => {
                    self.attachment_send.take();
                    self.notice = format!("File context was not sent. {error}");
                }
            }
        }
    }

    pub(super) fn finish_attachment_send(&mut self) {
        if !self
            .attachment_send
            .as_ref()
            .is_some_and(|pending| pending.prepared.is_some())
        {
            return;
        }
        let pending = self
            .attachment_send
            .take()
            .expect("prepared attachment send exists");
        let Some(session) = self.sessions.get(self.active) else {
            self.notice = "The selected session changed. Nothing was sent.".into();
            return;
        };
        if session.id != pending.session_id
            || Path::new(&session.folder) != pending.folder
            || self.live.generation != pending.generation
            || self.live.run_revision != pending.run_revision
            || session.draft.trim() != pending.draft
            || self.mode != pending.mode
        {
            self.notice =
                "The draft or session changed while preparing file context. Nothing was sent."
                    .into();
            return;
        }
        if self.workspace_closing() || self.workspace_allow_close() || self.management.is_some() {
            self.notice = "File preparation cancelled; the draft is preserved.".into();
            return;
        }
        self.dispatch_live_prompt(pending.prepared.unwrap(), pending.draft, pending.busy);
    }

    pub(super) fn cancel_attachment_send(&mut self) {
        self.attachment_send.take();
    }
    pub(super) fn retry_live_commands(&mut self) {
        if self.live.read_only
            || !self.live.connected()
            || !self.live.committed
            || !matches!(self.live.phase, Phase::Ready | Phase::Busy)
            || self
                .live
                .pending
                .values()
                .any(|pending| matches!(pending, Pending::Commands))
        {
            return;
        }
        self.live.commands_loaded = false;
        self.live.commands.clear();
        self.live.commands_error = None;
        self.live.commands_requested = true;
        if let Err(error) = self.request_live(json!({"type":"get_commands"}), Pending::Commands) {
            self.live.commands_loaded = true;
            self.live.commands_error = Some(error.clone());
            self.notice = format!(
                "PI slash-command discovery failed; you can still type commands manually. {error}"
            );
        }
    }

    pub(super) fn stop_live(&mut self) {
        self.cancel_attachment_send();
        if self.live.phase != Phase::Busy {
            return;
        }
        self.live.phase = Phase::Stopping;
        if let Err(error) = self.request_live(json!({"type":"clear_queue"}), Pending::ClearStop) {
            self.live_error(error);
        } else {
            self.notice = "Clearing PI's queue before aborting the active run…".into();
        }
    }
    fn can_clear_live_queue(&self) -> bool {
        self.live.connected()
            && self.live.committed
            && self.live.binding == Some(self.active)
            && matches!(self.live.phase, Phase::Ready | Phase::Busy)
            && !self.workspace_loading()
            && !self.workspace_closing()
            && !self.workspace_allow_close()
            && !self
                .live
                .pending
                .values()
                .any(|p| matches!(p, Pending::ClearQueue | Pending::ClearStop | Pending::Abort))
    }
    pub(super) fn clear_live_queue(&mut self) {
        if !self.can_clear_live_queue() {
            return;
        }
        self.queue_recovery = None;
        match self.request_live(json!({"type":"clear_queue"}), Pending::ClearQueue) {
            Ok(()) => {
                self.notice =
                    "Clearing all pending input; waiting for PI to return removed text…".into()
            }
            Err(error) => self.notice = error,
        }
    }
    fn restore_recovered(&mut self, index: usize) {
        if self.workspace_loading()
            || self.workspace_closing()
            || self.workspace_allow_close()
            || (self.live.connected() && !self.live.committed)
            || index >= self.sessions[self.active].recovered.len()
        {
            return;
        }
        let text = self.sessions[self.active].recovered.remove(index);
        let draft = &mut self.sessions[self.active].draft;
        if !draft.is_empty() {
            draft.push('\n');
        }
        draft.push_str(&text);
        self.notice = "Recovered text appended to the composer. Review the text and send mode, then send explicitly.".into();
        self.workspace_changed();
    }
    fn refresh_live(&mut self, kind: &'static str) {
        if let Err(error) = self.request_live(json!({"type":kind}), Pending::Refresh(kind)) {
            self.notice = error;
        }
    }
    fn live_error(&mut self, error: String) {
        self.cancel_attachment_send();
        self.workspace_changed();
        let index = self.live.binding.unwrap_or(self.active);
        self.sessions[index].last_run_error = true;
        self.sessions[index].unseen = true;
        for (_, pending) in self.live.pending.drain() {
            if let Pending::Prompt {
                text,
                wire_text,
                after_message,
                ..
            } = pending
                && !text.is_empty()
                && !self.sessions[index]
                    .messages
                    .get(after_message..)
                    .unwrap_or_default()
                    .iter()
                    .any(|message| {
                        message.user && (message.text == text || message.text == wire_text)
                    })
            {
                self.sessions[index].recovered.push(text);
            }
        }
        self.clear_tool_activity();
        self.live.phase = Phase::Error;
        self.live.error = error.clone();
        self.notice = error;
        self.running = None;
        if let Some(bridge) = &self.live.bridge {
            bridge.disconnect();
        }
    }
    pub(super) fn poll_live(&mut self, ctx: &egui::Context) {
        let events = self
            .live
            .bridge
            .as_mut()
            .map(Bridge::poll)
            .unwrap_or_default();
        for envelope in events {
            if envelope.generation != self.live.generation {
                continue;
            }
            match envelope.event {
                Event::Started { pid, executable } => {
                    self.live.pid = Some(pid);
                    self.live.executable = executable;
                    for kind in [
                        "get_state",
                        "get_messages",
                        "get_available_models",
                        "get_available_thinking_levels",
                        "get_session_stats",
                    ] {
                        if let Err(error) =
                            self.request_live(json!({"type":kind}), Pending::Bootstrap(kind))
                        {
                            self.live_error(error);
                            break;
                        }
                    }
                }
                Event::Record(record) => self.consume_live(record),
                Event::Diagnostic(text) => self.live.diagnostics = text,
                Event::RequestTimeout { id, command } => {
                    if command == "get_commands"
                        && matches!(self.live.pending.remove(&id), Some(Pending::Commands))
                    {
                        self.live.commands_loaded = true;
                        let error = "PI slash-command discovery timed out. You can still type commands manually.".to_owned();
                        self.live.commands_error = Some(error.clone());
                        self.notice = error;
                    }
                }
                Event::Fault(error) => self.live_error(error),
                Event::Exited { code, requested } => {
                    self.clear_tool_activity();
                    self.running = None;
                    self.live.pid = None;
                    if !requested && self.live.phase != Phase::Error {
                        self.live_error(format!(
                            "PI exited unexpectedly ({code:?}). The task was not replayed."
                        ));
                    } else if self.live.phase != Phase::Error {
                        self.live.phase = Phase::Offline;
                        self.notice =
                            "PI disconnected. Its session history remains in PI's session file."
                                .into();
                    }
                }
            }
        }
        let finished = self.live.bridge.as_ref().is_some_and(Bridge::finished);
        if finished {
            // Drain once more before removing the generation; a worker may have just queued Exited.
            let trailing = self
                .live
                .bridge
                .as_mut()
                .map(Bridge::poll)
                .unwrap_or_default();
            for envelope in trailing {
                match envelope.event {
                    Event::Record(value) => self.consume_live(value),
                    Event::Fault(error) => self.live_error(error),
                    Event::Diagnostic(text) => self.live.diagnostics = text,
                    _ => {}
                }
            }
            self.clear_tool_activity();
            self.live.bridge.take();
            self.live.pid = None;
            self.running = None;
            if self.live.phase != Phase::Error {
                self.live.phase = Phase::Offline;
            }
            if let Some(index) = self.live.next_session.take()
                && self.live.phase != Phase::Error
            {
                self.start_live_for(ctx, index);
            }
        }
        if self.live.connected() {
            ctx.request_repaint_after(Duration::from_millis(if self.live.phase == Phase::Busy {
                40
            } else {
                200
            }));
        }
    }
    fn consume_live(&mut self, record: Value) {
        // Bind every record to its process generation. Commit the visible selection
        // only after all target state/history/catalog requests have succeeded.
        let metadata = record["type"] == "response"
            || (record["type"] == "message_start" && record["message"]["role"] == "user")
            || (record["type"] == "extension_ui_request" && record["method"] == "set_editor_text");
        let committed = self.live.committed;
        let visible = self.active;
        self.active = self.live.binding.unwrap_or(visible);
        self.consume_bound_live(record);
        if !self.live.committed {
            self.active = visible;
        }
        if metadata {
            self.workspace_changed();
        }
        if !committed && self.live.committed {
            self.flush_workspace(false);
        }
    }
    fn consume_bound_live(&mut self, record: Value) {
        match record["type"].as_str().unwrap_or_default() {
            "response" => self.live_response(&record),
            "agent_start" => {
                self.live.run_revision = self.live.run_revision.wrapping_add(1);
                if !matches!(self.live.phase, Phase::Error | Phase::Disconnecting) {
                    self.live.phase = Phase::Busy;
                    self.sessions[self.active].last_run_error = false;
                    self.running.get_or_insert((self.active, Instant::now()));
                }
            }
            "agent_settled" => {
                self.live.run_revision = self.live.run_revision.wrapping_add(1);
                self.clear_tool_activity();
                self.running = None;
                if !matches!(self.live.phase, Phase::Disconnecting | Phase::Error) {
                    self.live.phase = Phase::Ready;
                } else {
                    return;
                }
                self.notice = if record["aborted"] == true {
                    "PI run stopped. Cleared queued messages are available in Run & queue.".into()
                } else {
                    "PI run settled. No automatic work remains; inspect the response for provider/tool errors.".into()
                };
                self.refresh_live("get_state");
                self.refresh_live("get_session_stats");
            }
            "queue_update" => {
                if let Some(queue) = crate::pi::queue_snapshot(&record) {
                    self.sessions[self.active].queue = queue;
                }
            }
            "message_start" => {
                let message = &record["message"];
                if matches!(message["role"].as_str(), Some("assistant" | "user")) {
                    self.live.blocks.clear();
                    let text = pi::content_text(&message["content"]);
                    let user = message["role"] == "user";
                    if user
                        && self.sessions[self.active].messages.is_empty()
                        && !self.sessions[self.active].title_locked
                    {
                        let original = self
                            .live
                            .attachment_recovery
                            .iter()
                            .find(|(wire, _)| wire == &text)
                            .map_or(text.as_str(), |(_, draft)| draft.as_str());
                        self.sessions[self.active].title = if original.trim().is_empty()
                            && pi::content_image_count(&message["content"]) > 0
                        {
                            "Image message".into()
                        } else {
                            original.chars().take(36).collect()
                        };
                        self.sessions[self.active].title_locked = true;
                    }
                    self.live.message_index = Some(self.sessions[self.active].messages.len());
                    let mut entry = Message::new(user, text);
                    entry.image_count = pi::content_image_count(&message["content"]);
                    self.sessions[self.active].messages.push(entry);
                }
            }
            "message_update" => {
                let event = &record["assistantMessageEvent"];
                let index = event["contentIndex"].as_u64().unwrap_or(0);
                match event["type"].as_str() {
                    Some("text_delta") => self
                        .live
                        .blocks
                        .entry(index)
                        .or_default()
                        .push_str(event["delta"].as_str().unwrap_or_default()),
                    Some("text_end") => {
                        self.live.blocks.insert(
                            index,
                            event["content"].as_str().unwrap_or_default().to_owned(),
                        );
                    }
                    _ => return,
                }
                if let Some(index) = self.live.message_index {
                    self.sessions[self.active].messages[index].text = self
                        .live
                        .blocks
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n");
                }
            }
            "message_end" => {
                let message = &record["message"];
                if message["role"] == "assistant" {
                    self.sessions[self.active].unseen = true;
                    self.sessions[self.active].last_run_error |= message["stopReason"] == "error"
                        || message["errorMessage"].as_str().is_some();
                }
                if matches!(message["role"].as_str(), Some("assistant" | "user")) {
                    let mut text = pi::content_text(&message["content"]);
                    if let Some(error) = message["errorMessage"].as_str() {
                        text.push_str(&format!("\nPI error: {error}"));
                        self.notice = format!("PI reported: {error}");
                    }
                    if let Some(index) = self.live.message_index.take() {
                        self.sessions[self.active].messages[index].text = text;
                        self.sessions[self.active].messages[index].image_count =
                            pi::content_image_count(&message["content"]);
                    } else {
                        let mut entry = Message::new(message["role"] == "user", text);
                        entry.image_count = pi::content_image_count(&message["content"]);
                        self.sessions[self.active].messages.push(entry);
                    }
                }
            }
            "tool_execution_start" | "tool_execution_update" | "tool_execution_end" => {
                self.consume_tool(&record)
            }
            "extension_ui_request" => match record["method"].as_str() {
                Some("select" | "confirm" | "input" | "editor") => {
                    self.live.dialog_text =
                        record["prefill"].as_str().unwrap_or_default().to_owned();
                    self.live.dialog = Some(record);
                }
                Some("notify") => {
                    self.notice = record["message"].as_str().unwrap_or_default().to_owned()
                }
                Some("set_editor_text") => {
                    let returned = record["text"].as_str().unwrap_or_default();
                    let text = self
                        .live
                        .attachment_recovery
                        .iter()
                        .find(|(wire, _)| wire == returned)
                        .map_or(returned, |(_, draft)| draft.as_str());
                    if self.sessions[self.active].draft.is_empty() {
                        self.sessions[self.active].draft = text.into();
                    } else {
                        self.sessions[self.active].recovered.push(text.into());
                    }
                }
                _ => {}
            },
            "auto_retry_start" => {
                self.notice = format!(
                    "PI retry {}: {}",
                    record["attempt"],
                    record["errorMessage"].as_str().unwrap_or_default()
                )
            }
            "compaction_start" => {
                self.live.compacting = true;
                self.live.invalidate_usage();
                self.notice = "PI is compacting context…".into();
            }
            "compaction_end" => {
                self.live.compacting = false;
                self.live.invalidate_usage();
                if !matches!(
                    self.live.phase,
                    Phase::Error | Phase::Disconnecting | Phase::Offline
                ) {
                    self.refresh_live("get_session_stats");
                }
            }
            "extension_error" => {
                self.notice = format!(
                    "PI extension error: {}",
                    record["error"].as_str().unwrap_or_default()
                )
            }
            _ => {}
        }
    }
    fn clear_tool_activity(&mut self) {
        let index = self.live.binding.unwrap_or(self.active);
        for tool in &mut self.sessions[index].tools {
            tool.active = false;
        }
    }
    fn consume_tool(&mut self, record: &Value) {
        let Some(id) = record["toolCallId"].as_str().filter(|id| !id.is_empty()) else {
            return;
        };
        let tools = &mut self.sessions[self.active].tools;
        let index = tools
            .iter()
            .position(|tool| tool.id == id)
            .unwrap_or_else(|| {
                tools.push(ToolRun {
                    id: id.into(),
                    ..ToolRun::default()
                });
                tools.len() - 1
            });
        let tool = &mut tools[index];
        if tool.finished && record["type"] != "tool_execution_end" {
            return;
        }
        tool.name = record["toolName"].as_str().unwrap_or(&tool.name).to_owned();
        tool.set_input(&record["args"]);
        if record["type"] == "tool_execution_end" {
            tool.set_result(&record["result"], true);
            tool.error = record["isError"] == true;
            tool.duration_ms = record["durationMs"].as_u64();
        } else {
            tool.active = true;
            tool.set_result(&record["partialResult"], false);
        }
        if tool.error {
            self.sessions[self.active].last_run_error = true;
            self.sessions[self.active].unseen = true;
        }
    }
    fn load_live_data(&mut self, kind: &str, data: &Value) {
        match kind {
            "get_state" => {
                self.live.model = if let (Some(provider), Some(id)) = (
                    data["model"]["provider"].as_str(),
                    data["model"]["id"].as_str(),
                ) {
                    format!("{provider}/{id}")
                } else {
                    "No model selected".into()
                };
                self.live.thinking = data["thinkingLevel"].as_str().unwrap_or("off").into();
                self.sessions[self.active].live_model = Some(self.live.model.clone());
                self.sessions[self.active].live_thinking = self.live.thinking.clone();
                if let Some(file) = data["sessionFile"].as_str()
                    && data["messageCount"].as_u64().is_some_and(|count| count > 0)
                {
                    self.sessions[self.active].pi_file = Some(file.into());
                }
                if data["isStreaming"] == true && self.live.phase != Phase::Stopping {
                    self.running = Some((self.active, Instant::now()));
                    self.live.phase = Phase::Busy;
                }
            }
            "get_available_models" => {
                self.live.models = data["models"].as_array().cloned().unwrap_or_default()
            }
            "get_available_thinking_levels" => {
                self.live.levels = data["levels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            }
            "get_messages" => {
                self.sessions[self.active].last_run_error = data["messages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .rev()
                    .take_while(|message| message["role"] != "user")
                    .any(|message| {
                        message["stopReason"] == "error"
                            || message["isError"] == true
                            || message["errorMessage"].as_str().is_some()
                    });
                let messages = data["messages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|message| {
                        if !matches!(message["role"].as_str(), Some("user" | "assistant")) {
                            return None;
                        }
                        let mut text = pi::content_text(&message["content"]);
                        if let Some(error) = message["errorMessage"].as_str() {
                            text.push_str(&format!("\nPI error: {error}"));
                        }
                        let mut entry = Message::new(message["role"] == "user", text);
                        entry.image_count = pi::content_image_count(&message["content"]);
                        Some(entry)
                    })
                    .collect();
                self.sessions[self.active].replace_messages(messages);
                let mut tools = Vec::new();
                for message in data["messages"].as_array().into_iter().flatten() {
                    if message["role"] == "assistant" {
                        for block in message["content"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter(|v| v["type"] == "toolCall")
                        {
                            let Some(id) = block["id"].as_str().filter(|id| !id.is_empty()) else {
                                continue;
                            };
                            let mut tool = ToolRun {
                                id: id.into(),
                                name: block["name"].as_str().unwrap_or_default().into(),
                                ..ToolRun::default()
                            };
                            tool.set_input(&block["arguments"]);
                            tools.push(tool);
                        }
                    } else if message["role"] == "toolResult" {
                        let Some(id) = message["toolCallId"].as_str().filter(|id| !id.is_empty())
                        else {
                            continue;
                        };
                        let index =
                            tools
                                .iter()
                                .position(|tool| tool.id == id)
                                .unwrap_or_else(|| {
                                    tools.push(ToolRun {
                                        id: id.into(),
                                        name: message["toolName"]
                                            .as_str()
                                            .unwrap_or_default()
                                            .into(),
                                        ..ToolRun::default()
                                    });
                                    tools.len() - 1
                                });
                        let tool = &mut tools[index];
                        tool.set_result(message, true);
                        tool.error = message["isError"] == true;
                        tool.duration_ms = message["durationMs"].as_u64();
                    }
                }
                self.sessions[self.active].tools = tools;
                self.live.message_index = None;
            }
            "get_session_stats" => {
                self.live.stats = super::context_meter::UsageStats::parse(data);
                if self.live.compacting
                    && let Some(stats) = &mut self.live.stats
                {
                    stats.clear_estimate();
                }
            }
            _ => {}
        }
    }
    fn recover_queue(&mut self, data: &Value) {
        for key in ["steering", "followUp"] {
            for text in data[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                let recovered = self
                    .live
                    .attachment_recovery
                    .iter()
                    .find(|(wire, _)| wire == text)
                    .map_or(text, |(_, draft)| draft.as_str());
                self.sessions[self.active].recovered.push(recovered.into());
            }
        }
        // Only queue_update owns the current snapshot. A newer item may have arrived
        // after the clear event but before this response; never erase it on ACK.
    }
    fn live_response(&mut self, record: &Value) {
        let id = record["id"].as_str().unwrap_or_default();
        let Some(pending) = self.live.pending.remove(id) else {
            return;
        };
        let outdated_usage = matches!(&pending, Pending::Usage { revision, .. } if *revision != self.live.usage_revision);
        if record["success"] != true && !outdated_usage {
            let error = record["error"]
                .as_str()
                .unwrap_or("PI command failed.")
                .to_owned();
            if let Pending::Prompt {
                text, during_run, ..
            } = pending
            {
                if !text.is_empty() {
                    self.sessions[self.active].recovered.push(text);
                }
                self.refresh_live("get_state");
                if !during_run {
                    self.running = None;
                    self.live.phase = Phase::Ready;
                }
                self.notice = error;
            } else if matches!(pending, Pending::Commands) {
                self.live.commands_loaded = true;
                self.live.commands_error = Some(error.clone());
                self.notice = format!(
                    "PI slash-command discovery failed; you can still type commands manually. {error}"
                );
            } else if matches!(
                pending,
                Pending::SetModel | Pending::SetThinking | Pending::ClearQueue
            ) {
                self.notice = error;
            } else {
                self.live_error(error);
            }
            return;
        }
        let data = &record["data"];
        match pending {
            Pending::Bootstrap(kind) | Pending::Refresh(kind) => self.load_live_data(kind, data),
            Pending::Usage { revision, .. } => {
                if revision == self.live.usage_revision {
                    self.load_live_data("get_session_stats", data);
                }
            }
            Pending::Prompt { image_ids, .. } => {
                let session_id = self.sessions[self.active].id.clone();
                self.remove_composer_images(&session_id, &image_ids);
                self.notice = format!(
                    "PI prompt disposition: {}",
                    data["disposition"].as_str().unwrap_or("accepted")
                );
                if data["disposition"] == "handled" {
                    self.running = None;
                    self.live.phase = Phase::Ready;
                    self.refresh_live("get_state");
                    self.retry_live_commands();
                }
            }
            Pending::ClearStop => {
                self.recover_queue(data);
                if let Err(error) = self.request_live(json!({"type":"abort"}), Pending::Abort) {
                    self.live_error(error);
                }
            }
            Pending::ClearQueue => {
                self.recover_queue(data);
                self.notice =
                    "PI returned cleared input. Restore it manually from Run & queue; newer input may remain queued.".into();
            }
            Pending::Abort => {
                // Acknowledgement is not completion; agent_settled owns that transition.
                self.refresh_live("get_state");
                self.refresh_live("get_session_stats");
            }
            Pending::SetModel => {
                self.live.invalidate_usage();
                self.live.stats = None;
                self.refresh_live("get_state");
                self.refresh_live("get_available_thinking_levels");
                self.refresh_live("get_session_stats");
            }
            Pending::SetThinking => self.refresh_live("get_state"),
            Pending::Commands => match pi::commands::parse_catalog(data) {
                Ok(commands) => {
                    self.live.commands = commands;
                    self.live.commands_error = None;
                    self.live.commands_loaded = true;
                }
                Err(error) => {
                    self.live.commands_error = Some(error.into());
                    self.live.commands_loaded = true;
                    self.notice = format!("{error} You can still type PI commands manually.");
                }
            },
        }
        if !self.live.committed
            && self.live.phase != Phase::Error
            && !self.live.pending.values().any(|p| {
                matches!(
                    p,
                    Pending::Bootstrap(_)
                        | Pending::Usage {
                            bootstrap: true,
                            ..
                        }
                )
            })
        {
            self.live.committed = true;
            self.palette.remember(&self.sessions[self.active].id);
            self.projects[self.sessions[self.active].project].last_session = self.active;
            if self.live.phase == Phase::Starting {
                self.live.phase = Phase::Ready;
            }
            self.notice = format!(
                "PI connected · {} · {} models available. Ready for a real task.",
                self.live.model,
                self.live.models.len()
            );
            if !self.live.read_only && !self.live.commands_requested {
                self.live.commands_requested = true;
                if let Err(error) =
                    self.request_live(json!({"type":"get_commands"}), Pending::Commands)
                {
                    self.live.commands_loaded = true;
                    self.live.commands_error = Some(error.clone());
                    self.notice = format!(
                        "PI slash-command discovery failed; you can still type commands manually. {error}"
                    );
                }
            }
        }
    }
    pub(super) fn choose_live_model(&mut self, provider: &str, model_id: &str) {
        if !self.live.ready()
            || self.live.model == format!("{provider}/{model_id}")
            || !self
                .live
                .models
                .iter()
                .any(|model| model["provider"] == provider && model["id"] == model_id)
        {
            return;
        }
        match self.request_live(
            json!({"type":"set_model", "provider":provider, "modelId":model_id}),
            Pending::SetModel,
        ) {
            Ok(()) => self.notice = "Changing PI model…".into(),
            Err(error) => self.notice = error,
        }
    }
    pub(super) fn choose_live_thinking(&mut self, level: &str) {
        if !self.live.ready()
            || self.live.thinking == level
            || !self.live.levels.iter().any(|value| value == level)
        {
            return;
        }
        match self.request_live(
            json!({"type":"set_thinking_level", "level":level}),
            Pending::SetThinking,
        ) {
            Ok(()) => self.notice = "Changing PI thinking level…".into(),
            Err(error) => self.notice = error,
        }
    }
    pub(super) fn live_setup(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(self.live.label());
            if !self.live.connected() {
                if ui.add(theme::primary("Connect PI")).clicked() {
                    self.connect_live(ui.ctx());
                }
            } else if ui
                .add_enabled(self.live.ready(), egui::Button::new("Disconnect"))
                .clicked()
            {
                self.disconnect_live();
            }
        });
        ui.label(if self.live.read_only {
            "Read-only tools: read, grep, find, ls. Extensions, MCP and context files disabled."
        } else {
            "Uses installed PI configuration. GUI profile templates are not applied."
        });
        ui.add_space(8.0);
        if ui.button("Choose model & thinking").clicked() {
            self.setup_expanded = false;
            self.model_picker.request_open = true;
        }
        if ui.button("Runtime settings").clicked() {
            self.open_settings(SettingsTab::Connection);
        }
        if !self.live.error.is_empty() {
            ui.colored_label(theme::foreground(theme::AMBER, self.dark), &self.live.error);
        }
    }
    pub(super) fn live_connection_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.live.connected() {
            ui.label(
                RichText::new("Disconnect PI to change launch options.")
                    .small()
                    .color(theme::muted(self.dark)),
            );
            ui.add_space(8.0);
        }
        ui.add_enabled_ui(!self.live.connected(), |ui| {
            ui.strong("PI executable");
            ui.add(egui::TextEdit::singleline(&mut self.pi_path).desired_width(f32::INFINITY));
            ui.label(RichText::new("Use auto to find PI on PATH, or enter an absolute pi.exe, pi.cmd or PI CLI JavaScript path.").small().color(theme::muted(self.dark)));
            ui.add_space(16.0);
            ui.separator();
            ui.strong("Tools & project resources");
            ui.checkbox(&mut self.live.read_only, "Read-only test connection");
            ui.label(RichText::new("Allows read, grep, find and ls. Disables extensions, MCP, skills, templates and context files. Tool selection is not an OS sandbox.").small().color(theme::muted(self.dark)));
            ui.add_space(8.0);
            ui.checkbox(&mut self.live.skip_project, "Skip untrusted project resources")
                .on_hover_text("Starts PI with --no-approve.");
            if !self.live.read_only {
                ui.label(RichText::new("Installed PI tools and resources use your Windows account permissions. GUI templates are not applied.").small().color(theme::muted(self.dark)));
            }
        });
        ui.add_space(16.0);
        ui.separator();
        ui.strong("Connection status");
        ui.horizontal_wrapped(|ui| {
            if !self.live.connected() {
                if ui.button("Connect PI").clicked() {
                    self.connect_live(ctx);
                    self.settings = false;
                }
            } else if ui.button("Disconnect PI").clicked() {
                self.disconnect_live();
            }
            ui.label(self.live.label());
        });
        if !self.live.executable.is_empty() {
            ui.label(RichText::new(&self.live.executable).small());
        }
        if !self.live.error.is_empty() {
            ui.colored_label(theme::foreground(theme::AMBER, self.dark), &self.live.error);
        }
        if !self.live.diagnostics.is_empty() {
            egui::CollapsingHeader::new("PI stderr diagnostics (last 16 KiB)").show(ui, |ui| {
                ui.add(
                    egui::Label::new(&self.live.diagnostics)
                        .selectable(true)
                        .wrap(),
                );
            });
        }
    }
    pub(super) fn live_provider_catalog(&self, ui: &mut egui::Ui) {
        ui.heading("Model providers");
        ui.label("Available models reported by PI. Configure providers and authentication in PI; this list is read-only.");
        ui.label(RichText::new("Choose the model for the current session beside Send. API keys are never read or stored by this app.").small().color(theme::muted(self.dark)));
        ui.add_space(16.0);
        if self.live.models.is_empty() {
            ui.label("Connect PI to load its configured model catalog.");
        }
        let mut providers = std::collections::BTreeMap::<&str, Vec<&str>>::new();
        for model in &self.live.models {
            providers
                .entry(model["provider"].as_str().unwrap_or("Unknown provider"))
                .or_default()
                .push(model["id"].as_str().unwrap_or_default());
        }
        for (provider, models) in providers {
            egui::CollapsingHeader::new(format!("{provider} ({})", models.len()))
                .id_salt(("live-provider-catalog", provider))
                .default_open(true)
                .show(ui, |ui| {
                    for model in models {
                        ui.add(egui::Label::new(model).selectable(true).wrap());
                    }
                });
        }
    }
    pub(super) fn live_applied_window(&mut self, ctx: &egui::Context) {
        let mut open = self.applied_config;
        egui::Window::new("Session setup details").open(&mut open).default_width(650.0).show(ctx, |ui| {
            ui.strong("Live PI session"); ui.label(self.live.label());
            ui.label(format!("Working folder: {}", self.sessions[self.active].folder));
            ui.label(format!("Model: {}", self.sessions[self.active].live_model.as_deref().unwrap_or("Not connected yet")));
            ui.label(format!("Thinking: {}", self.sessions[self.active].live_thinking));
            ui.label(format!("PI session file: {}", self.sessions[self.active].pi_file.as_deref().unwrap_or("Assigned by PI when the first task is saved")));
            ui.separator();
            ui.label(if self.live.read_only { "Connection mode: read-only test. Tools: read, grep, find, ls. Extensions, MCP, skills, prompt templates and context files are disabled." } else { "Connection mode: installed PI configuration. Tools/resources come from PI's own configuration." });
            ui.label("GUI reusable profiles are not applied in this alpha. No OS isolation is implied. GUI saves navigation, drafts and PI file references locally; PI owns and saves the conversation file.");
        });
        self.applied_config = open;
    }
    pub(super) fn live_run_details(&mut self, ui: &mut egui::Ui) {
        ui.strong("Run status");
        ui.label(self.live.label());
        if let Some(pid) = self.live.pid {
            ui.label(format!("Owned PI process: {pid}"));
        }
        ui.separator();
        ui.strong("Context & usage");
        self.context_usage_details(ui);
        ui.separator();
        ui.strong("PI pending queue");
        ui.label(RichText::new("PI reports queue snapshots without item IDs. Editing, deleting or moving one pending item is unavailable.").small());
        for item in &self.sessions[self.active].queue {
            ui.strong(item.lane.label());
            ui.add(egui::Label::new(&item.text).selectable(true).wrap());
        }
        if self.sessions[self.active].queue.is_empty() {
            ui.label("Queue is empty.");
        }
        let session_id = self.sessions[self.active].id.clone();
        if self
            .queue_recovery
            .as_ref()
            .is_some_and(|id| id != &session_id)
            || self.sessions[self.active].queue.is_empty()
        {
            self.queue_recovery = None;
        }
        if !self.sessions[self.active].queue.is_empty() {
            let enabled = self.can_clear_live_queue();
            if self.queue_recovery.as_ref() == Some(&session_id) {
                ui.label("Clear all queued input? This affects both lanes, keeps the active run going and recovers only text PI actually returns. Input already delivered cannot be recalled.");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(enabled, egui::Button::new("Clear all & recover"))
                        .clicked()
                    {
                        self.clear_live_queue();
                    }
                    if ui.button("Cancel").clicked() {
                        self.queue_recovery = None;
                    }
                });
            } else if ui
                .add_enabled(enabled, egui::Button::new("Clear all & recover…"))
                .clicked()
            {
                self.queue_recovery = Some(session_id);
            }
        }
        if !self.sessions[self.active].recovered.is_empty() {
            ui.separator();
            ui.strong("Recovered input");
            ui.label(RichText::new("Returned by clear_queue or rejected by PI. Restore appends to the current draft. Edit there, choose a send mode and send explicitly; nothing is replayed automatically.").small());
            let mut restore = None;
            for (index, text) in self.sessions[self.active].recovered.iter().enumerate() {
                ui.add(egui::Label::new(text).selectable(true).wrap());
                if ui.small_button("Restore to composer").clicked() {
                    restore = Some(index);
                }
            }
            if let Some(index) = restore {
                self.restore_recovered(index);
            }
        }
        if !self.live.error.is_empty() {
            ui.separator();
            ui.label(&self.live.error);
        }
    }
    pub(super) fn live_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.live.dialog.clone() else {
            return;
        };
        let mut reply = None;
        egui::Window::new("PI extension request")
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.heading(dialog["title"].as_str().unwrap_or("PI request"));
                if let Some(message) = dialog["message"].as_str() {
                    ui.label(message);
                }
                match dialog["method"].as_str() {
                    Some("select") => {
                        for option in dialog["options"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                        {
                            if ui.button(option).clicked() {
                                reply = Some(json!({"value":option}));
                            }
                        }
                    }
                    Some("confirm") => {
                        ui.horizontal(|ui| {
                            if ui.button("Confirm").clicked() {
                                reply = Some(json!({"confirmed":true}));
                            }
                            if ui.button("Decline").clicked() {
                                reply = Some(json!({"confirmed":false}));
                            }
                        });
                    }
                    _ => {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.live.dialog_text)
                                .desired_width(400.0),
                        );
                        if ui.button("Submit").clicked() {
                            reply = Some(json!({"value":self.live.dialog_text}));
                        }
                    }
                }
                if ui.button("Cancel request").clicked() {
                    reply = Some(json!({"cancelled":true}));
                }
            });
        if let Some(mut value) = reply {
            value["type"] = json!("extension_ui_response");
            value["id"] = dialog["id"].clone();
            if let Some(bridge) = &mut self.live.bridge
                && let Err(error) = bridge.reply(value)
            {
                self.notice = error;
            }
            self.live.dialog = None;
        }
    }
}

#[cfg(test)]
#[path = "live/autocomplete_tests.rs"]
mod autocomplete_tests;
#[cfg(test)]
#[path = "live/image_tests.rs"]
mod image_tests;

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn fake_app(case: &str) -> HarnessApp {
        let ctx = egui::Context::default();
        let mut app = HarnessApp::live(&ctx);
        app.pi_path = format!("{}/tests/fixtures/fake-pi.mjs", env!("CARGO_MANIFEST_DIR"));
        app.live.generation = 1;
        app.live.binding = Some(0);
        app.live.phase = Phase::Starting;
        let launch = crate::pi::tests::fake_launch(case);
        app.live.bridge = Some(Bridge::start(1, move || Ok(launch), ctx));
        pump(&mut app, |app| app.live.ready());
        app
    }
    pub(super) fn pump(app: &mut HarnessApp, predicate: impl Fn(&HarnessApp) -> bool) {
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            app.poll_live(&ctx);
            assert_ne!(app.live.phase, Phase::Error, "{}", app.live.error);
            if predicate(app) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "Timed out: {:?} / {}",
                app.live.phase,
                app.notice
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn model_and_thinking_changes_wait_for_pi_and_refresh_capabilities() {
        let mut app = fake_app("models");
        app.sessions[0].draft = "Keep this draft".into();
        app.choose_live_model("fixture", "reasoning/variant");
        assert_eq!(
            app.live.model, "fixture/offline",
            "No optimistic commit before PI refresh"
        );
        assert!(!app.live.ready());
        app.choose_live_thinking("high");
        assert_eq!(
            app.live.pending.len(),
            1,
            "Do not race thinking against a pending model change"
        );
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.live.model, "fixture/reasoning/variant");
        assert_eq!(app.live.levels, ["off", "medium", "high"]);
        app.choose_live_thinking("high");
        assert_eq!(app.live.thinking, "off");
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.live.thinking, "high");
        app.choose_live_model("fixture", "rejected");
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.live.model, "fixture/reasoning/variant");
        assert_eq!(app.live.thinking, "high");
        assert!(app.notice.contains("Fixture rejected model change"));
        assert_eq!(app.sessions[0].draft, "Keep this draft");
        assert!(app.sessions[0].messages.is_empty());
    }
    #[test]
    fn model_changes_reject_busy_or_unadvertised_choices() {
        let mut app = fake_app("models");
        app.live.phase = Phase::Busy;
        app.choose_live_model("fixture", "reasoning/variant");
        app.choose_live_thinking("off");
        assert!(app.live.pending.is_empty());
        app.live.phase = Phase::Ready;
        app.choose_live_model("unknown", "not-in-catalog");
        app.choose_live_thinking("not-supported");
        assert!(app.live.pending.is_empty());
        assert_eq!(app.live.model, "fixture/offline");
    }
    #[test]
    fn fake_process_drives_real_reducer_and_fast_completion() {
        let mut app = fake_app("normal");
        app.sessions[0].draft = "Đọc thử Cargo".into();
        app.submit_live();
        pump(&mut app, |app| {
            app.live.ready() && app.sessions[0].messages.len() == 2
        });
        assert_eq!(app.sessions[0].messages[1].text, "Xin chào 😀 thật.");
        assert_eq!(app.sessions[0].tools.len(), 1);
        assert!(app.sessions[0].tools[0].finished && !app.sessions[0].tools[0].error);
        assert!(app.running.is_none());
    }
    #[test]
    fn tool_fixture_preserves_live_and_resumed_summaries_results_and_source_order() {
        let mut app = fake_app("tools");
        assert_eq!(app.sessions[0].tools.len(), 5);
        let tools = &app.sessions[0].tools;
        assert_eq!(tools[0].target, "D:/dự án/ghi chú 😀.txt");
        assert_eq!(tools[0].output, "Saved result 😀\r\n  exact\n");
        assert_eq!(tools[0].duration_ms, Some(0));
        assert!(tools[1].error && tools[1].duration_ms.is_none());
        assert!(!tools[2].finished && !tools[2].active);
        assert!(tools[3].non_text_output && tools[3].output.is_empty());
        assert_eq!(tools[4].output, "Saved orphan result");
        app.sessions[0].draft = "Synthetic tool fixture; never execute commands".into();
        app.submit_live();
        pump(&mut app, |app| {
            app.live.ready() && app.sessions[0].tools.len() == 8
        });
        let tools = &app.sessions[0].tools;
        assert_eq!(tools[5].id, "live-1-read");
        assert_eq!(tools[6].id, "live-1-bash");
        assert_eq!(tools[5].output, "Final result 😀\r\n  exact\n");
        assert_eq!(tools[5].duration_ms, Some(42));
        assert!(tools[6].error && tools[6].duration_ms.is_none());
        assert!(!tools[7].finished && !tools[7].active);
        assert!(tools.iter().all(|tool| !tool.active));
        let expected: Vec<_> = tools
            .iter()
            .map(|tool| {
                (
                    tool.id.clone(),
                    tool.target.clone(),
                    tool.input.clone(),
                    tool.output.clone(),
                    tool.finished,
                    tool.error,
                    tool.duration_ms,
                    tool.non_text_output,
                )
            })
            .collect();
        app.refresh_live("get_messages");
        pump(&mut app, |app| app.live.ready());
        let restored: Vec<_> = app.sessions[0]
            .tools
            .iter()
            .map(|tool| {
                (
                    tool.id.clone(),
                    tool.target.clone(),
                    tool.input.clone(),
                    tool.output.clone(),
                    tool.finished,
                    tool.error,
                    tool.duration_ms,
                    tool.non_text_output,
                )
            })
            .collect();
        assert_eq!(expected, restored);
        assert!(app.sessions[0].tools.iter().all(|tool| !tool.active));
    }
    #[test]
    fn session_status_follows_bound_lifecycle_and_unseen_clears_only_after_foreground_latest_view()
    {
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        let mut app = HarnessApp::live(&ctx);
        app.new_session();
        app.active = 0;
        app.live.binding = Some(1);
        app.live.committed = false;
        app.consume_live(json!({"type":"agent_start"}));
        app.consume_live(json!({"type":"message_end","message":{"role":"assistant","content":"New result","stopReason":"error","errorMessage":"Synthetic failure"}}));
        assert_eq!(app.active, 0);
        assert!(app.sessions[1].unseen && app.sessions[1].last_run_error);
        assert!(!app.sessions[0].unseen && !app.sessions[0].last_run_error);
        app.active = 1;
        let draw = |app: &mut HarnessApp, focused| {
            let _ = ctx.run(
                egui::RawInput {
                    focused,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(860.0, 620.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.conversation(ui));
                },
            );
        };
        draw(&mut app, false);
        assert!(app.sessions[1].unseen);
        app.setup_expanded = true;
        draw(&mut app, true);
        assert!(app.sessions[1].unseen);
        app.setup_expanded = false;
        draw(&mut app, true);
        assert!(!app.sessions[1].unseen);
        assert!(app.sessions[1].last_run_error);
        app.consume_live(json!({"type":"agent_start"}));
        assert!(!app.sessions[1].last_run_error);
        app.load_live_data("get_messages",&json!({"messages":[{"role":"user","content":"New task"},{"role":"toolResult","isError":true}]}));
        assert!(app.sessions[1].last_run_error);
    }

    #[test]
    fn tool_lifecycle_keeps_partial_and_final_data_distinct_and_clears_activity_at_run_boundaries()
    {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.consume_live(json!({"type":"agent_start"}));
        app.consume_live(json!({"type":"tool_execution_start","toolCallId":"call","toolName":"bash","args":{"command":"printf 'tiếng Việt'\nnext"}}));
        assert!(app.sessions[0].tools[0].active);
        app.consume_live(json!({"type":"tool_execution_update","toolCallId":"call","partialResult":{"content":[{"type":"text","text":"partial 😀"}]}}));
        assert_eq!(app.sessions[0].tools[0].output, "partial 😀");
        app.consume_live(json!({"type":"tool_execution_end","toolCallId":"call","isError":true}));
        let tool = &app.sessions[0].tools[0];
        assert!(tool.finished && tool.error && tool.result_missing && !tool.active);
        assert!(tool.duration_ms.is_none());
        assert_eq!(tool.target, "printf 'tiếng Việt' next");
        assert_eq!(tool.output, "partial 😀");
        app.consume_live(json!({"type":"tool_execution_update","toolCallId":"call","partialResult":{"content":[{"type":"text","text":"late update must not replace final"}]}}));
        assert_eq!(app.sessions[0].tools[0].output, "partial 😀");
        app.consume_live(
            json!({"type":"tool_execution_start","toolCallId":"unfinished","toolName":"read"}),
        );
        app.consume_live(json!({"type":"agent_settled","aborted":true}));
        app.consume_live(json!({"type":"agent_start"}));
        assert!(!app.sessions[0].tools[1].active);
        app.consume_live(
            json!({"type":"tool_execution_start","toolCallId":"fault","toolName":"read"}),
        );
        app.live_error("Synthetic disconnection".into());
        assert!(app.sessions[0].tools.iter().all(|tool| !tool.active));
        let count = app.sessions[0].tools.len();
        app.consume_live(json!({"type":"tool_execution_start","toolName":"missing-id"}));
        assert_eq!(app.sessions[0].tools.len(), count);
    }
    #[test]
    fn long_history_burst_keeps_composer_input_and_all_authoritative_lifecycle_events() {
        let mut app = fake_app("long-history");
        assert_eq!(app.sessions[0].messages.len(), 10_000);
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.0);
        let draw = |app: &mut HarnessApp, text: &str| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(960.0, 680.0),
                    )),
                    events: if text.is_empty() {
                        vec![]
                    } else {
                        vec![egui::Event::Text(text.into())]
                    },
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.allocate_ui(Vec2::new(ui.available_width(), 350.0), |ui| {
                            app.conversation(ui)
                        });
                        let id = ui.make_persistent_id(("message-draft", app.active));
                        ui.memory_mut(|memory| memory.request_focus(id));
                        app.composer(ui);
                    });
                },
            );
        };
        draw(&mut app, "");
        app.sessions[0].draft = "Synthetic burst prompt".into();
        app.submit_live();
        draw(&mut app, "INPUT WHILE BURST");
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut input_events = 0;
        loop {
            app.poll_live(&ctx);
            assert_ne!(app.live.phase, Phase::Error, "{}", app.live.error);
            draw(&mut app, ".");
            input_events += 1;
            if app.live.ready() && app.sessions[0].messages.len() == 10_002 {
                break;
            }
            assert!(Instant::now() < deadline, "offline burst did not settle");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            app.sessions[0].draft,
            format!("INPUT WHILE BURST{}", ".".repeat(input_events))
        );
        assert_eq!(app.sessions[0].tools.len(), 64);
        assert!(
            app.sessions[0]
                .tools
                .iter()
                .all(|tool| tool.finished && !tool.error && tool.output.len() > 1000)
        );
        let answer = &app.sessions[0].messages[10_001].text;
        assert_eq!(answer.matches("Delta ").count(), 512);
        assert!(answer.ends_with("AUTHORITATIVE BURST END"));
        assert!(app.live.pending.is_empty());
        assert!(app.running.is_none());
        assert!(app.transcripts.contains_key(&app.sessions[0].id));
    }
    #[test]
    fn clear_all_recovers_exact_duplicates_without_stopping_or_replaying_and_keeps_new_draft() {
        let mut app = fake_app("hold");
        app.sessions[0].draft = "Hold the run".into();
        app.submit_live();
        pump(&mut app, |a| {
            a.live.phase == Phase::Busy && a.live.pending.is_empty()
        });
        for (mode, text) in [
            (SendMode::Steer, "same 😀"),
            (SendMode::Steer, "same 😀"),
            (SendMode::FollowUp, "Later\r\n  exact\n"),
        ] {
            let count = app.sessions[0].queue.len();
            app.mode = mode;
            app.sessions[0].draft = text.into();
            app.submit_live();
            pump(&mut app, |a| {
                a.sessions[0].queue.len() == count + 1 && a.live.pending.is_empty()
            });
        }
        assert_eq!(
            app.sessions[0].queue[0].lane,
            crate::pi::QueueLane::Steering
        );
        assert_eq!(
            app.sessions[0].queue[2].lane,
            crate::pi::QueueLane::FollowUp
        );
        app.sessions[0].draft = "Newer draft 😀".into();
        let messages = app.sessions[0].messages.len();
        let generation = app.live.generation;
        app.clear_live_queue();
        app.clear_live_queue();
        assert_eq!(
            app.live
                .pending
                .values()
                .filter(|p| matches!(p, Pending::ClearQueue))
                .count(),
            1
        );
        pump(&mut app, |a| {
            a.live.pending.is_empty() && a.sessions[0].queue.is_empty()
        });
        assert_eq!(app.live.phase, Phase::Busy);
        assert!(app.running.is_some());
        assert_eq!(
            app.sessions[0].recovered,
            ["same 😀", "same 😀", "Later\r\n  exact"]
        );
        assert_eq!(app.sessions[0].draft, "Newer draft 😀");
        app.mode = SendMode::Steer;
        app.restore_recovered(2);
        app.restore_recovered(99);
        assert_eq!(app.sessions[0].draft, "Newer draft 😀\nLater\r\n  exact");
        assert_eq!(app.sessions[0].recovered, ["same 😀", "same 😀"]);
        assert_eq!(app.sessions[0].messages.len(), messages);
        assert!(app.sessions[0].queue.is_empty() && app.live.pending.is_empty());
        assert_eq!(app.live.generation, generation);
        assert!(app.mode == SendMode::Steer);
        app.stop_live();
        pump(&mut app, |a| a.live.ready());
        assert_eq!(app.sessions[0].recovered, ["same 😀", "same 😀"]);
    }

    #[test]
    fn failed_clear_preserves_pending_text_and_draft_and_stop_does_not_abort_after_rejection() {
        for stop in [false, true] {
            let ctx = egui::Context::default();
            let mut app = HarnessApp::live(&ctx);
            app.live.binding = Some(0);
            app.live.committed = true;
            app.live.phase = if stop { Phase::Stopping } else { Phase::Busy };
            app.sessions[0].queue = vec![crate::pi::QueuedInput::from("Still pending 😀")];
            app.sessions[0].recovered = vec!["Older recovered text".into()];
            app.sessions[0].draft = "Keep newer draft".into();
            app.live.pending.insert(
                "clear-error".into(),
                if stop {
                    Pending::ClearStop
                } else {
                    Pending::ClearQueue
                },
            );
            app.consume_live(json!({"type":"response","id":"clear-error","success":false,"error":"Fixture refused clear"}));
            assert_eq!(
                app.sessions[0].queue,
                [crate::pi::QueuedInput::from("Still pending 😀")]
            );
            assert_eq!(app.sessions[0].recovered, ["Older recovered text"]);
            assert_eq!(app.sessions[0].draft, "Keep newer draft");
            assert!(app.live.pending.is_empty());
            if stop {
                assert_eq!(app.live.error, "Fixture refused clear");
                assert_eq!(app.live.phase, Phase::Error);
            } else {
                assert_eq!(app.notice, "Fixture refused clear");
                assert_eq!(app.live.phase, Phase::Busy);
            }
        }
    }

    #[test]
    fn clear_ack_does_not_erase_newer_snapshot_or_recover_already_delivered_input() {
        let ctx = egui::Context::default();
        let mut app = HarnessApp::live(&ctx);
        app.new_session();
        app.active = 0;
        app.live.binding = Some(1);
        app.live.committed = false;
        app.live.phase = Phase::Busy;
        app.live
            .pending
            .insert("clear-race".into(), Pending::ClearQueue);
        app.sessions[1].draft = "Keep bound draft".into();
        app.consume_live(
            json!({"type":"queue_update","steering":["already delivered","removed"],"followUp":[]}),
        );
        app.consume_live(json!({"type":"queue_update","steering":[],"followUp":[]}));
        app.consume_live(json!({"type":"queue_update","steering":[],"followUp":["newer pending"]}));
        app.consume_live(json!({"type":"queue_update","steering":[9],"followUp":[]}));
        let response = json!({"type":"response","id":"clear-race","success":true,"data":{"steering":["removed"],"followUp":[]}});
        // Keep the synthetic transition barrier in place while routing its ACK.
        app.live
            .pending
            .insert("bootstrap".into(), Pending::Bootstrap("get_state"));
        app.consume_live(response.clone());
        app.consume_live(response);
        assert_eq!(app.active, 0);
        assert_eq!(
            app.sessions[1].queue,
            [crate::pi::QueuedInput::from("newer pending")]
        );
        assert_eq!(app.sessions[1].recovered, ["removed"]);
        assert_eq!(app.sessions[1].draft, "Keep bound draft");
        assert!(app.sessions[0].queue.is_empty() && app.sessions[0].recovered.is_empty());
        assert_eq!(app.live.phase, Phase::Busy);
    }

    #[test]
    fn queue_recovery_review_fits_both_themes_and_cancel_never_sends_rpc() {
        for dark in [false, true] {
            let ctx = egui::Context::default();
            theme::load_font(&ctx);
            theme::apply(&ctx, dark);
            let mut app = fake_app("hold");
            app.dark = dark;
            app.sessions[0].queue =
                crate::pi::queue_snapshot(&json!({"steering":["Adjust 😀"],"followUp":["Later"]}))
                    .unwrap();
            app.queue_recovery = Some(app.sessions[0].id.clone());
            let mut cancel = None;
            for _ in 0..2 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(280.0, 1300.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            app.live_run_details(ui);
                        });
                    },
                );
            }
            // Click the painted Cancel label; assert the review closes without a request.
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(280.0, 1300.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.live_run_details(ui));
                },
            );
            fn find(shapes: &[egui::epaint::ClippedShape]) -> Option<egui::Pos2> {
                shapes.iter().find_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == "Cancel" => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
            }
            cancel = find(&output.shapes).or(cancel);
            let pos = cancel.expect("Cancel is visible in a narrow queue review");
            let events = vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ];
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(280.0, 1300.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.live_run_details(ui));
                },
            );
            assert!(app.queue_recovery.is_none());
            assert!(app.live.pending.is_empty());
            assert_eq!(app.sessions[0].queue.len(), 2);
            app.live.phase = Phase::Stopping;
            app.clear_live_queue();
            assert!(app.live.pending.is_empty());
            app.live.phase = Phase::Ready;
            app.live.committed = false;
            app.clear_live_queue();
            assert!(app.live.pending.is_empty());
        }
    }

    #[test]
    fn stop_clears_authoritative_queue_before_abort_and_recovers_each_input() {
        let mut app = fake_app("hold");
        app.sessions[0].draft = "Hold the run".into();
        app.submit_live();
        pump(&mut app, |app| {
            app.live.phase == Phase::Busy && app.live.pending.is_empty()
        });
        app.mode = SendMode::Steer;
        app.sessions[0].draft = "Adjust direction".into();
        app.submit_live();
        pump(&mut app, |app| app.sessions[0].queue.len() == 1);
        app.mode = SendMode::FollowUp;
        app.sessions[0].draft = "Next task".into();
        app.submit_live();
        pump(&mut app, |app| app.sessions[0].queue.len() == 2);
        app.stop_live();
        pump(&mut app, |app| app.live.ready());
        assert!(app.running.is_none());
        assert!(app.sessions[0].queue.is_empty());
        assert_eq!(
            app.sessions[0].recovered,
            vec!["Adjust direction", "Next task"]
        );
    }
    #[test]
    fn rejected_input_is_recoverable_without_replacing_a_new_draft() {
        let mut app = fake_app("reject");
        app.sessions[0].draft = "Rejected task".into();
        app.submit_live();
        app.sessions[0].draft = "A newer draft".into();
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.sessions[0].draft, "A newer draft");
        assert_eq!(app.sessions[0].recovered, vec!["Rejected task"]);
        assert!(app.sessions[0].messages.is_empty());
    }
    #[test]
    fn session_selection_commits_after_new_generation_bootstrap() {
        let mut app = fake_app("normal");
        app.sessions[0].draft = "Keep old draft".into();
        app.sessions[0]
            .recovered
            .push("Keep recovered input".into());
        assert_eq!(
            app.live
                .visible_stats(0)
                .and_then(super::super::context_meter::UsageStats::percent),
            Some(1.2)
        );
        app.new_session();
        assert_eq!(app.active, 0);
        assert_eq!(app.live.next_session, Some(1));
        assert!(app.live.visible_stats(0).is_none());
        assert!(app.live.visible_stats(1).is_none());
        pump(&mut app, |app| app.active == 1 && app.live.ready());
        assert_eq!(app.live.generation, 2);
        assert!(app.live.visible_stats(0).is_none());
        assert_eq!(
            app.live
                .visible_stats(1)
                .and_then(super::super::context_meter::UsageStats::percent),
            Some(1.2)
        );
        assert_eq!(app.sessions[0].draft, "Keep old draft");
        assert_eq!(app.sessions[0].recovered, vec!["Keep recovered input"]);
        assert!(app.sessions[1].messages.is_empty() && app.sessions[1].recovered.is_empty());
    }
    #[test]
    fn failed_target_connection_does_not_commit_selection() {
        let mut app = fake_app("normal");
        app.pi_path = "D:/missing-pi-gui-fixture.exe".into();
        app.new_session();
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(8);
        while app.live.phase != Phase::Error {
            app.poll_live(&ctx);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.active, 0);
        assert!(app.live.visible_stats(0).is_none());
        assert!(app.sessions[1].messages.is_empty());
    }
    #[test]
    fn live_first_user_message_preserves_explicit_names_including_the_placeholder_text() {
        let ctx = egui::Context::default();
        for name in ["Ghi chú 😀", "New session"] {
            let mut app = HarnessApp::live(&ctx);
            let id = app.sessions[0].id.clone();
            app.rename_session(&id, name).unwrap();
            app.live.binding = Some(0);
            app.live.committed = true;
            app.live.phase = Phase::Ready;
            app.consume_live(json!({"type":"message_start","message":{"role":"user","content":"First user prompt"}}));
            assert_eq!(app.sessions[0].title, name);
            assert!(app.sessions[0].title_locked);
        }
        let mut app = HarnessApp::live(&ctx);
        app.live.binding = Some(0);
        app.live.committed = true;
        app.live.phase = Phase::Ready;
        app.consume_live(json!({"type":"message_start","message":{"role":"user","content":"Default auto title"}}));
        assert_eq!(app.sessions[0].title, "Default auto title");
        assert!(app.sessions[0].title_locked);
    }
    #[test]
    fn gui_metadata_from_live_events_is_saved_without_copying_pi_history() {
        let directory = crate::workspace::tests::Temp::new();
        let ctx = egui::Context::default();
        let mut app =
            HarnessApp::live(&ctx).with_workspace_directory(&ctx, Ok(directory.0.clone()));
        let deadline = Instant::now() + Duration::from_secs(8);
        while app.workspace_loading() {
            app.poll_workspace(&ctx);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.live.binding = Some(0);
        app.live.committed = true;
        app.live.phase = Phase::Ready;
        app.live
            .pending
            .insert("state".into(), Pending::Refresh("get_state"));
        let pi_file = directory
            .0
            .join("pi-owned.jsonl")
            .to_string_lossy()
            .into_owned();
        app.consume_live(json!({"type":"response","id":"state","success":true,"data":{"sessionFile":pi_file,"messageCount":1}}));
        app.consume_live(
            json!({"type":"message_start","message":{"role":"user","content":"Tên phiên từ PI"}}),
        );
        app.consume_live(
            json!({"type":"message_end","message":{"role":"user","content":"Tên phiên từ PI"}}),
        );
        app.consume_live(json!({"type":"extension_ui_request","method":"set_editor_text","text":"Draft from PI editor request"}));
        app.consume_live(json!({"type":"extension_ui_request","method":"set_editor_text","text":"Preserve rather than replace draft"}));
        while app.workspace_status() != "GUI workspace saved" {
            app.poll_workspace(&ctx);
            app.tick_workspace(&ctx);
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        let bytes = std::fs::read(directory.0.join("workspace.json")).unwrap();
        let saved = crate::workspace::Snapshot::decode(&bytes).unwrap();
        assert_eq!(saved.sessions[0].pi_file.as_deref(), Some(pi_file.as_str()));
        assert_eq!(saved.sessions[0].title, "Tên phiên từ PI");
        assert_eq!(saved.sessions[0].draft, "Draft from PI editor request");
        assert_eq!(
            saved.sessions[0].recovered,
            vec!["Preserve rather than replace draft"]
        );
        assert!(!String::from_utf8(bytes).unwrap().contains("\"messages\""));
        assert!(!directory.0.join("pi-owned.jsonl").exists());
    }
    #[test]
    fn resume_reconstructs_tool_arguments_results_and_errors() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.load_live_data("get_messages",&json!({"messages":[
            {"role":"user","content":"Read missing file"},
            {"role":"assistant","content":[{"type":"toolCall","id":"call-1","name":"read","arguments":{"path":"missing.txt"}}]},
            {"role":"toolResult","toolCallId":"call-1","content":[{"type":"text","text":"ENOENT"}],"isError":true,"durationMs":3},
            {"role":"assistant","content":[{"type":"text","text":"Không có file."}]}
        ]}));
        let tool = &app.sessions[0].tools[0];
        assert!(tool.finished && tool.error);
        assert_eq!(tool.output, "ENOENT");
        assert!(tool.input.contains("missing.txt"));
        assert_eq!(tool.duration_ms, Some(3));
        assert_eq!(
            app.sessions[0].messages.last().unwrap().text,
            "Không có file."
        );
    }
    #[test]
    fn abort_acknowledgement_and_late_fault_events_cannot_claim_completion() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.live.phase = Phase::Stopping;
        app.running = Some((0, Instant::now()));
        app.live.pending.insert("abort".into(), Pending::Abort);
        app.consume_live(json!({"type":"response","id":"abort","success":true,"data":{}}));
        assert_eq!(app.live.phase, Phase::Stopping);
        assert!(app.running.is_some());
        app.live_error("Connection lost".into());
        app.consume_live(json!({"type":"agent_start"}));
        app.consume_live(json!({"type":"agent_settled"}));
        assert_eq!(app.live.phase, Phase::Error);
        assert_eq!(app.notice, "Connection lost");
    }
    #[test]
    fn failed_unacknowledged_repeat_is_not_confused_with_an_old_user_message() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.sessions[0]
            .messages
            .push(Message::new(true, "Same task"));
        app.live.pending.insert(
            "new".into(),
            Pending::Prompt {
                text: "Same task".into(),
                wire_text: "Same task".into(),
                during_run: false,
                after_message: 1,
                image_ids: vec![],
            },
        );
        app.live_error("Connection lost".into());
        assert_eq!(app.sessions[0].recovered, vec!["Same task"]);
    }
    #[test]
    fn expanded_attachment_history_prevents_duplicate_reference_recovery() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.sessions[0]
            .messages
            .push(Message::new(true, "Review expanded file context"));
        app.live.pending.insert(
            "attachment".into(),
            Pending::Prompt {
                text: "Review @[\"src/a.rs\"]".into(),
                wire_text: "Review expanded file context".into(),
                during_run: false,
                after_message: 0,
                image_ids: vec![],
            },
        );
        app.live_error("Connection lost".into());
        assert!(app.sessions[0].recovered.is_empty());
    }

    #[test]
    fn rejecting_followup_does_not_end_the_existing_run() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.live.phase = Phase::Busy;
        app.running = Some((0, Instant::now()));
        app.live.pending.insert(
            "next".into(),
            Pending::Prompt {
                text: "Next".into(),
                wire_text: "Expanded Next".into(),
                during_run: true,
                after_message: 0,
                image_ids: vec![],
            },
        );
        app.consume_live(json!({"type":"response","id":"next","success":false,"error":"Rejected"}));
        assert_eq!(app.live.phase, Phase::Busy);
        assert!(app.running.is_some());
        assert_eq!(app.sessions[0].recovered, vec!["Next"]);
    }
    #[test]
    fn agent_end_is_not_settled_and_queue_is_authoritative() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.consume_live(json!({"type":"agent_start"}));
        app.consume_live(json!({"type":"agent_end"}));
        assert_eq!(app.live.phase, Phase::Busy);
        app.consume_live(json!({"type":"queue_update","steering":["change"],"followUp":["next"]}));
        assert_eq!(
            app.sessions[0].queue,
            crate::pi::queue_snapshot(&json!({"steering":["change"],"followUp":["next"]})).unwrap()
        );
        app.consume_live(json!({"type":"agent_settled","aborted":false}));
        assert_eq!(app.live.phase, Phase::Ready);
    }
    #[test]
    fn authoritative_message_end_replaces_streamed_text_without_duplicates() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.consume_live(
            json!({"type":"message_start","message":{"role":"assistant","content":[]}}),
        );
        let message_id = app.sessions[0].messages[0].id;
        app.consume_live(json!({"type":"message_update","assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Xin "}}));
        app.consume_live(json!({"type":"message_update","assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"chào"}}));
        assert_eq!(app.sessions[0].messages[0].text, "Xin chào");
        app.consume_live(json!({"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"Xin chào thật."}]}}));
        assert_eq!(app.sessions[0].messages.len(), 1);
        assert_eq!(app.sessions[0].messages[0].text, "Xin chào thật.");
        assert_eq!(app.sessions[0].messages[0].id, message_id);
        app.load_live_data(
            "get_messages",
            &json!({"messages":[
                {"role":"assistant","content":[{"type":"text","text":"Xin chào thật."}]},
                {"role":"user","content":"Tiếp tục"}
            ]}),
        );
        assert_eq!(app.sessions[0].messages[0].id, message_id);
        assert_ne!(app.sessions[0].messages[1].id, message_id);
    }
    #[test]
    fn usage_refreshes_from_the_process_after_model_changes_without_inventing_missing_fields() {
        let mut app = fake_app("usage");
        assert_eq!(context_percent(&app), Some(95.0));
        let known = app.live.visible_stats(0).unwrap().clone();
        app.choose_live_model("fixture", "compacted");
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.live.model, "fixture/compacted");
        assert_eq!(context_percent(&app), None);
        let mut compacted = known;
        compacted.clear_estimate();
        assert_eq!(app.live.visible_stats(0), Some(&compacted));
        app.choose_live_model("fixture", "missing");
        pump(&mut app, |app| app.live.ready());
        assert_eq!(app.live.model, "fixture/missing");
        let missing = super::super::context_meter::UsageStats::parse(&json!({"tokens":{"input":100000,"output":40000,"cacheRead":650000,"cacheWrite":10000,"total":800000}})).unwrap();
        assert_eq!(app.live.visible_stats(0), Some(&missing));
        app.choose_live_model("fixture", "offline");
        pump(&mut app, |app| app.live.ready());
        assert_eq!(context_percent(&app), Some(95.0));
        assert!(app.sessions[0].messages.is_empty());
    }
    fn usage_app() -> HarnessApp {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.live.binding = Some(0);
        app.live.committed = true;
        app.live.phase = Phase::Ready;
        app.load_live_data("get_session_stats", &json!({"tokens":{"total":800000},"cost":0.125,"contextUsage":{"tokens":50000,"contextWindow":200000,"percent":25}}));
        app
    }
    fn context_percent(app: &HarnessApp) -> Option<f64> {
        app.live
            .visible_stats(app.active)
            .and_then(super::super::context_meter::UsageStats::percent)
    }
    #[test]
    fn cached_usage_is_hidden_until_the_bound_session_is_committed_and_connected() {
        let mut app = usage_app();
        assert_eq!(context_percent(&app), Some(25.0));
        app.live.committed = false;
        assert!(app.live.visible_stats(0).is_none());
        app.live.committed = true;
        app.live.binding = Some(1);
        assert!(app.live.visible_stats(0).is_none());
        app.live.binding = Some(0);
        for phase in [
            Phase::Offline,
            Phase::Starting,
            Phase::Disconnecting,
            Phase::Error,
        ] {
            app.live.phase = phase;
            assert!(app.live.visible_stats(0).is_none(), "{phase:?}");
        }
        for phase in [Phase::Ready, Phase::Busy, Phase::Stopping] {
            app.live.phase = phase;
            assert_eq!(context_percent(&app), Some(25.0));
        }
    }
    #[test]
    fn compaction_cannot_restore_an_old_or_in_flight_context_estimate() {
        let mut app = usage_app();
        app.live.pending.insert(
            "before".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 0,
            },
        );
        app.consume_live(json!({"type":"compaction_start"}));
        assert_eq!(context_percent(&app), None);
        app.consume_live(json!({"type":"response","id":"before","success":true,"data":{"contextUsage":{"tokens":190000,"contextWindow":200000,"percent":95}}}));
        assert_eq!(context_percent(&app), None);
        app.live.pending.insert(
            "during".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 1,
            },
        );
        app.consume_live(json!({"type":"response","id":"during","success":true,"data":{"contextUsage":{"tokens":190000,"contextWindow":200000,"percent":95}}}));
        assert_eq!(context_percent(&app), None);
        app.live.pending.insert(
            "late-during".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 1,
            },
        );
        app.consume_live(json!({"type":"compaction_end"}));
        app.consume_live(json!({"type":"response","id":"late-during","success":true,"data":{"contextUsage":{"tokens":190000,"contextWindow":200000,"percent":95}}}));
        assert_eq!(context_percent(&app), None);
        app.live.pending.insert(
            "compacted".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 2,
            },
        );
        app.consume_live(json!({"type":"response","id":"compacted","success":true,"data":{"contextUsage":{"tokens":null,"contextWindow":200000,"percent":null}}}));
        assert_eq!(context_percent(&app), None);
        app.live.pending.insert(
            "fresh".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 2,
            },
        );
        app.consume_live(json!({"type":"response","id":"fresh","success":true,"data":{"contextUsage":{"tokens":40000,"contextWindow":200000,"percent":20}}}));
        assert_eq!(context_percent(&app), Some(20.0));
    }
    #[test]
    fn model_ack_invalidates_the_old_window_and_rejects_older_stats() {
        let mut app = usage_app();
        app.live.pending.insert(
            "old-stats".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 0,
            },
        );
        app.live.pending.insert(
            "old-failure".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 0,
            },
        );
        app.live.pending.insert("model".into(), Pending::SetModel);
        app.consume_live(json!({"type":"response","id":"model","success":true,"data":{}}));
        assert!(app.live.visible_stats(0).is_none());
        app.consume_live(json!({"type":"response","id":"old-stats","success":true,"data":{"contextUsage":{"tokens":50000,"contextWindow":200000,"percent":25}}}));
        assert!(app.live.visible_stats(0).is_none());
        app.consume_live(json!({"type":"response","id":"old-failure","success":false,"error":"Obsolete estimate"}));
        assert_eq!(app.live.phase, Phase::Ready);
        app.live.pending.insert(
            "fresh-stats".into(),
            Pending::Usage {
                bootstrap: false,
                revision: 1,
            },
        );
        app.consume_live(json!({"type":"response","id":"fresh-stats","success":true,"data":{"contextUsage":{"tokens":50000,"contextWindow":100000,"percent":50}}}));
        assert_eq!(context_percent(&app), Some(50.0));
    }
    #[test]
    fn bootstrap_waits_for_usage_and_rendering_never_polls_stats() {
        let mut app = usage_app();
        app.live.committed = false;
        app.live.phase = Phase::Starting;
        app.live.pending.insert(
            "stats".into(),
            Pending::Usage {
                bootstrap: true,
                revision: 0,
            },
        );
        app.live
            .pending
            .insert("state".into(), Pending::Bootstrap("get_state"));
        app.consume_live(json!({"type":"response","id":"state","success":true,"data":{"model":{"provider":"fixture","id":"offline"}}}));
        assert!(!app.live.committed);
        assert!(app.live.visible_stats(0).is_none());
        app.consume_live(json!({"type":"response","id":"stats","success":true,"data":{"contextUsage":{"tokens":12,"contextWindow":1000,"percent":1.2}}}));
        assert!(app.live.ready());
        assert_eq!(context_percent(&app), Some(1.2));
        let mut app = fake_app("normal");
        let ctx = egui::Context::default();
        theme::load_font(&ctx);
        for _ in 0..10 {
            let _ = ctx.run(Default::default(), |ctx| app.show(ctx));
            assert!(app.live.pending.is_empty());
            assert_eq!(context_percent(&app), Some(1.2));
        }
    }
    #[test]
    fn disconnected_submit_preserves_draft() {
        let mut app = HarnessApp::live(&egui::Context::default());
        app.sessions[0].draft = "Do not lose this".into();
        app.submit_live();
        assert_eq!(app.sessions[0].draft, "Do not lose this");
        assert!(app.sessions[0].messages.is_empty());
    }
}
