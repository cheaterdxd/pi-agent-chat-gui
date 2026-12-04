//! One serialized file owner and one bounded, latest-snapshot mailbox.
//! All filesystem work (including startup/recovery) happens on this worker.
use super::{DecodeError, MAX_FILE_BYTES, Snapshot, new_id};
use eframe::egui;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

pub(crate) const FILE_NAME: &str = "workspace.json";

pub(crate) struct Loaded {
    pub snapshot: Option<Snapshot>,
    pub warning: Option<String>,
}
pub(crate) enum Event {
    Loaded(Result<Box<Loaded>, String>),
    Saved(u64),
    Failed { revision: u64, message: String },
}
#[derive(Default)]
struct Mailbox {
    pending: Option<Snapshot>,
    highest_revision: u64,
    stop: bool,
}
pub(crate) struct Worker {
    mailbox: Arc<Mutex<Mailbox>>,
    wake: mpsc::SyncSender<()>,
    events: mpsc::Receiver<Event>,
    thread: Option<JoinHandle<()>>,
}
impl Worker {
    pub fn start(directory: PathBuf, ctx: egui::Context) -> io::Result<Self> {
        Self::start_with(directory, ctx, |_| Ok(()))
    }
    pub(crate) fn start_with(
        directory: PathBuf,
        ctx: egui::Context,
        mut before_write: impl FnMut(&Snapshot) -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let mailbox = Arc::new(Mutex::new(Mailbox::default()));
        let shared = Arc::clone(&mailbox);
        let (wake, receive) = mpsc::sync_channel(1);
        let (send_event, events) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("gui-workspace".into())
            .spawn(move || {
                let notify = |event| {
                    let _ = send_event.send(event);
                    ctx.request_repaint();
                };
                let (mut files, loaded) = match Files::open(&directory) {
                    Ok(value) => value,
                    Err(error) => {
                        notify(Event::Loaded(Err(error)));
                        return;
                    }
                };
                let mut saved = loaded.snapshot.as_ref().map_or(0, |s| s.revision);
                shared.lock().unwrap().highest_revision = saved;
                notify(Event::Loaded(Ok(Box::new(loaded))));
                while receive.recv().is_ok() {
                    loop {
                        let (next, stop) = {
                            let mut mailbox = shared.lock().unwrap();
                            (mailbox.pending.take(), mailbox.stop)
                        };
                        if let Some(snapshot) = next {
                            if snapshot.revision > saved {
                                match before_write(&snapshot).and_then(|()| files.commit(&snapshot))
                                {
                                    Ok(()) => {
                                        saved = snapshot.revision;
                                        notify(Event::Saved(saved));
                                    }
                                    Err(error) => notify(Event::Failed {
                                        revision: snapshot.revision,
                                        message: error.to_string(),
                                    }),
                                }
                            }
                        } else {
                            if stop {
                                return;
                            }
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            mailbox,
            wake,
            events,
            thread: Some(thread),
        })
    }
    pub fn submit(&self, snapshot: Snapshot) {
        let mut mailbox = self.mailbox.lock().unwrap();
        // A delayed caller cannot replace a newer queued snapshot, even after a failed write.
        if !mailbox.stop && snapshot.revision > mailbox.highest_revision {
            mailbox.highest_revision = snapshot.revision;
            mailbox.pending = Some(snapshot);
            let _ = self.wake.try_send(());
        }
    }
    pub fn poll(&self) -> impl Iterator<Item = Event> + '_ {
        self.events.try_iter()
    }
    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.mailbox.lock().unwrap().stop = true;
        let _ = self.wake.try_send(());
        // Normal GUI close already awaited Saved asynchronously. Never join a blocked
        // disk/network operation on the UI thread. The OS also releases the file lock.
        if self.finished()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

pub(super) struct Files {
    directory: PathBuf,
    // Kernel-managed file lock; stale lock files do not prevent restart after a crash.
    _lock: File,
    expected: Option<Vec<u8>>,
}
impl Files {
    pub(super) fn open(directory: &Path) -> Result<(Self, Loaded), String> {
        let open = || -> io::Result<_> {
            fs::create_dir_all(directory)?;
            let lock = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(directory.join("workspace.lock"))?;
            lock.try_lock().map_err(io::Error::from)?;
            Ok(lock)
        };
        let lock = open().map_err(|e| format!("Cannot open/lock GUI workspace at {}: {e}. Existing data was not changed. Check access/free space or close the other app using this directory.", directory.display()))?;
        let path = directory.join(FILE_NAME);
        let primary = read_optional(&path).map_err(|e| {
            format!(
                "Cannot read {}: {e}. Saving is disabled to protect existing data.",
                path.display()
            )
        })?;
        let mut files = Self {
            directory: directory.into(),
            _lock: lock,
            expected: primary.clone(),
        };
        if let Some(bytes) = &primary {
            match Snapshot::decode(bytes) {
                Ok(snapshot) => {
                    return Ok((
                        files,
                        Loaded {
                            snapshot: Some(snapshot),
                            warning: None,
                        },
                    ));
                }
                Err(DecodeError::Unsupported(error)) => return Err(error),
                Err(DecodeError::Invalid(_)) => {}
            }
        }
        let backup_path = directory.join("workspace.json.bak");
        let backup = read_optional(&backup_path).map_err(|e| {
            format!(
                "Cannot read GUI backup {}: {e}. Existing files were left untouched.",
                backup_path.display()
            )
        })?;
        if primary.is_none() && backup.is_none() {
            return Ok((
                files,
                Loaded {
                    snapshot: None,
                    warning: None,
                },
            ));
        }
        let backup = backup.ok_or_else(|| format!("Invalid GUI workspace {} and no backup is available. Files were left untouched and saving is disabled. Restore a known workspace.json or move it aside before reopening; PI conversation files are separate.", path.display()))?;
        let snapshot = Snapshot::decode(&backup).map_err(|error| format!("GUI workspace/backup could not be restored: {error}. Original files were left untouched; restore a known backup before reopening."))?;
        let preserved = if primary.is_some() {
            let quarantine = directory.join(format!("workspace.corrupt-{}.json", new_id()));
            replace(&path, &quarantine, false).map_err(|e| {
                format!("Cannot preserve invalid workspace: {e}. Original data was left untouched.")
            })?;
            Some(quarantine)
        } else {
            None
        };
        // Restore without replacing the good backup with corrupt bytes.
        atomic_write(&path, &backup).map_err(|e| format!("Backup is intact at {} but recovery could not finish: {e}. Check disk/access, then reopen.", backup_path.display()))?;
        files.expected = Some(backup);
        let detail = preserved.map_or_else(
            || "The primary file was missing.".into(),
            |p| format!("Invalid primary preserved at {}.", p.display()),
        );
        Ok((
            files,
            Loaded {
                snapshot: Some(snapshot),
                warning: Some(format!(
                    "Recovered the previous GUI save from {}. {detail} No PI request was replayed.",
                    backup_path.display()
                )),
            },
        ))
    }
    pub(super) fn commit(&mut self, snapshot: &Snapshot) -> io::Result<()> {
        snapshot.validate().map_err(io::Error::other)?;
        let bytes = serde_json::to_vec_pretty(snapshot)?;
        if bytes.len() > MAX_FILE_BYTES {
            return Err(io::Error::other(
                "GUI workspace exceeds 16 MiB. Draft remains in memory; reduce its size before retrying.",
            ));
        }
        let path = self.directory.join(FILE_NAME);
        self.check_expected(&path)?;
        if let Some(previous) = &self.expected {
            atomic_write(&self.directory.join("workspace.json.bak"), previous)?;
        }
        self.check_expected(&path)?;
        atomic_write(&path, &bytes)?;
        self.expected = Some(bytes);
        Ok(())
    }
    fn check_expected(&self, path: &Path) -> io::Result<()> {
        if read_optional(path)? != self.expected {
            return Err(io::Error::other(
                "GUI workspace changed outside this app. Saving paused to protect it; keep/copy your current drafts, then reopen the app to reload it.",
            ));
        }
        Ok(())
    }
}
fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(io::Error::other("GUI data exceeds the 16 MiB read limit"));
    }
    Ok(Some(bytes))
}
fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    // Remove a stale uncommitted temp (or symlink itself); never truncate/follow it.
    match fs::remove_file(&temp) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        replace(&temp, path, true)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
#[cfg(windows)]
fn replace(from: &Path, to: &Path, overwrite: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    let from: Vec<u16> = from.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = to.as_os_str().encode_wide().chain(Some(0)).collect();
    let flags = MOVEFILE_WRITE_THROUGH
        | if overwrite {
            MOVEFILE_REPLACE_EXISTING
        } else {
            0
        };
    // Both names are in the same directory/volume; no cross-volume copy fallback.
    // Windows readers/scanners can briefly deny replacement even with delete sharing.
    // Retry only these access/sharing errors, on the worker, with a finite deadline.
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
    loop {
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if !matches!(error.raw_os_error(), Some(5 | 32 | 33))
            || std::time::Instant::now() >= deadline
        {
            return Err(error);
        }
        thread::sleep(std::time::Duration::from_millis(5));
    }
}
#[cfg(not(windows))]
fn replace(from: &Path, to: &Path, overwrite: bool) -> io::Result<()> {
    if !overwrite && to.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Recovery path already exists",
        ));
    }
    fs::rename(from, to)?;
    if let Some(parent) = to.parent() {
        File::open(parent)?.sync_all()?;
    }
    Ok(())
}
