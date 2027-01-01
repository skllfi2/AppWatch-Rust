//! Process service — enumerate, check, and kill Windows processes.
//! Ported from C# AppWatch.Infrastructure.System.ProcessService.
//!
//! Uses Win32 ToolHelp API: CreateToolhelp32Snapshot / Process32FirstW /
//! Process32NextW for enumeration, OpenProcess / TerminateProcess for kill.
//! Access-denied errors are tolerated (graceful degradation for system
//! processes).

use std::path::Path;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};

/// Process service — enumerate, check, and kill processes by name.
pub struct ProcessService;

impl ProcessService {
    pub fn new() -> Self {
        Self
    }

    /// Check if a process with the given name is currently running.
    pub fn is_running(&self, process_name: &str) -> bool {
        self.find_pids_by_name(process_name).next().is_some()
    }

    /// Kill all processes matching the given name. Returns `true` if at
    /// least one process was terminated (or no matching processes existed).
    pub fn kill(&self, process_name: &str) -> bool {
        let mut killed_any = false;
        let mut found_any = false;

        for pid in self.find_pids_by_name(process_name) {
            found_any = true;
            if let Ok(()) = self.kill_pid(pid) {
                killed_any = true;
            }
        }

        if !found_any {
            return true;
        }
        killed_any
    }

    /// Kill a single process by PID.
    ///
    /// L1: the `TerminateProcess` result is checked, not discarded. A genuine
    /// failure (process still alive and not terminable) is surfaced so callers
    /// never proceed to replace files while the app is still running. A process
    /// that exited between enumeration and the kill also makes TerminateProcess
    /// fail, but the caller's goal (process not running) is already met — that
    /// race counts as success.
    pub fn kill_pid(&self, pid: u32) -> Result<(), windows::core::Error> {
        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            )?;
            let terminated = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
            match terminated {
                Ok(()) => Ok(()),
                Err(e) => {
                    if self.is_pid_alive(pid) {
                        Err(e)
                    } else {
                        Ok(())
                    }
                }
            }
        }
    }

    /// Stop every process whose executable image is exactly `exe_path`.
    ///
    /// Safety: unlike [`Self::kill`] (which matches bare process names and
    /// can collide with an unrelated application), candidates are verified
    /// by their full image path. Graceful first (`taskkill /PID`, which
    /// posts WM_CLOSE so the app can save state), then `TerminateProcess`
    /// for anything still alive after a 3-second wait. Returns `true` when
    /// nothing is running or everything matched was stopped.
    pub fn stop_by_exe_path(&self, exe_path: &Path) -> bool {
        // Candidate targets: the path as given, plus a ".exe"-suffixed
        // variant when the caller passed a bare process name.
        let mut targets = vec![path_key(exe_path)];
        if exe_path.extension().is_none() {
            targets.push(path_key(&exe_path.with_extension("exe")));
        }
        let Some(file_name) = exe_path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
        else {
            return true;
        };

        let mut matched: Vec<u32> = Vec::new();
        for pid in self.find_pids_by_name(&file_name) {
            if let Some(image) = self.image_path(pid)
                && targets.iter().any(|t| path_key(Path::new(&image)) == *t)
            {
                matched.push(pid);
            }
        }
        if matched.is_empty() {
            return true; // not running
        }

        // Graceful first: taskkill /PID posts WM_CLOSE and lets the app
        // save state; force only what ignores it.
        for pid in &matched {
            let _ = appwatch_core::process_utils::hidden_command("taskkill")
                .args(["/PID", &pid.to_string()])
                .status();
        }
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            if !matched.iter().any(|pid| self.is_pid_alive(*pid)) {
                return true;
            }
        }
        let mut ok = true;
        for pid in matched.into_iter().filter(|pid| self.is_pid_alive(*pid)) {
            ok &= self.kill_pid(pid).is_ok();
        }
        ok
    }

    /// Full executable image path of a PID, or `None` when the process is
    /// gone or the query is denied.
    fn image_path(&self, pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// Whether a PID is still alive (exit code STILL_ACTIVE).
    fn is_pid_alive(&self, pid: u32) -> bool {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut code: u32 = 0;
            let alive = GetExitCodeProcess(handle, &mut code).is_ok() && code == 259;
            let _ = CloseHandle(handle);
            alive
        }
    }

    // ── private helpers ──────────────────────────────────────────────

    fn find_pids_by_name<'a>(&'a self, process_name: &'a str) -> PidIterator<'a> {
        PidIterator::new(process_name)
    }
}

impl Default for ProcessService {
    fn default() -> Self {
        Self::new()
    }
}

/// Iterator over PIDs matching a process name.
struct PidIterator<'a> {
    _process_name: &'a str,
    pids: Vec<u32>,
    index: usize,
}

impl<'a> PidIterator<'a> {
    fn new(process_name: &'a str) -> Self {
        let mut pids: Vec<u32> = Vec::with_capacity(256);

        // ToolHelp32 doesn't easily give PIDs list; instead we iterate entries.
        // We'll collect PIDs by walking the snapshot.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot.is_err() {
                return Self {
                    _process_name: process_name,
                    pids,
                    index: 0,
                };
            }
            let snapshot = snapshot.unwrap();

            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let exe_name = extract_exe_name(&entry.szExeFile);
                let lower = exe_name.to_lowercase();
                let target = process_name.to_lowercase();
                if lower == target
                    || Path::new(&exe_name)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|f| f.to_lowercase() == target)
                        .unwrap_or(false)
                {
                    pids.push(entry.th32ProcessID);
                }
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }

            let _ = CloseHandle(snapshot);
        }

        Self {
            _process_name: process_name,
            pids,
            index: 0,
        }
    }
}

impl<'a> Iterator for PidIterator<'a> {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.pids.len() {
            let pid = self.pids[self.index];
            self.index += 1;
            Some(pid)
        } else {
            None
        }
    }
}

/// Extract the process name from a null-terminated WCHAR buffer.
fn extract_exe_name(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Normalized comparison key for image paths: canonical when resolvable,
/// else the path as-is — lowercased and trailing-separator-trimmed so
/// case and separator differences never split a match.
fn path_key(p: &Path) -> String {
    let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = canon
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_by_exe_path_missing_target_returns_true() {
        // Nothing can match a path that was never an executable; the call
        // must not fail the update over a non-running app.
        let svc = ProcessService::new();
        assert!(svc.stop_by_exe_path(Path::new(r"C:\definitely\not\installed\app-xyz123.exe")));
    }

    #[test]
    fn path_key_normalizes_case_and_separators() {
        let a = path_key(Path::new(r"C:\Tools\App.EXE"));
        let b = path_key(Path::new(r"c:\tools\app.exe"));
        assert_eq!(a, b);
    }

    #[test]
    fn is_running_current_process() {
        let svc = ProcessService::new();
        let exe = std::env::current_exe().ok();
        if let Some(path) = exe
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            assert!(svc.is_running(name));
        }
    }

    #[test]
    fn is_running_nonexistent() {
        let svc = ProcessService::new();
        assert!(!svc.is_running("nonexistent-app-xyz123.exe"));
    }

    #[test]
    fn kill_nonexistent_returns_true() {
        let svc = ProcessService::new();
        assert!(svc.kill("nonexistent-app-xyz123.exe"));
    }

    #[test]
    fn is_running_current_process_returns_true() {
        let svc = ProcessService::new();
        // Current process should always be running
        assert!(
            svc.is_running(
                std::env::current_exe()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
            )
        );
    }
}
