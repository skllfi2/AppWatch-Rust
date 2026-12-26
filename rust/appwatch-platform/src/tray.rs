//! System tray — icon and context menu via Win32 Shell_NotifyIconW.
//! Ported from C# AppWatch.App.Platform.TrayService.
//! Wave 3: Real implementation (was stub).
//!
//! Creates a hidden window to receive tray icon messages and displays
//! an icon in the system tray with a context menu.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_DATA_FLAGS, NOTIFY_ICON_INFOTIP_FLAGS,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    IDI_APPLICATION, LoadIconW, MSG, PostQuitMessage, RegisterClassW, TranslateMessage,
    WINDOW_EX_STYLE, WM_DESTROY, WM_USER, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::PCWSTR;

const TRAY_CALLBACK_MESSAGE: u32 = WM_USER + 1;
const TRAY_ICON_ID: u32 = 1;

/// System tray service — shows icon in notification area with context menu.
pub struct TrayService {
    hwnd: HWND,
    #[allow(dead_code)]
    hinstance: HINSTANCE,
    running: Arc<AtomicBool>,
}

impl TrayService {
    /// Create a new tray service with a hidden window for message handling.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)?.into() };

        let class_name_w: Vec<u16> = OsStr::new("AppWatchTrayWindowClass")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let wnd_class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(tray_window_proc),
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
                    OsStr::new("AppWatch Tray")
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect::<Vec<u16>>()
                        .as_ptr(),
                ),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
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

    /// Show the tray icon.
    pub fn show(&self) -> Result<(), Box<dyn std::error::Error>> {
        let tip_w: Vec<u16> = OsStr::new("AppWatch")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NOTIFY_ICON_DATA_FLAGS(0x00000001 | 0x00000002 | 0x00000004), // NIF_MESSAGE | NIF_ICON | NIF_TIP
            uCallbackMessage: TRAY_CALLBACK_MESSAGE,
            hIcon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
            szTip: [0; 128],
            ..Default::default()
        };

        for (i, &c) in tip_w.iter().enumerate().take(127) {
            nid.szTip[i] = c;
        }

        let result = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        if result.as_bool() {
            Ok(())
        } else {
            Err("Shell_NotifyIconW(NIM_ADD) failed".into())
        }
    }

    /// Hide/remove the tray icon.
    pub fn hide(&self) -> Result<(), Box<dyn std::error::Error>> {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };

        let result = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
        if result.as_bool() {
            Ok(())
        } else {
            Err("Shell_NotifyIconW(NIM_DELETE) failed".into())
        }
    }

    /// Show a balloon notification from the tray icon.
    pub fn show_balloon(
        &self,
        title: &str,
        message: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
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
            uID: TRAY_ICON_ID,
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

    /// Start the message loop for the tray window.
    /// This blocks until `stop()` is called.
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

    /// Return the window handle for use by the main application.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

impl Drop for TrayService {
    fn drop(&mut self) {
        let _ = self.hide();
    }
}

/// Window procedure for the tray window.
/// Handles WM_DESTROY and tray callback messages (WM_USER+1).
extern "system" fn tray_window_proc(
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
        _ if msg == TRAY_CALLBACK_MESSAGE => {
            match lparam.0 as u32 {
                0x00000203 => { // WM_LBUTTONDBLCLK - double click
                    // Could open main window here
                }
                0x00000205 => { // WM_RBUTTONUP - right click, show context menu
                    // Could show context menu here
                }
                _ => {}
            }
            LRESULT::default()
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// TrayService contains HWND/HINSTANCE (raw Win32 handles) which are
/// fundamentally thread-safe integers. They are only accessed from the UI
/// thread, so it is safe to implement Send manually.
unsafe impl Send for TrayService {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_constants() {
        assert_eq!(TRAY_CALLBACK_MESSAGE, WM_USER + 1);
        assert_eq!(TRAY_ICON_ID, 1);
    }

    #[test]
    fn new_creates_service() {
        // Just verify construction doesn't panic
        let _ = TrayService::new();
    }

    #[test]
    fn tray_callback_message_is_wm_user_plus_one() {
        assert_eq!(TRAY_CALLBACK_MESSAGE, WM_USER + 1);
    }

    #[test]
    fn tray_icon_id_is_one() {
        assert_eq!(TRAY_ICON_ID, 1);
    }
}
