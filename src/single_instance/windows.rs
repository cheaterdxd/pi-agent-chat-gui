use std::{
    cell::Cell,
    ffi::c_void,
    io, ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INSUFFICIENT_BUFFER, GetLastError, HANDLE, HWND, LPARAM, WAIT_ABANDONED,
        WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    Security::{GetLengthSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
    System::{
        DataExchange::{IsClipboardFormatAvailable, RegisterClipboardFormatW},
        Ole::{CF_BITMAP, CF_DIB, CF_DIBV5},
        Threading::{
            CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken, ReleaseMutex,
            WaitForSingleObject,
        },
    },
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, VK_CONTROL, VK_ESCAPE, VK_K, VK_MENU, VK_SHIFT, VK_TAB, VK_V,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            EnumWindows, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetPropW,
            GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, MB_ICONERROR, MB_OK,
            MessageBoxW, RemovePropW, SW_RESTORE, SW_SHOW, SetForegroundWindow, SetPropW,
            ShowWindowAsync, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
            WM_POINTERDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
        },
    },
};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(3);
const RETRY_INTERVAL: Duration = Duration::from_millis(25);

struct ImagePasteHook {
    composer_focused: Arc<AtomicBool>,
    requests: SyncSender<()>,
    repaint: egui::Context,
    png_format: u32,
}

unsafe extern "system" fn image_paste_subclass(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
    _subclass_id: usize,
    reference: usize,
) -> isize {
    // SAFETY: reference points to the Box owned by WindowRegistration and
    // the subclass is removed before that Box is dropped.
    let hook = unsafe { &*(reference as *const ImagePasteHook) };
    if matches!(
        message,
        WM_KILLFOCUS
            | WM_LBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_XBUTTONDOWN
            | WM_POINTERDOWN
    ) || (message == WM_KEYDOWN
        && (matches!(wparam as u16, VK_TAB | VK_ESCAPE)
            || (wparam == VK_K as usize && unsafe { GetKeyState(VK_CONTROL as i32) } < 0)))
    {
        // Native input may arrive before egui has rendered the changed focus.
        // Re-enable only after the next frame confirms the composer still owns it.
        hook.composer_focused.store(false, Ordering::Relaxed);
    }
    if message == WM_KEYDOWN
        && wparam == VK_V as usize
        && unsafe { GetKeyState(VK_CONTROL as i32) } < 0
        && unsafe { GetKeyState(VK_MENU as i32) } >= 0
        && unsafe { GetKeyState(VK_SHIFT as i32) } >= 0
        && hook.composer_focused.load(Ordering::Relaxed)
        && (unsafe { IsClipboardFormatAvailable(CF_DIB as u32) } != 0
            || unsafe { IsClipboardFormatAvailable(CF_DIBV5 as u32) } != 0
            || unsafe { IsClipboardFormatAvailable(CF_BITMAP as u32) } != 0
            || (hook.png_format != 0
                && unsafe { IsClipboardFormatAvailable(hook.png_format) } != 0))
    {
        if lparam & (1 << 30) == 0 {
            let _ = hook.requests.try_send(());
            hook.repaint.request_repaint();
        }
        return 0;
    }
    // SAFETY: preserve all messages not consumed by the composer image shortcut.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn image_paste_hook(
    hwnd: HWND,
    repaint: egui::Context,
) -> (Arc<AtomicBool>, Receiver<()>, Option<Box<ImagePasteHook>>) {
    let composer_focused = Arc::new(AtomicBool::new(false));
    let (requests, receiver) = mpsc::sync_channel(1);
    let hook = Box::new(ImagePasteHook {
        composer_focused: Arc::clone(&composer_focused),
        requests,
        repaint,
        // SAFETY: the registered format name is NUL-terminated; no clipboard
        // data is read until an explicit request reaches the worker.
        png_format: unsafe { RegisterClipboardFormatW(wide("PNG").as_ptr()) },
    });
    // SAFETY: hook data has a stable heap address and is retained until the
    // subclass is removed. Failure leaves the explicit Paste image button usable.
    let reference = (&*hook as *const ImagePasteHook) as usize;
    // The allocation's address supplies a unique subclass ID even if Windows
    // recycles the HWND while this registration remains alive.
    let installed =
        unsafe { SetWindowSubclass(hwnd, Some(image_paste_subclass), reference, reference) } != 0;
    (composer_focused, receiver, installed.then_some(hook))
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: every Handle owns one non-null Win32 handle, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

struct NamedMutex {
    handle: Handle,
    owned: bool,
}

impl NamedMutex {
    fn open(name: &[u16]) -> io::Result<Self> {
        // SAFETY: name is NUL-terminated and the default attributes are valid.
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            handle: Handle(handle),
            owned: false,
        })
    }

    fn try_claim(&mut self) -> io::Result<bool> {
        debug_assert!(!self.owned, "do not recursively acquire the primary lock");
        // SAFETY: the mutex handle remains alive; a zero wait cannot block.
        match unsafe { WaitForSingleObject(self.handle.0, 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => {
                // An abandoned lock carries no shared mutable data: all app
                // state is process-owned, so a crashed primary is replaceable.
                self.owned = true;
                Ok(true)
            }
            WAIT_TIMEOUT => Ok(false),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for NamedMutex {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: acquisition and drop occur on the same startup thread.
            // The HANDLE field is not Send, preventing ownership migration.
            unsafe { ReleaseMutex(self.handle.0) };
        }
    }
}

pub struct Instance {
    _mutex: NamedMutex,
    window_property: Vec<u16>,
    registered: Cell<bool>,
}

impl Instance {
    pub fn register_window(
        &self,
        cc: &eframe::CreationContext<'_>,
    ) -> io::Result<WindowRegistration> {
        if self.registered.get() {
            return Err(io::Error::other(
                "The primary window is already registered.",
            ));
        }
        let handle = cc.window_handle().map_err(io::Error::other)?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err(io::Error::other("PI GUI did not create a Win32 window."));
        };
        let registration = WindowRegistration::new(
            handle.hwnd.get() as HWND,
            self.window_property.clone(),
            cc.egui_ctx.clone(),
        )?;
        self.registered.set(true);
        Ok(registration)
    }
}

/// Removed in App::on_exit while the native window is still alive. Drop also
/// handles an error/unwind during app creation. This owns no external window.
pub struct WindowRegistration {
    hwnd: HWND,
    property: Vec<u16>,
    composer_focused: Arc<AtomicBool>,
    image_paste_requests: Receiver<()>,
    image_paste_hook: Option<Box<ImagePasteHook>>,
}

impl WindowRegistration {
    fn new(hwnd: HWND, property: Vec<u16>, repaint: egui::Context) -> io::Result<Self> {
        let mut pid = 0;
        // SAFETY: query only, with valid output storage. Never tag another PID.
        if unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } == 0
            || pid != unsafe { GetCurrentProcessId() }
        {
            return Err(io::Error::other("Cannot register a window outside PI GUI."));
        }
        // A marker is a PID-sized value, not an owned pointer/resource.
        // SAFETY: the window belongs to us and property is NUL-terminated.
        if unsafe { SetPropW(hwnd, property.as_ptr(), pid as usize as HANDLE) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let (composer_focused, image_paste_requests, image_paste_hook) =
            image_paste_hook(hwnd, repaint);
        Ok(Self {
            hwnd,
            property,
            composer_focused,
            image_paste_requests,
            image_paste_hook,
        })
    }

    pub fn set_composer_focused(&self, focused: bool) {
        self.composer_focused.store(focused, Ordering::Relaxed);
    }

    pub fn take_image_paste_requests(&self) -> usize {
        let mut count = 0;
        while let Ok(()) = self.image_paste_requests.try_recv() {
            count += 1;
        }
        count
    }
}

impl Drop for WindowRegistration {
    fn drop(&mut self) {
        let mut pid = 0;
        // SAFETY: all calls tolerate an already-destroyed HWND. The allocation's
        // address is a unique subclass ID, including on a recycled HWND.
        unsafe {
            if GetWindowThreadProcessId(self.hwnd, &mut pid) != 0 && pid == GetCurrentProcessId() {
                if let Some(hook) = self.image_paste_hook.as_ref() {
                    let id = (&**hook as *const ImagePasteHook) as usize;
                    if RemoveWindowSubclass(self.hwnd, Some(image_paste_subclass), id) == 0 {
                        // A still-installed callback must never outlive its data.
                        if let Some(hook) = self.image_paste_hook.take() {
                            let _ = Box::leak(hook);
                        }
                    }
                }
                if GetPropW(self.hwnd, self.property.as_ptr()) as usize == pid as usize {
                    RemovePropW(self.hwnd, self.property.as_ptr());
                }
            }
        }
    }
}

pub fn acquire() -> io::Result<Option<Instance>> {
    // Local scopes the lock to this Windows login session; the token SID
    // separates users without relying on a mutable environment variable.
    let scope = user_scope()?;
    let name = wide(&format!("Local\\PI-GUI.Instance.v1.{scope}"));
    let property = wide(&format!("PI-GUI.Window.v1.{scope}"));
    acquire_named(&name, property, STARTUP_TIMEOUT, activate_window)
}

fn acquire_named(
    name: &[u16],
    property: Vec<u16>,
    timeout: Duration,
    activate: impl Fn(HWND, &[u16]) -> bool,
) -> io::Result<Option<Instance>> {
    let mut mutex = NamedMutex::open(name)?;
    let started = Instant::now();
    loop {
        if mutex.try_claim()? {
            return Ok(Some(Instance {
                _mutex: mutex,
                window_property: property,
                registered: Cell::new(false),
            }));
        }
        if let Some(hwnd) = find_window(&property)?
            && activate(hwnd, &property)
        {
            return Ok(None);
        }
        if started.elapsed() >= timeout {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Another PI GUI is starting or closing. Its window is not ready yet; try again shortly.",
            ));
        }
        // Only a secondary startup waits. The primary's UI has no timer,
        // worker, IPC server or idle poll for single-instance handling.
        thread::sleep(RETRY_INTERVAL.min(timeout.saturating_sub(started.elapsed())));
    }
}

fn find_window(property: &[u16]) -> io::Result<Option<HWND>> {
    struct Search<'a> {
        property: &'a [u16],
        found: HWND,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: EnumWindows calls synchronously with our live Search pointer;
        // no Rust allocation/panic or callback data escapes this invocation.
        let search = unsafe { &mut *(data as *mut Search<'_>) };
        let marker = unsafe { GetPropW(hwnd, search.property.as_ptr()) } as usize;
        let mut pid = 0;
        if marker != 0
            && unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } != 0
            && marker == pid as usize
        {
            search.found = hwnd;
            0
        } else {
            1
        }
    }
    let mut search = Search {
        property,
        found: ptr::null_mut(),
    };
    // SAFETY: visit's data is a live, uniquely borrowed stack value.
    let result = unsafe { EnumWindows(Some(visit), &mut search as *mut Search<'_> as LPARAM) };
    if !search.found.is_null() {
        Ok(Some(search.found))
    } else if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(None)
    }
}

fn activate_window(hwnd: HWND, property: &[u16]) -> bool {
    let mut pid = 0;
    // SAFETY: revalidate the marker/PID in case the primary exited after
    // enumeration. Restore is async; no input injection or forced topmost.
    unsafe {
        if IsWindow(hwnd) == 0
            || GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid == 0
            || GetPropW(hwnd, property.as_ptr()) as usize != pid as usize
        {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        } else if IsWindowVisible(hwnd) == 0 {
            ShowWindowAsync(hwnd, SW_SHOW);
        }
        if SetForegroundWindow(hwnd) == 0 {
            // Respect Windows foreground restrictions rather than attaching
            // input queues, synthesizing input or making the window topmost.
            let info = FLASHWINFO {
                cbSize: size_of::<FLASHWINFO>() as u32,
                hwnd,
                dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
                uCount: 3,
                dwTimeout: 0,
            };
            FlashWindowEx(&info);
        }
        IsWindow(hwnd) != 0
    }
}

fn user_scope() -> io::Result<String> {
    let mut token = ptr::null_mut();
    // SAFETY: pseudo-process handle is valid and output storage is writable.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Handle(token);
    let mut needed = 0;
    // SAFETY: this documented size query writes only needed.
    let result =
        unsafe { GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &mut needed) };
    if result != 0 || unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
        return Err(io::Error::last_os_error());
    }
    if (needed as usize) < size_of::<TOKEN_USER>() {
        return Err(io::Error::other(
            "Windows returned an invalid user token size.",
        ));
    }
    // usize backing storage supplies TOKEN_USER's pointer alignment, unlike
    // casting a Vec<u8>. The SID remains inside this buffer until copied below.
    let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    // SAFETY: buffer is aligned and has at least needed bytes of live storage.
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast::<c_void>(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: GetTokenInformation produced a TOKEN_USER with a valid SID, all
    // backed by buffer which remains alive through the byte copy.
    let sid = unsafe { (*(buffer.as_ptr().cast::<TOKEN_USER>())).User.Sid };
    let length = unsafe { GetLengthSid(sid) };
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    let bytes = unsafe { std::slice::from_raw_parts(sid.cast::<u8>(), length as usize) };
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut scope = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        scope.push(HEX[(byte >> 4) as usize] as char);
        scope.push(HEX[(byte & 15) as usize] as char);
    }
    Ok(scope)
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub fn show_startup_error(error: &io::Error) {
    let title = wide("PI GUI — startup");
    let message = wide(&format!(
        "PI GUI could not open safely.\n\n{error}\n\nIf another window is still starting or closing, wait a moment and open PI GUI again."
    ));
    // SAFETY: both strings are NUL-terminated and remain alive for the dialog.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests;
