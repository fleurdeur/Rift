//! `ANativeWindow` access for the software-rendered Android platform.

use std::cell::RefCell;
use std::os::raw::c_void;

use i_slint_core::api::PhysicalSize as PhysicalWindowSize;
use ndk::native_window::{NativeWindow, NativeWindowBufferLockGuard};
use slint::Window;

/// The app's single native window plus the Slint window that draws into it.
pub struct AndroidWindow {
    window: Option<Window>,
    native: RefCell<Option<NativeWindow>>,
}

impl AndroidWindow {
    pub fn new() -> Self {
        Self {
            window: None,
            native: RefCell::new(None),
        }
    }

    pub fn window(&self) -> Option<&Window> {
        self.window.as_ref()
    }

    pub fn set_window(&mut self, window: Window) {
        self.window = Some(window);
    }

    /// Adopt the native window handed over by `InitWindow`.
    ///
    /// `android-activity` acquires the window and drops it on `TerminateWindow`, so
    /// `NativeWindow::from_ptr` takes its own reference, released by `release`.
    pub fn set_native_window(&self, ptr: *mut c_void) {
        let native = std::ptr::NonNull::new(ptr as *mut ndk_sys::ANativeWindow)
            .map(|ptr| unsafe { NativeWindow::from_ptr(ptr) });
        *self.native.borrow_mut() = native;
    }

    pub fn release(&self) {
        *self.native.borrow_mut() = None;
    }

    pub fn native_size(&self) -> Option<PhysicalWindowSize> {
        let native = self.native.borrow();
        let native = native.as_ref()?;
        let (width, height) = (native.width() as u32, native.height() as u32);
        if width == 0 || height == 0 {
            return None;
        }
        Some(PhysicalWindowSize::new(width, height))
    }

    /// Lock the next drawing surface and run `draw` on the locked buffer.
    ///
    /// The buffer is posted back to the compositor when this returns.
    pub fn with_locked_buffer<R>(&self, draw: impl FnOnce(NativeWindowBufferLockGuard<'_>) -> R) -> Option<R> {
        let native = self.native.borrow();
        let native = native.as_ref()?;
        let guard = native.lock(None).ok()?;
        Some(draw(guard))
    }
}

/// RGBA_8888 is mandatory on Android, so four bytes per pixel everywhere.
pub const BYTES_PER_PIXEL: usize = 4;
