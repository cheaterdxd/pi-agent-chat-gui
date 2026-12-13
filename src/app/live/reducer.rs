//! Protocol reducer with explicit session ownership. It cannot navigate or focus the UI.
use super::*;

pub(in crate::app) struct Reducer<'a> {
    pub live: &'a mut Live,
    pub session: &'a mut Session,
    pub images: &'a mut HashMap<String, Vec<ComposerImage>>,
    pub dirty: bool,
}
impl Reducer<'_> {
    pub fn can_disconnect_for_close(&self) -> bool {
        self.live.pending.is_empty() && self.live.identity_check.is_none()
    }
    pub fn command_timeout(&mut self, id: &str, command: &str) {
        if command == "get_commands"
            && matches!(self.live.pending.remove(id), Some(Pending::Commands))
        {
            self.live.commands_loaded = true;
            let error =
                "PI slash-command discovery timed out. You can still type commands manually."
                    .to_owned();
            self.live.commands_error = Some(error.clone());
            self.live.notice = error;
        }
    }
    pub fn consume_live(&mut self, record: Value, received_at: Instant) {
        let metadata = record["type"] == "response"
            || (record["type"] == "message_start" && record["message"]["role"] == "user")
            || (record["type"] == "extension_ui_request" && record["method"] == "set_editor_text");
        self.consume_bound_live(record, received_at);
        self.dirty |= metadata;
    }
    pub fn request_live(&mut self, value: Value, pending: Pending) -> Result<(), String> {
        let cost = |pending: &Pending| match pending {
            Pending::Prompt {
                text, wire_text, ..
            } => text.len().saturating_add(wire_text.len()),
            _ => 0,
        };
        let retained = self.live.pending.values().map(cost).sum::<usize>();
        // Leave eight of the 64 request slots for clear/abort and state refreshes.
        if self.live.pending.len() >= 64
            || matches!(pending, Pending::Prompt { .. }) && self.live.pending.len() >= 56
            || retained.saturating_add(cost(&pending)) > 16 * 1024 * 1024
        {
            return Err("This PI connection has too much unacknowledged input. Wait for its response; your draft is preserved.".into());
        }
        let bridge = self.live.bridge.as_mut().ok_or("PI is disconnected.")?;
        let id = bridge.request(value)?;
        // A process generation alone cannot reject a pre-compaction/model-change
        // stats reply. Capture the usage revision at request time as well.
        let pending = match pending {
            Pending::Bootstrap("get_state") => Pending::State {
                bootstrap: true,
                revision: self.live.run_revision,
            },
            Pending::Refresh("get_state") => Pending::State {
                bootstrap: false,
                revision: self.live.run_revision,
            },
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
    pub fn retry_live_commands(&mut self) {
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
            self.live.notice = format!(
                "PI slash-command discovery failed; you can still type commands manually. {error}"
            );
        }
    }

    pub fn refresh_live(&mut self, kind: &'static str) {
        if let Err(error) = self.request_live(json!({"type":kind}), Pending::Refresh(kind)) {
            self.live.notice = error;
        }
    }
    pub fn live_error(&mut self, error: String) {
        self.dirty = true;
        self.session.last_run_error = true;
        self.session.unseen = true;
        for (_, pending) in self.live.pending.drain() {
            if let Pending::Prompt {
                text,
                wire_text,
                after_message,
                ..
            } = pending
                && !text.is_empty()
                && !self
                    .session
                    .messages
                    .get(after_message..)
                    .unwrap_or_default()
                    .iter()
                    .any(|message| {
                        message.user && (message.text == text || message.text == wire_text)
                    })
            {
                self.session.recovered.push(text);
            }
        }
        self.clear_tool_activity();
        self.live.clear_dialogs();
        self.live.phase = Phase::Error;
        self.live.error = error.clone();
        self.live.notice = error;
        self.live.run_started = None;
        if let Some(bridge) = &self.live.bridge {
            bridge.disconnect();
        }
    }
    pub fn consume_bound_live(&mut self, record: Value, received_at: Instant) {
        match record["type"].as_str().unwrap_or_default() {
            "response" => self.live_response(&record),
            "agent_start" => {
                self.live.run_revision = self.live.run_revision.wrapping_add(1);
                if !matches!(self.live.phase, Phase::Error | Phase::Disconnecting) {
                    if self.live.phase != Phase::Stopping {
                        self.live.phase = Phase::Busy;
                    }
                    self.live.has_run_output = false;
                    self.session.last_run_error = false;
                    self.live.run_started.get_or_insert(Instant::now());
                }
            }
            "agent_settled" => {
                self.session.unseen = true;
                self.live.clear_dialogs();
                self.live.run_revision = self.live.run_revision.wrapping_add(1);
                self.clear_tool_activity();
                self.live.run_started = None;
                if !matches!(self.live.phase, Phase::Disconnecting | Phase::Error) {
                    self.live.phase = Phase::Ready;
                } else {
                    return;
                }
                self.live.notice = if record["aborted"] == true {
                    "PI run stopped. Cleared queued messages are available in Run & queue.".into()
                } else {
                    "PI run settled. No automatic work remains; inspect the response for provider/tool errors.".into()
                };
                self.refresh_live("get_state");
                self.refresh_live("get_session_stats");
            }
            "queue_update" => {
                if let Some(queue) = crate::pi::queue_snapshot(&record) {
                    self.session.queue = queue;
                }
            }
            "message_start" => {
                let message = &record["message"];
                if matches!(message["role"].as_str(), Some("assistant" | "user")) {
                    self.live.blocks.clear();
                    let text = pi::content_text(&message["content"]);
                    let user = message["role"] == "user";
                    if user && self.session.messages.is_empty() && !self.session.title_locked {
                        let original = self
                            .live
                            .attachment_recovery
                            .iter()
                            .find(|(wire, _)| wire == &text)
                            .map_or(text.as_str(), |(_, draft)| draft.as_str());
                        self.session.title = if original.trim().is_empty()
                            && pi::content_image_count(&message["content"]) > 0
                        {
                            "Image message".into()
                        } else {
                            original.chars().take(36).collect()
                        };
                        self.session.title_locked = true;
                    }
                    self.live.message_index = Some(self.session.messages.len());
                    let mut entry = Message::new(user, text);
                    entry.image_count = pi::content_image_count(&message["content"]);
                    parts::start(&mut entry, message, self.live);
                    self.session.messages.push(entry);
                }
            }
            "message_update" => {
                if let Some(index) = self.live.message_index {
                    if record["assistantMessageEvent"]["type"] == "toolcall_end" {
                        parts::register_call(
                            &mut self.session.tools,
                            &record["assistantMessageEvent"]["toolCall"],
                        );
                    }
                    parts::update(
                        &mut self.session.messages[index],
                        &record["assistantMessageEvent"],
                        self.live,
                    );
                }
            }
            "message_end" => {
                let message = &record["message"];
                if message["role"] == "assistant" {
                    for block in message["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|b| b["type"] == "toolCall")
                    {
                        parts::register_call(&mut self.session.tools, block);
                    }
                    self.session.unseen = true;
                    self.session.last_run_error |= message["stopReason"] == "error"
                        || message["errorMessage"].as_str().is_some();
                }
                if matches!(message["role"].as_str(), Some("assistant" | "user")) {
                    let mut text = pi::content_text(&message["content"]);
                    if message["role"] == "assistant" && !text.trim().is_empty() {
                        self.live.has_run_output = true;
                    }
                    if let Some(error) = message["errorMessage"].as_str() {
                        text.push_str(&format!("\nPI error: {error}"));
                        self.live.notice = format!("PI reported: {error}");
                    }
                    self.live.blocks.clear();
                    if let Some(index) = self.live.message_index.take() {
                        parts::set_parts(&mut self.session.messages[index], message);
                        self.session.messages[index].text = text;
                        self.session.messages[index].image_count =
                            pi::content_image_count(&message["content"]);
                    } else {
                        let mut entry = Message::new(message["role"] == "user", text);
                        entry.image_count = pi::content_image_count(&message["content"]);
                        parts::set_parts(&mut entry, message);
                        self.session.messages.push(entry);
                    }
                }
            }
            "tool_execution_start" | "tool_execution_update" | "tool_execution_end" => {
                self.consume_tool(&record)
            }
            "extension_ui_request" => match record["method"].as_str() {
                Some("select" | "confirm" | "input" | "editor") => {
                    if matches!(self.live.phase, Phase::Error | Phase::Disconnecting) {
                        return;
                    }
                    self.session.unseen = true;
                    self.dirty = true;
                    if let Err(error) = self.live.push_dialog_at(record, received_at) {
                        self.live_error(error);
                    }
                }
                Some("setStatus" | "setWidget")
                    if !self.live.read_only
                        && !matches!(self.live.phase, Phase::Error | Phase::Disconnecting) =>
                {
                    self.live.extension_text.apply(&record);
                }
                Some("notify") => {
                    self.live.notice = record["message"].as_str().unwrap_or_default().to_owned()
                }
                Some("set_editor_text") => {
                    let returned = record["text"].as_str().unwrap_or_default();
                    let text = self
                        .live
                        .attachment_recovery
                        .iter()
                        .find(|(wire, _)| wire == returned)
                        .map_or(returned, |(_, draft)| draft.as_str());
                    if self.session.draft.is_empty() {
                        self.session.draft = text.into();
                    } else {
                        self.session.recovered.push(text.into());
                    }
                }
                _ => {}
            },
            "auto_retry_start" => {
                self.live.notice = format!(
                    "PI retry {}: {}",
                    record["attempt"],
                    record["errorMessage"].as_str().unwrap_or_default()
                )
            }
            "compaction_start" => {
                self.live.compacting = true;
                self.live.invalidate_usage();
                self.live.notice = "PI is compacting context…".into();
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
                self.live.notice = format!(
                    "PI extension error: {}",
                    record["error"].as_str().unwrap_or_default()
                )
            }
            _ => {}
        }
    }
    pub fn clear_tool_activity(&mut self) {
        for tool in &mut self.session.tools {
            tool.active = false;
        }
    }
    pub fn consume_tool(&mut self, record: &Value) {
        let Some(id) = record["toolCallId"].as_str().filter(|id| !id.is_empty()) else {
            return;
        };
        let tools = &mut self.session.tools;
        let index = tools
            .iter()
            .position(|tool| tool.id == id)
            .unwrap_or_else(|| {
                tools.push(ToolRun {
                    after_message: Some(self.session.messages.len()),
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
            self.session.last_run_error = true;
            self.session.unseen = true;
        }
    }
    pub fn complete_identity(&mut self, result: Result<(), String>) {
        self.live.identity_check = None;
        let file = self.live.checking_file.take();
        match result {
            Err(error) => self.live_error(error),
            Ok(()) if !matches!(self.live.phase, Phase::Error | Phase::Disconnecting) => {
                if self.live.identity_has_messages && !self.live.identity_checked_messages {
                    if let Some(file) = file
                        && let Err(error) = self.live.check_reported_file(&file, true)
                    {
                        self.live_error(error);
                    }
                    return;
                }
                if self.live.identity_has_messages
                    && let Some(file) = &file
                {
                    self.session.pi_file = Some(file.clone());
                    self.dirty = true;
                }
                self.live.validated_file = file;
                self.finish_bootstrap();
            }
            Ok(()) => {}
        }
    }
    pub fn load_live_data(&mut self, kind: &str, data: &Value) {
        match kind {
            "get_state" => {
                let has_messages = data["messageCount"].as_u64().is_some_and(|count| count > 0);
                if let Some(file) = data["sessionFile"].as_str() {
                    match self.live.check_reported_file(file, has_messages) {
                        Ok(true) if has_messages => self.session.pi_file = Some(file.into()),
                        Ok(_) => {}
                        Err(error) => {
                            self.live_error(error);
                            return;
                        }
                    }
                } else if has_messages && self.live.leases.is_some() {
                    self.live_error("PI did not report a conversation file for existing messages. Your saved reference is preserved.".into());
                    return;
                }
                self.live.model = if let (Some(provider), Some(id)) = (
                    data["model"]["provider"].as_str(),
                    data["model"]["id"].as_str(),
                ) {
                    format!("{provider}/{id}")
                } else {
                    "No model selected".into()
                };
                self.live.thinking = data["thinkingLevel"].as_str().unwrap_or("off").into();
                self.session.live_model = Some(self.live.model.clone());
                self.session.live_thinking = self.live.thinking.clone();
                if data["isStreaming"] == true
                    && matches!(
                        self.live.phase,
                        Phase::Starting | Phase::Ready | Phase::Busy
                    )
                {
                    self.live.run_started = Some(Instant::now());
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
                if self.live.leases.is_some()
                    && data["messages"]
                        .as_array()
                        .is_some_and(|messages| !messages.is_empty())
                {
                    let Some(file) = self
                        .live
                        .checking_file
                        .clone()
                        .or_else(|| self.live.validated_file.clone())
                    else {
                        self.live_error("PI did not report a conversation file for existing messages. Your saved reference is preserved.".into());
                        return;
                    };
                    if let Err(error) = self.live.check_reported_file(&file, true) {
                        self.live_error(error);
                        return;
                    }
                }
                self.session.last_run_error = data["messages"]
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
                        parts::set_parts(&mut entry, message);
                        Some(entry)
                    })
                    .collect();
                self.session.replace_messages(messages);
                self.live.blocks.clear();
                let mut position = 0;
                let mut tools = Vec::new();
                for message in data["messages"].as_array().into_iter().flatten() {
                    if matches!(message["role"].as_str(), Some("user" | "assistant")) {
                        position += 1;
                    }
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
                                        after_message: Some(position),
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
                self.session.tools = tools;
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
    pub fn recover_queue(&mut self, data: &Value) {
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
                self.session.recovered.push(recovered.into());
            }
        }
        // Only queue_update owns the current snapshot. A newer item may have arrived
        // after the clear event but before this response; never erase it on ACK.
    }
    pub fn live_response(&mut self, record: &Value) {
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
                text,
                during_run,
                revision,
                ..
            } = pending
            {
                if !text.is_empty() {
                    self.session.recovered.push(text);
                }
                self.refresh_live("get_state");
                if !during_run
                    && revision == self.live.run_revision
                    && self.live.phase == Phase::Busy
                {
                    self.live.run_started = None;
                    self.live.phase = Phase::Ready;
                }
                self.live.notice = error;
            } else if matches!(pending, Pending::Commands) {
                self.live.commands_loaded = true;
                self.live.commands_error = Some(error.clone());
                self.live.notice = format!(
                    "PI slash-command discovery failed; you can still type commands manually. {error}"
                );
            } else if matches!(
                pending,
                Pending::SetModel | Pending::SetThinking | Pending::ClearQueue | Pending::ClearStop
            ) {
                if matches!(pending, Pending::ClearStop) && self.live.phase == Phase::Stopping {
                    self.live.phase = Phase::Busy;
                }
                if self.live.close_since.is_some()
                    && matches!(pending, Pending::ClearStop | Pending::ClearQueue)
                {
                    self.live.close_failed = Some(error.clone());
                }
                self.live.notice = error;
            } else {
                self.live_error(error);
            }
            return;
        }
        let data = &record["data"];
        match pending {
            Pending::Bootstrap(kind) | Pending::Refresh(kind) => self.load_live_data(kind, data),
            Pending::State { revision, .. } => {
                if revision == self.live.run_revision {
                    self.load_live_data("get_state", data);
                }
            }
            Pending::Usage { revision, .. } => {
                if revision == self.live.usage_revision {
                    self.load_live_data("get_session_stats", data);
                }
            }
            Pending::Prompt {
                image_ids,
                revision,
                during_run,
                ..
            } => {
                if let Some(images) = self.images.get_mut(&self.session.id) {
                    images.retain(|image| !image_ids.contains(&image.id));
                    if images.is_empty() {
                        self.images.remove(&self.session.id);
                    }
                }
                self.live.notice = format!(
                    "PI prompt disposition: {}",
                    data["disposition"].as_str().unwrap_or("accepted")
                );
                if data["disposition"] == "handled"
                    && !during_run
                    && revision == self.live.run_revision
                    && self.live.phase == Phase::Busy
                {
                    self.live.run_started = None;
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
                self.live.notice =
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
                    self.live.notice = format!("{error} You can still type PI commands manually.");
                }
            },
        }
        self.finish_bootstrap();
    }
    fn finish_bootstrap(&mut self) {
        if !self.live.committed
            && self.live.identity_check.is_none()
            && !matches!(self.live.phase, Phase::Error | Phase::Disconnecting)
            && !self.live.pending.values().any(|p| {
                matches!(
                    p,
                    Pending::Bootstrap(_)
                        | Pending::State {
                            bootstrap: true,
                            ..
                        }
                        | Pending::Usage {
                            bootstrap: true,
                            ..
                        }
                )
            })
        {
            self.live.committed = true;
            if self.live.phase == Phase::Starting {
                self.live.phase = Phase::Ready;
            }
            self.live.notice = format!(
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
                    self.live.notice = format!(
                        "PI slash-command discovery failed; you can still type commands manually. {error}"
                    );
                }
            }
        }
    }
}
