//! Update history store — persists completed update operations.
//! Ported from C# AppWatch.Infrastructure.UpdateHistoryStore.
//!
//! History entries are appended to a JSON file under DataRoot/history.json.

use appwatch_core::models::UpdateHistoryEntry;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors from update history store operations.
#[derive(Debug, Error)]
pub enum UpdateHistoryStoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type UpdateHistoryStoreResult<T> = Result<T, UpdateHistoryStoreError>;

/// Persisted update history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateHistoryRecord {
    pub app_name: String,
    pub from_version: String,
    pub to_version: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub success: bool,
    pub detail: Option<String>,
    pub release_notes: Option<String>,
}

/// Append-only update history store.
pub struct UpdateHistoryStore {
    history_file: PathBuf,
}

impl UpdateHistoryStore {
    /// Create a new history store backed by `history_file`.
    pub fn new<P: Into<PathBuf>>(history_file: P) -> Self {
        Self {
            history_file: history_file.into(),
        }
    }

    /// Return the history file path.
    pub fn path(&self) -> &Path {
        &self.history_file
    }

    /// Load all history entries from disk. Returns empty if missing/corrupt.
    pub async fn load(&self) -> UpdateHistoryStoreResult<Vec<UpdateHistoryRecord>> {
        if !self
            .history_file
            .try_exists()
            .map_err(UpdateHistoryStoreError::Io)?
        {
            return Ok(Vec::new());
        }

        let contents = tokio::fs::read_to_string(&self.history_file)
            .await
            .map_err(UpdateHistoryStoreError::Io)?;

        if contents.trim().is_empty() {
            return Ok(Vec::new());
        }

        let entries: Vec<UpdateHistoryRecord> =
            serde_json::from_str(&contents).map_err(UpdateHistoryStoreError::Json)?;
        Ok(entries)
    }

    /// Append a new entry and persist the full history.
    pub async fn append(&self, entry: &UpdateHistoryEntry) -> UpdateHistoryStoreResult<()> {
        let mut entries = self.load().await?;

        entries.push(UpdateHistoryRecord {
            app_name: entry.app_name.clone(),
            from_version: entry.from_version.clone(),
            to_version: entry.to_version.clone(),
            timestamp: entry.timestamp,
            success: entry.success,
            detail: entry.detail.clone(),
            release_notes: entry.release_notes.clone(),
        });

        // Keep only the most recent 500 entries.
        entries.drain(..entries.len().saturating_sub(500));

        self.save_all(&entries).await
    }

    /// Clear all history entries.
    pub async fn clear(&self) -> UpdateHistoryStoreResult<()> {
        self.save_all(&Vec::new()).await
    }

    async fn save_all(&self, entries: &[UpdateHistoryRecord]) -> UpdateHistoryStoreResult<()> {
        if let Some(parent) = self.history_file.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(UpdateHistoryStoreError::Io)?;
        }

        let json = serde_json::to_string_pretty(entries).map_err(UpdateHistoryStoreError::Json)?;
        tokio::fs::write(&self.history_file, json)
            .await
            .map_err(UpdateHistoryStoreError::Io)?;

        Ok(())
    }
}

impl Default for UpdateHistoryStore {
    fn default() -> Self {
        Self::new(PathBuf::from("history.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appwatch_core::models::now_utc;
    use tempfile::TempDir;

    #[tokio::test]
    async fn append_and_load_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);

        let entry = UpdateHistoryEntry {
            app_name: "TestApp".to_string(),
            from_version: "1.0.0".to_string(),
            to_version: "2.0.0".to_string(),
            timestamp: now_utc(),
            success: true,
            detail: None,
            release_notes: None,
        };

        assert!(store.append(&entry).await.is_ok());

        let loaded = store.load().await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].app_name, "TestApp");
        assert_eq!(loaded[0].to_version, "2.0.0");
        assert!(loaded[0].success);
    }

    #[tokio::test]
    async fn missing_file_returns_empty() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nonexistent.json");
        let store = UpdateHistoryStore::new(&path);

        let entries = store.load().await.unwrap();
        assert!(entries.is_empty());
    }

    #[tokio::test]
    async fn clear_removes_all_entries() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);

        let entry = UpdateHistoryEntry {
            app_name: "App".to_string(),
            from_version: "1.0.0".to_string(),
            to_version: "2.0.0".to_string(),
            timestamp: now_utc(),
            success: true,
            detail: None,
            release_notes: None,
        };
        store.append(&entry).await.unwrap();
        store.clear().await.unwrap();

        let loaded = store.load().await.unwrap();
        assert!(loaded.is_empty());
    }

    #[tokio::test]
    async fn append_multiple_entries_preserves_order() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);

        for i in 1..=5 {
            let entry = UpdateHistoryEntry {
                app_name: format!("App{}", i),
                from_version: "1.0.0".to_string(),
                to_version: format!("2.0.{}", i),
                timestamp: now_utc(),
                success: true,
                detail: None,
                release_notes: None,
            };
            store.append(&entry).await.unwrap();
        }

        let loaded = store.load().await.unwrap();
        assert_eq!(loaded.len(), 5);
        assert_eq!(loaded[0].app_name, "App1");
        assert_eq!(loaded[4].app_name, "App5");
    }

    #[tokio::test]
    async fn failed_entry_stored_with_success_false() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);

        let entry = UpdateHistoryEntry {
            app_name: "FailedApp".to_string(),
            from_version: "1.0.0".to_string(),
            to_version: "2.0.0".to_string(),
            timestamp: now_utc(),
            success: false,
            detail: Some("Install failed".to_string()),
            release_notes: None,
        };
        store.append(&entry).await.unwrap();

        let loaded = store.load().await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(!loaded[0].success);
        assert_eq!(loaded[0].detail, Some("Install failed".to_string()));
    }

    #[tokio::test]
    async fn path_returns_history_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);
        assert_eq!(store.path(), path);
    }

    #[tokio::test]
    async fn new_creates_store() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let _store = UpdateHistoryStore::new(&path);
    }

    #[tokio::test]
    async fn clear_empty_history() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("history.json");
        let store = UpdateHistoryStore::new(&path);
        // Clearing empty history should not error.
        assert!(store.clear().await.is_ok());
    }
}
