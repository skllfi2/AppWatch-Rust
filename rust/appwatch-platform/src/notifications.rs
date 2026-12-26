//! Windows toast notifications — balloon notifications via Shell_NotifyIconW.
//! Ported from C# AppWatch.Infrastructure.BackgroundMonitor (IToastService).
//! Wave 3: Real implementation (was stub).
//!
//! Shows balloon toast notifications from the system tray area.
//! Uses Shell_NotifyIconW with NIF_INFO for Windows toast-style notifications.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_DATA_FLAGS, NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    IDI_APPLICATION, LoadIconW, MSG, PostQuitMessage, RegisterClassW, TranslateMessage,
    WINDOW_EX_STYLE, WM_DESTROY, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows::core::PCWSTR;

const NOTIFY_ICON_ID: u32 = 1;

/// Windows toast notification service — balloon notifications via Shell_NotifyIconW.
pub struct NotificationService {
    hwnd: HWND,
    #[allow(dead_code)]
    hinstance: HINSTANCE,
    running: Arc<AtomicBool>,
}

impl NotificationService {
    /// Create a new notification service with a hidden window.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)?.into() };

        let class_name_w: Vec<u16> = OsStr::new("AppWatchNotificationWindowClass")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let wnd_class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(notification_window_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR::from_raw(class_name_w.as_ptr()),
            hIcon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
            ..Default::default()
        };

        unsafe {
            RegisterClassW(&wnd_class);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR::from_raw(class_name_w.as_ptr()),
                PCWSTR::from_raw(
                    OsStr::new("AppWatch Notification")
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect::<Vec<u16>>()
                        .as_ptr(),
                ),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance),
                None,
            )?
        };

        let running = Arc::new(AtomicBool::new(false));

        Ok(Self {
            hwnd,
            hinstance,
            running,
        })
    }

    /// Show a toast notification with title and message.
    pub fn show(&self, title: &str, message: &str) -> Result<(), Box<dyn std::error::Error>> {
        let title_w: Vec<u16> = OsStr::new(title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let msg_w: Vec<u16> = OsStr::new(message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: NOTIFY_ICON_ID,
            uFlags: NOTIFY_ICON_DATA_FLAGS(0x00000010), // NIF_INFO
            szInfo: [0; 256],
            szInfoTitle: [0; 64],
            dwInfoFlags: NOTIFY_ICON_INFOTIP_FLAGS(0x00000001), // NIIF_INFO
            ..Default::default()
        };

        for (i, &c) in title_w.iter().enumerate().take(63) {
            nid.szInfoTitle[i] = c;
        }
        for (i, &c) in msg_w.iter().enumerate().take(255) {
            nid.szInfo[i] = c;
        }

        let result = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
        if result.as_bool() {
            Ok(())
        } else {
            Err("Shell_NotifyIconW(NIM_MODIFY) failed".into())
        }
    }

    /// Show a summary notification (e.g., "N updates found").
    pub fn show_summary(&self, count: i32) -> Result<(), Box<dyn std::error::Error>> {
        let title = "AppWatch";
        let message = if count == 1 {
            "1 update available".to_string()
        } else {
            format!("{count} updates available")
        };

        self.show(title, &message)
    }

    /// Start the message loop for the notification window.
    pub fn run(&self) {
        self.running.store(true, Ordering::SeqCst);

        unsafe {
            let mut msg = std::mem::MaybeUninit::<MSG>::uninit();
            while self.running.load(Ordering::SeqCst) {
                let result = GetMessageW(msg.as_mut_ptr(), None, 0, 0);
                if result.as_bool() {
                    let _ = TranslateMessage(msg.as_ptr());
                    DispatchMessageW(msg.as_ptr());
                } else {
                    break;
                }
            }
        }
    }

    /// Stop the message loop.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        unsafe {
            PostQuitMessage(0);
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

impl Drop for NotificationService {
    fn drop(&mut self) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: NOTIFY_ICON_ID,
            ..Default::default()
        };
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
    }
}

extern "system" fn notification_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT::default()
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// NotificationService contains HWND/HINSTANCE (raw Win32 handles) which are
/// fundamentally thread-safe integers. They are only accessed from the UI
/// thread, so it is safe to implement Send manually.
unsafe impl Send for NotificationService {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        // Just verify construction doesn't panic
        let _ = NotificationService::new();
    }

    #[test]
    fn show_notification_without_window_does_not_panic() {
        let svc = NotificationService::new().expect("notification service constructs");
        // Showing a notification without a registered window should not panic
        // on any platform.
        let _ = svc.show("Test", "Body");
    }

    #[test]
    fn notify_icon_id_is_one() {
        assert_eq!(NOTIFY_ICON_ID, 1);
    }

    #[test]
    fn hwnd_returns_valid_handle() {
        let svc = NotificationService::new().expect("notification service constructs");
        // HWND should be non-null (valid window handle)
        assert!(!svc.hwnd().is_invalid());
    }
}
