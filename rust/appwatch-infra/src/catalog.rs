//! Catalog service — seed, user, and remote catalog entry management.
//! Ported from C# AppWatch.App.Catalog.CatalogService.
//!
//! Catalog entries come from three sources: seed (bundled), user (local
//! additions), and remote (downloaded catalog files). Sources can be
//! enabled/disabled/removed independently.

use appwatch_core::models::{AppCategory, AppConfig, UpdateKind, UpdateStrategy};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Errors from catalog service operations.
#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Catalog entry not found: {app_name}")]
    NotFound { app_name: String },

    #[error("Source not found: {source_name}")]
    SourceNotFound { source_name: String },
}

pub type CatalogResult<T> = Result<T, CatalogError>;

/// A single catalog entry — an app available for installation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub name: String,
    pub repo_owner: String,
    pub repo_name: String,
    pub description: Option<String>,
    pub category: AppCategory,
    pub source: String, // "seed" | "user" | "remote:<name>"
    pub update_kind: UpdateKind,
    pub strategy: UpdateStrategy,
    pub winget_package_id: Option<String>,
}

/// A catalog source (seed / user / remote).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum CatalogSource {
    Seed,
    User,
    Remote {
        name: String,
        url: String,
        enabled: bool,
    },
}

/// Catalog service — merges seed + user + remote entries.
pub struct CatalogService {
    sources: HashMap<String, CatalogSource>,
    entries: Vec<CatalogEntry>,
}

impl CatalogService {
    pub fn new() -> Self {
        Self {
            sources: HashMap::new(),
            entries: Vec::new(),
        }
    }

    /// Register a seed source (bundled with the app, always enabled).
    pub fn add_seed_source(&mut self, name: &str) {
        self.sources.insert(name.to_string(), CatalogSource::Seed);
    }

    /// Register the user source (local additions).
    pub fn add_user_source(&mut self) {
        self.sources.insert("user".to_string(), CatalogSource::User);
    }

    /// Register a remote catalog source.
    pub fn add_remote_source(&mut self, name: &str, url: &str, enabled: bool) {
        self.sources.insert(
            name.to_string(),
            CatalogSource::Remote {
                name: name.to_string(),
                url: url.to_string(),
                enabled,
            },
        );
    }

    /// Enable or disable a remote source by name.
    pub fn set_source_enabled(&mut self, name: &str, enabled: bool) -> CatalogResult<()> {
        match self.sources.get_mut(name) {
            Some(CatalogSource::Remote { enabled: e, .. }) => {
                *e = enabled;
                Ok(())
            }
            Some(_) => Err(CatalogError::SourceNotFound {
                source_name: name.to_string(),
            }),
            None => Err(CatalogError::SourceNotFound {
                source_name: name.to_string(),
            }),
        }
    }

    /// Remove a source by name.
    pub fn remove_source(&mut self, name: &str) -> CatalogResult<()> {
        if self.sources.remove(name).is_some() {
            Ok(())
        } else {
            Err(CatalogError::SourceNotFound {
                source_name: name.to_string(),
            })
        }
    }

    /// Add a single catalog entry (from user or remote source).
    pub fn add_entry(&mut self, entry: CatalogEntry) {
        self.entries.push(entry);
    }

    /// Remove a catalog entry by name. Returns `Ok(())` if found and removed,
    /// `Err(CatalogError::NotFound)` otherwise.
    pub fn remove_entry(&mut self, name: &str) -> CatalogResult<()> {
        let before = self.entries.len();
        self.entries.retain(|e| !e.name.eq_ignore_ascii_case(name));
        if self.entries.len() < before {
            Ok(())
        } else {
            Err(CatalogError::NotFound {
                app_name: name.to_string(),
            })
        }
    }

    /// Remove every entry that came from `source` (id prefix match, e.g. "user" or
    /// "remote:name"). Returns how many were removed.
    pub fn clear_source_entries(&mut self, source: &str) -> usize {
        let before = self.entries.len();
        let prefix = format!("{source}:");
        self.entries
            .retain(|e| e.source != source && !e.source.starts_with(&prefix));
        before - self.entries.len()
    }

    /// Merge entries from `AppConfig.tracked_apps` into the catalog as user
    /// entries. Returns the number of entries merged.
    pub fn merge_from_config(&mut self, config: &AppConfig) -> usize {
        let before = self.entries.len();
        for app in &config.tracked_apps {
            self.entries.push(CatalogEntry {
                name: app.name.clone(),
                repo_owner: app.repo_owner.clone(),
                repo_name: app.repo_name.clone(),
                description: app.description.clone(),
                category: app.category,
                source: "user".to_string(),
                update_kind: app.update_kind,
                strategy: app.strategy,
                winget_package_id: app.winget_package_id.clone(),
            });
        }
        self.entries.len() - before
    }

    /// List all catalog entries, optionally filtered by source.
    pub fn list(&self, source_filter: Option<&str>) -> Vec<&CatalogEntry> {
        self.entries
            .iter()
            .filter(|e| {
                source_filter
                    .is_none_or(|sf| e.source == sf || e.source.starts_with(&format!("{sf}:")))
            })
            .collect()
    }

    /// Find a catalog entry by name.
    pub fn find(&self, app_name: &str) -> CatalogResult<&CatalogEntry> {
        self.entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(app_name))
            .ok_or_else(|| CatalogError::NotFound {
                app_name: app_name.to_string(),
            })
    }

    /// Return all registered sources.
    pub fn sources(&self) -> Vec<&CatalogSource> {
        self.sources.values().collect()
    }
}

impl Default for CatalogService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appwatch_core::models::TrackedApp;

    #[test]
    fn add_and_list_entries() {
        let mut svc = CatalogService::new();
        svc.add_seed_source("seed");
        svc.add_user_source();

        svc.add_entry(CatalogEntry {
            name: "Git".to_string(),
            repo_owner: "git-for-windows".to_string(),
            repo_name: "git".to_string(),
            description: Some("Version control system".to_string()),
            category: AppCategory::DevToolsAndCli,
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableExe,
            strategy: UpdateStrategy::PortableReplace,
            winget_package_id: Some("Git.Git".to_string()),
        });

        let all = svc.list(None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "Git");

        let seeded = svc.list(Some("seed"));
        assert_eq!(seeded.len(), 1);
    }

    #[test]
    fn find_entry_by_name() {
        let mut svc = CatalogService::new();
        svc.add_entry(CatalogEntry {
            name: "7-Zip".to_string(),
            repo_owner: "7zip".to_string(),
            repo_name: "7zip".to_string(),
            description: None,
            category: AppCategory::SystemUtilities,
            source: "user".to_string(),
            update_kind: UpdateKind::PortableExe,
            strategy: UpdateStrategy::PortableReplace,
            winget_package_id: None,
        });

        let found = svc.find("7-Zip").unwrap();
        assert_eq!(found.repo_owner, "7zip");

        assert!(svc.find("Nonexistent").is_err());
    }

    #[test]
    fn source_enable_disable_and_remove() {
        let mut svc = CatalogService::new();
        svc.add_remote_source("myrepo", "https://example.com/catalog.json", true);

        // Disable.
        assert!(svc.set_source_enabled("myrepo", false).is_ok());
        match svc.sources().first().unwrap() {
            CatalogSource::Remote { enabled, .. } => assert!(!enabled),
            _ => panic!("expected Remote source"),
        }

        // Remove.
        assert!(svc.remove_source("myrepo").is_ok());
        assert!(svc.sources().is_empty());
    }

    #[test]
    fn merge_from_config_adds_user_entries() {
        let mut svc = CatalogService::new();
        svc.add_user_source();

        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp::new(
            "App A".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        ));
        config.tracked_apps.push(TrackedApp::new(
            "App B".to_string(),
            "owner2".to_string(),
            "repo2".to_string(),
        ));

        let merged = svc.merge_from_config(&config);
        assert_eq!(merged, 2);

        let user_entries = svc.list(Some("user"));
        assert_eq!(user_entries.len(), 2);
    }

}
