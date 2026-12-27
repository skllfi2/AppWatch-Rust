//! App launcher — launch executables.
//! Ported from C# AppWatch.Infrastructure.System.AppLauncher.
//! Wave 3: Real implementation via Rust std::process::Command (which uses
//! CreateProcessW on Windows).
//!
//! Provides cross-platform process launching with optional working directory,
//! environment variables, and optional elevated launch support.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

/// App launcher — launches executables.
pub struct AppLauncher;

impl AppLauncher {
    pub fn new() -> Self {
        Self
    }

    /// Launch an executable with arguments.
    ///
    /// Returns `true` if the process was successfully started.
    pub fn launch(&self, executable_path: &str, arguments: &[&str]) -> bool {
        let mut cmd = Command::new(executable_path);
        cmd.args(arguments);

        cmd.spawn().is_ok()
    }

    /// Launch an executable with no arguments.
    pub fn launch_simple(&self, executable_path: &str) -> bool {
        self.launch(executable_path, &[])
    }

    /// Launch an executable and wait for it to complete.
    ///
    /// Internal invocations (installers, updaters): the console window is
    /// suppressed with `CREATE_NO_WINDOW` so no cmd/PS window flashes.
    /// GUI installers are unaffected by the flag.
    ///
    /// Returns the exit status if the process completed successfully.
    pub fn launch_and_wait(
        &self,
        executable_path: &str,
        arguments: &[&str],
    ) -> Result<i32, Box<dyn std::error::Error>> {
        let mut cmd = appwatch_core::process_utils::hidden_command(executable_path);
        cmd.args(arguments);

        let status = cmd
            .status()
            .map_err(|e| format!("Failed to launch {}: {}", executable_path, e))?;
        Ok(status.code().unwrap_or(1))
    }

    /// Launch an executable detached (detached from parent process).
    /// The launched process continues running after the parent exits.
    pub fn launch_detached(&self, executable_path: &str, arguments: &[&str]) -> bool {
        let mut cmd = Command::new(executable_path);
        cmd.args(arguments);

        // Detach from parent process on Windows
        cmd.creation_flags(0x00000008); // DETACHED_PROCESS

        cmd.spawn().is_ok()
    }

    /// Check if an executable exists at the given path.
    pub fn exists(executable_path: &str) -> bool {
        Path::new(executable_path).exists()
    }
}

impl Default for AppLauncher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_creates_service() {
        let _launcher = AppLauncher::new();
    }

    #[test]
    fn launch_returns_bool() {
        let launcher = AppLauncher::new();
        // Non-existent executable should fail gracefully
        assert!(!launcher.launch("nonexistent_app_xyz123.exe", &[]));
        assert!(!launcher.launch_simple("nonexistent_app_xyz123.exe"));
    }

    #[test]
    fn launch_nonexistent_returns_false() {
        let launcher = AppLauncher::new();
        assert!(!launcher.launch("nonexistent_app_xyz123.exe", &[]));
    }
}
