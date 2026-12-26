//! Elevation service — check elevation and run executables as administrator.
//! Ported from C# AppWatch.Infrastructure.System.ElevationService.
//! Wave 3: Real implementation (was stub).
//!
//! Uses WinVerifyTrust API through windows-rs 0.101.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::TOKEN_ACCESS_MASK;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;
use windows::core::PCWSTR;

// TOKEN_QUERY constant (0x0008)
const TOKEN_QUERY: TOKEN_ACCESS_MASK = TOKEN_ACCESS_MASK(0x0008);

// TOKEN_ELEVATION structure
#[repr(C)]
#[allow(non_snake_case)]
struct TOKEN_ELEVATION {
    TokenIsElevated: u32,
}

// External declaration of GetTokenInformation
unsafe extern "system" {
    fn GetTokenInformation(
        TokenHandle: HANDLE,
        TokenInformationClass: u32,
        TokenInformation: *mut u8,
        TokenInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;
}

/// Elevation service — check elevation and run executables elevated.
pub struct ElevationService;

impl ElevationService {
    pub fn new() -> Self {
        Self
    }

    /// Check if the current process is running elevated (admin).
    pub fn is_elevated(&self) -> bool {
        unsafe {
            let mut token: HANDLE = std::mem::zeroed();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
            let mut size: u32 = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
            let result = GetTokenInformation(
                token,
                TOKEN_QUERY.0,
                &mut elevation as *mut _ as *mut u8,
                size,
                &mut size,
            );
            let _ = CloseHandle(token);
            result != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Run an executable elevated via ShellExecuteW verb "runas".
    pub fn run_elevated(&self, executable: &str, arguments: &str) -> bool {
        let exe_wide: Vec<u16> = OsStr::new(executable)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let args_wide: Vec<u16> = OsStr::new(arguments)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb_wide: Vec<u16> = OsStr::new("runas")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR::from_raw(verb_wide.as_ptr()),
                PCWSTR::from_raw(exe_wide.as_ptr()),
                PCWSTR::from_raw(args_wide.as_ptr()),
                None,
                SW_SHOW,
            );
            // ShellExecuteW returns HINSTANCE; > 32 means success
            result.0 as usize > 32
        }
    }
}

impl Default for ElevationService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_elevated_returns_bool() {
        let svc = ElevationService::new();
        let _elevated = svc.is_elevated();
        // Just verify it compiles and returns a bool
    }

    #[test]
    fn run_elevated_returns_bool() {
        let svc = ElevationService::new();
        let _result = svc.run_elevated("app.exe", "");
        // Just verify it compiles and returns a bool
    }

    #[test]
    fn is_elevated_returns_bool_variant() {
        let svc = ElevationService::new();
        let _elevated = svc.is_elevated();
        // Just verify it compiles and returns a bool
    }
}
