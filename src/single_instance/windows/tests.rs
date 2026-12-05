use super::*;
use std::{
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};

const CHILD_TEST: &str = "single_instance::windows::tests::child_probe";
const TEST_NAME: &str = "PI_GUI_INSTANCE_TEST_NAME";
const TEST_ACTION: &str = "PI_GUI_INSTANCE_TEST_ACTION";
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn test_name() -> String {
    format!(
        "Local\\PI-GUI.Test.{}.{}.{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn property(name: &str) -> Vec<u16> {
    wide(&format!("{name}.Window"))
}

fn child(name: &str, action: &str) -> Output {
    let mut process = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD_TEST, "--nocapture"])
        .env(TEST_NAME, name)
        .env(TEST_ACTION, action)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    loop {
        if process.try_wait().unwrap().is_some() {
            let output = process.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "child {action}: stdout={} stderr={}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return output;
        }
        if started.elapsed() > Duration::from_secs(10) {
            let _ = process.kill();
            let _ = process.wait();
            panic!("owned instance-test child timed out: {action}");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

// This is the ordinary unit-test binary, re-entered in a separate OS process.
// Names are private to each test; production locks and visible windows are never
// touched. Child actions cannot run from the release GUI executable.
#[test]
fn child_probe() {
    let Ok(name) = std::env::var(TEST_NAME) else {
        return;
    };
    match std::env::var(TEST_ACTION).unwrap().as_str() {
        "busy" => {
            let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
            assert!(!mutex.try_claim().unwrap());
        }
        "claim" | "abandon" => {
            let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
            assert!(mutex.try_claim().unwrap());
            if std::env::var(TEST_ACTION).unwrap() == "abandon" {
                // Exercise real OS abandonment, bypassing Rust destructors.
                std::process::exit(0);
            }
        }
        "forward" => {
            let result = acquire_named(
                &wide(&name),
                property(&name),
                Duration::from_secs(1),
                |hwnd, key| {
                    assert_eq!(find_window(key).unwrap(), Some(hwnd));
                    true // Test discovery/startup flow without stealing focus.
                },
            )
            .unwrap();
            assert!(result.is_none(), "secondary must not construct an app");
        }
        "not-ready" => {
            let started = Instant::now();
            let result = acquire_named(
                &wide(&name),
                property(&name),
                Duration::from_millis(100),
                |_, _| panic!("an unregistered window must not be activated"),
            );
            assert!(matches!(result, Err(error) if error.kind() == io::ErrorKind::TimedOut));
            assert!(started.elapsed() >= Duration::from_millis(100));
            assert!(started.elapsed() < Duration::from_secs(2));
        }
        action => panic!("unknown instance-test child action: {action}"),
    }
}

#[test]
fn owner_excludes_another_process_and_releases_on_drop() {
    let name = test_name();
    let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
    assert!(mutex.try_claim().unwrap());
    child(&name, "busy");
    drop(mutex);
    child(&name, "claim");
}

#[test]
fn crashed_owner_is_recoverable_with_an_existing_handle() {
    let name = test_name();
    // Keep the kernel object alive after the child crashes so this exercises
    // WAIT_ABANDONED rather than creation of a completely new mutex.
    let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
    child(&name, "abandon");
    assert!(mutex.try_claim().unwrap());
    child(&name, "busy");
    drop(mutex);
    child(&name, "claim");
}

struct HiddenWindow(HWND);

impl HiddenWindow {
    fn new() -> Self {
        // STATIC is a system window class. No WS_VISIBLE, focus changes, GUI
        // renderer, PI process or user input is involved in these tests.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("PI GUI instance test — identical title").as_ptr(),
                0,
                0,
                0,
                1,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "{}", io::Error::last_os_error());
        Self(hwnd)
    }
}

impl Drop for HiddenWindow {
    fn drop(&mut self) {
        // SAFETY: the hidden window is created/destroyed on this test thread;
        // registrations are dropped before this guard.
        unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn secondary_finds_the_registered_window_and_skips_app_startup() {
    let name = test_name();
    let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
    assert!(mutex.try_claim().unwrap());
    let _unrelated = HiddenWindow::new();
    let target = HiddenWindow::new();
    let registration =
        WindowRegistration::new(target.0, property(&name), egui::Context::default()).unwrap();
    assert_eq!(find_window(&property(&name)).unwrap(), Some(target.0));
    child(&name, "forward");
    drop(registration);
    assert_eq!(find_window(&property(&name)).unwrap(), None);
}

#[test]
fn starting_primary_has_a_bounded_wait_without_creating_another_app() {
    let name = test_name();
    let mut mutex = NamedMutex::open(&wide(&name)).unwrap();
    assert!(mutex.try_claim().unwrap());
    child(&name, "not-ready");
}

#[test]
fn first_start_claims_before_window_or_backend_creation() {
    let name = test_name();
    let instance = acquire_named(
        &wide(&name),
        property(&name),
        Duration::from_millis(100),
        |_, _| panic!("first startup must not activate any window"),
    )
    .unwrap()
    .unwrap();
    child(&name, "busy");
    drop(instance);
    child(&name, "claim");
}

#[test]
fn user_scope_is_stable_and_fits_windows_object_names() {
    let scope = user_scope().unwrap();
    assert_eq!(scope, user_scope().unwrap());
    assert!(!scope.is_empty());
    assert!(scope.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert!(
        format!("Local\\PI-GUI.Instance.v1.{scope}")
            .encode_utf16()
            .count()
            < 260
    );
}

#[test]
fn clipboard_shortcut_focus_is_invalidated_before_egui_renders_new_focus() {
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
    let window = HiddenWindow::new();
    let registration =
        WindowRegistration::new(window.0, property(&test_name()), egui::Context::default())
            .unwrap();
    for (message, key) in [
        (WM_LBUTTONDOWN, 0),
        (WM_KILLFOCUS, 0),
        (WM_KEYDOWN, VK_TAB as usize),
        (WM_KEYDOWN, VK_ESCAPE as usize),
    ] {
        registration.set_composer_focused(true);
        unsafe { SendMessageW(window.0, message, key, 0) };
        assert!(!registration.composer_focused.load(Ordering::Relaxed));
    }
    // Even a missing/corrupt ownership marker must not leave a callback pointing
    // at the freed Box after registration teardown.
    let id = (&**registration.image_paste_hook.as_ref().unwrap() as *const ImagePasteHook) as usize;
    unsafe { RemovePropW(window.0, registration.property.as_ptr()) };
    drop(registration);
    assert_eq!(
        unsafe { RemoveWindowSubclass(window.0, Some(image_paste_subclass), id) },
        0
    );
}

#[test]
fn window_marker_must_match_its_owner_pid() {
    let name = test_name();
    let key = property(&name);
    let window = HiddenWindow::new();
    let registration =
        WindowRegistration::new(window.0, key.clone(), egui::Context::default()).unwrap();
    assert_eq!(find_window(&key).unwrap(), Some(window.0));
    // Deliberately corrupt this test-owned marker: a title match or arbitrary
    // property value must never select a different/unregistered window.
    unsafe { SetPropW(window.0, key.as_ptr(), usize::MAX as HANDLE) };
    assert_eq!(find_window(&key).unwrap(), None);
    unsafe {
        SetPropW(
            window.0,
            key.as_ptr(),
            GetCurrentProcessId() as usize as HANDLE,
        )
    };
    drop(registration);
    assert_eq!(find_window(&key).unwrap(), None);
}
