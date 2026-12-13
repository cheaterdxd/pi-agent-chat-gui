use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command},
};

#[derive(Clone, Debug)]
pub struct Executable {
    pub program: PathBuf,
    pub prefix: Vec<String>,
    pub description: String,
}

fn on_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(name))
        .find(|p| p.is_file())
}

pub fn locate(input: &str) -> Result<Executable, String> {
    let input = input.trim();
    let path = if input.is_empty() || input.eq_ignore_ascii_case("auto") {
        ["pi.exe", "pi.cmd", "pi"]
            .iter()
            .find_map(|name| on_path(name))
            .ok_or(
                "PI was not found on PATH. Set an absolute PI executable path in App settings.",
            )?
    } else {
        let path = PathBuf::from(input);
        if path.is_absolute() {
            path
        } else {
            on_path(input)
                .ok_or("Use an absolute executable path, or a command present on PATH.")?
        }
    };
    if !path.is_file() {
        return Err(format!("PI executable does not exist: {}", path.display()));
    }
    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    if extension.eq_ignore_ascii_case("exe")
        || (!cfg!(windows) && extension != "cmd" && extension != "js" && extension != "mjs")
    {
        return Ok(Executable {
            description: path.display().to_string(),
            program: path,
            prefix: vec![],
        });
    }
    let parent = path.parent().ok_or("PI path has no parent directory.")?;
    let node = parent.join("node.exe");
    let node = if node.is_file() {
        node
    } else {
        on_path(if cfg!(windows) { "node.exe" } else { "node" })
            .ok_or("Node was not found for the installed npm PI launcher.")?
    };
    let entry = if extension.eq_ignore_ascii_case("js") || extension.eq_ignore_ascii_case("mjs") {
        path.clone()
    } else if path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("pi.cmd") || name.eq_ignore_ascii_case("pi"))
        && parent.join("pi-launcher.js").is_file()
        && parent
            .parent()
            .is_some_and(|root| root.join("install/current-version").is_file())
    {
        // Managed PI resolves its current release and sets PI_MANAGED_INSTALL_ROOT.
        parent.join("pi-launcher.js")
    } else {
        // Resolve the npm package metadata instead of passing paths/prompts through cmd.exe.
        let package = parent.join("node_modules/@earendil-works/pi-coding-agent");
        let metadata: serde_json::Value = serde_json::from_slice(&fs::read(package.join("package.json"))
            .map_err(|_| "This launcher is not a supported npm PI installation. Select pi.exe or PI's CLI .js file.")?).map_err(|e| e.to_string())?;
        let bin = metadata["bin"]["pi"]
            .as_str()
            .or_else(|| metadata["bin"].as_str())
            .ok_or("PI package does not declare its CLI entry point.")?;
        let root = fs::canonicalize(&package).map_err(|e| e.to_string())?;
        let entry =
            fs::canonicalize(package.join(bin)).map_err(|e| format!("PI CLI entry point: {e}"))?;
        if !entry.starts_with(root) {
            return Err("PI package CLI entry point is outside its installation.".into());
        }
        entry
    };
    Ok(Executable {
        description: format!("{} → {}", path.display(), entry.display()),
        program: node,
        prefix: vec![display_path(&entry)],
    })
}

#[derive(Clone)]
pub struct Launch {
    pub executable: Executable,
    pub cwd: PathBuf,
    pub session_file: Option<String>,
    pub read_only: bool,
    pub skip_project_resources: bool,
    pub session_dir: PathBuf,
}
impl Launch {
    pub fn command(&self) -> Result<Command, String> {
        if !self.cwd.is_absolute() || !self.cwd.is_dir() {
            return Err(
                "The session working folder must be an existing absolute directory.".into(),
            );
        }
        fs::create_dir_all(&self.session_dir)
            .map_err(|e| format!("Cannot create PI GUI session directory: {e}"))?;
        let mut command = Command::new(&self.executable.program);
        command
            .args(&self.executable.prefix)
            .args(["--mode", "rpc", "--offline"])
            .current_dir(&self.cwd);
        if let Some(path) = &self.session_file {
            command.arg("--session").arg(path);
        } else {
            command.arg("--session-dir").arg(&self.session_dir);
        }
        if self.skip_project_resources {
            command.arg("--no-approve");
        }
        if self.read_only {
            command.args([
                "--no-extensions",
                "--no-mcp",
                "--no-skills",
                "--no-prompt-templates",
                "--no-context-files",
                "--tools",
                "read,grep,find,ls",
            ]);
        }
        Ok(command)
    }
}

pub fn session_directory() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("PI-GUI/sessions")
}

#[cfg(windows)]
mod windows_job {
    use super::*;
    use std::{
        mem::{size_of, zeroed},
        os::windows::{io::AsRawHandle, process::CommandExt},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First,
                Thread32Next,
            },
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject,
            },
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
            },
        },
    };
    pub struct Job(HANDLE);
    // The unique handle moves to the supervisor; no concurrent handle operations occur.
    unsafe impl Send for Job {}
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    pub fn spawn(mut command: Command) -> Result<(Child, Job), String> {
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(format!(
                    "CreateJobObject: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let job = Job(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                return Err(format!(
                    "Configure job: {}",
                    std::io::Error::last_os_error()
                ));
            }
            command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
            let mut child = command.spawn().map_err(|e| format!("Start PI: {e}"))?;
            // Assign before the child's first instruction, so descendants cannot escape by racing startup.
            if AssignProcessToJobObject(handle, child.as_raw_handle() as _) == 0 {
                let error = std::io::Error::last_os_error();
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Cannot own the PI process tree: {error}"));
            }
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Cannot enumerate PI's suspended startup thread.".into());
            }
            let mut entry: THREADENTRY32 = zeroed();
            entry.dwSize = size_of::<THREADENTRY32>() as u32;
            let mut found = false;
            let mut more = Thread32First(snapshot, &mut entry);
            while more != 0 {
                if entry.th32OwnerProcessID == child.id() {
                    let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    if !thread.is_null() {
                        found = ResumeThread(thread) != u32::MAX;
                        CloseHandle(thread);
                    }
                    break;
                }
                more = Thread32Next(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
            if !found {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Cannot resume the owned PI process.".into());
            }
            Ok((child, job))
        }
    }
}
#[cfg(windows)]
pub use windows_job::spawn;
#[cfg(not(windows))]
pub fn spawn(mut command: Command) -> Result<(Child, ()), String> {
    command.spawn().map(|c| (c, ())).map_err(|e| e.to_string())
}

pub fn display_path(path: &Path) -> String {
    path.display()
        .to_string()
        .trim_start_matches(r"\\?\")
        .to_owned()
}
