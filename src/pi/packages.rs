//! PI 1.10 package declarations. No package code or package manager runs here.
#[cfg(test)]
mod tests;
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, &'static str>;
const LIMIT: usize = 1024 * 1024;
const INVALID: &str = "Invalid PI settings or package list. Check settings.json before retrying.";
const CONFLICT: &str = "Settings changed outside PI GUI. Review the change again.";
const IO: &str = "Cannot access PI settings. Check the folder and file permissions.";

#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    pub owner: String,
    pub file: PathBuf,
    pub project: bool,
}
impl Target {
    pub fn new(owner: String, cwd: &str, project: bool) -> Option<Self> {
        let root = if project {
            Path::new(cwd).join(".pi")
        } else if let Some(dir) = std::env::var_os("PI_CODING_AGENT_DIR") {
            PathBuf::from(dir)
        } else {
            std::env::home_dir()?.join(".pi/agent")
        };
        root.is_absolute().then(|| Self {
            owner,
            file: root.join("settings.json"),
            project,
        })
    }
}

#[derive(Deserialize)]
struct Settings<'a> {
    #[serde(default, borrow, deserialize_with = "present")]
    packages: Option<&'a RawValue>,
}
fn present<'a, D: Deserializer<'a>>(d: D) -> std::result::Result<Option<&'a RawValue>, D::Error> {
    <&RawValue>::deserialize(d).map(Some)
}

// Splice only the array, retaining unrelated fields, numeric precision and formatting.
fn edit(input: &str, folder: &str, remove: bool) -> Result<String> {
    if !input.trim_start().starts_with('{') {
        return Err(INVALID);
    }
    let settings: Settings = serde_json::from_str(input).map_err(|_| INVALID)?;
    let mut output = input.to_owned();
    let entries: Vec<&RawValue> = match settings.packages {
        Some(raw) => serde_json::from_str(raw.get()).map_err(|_| INVALID)?,
        None => vec![],
    };
    let mut kept = Vec::new();
    for entry in &entries {
        let value: serde_json::Value = serde_json::from_str(entry.get()).map_err(|_| INVALID)?;
        let source = value
            .as_str()
            .or_else(|| value.get("source")?.as_str())
            .filter(|s| !s.is_empty())
            .ok_or(INVALID)?;
        if Path::new(source) == Path::new(folder) {
            if !remove {
                return Err("This folder is already declared in this scope.");
            }
            if !value.is_string() {
                return Err("Use PI config for filtered package declarations.");
            }
            continue;
        }
        kept.push(entry.get());
    }
    if remove && kept.len() + 1 != entries.len() {
        return Err(
            "Expected one matching absolute folder declaration. Check the path or use PI config.",
        );
    }
    let encoded = serde_json::to_string(folder).map_err(|_| INVALID)?;
    if !remove {
        kept.push(&encoded);
    }
    let array = format!("[{}]", kept.join(", "));
    if let Some(raw) = settings.packages {
        let start = raw.get().as_ptr() as usize - input.as_ptr() as usize;
        output.replace_range(start..start + raw.get().len(), &array);
    } else {
        let end = input.rfind('}').ok_or(INVALID)?;
        let comma = if input[..end].trim_end().ends_with('{') {
            ""
        } else {
            ","
        };
        output.insert_str(end, &format!("{comma}\n  \"packages\": {array}\n"));
    }
    if output.len() > LIMIT {
        return Err("Settings exceed the 1 MiB limit.");
    }
    Ok(output)
}

fn check_path(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err(IO);
    }
    for p in path.ancestors() {
        match fs::symlink_metadata(p) {
            Ok(meta) => {
                #[cfg(windows)]
                let linked = {
                    use std::os::windows::fs::MetadataExt;
                    meta.file_attributes() & 0x400 != 0
                };
                #[cfg(not(windows))]
                let linked = meta.is_symlink();
                if linked {
                    return Err("Use a direct path without links or junctions.");
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(IO),
        }
    }
    Ok(())
}
fn read(path: &Path) -> Result<Option<String>> {
    check_path(path)?;
    let file = match fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        result => result.map_err(|_| IO)?,
    };
    if !file.metadata().map_err(|_| IO)?.is_file() {
        return Err(IO);
    }
    let mut input = String::new();
    file.take(LIMIT as u64 + 1)
        .read_to_string(&mut input)
        .map_err(|_| IO)?;
    if input.len() > LIMIT {
        return Err("Settings exceed the 1 MiB limit.");
    }
    Ok(Some(input))
}

#[derive(Clone)]
pub struct Change {
    pub target: Target,
    pub folder: String,
    pub remove: bool,
    pub restoring: bool,
    before: Option<String>,
    after: Option<String>,
}
impl Change {
    pub fn review(target: Target, folder: String, remove: bool) -> Result<Self> {
        let path = Path::new(&folder);
        if !path.is_absolute()
            || folder.chars().any(char::is_control)
            || folder.trim() != folder
            || folder.len() > 2048
            || path
                .components()
                .any(|c| c == std::path::Component::ParentDir)
        {
            return Err("Enter a full local folder path without parent references.");
        }
        if !remove {
            check_path(path)?;
            if !path.is_dir() {
                return Err("Package folder does not exist.");
            }
        }
        let before = read(&target.file)?;
        let after = Some(edit(before.as_deref().unwrap_or("{}"), &folder, remove)?);
        Ok(Self {
            target,
            folder,
            remove,
            restoring: false,
            before,
            after,
        })
    }
    pub fn apply(mut self) -> Result<Option<Self>> {
        let path = &self.target.file;
        let verify = || {
            if read(path)? == self.before {
                Ok(())
            } else {
                Err(CONFLICT)
            }
        };
        verify()?;
        if !self.restoring && !self.remove {
            check_path(Path::new(&self.folder))?;
            if !Path::new(&self.folder).is_dir() {
                return Err("The selected package folder is no longer available.");
            }
        }
        if let Some(content) = &self.after {
            let parent = path.parent().ok_or(IO)?;
            if !parent.exists() {
                fs::create_dir(parent).map_err(|_| IO)?;
            }
            check_path(parent)?;
            let stage = parent.join(format!(".settings.pi-gui-{}.tmp", std::process::id()));
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&stage).map_err(|_| IO)?;
            let result: Result<()> = (|| {
                file.write_all(content.as_bytes())
                    .and_then(|_| file.sync_all())
                    .map_err(|_| IO)?;
                drop(file);
                verify()?;
                if self.before.is_none() {
                    fs::hard_link(&stage, path).map_err(|_| CONFLICT)?;
                    let _ = fs::remove_file(&stage);
                } else {
                    fs::rename(&stage, path).map_err(|_| IO)?;
                }
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(stage);
            }
            result?;
        } else {
            fs::remove_file(path).map_err(|_| IO)?;
        }
        if self.restoring {
            return Ok(None);
        }
        std::mem::swap(&mut self.before, &mut self.after);
        self.restoring = true;
        Ok(Some(self))
    }
}
