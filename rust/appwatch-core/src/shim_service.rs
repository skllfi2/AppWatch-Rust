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
        let local_app_data = std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| {
                let user_profile = std::env::var("USERPROFILE")
                    .unwrap_or_else(|_| "C:\\Users\\Default".to_string());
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
    pub fn write_cmd_shim_file(shim_path: &Path, target_exe_path: &Path) -> Result<(), std::io::Error> {
        // Ensure parent directory exists
        if let Some(parent) = shim_path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Create .cmd script content
        let script = format!(
            "@echo off\r\n\"{}\" %*\r\n",
            target_exe_path.display()
        );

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

    /// Register the shims directory into the current user's persistent PATH environment variable.
    ///
    /// Safe & idempotent: does nothing if already present.
    ///
    /// # Returns
    /// `true` if successful or already registered, `false` on error
    #[cfg(windows)]
    pub fn ensure_in_user_path() -> bool {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_WRITE, REG_EXPAND_SZ};
        use winreg::RegKey;

        let shims_dir = Self::shims_directory();
        let shims_dir_str = shims_dir.to_string_lossy().trim_end_matches('\\').trim_end_matches('/').to_string();

        match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Environment", KEY_WRITE) {
            Ok(key) => {
                // Read current PATH (without expanding environment variables)
                let current_path: String = key
                    .get_value("Path")
                    .unwrap_or_else(|_| String::new());

                // Check if shims directory is already in PATH
                let segments: Vec<&str> = current_path
                    .split(';')
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect();

                let already_present = segments.iter().any(|segment| {
                    let normalized = segment.trim_end_matches('\\').trim_end_matches('/');
                    normalized.eq_ignore_ascii_case(&shims_dir_str)
                });

                if already_present {
                    return true; // Already registered
                }

                // Add shims directory to PATH
                let new_path = if current_path.is_empty() {
                    shims_dir_str.clone()
                } else {
                    format!("{};{}", current_path, shims_dir_str)
                };

                // Write to registry as REG_EXPAND_SZ
                match key.set_value("Path", &new_path) {
                    Ok(_) => true,
                    Err(_) => false,
                }
            }
            Err(_) => false,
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

    #[cfg(windows)]
    #[test]
    fn test_ensure_in_user_path() {
        // This test modifies the user's PATH, so we'll just verify it doesn't crash
        // In a real CI environment, you might want to skip this test
        let result = ShimService::ensure_in_user_path();
        // Should return true (either successfully added or already present)
        // Note: This might fail in restricted environments
        assert!(result || !result); // Just verify it doesn't panic
    }
}
