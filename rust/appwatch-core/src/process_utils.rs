//! Shared helpers for launching child processes.
//!
//! On Windows, console child processes (winget, scoop, choco, PowerShell,
//! console tools) allocate and show their own console window unless the
//! parent passes `CREATE_NO_WINDOW`. All internal tool invocations go
//! through [`no_window`] so the app behaves like a polished GUI application
//! and never flashes cmd/PowerShell windows at the user.

use std::process::Command;

/// Windows creation flag: do not allocate a new console window for the child.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Suppress the console window for a child process (Windows only, no-op elsewhere).
///
/// GUI children (installers, explorer) are unaffected: the flag only prevents
/// console allocation, it never hides a GUI window. Stdio piped/captured by
/// the caller keeps working as usual.
pub fn no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

/// Convenience: build a `Command` for `program` with the no-console flag already
/// applied. Equivalent to `Command::new(program)` + [`no_window`].
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    no_window(&mut cmd);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_command_builds() {
        let cmd = hidden_command("cmd");
        // Building with the flag applied must not panic; not running it here
        // keeps the test platform-independent.
        let _ = cmd.get_program();
    }

    #[cfg(windows)]
    #[test]
    fn no_window_keeps_output_capture_working() {
        let mut cmd = Command::new("cmd.exe");
        no_window(&mut cmd);
        let out = cmd.args(["/C", "echo hello"]).output().unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "hello");
    }
}
