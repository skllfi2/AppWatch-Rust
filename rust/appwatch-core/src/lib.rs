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
//! - feed_web_client: FeedWebReleaseClient — RSS/Atom/web page release fetching
//! - catalog_search: CatalogSearch — fuzzy catalog search with scoring
//! - catalog_merger: CatalogMerger — seed/user/multi-source catalog merge
//! - path_macro_resolver: PathMacroResolver — portable path macro expansion
//! - background_check_order: BackgroundCheckOrder — rate-limit-aware check ordering
//! - shim_service: ShimService — CLI shim generation and PATH registration
//! - system_adoption_scanner: SystemAdoptionScanner — discover installed tools
//! - console_tool_runner: ConsoleToolRunner — execute package manager operations
//! - package_tool_update: PackageToolUpdate — package tool update DTO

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
pub mod feed_web_client;
pub mod catalog_search;
pub mod catalog_merger;
pub mod path_macro_resolver;
pub mod background_check_order;
pub mod shim_service;
pub mod system_adoption_scanner;
pub mod console_tool_runner;
pub mod package_tool_update;
pub mod process_utils;
