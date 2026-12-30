//! ShimService — manages CLI shim generation and user PATH registration.
//! Ported from C# AppWatch.Core.Domain.ShimService.
//!
//! Ensures any CLI-based tool tracked by AppWatch is immediately executable
//! from any terminal by creating lightweight .cmd wrapper scripts.

use std::fs;
use std::path::{Path, PathBuf};

/// Shim service — creates and manages CLI shims.
pub struct ShimService;

impl ShimService {
    /// Get the shims directory path.
    ///
    /// Default: `%LOCALAPPDATA%\AppWatchData\shims`
    pub fn shims_directory() -> PathBuf {
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
            let user_profile =
                std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Users\\Default".to_string());
            format!("{}\\AppData\\Local", user_profile)
        });

        Path::new(&local_app_data)
            .join("AppWatchData")
            .join("shims")
    }

    /// Ensure the shims directory exists on disk.
    pub fn ensure_directory_exists() -> Result<(), std::io::Error> {
        let shims_dir = Self::shims_directory();
        fs::create_dir_all(&shims_dir)?;
        Ok(())
    }

    /// Write a lightweight .cmd wrapper script forwarding all arguments to target executable.
    ///
    /// # Arguments
    /// * `shim_path` - Path to the .cmd file to create
    /// * `target_exe_path` - Path to the actual executable
    pub fn write_cmd_shim_file(
        shim_path: &Path,
        target_exe_path: &Path,
    ) -> Result<(), std::io::Error> {
        // Ensure parent directory exists
        if let Some(parent) = shim_path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Create .cmd script content
        let script = format!("@echo off\r\n\"{}\" %*\r\n", target_exe_path.display());

        fs::write(shim_path, script)?;
        Ok(())
    }

    /// Create or update a CLI shim in the shims directory for the specified executable.
    ///
    /// # Arguments
    /// * `command_name` - Name of the command (e.g., "git" or "git.exe")
    /// * `target_executable_path` - Path to the actual executable
    ///
    /// # Returns
    /// Path to the created shim file
    pub fn create_shim(
        command_name: &str,
        target_executable_path: &Path,
    ) -> Result<PathBuf, std::io::Error> {
        Self::ensure_directory_exists()?;

        let shims_dir = Self::shims_directory();
        let base_name = Path::new(command_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(command_name);

        let shim_path = shims_dir.join(format!("{}.cmd", base_name));

        Self::write_cmd_shim_file(&shim_path, target_executable_path)?;

        Ok(shim_path)
    }

    /// Pure merge: append `shims_entry` to `current_path` unless a semantically
    /// equal segment already exists (case-insensitive, trailing separators
    /// ignored). Never removes, reorders or truncates existing entries.
    fn merge_shims_entry(current_path: &str, shims_entry: &str) -> String {
        let shims_norm = shims_entry.trim_end_matches(['\\', '/']);
        let present = current_path
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|seg| seg.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(shims_norm));
        if present {
            return current_path.to_string();
        }
        if current_path.trim().is_empty() {
            shims_entry.to_string()
        } else {
            format!("{};{}", current_path.trim_end_matches(';'), shims_entry)
        }
    }

    /// Register the shims directory into the current user's persistent PATH environment variable.
    ///
    /// Safe & idempotent: does nothing if already present. **Never overwrites on
    /// a failed read** — when the current `Path` value cannot be read for any
    /// reason other than "does not exist", this aborts without writing. (An
    /// earlier revision opened the key with `KEY_WRITE` only, so the read died
    /// with ACCESS_DENIED, was mistaken for an empty PATH, and clobbered the
    /// user's whole PATH with the shims directory.)
    ///
    /// The value's registry type is preserved (REG_EXPAND_SZ stays REG_EXPAND_SZ;
    /// a missing value is created as REG_EXPAND_SZ, the Windows convention), and
    /// `WM_SETTINGCHANGE` is broadcast so Explorer and freshly launched
    /// processes pick the change up without a logoff.
    ///
    /// # Returns
    /// `true` if successful or already registered, `false` on error (nothing was written)
    #[cfg(windows)]
    pub fn ensure_in_user_path() -> bool {
        use windows::core::w;
        use windows::Win32::System::Registry::{
            HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE, SendMessageTimeoutW,
        };

        const ERROR_FILE_NOT_FOUND: u32 = 2;
        /// 32 KiB covers any realistic user PATH; RegQueryValueEx reports
        /// ERROR_MORE_DATA beyond it and we abort rather than guess.
        const PATH_BUF_BYTES: usize = 32 * 1024;

        let shims_dir = Self::shims_directory();
        let shims_entry = shims_dir
            .to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_string();

        // SAFETY: the key handle is opened and closed within this scope; the
        // buffers outlive every FFI call made with them; the broadcast's
        // lParam pointer outlives the synchronous SendMessageTimeoutW call.
        unsafe {
            let mut key = std::mem::zeroed();
            if !RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Environment"),
                None,
                KEY_READ | KEY_WRITE,
                &mut key,
            )
            .is_ok()
            {
                return false;
            }

            // Read the current PATH (unexpanded — %vars% stay literal).
            let mut buf = vec![0u8; PATH_BUF_BYTES];
            let mut len: u32 = buf.len() as u32;
            let mut vtype = REG_VALUE_TYPE(0);
            let query = RegQueryValueExW(
                key,
                w!("Path"),
                None,
                Some(&mut vtype),
                Some(buf.as_mut_ptr()),
                Some(&mut len),
            );
            let current = if query.is_ok() {
                if vtype != REG_SZ && vtype != REG_EXPAND_SZ {
                    let _ = RegCloseKey(key);
                    return false; // unexpected type — never touch it
                }
                let wide: Vec<u16> = buf[..len as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let mut s = String::from_utf16_lossy(&wide);
                while s.ends_with('\0') {
                    s.pop();
                }
                s
            } else if query.0 == ERROR_FILE_NOT_FOUND {
                String::new()
            } else {
                // Access denied, corrupt value, buffer too small — abort;
                // writing on a failed read is what clobbered user PATHs.
                let _ = RegCloseKey(key);
                return false;
            };

            let new_path = Self::merge_shims_entry(&current, &shims_entry);
            if new_path == current {
                let _ = RegCloseKey(key);
                return true; // already registered — idempotent no-op
            }

            // Preserve the original value type; a missing value becomes
            // REG_EXPAND_SZ (the Windows default for user PATH).
            let write_type = if current.is_empty() {
                REG_EXPAND_SZ
            } else {
                vtype
            };
            let wide: Vec<u16> = new_path.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_le_bytes()).collect();
            let written =
                RegSetValueExW(key, w!("Path"), None, write_type, Some(&bytes)).is_ok();
            let _ = RegCloseKey(key);
            if !written {
                return false;
            }

            // Notify Explorer so new processes see the change without logoff.
            let env_msg: Vec<u16> = "Environment\0".encode_utf16().collect();
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(env_msg.as_ptr() as *const _ as isize),
                SMTO_ABORTIFHUNG,
                5000,
                None,
            );
            true
        }
    }

    /// Register the shims directory into the current user's persistent PATH (non-Windows).
    ///
    /// On non-Windows platforms, this is a no-op that returns true.
    #[cfg(not(windows))]
    pub fn ensure_in_user_path() -> bool {
        // On non-Windows platforms, PATH management is typically handled by shell profiles
        // This is a no-op for now
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_shims_directory() {
        let shims_dir = ShimService::shims_directory();
        assert!(shims_dir.to_string_lossy().contains("AppWatchData"));
        assert!(shims_dir.to_string_lossy().ends_with("shims"));
    }

    #[test]
    fn test_write_cmd_shim_file() {
        let temp_dir = TempDir::new().unwrap();
        let shim_path = temp_dir.path().join("test.cmd");
        let target_exe = temp_dir.path().join("target.exe");

        // Create a dummy target executable
        fs::write(&target_exe, b"dummy").unwrap();

        // Write shim file
        let result = ShimService::write_cmd_shim_file(&shim_path, &target_exe);
        assert!(result.is_ok());

        // Verify shim file exists and has correct content
        assert!(shim_path.exists());
        let content = fs::read_to_string(&shim_path).unwrap();
        assert!(content.contains("@echo off"));
        assert!(content.contains("target.exe"));
        assert!(content.contains("%*"));
    }

    #[test]
    fn test_create_shim() {
        let temp_dir = TempDir::new().unwrap();

        // Note: This test will use the real shims directory
        // In a real scenario, you might want to mock this
        let target_exe = temp_dir.path().join("test-tool.exe");
        fs::write(&target_exe, b"dummy").unwrap();

        let result = ShimService::create_shim("test-tool", &target_exe);

        // Should succeed (directory will be created)
        assert!(result.is_ok());
        let shim_path = result.unwrap();
        assert!(shim_path.exists());
        assert!(shim_path.to_string_lossy().ends_with(".cmd"));
    }

    // NOTE: there is deliberately no test that calls `ensure_in_user_path` —
    // it writes the real HKCU\Environment\Path. The old test did exactly
    // that, and a revision with a broken read path clobbered the developer's
    // user PATH with the shims directory alone. The registry logic is covered
    // by the pure merge tests below; live-registry behaviour is verified by
    // hand.

    #[test]
    fn merge_shims_appends_to_existing_path() {
        let current = r"C:\Users\a\.cargo\bin;C:\Users\a\AppData\Local\Microsoft\WindowsApps";
        let merged = ShimService::merge_shims_entry(current, r"C:\Users\a\AppData\Local\AppWatchData\shims");
        assert_eq!(
            merged,
            r"C:\Users\a\.cargo\bin;C:\Users\a\AppData\Local\Microsoft\WindowsApps;C:\Users\a\AppData\Local\AppWatchData\shims"
        );
    }

    #[test]
    fn merge_shims_is_idempotent() {
        let current = r"C:\a;C:\b\AppWatchData\shims";
        // Already present (exact) — unchanged.
        assert_eq!(
            ShimService::merge_shims_entry(current, r"C:\b\AppWatchData\shims"),
            current
        );
        // Case-insensitive and trailing-separator tolerant.
        assert_eq!(
            ShimService::merge_shims_entry(current, r"C:\B\appwatchdata\SHIMS\"),
            current
        );
    }

    #[test]
    fn merge_shims_handles_empty_and_separators() {
        // Empty current PATH → shims only.
        assert_eq!(
            ShimService::merge_shims_entry("", r"C:\s"),
            r"C:\s"
        );
        assert_eq!(
            ShimService::merge_shims_entry("   ", r"C:\s"),
            r"C:\s"
        );
        // Trailing ';' must not produce a double separator.
        assert_eq!(
            ShimService::merge_shims_entry(r"C:\a;", r"C:\s"),
            r"C:\a;C:\s"
        );
    }

    #[test]
    fn merge_shims_never_removes_entries() {
        // Regression guard for the PATH-clobber incident: whatever the input,
        // the result contains every original segment.
        let current = r"C:\Users\a\.cargo\bin;C:\Users\a\AppData\Local\Microsoft\WindowsApps;C:\x";
        let merged = ShimService::merge_shims_entry(current, r"C:\Users\a\AppData\Local\AppWatchData\shims");
        for seg in current.split(';') {
            assert!(merged.contains(seg), "lost segment {seg} in {merged}");
        }
    }
}
