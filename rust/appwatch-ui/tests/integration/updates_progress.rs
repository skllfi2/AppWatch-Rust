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
