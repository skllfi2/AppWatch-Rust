//! Single instance enforcement — prevents multiple AppWatch processes.
//! Ported from C# AppWatch.Infrastructure.SingleInstance.
//!
//! Uses a named Windows mutex to ensure only one instance runs at a time.
//! Uses GetLastError() after CreateMutexW to detect if another instance
//! already created the mutex (ERROR_ALREADY_EXISTS).

use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};
use windows::core::PCWSTR;

const ERROR_ALREADY_EXISTS: u32 = 183;

/// Focus an existing top-level window by title (best effort).
///
/// Used by a second launch to hand focus to the running instance's main window
/// instead of starting a duplicate process. The window is restored first, so
/// this also un-hides an app that was closed into the system tray. Returns
/// `true` when a window with that title was found and brought forward.
pub fn focus_window_by_title(title: &str) -> bool {
    let title_w: Vec<u16> = std::ffi::OsStr::new(title)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // FindWindowW matches the top-level window text; the Rune window title is
    // the `AppSpec` title (see `appwatch_ui::tray::APP_WINDOW_TITLE`).
    let hwnd =
        unsafe { FindWindowW(PCWSTR::null(), PCWSTR::from_raw(title_w.as_ptr())) };
    let Ok(hwnd) = hwnd else {
        return false;
    };

    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd).as_bool()
    }
}

/// Single instance guard — ensures only one AppWatch process runs.
/// When dropped, releases the mutex allowing another instance to start.
pub struct SingleInstance {
    mutex_handle: isize,
}

impl SingleInstance {
    /// Try to acquire the single instance mutex with a custom name.
    ///
    /// Returns `Ok(SingleInstance)` if this is the first instance,
    /// or `Err(())` if another instance is already running.
    #[allow(clippy::result_unit_err)]
    pub fn acquire_with_name(name: &str) -> Result<Self, ()> {
        let mutex_name_w: Vec<u16> = std::ffi::OsStr::new(name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mutex = unsafe {
            CreateMutexW(
                None,
                true, // bInitialOwner = true — we own it immediately
                PCWSTR::from_raw(mutex_name_w.as_ptr()),
            )
        };

        let mutex = match mutex {
            Ok(m) => m,
            Err(_) => return Err(()),
        };

        // Check GetLastError: if ERROR_ALREADY_EXISTS, another instance
        // created this mutex first.
        let last_error = unsafe { windows::Win32::Foundation::GetLastError() };
        if last_error.0 == ERROR_ALREADY_EXISTS {
            // Another instance owns this mutex
            unsafe {
                let _ = CloseHandle(mutex);
            }
            return Err(());
        }

        Ok(SingleInstance {
            mutex_handle: mutex.0 as isize,
        })
    }

    /// Acquire the default AppWatch single instance mutex.
    #[allow(clippy::result_unit_err)]
    pub fn acquire() -> Result<Self, ()> {
        Self::acquire_with_name("AppWatch.SingleInstanceMutex")
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(windows::Win32::Foundation::HANDLE(
                self.mutex_handle as *mut _,
            ));
            let _ = CloseHandle(windows::Win32::Foundation::HANDLE(
                self.mutex_handle as *mut _,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_creates_instance() {
        // First acquisition should succeed
        let result = SingleInstance::acquire_with_name("test_acquire_creates_instance");
        assert!(result.is_ok(), "First instance should acquire mutex");
        drop(result);
    }

    #[test]
    fn second_acquire_fails() {
        // Acquire first
        let _first = SingleInstance::acquire_with_name("test_second_acquire_fails").unwrap();
        // Second should fail
        let result = SingleInstance::acquire_with_name("test_second_acquire_fails");
        assert!(result.is_err(), "Second instance should fail");
    }

    #[test]
    fn different_names_can_coexist() {
        // Different mutex names should allow multiple instances
        let first = SingleInstance::acquire_with_name("test_coexist_a").unwrap();
        let second = SingleInstance::acquire_with_name("test_coexist_b").unwrap();
        assert!(first.mutex_handle != 0);
        assert!(second.mutex_handle != 0);
        drop(first);
        drop(second);
    }

    #[test]
    fn drop_releases_mutex() {
        // Acquire, drop, then acquire again — should succeed
        {
            let _first = SingleInstance::acquire_with_name("test_drop_release").unwrap();
        }
        let result = SingleInstance::acquire_with_name("test_drop_release");
        assert!(
            result.is_ok(),
            "After drop, mutex should be available again"
        );
    }

    #[test]
    fn focus_nonexistent_window_returns_false() {
        // No window with this title exists; focus must fail gracefully.
        assert!(!focus_window_by_title(
            "AppWatch_No_Such_Window_Xyzzy_918273"
        ));
    }
}
