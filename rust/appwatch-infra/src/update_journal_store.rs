//! Update journal store — persists in-flight / pending update operations.
//! Ported from C# AppWatch.Infrastructure.UpdateJournalStore.
//!
//! Used to recover updates that were interrupted (e.g., process killed mid-apply).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors from update journal store operations.
#[derive(Debug, Error)]
pub enum UpdateJournalStoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type UpdateJournalStoreResult<T> = Result<T, UpdateJournalStoreError>;

/// Stage of an in-flight update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateStage {
    Downloading,
    Verifying,
    Applying,
    HealthCheck,
    Done,
}

/// A pending (in-flight or interrupted) update operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingUpdate {
    pub app_key: String,
    pub stage: UpdateStage,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub started_utc: chrono::DateTime<chrono::Utc>,
    pub backup_path: Option<String>,
}

/// Journal of pending updates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateJournal {
    pub pending: Vec<PendingUpdate>,
}

/// Persisted update journal store.
pub struct UpdateJournalStore {
    journal_file: PathBuf,
}

impl UpdateJournalStore {
    /// Create a new journal store backed by `journal_file`.
    pub fn new<P: Into<PathBuf>>(journal_file: P) -> Self {
        Self {
            journal_file: journal_file.into(),
        }
    }

    /// Return the journal file path.
    pub fn path(&self) -> &Path {
        &self.journal_file
    }

    /// Load the journal from disk. Returns empty journal if missing/corrupt.
    pub async fn load(&self) -> UpdateJournalStoreResult<UpdateJournal> {
        if !self
            .journal_file
            .try_exists()
            .map_err(UpdateJournalStoreError::Io)?
        {
            return Ok(UpdateJournal {
                pending: Vec::new(),
            });
        }

        let contents = tokio::fs::read_to_string(&self.journal_file)
            .await
            .map_err(UpdateJournalStoreError::Io)?;

        if contents.trim().is_empty() {
            return Ok(UpdateJournal {
                pending: Vec::new(),
            });
        }

        let journal: UpdateJournal =
            serde_json::from_str(&contents).map_err(UpdateJournalStoreError::Json)?;
        Ok(journal)
    }

    /// Save the full journal to disk.
    pub async fn save(&self, journal: &UpdateJournal) -> UpdateJournalStoreResult<()> {
        if let Some(parent) = self.journal_file.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(UpdateJournalStoreError::Io)?;
        }

        let json = serde_json::to_string_pretty(journal).map_err(UpdateJournalStoreError::Json)?;
        tokio::fs::write(&self.journal_file, json)
            .await
            .map_err(UpdateJournalStoreError::Io)?;

        Ok(())
    }

    /// Add or replace a pending update for `app_key`.
    pub async fn upsert_pending(&self, pending: PendingUpdate) -> UpdateJournalStoreResult<()> {
        let mut journal = self.load().await?;

        journal.pending.retain(|p| p.app_key != pending.app_key);
        journal.pending.push(pending);

        self.save(&journal).await
    }

    /// Remove a pending update for `app_key`.
    pub async fn remove_pending(&self, app_key: &str) -> UpdateJournalStoreResult<()> {
        let mut journal = self.load().await?;
        journal.pending.retain(|p| p.app_key != app_key);
        self.save(&journal).await
    }

    /// Clear all pending updates (e.g. after successful startup recovery).
    pub async fn clear(&self) -> UpdateJournalStoreResult<()> {
        self.save(&UpdateJournal {
            pending: Vec::new(),
        })
        .await
    }
}

impl Default for UpdateJournalStore {
    fn default() -> Self {
        Self::new(PathBuf::from("journal.json"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appwatch_core::models::now_utc;
    use tempfile::TempDir;

    #[tokio::test]
    async fn upsert_and_load_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);

        let pending = PendingUpdate {
            app_key: "TestApp".to_string(),
            stage: UpdateStage::Downloading,
            from_version: Some("1.0.0".to_string()),
            to_version: Some("2.0.0".to_string()),
            started_utc: now_utc(),
            backup_path: Some("/tmp/backup".to_string()),
        };

        assert!(store.upsert_pending(pending.clone()).await.is_ok());

        let journal = store.load().await.unwrap();
        assert_eq!(journal.pending.len(), 1);
        assert_eq!(journal.pending[0].app_key, "TestApp");
        assert_eq!(journal.pending[0].stage, UpdateStage::Downloading);
    }

    #[tokio::test]
    async fn remove_pending_removes_entry() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);

        let pending = PendingUpdate {
            app_key: "App".to_string(),
            stage: UpdateStage::Applying,
            from_version: None,
            to_version: None,
            started_utc: now_utc(),
            backup_path: None,
        };
        store.upsert_pending(pending).await.unwrap();
        store.remove_pending("App").await.unwrap();

        let journal = store.load().await.unwrap();
        assert!(journal.pending.is_empty());
    }

    #[tokio::test]
    async fn upsert_replaces_existing() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);

        let p1 = PendingUpdate {
            app_key: "App".to_string(),
            stage: UpdateStage::Downloading,
            from_version: None,
            to_version: None,
            started_utc: now_utc(),
            backup_path: None,
        };
        let p2 = PendingUpdate {
            app_key: "App".to_string(),
            stage: UpdateStage::HealthCheck,
            from_version: None,
            to_version: None,
            started_utc: now_utc(),
            backup_path: None,
        };

        store.upsert_pending(p1).await.unwrap();
        store.upsert_pending(p2).await.unwrap();

        let journal = store.load().await.unwrap();
        assert_eq!(journal.pending.len(), 1);
        assert_eq!(journal.pending[0].stage, UpdateStage::HealthCheck);
    }

    #[tokio::test]
    async fn upsert_different_apps_coexist() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);

        let p1 = PendingUpdate {
            app_key: "App1".to_string(),
            stage: UpdateStage::Downloading,
            from_version: None,
            to_version: None,
            started_utc: now_utc(),
            backup_path: None,
        };
        let p2 = PendingUpdate {
            app_key: "App2".to_string(),
            stage: UpdateStage::Verifying,
            from_version: None,
            to_version: None,
            started_utc: now_utc(),
            backup_path: None,
        };

        store.upsert_pending(p1).await.unwrap();
        store.upsert_pending(p2).await.unwrap();

        let journal = store.load().await.unwrap();
        assert_eq!(journal.pending.len(), 2);
    }

    #[tokio::test]
    async fn missing_file_returns_empty() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nonexistent.json");
        let store = UpdateJournalStore::new(&path);

        let journal = store.load().await.unwrap();
        assert!(journal.pending.is_empty());
    }

    #[tokio::test]
    async fn path_returns_journal_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);
        assert_eq!(store.path(), path);
    }

    #[tokio::test]
    async fn new_creates_store() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let _store = UpdateJournalStore::new(&path);
    }

    #[tokio::test]
    async fn remove_nonexistent_pending() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);
        // Removing nonexistent pending should not error.
        assert!(store.remove_pending("Nonexistent").await.is_ok());
    }

    #[tokio::test]
    async fn load_empty_journal() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("journal.json");
        let store = UpdateJournalStore::new(&path);
        let journal = store.load().await.unwrap();
        assert!(journal.pending.is_empty());
    }
}
