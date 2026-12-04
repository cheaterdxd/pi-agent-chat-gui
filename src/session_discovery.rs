//! Explicit, bounded, read-only PI session discovery. Never starts PI or writes its files.
use eframe::egui;
use serde_json::Value;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
};

#[cfg(test)]
mod tests;

const WINDOW: usize = 64 * 1024;
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;
const MAX_RESULTS: usize = 2_000;

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub path: String,
    pub folder: String,
    pub title: String,
    pub timestamp: String,
    pub linked: bool,
}
#[derive(Default)]
pub(crate) struct Report {
    pub candidates: Vec<Candidate>,
    pub skipped: usize,
    pub limited: bool,
    pub warnings: Vec<String>,
}

pub(crate) struct Job {
    receive: Receiver<Report>,
    cancel: Arc<AtomicBool>,
}
impl Job {
    pub fn start(
        roots: Vec<PathBuf>,
        linked: Vec<String>,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        let (send, receive) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        std::thread::Builder::new()
            .name("pi-session-discovery".into())
            .spawn(move || {
                let report = scan(&roots, &linked, &stopped);
                if !stopped.load(Ordering::Relaxed) {
                    let _ = send.send(report);
                    ctx.request_repaint();
                }
            })
            .map_err(|error| format!("Cannot start session discovery: {error}"))?;
        Ok(Self { receive, cancel })
    }
    pub fn poll(&self) -> Option<Report> {
        match self.receive.try_recv() {
            Ok(report) => Some(report),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Report {
                warnings: vec!["Session discovery ended unexpectedly. Try scanning again.".into()],
                ..Report::default()
            }),
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        // No join or filesystem work on the UI thread.
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub(crate) fn path_key(path: &str) -> String {
    let unc;
    let path = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        unc = format!(r"\\{rest}");
        unc.as_str()
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(path)
    };
    let path = path.replace('\\', "/");
    let path = path.trim_end_matches('/');
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.into()
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}
fn expand(path: PathBuf) -> PathBuf {
    if path == Path::new("~") {
        return home().unwrap_or(path);
    }
    if let Ok(suffix) = path.strip_prefix("~")
        && let Some(home) = home()
    {
        return home.join(suffix);
    }
    path
}

/// These locations are hints for the installed PI layout, not a portable-PI claim.
/// A custom directory remains available for other installations.
pub(crate) fn default_roots() -> Vec<PathBuf> {
    let mut roots = vec![crate::pi::launcher::session_directory()];
    if let Some(agent) = std::env::var_os("PI_CODING_AGENT_DIR")
        .map(PathBuf::from)
        .map(expand)
    {
        roots.push(agent.join("sessions"));
    } else if let Some(home) = home() {
        roots.push(home.join(".pi/agent/sessions"));
    }
    if let Some(root) = std::env::var_os("PI_CODING_AGENT_SESSION_DIR")
        .map(PathBuf::from)
        .map(expand)
    {
        roots.push(root);
    }
    roots.retain(|root| root.is_absolute());
    roots
}

fn canonical_key(path: &Path) -> Option<String> {
    fs::canonicalize(path)
        .ok()
        .map(|path| path_key(&path.to_string_lossy()))
}

fn scan(roots: &[PathBuf], linked: &[String], cancel: &AtomicBool) -> Report {
    let mut report = Report::default();
    let linked: HashSet<_> = linked
        .iter()
        .take_while(|_| !cancel.load(Ordering::Relaxed))
        .map(|path| canonical_key(Path::new(path)).unwrap_or_else(|| path_key(path)))
        .collect();
    let mut visited = HashSet::new();
    let mut stack: Vec<_> = roots.iter().rev().map(|path| (path.clone(), 0)).collect();
    let mut entries = 0;
    let mut budget = MAX_BYTES;
    'scan: while let Some((directory, depth)) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !directory.is_absolute() {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(&directory) else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            continue;
        }
        let Some(key) = canonical_key(&directory) else {
            continue;
        };
        if !visited.insert(key) {
            continue;
        }
        let children = match fs::read_dir(&directory) {
            Ok(children) => children,
            Err(error) => {
                if report.warnings.len() < 8 {
                    report
                        .warnings
                        .push(format!("Cannot read {}: {error}", directory.display()));
                } else {
                    report.limited = true;
                }
                continue;
            }
        };
        for child in children {
            if cancel.load(Ordering::Relaxed) {
                break 'scan;
            }
            entries += 1;
            if entries > MAX_ENTRIES
                || report.candidates.len() >= MAX_RESULTS
                || budget < WINDOW * 2
            {
                report.limited = true;
                break 'scan;
            }
            let Ok(child) = child else {
                report.skipped += 1;
                continue;
            };
            let Ok(kind) = child.file_type() else {
                report.skipped += 1;
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            let path = child.path();
            if kind.is_dir() {
                if depth < 2 {
                    stack.push((path, depth + 1));
                } else {
                    report.limited = true;
                }
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
            {
                match inspect(&path, &mut budget) {
                    Some(mut candidate) => {
                        candidate.linked = linked.contains(&path_key(&candidate.path));
                        // Overlapping source directories and aliases must not produce duplicate imports.
                        if visited.insert(path_key(&candidate.path)) {
                            report.candidates.push(candidate);
                        }
                    }
                    None => report.skipped += 1,
                }
            }
        }
    }
    report.candidates.sort_by(|a, b| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| a.path.cmp(&b.path))
    });
    report
}

fn valid_text(text: &str, max: usize) -> bool {
    !text.is_empty() && text.len() <= max && !text.contains('\0')
}
fn short_title(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|character| !character.is_control())
        .take(120)
        .collect()
}

fn inspect(path: &Path, budget: &mut usize) -> Option<Candidate> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut prefix = vec![0; (length.min(WINDOW as u64)) as usize];
    file.read_exact(&mut prefix).ok()?;
    *budget = budget.saturating_sub(prefix.len());
    let text = std::str::from_utf8(&prefix).ok().or_else(|| {
        // The bounded prefix may end in a UTF-8 character or a partial message.
        let end = prefix.iter().rposition(|byte| *byte == b'\n')?;
        std::str::from_utf8(&prefix[..end]).ok()
    })?;
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.trim().is_empty());
    let header: Value = serde_json::from_str(lines.next()?).ok()?;
    if header["type"] != "session"
        || header
            .get("version")
            .is_some_and(|version| !matches!(version.as_u64(), Some(1..=3)))
    {
        return None;
    }
    let folder = header["cwd"].as_str()?;
    let timestamp = header["timestamp"].as_str()?;
    if !valid_text(folder, 131_072)
        || !Path::new(folder).is_absolute()
        || !valid_text(header["id"].as_str()?, 4096)
        || !valid_text(timestamp, 128)
    {
        return None;
    }
    let canonical = fs::canonicalize(path).ok()?;
    let raw = canonical.to_string_lossy();
    let path = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        crate::pi::launcher::display_path(&canonical)
    };
    if !valid_text(&path, 131_072) {
        return None;
    }
    let mut title = None;
    let mut name = None;
    let mut metadata = |line: &str| {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if record["type"] == "session_info" {
            name = record["name"]
                .as_str()
                .map(short_title)
                .filter(|name| !name.is_empty());
        } else if title.is_none()
            && record["type"] == "message"
            && record["message"]["role"] == "user"
        {
            let content = &record["message"]["content"];
            let text = content.as_str().or_else(|| {
                content.as_array()?.iter().find_map(|block| {
                    (block["type"] == "text")
                        .then(|| block["text"].as_str())
                        .flatten()
                })
            });
            title = text.map(short_title).filter(|text| !text.is_empty());
        }
    };
    for line in lines {
        metadata(line);
    }
    if length > prefix.len() as u64 {
        let start = length
            .saturating_sub(WINDOW as u64)
            .max(prefix.len() as u64);
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut tail = vec![0; (length - start) as usize];
        file.read_exact(&mut tail).ok()?;
        *budget = budget.saturating_sub(tail.len());
        // Ignore the partial first line. Tail names are best-effort metadata only.
        if let Some(start) = tail.iter().position(|byte| *byte == b'\n') {
            for line in String::from_utf8_lossy(&tail[start + 1..]).lines() {
                metadata(line);
            }
        }
    }
    Some(Candidate {
        path,
        folder: folder.into(),
        title: name
            .or(title)
            .unwrap_or_else(|| format!("PI session · {timestamp}")),
        timestamp: timestamp.into(),
        linked: false,
    })
}
