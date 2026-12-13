use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::{
    file_search::{FileIndex, IndexStatus},
    pi::commands::{self, Command},
};

const SCAN_DEBOUNCE: Duration = Duration::from_millis(140);
const FILTER_DEBOUNCE: Duration = Duration::from_millis(70);
pub const MAX_VISIBLE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    Slash,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub kind: TriggerKind,
    pub start: usize,
    pub end: usize,
    pub query: String,
}

#[derive(Default)]
pub struct ComposerAutocomplete {
    pub open: bool,
    pub active: Option<Trigger>,
    selected: usize,
    file_index: FileIndex,
    scan_due: Option<Instant>,
    filter_due: Option<Instant>,
    filtered_files: Vec<String>,
    filtered_query: Option<String>,
    dismissed: Option<Trigger>,
    popup_rect: Option<eframe::egui::Rect>,
    workspace: Option<(String, PathBuf)>,
    ime_active: bool,
    scroll_to_selection: bool,
}

impl ComposerAutocomplete {
    pub fn set_workspace(&mut self, session_id: &str, folder: &Path) {
        let identity = (session_id.to_owned(), folder.to_owned());
        if self.workspace.as_ref() == Some(&identity) {
            return;
        }
        self.workspace = Some(identity);
        self.file_index.set_workspace(session_id, folder);
        self.scan_due = None;
        self.filter_due = None;
        self.filtered_files.clear();
        self.filtered_query = None;
        self.open = false;
        self.active = None;
        self.dismissed = None;
        self.popup_rect = None;
    }

    pub fn ime_owns_keys(&mut self, events: &[eframe::egui::Event]) -> bool {
        use eframe::egui::{Event, ImeEvent};
        let mut touched = self.ime_active;
        for event in events {
            if let Event::Ime(event) = event {
                touched = true;
                self.ime_active = matches!(event, ImeEvent::Enabled | ImeEvent::Preedit(_));
            }
        }
        touched
    }

    pub fn poll_files(&mut self) -> bool {
        self.file_index.poll()
    }

    pub fn popup_rect(&self) -> Option<eframe::egui::Rect> {
        self.popup_rect
    }

    pub fn set_popup_rect(&mut self, rect: Option<eframe::egui::Rect>) {
        self.popup_rect = rect;
    }

    pub fn observe(
        &mut self,
        draft: &str,
        cursor_char: Option<usize>,
        keep_open: bool,
        now: Instant,
    ) {
        let trigger = cursor_char
            .and_then(|cursor| byte_at_char(draft, cursor))
            .and_then(|cursor| active_trigger(draft, cursor));
        let Some(trigger) = trigger else {
            if !keep_open {
                self.close();
                self.dismissed = None;
            }
            return;
        };
        if self.dismissed.as_ref() == Some(&trigger) {
            self.active = Some(trigger);
            self.open = false;
            return;
        }
        if self
            .dismissed
            .as_ref()
            .is_some_and(|dismissed| dismissed != &trigger)
        {
            self.dismissed = None;
        }
        let previous = self.active.as_ref();
        let changed = previous != Some(&trigger);
        self.active = Some(trigger);
        self.open = true;
        if changed {
            self.selected = 0;
        }
        if let Some(trigger) = self.active.as_ref()
            && trigger.kind == TriggerKind::File
        {
            if matches!(self.file_index.status(), IndexStatus::Idle)
                && (changed || self.scan_due.is_none())
            {
                self.scan_due = Some(now + SCAN_DEBOUNCE);
            }
            if self.filtered_query.as_deref() != Some(&trigger.query) {
                self.filtered_files.clear();
                self.filter_due = Some(now + FILTER_DEBOUNCE);
                self.filtered_query = Some(trigger.query.clone());
            }
        } else {
            self.scan_due = None;
            self.filter_due = None;
            self.filtered_files.clear();
            self.filtered_query = None;
        }
    }

    /// Start expensive filesystem traversal only after a stable `@` query. All file
    /// IO then runs in the bounded worker owned by FileIndex.
    pub fn service_files(&mut self, ctx: &eframe::egui::Context, now: Instant) {
        if let Some(deadline) = self.scan_due {
            if now >= deadline && matches!(self.file_index.status(), IndexStatus::Idle) {
                self.scan_due = None;
                self.file_index.start();
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
        }
        if let Some(deadline) = self.filter_due {
            if now >= deadline && matches!(self.file_index.status(), IndexStatus::Ready { .. }) {
                self.filter_due = None;
                let query = self
                    .active
                    .as_ref()
                    .map(|trigger| trigger.query.as_str())
                    .unwrap_or_default();
                self.filtered_files = self
                    .file_index
                    .search(query, MAX_VISIBLE)
                    .into_iter()
                    .map(|file| file.relative.clone())
                    .collect();
                self.selected = 0;
                ctx.request_repaint();
            } else if now < deadline {
                ctx.request_repaint_after(deadline.saturating_duration_since(now));
            }
        }
        if matches!(self.file_index.status(), IndexStatus::Loading) {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    pub fn commands<'a>(&self, entries: &'a [Command]) -> Vec<&'a Command> {
        let Some(trigger) = self
            .active
            .as_ref()
            .filter(|trigger| trigger.kind == TriggerKind::Slash)
        else {
            return Vec::new();
        };
        commands::search(entries, &trigger.query, MAX_VISIBLE)
    }

    pub fn files(&self) -> &[String] {
        &self.filtered_files
    }

    pub fn file_status(&self) -> &IndexStatus {
        self.file_index.status()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn set_selected(&mut self, index: usize, count: usize) {
        self.selected = index.min(count.saturating_sub(1));
    }

    pub fn take_selection_scroll(&mut self) -> bool {
        std::mem::take(&mut self.scroll_to_selection)
    }

    pub fn move_selection(&mut self, down: bool, count: usize) {
        self.scroll_to_selection = true;
        if count == 0 {
            self.selected = 0;
        } else if down {
            self.selected = (self.selected + 1) % count;
        } else {
            self.selected = self.selected.checked_sub(1).unwrap_or(count - 1);
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.active = None;
        self.selected = 0;
        self.scan_due = None;
        self.filter_due = None;
        self.filtered_files.clear();
        self.filtered_query = None;
        self.popup_rect = None;
        self.scroll_to_selection = false;
    }

    pub fn dismiss(&mut self) {
        self.dismissed = self.active.clone();
        self.close();
    }

    pub fn retry_files(&mut self) {
        self.file_index.refresh();
        self.filtered_files.clear();
        self.filter_due = Some(Instant::now() + FILTER_DEBOUNCE);
    }

    pub fn item_count(&self, commands: &[Command]) -> usize {
        match self.active.as_ref().map(|trigger| trigger.kind) {
            Some(TriggerKind::Slash) => self.commands(commands).len(),
            Some(TriggerKind::File) => self.filtered_files.len(),
            None => 0,
        }
    }

    pub fn replacement(
        &self,
        draft: &str,
        commands: &[Command],
        index: usize,
    ) -> Option<(String, usize)> {
        let trigger = self.active.as_ref()?;
        let suffix = draft.get(trigger.end..)?;
        let mut replacement = match trigger.kind {
            TriggerKind::Slash => {
                let command = *self.commands(commands).get(index)?;
                format!("/{} ", command.name)
            }
            TriggerKind::File => {
                let path = self.filtered_files.get(index)?;
                format!("@[{}] ", serde_json::to_string(path).ok()?)
            }
        };
        let skip_space = suffix.chars().next().filter(|ch| ch.is_whitespace());
        if skip_space.is_some() {
            replacement.pop();
        }
        let mut output = String::with_capacity(draft.len() + replacement.len());
        output.push_str(&draft[..trigger.start]);
        output.push_str(&replacement);
        output.push_str(suffix);
        let cursor_byte = trigger.start + replacement.len() + skip_space.map_or(0, char::len_utf8);
        let cursor_char = output[..cursor_byte].chars().count();
        Some((output, cursor_char))
    }
}

/// Returns the current slash command only at the start of the draft, or an @file
/// query at the caret. Byte ranges are kept separate from egui's Unicode character
/// cursor index and are always valid UTF-8 boundaries.
fn active_trigger(draft: &str, cursor: usize) -> Option<Trigger> {
    if cursor > draft.len() || !draft.is_char_boundary(cursor) {
        return None;
    }
    let prefix = &draft[..cursor];
    let command_start = prefix.len() - prefix.trim_start().len();
    let token_end = draft[command_start..]
        .find(char::is_whitespace)
        .map_or(draft.len(), |offset| command_start + offset);
    if prefix.as_bytes().get(command_start) == Some(&b'/') && cursor <= token_end {
        return Some(Trigger {
            kind: TriggerKind::Slash,
            start: command_start,
            end: token_end,
            query: prefix[command_start + 1..].to_owned(),
        });
    }

    let at = prefix.rfind('@')?;
    if !mention_boundary(prefix, at) {
        return None;
    }
    let query = &prefix[at + 1..];
    if query.starts_with('[') || query.chars().any(char::is_whitespace) {
        return None;
    }
    let end = draft[at..]
        .find(char::is_whitespace)
        .map_or(draft.len(), |offset| at + offset);
    Some(Trigger {
        kind: TriggerKind::File,
        start: at,
        end,
        query: query.to_owned(),
    })
}

fn mention_boundary(text: &str, at: usize) -> bool {
    at == 0
        || text[..at]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_whitespace() || matches!(ch, '(' | '[' | '{' | ',' | ';' | ':'))
}

fn byte_at_char(text: &str, index: usize) -> Option<usize> {
    if index == text.chars().count() {
        return Some(text.len());
    }
    text.char_indices().nth(index).map(|(byte, _)| byte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pi::commands::{Command, Source};

    fn command(name: &str) -> Command {
        Command {
            name: name.into(),
            description: String::new(),
            source: Source::Prompt,
            scope: "User",
            origin: None,
        }
    }

    #[test]
    fn identifies_slash_only_at_draft_start_and_at_at_cursor() {
        assert_eq!(
            active_trigger("  /skill:des", 12).unwrap().query,
            "skill:des"
        );
        assert!(active_trigger("Explain /settings", 17).is_none());
        assert_eq!(
            active_trigger("Check @src/mai", 14).unwrap().query,
            "src/mai"
        );
        assert!(active_trigger("mail user@example.test", 24).is_none());
        assert!(active_trigger("@[", 2).is_none());
    }

    #[test]
    fn selection_replaces_only_the_query_and_preserves_surrounding_draft() {
        let state = ComposerAutocomplete {
            active: active_trigger("/dep later", 4),
            ..Default::default()
        };
        let commands = [command("deploy"), command("delete")];
        let (draft, cursor) = state.replacement("/dep later", &commands, 0).unwrap();
        assert_eq!(draft, "/deploy later");
        assert_eq!(&draft[..byte_at_char(&draft, cursor).unwrap()], "/deploy ");
    }

    #[test]
    fn empty_unicode_and_middle_of_token_cursors_are_safe() {
        for draft in ["", " ", "😀", "é", "  😀 ghi chú", "/cmd argument"] {
            for cursor in 0..=draft.chars().count() {
                let byte = byte_at_char(draft, cursor).unwrap();
                let _ = active_trigger(draft, byte);
            }
        }
        let draft = "😀 đọc @src/old.rs suffix";
        let cursor = draft.find("old").unwrap() + 1;
        let state = ComposerAutocomplete {
            active: active_trigger(draft, cursor),
            filtered_files: vec!["src/mới.rs".into()],
            ..Default::default()
        };
        let (output, caret) = state.replacement(draft, &[], 0).unwrap();
        assert_eq!(output, "😀 đọc @[\"src/mới.rs\"] suffix");
        assert_eq!(
            &output[..byte_at_char(&output, caret).unwrap()],
            "😀 đọc @[\"src/mới.rs\"] "
        );
    }

    #[test]
    fn selection_survives_frames_escape_stays_closed_and_workspace_resets() {
        let mut state = ComposerAutocomplete::default();
        let now = Instant::now();
        state.set_workspace("one", Path::new("fixture"));
        state.observe("/", Some(1), false, now);
        state.move_selection(true, 3);
        state.set_workspace("one", Path::new("fixture"));
        state.observe("/", Some(1), false, now);
        assert_eq!(state.selected(), 1);
        state.dismiss();
        state.observe("/", Some(1), false, now);
        assert!(!state.open);
        state.observe("/s", Some(2), false, now);
        assert!(state.open);
        state.set_workspace("two", Path::new("fixture"));
        assert!(!state.open);
        assert!(matches!(state.file_status(), IndexStatus::Idle));
    }

    #[test]
    fn ime_commit_frame_keeps_its_own_enter() {
        use eframe::egui::{Event, ImeEvent};
        let mut state = ComposerAutocomplete::default();
        assert!(state.ime_owns_keys(&[Event::Ime(ImeEvent::Preedit("tiế".into()))]));
        assert!(state.ime_owns_keys(&[]));
        assert!(state.ime_owns_keys(&[Event::Ime(ImeEvent::Commit("tiếng".into()))]));
        assert!(!state.ime_owns_keys(&[]));
    }

    fn draw(
        app: &mut super::super::HarnessApp,
        ctx: &eframe::egui::Context,
        events: Vec<eframe::egui::Event>,
        focus: bool,
    ) -> eframe::egui::Id {
        use eframe::egui;
        let mut id = egui::Id::NULL;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(860.0, 620.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    id = ui.make_persistent_id(("message-draft", &app.sessions[app.active].id));
                    if focus {
                        ui.memory_mut(|m| m.request_focus(id));
                    }
                    app.composer(ui);
                });
            },
        );
        id
    }

    fn key(key: eframe::egui::Key) -> eframe::egui::Event {
        eframe::egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::NONE,
        }
    }

    #[test]
    fn composer_keyboard_completion_keeps_focus_arguments_and_never_sends() {
        use eframe::egui;
        for dark in [false, true] {
            let ctx = egui::Context::default();
            crate::theme::load_font(&ctx);
            let mut app = super::super::HarnessApp::live(&ctx);
            app.dark = dark;
            crate::theme::apply(&ctx, dark);
            app.live.commands = vec![command("deploy"), command("delete")];
            app.live.commands_loaded = true;
            app.live.read_only = false;
            draw(&mut app, &ctx, vec![], true);
            draw(&mut app, &ctx, vec![egui::Event::Text("/de".into())], true);
            assert!(app.autocomplete.open);
            draw(&mut app, &ctx, vec![key(egui::Key::ArrowDown)], true);
            let id = draw(&mut app, &ctx, vec![key(egui::Key::Enter)], true);
            assert_eq!(app.sessions[0].draft, "/delete ");
            assert!(!app.autocomplete.open);
            assert!(ctx.memory(|m| m.has_focus(id)));
            assert_eq!(
                egui::text_edit::TextEditState::load(&ctx, id)
                    .unwrap()
                    .cursor
                    .char_range()
                    .unwrap()
                    .primary
                    .index,
                8
            );
            assert!(app.running.is_none());
            assert!(app.attachment_send.is_none());
            draw(
                &mut app,
                &ctx,
                vec![egui::Event::Text("tiếng Việt".into())],
                true,
            );
            assert_eq!(app.sessions[0].draft, "/delete tiếng Việt");
        }
    }

    #[test]
    fn file_completion_uses_json_string_for_paths_with_spaces() {
        let state = ComposerAutocomplete {
            active: active_trigger("Read @src/mai", "Read @src/mai".len()),
            filtered_files: vec!["src/my file.rs".into()],
            ..Default::default()
        };
        let (draft, _) = state.replacement("Read @src/mai", &[], 0).unwrap();
        assert_eq!(draft, "Read @[\"src/my file.rs\"] ");
    }
}
