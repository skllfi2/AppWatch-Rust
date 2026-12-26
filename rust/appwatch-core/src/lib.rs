//! AppWatch Core — domain logic ported from C# AppWatch.Core.
//! Pure Rust, no UI or OS dependencies.
//!
//! Modules:
//! - models: TrackedApp, AppConfig, ReleaseInfo, CatalogEntry, etc.
//! - decision_engine: UpdateDecisionEngine — pure function for update evaluation
//! - policy: UpdatePolicy — consent gate for auto-applying updates
//! - gate: UpdateGate — per-app update lock
//! - trust_policy: InstallerTrustPolicy — Authenticode gating
//! - version_parser: VersionParser — semantic version parsing
//! - checksum_parser: ChecksumParser — SHA-256 checksum parsing
//! - markdown_cleaner: MarkdownCleaner — lightweight markdown to text
//! - asset_content: AssetContent — archive vs single-file classification
//! - profile_manager: ProfileManager — export/import manifests
//! - app_paths: AppPaths — data/config/install paths incl. portable mode
//! - update_sources: UpdateSourceRegistry + UpdateSourceProvider trait
//! - asset_selector: AssetSelector, PlatformAssetFilter, asset_arch_rank
//! - version_detector: VersionDetector, SystemVersionResolver
//! - winget_parser: WingetOutputParser, WingetUpgradeFilter
//! - preflight: Preflight — disk-space guard before update application
//! - update_health_check: UpdateHealthCheck — post-install health verification
//! - update_error_hints: UpdateErrorHints — human-readable error hints
//! - repository_blacklist_filter: RepositoryBlacklistFilter — blocklisted repos
//! - version_archive: VersionArchive — archived version pruning policy
//! - virus_total: VirusTotal — file hash reputation lookup

pub mod app_paths;
pub mod preflight;
pub mod update_health_check;
pub mod update_error_hints;
pub mod repository_blacklist_filter;
pub mod version_archive;
pub mod virus_total;
pub mod asset_content;
pub mod asset_selector;
pub mod checksum_parser;
pub mod decision_engine;
pub mod gate;
pub mod markdown_cleaner;
pub mod models;
pub mod policy;
pub mod profile_manager;
pub mod trust_policy;
pub mod update_sources;
pub mod version_detector;
pub mod version_parser;
pub mod winget_parser;
