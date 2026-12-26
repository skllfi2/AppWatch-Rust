//! Integration tests for Update Journal + Progress Events (Phase 2, P1).
//! Tests-first: written before implementation.
//! Verifies that pending updates are tracked in journal and progress
//! events are delivered to UI state.

use appwatch_core::models::now_utc;
use appwatch_core::models::{TrackedApp, UpdateStatus, UpdateStrategy};
use appwatch_infra::update_journal_store::{PendingUpdate, UpdateJournalStore, UpdateStage};
use appwatch_ui::{AppState, HostCommand, UpdateProgress};
use tempfile::TempDir;

fn tracked_app_available(name: &str) -> TrackedApp {
    let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
    app.last_check_status = Some(UpdateStatus::UpdateAvailable);
    app.current_version = Some("1.0.0".to_string());
    app.strategy = UpdateStrategy::Auto;
    app
}

#[test]
fn app_state_has_empty_progress_map_initially() {
    let s = AppState::new();
    assert!(s.update_progress.lock().unwrap().is_empty());
}

#[test]
fn get_update_progress_returns_progress_when_set() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("TestApp"));

    // Manually set progress (simulating what dispatch/engine would do)
    {
        let mut progress = s.update_progress.lock().unwrap();
        progress.insert(
            "TestApp".to_string(),
            UpdateProgress {
                key: "TestApp".to_string(),
                stage: UpdateStage::Downloading,
                fraction: 0.5,
            },
        );
    }

    // Dispatch GetUpdateProgress
    let result = s.dispatch(HostCommand::GetUpdateProgress {
        key: "TestApp".to_string(),
    });

    assert!(matches!(result, appwatch_ui::CommandResult::Data { .. }));
    if let appwatch_ui::CommandResult::Data { value } = result {
        assert!(value.contains("TestApp"));
        assert!(value.contains("0")); // UpdateStage::Downloading as u32 = 0
        assert!(value.contains("0.50"));
    }
}

#[test]
fn get_update_progress_returns_error_when_no_progress() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::GetUpdateProgress {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn dispatch_check_app_updates_sets_checking_progress() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("TestApp"));

    let result = s.dispatch(HostCommand::CheckAppUpdates {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));

    // Progress should be set to checking stage
    let progress = s.update_progress.lock().unwrap();
    assert!(progress.contains_key("TestApp"));
    let p = progress.get("TestApp").unwrap();
    assert_eq!(p.stage, UpdateStage::Downloading); // checking maps to downloading for progress purposes
    assert_eq!(p.fraction, 0.0);
}

#[tokio::test]
async fn journal_store_upsert_and_stage_transition() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("journal.json");
    let store = UpdateJournalStore::new(&path);

    // Initial upsert
    let pending = PendingUpdate {
        app_key: "TestApp".to_string(),
        stage: UpdateStage::Downloading,
        from_version: Some("1.0.0".to_string()),
        to_version: Some("2.0.0".to_string()),
        started_utc: now_utc(),
        backup_path: None,
    };
    assert!(store.upsert_pending(pending.clone()).await.is_ok());

    // Stage transition: Downloading -> Verifying
    let pending2 = PendingUpdate {
        app_key: "TestApp".to_string(),
        stage: UpdateStage::Verifying,
        from_version: Some("1.0.0".to_string()),
        to_version: Some("2.0.0".to_string()),
        started_utc: now_utc(),
        backup_path: None,
    };
    assert!(store.upsert_pending(pending2.clone()).await.is_ok());

    // Verify only one entry exists with new stage
    let journal = store.load().await.unwrap();
    assert_eq!(journal.pending.len(), 1);
    assert_eq!(journal.pending[0].stage, UpdateStage::Verifying);
    assert_eq!(journal.pending[0].app_key, "TestApp");
}

#[test]
fn update_progress_done_stage() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("TestApp"));

    // Set progress to Done.
    {
        let mut progress = s.update_progress.lock().unwrap();
        progress.insert(
            "TestApp".to_string(),
            UpdateProgress {
                key: "TestApp".to_string(),
                stage: UpdateStage::Done,
                fraction: 1.0,
            },
        );
    }

    let progress = s.update_progress.lock().unwrap();
    let p = progress.get("TestApp").unwrap();
    assert_eq!(p.stage, UpdateStage::Done);
    assert_eq!(p.fraction, 1.0);
}

#[test]
fn multiple_apps_have_independent_progress() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("App One"));
    s.tracked_apps.push(tracked_app_available("App Two"));

    {
        let mut progress = s.update_progress.lock().unwrap();
        progress.insert(
            "App One".to_string(),
            UpdateProgress {
                key: "App One".to_string(),
                stage: UpdateStage::Downloading,
                fraction: 0.3,
            },
        );
        progress.insert(
            "App Two".to_string(),
            UpdateProgress {
                key: "App Two".to_string(),
                stage: UpdateStage::Verifying,
                fraction: 0.7,
            },
        );
    }

    let progress = s.update_progress.lock().unwrap();
    let p1 = progress.get("App One").unwrap();
    let p2 = progress.get("App Two").unwrap();
    assert_eq!(p1.stage, UpdateStage::Downloading);
    assert_eq!(p1.fraction, 0.3);
    assert_eq!(p2.stage, UpdateStage::Verifying);
    assert_eq!(p2.fraction, 0.7);
}

#[tokio::test]
async fn journal_store_remove_pending_removes_entry() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("journal.json");
    let store = UpdateJournalStore::new(&path);

    let pending = PendingUpdate {
        app_key: "TestApp".to_string(),
        stage: UpdateStage::Downloading,
        from_version: Some("1.0.0".to_string()),
        to_version: Some("2.0.0".to_string()),
        started_utc: now_utc(),
        backup_path: None,
    };
    assert!(store.upsert_pending(pending.clone()).await.is_ok());
    assert!(store.remove_pending("TestApp").await.is_ok());

    let journal = store.load().await.unwrap();
    assert!(journal.pending.is_empty());
}

#[tokio::test]
async fn journal_store_upsert_nonexistent_then_load_empty() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("journal.json");
    let store = UpdateJournalStore::new(&path);

    // Remove pending from empty journal - should not error.
    assert!(store.remove_pending("Nonexistent").await.is_ok());

    let journal = store.load().await.unwrap();
    assert!(journal.pending.is_empty());
}

#[test]
fn app_state_has_empty_progress_map_initially() {
    let s = AppState::new();
    assert!(s.update_progress.lock().unwrap().is_empty());
}

#[test]
fn get_update_progress_returns_error_when_no_progress() {
    let mut s = AppState::new();
    let result = s.dispatch(HostCommand::GetUpdateProgress {
        key: "UnknownApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Error { .. }));
}

#[test]
fn get_update_progress_returns_progress_when_set() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("TestApp"));

    // Manually set progress (simulating what dispatch/engine would do)
    {
        let mut progress = s.update_progress.lock().unwrap();
        progress.insert(
            "TestApp".to_string(),
            UpdateProgress {
                key: "TestApp".to_string(),
                stage: UpdateStage::Downloading,
                fraction: 0.5,
            },
        );
    }

    // Dispatch GetUpdateProgress
    let result = s.dispatch(HostCommand::GetUpdateProgress {
        key: "TestApp".to_string(),
    });

    assert!(matches!(result, appwatch_ui::CommandResult::Data { .. }));
    if let appwatch_ui::CommandResult::Data { value } = result {
        assert!(value.contains("TestApp"));
        assert!(value.contains("0")); // UpdateStage::Downloading as u32 = 0
        assert!(value.contains("0.50"));
    }
}

#[test]
fn dispatch_check_app_updates_sets_checking_progress() {
    let mut s = AppState::new();
    s.tracked_apps.push(tracked_app_available("TestApp"));

    let result = s.dispatch(HostCommand::CheckAppUpdates {
        key: "TestApp".to_string(),
    });
    assert!(matches!(result, appwatch_ui::CommandResult::Ok));

    // Progress should be set to checking stage
    let progress = s.update_progress.lock().unwrap();
    assert!(progress.contains_key("TestApp"));
    let p = progress.get("TestApp").unwrap();
    assert_eq!(p.stage, UpdateStage::Downloading); // checking maps to downloading for progress purposes
    assert_eq!(p.fraction, 0.0);
}
