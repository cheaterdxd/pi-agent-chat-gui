//! Startup ownership only; this module never launches or controls PI.

use std::io;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Instance, WindowRegistration};

/// Claim the primary instance, or activate the existing window and return `None`.
/// Call before constructing eframe or any application/backend state.
pub fn acquire() -> io::Result<Option<Instance>> {
    #[cfg(windows)]
    {
        windows::acquire()
    }
    #[cfg(not(windows))]
    {
        Ok(Some(Instance))
    }
}

pub fn show_startup_error(error: &io::Error) {
    eprintln!("PI GUI startup: {error}");
    #[cfg(windows)]
    windows::show_startup_error(error);
}

// Single-instance behavior is Windows-only in this checkpoint. Keep other
// targets building without pretending they have the same ownership guarantee.
#[cfg(not(windows))]
pub struct Instance;
#[cfg(not(windows))]
pub struct WindowRegistration;

#[cfg(not(windows))]
impl Instance {
    pub fn register_window(
        &self,
        _cc: &eframe::CreationContext<'_>,
    ) -> io::Result<WindowRegistration> {
        Ok(WindowRegistration)
    }
}

#[cfg(not(windows))]
impl WindowRegistration {
    pub fn set_composer_focused(&self, _focused: bool) {}

    pub fn take_image_paste_requests(&self) -> usize {
        0
    }
}
