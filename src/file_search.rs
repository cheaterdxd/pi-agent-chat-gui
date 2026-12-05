use crate::pi::MAX_JSONL_RECORD_BYTES;
use std::{
    collections::{HashSet, VecDeque},
    fs::{self, File, Metadata, OpenOptions},
    io::Read,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};

const MAX_ENTRIES: usize = 20_000;
const MAX_FILES: usize = 5_000;
const MAX_DEPTH: usize = 8;
pub const MAX_ATTACHMENTS: usize = 8;
pub const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;
// Leave room for final request metadata; Bridge validates the complete record before enqueue.
const RPC_ENVELOPE_HEADROOM_BYTES: usize = 1024;
const SKIP_DIRECTORIES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "dist",
    "build",
];

#[derive(Clone, Debug)]
pub struct IndexedFile {
    pub relative: String,
    folded: String,
    basename_folded: String,
    depth: usize,
}

#[derive(Debug)]
pub struct IndexResult {
    pub files: Vec<IndexedFile>,
    pub truncated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum IndexStatus {
    #[default]
    Idle,
    Loading,
    Ready {
        truncated: bool,
    },
    Failed(String),
}

struct Job {
    cancelled: Arc<AtomicBool>,
    receiver: Receiver<Result<IndexResult, String>>,
}

/// Runtime-only bounded index. It is reset on session/workspace changes and never
/// written to the GUI workspace file.
#[derive(Default)]
pub struct FileIndex {
    identity: Option<(String, PathBuf)>,
    status: IndexStatus,
    files: Vec<IndexedFile>,
    job: Option<Job>,
}

impl FileIndex {
    pub fn set_workspace(&mut self, session_id: &str, folder: &Path) {
        let identity = (session_id.to_owned(), folder.to_owned());
        if self.identity.as_ref() == Some(&identity) {
            return;
        }
        self.cancel();
        self.identity = Some(identity);
        self.status = IndexStatus::Idle;
        self.files.clear();
    }

    pub fn refresh(&mut self) {
        self.cancel();
        self.files.clear();
        self.status = IndexStatus::Idle;
        self.start();
    }

    pub fn status(&self) -> &IndexStatus {
        &self.status
    }

    pub fn start(&mut self) {
        if !matches!(self.status, IndexStatus::Idle | IndexStatus::Failed(_)) {
            return;
        }
        let Some((_, root)) = self.identity.clone() else {
            self.status =
                IndexStatus::Failed("No working folder is available for file search.".into());
            return;
        };
        self.cancel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let result = scan_workspace(&root, &worker_cancelled);
            if !worker_cancelled.load(Ordering::Acquire) {
                let _ = sender.try_send(result);
            }
        });
        self.job = Some(Job {
            cancelled,
            receiver,
        });
        self.status = IndexStatus::Loading;
    }

    /// Poll is non-blocking. Completion is generation-scoped by dropping/cancelling
    /// the prior job whenever the bound session or cwd changes.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };
        match job.receiver.try_recv() {
            Ok(Ok(result)) => {
                self.job = None;
                self.files = result.files;
                self.status = IndexStatus::Ready {
                    truncated: result.truncated,
                };
                true
            }
            Ok(Err(error)) => {
                self.job = None;
                self.status = IndexStatus::Failed(error);
                true
            }
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.status =
                    IndexStatus::Failed("File search stopped before it completed.".into());
                true
            }
            Err(TryRecvError::Empty) => false,
        }
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&IndexedFile> {
        let query = query.trim().replace('\\', "/").to_lowercase();
        let mut ranked = self
            .files
            .iter()
            .enumerate()
            .filter_map(|(index, file)| {
                let rank = if query.is_empty() {
                    3
                } else if file.folded.starts_with(&query) {
                    0
                } else if file.basename_folded.starts_with(&query) {
                    1
                } else if file.folded.contains(&query) {
                    2
                } else {
                    return None;
                };
                Some((rank, file.depth, file.folded.as_str(), index, file))
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| (a.0, a.1, a.2, a.3).cmp(&(b.0, b.1, b.2, b.3)));
        ranked.into_iter().take(limit).map(|row| row.4).collect()
    }

    fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancelled.store(true, Ordering::Release);
        }
    }
}

impl Drop for FileIndex {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub struct ResolveJob {
    cancelled: Arc<AtomicBool>,
    receiver: Receiver<Result<String, String>>,
    completed: bool,
}

impl ResolveJob {
    pub fn start(root: PathBuf, draft: String) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let result = resolve_prompt_cancelable(&root, &draft, &worker_cancelled);
            if !worker_cancelled.load(Ordering::Acquire) {
                let _ = sender.try_send(result);
            }
        });
        Self {
            cancelled,
            receiver,
            completed: false,
        }
    }

    pub fn poll(&mut self) -> Option<Result<String, String>> {
        if self.completed {
            return None;
        }
        match self.receiver.try_recv() {
            Ok(result) => {
                self.completed = true;
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.completed = true;
                Some(Err(
                    "File attachment preparation stopped unexpectedly.".into()
                ))
            }
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Drop for ResolveJob {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn scan_workspace(root: &Path, cancelled: &AtomicBool) -> Result<IndexResult, String> {
    let root = fs::canonicalize(root)
        .map_err(|_| "The session working folder is unavailable.".to_owned())?;
    if !root.is_dir() {
        return Err("The session working folder is not a directory.".into());
    }
    let mut dirs = VecDeque::from([(root.clone(), 0_usize)]);
    let mut visited = HashSet::new();
    visited.insert(root.clone());
    let mut files = Vec::new();
    let mut entries = 0_usize;
    let mut truncated = false;

    while let Some((directory, depth)) = dirs.pop_front() {
        if cancelled.load(Ordering::Acquire) {
            return Err("File search was cancelled.".into());
        }
        let read_dir = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) if directory == root => {
                return Err("The session working folder cannot be read.".into());
            }
            Err(_) => {
                truncated = true;
                continue;
            }
        };
        let mut children = Vec::new();
        for entry in read_dir {
            if cancelled.load(Ordering::Acquire) {
                return Err("File search was cancelled.".into());
            }
            if entries >= MAX_ENTRIES {
                truncated = true;
                break;
            }
            entries += 1;
            if let Ok(entry) = entry {
                children.push(entry);
            }
        }
        children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
        for entry in children {
            if cancelled.load(Ordering::Acquire) {
                return Err("File search was cancelled.".into());
            }
            let name = entry.file_name();
            let Some(name_text) = name.to_str() else {
                continue;
            };
            if name_text.chars().any(char::is_control) {
                continue;
            }
            let child = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink()
                || fs::symlink_metadata(&child).map_or(true, |metadata| is_link(&metadata))
            {
                continue;
            }
            if file_type.is_dir() {
                if depth >= MAX_DEPTH
                    || SKIP_DIRECTORIES
                        .iter()
                        .any(|skip| name_text.eq_ignore_ascii_case(skip))
                {
                    continue;
                }
                let Ok(canonical) = fs::canonicalize(&child) else {
                    continue;
                };
                if !canonical.starts_with(&root) || !visited.insert(canonical.clone()) {
                    continue;
                }
                dirs.push_back((canonical, depth + 1));
            } else if file_type.is_file() {
                let Ok(canonical) = fs::canonicalize(&child) else {
                    continue;
                };
                if !canonical.starts_with(&root) || files.len() >= MAX_FILES {
                    truncated = true;
                    continue;
                }
                let Ok(relative) = canonical.strip_prefix(&root) else {
                    continue;
                };
                let relative = relative.to_string_lossy().replace('\\', "/");
                let basename = relative
                    .rsplit('/')
                    .next()
                    .unwrap_or(&relative)
                    .to_lowercase();
                files.push(IndexedFile {
                    folded: relative.to_lowercase(),
                    depth: relative.matches('/').count(),
                    basename_folded: basename,
                    relative,
                });
            }
        }
        if entries >= MAX_ENTRIES || files.len() >= MAX_FILES {
            truncated = true;
            break;
        }
    }
    files.sort_by(|a, b| {
        a.folded
            .cmp(&b.folded)
            .then_with(|| a.relative.cmp(&b.relative))
    });
    Ok(IndexResult { files, truncated })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedMention {
    pub start: usize,
    pub end: usize,
    pub path: String,
}

/// Mentions inserted by the picker use a JSON-string form (`@["path"]`) so
/// paths containing spaces, quotes, or backslashes remain unambiguous. Only this
/// explicit syntax is expanded to file content; ordinary prose and email-like
/// addresses are left untouched.
pub fn selected_mentions(text: &str) -> Result<Vec<SelectedMention>, String> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index + 2 < bytes.len() {
        if bytes[index] != b'@' || bytes[index + 1] != b'[' || !mention_boundary(text, index) {
            index += 1;
            continue;
        }
        let string_start = index + 2;
        if bytes.get(string_start) != Some(&b'"') {
            index += 2;
            continue;
        }
        let mut cursor = string_start + 1;
        let mut escaped = false;
        let mut closing_quote = None;
        while cursor < bytes.len() {
            match bytes[cursor] {
                b'\\' if !escaped => escaped = true,
                b'"' if !escaped => {
                    closing_quote = Some(cursor);
                    break;
                }
                _ => escaped = false,
            }
            cursor += 1;
        }
        let Some(quote) = closing_quote else {
            return Err("A selected file reference is incomplete. Choose it again from the file suggestions.".into());
        };
        if bytes.get(quote + 1) != Some(&b']') {
            return Err("A selected file reference is incomplete. Restore its closing bracket or remove it.".into());
        }
        let path: String = serde_json::from_str(&text[string_start..=quote]).map_err(|_| {
            "A selected file reference is invalid. Choose it again from the file suggestions."
                .to_owned()
        })?;
        if path.is_empty() || path.chars().any(char::is_control) {
            return Err("A selected file reference is invalid.".into());
        }
        let end = quote + 2;
        found.push(SelectedMention {
            start: index,
            end,
            path,
        });
        index = end;
    }
    if found.len() > MAX_ATTACHMENTS {
        return Err(format!(
            "Attach no more than {MAX_ATTACHMENTS} files to one message."
        ));
    }
    Ok(found)
}

fn mention_boundary(text: &str, at: usize) -> bool {
    if at == 0 {
        return true;
    }
    text[..at]
        .chars()
        .next_back()
        .is_some_and(|ch| ch.is_whitespace() || matches!(ch, '(' | '[' | '{' | ',' | ';' | ':'))
}

#[cfg(test)]
pub fn resolve_prompt(root: &Path, draft: &str) -> Result<String, String> {
    resolve_prompt_cancelable(root, draft, &AtomicBool::new(false))
}

fn resolve_prompt_cancelable(
    root: &Path,
    draft: &str,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let mentions = selected_mentions(draft)?;
    if mentions.is_empty() {
        return Ok(draft.to_owned());
    }
    let root = fs::canonicalize(root)
        .map_err(|_| "The session working folder is unavailable.".to_owned())?;
    let mut total_bytes = 0_usize;
    let mut resolved = Vec::with_capacity(mentions.len());
    for mention in &mentions {
        if cancelled.load(Ordering::Acquire) {
            return Err("File attachment preparation was cancelled.".into());
        }
        let contents = read_selected_file(&root, &mention.path, cancelled)?;
        total_bytes = total_bytes.saturating_add(contents.len());
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(format!(
                "Selected file contents exceed the {MAX_TOTAL_BYTES}-byte message limit."
            ));
        }
        resolved.push(contents);
    }
    let mut output = String::with_capacity(draft.len() + total_bytes);
    let mut copied = 0;
    for (mention, contents) in mentions.iter().zip(resolved) {
        output.push_str(&draft[copied..mention.start]);
        output.push_str("\n\n<attached_file path=\"");
        output.push_str(&xml_escape(&mention.path, true));
        output.push_str("\">\n");
        output.push_str(&xml_escape(&contents, false));
        output.push_str("\n</attached_file>\n\n");
        copied = mention.end;
    }
    output.push_str(&draft[copied..]);
    let encoded = serde_json::to_vec(&serde_json::json!({
        "id": "attachment-size-check",
        "type": "prompt",
        "message": &output,
    }))
    .map_err(|_| "File context could not be serialized safely.".to_owned())?;
    if encoded.len().saturating_add(RPC_ENVELOPE_HEADROOM_BYTES) > MAX_JSONL_RECORD_BYTES {
        return Err(format!(
            "The expanded message would exceed the GUI's {}-byte JSONL record limit.",
            MAX_JSONL_RECORD_BYTES
        ));
    }
    Ok(output)
}

fn read_selected_file(
    root: &Path,
    relative: &str,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    #[cfg(windows)]
    if relative.contains(':') {
        return Err("Drive paths and alternate data streams cannot be attached.".into());
    }
    let portable = relative.replace('\\', "/");
    let path = Path::new(&portable);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("Selected file path must stay inside the session working folder.".into());
    }
    let mut current = root.to_owned();
    let components = path.components().collect::<Vec<_>>();
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current)
            .map_err(|_| format!("Selected file is missing or unreadable: {relative}"))?;
        if is_link(&metadata) {
            return Err(format!(
                "Selected file is a symbolic link and was not attached: {relative}"
            ));
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err(format!(
                "Selected file path is not a regular file: {relative}"
            ));
        }
    }
    let canonical = fs::canonicalize(&current)
        .map_err(|_| format!("Selected file is missing or unreadable: {relative}"))?;
    if !canonical.starts_with(root) || canonical == root {
        return Err("Selected file path leaves the session working folder.".into());
    }
    let metadata = fs::metadata(&canonical)
        .map_err(|_| format!("Selected file is missing or unreadable: {relative}"))?;
    if !metadata.is_file() {
        return Err(format!("Selected path is not a regular file: {relative}"));
    }
    if metadata.len() > MAX_FILE_BYTES as u64 {
        return Err(format!(
            "Selected file exceeds the {MAX_FILE_BYTES}-byte per-file limit: {relative}"
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Deny concurrent writes and replacement for the lifetime of this handle.
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let mut file = options.open(&canonical).map_err(|_| {
        format!("Selected file is missing, unreadable or being modified: {relative}")
    })?;
    validate_opened_path(&file, &canonical, root)?;
    let before_read = file
        .metadata()
        .map_err(|_| format!("Selected file could not be read: {relative}"))?;
    if !before_read.is_file() || before_read.len() > MAX_FILE_BYTES as u64 {
        return Err(format!(
            "Selected file exceeds the {MAX_FILE_BYTES}-byte per-file limit: {relative}"
        ));
    }
    let mut bytes = Vec::with_capacity(before_read.len() as usize);
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("File attachment preparation was cancelled.".into());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|_| format!("Selected file could not be read: {relative}"))?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..count]);
        if bytes.len() > MAX_FILE_BYTES {
            return Err(format!(
                "Selected file exceeds the {MAX_FILE_BYTES}-byte per-file limit: {relative}"
            ));
        }
    }
    let after_read = file
        .metadata()
        .map_err(|_| format!("Selected file could not be read: {relative}"))?;
    let canonical_after_read = fs::canonicalize(&current)
        .map_err(|_| format!("Selected file changed while it was being read: {relative}"))?;
    let metadata_after_read = fs::symlink_metadata(&current)
        .map_err(|_| format!("Selected file changed while it was being read: {relative}"))?;
    if is_link(&metadata_after_read)
        || canonical_after_read != canonical
        || metadata_after_read.len() != after_read.len()
        || metadata_after_read.modified().ok() != after_read.modified().ok()
        || !canonical_after_read.starts_with(root)
        || before_read.len() != after_read.len()
        || before_read.modified().ok() != after_read.modified().ok()
        || bytes.len() as u64 != after_read.len()
    {
        return Err(format!(
            "Selected file changed while it was being read: {relative}"
        ));
    }
    let contents = String::from_utf8(bytes)
        .map_err(|_| format!("Selected file is not UTF-8 text and was not attached: {relative}"))?;
    if contents
        .chars()
        .any(|ch| ch == '\0' || (ch.is_control() && !matches!(ch, '\n' | '\r' | '\t')))
    {
        return Err(format!(
            "Selected file contains binary control data and was not attached: {relative}"
        ));
    }
    Ok(contents)
}

fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

#[cfg(windows)]
fn validate_opened_path(file: &File, expected: &Path, root: &Path) -> Result<(), String> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, io::AsRawHandle},
    };
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut path = vec![0_u16; 32_768];
    // SAFETY: a live File owns the handle; the output buffer has the stated capacity.
    let length = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            path.as_mut_ptr(),
            path.len() as u32,
            0,
        )
    } as usize;
    if length == 0 || length >= path.len() {
        return Err("Cannot verify the selected file's opened path; nothing was attached.".into());
    }
    let actual = PathBuf::from(OsString::from_wide(&path[..length]));
    let actual = normalize_final_windows_path(&actual);
    if !windows_path_matches(&actual, expected, root) {
        return Err("Selected file path changed or leaves the session working folder.".into());
    }
    Ok(())
}

#[cfg(windows)]
fn normalize_final_windows_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_owned()
    }
}

#[cfg(windows)]
fn windows_path_key(path: &Path) -> String {
    let path = normalize_final_windows_path(path);
    let mut key = path.to_string_lossy().replace('/', "\\").to_lowercase();
    while key.len() > 3 && key.ends_with('\\') {
        key.pop();
    }
    key
}

#[cfg(windows)]
fn windows_path_matches(actual: &Path, expected: &Path, root: &Path) -> bool {
    let actual = windows_path_key(actual);
    let expected = windows_path_key(expected);
    let root = windows_path_key(root);
    let contained = actual == root
        || (root.ends_with('\\') && actual.starts_with(&root))
        || actual.starts_with(&format!("{root}\\"));
    actual == expected && contained
}

#[cfg(not(windows))]
fn validate_opened_path(_file: &File, expected: &Path, root: &Path) -> Result<(), String> {
    if fs::canonicalize(expected).is_ok_and(|path| path == expected && path.starts_with(root)) {
        Ok(())
    } else {
        Err("Selected file path changed or leaves the session working folder.".into())
    }
}

fn xml_escape(value: &str, attribute: bool) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        escaped.push_str(match ch {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' if attribute => "&quot;",
            '\'' if attribute => "&apos;",
            _ => {
                escaped.push(ch);
                continue;
            }
        });
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_root() -> PathBuf {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("pi-gui-file-search-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn explicit_json_mentions_parse_and_keep_prose_or_email_untouched() {
        let text = "Contact a@b.example; open @[\"src/a file.rs\"] then @[\"quote\\\"name.txt\"]";
        let mentions = selected_mentions(text).unwrap();
        assert_eq!(mentions.len(), 2);
        assert_eq!(mentions[0].path, "src/a file.rs");
        assert_eq!(mentions[1].path, "quote\"name.txt");
        assert_eq!(
            &text[mentions[0].start..mentions[0].end],
            "@[\"src/a file.rs\"]"
        );
        assert!(selected_mentions("@[\"incomplete").is_err());
    }

    #[test]
    fn resolves_only_utf8_files_inside_root_and_escapes_markup() {
        let root = temp_root();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a file.txt"), "<file>&\n</attached_file>").unwrap();
        let prompt = resolve_prompt(&root, "Check @[\"src/a file.txt\"]").unwrap();
        assert!(prompt.contains("<attached_file path=\"src/a file.txt\">"));
        assert!(prompt.contains("&lt;file&gt;&amp;\n&lt;/attached_file&gt;"));
        assert!(!prompt.contains("@[\"src/a file.txt\"]"));
        assert!(resolve_prompt(&root, "@[\"../outside\"]").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_binary_and_oversized_selected_files() {
        let root = temp_root();
        fs::write(root.join("binary"), [0xff, 0xfe]).unwrap();
        assert!(
            resolve_prompt(&root, "@[\"binary\"]")
                .unwrap_err()
                .contains("UTF-8")
        );
        fs::write(root.join("large"), vec![b'x'; MAX_FILE_BYTES + 1]).unwrap();
        assert!(
            resolve_prompt(&root, "@[\"large\"]")
                .unwrap_err()
                .contains("limit")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn escaped_prompt_is_checked_against_the_final_rpc_record_budget() {
        let root = temp_root();
        fs::write(root.join("one"), vec![b'&'; MAX_FILE_BYTES]).unwrap();
        fs::write(root.join("two"), vec![b'&'; MAX_FILE_BYTES]).unwrap();
        let error = resolve_prompt(&root, "@[\"one\"] @[\"two\"]").unwrap_err();
        assert!(error.contains("JSONL record limit"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_valid_utf8_binary_control_data() {
        let root = temp_root();
        fs::write(root.join("control-data.txt"), b"text\0tail").unwrap();
        assert!(
            resolve_prompt(&root, "@[\"control-data.txt\"]")
                .unwrap_err()
                .contains("binary control")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn worker_disconnect_is_reported_once_and_cancelled_resolution_reads_nothing() {
        let (sender, receiver) = mpsc::sync_channel(1);
        drop(sender);
        let mut job = ResolveJob {
            cancelled: Arc::new(AtomicBool::new(false)),
            receiver,
            completed: false,
        };
        assert!(job.poll().unwrap().is_err());
        assert!(job.poll().is_none());
        let root = temp_root();
        assert!(
            resolve_prompt_cancelable(&root, "@[\"missing\"]", &AtomicBool::new(true))
                .unwrap_err()
                .contains("cancelled")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn count_total_size_and_missing_reference_errors_are_explicit() {
        let root = temp_root();
        fs::write(root.join("data.txt"), vec![b'x'; MAX_FILE_BYTES]).unwrap();
        assert!(
            resolve_prompt(&root, &"@[\"data.txt\"] ".repeat(5))
                .unwrap_err()
                .contains("message limit")
        );
        assert!(
            selected_mentions(&"@[\"data.txt\"] ".repeat(9))
                .unwrap_err()
                .contains("no more than")
        );
        assert!(selected_mentions("@[\"data.txt\"").is_err());
        assert!(
            resolve_prompt(&root, "@[\"missing.txt\"]")
                .unwrap_err()
                .contains("missing")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn final_path_comparison_normalizes_extended_prefix_case_and_root_boundaries() {
        let root = Path::new(r"D:\Projects\demo");
        assert!(windows_path_matches(
            Path::new(r"\\?\D:\Projects\DEMO\src\File.rs"),
            Path::new(r"D:\Projects\demo\src\file.rs"),
            root,
        ));
        assert!(windows_path_matches(
            Path::new(r"D:\Projects\demo"),
            Path::new("d:\\projects\\DEMO\\"),
            root,
        ));
        assert!(!windows_path_matches(
            Path::new(r"D:\Projects\demo-escape\file.rs"),
            Path::new(r"D:\Projects\demo-escape\file.rs"),
            root,
        ));
        assert_eq!(
            normalize_final_windows_path(Path::new(r"\\?\UNC\server\share\folder")),
            PathBuf::from(r"\\server\share\folder"),
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_junction_and_alternate_stream_are_not_attached_or_indexed() {
        let root = temp_root();
        let outside = temp_root();
        fs::write(
            outside.join("private.txt"),
            "synthetic outside-root sentinel",
        )
        .unwrap();
        let junction = root.join("linked");
        let result = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "could not create synthetic junction: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(
            scan_workspace(&root, &AtomicBool::new(false))
                .unwrap()
                .files
                .is_empty()
        );
        assert!(
            resolve_prompt(&root, "@[\"linked/private.txt\"]")
                .unwrap_err()
                .contains("symbolic link")
        );
        assert!(resolve_prompt(&root, "@[\"note.txt:hidden\"]").is_err());
        fs::remove_dir(&junction).unwrap();
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn index_is_bounded_sorted_and_ranks_basename() {
        let root = temp_root();
        fs::create_dir_all(root.join("src/deep")).unwrap();
        fs::write(root.join("src/deep/ReadMe.md"), "x").unwrap();
        fs::write(root.join("z-file.txt"), "x").unwrap();
        let result = scan_workspace(&root, &AtomicBool::new(false)).unwrap();
        assert_eq!(result.files.len(), 2);
        let mut index = FileIndex {
            files: result.files,
            status: IndexStatus::Ready { truncated: false },
            identity: None,
            job: None,
        };
        let names = index
            .search("read", 8)
            .into_iter()
            .map(|file| file.relative.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["src/deep/ReadMe.md"]);
        index.cancel();
        fs::remove_dir_all(root).unwrap();
    }
}
