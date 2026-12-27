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
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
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
    pub fn kill_pid(&self, pid: u32) -> Result<(), windows::core::Error> {
        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            )?;
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
