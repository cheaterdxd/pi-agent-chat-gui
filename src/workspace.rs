//! GUI-owned workspace metadata. Never serialize PI state, history, queues or credentials.
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) mod storage;
#[cfg(test)]
pub(crate) mod tests;

pub(crate) const VERSION: u32 = 3;
pub(crate) const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// Persisted identity, independent of a vector index or a PI session filename.
/// Time + process + an atomic counter; uniqueness is also checked when loading.
pub(crate) fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "gui-{time:x}-{:x}-{:x}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub dark: bool,
    pub sidebar_open: bool,
    pub pi_path: String,
    pub read_only: bool,
    pub skip_project: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Project {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub default_profile: String,
    pub last_session: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Session {
    pub id: String,
    pub project: String,
    pub title: String,
    pub title_locked: bool,
    pub folder: String,
    pub profile: String,
    pub pi_file: Option<String>,
    pub draft: String,
    pub recovered: Vec<String>,
    pub pinned: bool,
    pub archived: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub version: u32,
    pub revision: u64,
    pub projects: Vec<Project>,
    pub sessions: Vec<Session>,
    pub active_session: String,
    pub settings: Settings,
}

#[derive(Debug)]
pub(crate) enum DecodeError {
    Invalid(String),
    Unsupported(String),
}
impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) | Self::Unsupported(message) => f.write_str(message),
        }
    }
}

impl Snapshot {
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let invalid = |error: serde_json::Error| DecodeError::Invalid(error.to_string());
        let mut value: serde_json::Value = serde_json::from_slice(bytes).map_err(invalid)?;
        match value.get("version").and_then(serde_json::Value::as_u64) {
            Some(version @ (1 | 2)) => {
                let sessions = value.get_mut("sessions").and_then(serde_json::Value::as_array_mut)
                    .ok_or_else(|| DecodeError::Invalid("Missing legacy workspace sessions.".into()))?;
                for session in sessions {
                    let session = session.as_object_mut().ok_or_else(|| DecodeError::Invalid("Invalid legacy workspace session.".into()))?;
                    if session.contains_key("title_locked") {
                        return Err(DecodeError::Invalid("Legacy session contains unsupported title metadata.".into()));
                    }
                    if version == 1 {
                        if session.contains_key("pinned") || session.contains_key("archived") {
                            return Err(DecodeError::Invalid("Version 1 session contains unsupported metadata.".into()));
                        }
                        session.insert("pinned".into(), false.into());
                        session.insert("archived".into(), false.into());
                    }
                    let locked = session.get("title").and_then(serde_json::Value::as_str) != Some("New session")
                        || session.get("pi_file").is_some_and(serde_json::Value::is_string);
                    session.insert("title_locked".into(), locked.into());
                }
                value["version"] = VERSION.into();
            }
            Some(version) if version == u64::from(VERSION) => {}
            Some(_) => return Err(DecodeError::Unsupported("Unsupported GUI workspace version. Original files have been left untouched; use a compatible app or restore a known backup.".into())),
            None => return Err(DecodeError::Invalid("Missing or invalid GUI workspace version.".into())),
        }
        let snapshot: Self = serde_json::from_value(value).map_err(invalid)?;
        snapshot.validate().map_err(DecodeError::Invalid)?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != VERSION || self.revision == u64::MAX {
            return Err("Unsupported workspace version or exhausted revision.".into());
        }
        if self.projects.is_empty()
            || self.projects.len() > 1024
            || self.sessions.is_empty()
            || self.sessions.len() > 10_000
        {
            return Err("Workspace must contain 1–1024 projects and 1–10000 sessions.".into());
        }
        let valid_id = |id: &str| {
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        let text = |s: &str, max: usize| s.len() <= max && !s.contains('\0');
        let folder = |s: &str| text(s, 131_072) && Path::new(s).is_absolute();
        let mut ids = HashSet::new();
        for project in &self.projects {
            if !valid_id(&project.id)
                || !ids.insert(&project.id)
                || !text(&project.name, 4096)
                || project.name.trim().is_empty()
                || !folder(&project.folder)
                || !text(&project.default_profile, 4096)
            {
                return Err(
                    "Invalid or duplicate project metadata; nothing was restored partially.".into(),
                );
            }
        }
        let projects: HashSet<_> = self.projects.iter().map(|p| p.id.as_str()).collect();
        let mut sessions = HashMap::new();
        for session in &self.sessions {
            if !valid_id(&session.id)
                || !ids.insert(&session.id)
                || !projects.contains(session.project.as_str())
                || !text(&session.title, 4096)
                || !folder(&session.folder)
                || !text(&session.profile, 4096)
                || session.recovered.len() > 1024
                || session.pi_file.as_deref().is_some_and(|s| !folder(s))
            {
                return Err("Invalid session ID, reference, path or draft size; nothing was restored partially.".into());
            }
            if !text(&session.draft, MAX_TEXT_BYTES)
                || session.recovered.iter().any(|s| !text(s, MAX_TEXT_BYTES))
            {
                return Err(format!(
                    "Draft or recovered input in session '{}' exceeds 1 MiB or contains a NUL character. Text stays in memory; shorten or copy it before retrying the save.",
                    session.title
                ));
            }
            sessions.insert(session.id.as_str(), session.project.as_str());
        }
        if !sessions.contains_key(self.active_session.as_str())
            || self
                .projects
                .iter()
                .any(|p| sessions.get(p.last_session.as_str()) != Some(&p.id.as_str()))
        {
            return Err(
                "Active/last session does not belong to the saved workspace/project.".into(),
            );
        }
        if !text(&self.settings.pi_path, 131_072) {
            return Err("Invalid PI executable selector.".into());
        }
        Ok(())
    }
}

/// Optional explicit directory supports portable use and isolated review without
/// replacing LOCALAPPDATA or touching the real workspace. Demo ignores storage.
pub(crate) fn data_directory(args: &[String]) -> Result<PathBuf, String> {
    let mut directory = None;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--gui-data-dir" {
            index += 1;
            let path = args
                .get(index)
                .filter(|s| !s.starts_with("--"))
                .ok_or("--gui-data-dir needs an absolute directory path.")?;
            if directory.is_some() || !Path::new(path).is_absolute() {
                return Err("Use one absolute --gui-data-dir path.".into());
            }
            directory = Some(PathBuf::from(path));
        }
        index += 1;
    }
    directory.or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("PI-GUI").join("gui")))
        .filter(|p| p.is_absolute())
        .ok_or_else(|| "GUI data directory unavailable. Set LOCALAPPDATA or use --gui-data-dir with an absolute path.".into())
}
