//! UpdateGate — per-app update lock.
//! Ported from C# AppWatch.Core.Domain.UpdateGate.
//!
//! All mutating paths (Apply/Install, card button, toast button, background
//! auto-apply) funnel through the engine — a second concurrent operation on
//! the SAME app is refused cleanly instead of racing on files, processes
//! and the ".old" backup.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Result of [`UpdateGate::try_acquire`] — drops the lock on the app when it
/// goes out of scope.
///
/// Holds an `Arc<UpdateGate>` (S3 fix): the previous raw `*const UpdateGate`
/// was a use-after-free waiting to happen — `AppState` declares
/// `update_gate: Arc<UpdateGate>` BEFORE `gate_holders: HashMap<_, Releaser>`,
/// so on drop the gate's last `Arc` was freed first and every live Releaser's
/// `Drop` then dereferenced freed memory (exit/crash while an update was in
/// flight). The Arc clone keeps the gate alive exactly as long as any Releaser
/// does, and removes the `unsafe` entirely.
pub struct Releaser {
    gate: Arc<UpdateGate>,
    key: String,
}

impl Drop for Releaser {
    fn drop(&mut self) {
        if !self.key.is_empty() {
            self.gate.release(&self.key);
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
    /// Takes the gate by `Arc` so the returned [`Releaser`] can keep it alive
    /// (S3). Poison-safe: if another thread panicked while holding the gate, we
    /// recover the lock instead of panicking.
    pub fn try_acquire(gate: &Arc<UpdateGate>, app_key: &str) -> Option<Releaser> {
        let app_key = app_key.trim().to_lowercase();
        if app_key.is_empty() {
            return None;
        }
        {
            let mut busy = gate.lock.lock().unwrap_or_else(|e| e.into_inner());
            if !busy.insert(app_key.clone()) {
                return None;
            }
        }
        Some(Releaser {
            gate: Arc::clone(gate),
            key: app_key,
        })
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

    fn gate() -> Arc<UpdateGate> {
        Arc::new(UpdateGate::new())
    }

    #[test]
    fn acquire_then_release() {
        let g = gate();
        let releaser = UpdateGate::try_acquire(&g, "app1").unwrap();
        assert!(g.is_busy("app1"));
        drop(releaser);
        assert!(!g.is_busy("app1"));
    }

    #[test]
    fn double_acquire_returns_none() {
        let g = gate();
        let _r1 = UpdateGate::try_acquire(&g, "app1").unwrap();
        let r2 = UpdateGate::try_acquire(&g, "app1");
        assert!(r2.is_none());
    }

    #[test]
    fn case_insensitive_app_key() {
        let g = gate();
        let _r1 = UpdateGate::try_acquire(&g, "App1").unwrap();
        let r2 = UpdateGate::try_acquire(&g, "app1");
        assert!(r2.is_none());
    }

    #[test]
    fn empty_key_returns_none() {
        let g = gate();
        assert!(UpdateGate::try_acquire(&g, "").is_none());
        assert!(UpdateGate::try_acquire(&g, "   ").is_none());
    }

    #[test]
    fn multiple_apps_can_lock_concurrently() {
        let g = gate();
        let _r1 = UpdateGate::try_acquire(&g, "App1").unwrap();
        let _r2 = UpdateGate::try_acquire(&g, "App2").unwrap();
        let _r3 = UpdateGate::try_acquire(&g, "App3").unwrap();
        // All different apps should be able to lock.
    }

    #[test]
    fn release_allows_reacquire() {
        let g = gate();
        let r1 = UpdateGate::try_acquire(&g, "App1").unwrap();
        drop(r1);
        let r2 = UpdateGate::try_acquire(&g, "App1");
        assert!(r2.is_some());
    }

    /// S3 regression: a Releaser outliving the original `Arc` binding must keep
    /// the gate alive (no use-after-free on drop). Simulates AppState drop
    /// order — the last non-Releaser Arc goes away while a Releaser is live.
    #[test]
    fn releaser_keeps_gate_alive_after_outer_arc_drops() {
        let g = gate();
        let releaser = UpdateGate::try_acquire(&g, "app1").unwrap();
        let busy_while_held = {
            // The only other Arc handle drops here; the Releaser's Arc clone
            // must keep the gate (and its lock) alive.
            drop(g);
            // Still reachable through the Releaser's own Arc.
            releaser.gate.is_busy("app1")
        };
        assert!(busy_while_held);
        drop(releaser);
        // After the Releaser drops, the lock is released and the gate frees
        // cleanly (no panic, no UAF).
    }

    #[test]
    fn new_creates_gate() {
        let _gate = UpdateGate::new();
    }
}
