//! Config store — atomic JSON config persistence with corruption recovery.
//! Ported from C# AppWatch.Infrastructure.Config.JsonConfigStore.
//!
//! All writes are atomic (temp file + rename). Corrupted JSON is backed up
//! and replaced with defaults rather than crashing the app.

use appwatch_core::models::{AppConfig, TrackedApp};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors from config store operations.
#[derive(Debug, Error)]
pub enum ConfigStoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type ConfigStoreResult<T> = Result<T, ConfigStoreError>;

/// JSON-backed configuration store with atomic writes and corruption recovery.
pub struct JsonConfigStore {
    config_path: PathBuf,
}

impl JsonConfigStore {
    /// Create a new config store at `config_path`.
    pub fn new<P: Into<PathBuf>>(config_path: P) -> Self {
        Self {
            config_path: config_path.into(),
        }
    }

    /// Return the config file path.
    pub fn path(&self) -> &Path {
        &self.config_path
    }

    /// Load config from disk. Returns `AppConfig::default()` if the file is
    /// missing or contains corrupted JSON (the corrupted file is backed up
    /// first with a `.bak` suffix).
    pub async fn load(&self) -> ConfigStoreResult<AppConfig> {
        if !self
            .config_path
            .try_exists()
            .map_err(ConfigStoreError::Io)?
        {
            return Ok(AppConfig::default());
        }

        let contents = tokio::fs::read_to_string(&self.config_path)
            .await
            .map_err(ConfigStoreError::Io)?;

        match serde_json::from_str::<AppConfig>(&contents) {
            Ok(config) => Ok(config),
            Err(e) => {
                // Back up the corrupted file before replacing with defaults.
                let bak_path = format!("{}.bak", self.config_path.display());
                if let Err(io_err) = tokio::fs::rename(&self.config_path, &bak_path).await {
                    tracing::warn!(
                        "failed to back up corrupted config {}: {}",
                        self.config_path.display(),
                        io_err
                    );
                }
                tracing::warn!(
                    "corrupted config at {}, backed up, using defaults: {}",
                    self.config_path.display(),
                    e
                );
                Ok(AppConfig::default())
            }
        }
    }

    /// Save config to disk atomically: write to a temp file next to the
    /// target, then rename over it.
    pub async fn save(&self, config: &AppConfig) -> ConfigStoreResult<()> {
        let json = serde_json::to_string_pretty(config).map_err(ConfigStoreError::Serialization)?;

        let parent = self.config_path.parent().ok_or_else(|| {
            ConfigStoreError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "config path has no parent directory",
            ))
        })?;

        tokio::fs::create_dir_all(parent)
            .await
            .map_err(ConfigStoreError::Io)?;

        let temp_name = format!(
            ".{}.tmp.{}",
            self.config_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("config"),
            std::process::id()
        );
        let temp_path = parent.join(temp_name);

        tokio::fs::write(&temp_path, json)
            .await
            .map_err(ConfigStoreError::Io)?;

        if let Err(e) = tokio::fs::rename(&temp_path, &self.config_path).await {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(ConfigStoreError::Io(e));
        }

        Ok(())
    }

    /// Deduplicate tracked apps by `(repo_owner, repo_name)`, keeping the
    /// first occurrence. Modifies `config.tracked_apps` in place and returns
    /// the number of removed duplicates.
    pub fn deduplicate_tracked_apps(config: &mut AppConfig) -> usize {
        let mut seen: std::collections::HashSet<(String, String)> =
            std::collections::HashSet::new();
        let mut deduped: Vec<TrackedApp> = Vec::new();
        let mut removed = 0usize;

        for app in config.tracked_apps.drain(..) {
            let key = (app.repo_owner.clone(), app.repo_name.clone());
            if seen.insert(key) {
                deduped.push(app);
            } else {
                removed += 1;
            }
        }

        config.tracked_apps = deduped;
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn save_and_load_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let store = JsonConfigStore::new(&path);

        let config = AppConfig {
            auto_apply_updates: true,
            check_interval_hours: 12,
            ..AppConfig::default()
        };

        assert!(store.save(&config).await.is_ok());

        let loaded = store.load().await.unwrap();
        assert!(loaded.auto_apply_updates);
        assert_eq!(loaded.check_interval_hours, 12);
        assert_eq!(loaded.schema_version, 2);
    }

    #[tokio::test]
    async fn load_missing_returns_defaults() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nonexistent.json");
        let store = JsonConfigStore::new(&path);

        let config = store.load().await.unwrap();
        assert_eq!(config.schema_version, 2);
        assert!(!config.auto_apply_updates);
    }

    #[tokio::test]
    async fn corrupted_json_backs_up_and_defaults() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, "{ not valid json {{").unwrap();

        let store = JsonConfigStore::new(&path);
        let config = store.load().await.unwrap();

        // Defaults returned.
        assert_eq!(config.schema_version, 2);
        assert!(!config.auto_apply_updates);

        // Corrupted file backed up.
        let bak_path = format!("{}.bak", path.display());
        assert!(std::path::Path::new(&bak_path).exists());
    }

    #[tokio::test]
    async fn deduplicate_tracked_apps_removes_dupes() {
        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp::new(
            "App A".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        ));
        config.tracked_apps.push(TrackedApp::new(
            "App A duplicate".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        ));
        config.tracked_apps.push(TrackedApp::new(
            "App B".to_string(),
            "other".to_string(),
            "repo".to_string(),
        ));

        let removed = JsonConfigStore::deduplicate_tracked_apps(&mut config);
        assert_eq!(removed, 1);
        assert_eq!(config.tracked_apps.len(), 2);
        assert_eq!(config.tracked_apps[0].name, "App A");
        assert_eq!(config.tracked_apps[1].name, "App B");
    }

    #[tokio::test]
    async fn save_creates_parent_dirs() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("sub").join("deep").join("config.json");
        let store = JsonConfigStore::new(&path);

        let config = AppConfig::default();
        assert!(store.save(&config).await.is_ok());
        assert!(path.exists());
    }

    #[tokio::test]
    async fn path_returns_config_path() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let store = JsonConfigStore::new(&path);
        assert_eq!(store.path(), path);
    }

    #[tokio::test]
    async fn new_creates_store() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let _store = JsonConfigStore::new(&path);
    }

    #[tokio::test]
    async fn deduplicate_empty_config() {
        let mut config = AppConfig::default();
        let removed = JsonConfigStore::deduplicate_tracked_apps(&mut config);
        assert_eq!(removed, 0);
        assert!(config.tracked_apps.is_empty());
    }

    #[tokio::test]
    async fn deduplicate_no_dupes() {
        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp::new(
            "App1".to_string(),
            "o1".to_string(),
            "r1".to_string(),
        ));
        config.tracked_apps.push(TrackedApp::new(
            "App2".to_string(),
            "o2".to_string(),
            "r2".to_string(),
        ));
        let removed = JsonConfigStore::deduplicate_tracked_apps(&mut config);
        assert_eq!(removed, 0);
        assert_eq!(config.tracked_apps.len(), 2);
    }
}
