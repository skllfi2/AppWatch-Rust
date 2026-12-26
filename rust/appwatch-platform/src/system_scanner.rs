//! System scanner — discovers installed applications on Windows.
//! Ported from C# AppWatch.Infrastructure.System.InstalledAppScanner.
//!
//! Scans the Windows registry uninstall keys (HKLM and HKCU) to enumerate
//! installed applications, their names, versions, and install locations.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
    RegEnumKeyExW, RegGetValueW,
};
use windows::core::PCWSTR;

const UNINSTALL_KEYS: [(&str, HKEY); 3] = [
    (
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        HKEY_LOCAL_MACHINE,
    ),
    (
        "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        HKEY_LOCAL_MACHINE,
    ),
    (
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        HKEY_CURRENT_USER,
    ),
];

/// An installed application discovered by the system scanner.
#[derive(Debug, Clone)]
pub struct InstalledApp {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<PathBuf>,
}

/// System scanner - discovers installed applications from registry uninstall keys.
pub struct SystemScanner;

impl SystemScanner {
    pub fn new() -> Self {
        Self
    }

    /// Scan all known uninstall registry keys and return installed applications.
    pub fn scan(&self) -> Vec<InstalledApp> {
        let mut apps = Vec::new();

        for (key_path, hkey) in &UNINSTALL_KEYS {
            if let Ok(mut found) = self.scan_key(*hkey, key_path) {
                apps.append(&mut found);
            }
        }

        // Deduplicate by name.
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));

        apps
    }

    /// Scan a single registry uninstall key for installed applications.
    fn scan_key(
        &self,
        hkey: HKEY,
        key_path: &str,
    ) -> Result<Vec<InstalledApp>, Box<dyn std::error::Error>> {
        let mut apps = Vec::new();

        let key_wide: Vec<u16> = OsStr::new(key_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut hkey_out: HKEY = unsafe { std::mem::zeroed() };
        let status = unsafe {
            windows::Win32::System::Registry::RegOpenKeyExW(
                hkey,
                PCWSTR::from_raw(key_wide.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey_out,
            )
        };

        if status != ERROR_SUCCESS {
            return Ok(apps);
        }

        let mut index: u32 = 0;
        loop {
            let mut subkey_name: [u16; 256] = [0; 256];
            let mut subkey_name_size: u32 = subkey_name.len() as u32;

            let status = unsafe {
                RegEnumKeyExW(
                    hkey_out,
                    index,
                    Some(windows::core::PWSTR(subkey_name.as_mut_ptr())),
                    &mut subkey_name_size,
                    None,
                    None,
                    None,
                    None,
                )
            };

            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS {
                break;
            }

            // Convert subkey name to string.
            let subkey_name_str =
                String::from_utf16_lossy(&subkey_name[..subkey_name_size as usize]);

            // Open the subkey to read its values.
            let mut sub_hkey: HKEY = unsafe { std::mem::zeroed() };
            let subkey_wide: Vec<u16> = OsStr::new(&subkey_name_str)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            let sub_status = unsafe {
                windows::Win32::System::Registry::RegOpenKeyExW(
                    hkey_out,
                    PCWSTR::from_raw(subkey_wide.as_ptr()),
                    Some(0),
                    KEY_READ,
                    &mut sub_hkey,
                )
            };

            if sub_status != ERROR_SUCCESS {
                index += 1;
                continue;
            }

            // Read DisplayName.
            let display_name = self.read_reg_value(sub_hkey, "DisplayName");
            let display_version = self.read_reg_value(sub_hkey, "DisplayVersion");
            let publisher = self.read_reg_value(sub_hkey, "Publisher");
            let install_location_str = self.read_reg_value(sub_hkey, "InstallLocation");
            let install_location = if install_location_str.is_empty() {
                None
            } else {
                Some(PathBuf::from(install_location_str))
            };

            unsafe {
                let _ = RegCloseKey(sub_hkey);
            }

            if !display_name.is_empty() {
                apps.push(InstalledApp {
                    name: display_name,
                    version: if display_version.is_empty() {
                        None
                    } else {
                        Some(display_version)
                    },
                    publisher: if publisher.is_empty() {
                        None
                    } else {
                        Some(publisher)
                    },
                    install_location,
                });
            }

            index += 1;
        }

        unsafe {
            let _ = RegCloseKey(hkey_out);
        }

        Ok(apps)
    }

    /// Read a registry string value from an open key.
    fn read_reg_value(&self, hkey: HKEY, value_name: &str) -> String {
        let value_wide: Vec<u16> = OsStr::new(value_name)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut buf_size: u32 = 0;
        let mut buf_type: u32 = 0;

        // First call: get required buffer size.
        let status = unsafe {
            RegGetValueW(
                hkey,
                PCWSTR::null(),
                PCWSTR::from_raw(value_wide.as_ptr()),
                RRF_RT_REG_SZ,
                Some(&mut buf_type as *mut u32 as *mut _),
                None,
                Some(&mut buf_size),
            )
        };

        if status != ERROR_SUCCESS {
            return String::new();
        }

        let mut buf: Vec<u16> = vec![0u16; buf_size as usize / 2 + 1];
        let status = unsafe {
            RegGetValueW(
                hkey,
                PCWSTR::null(),
                PCWSTR::from_raw(value_wide.as_ptr()),
                RRF_RT_REG_SZ,
                Some(&mut buf_type as *mut u32 as *mut _),
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut buf_size),
            )
        };

        if status != ERROR_SUCCESS {
            return String::new();
        }

        // buf_size is in bytes, convert to u16 count.
        let len = (buf_size as usize / 2).saturating_sub(1); // Exclude null terminator.
        String::from_utf16_lossy(&buf[..len])
    }
}

impl Default for SystemScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_scanner() {
        let _scanner = SystemScanner::new();
    }

    #[test]
    fn scan_returns_vec() {
        let scanner = SystemScanner::new();
        let apps = scanner.scan();
        // Scan should not panic and return a Vec (possibly empty).
        let _ = apps.len();
    }

    #[test]
    fn uninstall_keys_count_is_three() {
        assert_eq!(UNINSTALL_KEYS.len(), 3);
    }

    #[test]
    fn installed_app_struct_has_required_fields() {
        let app = InstalledApp {
            name: "Test App".to_string(),
            version: Some("1.0.0".to_string()),
            publisher: Some("Test Publisher".to_string()),
            install_location: Some(PathBuf::from("C:\\Program Files\\TestApp")),
        };
        assert_eq!(app.name, "Test App");
        assert_eq!(app.version, Some("1.0.0".to_string()));
    }
}
