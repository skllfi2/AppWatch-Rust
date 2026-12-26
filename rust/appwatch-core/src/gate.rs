//! UpdateGate — per-app update lock.
//! Ported from C# AppWatch.Core.Domain.UpdateGate.
//!
//! All mutating paths (Apply/Install, card button, toast button, background
//! auto-apply) funnel through the engine — a second concurrent operation on
//! the SAME app is refused cleanly instead of racing on files, processes
//! and the ".old" backup.

use std::collections::HashSet;
use std::sync::Mutex;

/// Result of `try_acquire`. Call `drop()` or `dispose()` to release.
pub struct Releaser {
    gate: *const UpdateGate,
    key: String,
}

impl Releaser {
    pub fn new(gate: *const UpdateGate, key: String) -> Self {
        Self { gate, key }
    }
}

impl Drop for Releaser {
    fn drop(&mut self) {
        if !self.key.is_empty() {
            unsafe {
                (*self.gate).release(&self.key);
            }
        }
    }
}

/// Per-app update lock. All mutating paths funnel through this.
pub struct UpdateGate {
    lock: Mutex<HashSet<String>>,
}

impl UpdateGate {
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(HashSet::new()),
        }
    }

    /// Claims the app for an update. Returns a `Releaser`, or `None` when already updating.
    ///
    /// Poison-safe: if another thread panicked while holding the gate, we recover
    /// the lock instead of panicking.
    pub fn try_acquire(&self, app_key: &str) -> Option<Releaser> {
        let app_key = app_key.trim().to_lowercase();
        if app_key.is_empty() {
            return None;
        }
        let mut busy = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if !busy.insert(app_key.clone()) {
            return None;
        }
        drop(busy); // release lock before creating Releaser (which needs the gate pointer)
        Some(Releaser::new(self as *const UpdateGate, app_key))
    }

    pub fn is_busy(&self, app_key: &str) -> bool {
        let key = app_key.trim().to_lowercase();
        let busy = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        busy.contains(&key)
    }

    fn release(&self, app_key: &str) {
        let key = app_key.trim().to_lowercase();
        let mut busy = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        busy.remove(&key);
    }
}

impl Default for UpdateGate {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_then_release() {
        let gate = UpdateGate::new();
        let releaser = gate.try_acquire("app1").unwrap();
        assert!(gate.is_busy("app1"));
        drop(releaser);
        assert!(!gate.is_busy("app1"));
    }

    #[test]
    fn double_acquire_returns_none() {
        let gate = UpdateGate::new();
        let _r1 = gate.try_acquire("app1").unwrap();
        let r2 = gate.try_acquire("app1");
        assert!(r2.is_none());
    }

    #[test]
    fn case_insensitive_app_key() {
        let gate = UpdateGate::new();
        let _r1 = gate.try_acquire("App1").unwrap();
        let r2 = gate.try_acquire("app1");
        assert!(r2.is_none());
    }

    #[test]
    fn empty_key_returns_none() {
        let gate = UpdateGate::new();
        assert!(gate.try_acquire("").is_none());
        assert!(gate.try_acquire("   ").is_none());
    }

    #[test]
    fn multiple_apps_can_lock_concurrently() {
        let gate = UpdateGate::new();
        let _r1 = gate.try_acquire("App1").unwrap();
        let _r2 = gate.try_acquire("App2").unwrap();
        let _r3 = gate.try_acquire("App3").unwrap();
        // All different apps should be able to lock.
    }

    #[test]
    fn release_allows_reacquire() {
        let gate = UpdateGate::new();
        let r1 = gate.try_acquire("App1").unwrap();
        drop(r1);
        let r2 = gate.try_acquire("App1");
        assert!(r2.is_some());
    }

    #[test]
    fn new_creates_gate() {
        let _gate = UpdateGate::new();
    }
}
