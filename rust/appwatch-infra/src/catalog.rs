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

    #[error("Source cannot be removed: {source_name} (seed is built-in)")]
    SeedProtected { source_name: String },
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

/// Shared merge logic (C# `CatalogMerger`) works over any entry exposing the
/// three identity fields.
impl appwatch_core::catalog_merger::CatalogEntryLike for CatalogEntry {
    fn entry_name(&self) -> &str {
        &self.name
    }
    fn repo_owner(&self) -> &str {
        &self.repo_owner
    }
    fn repo_name(&self) -> &str {
        &self.repo_name
    }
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

    /// Remove a source by name. The seed source is built-in and cannot be
    /// removed (C# parity: `RemoveSource` rejects `CatalogSourceType.Seed`).
    pub fn remove_source(&mut self, name: &str) -> CatalogResult<()> {
        if matches!(self.sources.get(name), Some(CatalogSource::Seed)) {
            return Err(CatalogError::SeedProtected {
                source_name: name.to_string(),
            });
        }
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
    /// entries. Returns the number of newly added user entries.
    ///
    /// C# parity (`CatalogMerger.Merge`): user entries override seed/remote
    /// entries with the same owner/repo (user's config wins) instead of
    /// creating duplicates; user-only entries are appended alphabetically.
    pub fn merge_from_config(&mut self, config: &AppConfig) -> usize {
        // Existing user entries participate in the merge as-is.
        let mut user_entries: Vec<CatalogEntry> = self
            .entries
            .iter()
            .filter(|e| e.source == "user")
            .cloned()
            .collect();
        self.entries.retain(|e| e.source != "user");

        let mut added = 0usize;
        for app in &config.tracked_apps {
            let entry = CatalogEntry {
                name: app.name.clone(),
                repo_owner: app.repo_owner.clone(),
                repo_name: app.repo_name.clone(),
                description: app.description.clone(),
                category: app.category,
                source: "user".to_string(),
                update_kind: app.update_kind,
                strategy: app.strategy,
                winget_package_id: app.winget_package_id.clone(),
            };
            // Within the user side: same owner/repo → later tracked app wins.
            match user_entries.iter().position(|e| {
                e.repo_owner.eq_ignore_ascii_case(&app.repo_owner)
                    && e.repo_name.eq_ignore_ascii_case(&app.repo_name)
            }) {
                Some(idx) => user_entries[idx] = entry,
                None => {
                    user_entries.push(entry);
                    added += 1;
                }
            }
        }

        // User entries override seed/remote entries by owner/repo.
        let seed_refs: Vec<&CatalogEntry> = self.entries.iter().collect();
        let user_refs: Vec<&CatalogEntry> = user_entries.iter().collect();
        let merged = appwatch_core::catalog_merger::merge(&seed_refs, &user_refs);
        self.entries = merged.into_iter().cloned().collect();

        added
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

    #[test]
    fn merge_from_config_overrides_seed_entry_by_repo() {
        // C# CatalogMerger.Merge parity: user entry with the same owner/repo
        // replaces the seed entry instead of duplicating it.
        let mut svc = CatalogService::new();
        svc.add_seed_source("seed");
        svc.add_user_source();

        svc.add_entry(CatalogEntry {
            name: "yt-dlp".to_string(),
            repo_owner: "yt-dlp".to_string(),
            repo_name: "yt-dlp".to_string(),
            description: Some("original description".to_string()),
            category: AppCategory::Uncategorized,
            source: "seed".to_string(),
            update_kind: UpdateKind::PortableExe,
            strategy: UpdateStrategy::PortableReplace,
            winget_package_id: None,
        });

        let mut config = AppConfig::default();
        let mut app = TrackedApp::new(
            "yt-dlp".to_string(),
            "yt-dlp".to_string(),
            "yt-dlp".to_string(),
        );
        app.description = Some("my custom description".to_string());
        config.tracked_apps.push(app);

        let merged = svc.merge_from_config(&config);
        assert_eq!(merged, 1);

        // Single entry, user's description wins, attributed to "user".
        let all = svc.list(None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].description.as_deref(), Some("my custom description"));
        assert_eq!(all[0].source, "user");
    }

    #[test]
    fn merge_from_config_is_idempotent() {
        // Re-merging the same config must not create duplicates.
        let mut svc = CatalogService::new();
        svc.add_user_source();

        let mut config = AppConfig::default();
        config.tracked_apps.push(TrackedApp::new(
            "App A".to_string(),
            "owner".to_string(),
            "repo".to_string(),
        ));

        let first = svc.merge_from_config(&config);
        let second = svc.merge_from_config(&config);
        assert_eq!(first, 1);
        assert_eq!(second, 0, "re-merge must not add duplicates");
        assert_eq!(svc.list(None).len(), 1);
    }

    #[test]
    fn remove_source_rejects_seed() {
        // C# parity: the seed source is built-in and cannot be removed.
        let mut svc = CatalogService::new();
        svc.add_seed_source("seed");
        svc.add_user_source();

        let err = svc.remove_source("seed").unwrap_err();
        assert!(
            matches!(err, CatalogError::SeedProtected { .. }),
            "got: {err:?}"
        );

        // User source is removable.
        assert!(svc.remove_source("user").is_ok());
        // Unknown source still reports SourceNotFound.
        let err = svc.remove_source("nope").unwrap_err();
        assert!(
            matches!(err, CatalogError::SourceNotFound { .. }),
            "got: {err:?}"
        );
    }
}
