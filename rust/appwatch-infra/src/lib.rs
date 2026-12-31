//! AppWatch infrastructure — GitHub API, file store, WinGet, config.
//! Wave 2: All modules fully implemented.
//!
//! - sources/: non-GitHub source providers (GitLab, GitVerse, Feed/Web)

pub mod background_monitor;
pub mod catalog;
pub mod config_store;
pub mod file_store;
pub mod github_client;
pub mod self_update;
pub mod sources;
pub mod update_engine;
pub mod update_history_store;
pub mod update_journal_store;
#[cfg(windows)]
pub mod updater;
pub mod updater_view;
pub mod version_store;
pub mod virus_total_client;
pub mod winget;
