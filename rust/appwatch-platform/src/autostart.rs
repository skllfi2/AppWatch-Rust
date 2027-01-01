//! Autostart service — register/unregister AppWatch in HKCU\\Run.
//! Ported from C# AppWatch.Infrastructure.AutostartService.
//! Wave 3: Real implementation via Win32 Registry API.
//!
//! Uses RegCreateKeyExW / RegSetValueExW / RegDeleteValueW to manage
//! HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\\\Run.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_CREATE_KEY_DISPOSITION,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW,
    RegGetValueW, RegSetValueExW,
};
use windows::core::PCWSTR;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "AppWatch";

/// Autostart service — manage AppWatch's entry in HKCU\\Run.
pub struct AutostartService;

impl AutostartService {
    pub fn new() -> Self {
        Self
    }

    /// Check if AppWatch is configured to autostart.
    pub fn is_enabled(&self) -> bool {
        self.read_value().is_ok()
    }

    /// Enable or disable autostart.
    pub fn set_enabled(&self, enabled: bool) -> bool {
        if enabled {
            self.write_value().is_ok()
        } else {
            self.remove_value().is_ok()
        }
    }

    // ── private helpers ──────────────────────────────────────────────

    fn read_value(&self) -> Result<String, Box<dyn std::error::Error>> {
        let mut hkey: HKEY = unsafe { std::mem::zeroed() };
        let key_wide: Vec<u16> = OsStr::new(RUN_KEY)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let mut disposition: u32 = 0;
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(key_wide.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ,
                None,
                &mut hkey,
                Some(&mut disposition as *mut u32 as *mut REG_CREATE_KEY_DISPOSITION),
            );
            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to open HKCU\\\\Run key".into());
            }

            let mut buf_size: u32 = 0;
            let mut buf_type: u32 = 0;

            // First call: get required buffer size
            let status = RegGetValueW(
                hkey,
                PCWSTR::from_raw(
                    OsStr::new(APP_VALUE_NAME)
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect::<Vec<u16>>()
                        .as_ptr(),
                ),
                None,
                windows::Win32::System::Registry::RRF_RT_REG_SZ,
                Some(&mut buf_type as *mut u32 as *mut REG_VALUE_TYPE),
                None,
                Some(&mut buf_size),
            );

            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                let _ = RegCloseKey(hkey);
                return Err("Value not found".into());
            }

            let mut buf: Vec<u8> = vec![0u8; buf_size as usize];

            let status = RegGetValueW(
                hkey,
                PCWSTR::from_raw(
                    OsStr::new(APP_VALUE_NAME)
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect::<Vec<u16>>()
                        .as_ptr(),
                ),
                None,
                windows::Win32::System::Registry::RRF_RT_REG_SZ,
                Some(&mut buf_type as *mut u32 as *mut REG_VALUE_TYPE),
                Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                Some(&mut buf_size),
            );

            let _ = RegCloseKey(hkey);

            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to read registry value".into());
            }

            Ok(String::from_utf8_lossy(&buf).trim().to_string())
        }
    }

    fn write_value(&self) -> Result<(), Box<dyn std::error::Error>> {
        let exe_path = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "AppWatch.exe".to_string());

        // L4: HKCU\Run values are parsed shell-style at logon, so an unquoted
        // path containing spaces (e.g. "C:\Program Files\AppWatch\AppWatch.exe"
        // or a user profile like "C:\Users\John Doe\...") is misparsed —
        // Windows would run only the first token. Wrapping the whole path in
        // double quotes makes it the program regardless of spaces. Windows
        // file names cannot contain a literal `"`, so no escaping is needed.
        let run_value = format!("\"{exe_path}\"");

        let name_wide: Vec<u16> = OsStr::new(APP_VALUE_NAME)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let data_wide: Vec<u16> = OsStr::new(&run_value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut hkey: HKEY = unsafe { std::mem::zeroed() };
        let key_wide: Vec<u16> = OsStr::new(RUN_KEY)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let mut disposition: u32 = 0;
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(key_wide.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                Some(&mut disposition as *mut u32 as *mut REG_CREATE_KEY_DISPOSITION),
            );
            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to create/open registry key".into());
            }

            let data_bytes: &[u8] =
                std::slice::from_raw_parts(data_wide.as_ptr() as *const u8, data_wide.len() * 2);

            let status = RegSetValueExW(
                hkey,
                PCWSTR::from_raw(name_wide.as_ptr()),
                None,
                REG_SZ,
                Some(data_bytes),
            );
            let _ = RegCloseKey(hkey);

            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to write registry value".into());
            }
            Ok(())
        }
    }

    fn remove_value(&self) -> Result<(), Box<dyn std::error::Error>> {
        let name_wide: Vec<u16> = OsStr::new(APP_VALUE_NAME)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut hkey: HKEY = unsafe { std::mem::zeroed() };
        let key_wide: Vec<u16> = OsStr::new(RUN_KEY)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let mut disposition: u32 = 0;
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(key_wide.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                Some(&mut disposition as *mut u32 as *mut REG_CREATE_KEY_DISPOSITION),
            );
            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to open registry key".into());
            }

            let status = RegDeleteValueW(hkey, PCWSTR::from_raw(name_wide.as_ptr()));
            let _ = RegCloseKey(hkey);

            if status != windows::Win32::Foundation::ERROR_SUCCESS {
                return Err("Failed to delete registry value".into());
            }
            Ok(())
        }
    }
}

impl Default for AutostartService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_enabled_defaults_to_false() {
        let svc = AutostartService::new();
        assert!(!svc.is_enabled());
    }

    #[test]
    fn set_enabled_does_not_panic() {
        let svc = AutostartService::new();
        // set_enabled may fail in sandboxed environments, but shouldn't panic.
        let _ = svc.set_enabled(true);
        let _ = svc.set_enabled(false);
    }
}
