//! AppWatch UI — Rune-based port of AppWatch.App (WinUI 3 replacement).
//! Wave 4: Rune UI implementation.
//!
//! `AppState` owns the real configuration (`AppConfig`), resolved `AppPaths`,
//! update history and journal, and dispatches host commands that persist to
//! disk. Views no longer use demo/mock data.
//!
//! Real service wiring: `appwatch-infra` and `appwatch-platform` services are
//! stored behind `Arc<Mutex<...>>` so they can be accessed from async dispatch
//! closures without cloning the whole `AppState`.

use anomaly_rune_ui::PaletteState;
use appwatch_core::gate::{Releaser, UpdateGate};
use appwatch_core::{
    app_paths::AppPaths,
    models::{
        AppCategory, AppConfig, AppTheme, SystemArchitecture, TrackedApp, UpdateCheckResult,
        UpdateHistoryEntry, UpdateKind, UpdateStatus, UpdateStrategy,
    },
};
use appwatch_infra::{
    background_monitor::BackgroundMonitor,
    catalog::CatalogService,
    file_store::FileStore,
    github_client::GitHubClient,
    update_engine::{ApplyResult, UpdateEngine},
    update_history_store::UpdateHistoryStore,
    version_store::VersionStore,
    winget::WingetService,
};
#[cfg(windows)]
use appwatch_platform::{
    autostart::AutostartService, dialog_service::DialogService, icons::IconExtractor,
    launcher::AppLauncher, process::ProcessService, shortcuts::ShortcutService,
    sound::SoundService, system_scanner::SystemScanner, theme::ThemeService,
    trust::InstallerTrustService,
};
use rune::{AppHandle, Cx, Pixels, TextEdit};
use rune_kit::{SelectState, TableState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;

pub mod components;
pub mod localization;
pub mod theme;
pub mod tray;
#[cfg(windows)]
pub mod updater;
pub mod views;
/// Windows 11 (Fluent / Mica) appearance: the «layer on Mica» palettes, the
/// system accent read and the backdrop request shared by window creation and
/// the Settings hot-toggle.
pub mod win11;

pub use localization::{Language, Localization};
pub use theme::Theme;

// Re-export journal store types from infra for use in progress tracking.
#[cfg(windows)]
pub use appwatch_infra::update_journal_store::{PendingUpdate, UpdateJournalStore, UpdateStage};
#[cfg(not(windows))]
pub use appwatch_infra::update_journal_store::{PendingUpdate, UpdateJournalStore, UpdateStage};

/// Progress of an update operation for UI display.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateProgress {
    /// App key (name) being updated.
    pub key: String,
    /// Current stage of the operation.
    pub stage: UpdateStage,
    /// Completion fraction (0.0 ..= 1.0).
    pub fraction: f32,
}

/// Embedded localization dictionaries (compiled in from JSON assets).
pub(crate) const EN_JSON: &str = include_str!("../assets/i18n/en.json");
pub(crate) const RU_JSON: &str = include_str!("../assets/i18n/ru.json");

/// Rasterized app-icon cap (points) for card avatars — matches the 40 pt
/// monogram tile, so extracted icons and fallback tiles measure identically.
pub const ICON_TILE_PT: u32 = 40;

/// Catalog entry shown in the catalog view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub name: String,
    pub description: String,
    pub package_id: String,
    pub current_version: Option<String>,
    pub latest_version: Option<String>,
    #[serde(default)]
    pub repo_owner: String,
    #[serde(default)]
    pub repo_name: String,
    /// Raw category key from the catalog JSON ("utility", "development", ...).
    #[serde(default)]
    pub category: String,
    /// Source id: "seed", "user" or "remote:<name>".
    #[serde(default)]
    pub source: String,
    /// Raw update kind key from the catalog JSON ("installer", "portable_zip", ...).
    #[serde(default)]
    pub update_kind: String,
    #[serde(default)]
    pub executable_name: Option<String>,
    #[serde(default)]
    pub process_name: Option<String>,
    #[serde(default)]
    pub ignore_prereleases: bool,
    #[serde(default)]
    pub winget_package_id: Option<String>,
}

/// Map a raw catalog category key to [`AppCategory`].
pub fn category_from_key(key: &str) -> AppCategory {
    match key.trim().to_ascii_lowercase().as_str() {
        "development" | "devtools" | "dev" => AppCategory::DevToolsAndCli,
        "ai" | "ai_and_llm" | "llm" => AppCategory::AiAndLlm,
        "media" => AppCategory::Media,
        "network" => AppCategory::Network,
        "productivity" => AppCategory::Productivity,
        "utility" | "utilities" | "system" | "security" | "system_utilities" => {
            AppCategory::SystemUtilities
        }
        _ => AppCategory::Uncategorized,
    }
}

/// Canonical category key for an [`AppCategory`].
pub fn category_key(category: AppCategory) -> &'static str {
    match category {
        AppCategory::DevToolsAndCli => "development",
        AppCategory::AiAndLlm => "ai",
        AppCategory::SystemUtilities => "utility",
        AppCategory::Media => "media",
        AppCategory::Network => "network",
        AppCategory::Productivity => "productivity",
        AppCategory::Uncategorized => "other",
    }
}

/// Map a raw catalog update-kind key to [`UpdateKind`].
pub fn update_kind_from_key(key: &str) -> UpdateKind {
    match key.trim().to_ascii_lowercase().as_str() {
        "portable_exe" | "portableexe" | "exe" => UpdateKind::PortableExe,
        "installer" | "msi" | "inno" | "nsis" => UpdateKind::Installer,
        "winget" | "wingetpackage" => UpdateKind::WingetPackage,
        "external" | "externallauncher" => UpdateKind::External,
        "feed" | "feedorweb" | "web" => UpdateKind::FeedOrWeb,
        _ => UpdateKind::PortableZip,
    }
}

/// Canonical catalog key for an [`UpdateKind`].
pub fn update_kind_key(kind: UpdateKind) -> &'static str {
    match kind {
        UpdateKind::PortableZip => "portable_zip",
        UpdateKind::PortableExe => "portable_exe",
        UpdateKind::Installer => "installer",
        UpdateKind::WingetPackage => "winget",
        UpdateKind::External => "external",
        UpdateKind::FeedOrWeb => "feed",
    }
}

/// Parse a catalog JSON document (`{ "entries": [ ... ] }`) into UI catalog entries.
pub fn parse_catalog_json(json: &str, source: &str) -> Vec<CatalogEntry> {
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(entries) = doc.get("entries").and_then(|e| e.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let Some(name) = entry.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        let owner = entry
            .get("repoOwner")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let repo = entry
            .get("repoName")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let winget = entry
            .get("wingetPackageId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let package_id = if owner.is_empty() && repo.is_empty() {
            winget.clone().unwrap_or_else(|| name.to_string())
        } else {
            format!("{owner}/{repo}")
        };
        out.push(CatalogEntry {
            name: name.to_string(),
            description: entry
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string(),
            package_id,
            current_version: None,
            latest_version: None,
            repo_owner: owner,
            repo_name: repo,
            category: entry
                .get("category")
                .and_then(|c| c.as_str())
                .unwrap_or("other")
                .to_string(),
            source: source.to_string(),
            update_kind: entry
                .get("updateKind")
                .and_then(|c| c.as_str())
                .unwrap_or("portable_zip")
                .to_string(),
            executable_name: entry
                .get("executableName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            process_name: entry
                .get("processName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            ignore_prereleases: entry
                .get("ignorePreReleases")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            winget_package_id: winget,
        });
    }
    out
}

/// Convert a UI catalog entry into the infra catalog entry stored in `CatalogService`.
pub fn catalog_entry_to_infra(entry: &CatalogEntry) -> appwatch_infra::catalog::CatalogEntry {
    let (owner, repo) = if entry.repo_owner.is_empty() && entry.repo_name.is_empty() {
        entry
            .package_id
            .split_once('/')
            .unwrap_or(("", entry.package_id.as_str()))
    } else {
        (entry.repo_owner.as_str(), entry.repo_name.as_str())
    };
    appwatch_infra::catalog::CatalogEntry {
        name: entry.name.clone(),
        repo_owner: owner.to_string(),
        repo_name: repo.to_string(),
        description: if entry.description.is_empty() {
            None
        } else {
            Some(entry.description.clone())
        },
        category: category_from_key(&entry.category),
        source: entry.source.clone(),
        update_kind: update_kind_from_key(&entry.update_kind),
        strategy: UpdateStrategy::Auto,
        winget_package_id: entry.winget_package_id.clone(),
    }
}

/// Convert an infra catalog entry back into the UI representation.
pub fn infra_to_catalog_entry(e: &appwatch_infra::catalog::CatalogEntry) -> CatalogEntry {
    let package_id = if e.repo_owner.is_empty() && e.repo_name.is_empty() {
        e.winget_package_id
            .clone()
            .unwrap_or_else(|| e.name.clone())
    } else {
        format!("{}/{}", e.repo_owner, e.repo_name)
    };
    CatalogEntry {
        name: e.name.clone(),
        description: e.description.clone().unwrap_or_default(),
        package_id,
        current_version: None,
        latest_version: None,
        repo_owner: e.repo_owner.clone(),
        repo_name: e.repo_name.clone(),
        category: category_key(e.category).to_string(),
        source: e.source.clone(),
        update_kind: update_kind_key(e.update_kind).to_string(),
        executable_name: None,
        process_name: None,
        ignore_prereleases: true,
        winget_package_id: e.winget_package_id.clone(),
    }
}

/// Filter applied to the tracked apps list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackedFilter {
    #[default]
    All,
    Updates,
    Errors,
    UpToDate,
    Disabled,
}

/// Sort order for the tracked apps list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Name,
    Status,
    Source,
    Category,
}

/// Filter applied to the update history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryFilter {
    #[default]
    All,
    Errors,
    Success,
}

/// Main-window navigation tab (sidebar order).
///
/// The discriminants are the historical tab indices. `AppState::active_tab`
/// stores the variant and every consumer matches on it, so a miswire like
/// "History pointed at tab 5" is now a compile error instead of a wrong page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Apps = 0,
    Updates = 1,
    Catalog = 2,
    Winget = 3,
    Settings = 4,
    PackageTools = 5,
    History = 6,
    About = 7,
    AppDetails = 8,
    Onboarding = 9,
}

impl Tab {
    /// Sidebar-visible tabs in display order. App Details and Onboarding are
    /// opened contextually and never appear in the sidebar.
    pub const SIDEBAR: [Tab; 8] = [
        Tab::Apps,
        Tab::Updates,
        Tab::Catalog,
        Tab::Winget,
        Tab::Settings,
        Tab::PackageTools,
        Tab::History,
        Tab::About,
    ];
}

/// Which modal dialog is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    AddEditApp,
    BatchImport,
    ImportFromStars,
    Rollback,
    SystemScan,
    SelfUpdate,
    AppDetails,
    ConfirmRemove,
    ConfirmUninstall,
    ConfirmClearHistory,
    ConfirmClearCatalog,
    ConfirmRestoreBackup,
    ConfirmClearVersionCache,
}

/// State of the currently open modal dialog (form fields + context).
#[derive(Debug, Clone)]
pub struct DialogState {
    pub kind: DialogKind,
    /// Name of the app being edited (None when adding).
    pub editing_key: Option<String>,
    pub name: TextEdit,
    pub owner: TextEdit,
    pub repo: TextEdit,
    pub description: TextEdit,
    pub executable: TextEdit,
    pub install_dir: TextEdit,
    pub winget_id: TextEdit,
    pub category: AppCategory,
    pub update_kind: UpdateKind,
    /// Open/closed state of the category `Select` (rune-kit standard listbox).
    pub category_picker: SelectState,
    /// Open/closed state of the update-kind `Select` (rune-kit standard listbox).
    pub kind_picker: SelectState,
    /// Target app for confirmation / info dialogs.
    pub target_key: Option<String>,
    /// Validation or action error shown inside the dialog.
    pub error: Option<String>,
    /// Informational text shown inside info dialogs.
    pub message: Option<String>,
    /// When true, saving the Add App form also adds a "user" entry to the catalog.
    pub add_to_catalog: bool,
}

impl DialogState {
    fn base(kind: DialogKind) -> Self {
        Self {
            kind,
            editing_key: None,
            name: TextEdit::default(),
            owner: TextEdit::default(),
            repo: TextEdit::default(),
            description: TextEdit::default(),
            executable: TextEdit::default(),
            install_dir: TextEdit::default(),
            winget_id: TextEdit::default(),
            category: AppCategory::Uncategorized,
            update_kind: UpdateKind::PortableZip,
            category_picker: SelectState::default(),
            kind_picker: SelectState::default(),
            target_key: None,
            error: None,
            message: None,
            add_to_catalog: false,
        }
    }

    /// Blank "add tracked app" form.
    pub fn add_app() -> Self {
        Self::base(DialogKind::AddEditApp)
    }

    /// Edit form pre-filled from a tracked app.
    pub fn edit_app(app: &TrackedApp) -> Self {
        let mut d = Self::base(DialogKind::AddEditApp);
        d.editing_key = Some(app.name.clone());
        d.name = TextEdit::new(app.name.clone());
        d.owner = TextEdit::new(app.repo_owner.clone());
        d.repo = TextEdit::new(app.repo_name.clone());
        d.description = TextEdit::new(app.description.clone().unwrap_or_default());
        d.executable = TextEdit::new(app.executable_name.clone().unwrap_or_default());
        d.install_dir = TextEdit::new(app.install_directory.clone().unwrap_or_default());
        d.winget_id = TextEdit::new(app.winget_package_id.clone().unwrap_or_default());
        d.category = app.category;
        d.update_kind = app.update_kind;
        d
    }

    /// Simple confirmation / information dialog.
    pub fn simple(kind: DialogKind, target_key: Option<String>, message: String) -> Self {
        let mut d = Self::base(kind);
        d.target_key = target_key;
        d.message = Some(message);
        d
    }
}

/// Winget upgrade entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingetUpgrade {
    pub name: String,
    pub package_id: String,
    pub current_version: String,
    pub available_version: String,
    pub selected: bool,
}

/// Commands dispatched from the UI to the application state.
/// Mirrors the C# `MainViewModel`/`SettingsViewModel` RelayCommands.
#[derive(Debug, Clone)]
pub enum HostCommand {
    /// Tracked apps
    AddTrackedApp {
        app: TrackedApp,
    },
    EditTrackedApp {
        key: String,
        app: TrackedApp,
    },
    RemoveTrackedApp {
        key: String,
    },
    CheckAppUpdates {
        key: String,
    },
    CheckAllUpdates,
    CancelCheck,
    UpdateApp {
        key: String,
    },
    UpdateAll,
    RollbackApp {
        key: String,
        version: String,
    },
    /// Pin/unpin the current version (toggles `pinned_version`).
    TogglePinVersion {
        key: String,
    },
    /// Skip/unskip the current version (toggles `skipped_version`).
    ToggleSkipVersion {
        key: String,
    },
    ResetRules {
        key: String,
    },
    InstallApp {
        key: String,
    },
    UninstallApp {
        key: String,
    },
    LaunchApp {
        key: String,
    },
    CreateDesktopShortcut {
        key: String,
    },
    CreateStartMenuShortcut {
        key: String,
    },
    ScanSystem,
    BatchImport,
    ImportFromStars {
        username: String,
    },
    AppDetails {
        key: String,
    },
    SetViewModeCards,
    SetViewModeCompact,
    SetFilterAll,
    SetFilterUpdates,
    SetFilterErrors,
    SetFilterUpToDate,
    SetFilterDisabled,
    SortByName,
    SortByCategory,
    SortBySource,
    SortByStatus,

    /// Winget
    WingetScan,
    WingetSelectAll,
    WingetDeselectAll,
    WingetUpdateSelected,
    WingetInstall {
        package_id: String,
    },
    WingetUpgradeOne {
        package_id: String,
    },

    /// Package tools
    PackageToolsInstall {
        tool: String,
        name: String,
    },
    PackageToolsUpdateSelected,

    /// History
    HistoryFilterAll,
    HistoryFilterErrors,
    HistoryFilterSuccess,
    HistoryClear,

    /// Catalog
    CatalogInstall {
        name: String,
    },
    CatalogAddSource {
        name: String,
        url: String,
    },
    CatalogRemoveSource {
        name: String,
    },
    CatalogToggleSource {
        name: String,
    },
    CatalogRefreshSource {
        name: String,
    },
    CatalogClearMy,

    /// Settings
    SettingsSave {
        language: Option<String>,
        theme: Option<String>,
        auto_check_enabled: Option<bool>,
        auto_apply_updates: Option<bool>,
        check_interval_hours: Option<i32>,
        install_root: Option<String>,
        github_token: Option<String>,
        show_onboarding: Option<bool>,
        toast_notifications_enabled: Option<bool>,
        sound_effects_enabled: Option<bool>,
        auto_refresh_icons: Option<bool>,
        autostart_enabled: Option<bool>,
        strict_verification: Option<bool>,
        vt_check_enabled: Option<bool>,
        vt_api_key: Option<String>,
        /// AppWatch self-update: install a staged update when the app quits.
        self_update_install_on_quit: Option<bool>,
    },
    SettingsSavePat,
    SettingsClearPat,
    SettingsBrowsePortableDir,
    SettingsResetPortableDir,
    SettingsExportApps,
    SettingsImportApps,
    SettingsExportFullBackup,
    SettingsRestoreFullBackup,
    SettingsCleanTempFiles,
    SettingsClearVersionCache,
    SettingsRefreshIconsNow,
    SettingsTestSound,
    /// Self-update (AppWatch's own binary): user-initiated feed check
    /// (opens the self-update dialog). Drives the `rune-update`
    /// `UpdaterService` — see `updater.rs`.
    SelfUpdateCheck,
    /// Self-update: install the staged build ("Restart and install") or open
    /// the manual installer download (`DownloadRequired` phase).
    SelfUpdateInstall,
    SettingsOpenDataFolder,
    SettingsCopySystemInfo,

    /// Onboarding
    OnboardingComplete,
    OnboardingSkip,

    /// Language / theme (hot switch)
    SetLanguage {
        lang: Language,
    },
    SetTheme {
        theme: AppTheme,
    },
    /// Add an entry to the catalog service.
    CatalogAddToCatalog {
        name: String,
        repo_owner: String,
        repo_name: String,
        description: Option<String>,
        category: AppCategory,
        source: String,
        update_kind: UpdateKind,
        strategy: UpdateStrategy,
        winget_package_id: Option<String>,
    },
    /// Remove an entry from the catalog service.
    CatalogRemoveFromCatalog {
        entry_id: String,
    },
    /// Refresh the icon for a single tracked app.
    RefreshIcon {
        key: String,
    },
    /// Show the tray icon.
    TrayShow,
    /// Hide the tray icon.
    TrayHide,
    /// Show a toast notification.
    NotificationShow {
        title: String,
        body: String,
    },
}

/// Result of a host command.
#[derive(Debug, Clone)]
pub enum CommandResult {
    Ok,
    Updated,
    Error { message: String },
    Data { value: String },
}

/// Shared application services — all mutable state behind `Arc<Mutex<...>>`
/// so they can be safely accessed from async dispatch closures.
pub struct AppServices {
    /// Shared update engine (also used by the background monitor thread).
    pub update_engine: Arc<AsyncMutex<UpdateEngine>>,
    pub catalog_service: Mutex<CatalogService>,
    pub winget_service: Mutex<WingetService>,
    /// Mirror of the UI's tracked apps read by the background monitor.
    pub monitor_apps: Arc<tokio::sync::Mutex<Vec<TrackedApp>>>,
    /// Mirror of the effective config read by the background monitor.
    pub monitor_config: Arc<tokio::sync::RwLock<AppConfig>>,
    /// Running background monitor, if started at app startup.
    pub monitor: Mutex<Option<Arc<BackgroundMonitor>>>,
    /// Journal store for pending update operations.
    pub journal_store: Arc<tokio::sync::Mutex<UpdateJournalStore>>,
    /// Flag set by the UI to abort long-running background work.
    pub cancel_requested: Arc<AtomicBool>,
    #[cfg(windows)]
    pub installer_trust: Option<Arc<Mutex<InstallerTrustService>>>,
    #[cfg(windows)]
    pub process_service: Option<Arc<Mutex<ProcessService>>>,
    #[cfg(windows)]
    pub launcher: Option<Arc<Mutex<AppLauncher>>>,
    #[cfg(windows)]
    pub autostart: Option<Arc<Mutex<AutostartService>>>,
    #[cfg(windows)]
    pub sound: Option<Arc<Mutex<SoundService>>>,
    #[cfg(windows)]
    pub icons: Option<Arc<Mutex<IconExtractor>>>,
    #[cfg(windows)]
    pub theme_service: Option<Arc<Mutex<ThemeService>>>,
    #[cfg(windows)]
    pub shortcuts: Option<Arc<Mutex<ShortcutService>>>,
}

impl AppServices {
    /// Create platform services for the given config and paths.
    #[cfg(windows)]
    pub fn new_windows(config: &AppConfig, paths: &AppPaths) -> Self {
        // The stored token is DPAPI ciphertext (or legacy plaintext) — the
        // API client must receive the decrypted value. Before this wiring
        // the ciphertext went out as the Bearer token and every
        // authenticated call failed with 401.
        let github_client = GitHubClient::new(AppConfig::effective_github_token(
            config.github_token.as_deref(),
        ));
        let file_store = FileStore::new();
        let version_store = VersionStore::new(paths.versions_root.clone());
        let staging_root = paths.data_root.join("staging");
        let _ = std::fs::create_dir_all(&staging_root);

        let mut update_engine = UpdateEngine::with_platform_services(
            github_client,
            file_store,
            version_store,
            staging_root.clone(),
            ProcessService::new(),
            AppLauncher::new(),
            InstallerTrustService::new(),
        );
        // Optional VirusTotal reputation gate (hash lookups only — payloads
        // are never uploaded). The stored key is DPAPI ciphertext (S7), or a
        // legacy plaintext value passed through by effective_vt_api_key — the
        // client must receive the decrypted key, never the ciphertext.
        let vt_key = AppConfig::effective_vt_api_key(&config.vt_api_key);
        if config.vt_check_enabled && !vt_key.is_empty() {
            update_engine = update_engine.with_virus_total(
                appwatch_infra::virus_total_client::VirusTotalClient::new(Some(vt_key)),
            );
        }

        let mut catalog = CatalogService::new();
        catalog.add_seed_source("seed");
        catalog.add_user_source();
        catalog.merge_from_config(config);

        Self {
            update_engine: Arc::new(AsyncMutex::new(update_engine)),
            catalog_service: Mutex::new(catalog),
            winget_service: Mutex::new(WingetService::new()),
            monitor_apps: Arc::new(tokio::sync::Mutex::new(config.tracked_apps.clone())),
            monitor_config: Arc::new(tokio::sync::RwLock::new(config.clone())),
            monitor: Mutex::new(None),
            cancel_requested: Arc::new(AtomicBool::new(false)),
            installer_trust: Some(Arc::new(Mutex::new(InstallerTrustService::new()))),
            process_service: Some(Arc::new(Mutex::new(ProcessService::new()))),
            launcher: Some(Arc::new(Mutex::new(AppLauncher::new()))),
            autostart: Some(Arc::new(Mutex::new(AutostartService::new()))),
            sound: Some(Arc::new(Mutex::new(SoundService::new()))),
            icons: Some(Arc::new(Mutex::new(IconExtractor::new()))),
            theme_service: Some(Arc::new(Mutex::new(ThemeService::new()))),
            shortcuts: Some(Arc::new(Mutex::new(ShortcutService::new()))),
            journal_store: Arc::new(tokio::sync::Mutex::new(UpdateJournalStore::new(
                paths.data_root.join("journal.json"),
            ))),
        }
    }

    /// Create platform services for non-Windows platforms (stub).
    #[cfg(not(windows))]
    pub fn new_platform(_config: &AppConfig, _paths: &AppPaths) -> Self {
        let github_client = GitHubClient::new(None);
        let file_store = FileStore::new();
        let version_store = VersionStore::new(PathBuf::new());
        let staging_root = PathBuf::new();
        let _ = std::fs::create_dir_all(&staging_root);

        let update_engine =
            UpdateEngine::new(github_client, file_store, version_store, staging_root);

        let mut catalog = CatalogService::new();
        catalog.add_seed_source("seed");
        catalog.add_user_source();
        catalog.merge_from_config(config);

        Self {
            update_engine: Arc::new(AsyncMutex::new(update_engine)),
            catalog_service: Mutex::new(catalog),
            winget_service: Mutex::new(WingetService::new()),
            monitor_apps: Arc::new(tokio::sync::Mutex::new(config.tracked_apps.clone())),
            monitor_config: Arc::new(tokio::sync::RwLock::new(config.clone())),
            monitor: Mutex::new(None),
            cancel_requested: Arc::new(AtomicBool::new(false)),
            installer_trust: None,
            process_service: None,
            launcher: None,
            autostart: None,
            sound: None,
            icons: None,
            theme_service: None,
            shortcuts: None,
            journal_store: Arc::new(tokio::sync::Mutex::new(UpdateJournalStore::new(
                PathBuf::from("journal.json"),
            ))),
        }
    }
}

/// Result of a background apply operation:
/// `(updated app, apply result, new version, release notes)`.
type AppliedApp = (TrackedApp, ApplyResult, String, Option<String>);

/// Detect the host CPU architecture for release asset selection.
fn detect_arch() -> SystemArchitecture {
    if cfg!(target_arch = "x86_64") {
        SystemArchitecture::X86_64
    } else if cfg!(target_arch = "x86") {
        SystemArchitecture::X86
    } else if cfg!(target_arch = "aarch64") {
        SystemArchitecture::Aarch64
    } else if cfg!(target_arch = "arm") {
        SystemArchitecture::Arm
    } else {
        SystemArchitecture::Unknown
    }
}

/// Run a future on a fresh current-thread Tokio runtime inside a background
/// task (off the UI thread), then deliver the result to the UI thread via
/// `AppHandle::update`.
fn spawn_async<T, F, Fut>(
    handle: AppHandle<AppState>,
    name: &'static str,
    make_future: F,
    done: impl FnOnce(&mut AppState, Result<T, String>) + Send + 'static,
) where
    T: Send + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let _ = rune::task::spawn(name, move || {
        let outcome = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt.block_on(make_future()),
            Err(e) => Err(format!("failed to start runtime: {e}")),
        };
        handle.update(move |s: &mut AppState, _tx| done(s, outcome));
    });
}

/// Write `json` to `path` atomically: temp file in the same directory, then
/// rename over the target — a crash mid-write can no longer truncate the
/// config (the old plain `fs::write` contradicted the "atomic" doc).
fn write_config_atomic(path: &std::path::Path, json: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "config path has no parent directory".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| format!("failed to create config dir: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("failed to write config: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("failed to replace config: {e}"))?;
    Ok(())
}

/// Post a Windows toast notification (rune-notify, under the process's
/// registered AppUserModelID). Returns `false` when toasts are unavailable —
/// e.g. in tests, where `main` never registered the notification identity.
///
/// Toasts are SILENT by design: sound is played explicitly where it carries
/// meaning (the background-cycle summary, the test-sound button). With
/// `.sound(true)` here, every notify() beeped — and events that also played
/// `SystemNotification` (monitor summary, test sound) sounded twice at once.
fn post_toast(title: &str, body: &str) -> bool {
    rune_notify::available()
        && rune_notify::post(&rune_notify::Notification::new("appwatch", title).body(body))
}

/// Copy text to the OS clipboard through Rune's shared clipboard worker.
/// Returns `false` when the clipboard is unavailable (e.g. headless tests).
fn copy_to_clipboard(text: &str) -> bool {
    rune::clipboard::clipboard_write_formats(rune::clipboard::ClipboardOffer::new().text(text))
        .is_ok()
}

/// What [`AppState::start_apply`] is doing — selects the localized status
/// messages for the in-progress and completion lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ApplyVerb {
    Update,
    Install,
    AutoApply,
}

/// WinUI3-style UI sound kinds — mapped to the platform's `.raw` assets
/// (`%SystemRoot%\Media`, the exact sounds XAML's `ElementSoundPlayer`
/// plays). Platform-neutral so call sites need no `cfg` noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiSound {
    /// Control activation: button click, toggle, menu/shortcut invoke.
    Invoke,
    /// Flyout/dialog opening.
    Show,
    /// Flyout/dialog closing.
    Hide,
    /// Navigation to the next view.
    MoveNext,
    /// Navigation to the previous view.
    MovePrevious,
    /// Back navigation.
    GoBack,
}

impl ApplyVerb {
    fn in_progress_key(self) -> &'static str {
        match self {
            ApplyVerb::Update => "status.updating",
            ApplyVerb::Install => "status.installing",
            ApplyVerb::AutoApply => "status.auto_applying",
        }
    }

    fn done_key(self) -> &'static str {
        match self {
            ApplyVerb::Update | ApplyVerb::AutoApply => "status.updated_to",
            ApplyVerb::Install => "status.installed_ver",
        }
    }
}

/// Human-readable one-liner for a finished apply operation — the history
/// journal `detail` field and the history table's notes column must never
/// show a raw `Debug` dump.
fn apply_result_detail(result: &ApplyResult) -> String {
    match result {
        ApplyResult::Applied {
            from_version,
            to_version,
        } => format!("updated {from_version} → {to_version}"),
        ApplyResult::UpToDate { version } => format!("up to date ({version})"),
        ApplyResult::Skipped { reason } => format!("skipped: {reason}"),
        ApplyResult::Installed { version } => format!("installed {version}"),
        ApplyResult::Uninstalled => "uninstalled".to_string(),
    }
}

/// Intake validation for a tracked app's filesystem-bearing fields.
///
/// App names reach `apps_root.join(name)` and the version-store layout, and
/// `install_directory` steers the engine's destructive operations — both are
/// checked here at every intake point (add/edit, import, restore), so a
/// malformed or imported-malicious app never enters `tracked_apps`. The
/// consumption side stays gated by `validate_install_dir` regardless
/// (defence in depth); `..`/symlink resolution happens there.
fn validate_tracked_app_intake(app: &TrackedApp, paths: &AppPaths) -> Result<(), String> {
    if !appwatch_core::path_safety::is_safe_app_name(&app.name) {
        return Err(format!(
            "invalid app name {:?}: names must be a single path component",
            app.name
        ));
    }
    if let Some(dir) = app.install_directory.as_deref().map(str::trim) {
        if dir.is_empty() {
            return Ok(());
        }
        let apps_root = paths.apps_root.to_string_lossy().to_string();
        let expanded = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
            Some(dir),
            Some(apps_root.as_str()),
        )
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(dir));
        let protected = appwatch_protected_paths(paths);
        appwatch_core::path_safety::validate_install_dir(&expanded, &protected)
            .map_err(|e| format!("install directory {dir:?}: {e}"))?;
        // The apps root itself is the container holding EVERY installed app —
        // an install/uninstall against it would take all of them down. The
        // default location (apps_root/<name>) is a child and stays fine; only
        // the container (and anything above it, caught by the ancestor checks)
        // is rejected.
        if expanded == paths.apps_root {
            return Err(format!(
                "install directory {dir:?}: cannot point at the apps root itself"
            ));
        }
    }
    Ok(())
}

/// The paths a destructive engine operation (remove/replace) must stay clear
/// of: AppWatch's OWN data — the config directory (settings, DPAPI PAT), the
/// version archives (rollback depends on them) and the staging root (live
/// downloads).
///
/// Deliberately NOT the whole `data_root`: the default install location is
/// `data_root/Apps/<name>`, and protecting the parent would reject every
/// default-installed app's own update/uninstall/rollback. The data root itself
/// (and any ancestor) is still rejected — it is an ancestor of the version
/// archives, so the ancestor check below catches it.
fn appwatch_protected_paths(paths: &AppPaths) -> Vec<PathBuf> {
    vec![
        paths.config_directory.clone(),
        paths.versions_root.clone(),
        paths.data_root.join("staging"),
    ]
}

/// Check one tracked app for updates against GitHub.
async fn check_one(
    services: Arc<AppServices>,
    app: TrackedApp,
    config: AppConfig,
) -> Result<UpdateCheckResult, String> {
    let mut engine = services.update_engine.lock().await;
    engine
        .check_for_updates(&app, &config, detect_arch())
        .await
        .map_err(|e| e.to_string())
}

/// Check, download, verify, apply and record a single app's update/install.
async fn update_one(
    services: Arc<AppServices>,
    mut app: TrackedApp,
    config: AppConfig,
    paths: AppPaths,
) -> Result<AppliedApp, String> {
    let mut engine = services.update_engine.lock().await;
    let check = engine
        .check_for_updates(&app, &config, detect_arch())
        .await
        .map_err(|e| e.to_string())?;

    match check.status {
        UpdateStatus::UpdateAvailable => {}
        UpdateStatus::UpToDate => return Err("already up to date".to_string()),
        other => return Err(format!("cannot update: {other:?}")),
    }

    let release = check
        .new_release
        .ok_or_else(|| "no release information".to_string())?;
    let asset = check
        .chosen_asset
        .ok_or_else(|| "no matching release asset".to_string())?;

    // Use the strategy resolved by the decision engine (Auto -> concrete).
    app.strategy = check.strategy;

    let from_version = app.current_version.clone().unwrap_or_default();

    // Resolve the install directory (path macros expanded — %LOCALAPPDATA%
    // & co. were stored verbatim until this was wired) and boundary-check
    // it BEFORE anything network-bound or destructive touches it: the
    // engine rewrites it on apply and removes it on rollback/uninstall.
    let apps_root_str = paths.apps_root.to_string_lossy().to_string();
    let install_dir = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
        app.install_directory.as_deref(),
        Some(apps_root_str.as_str()),
    )
    .map(PathBuf::from)
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| paths.apps_root.join(&app.name));
    // Boundary-check before anything network-bound or destructive touches it.
    // The default install location (data_root/Apps/<name>) is legitimate —
    // only AppWatch's own data (config, version archives, staging) is off
    // limits; see `appwatch_protected_paths`.
    appwatch_core::path_safety::validate_install_dir(
        &install_dir,
        &appwatch_protected_paths(&paths),
    )
    .map_err(|e| e.to_string())?;
    if let Some(parent) = install_dir.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    // Preflight: fail fast when the target volume can't hold the payload
    // (downloaded copy + extracted copy). Assets without a size (GitLab /
    // GitVerse sources) skip the check — nothing reliable to compare.
    if asset.size > 0
        && let Some(free) = appwatch_platform::disk::free_disk_space_bytes(
            install_dir.parent().unwrap_or(install_dir.as_path()),
        )
    {
        let required = asset.size.saturating_mul(2);
        let (ok, _) = appwatch_core::preflight::check_disk_space_values(free, required);
        if !ok {
            return Err(appwatch_core::update_error_hints::disk_space_hint(
                free, required,
            ));
        }
    }

    let download = engine
        .download_and_verify(&release, &asset, Some(&config))
        .await
        .map_err(|e| match &e {
            appwatch_infra::update_engine::UpdateEngineError::DigestMismatch {
                expected,
                actual,
            } => appwatch_core::update_error_hints::digest_mismatch_hint(expected, actual),
            other => appwatch_core::update_error_hints::download_error_hint(&other.to_string()),
        })?;

    // Journal: verifying stage.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal
            .upsert_pending(appwatch_infra::update_journal_store::PendingUpdate {
                app_key: app.name.clone(),
                stage: appwatch_infra::update_journal_store::UpdateStage::Verifying,
                from_version: Some(from_version.clone()),
                to_version: Some(release.tag_name.clone()),
                started_utc: appwatch_core::models::now_utc(),
                backup_path: None,
            })
            .await;
    }

    // Journal: applying stage.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal
            .upsert_pending(appwatch_infra::update_journal_store::PendingUpdate {
                app_key: app.name.clone(),
                stage: appwatch_infra::update_journal_store::UpdateStage::Applying,
                from_version: Some(from_version.clone()),
                to_version: Some(release.tag_name.clone()),
                started_utc: appwatch_core::models::now_utc(),
                backup_path: None,
            })
            .await;
    }

    // Real health check for the strategies with a known exe location
    // (portable replace): launch the updated executable and observe it
    // stays alive for the configured window — failure triggers the
    // engine's rollback. Installer-driven strategies choose their own
    // location; nothing reliable to probe there.
    let health_exe = if matches!(app.strategy, UpdateStrategy::PortableReplace) {
        app.executable_name.as_ref().map(|n| install_dir.join(n))
    } else {
        None
    };
    let health_proc = app
        .process_name
        .clone()
        .or_else(|| app.executable_name.clone());
    let health = build_health_check(
        &services,
        health_exe,
        health_proc,
        config.health_check_seconds.max(1) as u32,
        Arc::clone(&services.cancel_requested),
    );
    let result = engine
        .apply_update(
            &mut app,
            &download.path,
            &install_dir,
            &release.tag_name,
            health,
        )
        .await
        .map_err(|e| match &e {
            appwatch_infra::update_engine::UpdateEngineError::TrustCheckFailed { reason } => {
                appwatch_core::update_error_hints::installer_trust_hint(
                    reason,
                    app.allow_unsigned_installer,
                )
            }
            appwatch_infra::update_engine::UpdateEngineError::ProcessStopFailed { name } => {
                appwatch_core::update_error_hints::process_stop_hint(name)
            }
            other => other.to_string(),
        })?;

    // Journal: done — remove pending entry.
    {
        let journal = services.journal_store.lock().await;
        let _ = journal.remove_pending(&app.name).await;
    }

    // Keep the version archive within the configured cache count — the
    // version_cache_count setting was dead until prune was wired here
    // (archives grew without bound otherwise). keep=0 would delete every
    // rollback point, so clamp to 1.
    let _ = engine
        .prune_versions(&app.name, config.version_cache_count.max(1) as usize)
        .await;

    let notes = release.body.clone();
    let entry = UpdateHistoryEntry {
        app_name: app.name.clone(),
        from_version,
        to_version: release.tag_name.clone(),
        timestamp: appwatch_core::models::now_utc(),
        success: true,
        detail: Some(apply_result_detail(&result)),
        release_notes: notes.clone(),
    };
    let store = UpdateHistoryStore::new(paths.history_file.clone());
    let _ = store.append(&entry).await;

    Ok((app, result, release.tag_name, notes))
}

/// Build the health-check callback for [`update_one`].
///
/// Portable-replace updates know the exe location: launch the updated
/// executable and observe it stays alive for the configured window (the
/// `update_health_check` domain logic, finally wired — the call site used
/// to pass `|| true`, so the engine's rollback could never fire). A false
/// outcome triggers rollback. Installer-driven strategies choose their own
/// location — nothing reliable to probe, trivially healthy.
#[cfg(windows)]
fn build_health_check(
    services: &AppServices,
    health_exe: Option<PathBuf>,
    health_proc: Option<String>,
    window: u32,
    cancel: Arc<AtomicBool>,
) -> impl Fn() -> bool + Send + Sync + 'static {
    let ps = services.process_service.clone();
    let launcher = services.launcher.clone();
    move || {
        let (Some(exe), Some(ps)) = (health_exe.as_ref(), ps.as_ref()) else {
            return true;
        };
        let exe_str = exe.to_string_lossy().to_string();
        let outcome = appwatch_core::update_health_check::verify_startup(
            Some(&exe_str),
            health_proc.as_deref(),
            {
                let ps = Arc::clone(ps);
                move |name: &str| ps.lock().map(|s| s.is_running(name)).unwrap_or(true)
            },
            {
                // Clone per call: the inner closure owns its capture, and
                // the outer closure stays `Fn`.
                let launcher = launcher.clone();
                move |exe: &str| {
                    if let Some(l) = &launcher
                        && let Ok(g) = l.lock()
                    {
                        let _ = g.launch_detached(exe, &[]);
                    }
                }
            },
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
            Some(window),
            &cancel,
        );
        outcome.healthy
    }
}

/// Non-Windows: no process service to probe with — trivially healthy.
#[cfg(not(windows))]
fn build_health_check(
    _services: &AppServices,
    _health_exe: Option<PathBuf>,
    _health_proc: Option<String>,
    _window: u32,
    _cancel: Arc<AtomicBool>,
) -> impl Fn() -> bool + Send + Sync + 'static {
    || true
}

/// Uninstall one app via the update engine.
async fn uninstall_one(
    services: Arc<AppServices>,
    mut app: TrackedApp,
    config: AppConfig,
    paths: AppPaths,
) -> Result<ApplyResult, String> {
    // Expand path macros in the configured install directory before the
    // engine sees it — the engine's boundary check and recursive remove
    // work on the raw string otherwise ("%LOCALAPPDATA%\x" is not absolute).
    if let Some(dir) = app.install_directory.as_deref() {
        let apps_root = paths.apps_root.to_string_lossy().to_string();
        if let Some(expanded) = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
            Some(dir),
            Some(&apps_root),
        ) {
            app.install_directory = Some(expanded);
        }
    }
    // Boundary-check the (now expanded) install directory with the FULL
    // internal-data list — the engine's own check does not know the config
    // directory, and uninstall removes the target wholesale.
    if let Some(dir) = app.install_directory.as_deref() {
        let dir = std::path::Path::new(dir);
        if !dir.as_os_str().is_empty() {
            appwatch_core::path_safety::validate_install_dir(
                dir,
                &appwatch_protected_paths(&paths),
            )
            .map_err(|e| format!("install directory {dir:?}: {e}"))?;
        }
    }
    let mut engine = services.update_engine.lock().await;
    engine
        .uninstall(&app, &config)
        .await
        .map_err(|e| e.to_string())
}

/// Remove all entries inside `dir` (best-effort), returning how many were removed.
fn remove_dir_contents(dir: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let ok = if path.is_dir() {
            std::fs::remove_dir_all(&path).is_ok()
        } else {
            std::fs::remove_file(&path).is_ok()
        };
        if ok {
            removed += 1;
        }
    }
    removed
}

/// L7: resolve a tracked app's install directory (path macros expanded; default
/// to `<install_root>/<name>` or `<apps_root>/<name>`). Mirrors the resolution
/// in [`AppState::tracked_app_exe`], but as a free function so the background
/// recovery task — which holds no `&self` — can use it.
fn app_install_dir(app: &TrackedApp, apps_root: &str, install_root: Option<&str>) -> PathBuf {
    appwatch_core::path_macro_resolver::PathMacroResolver::expand(
        app.install_directory.as_deref(),
        Some(apps_root),
    )
    .map(PathBuf::from)
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or_else(|| match install_root {
        Some(root) => PathBuf::from(root).join(&app.name),
        None => PathBuf::from(apps_root).join(&app.name),
    })
}

/// Download a remote catalog JSON document (blocking, used from a worker thread).
fn fetch_remote_catalog(url: &str) -> Result<String, String> {
    // Scheme gate: catalog documents arrive over https only (loopback http
    // allowed for local testing) — a cleartext source can be MITM'd into
    // injecting fake app entries.
    if !appwatch_infra::github_client::is_safe_url(url) {
        return Err("Catalog source URL must be https (plain http only on loopback)".to_string());
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        // C5: real package version in the UA.
        .user_agent(format!("AppWatch/{}", env!("CARGO_PKG_VERSION")))
        // S6: re-check every redirect hop — a catalog source cannot bounce
        // the fetch to cleartext http or an internal address mid-redirect.
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 10 {
                attempt.error("too many redirects")
            } else if appwatch_infra::github_client::is_safe_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().map_err(|e| e.to_string())
}

/// Sentinel error for a missing winget CLI — handlers map it to the
/// localized `status.winget_unavailable` message.
const WINGET_UNAVAILABLE: &str = "__winget_unavailable__";

/// Scan WinGet for available upgrades (blocking CLI call).
fn winget_scan_sync(widget: &Mutex<WingetService>) -> Result<Vec<WingetUpgrade>, String> {
    let svc = widget.lock().unwrap();
    // Friendly gate: without it a missing winget surfaced as the raw
    // "The system cannot find the file specified." from the process spawn.
    if !svc.is_available() {
        return Err(WINGET_UNAVAILABLE.to_string());
    }
    let packages = svc.get_upgrades_async().map_err(|e| e.to_string())?;
    Ok(packages
        .into_iter()
        .map(|p| WingetUpgrade {
            name: p.name,
            package_id: p.package_id,
            current_version: p.current_version.unwrap_or_default(),
            available_version: p.available_version.unwrap_or_default(),
            selected: false,
        })
        .collect())
}

/// Application state — holds config, paths, services and UI state.
///
/// Not `Clone`: it owns `rune_kit::TableState` (sort/selection of the winget
/// and history tables), which the pinned rev does not implement `Clone` for.
/// Nothing clones the whole state — only individual fields.
pub struct AppState {
    /// Resolved on-disk paths.
    pub paths: AppPaths,
    /// Persisted configuration.
    pub config: AppConfig,
    /// Localization service (hot-swappable language).
    pub localization: Localization,
    /// Currently selected navigation tab.
    pub active_tab: Tab,
    /// Tracked applications (from config).
    pub tracked_apps: Vec<TrackedApp>,
    /// Catalog entries available for installation.
    pub catalog_entries: Vec<CatalogEntry>,
    /// WinGet packages with available upgrades.
    pub winget_upgrades: Vec<WingetUpgrade>,
    /// Package IDs currently being upgraded by a running WinGet batch —
    /// drives the per-row "Upgrading..." badge on the WinGet table so the
    /// operation is visible on the page itself, not only the sidebar.
    pub winget_upgrading: Vec<String>,
    /// Update history (rollback candidates).
    pub update_history: Vec<UpdateHistoryEntry>,
    /// Whether auto-check for updates is enabled.
    pub auto_check_enabled: bool,
    /// Whether auto-apply updates is enabled.
    pub auto_apply_updates: bool,
    /// Encrypted GitHub PAT (base64 DPAPI ciphertext).
    pub github_token_encrypted: Option<String>,
    /// Whether to show onboarding.
    pub show_onboarding: bool,
    /// Current language.
    pub language: Language,
    /// Current theme.
    pub theme: AppTheme,
    /// Windows 11 style (Fluent / Mica): the translucent «layer on Mica»
    /// appearance. Session state mirroring `config.win11_style`; the view
    /// applies the Win11 palette only while the OS actually activated the
    /// backdrop (Windows 11 22H2+), so an unsupported system keeps the standard
    /// opaque theme on its own.
    pub win11_style: bool,
    /// Current view mode (cards / compact).
    pub view_mode_cards: bool,
    /// Search query for tracked apps (legacy string mirror).
    pub search_query: String,
    /// Search box text on the Tracked Apps page.
    pub tracked_search: TextEdit,
    /// Current update check status message.
    pub status_message: Option<String>,
    /// Whether a check/update is in progress.
    pub is_busy: bool,
    /// Shared services — all mutable state behind `Arc<Mutex<...>>`.
    pub services: Arc<AppServices>,
    /// Update check results keyed by app name — updated async from dispatch.
    pub update_results: Arc<Mutex<HashMap<String, UpdateCheckResult>>>,
    /// Handle to the running Rune app, used by background tasks to push
    /// result updates back onto the UI thread. `None` in headless/test state.
    pub app_handle: Option<AppHandle<AppState>>,
    /// Latest-wins config writer channel — spawned by `start_config_writer`
    /// in `main` next to the UI handle. `None` headless: saves stay
    /// synchronous there so test persistence assertions are deterministic.
    pub config_tx: Option<std::sync::mpsc::Sender<String>>,
    /// Key (app name) of the app currently shown on the App Details page.
    pub selected_app: Option<String>,
    /// Whether release notes are expanded on the App Details page.
    pub details_show_notes: bool,
    /// Editable GitHub PAT input on the Settings page (secret text field).
    pub pat_input: TextEdit,
    /// Editable VirusTotal API key input on the Settings page (secret text
    /// field); mirrored into `config.vt_api_key` when saved (Enter).
    pub vt_key_input: TextEdit,
    /// System dark-mode preference detected by `ThemeService` at startup.
    pub system_dark: Option<bool>,
    /// Extracted app icons keyed by app name: `(width, height, RGBA pixels)`.
    /// Filled by `refresh_icons` / `RefreshIcon`; the UI renders them as card
    /// avatars and falls back to the letter monogram when absent.
    pub app_icon_pixels: HashMap<String, (u32, u32, Pixels)>,
    /// Sort/selection state of the WinGet page table (rune-kit `Table`).
    pub winget_table: TableState,
    /// Sort/selection state of the History page table (rune-kit `Table`).
    pub history_table: TableState,
    /// Last known autostart registry state (`AutostartService`).
    pub autostart_enabled: bool,
    /// Live system tray icon slot (`None` while hidden or unavailable). The
    /// icon itself lives on rune's tray thread with a hidden Win32 window.
    pub tray_slot: tray::TraySlot,
    /// Shared tray menu state (autostart check + language), mirrored by the UI
    /// thread and read synchronously by the tray thread when the menu opens.
    pub tray_shared: Option<tray::TraySharedRef>,
    /// Number of events received from the `BackgroundMonitor` this session.
    pub monitor_events: u64,
    /// Per-app update progress (Downloading → Verifying → Applying → HealthCheck → Done).
    pub update_progress: Arc<Mutex<HashMap<String, UpdateProgress>>>,
    /// Per-app update gate — refuses a second concurrent operation on the
    /// SAME app (background auto-apply racing a manual click). Held
    /// `Releaser`s keep each app locked until the done callback drops them.
    pub update_gate: Arc<UpdateGate>,
    pub gate_holders: HashMap<String, Releaser>,
    /// Currently open modal dialog, if any.
    pub dialog: Option<DialogState>,
    /// Active status filter on the Tracked Apps page.
    pub tracked_filter: TrackedFilter,
    /// Active sort order on the Tracked Apps page.
    pub tracked_sort: SortMode,
    /// Search box text for the Catalog page.
    pub catalog_search: TextEdit,
    /// Selected category filter on the Catalog page (None = all categories).
    pub catalog_category: Option<AppCategory>,
    /// "New catalog source" name input.
    pub new_source_name: TextEdit,
    /// "New catalog source" URL input.
    pub new_source_url: TextEdit,
    /// GitHub username input for "Import from Stars".
    pub stars_username: TextEdit,
    /// Search box text for the WinGet page.
    pub winget_search: TextEdit,
    /// Search box text for the History page.
    pub history_search: TextEdit,
    /// Active filter on the History page.
    pub history_filter: HistoryFilter,
    /// Global package name input for the Package Tools page.
    pub package_input: TextEdit,
    /// Which package manager the Package Tools install input targets ("winget"/"scoop"/"choco").
    pub package_tool: String,
    /// App name whose card overflow menu (⋯) is open on the Tracked Apps page.
    pub card_menu_open: Option<String>,
    /// Whether the Tracked Apps header overflow menu (⋯) is open.
    pub header_menu_open: bool,
    /// Self-update service (AppWatch's own binary), owned by the UI thread and
    /// drained from `AppSpec::poll`. `None` on non-Windows, headless runs, and
    /// when the service failed to start. See `updater.rs`.
    #[cfg(windows)]
    pub updater: Option<updater::AppUpdater>,
    /// Whether the navigation sidebar is expanded. Session-only state flipped
    /// by the titlebar toggle (persisting it would need an AppConfig field).
    pub sidebar_open: bool,
    /// Whether the Settings "Advanced" disclosure is expanded. Session-only
    /// state, like `sidebar_open`.
    pub advanced_open: bool,
    /// Command palette (Ctrl+K) open/closed state + query — anomaly-rune-ui
    /// `PaletteState`, owned by the UI and mounted from `views::main`.
    pub palette: PaletteState,
}

impl AppState {
    /// Create a new state with default (empty) values.
    /// Used for headless scenes and tests where no disk access is desired.
    ///
    /// All paths point at an isolated per-call temp directory so that tests
    /// never read or write the real `%APPDATA%\AppWatch` config.
    pub fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("appwatch-test-{}-{}", std::process::id(), n));
        let paths = AppPaths {
            config_file: dir.join("Config").join("config.json"),
            config_directory: dir.join("Config"),
            data_root: dir.clone(),
            apps_root: dir.join("Apps"),
            versions_root: dir.join("Versions"),
            logs_root: dir.join("logs"),
            history_file: dir.join("history.json"),
            journal_file: dir.join("journal.json"),
            portable: false,
            exe_dir: dir,
        };
        Self::with_config(AppConfig::default(), paths)
    }

    /// Create a state by loading configuration from disk.
    /// Resolves `AppPaths` from the current executable directory and loads
    /// `config.json` if present; otherwise uses defaults.
    pub fn load() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        let paths = AppPaths::resolve(&exe_dir).unwrap_or_default();

        let config = std::fs::read_to_string(&paths.config_file)
            .ok()
            .and_then(|contents| serde_json::from_str::<AppConfig>(&contents).ok())
            .unwrap_or_default();

        Self::with_config(config, paths)
    }

    fn with_config(config: AppConfig, paths: AppPaths) -> Self {
        let tracked_apps = config.tracked_apps.clone();
        let theme = config.theme;

        let language = match config.language.as_str() {
            "ru" => Language::Russian,
            _ => Language::English,
        };

        // Load embedded localization dictionaries.
        let localization = Localization::new();
        let en: HashMap<String, String> = serde_json::from_str(EN_JSON).unwrap_or_default();
        let ru: HashMap<String, String> = serde_json::from_str(RU_JSON).unwrap_or_default();
        localization.load(en, ru);
        // Sync the localization service with the persisted language so views
        // render in the configured language from the first frame (hot switch
        // via `HostCommand::SetLanguage` keeps both in sync as well).
        localization.set_language(language);

        // Build platform services (Windows only).
        #[cfg(windows)]
        let services = AppServices::new_windows(&config, &paths);
        #[cfg(not(windows))]
        let services = AppServices::new_platform(&config, &paths);

        let mut state = Self {
            paths,
            config: config.clone(),
            localization,
            active_tab: Tab::Apps,
            tracked_apps,
            catalog_entries: Vec::new(),
            winget_upgrades: Vec::new(),
            winget_upgrading: Vec::new(),
            update_history: Vec::new(),
            auto_check_enabled: config.auto_check_enabled,
            auto_apply_updates: config.auto_apply_updates,
            github_token_encrypted: config.github_token.clone(),
            show_onboarding: config.show_onboarding,
            language,
            theme,
            // Windows 11 style: the persisted flag (old files default to false).
            // The backdrop itself is requested at window creation in main.rs.
            win11_style: config.win11_style,
            view_mode_cards: true,
            search_query: String::new(),
            tracked_search: TextEdit::default(),
            status_message: None,
            is_busy: false,
            services: Arc::new(services),
            update_results: Arc::new(Mutex::new(HashMap::new())),
            app_handle: None,
            config_tx: None,
            selected_app: None,
            details_show_notes: false,
            pat_input: TextEdit::default(),
            // S7: the stored key is DPAPI ciphertext; the (masked) input shows
            // the decrypted plaintext so the user can see/edit their own key.
            vt_key_input: TextEdit::new(AppConfig::effective_vt_api_key(&config.vt_api_key)),
            system_dark: None,
            app_icon_pixels: HashMap::new(),
            winget_table: TableState::new(),
            history_table: TableState::new(),
            autostart_enabled: config.autostart_enabled,
            tray_slot: Arc::new(Mutex::new(None)),
            tray_shared: None,
            monitor_events: 0,
            update_progress: Arc::new(Mutex::new(HashMap::new())),
            update_gate: Arc::new(UpdateGate::new()),
            gate_holders: HashMap::new(),
            dialog: None,
            tracked_filter: TrackedFilter::All,
            tracked_sort: SortMode::Name,
            catalog_search: TextEdit::default(),
            catalog_category: None,
            new_source_name: TextEdit::default(),
            new_source_url: TextEdit::default(),
            stars_username: TextEdit::default(),
            winget_search: TextEdit::default(),
            history_search: TextEdit::default(),
            history_filter: HistoryFilter::All,
            package_input: TextEdit::default(),
            package_tool: "winget".to_string(),
            card_menu_open: None,
            header_menu_open: false,
            #[cfg(windows)]
            updater: None,
            sidebar_open: true,
            advanced_open: false,
            palette: PaletteState::default(),
        };
        state.init_catalog();
        state
    }

    /// Load the bundled seed catalog and any registered remote sources into
    /// the catalog service, then mirror the service entries into the UI list.
    pub fn init_catalog(&mut self) {
        const BUNDLED_CATALOG: &str = include_str!("../../appwatch-infra/assets/catalog.json");
        let entries = {
            let mut svc = self.services.catalog_service.lock().unwrap();
            svc.add_seed_source("seed");
            svc.add_user_source();
            for e in parse_catalog_json(BUNDLED_CATALOG, "seed") {
                svc.add_entry(catalog_entry_to_infra(&e));
            }
            for src in &self.config.catalog_sources {
                svc.add_remote_source(&src.name, &src.url, src.enabled);
            }
            svc.merge_from_config(&self.config);
            svc.list(None)
                .into_iter()
                .map(infra_to_catalog_entry)
                .collect::<Vec<_>>()
        };
        self.catalog_entries = entries;
    }

    /// Re-read the catalog entries from the shared catalog service.
    pub fn reload_catalog(&mut self) {
        let entries = {
            let svc = self.services.catalog_service.lock().unwrap();
            svc.list(None)
                .into_iter()
                .map(infra_to_catalog_entry)
                .collect::<Vec<_>>()
        };
        self.catalog_entries = entries;
    }

    /// Append a catalog entry from a remote source (deduplicated by name+source).
    pub fn add_remote_catalog_entries(&mut self, source_name: &str, entries: Vec<CatalogEntry>) {
        let source_id = format!("remote:{source_name}");
        let mut svc = self.services.catalog_service.lock().unwrap();
        let existing: std::collections::HashSet<(String, String)> = svc
            .list(None)
            .into_iter()
            .map(|e| (e.name.to_lowercase(), e.source.clone()))
            .collect();
        let mut added = 0usize;
        for mut e in entries {
            e.source = source_id.clone();
            if existing.contains(&(e.name.to_lowercase(), source_id.clone())) {
                continue;
            }
            svc.add_entry(catalog_entry_to_infra(&e));
            added += 1;
        }
        drop(svc);
        self.reload_catalog();
        self.notify(self.ts(
            "status.catalog_remote_refreshed",
            &[("source", source_name), ("added", &added.to_string())],
        ));
    }

    /// Append an update history entry.
    pub fn add_update_history(&mut self, entry: UpdateHistoryEntry) {
        self.update_history.push(entry);
        if self.update_history.len() > 500 {
            self.update_history.remove(0);
        }
    }

    /// Persist the current config to disk.
    ///
    /// Real app: `main` starts a latest-wins writer thread next to the UI
    /// handle — the serialized JSON is posted there and the UI thread never
    /// blocks on config disk IO (the "update closure blocked 17-20 ms"
    /// warnings). Headless/tests: the synchronous path writes atomically
    /// (temp + rename) so persistence assertions stay deterministic.
    pub fn save_config(&self) -> Result<(), String> {
        // Sync tracked_apps and UI state back into config before saving.
        let mut config = self.config.clone();
        config.tracked_apps = self.tracked_apps.clone();
        config.language = match self.language {
            Language::Russian => "ru".to_string(),
            Language::English => "en".to_string(),
        };
        config.theme = self.theme;
        config.win11_style = self.win11_style;
        config.auto_check_enabled = self.auto_check_enabled;
        config.auto_apply_updates = self.auto_apply_updates;
        // Migrate a legacy plaintext PAT to DPAPI at write time: what lands
        // on disk is ciphertext; the in-memory field stays legacy until the
        // next load (every consumer runs it through effective_github_token,
        // which decrypts or passes plaintext through).
        config.github_token = match &self.github_token_encrypted {
            Some(s) if AppConfig::decrypt_github_token(s).is_err() => {
                Some(AppConfig::encrypt_github_token(s).unwrap_or_else(|_| s.clone()))
            }
            other => other.clone(),
        };
        // Migrate a legacy plaintext VirusTotal API key to DPAPI at write time
        // (S7), same rule as the PAT: decrypt fails on non-ciphertext, so a
        // failure means "legacy plaintext" → re-encrypt. Ciphertext (just saved
        // via SettingsSave) decrypts fine and is left untouched — no double
        // encryption. Empty keys stay empty.
        if !config.vt_api_key.trim().is_empty()
            && AppConfig::decrypt_github_token(&config.vt_api_key).is_err()
        {
            config.vt_api_key = AppConfig::encrypt_github_token(&config.vt_api_key)
                .unwrap_or_else(|_| config.vt_api_key.clone());
        }
        config.show_onboarding = self.show_onboarding;

        let json = serde_json::to_string_pretty(&config)
            .map_err(|e| format!("failed to serialize config: {e}"))?;

        // Keep the background monitor's view of apps/config in sync
        // (in-memory — independent of the write below).
        self.sync_monitor_state();

        if let Some(tx) = &self.config_tx {
            let _ = tx.send(json);
            return Ok(());
        }
        write_config_atomic(&self.paths.config_file, &json)?;

        Ok(())
    }

    /// Spawn the latest-wins config writer thread. Called from `main` next
    /// to the UI handle; headless runs keep the synchronous save path.
    pub fn start_config_writer(&mut self) {
        use std::sync::mpsc;
        let (tx, rx) = mpsc::channel::<String>();
        let path = self.paths.config_file.clone();
        let spawned = std::thread::Builder::new()
            .name("appwatch config-writer".to_string())
            .spawn(move || {
                while let Ok(json) = rx.recv() {
                    // Latest wins: collapse a burst of saves into one write.
                    let mut latest = json;
                    while let Ok(next) = rx.try_recv() {
                        latest = next;
                    }
                    if let Err(e) = write_config_atomic(&path, &latest) {
                        log::error!("config save failed: {e}");
                    }
                }
            });
        if spawned.is_ok() {
            self.config_tx = Some(tx);
        }
    }

    /// Re-extract all app icons on a worker thread and post the pixels back
    /// — the synchronous [`Self::refresh_icons`] used to run every exe's
    /// icon extraction on the UI thread at startup and on menu clicks.
    pub fn refresh_icons_async(&mut self) {
        let apps: Vec<(String, String)> = self
            .tracked_apps
            .iter()
            .map(|a| {
                (
                    a.name.clone(),
                    self.tracked_app_exe(a).to_string_lossy().to_string(),
                )
            })
            .collect();
        let Some(handle) = self.app_handle.clone() else {
            self.refresh_icons(); // headless fallback
            return;
        };
        let icons = self.services.icons.clone();
        let spawned = std::thread::Builder::new()
            .name("appwatch icons".to_string())
            .spawn(move || {
                let mut found: Vec<(String, u32, u32, Vec<u8>)> = Vec::new();
                if let Some(icons) = &icons {
                    let guard = icons.lock().unwrap();
                    // Clear once per batch — the per-app clear inside
                    // refresh_icons_for defeated the icon cache entirely.
                    guard.clear_cache();
                    for (name, path) in &apps {
                        if let Some((w, h, rgba)) = guard.extract_icon_rgba(path, ICON_TILE_PT) {
                            found.push((name.clone(), w, h, rgba));
                        }
                    }
                }
                handle.update(move |s, _| {
                    s.app_icon_pixels.clear();
                    for (name, w, h, rgba) in found {
                        s.app_icon_pixels
                            .insert(name, (w, h, Pixels::from_rgba(w, h, rgba)));
                    }
                });
            });
        if spawned.is_err() {
            self.refresh_icons();
        }
    }

    /// Push the current apps and effective config into the shared monitor
    /// state (non-blocking: skipped when the monitor thread holds the lock).
    pub fn sync_monitor_state(&self) {
        if let Ok(mut cfg) = self.services.monitor_config.try_write() {
            *cfg = self.effective_config();
        }
        if let Ok(mut apps) = self.services.monitor_apps.try_lock() {
            *apps = self.tracked_apps.clone();
        }
    }

    /// Resolve effective dark mode for this frame. Explicit Light/Dark wins;
    /// `System` uses the `ThemeService` reading captured at startup and falls
    /// back to Rune's own system detection when unavailable.
    pub fn is_dark(&self, cx: &Cx<AppState>) -> bool {
        match self.theme {
            AppTheme::System => self.system_dark.unwrap_or_else(|| cx.system_dark()),
            AppTheme::Dark => true,
            AppTheme::Light => false,
        }
    }

    /// Re-extract icons for all tracked apps via `IconExtractor` and rasterize
    /// them to RGBA pixels (40 pt cap) for the card avatars.
    /// Returns how many apps had an icon available.
    pub fn refresh_icons(&mut self) -> usize {
        self.app_icon_pixels.clear();
        self.refresh_icons_for(|_| true)
    }

    /// Re-extract the icon of every tracked app matching `keep` (e.g. one app
    /// by name); other apps' pixels are left untouched. Returns the count of
    /// apps whose icon was (re)rasterized successfully.
    pub fn refresh_icons_for(&mut self, keep: impl Fn(&str) -> bool) -> usize {
        #[cfg(windows)]
        {
            let Some(icons) = &self.services.icons else {
                return 0;
            };
            let mut found = 0usize;
            for app in self.tracked_apps.clone() {
                if !keep(&app.name) {
                    continue;
                }
                let exe = self.tracked_app_exe(&app);
                let path = exe.to_string_lossy().to_string();
                let guard = icons.lock().unwrap();
                guard.clear_cache();
                let extracted = guard.extract_icon_rgba(&path, ICON_TILE_PT);
                drop(guard);
                if let Some((w, h, rgba)) = extracted {
                    self.app_icon_pixels
                        .insert(app.name.clone(), (w, h, Pixels::from_rgba(w, h, rgba)));
                    found += 1;
                } else {
                    self.app_icon_pixels.remove(&app.name);
                }
            }
            found
        }
        #[cfg(not(windows))]
        {
            let _ = keep;
            0
        }
    }

    /// Resolve the executable path of a tracked app (install dir or default).
    /// Path macros (%LOCALAPPDATA%, %APPS%, ...) are expanded — they were
    /// stored verbatim until [`path_macro_resolver`] was wired here.
    pub fn tracked_app_exe(&self, app: &TrackedApp) -> PathBuf {
        let apps_root_str = self.paths.apps_root.to_string_lossy().to_string();
        let install_dir = appwatch_core::path_macro_resolver::PathMacroResolver::expand(
            app.install_directory.as_deref(),
            Some(apps_root_str.as_str()),
        )
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| {
            if let Some(root) = &self.config.install_root {
                PathBuf::from(root).join(&app.name)
            } else {
                self.paths.apps_root.join(&app.name)
            }
        });
        install_dir.join(
            app.executable_name
                .clone()
                .unwrap_or_else(|| format!("{}.exe", app.name)),
        )
    }

    /// Apply persisted settings to Windows at startup: autostart registry
    /// entry, system theme detection, icon extraction, and the background
    /// update monitor when auto-check is enabled.
    pub fn apply_startup(&mut self) {
        #[cfg(windows)]
        {
            if let Some(autostart) = &self.services.autostart {
                let svc = autostart.lock().unwrap();
                if svc.is_enabled() != self.config.autostart_enabled {
                    svc.set_enabled(self.config.autostart_enabled);
                }
                self.autostart_enabled = svc.is_enabled();
            }
            if let Some(theme_service) = &self.services.theme_service {
                let detected = theme_service.lock().unwrap().detect_theme();
                self.system_dark = Some(matches!(detected, appwatch_platform::theme::Theme::Dark));
            }
        }
        // Mirror autostart + language into the tray menu's shared state (the
        // icon itself is created in `main` via `crate::tray::create_tray`).
        if let Some(shared) = &self.tray_shared {
            shared.set(self.autostart_enabled, self.language);
        }
        self.refresh_icons_async();
        // L7: recover any update a previous crash/reboot interrupted, before
        // the monitor starts checking.
        self.recover_interrupted_updates_async();
        self.start_background_monitor();
    }

    /// L7: startup recovery for updates interrupted by a crash or reboot. The
    /// journal records in-flight updates; a lingering `Applying`/`HealthCheck`
    /// entry means the previous session died mid-apply. If that left the app's
    /// install dir missing, restore the most recent archived version. Runs on a
    /// background task (the rollback is blocking IO) and notifies the UI per
    /// recovered app. No-op without a UI handle. Independent of
    /// `auto_check_enabled` — recovery is about crashes, not update checks.
    fn recover_interrupted_updates_async(&mut self) {
        let Some(handle) = self.app_handle.clone() else {
            return;
        };
        let journal = Arc::clone(&self.services.journal_store);
        let engine = Arc::clone(&self.services.update_engine);
        let apps = self.tracked_apps.clone();
        let apps_root = self.paths.apps_root.to_string_lossy().to_string();
        let install_root = self.config.install_root.clone();
        spawn_async(
            handle,
            "appwatch recover updates",
            move || async move {
                let mut recovered: Vec<String> = Vec::new();
                // Snapshot the pending entries, then release the journal lock.
                let pending = {
                    let j = journal.lock().await;
                    match j.load().await {
                        Ok(journal) => journal.pending,
                        Err(_) => Vec::new(),
                    }
                };
                for p in &pending {
                    // Only Applying/HealthCheck touched the install dir; a
                    // Downloading/Verifying entry left it untouched.
                    if !matches!(p.stage, UpdateStage::Applying | UpdateStage::HealthCheck) {
                        continue;
                    }
                    let Some(app) = apps
                        .iter()
                        .find(|a| a.name.eq_ignore_ascii_case(&p.app_key))
                    else {
                        continue;
                    };
                    let install_dir = app_install_dir(app, &apps_root, install_root.as_deref());
                    if install_dir.exists() {
                        // App present — the apply finished or never reached the
                        // destructive replace; leave it alone.
                        continue;
                    }
                    // Install dir is gone — restore the last archived version.
                    let rolled = {
                        let eng = engine.lock().await;
                        eng.rollback_to_latest_archive(&app.name, &install_dir)
                            .await
                            .unwrap_or(false)
                    };
                    if rolled {
                        recovered.push(app.name.clone());
                    }
                }
                // Entries are processed/stale now — drop the whole journal.
                let _ = journal.lock().await.clear().await;
                Ok::<Vec<String>, String>(recovered)
            },
            move |s: &mut AppState, outcome| {
                if let Ok(recovered) = outcome {
                    for name in recovered {
                        s.notify(s.ts("status.update_recovered", &[("app", &name)]));
                    }
                }
            },
        );
    }

    /// Start the periodic background update monitor on its own thread and
    /// forward its events onto the UI thread. No-op without a UI handle or
    /// when auto-check is disabled.
    pub fn start_background_monitor(&mut self) {
        if !self.auto_check_enabled {
            return;
        }
        let Some(handle) = self.app_handle.clone() else {
            return;
        };
        if self
            .services
            .monitor
            .lock()
            .map(|m| m.is_some())
            .unwrap_or(false)
        {
            return;
        }
        // Seed the shared mirrors before the monitor runs its first check.
        *self.services.monitor_config.blocking_write() = self.effective_config();
        *self.services.monitor_apps.blocking_lock() = self.tracked_apps.clone();

        let hours = self.config.check_interval_hours.max(1) as u64;
        let monitor = Arc::new(BackgroundMonitor::new(&self.effective_config(), hours));
        if let Ok(mut slot) = self.services.monitor.lock() {
            *slot = Some(Arc::clone(&monitor));
        }
        let mut events = monitor.subscribe();
        let engine = Arc::clone(&self.services.update_engine);
        let apps = Arc::clone(&self.services.monitor_apps);
        let config = Arc::clone(&self.services.monitor_config);

        let spawned = std::thread::Builder::new()
            .name("appwatch-monitor".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let h = handle.clone();
                        h.update(move |s, _| {
                            s.notify(s.ts(
                                "status.background_runtime_failed",
                                &[("error", &e.to_string())],
                            ));
                        });
                        return;
                    }
                };
                rt.block_on(async move {
                    // WingetService is a stateless unit struct — the monitor
                    // gets its own instance for the background winget scan.
                    let winget =
                        Some(appwatch_infra::winget::WingetService::new());
                    if let Err(e) = monitor
                        .start(engine, apps, config, detect_arch(), winget)
                        .await
                    {
                        let h = handle.clone();
                        h.update(move |s, _| {
                            s.notify(
                                s.ts("status.background_failed", &[("error", &e.to_string())]),
                            );
                        });
                        return;
                    }
                    loop {
                        match events.recv().await {
                            Ok(ev) => {
                                // Owned, language-neutral payload; the status
                                // message is translated inside the UI-thread
                                // update closure where `AppState` is available.
                                enum BgMsg {
                                    Check(String, String),
                                    Error(String, String),
                                    Cycle(usize),
                                }
                                let bg = match &ev {
                                    appwatch_infra::background_monitor::MonitorEvent::CheckCompleted {
                                        app_name,
                                        result,
                                    } => BgMsg::Check(app_name.clone(), apply_result_detail(result)),
                                    appwatch_infra::background_monitor::MonitorEvent::ErrorOccurred {
                                        app_name,
                                        error,
                                    } => BgMsg::Error(app_name.clone(), error.clone()),
                                    appwatch_infra::background_monitor::MonitorEvent::CycleCompleted {
                                        updates_found,
                                        ..
                                    } => BgMsg::Cycle(*updates_found),
                                };
                                // C# parity: one summary toast per cycle
                                // (IToastService.ShowSummary), not per app —
                                // gated by the user's toast setting.
                                let cycle_updates = match &ev {
                                    appwatch_infra::background_monitor::MonitorEvent::CycleCompleted {
                                        updates_found,
                                        ..
                                    } => *updates_found,
                                    _ => 0,
                                };
                                // C# C12 parity: the monitor reports when the
                                // next cycle is due — persist it so the UI
                                // schedule display + the next restart honor it
                                // without waiting for another run.
                                let cycle_next_run = match &ev {
                                    appwatch_infra::background_monitor::MonitorEvent::CycleCompleted {
                                        next_run_utc,
                                        ..
                                    } => *next_run_utc,
                                    _ => None,
                                };
                                // C# parity: consent-gated background auto-apply.
                                // The monitor only emits CheckCompleted for apps
                                // whose status is UpdateAvailable.
                                let auto_apply_app = match &ev {
                                    appwatch_infra::background_monitor::MonitorEvent::CheckCompleted {
                                        app_name,
                                        ..
                                    } => Some(app_name.clone()),
                                    _ => None,
                                };
                                let h = handle.clone();
                                h.update(move |s, _| {
                                    s.monitor_events = s.monitor_events.saturating_add(1);
                                    s.status_message = Some(match &bg {
                                        BgMsg::Check(app, detail) => s.ts(
                                            "status.background_check",
                                            &[("app", app), ("detail", detail)],
                                        ),
                                        BgMsg::Error(app, error) => s.ts(
                                            "status.background_error",
                                            &[("app", app), ("error", error)],
                                        ),
                                        BgMsg::Cycle(n) => {
                                            s.ts("status.background_cycle", &[("n", &n.to_string())])
                                        }
                                    });
                                    if cycle_updates > 0 && s.config.toast_notifications_enabled {
                                        let title = s.t("notification.summary_title");
                                        let body = s
                                            .t("notification.summary_body")
                                            .replace("{count}", &cycle_updates.to_string());
                                        post_toast(&title, &body);
                                        #[cfg(windows)]
                                        if let Some(sound) = s.services.sound.as_ref() {
                                            let _ = sound
                                                .lock()
                                                .map(|snd| snd.play_notification());
                                        }
                                    }
                                    if let Some(app_name) = auto_apply_app {
                                        s.auto_apply_if_consented(&app_name);
                                    }
                                    if let Some(next) = cycle_next_run {
                                        s.config.background_check_next_run_utc = Some(next);
                                        s.config.last_check_utc =
                                            Some(appwatch_core::models::now_utc());
                                        let _ = s.save_config();
                                    }
                                });
                            }
                            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                        }
                    }
                });
            });
        if let Err(e) = spawned {
            self.notify(self.ts(
                "status.background_start_failed",
                &[("error", &e.to_string())],
            ));
        }
    }

    /// Look up a translated string by key (sync helper used by views).
    pub fn t(&self, key: &str) -> String {
        self.localization.t(key)
    }

    /// Live self-update phase for the views (dialog, Settings card). `None`
    /// when the updater is not running (non-Windows, headless, failed start).
    #[cfg(windows)]
    pub fn update_mirror(&self) -> Option<appwatch_infra::updater_view::UpdateMirror> {
        self.updater.as_ref().map(|u| u.mirror())
    }

    /// Live self-update phase for the views on non-Windows targets: always
    /// `None` (the dialog renders the "unavailable" branch).
    #[cfg(not(windows))]
    pub fn update_mirror(&self) -> Option<appwatch_infra::updater_view::UpdateMirror> {
        None
    }

    /// Record a user-facing status message and surface it as a toast.
    ///
    /// The sidebar-footer status channel was removed (it read as technical
    /// noise for ordinary users); toasts are the user-facing channel now,
    /// gated by the `toast_notifications_enabled` setting (default true).
    /// In-progress messages ("Checking {app}...", "Upgrading packages...")
    /// keep assigning `status_message` directly — they feed the page-level
    /// busy banner and the per-app progress blocks, not the toast stream.
    pub fn notify(&mut self, msg: String) {
        self.status_message = Some(msg.clone());
        if self.config.toast_notifications_enabled {
            post_toast(&self.t("app.title"), &msg);
        }
    }

    /// Play a WinUI3-style UI sound (best-effort — never blocks or fails an
    /// action). Gated by the "Sound effects" setting and the real-app
    /// handle: headless runs (tests) never touch the audio device.
    pub fn ui_sound(&self, sound: UiSound) {
        if !self.config.sound_effects_enabled || self.app_handle.is_none() {
            return;
        }
        #[cfg(windows)]
        {
            let platform_sound = match sound {
                UiSound::Invoke => appwatch_platform::sound::UiSound::Invoke,
                UiSound::Show => appwatch_platform::sound::UiSound::Show,
                UiSound::Hide => appwatch_platform::sound::UiSound::Hide,
                UiSound::MoveNext => appwatch_platform::sound::UiSound::MoveNext,
                UiSound::MovePrevious => appwatch_platform::sound::UiSound::MovePrevious,
                UiSound::GoBack => appwatch_platform::sound::UiSound::GoBack,
            };
            if let Some(snd) = &self.services.sound {
                let _ = snd.lock().unwrap().play_ui_sound(platform_sound);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = sound;
        }
    }

    /// Open a modal dialog — plays the WinUI3-style "Show" sound.
    pub fn open_dialog(&mut self, d: DialogState) {
        self.dialog = Some(d);
        self.ui_sound(UiSound::Show);
    }

    /// Close the open modal dialog — plays the "Hide" sound; silent when
    /// nothing was open.
    pub fn close_dialog(&mut self) {
        if self.dialog.is_some() {
            self.dialog = None;
            self.ui_sound(UiSound::Hide);
        }
    }

    /// Translate `key` and substitute `{placeholder}` tokens from `args`.
    ///
    /// Shorthand for status messages: `s.ts("status.checking", &[("app", name)])`.
    ///
    /// Numeric arguments support plural selection through the token
    /// `{name:plural:one|few|many}` (2 forms = one/many, 3 forms = Slavic
    /// one/few/many). The token renders count + form as one unit:
    /// `{errors:plural:ошибка|ошибки|ошибок}` with `errors=2` → "2 ошибки".
    /// The form is chosen by [`Language::plural_index`] from the argument's
    /// numeric value, so Russian renders "1 ошибка / 2 ошибки / 5 ошибок" and
    /// English "1 error / 5 errors" instead of a fixed plural. Unknown tokens
    /// are left verbatim, matching the old `String::replace` behaviour.
    pub fn ts(&self, key: &str, args: &[(&str, &str)]) -> String {
        let template = self.t(key);
        let lang = self.localization.language();
        let mut out = String::with_capacity(template.len());
        let mut rest = template.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            rest = &rest[open + 1..];
            let Some(close) = rest.find('}') else {
                out.push('{');
                out.push_str(rest);
                break;
            };
            let (token, tail) = rest.split_at(close);
            rest = &tail[1..];
            match token.split_once(":plural:") {
                Some((name, forms)) => {
                    let value = args
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(_, v)| *v)
                        .unwrap_or("0");
                    let value = value.trim();
                    let forms: Vec<&str> = forms.split('|').collect();
                    let n: usize = value.parse().unwrap_or(0);
                    // Count and form render together — the token replaces the
                    // whole "{n} noun" phrase, not just the noun.
                    out.push_str(value);
                    out.push(' ');
                    out.push_str(forms[lang.plural_index(n, forms.len())]);
                }
                None => match args.iter().find(|(n, _)| *n == token) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(token);
                        out.push('}');
                    }
                },
            }
        }
        out.push_str(rest);
        out
    }

    /// Cycle the appearance (System → Light → Dark → System), persisted like
    /// the Settings segmented control. Shared by the Ctrl+Alt+T global
    /// shortcut and the command palette's theme command.
    pub fn cycle_theme(&mut self) {
        let next = match self.theme {
            AppTheme::System => AppTheme::Light,
            AppTheme::Light => AppTheme::Dark,
            AppTheme::Dark => AppTheme::System,
        };
        self.dispatch(HostCommand::SetTheme { theme: next });
    }

    /// Get the update check result for an app, if available.
    pub fn update_result(&self, app_name: &str) -> Option<UpdateCheckResult> {
        self.update_results.lock().unwrap().get(app_name).cloned()
    }

    /// Snapshot of the effective configuration, including live UI state.
    fn effective_config(&self) -> AppConfig {
        let mut config = self.config.clone();
        config.tracked_apps = self.tracked_apps.clone();
        config.language = match self.language {
            Language::Russian => "ru".to_string(),
            Language::English => "en".to_string(),
        };
        config.theme = self.theme;
        config.win11_style = self.win11_style;
        config.auto_check_enabled = self.auto_check_enabled;
        config.auto_apply_updates = self.auto_apply_updates;
        config.github_token = self.github_token_encrypted.clone();
        config.show_onboarding = self.show_onboarding;
        config
    }

    fn find_tracked_app(&self, key: &str) -> Option<TrackedApp> {
        self.tracked_apps
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(key))
            .cloned()
    }

    /// Kick off a background check/apply for one app and push results back
    /// to the UI thread. Shared by UpdateApp and InstallApp.
    fn start_apply(&mut self, app: TrackedApp, verb: ApplyVerb) -> CommandResult {
        let key = app.name.clone();
        // Per-app gate (the ported UpdateGate was dead code): a second
        // concurrent operation on the SAME app — background auto-apply
        // racing a manual click — is refused cleanly instead of touching
        // files, processes and the backup twice. The Releaser lives in
        // `gate_holders` until the done callback drops it.
        let gate_key = key.to_lowercase();
        match UpdateGate::try_acquire(&self.update_gate, &key) {
            Some(releaser) => {
                self.gate_holders.insert(gate_key.clone(), releaser);
            }
            None => {
                let hint = appwatch_core::update_error_hints::update_gate_hint(&key);
                self.notify(hint.clone());
                return CommandResult::Error { message: hint };
            }
        }
        self.status_message = Some(self.ts(verb.in_progress_key(), &[("app", &key)]));
        self.is_busy = true;

        // Set initial progress for this app.
        {
            let mut progress = self.update_progress.lock().unwrap();
            progress.insert(
                key.clone(),
                UpdateProgress {
                    key: key.clone(),
                    stage: UpdateStage::Downloading,
                    fraction: 0.0,
                },
            );
        }

        if let Some(handle) = self.app_handle.clone() {
            self.services
                .cancel_requested
                .store(false, Ordering::SeqCst);
            let services = Arc::clone(&self.services);
            let config = self.effective_config();
            let paths = self.paths.clone();
            let key_out = key.clone();
            spawn_async(
                handle,
                "appwatch apply app",
                move || update_one(services, app, config, paths),
                move |s, outcome| {
                    // Release the per-app gate first (Drop → unlock).
                    s.gate_holders.remove(&gate_key);
                    s.is_busy = false;
                    match outcome {
                        Ok((updated_app, apply_result, version, notes)) => {
                            let name = updated_app.name.clone();
                            let from_version = s
                                .tracked_apps
                                .iter()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                                .and_then(|a| a.current_version.clone())
                                .unwrap_or_default();
                            if let Some(existing) = s
                                .tracked_apps
                                .iter_mut()
                                .find(|a| a.name.eq_ignore_ascii_case(&name))
                            {
                                *existing = updated_app.clone();
                            } else {
                                s.tracked_apps.push(updated_app.clone());
                            }
                            s.update_results.lock().unwrap().remove(&name);
                            s.add_update_history(UpdateHistoryEntry {
                                app_name: name.clone(),
                                from_version,
                                to_version: version.clone(),
                                timestamp: appwatch_core::models::now_utc(),
                                success: true,
                                detail: Some(apply_result_detail(&apply_result)),
                                release_notes: notes,
                            });
                            s.notify(
                                s.ts(verb.done_key(), &[("app", &name), ("version", &version)]),
                            );
                            // Mark progress as done.
                            {
                                let mut progress = s.update_progress.lock().unwrap();
                                if let Some(p) = progress.get_mut(&name) {
                                    p.stage = UpdateStage::Done;
                                    p.fraction = 1.0;
                                }
                            }
                            let _ = s.save_config();
                        }
                        Err(e) => {
                            s.notify(
                                s.ts("status.apply_failed", &[("app", &key_out), ("error", &e)]),
                            );
                            s.add_update_history(UpdateHistoryEntry {
                                app_name: key_out.clone(),
                                from_version: String::new(),
                                to_version: String::new(),
                                timestamp: appwatch_core::models::now_utc(),
                                success: false,
                                detail: Some(e),
                                release_notes: None,
                            });
                            // Remove progress on failure.
                            s.update_progress.lock().unwrap().remove(&key_out);
                        }
                    }
                },
            );
        } else {
            // No UI handle (headless tests): nothing will ever run —
            // release the gate now instead of locking the app forever.
            self.gate_holders.remove(&gate_key);
        }
        CommandResult::Ok
    }

    /// C# parity: consent-gated background auto-apply. Called from the
    /// background monitor's event loop when a check found an update. The
    /// quadruple opt-in gate (`should_auto_apply`: global flag + enabled +
    /// per-app consent + launch_after_update) keeps this off unless the user
    /// explicitly asked for unattended updates for that specific app.
    /// Reuses [`Self::start_apply`] — the full manual pipeline (check →
    /// download → verify → journal → apply → history → config save).
    fn auto_apply_if_consented(&mut self, app_name: &str) {
        let config = self.effective_config();
        if let Some(app) = self.find_tracked_app(app_name)
            && appwatch_core::policy::should_auto_apply(&config, &app)
        {
            self.start_apply(app, ApplyVerb::AutoApply);
        }
    }

    // ── command dispatch ──────────────────────────────────────────

    /// Kick off a background WinGet scan of available upgrades.
    fn start_winget_scan(&mut self) -> CommandResult {
        self.status_message = Some(self.t("status.winget_scanning"));
        self.is_busy = true;
        if let Some(handle) = self.app_handle.clone() {
            let services = Arc::clone(&self.services);
            let _ = rune::task::spawn("appwatch winget scan", move || {
                let outcome = winget_scan_sync(&services.winget_service);
                handle.update(move |s, _| {
                    s.is_busy = false;
                    match outcome {
                        Ok(list) => {
                            let n = list.len();
                            s.winget_upgrades = list;
                            s.notify(s.ts("status.winget_found", &[("n", &n.to_string())]));
                        }
                        Err(e) if e == WINGET_UNAVAILABLE => {
                            s.notify(s.t("status.winget_unavailable"));
                        }
                        Err(e) => {
                            s.notify(s.ts("status.winget_scan_failed", &[("error", &e)]));
                        }
                    }
                });
            });
        }
        CommandResult::Ok
    }

    /// Kick off background WinGet upgrades for the given
    /// (package_id, name, installed_version) triples. The display name
    /// enables the `--location` retry for packages that demand an explicit
    /// install location (winget 0x8A15005F); the third element is the
    /// version registered before the upgrade — it feeds the post-upgrade
    /// verification below.
    fn start_winget_upgrades(&mut self, ids: Vec<(String, String, String)>) -> CommandResult {
        if ids.is_empty() {
            self.notify(self.t("status.winget_none_selected"));
            return CommandResult::Ok;
        }
        self.status_message =
            Some(self.ts("status.winget_upgrading", &[("n", &ids.len().to_string())]));
        self.is_busy = true;
        if let Some(handle) = self.app_handle.clone() {
            let services = Arc::clone(&self.services);
            let _ = rune::task::spawn("appwatch winget upgrade", move || {
                let mut ok = 0usize;
                let mut fail = 0usize;
                let mut last_err: Option<String> = None;
                // First "winget said success but the version never moved"
                // package — surfaced in the summary instead of a phantom win.
                let mut noop_first: Option<(String, String)> = None;
                for (id, name, before) in ids {
                    // Row-level feedback while winget.exe runs: the table's
                    // status column shows "Upgrading..." for this package, so
                    // the page proves the batch is alive instead of freezing
                    // until every package finished.
                    {
                        let mark = id.clone();
                        handle.update(move |s, _| {
                            if !s.winget_upgrading.contains(&mark) {
                                s.winget_upgrading.push(mark);
                            }
                        });
                    }
                    let res = {
                        let svc = services.winget_service.lock().unwrap();
                        svc.upgrade_package_async(
                            &id,
                            if name.is_empty() {
                                None
                            } else {
                                Some(name.as_str())
                            },
                        )
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                    };
                    // Verify the upgrade actually landed: winget can exit 0
                    // without completing an MSIX deployment (the App
                    // Installer half-update), and trusting the exit code
                    // alone produced phantom "updated" rows whose upgrade
                    // reappeared on every rescan. Re-query the registered
                    // version; when the query itself fails (None), winget's
                    // exit code is trusted.
                    let verified = if res.is_ok() {
                        let svc = services.winget_service.lock().unwrap();
                        svc.installed_version(&id).ok().flatten()
                    } else {
                        None
                    };
                    let noop = verified.as_deref().is_some_and(|v| v == before.as_str());
                    let succeeded = res.is_ok() && !noop;
                    if noop {
                        fail += 1;
                        if noop_first.is_none() {
                            noop_first = Some((id.clone(), before.clone()));
                        }
                    } else if succeeded {
                        ok += 1;
                    } else if let Err(e) = res {
                        fail += 1;
                        last_err = Some(format!("{id}: {e}"));
                    }
                    // Unmark the row and apply its outcome per package: a row
                    // that really moved takes the verified version (falling
                    // back to the scan's "available" when verification was
                    // impossible); noop/failed rows stay untouched so the
                    // list remains truthful.
                    {
                        let done = id;
                        let new_version = verified;
                        handle.update(move |s, _| {
                            s.winget_upgrading.retain(|x| x != &done);
                            if succeeded
                                && let Some(u) =
                                    s.winget_upgrades.iter_mut().find(|u| u.package_id == done)
                            {
                                u.selected = false;
                                u.current_version =
                                    new_version.unwrap_or_else(|| u.available_version.clone());
                            }
                        });
                    }
                }
                handle.update(move |s, _| {
                    s.is_busy = false;
                    // The noop message rides in the error slot so the summary
                    // reports an honest fail count.
                    let noop_msg = noop_first.map(|(id, v)| {
                        s.ts("status.winget_noop", &[("package", &id), ("version", &v)])
                    });
                    let error_text = match (noop_msg, last_err) {
                        (Some(n), Some(e)) => Some(format!("{n}; {e}")),
                        (Some(n), None) => Some(n),
                        (None, e) => e,
                    };
                    s.notify(match error_text {
                        Some(e) if fail > 0 => s.ts(
                            "status.winget_upgraded_with_error",
                            &[
                                ("ok", &ok.to_string()),
                                ("fail", &fail.to_string()),
                                ("error", &e),
                            ],
                        ),
                        _ => s.ts(
                            "status.winget_upgraded",
                            &[("ok", &ok.to_string()), ("fail", &fail.to_string())],
                        ),
                    });
                });
            });
        }
        CommandResult::Ok
    }

    /// Dispatch a host command from the UI. Returns a `CommandResult`.
    /// Any mutation that changes `config` is persisted to disk.
    pub fn dispatch(&mut self, cmd: HostCommand) -> CommandResult {
        // WinUI3-style activation sound: every dispatched command is a
        // user element invocation (buttons, shortcuts, palette, tray).
        self.ui_sound(UiSound::Invoke);
        let needs_save = Self::command_needs_save(&cmd);
        let result = match cmd {
            // ── Tracked apps ──────────────────────────────────────────
            HostCommand::AddTrackedApp { app } => {
                if let Err(e) = validate_tracked_app_intake(&app, &self.paths) {
                    return CommandResult::Error { message: e };
                }
                if let Some(existing) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&app.name))
                {
                    *existing = app;
                } else {
                    self.tracked_apps.push(app);
                }
                CommandResult::Updated
            }
            HostCommand::EditTrackedApp { key, app } => {
                if let Err(e) = validate_tracked_app_intake(&app, &self.paths) {
                    return CommandResult::Error { message: e };
                }
                if let Some(existing) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&key))
                {
                    *existing = app;
                    CommandResult::Updated
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::RemoveTrackedApp { key } => {
                let before = self.tracked_apps.len();
                self.tracked_apps
                    .retain(|a| !a.name.eq_ignore_ascii_case(&key));
                if self.tracked_apps.len() < before {
                    CommandResult::Updated
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::CheckAppUpdates { key } => {
                let app = match self.find_tracked_app(&key) {
                    Some(a) => a,
                    None => {
                        return CommandResult::Error {
                            message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                        };
                    }
                };
                self.status_message = Some(self.ts("status.checking", &[("app", key.as_str())]));
                self.is_busy = true;

                // Set checking progress for this app.
                {
                    let mut progress = self.update_progress.lock().unwrap();
                    progress.insert(
                        key.clone(),
                        UpdateProgress {
                            key: key.clone(),
                            stage: UpdateStage::Downloading,
                            fraction: 0.0,
                        },
                    );
                }

                if let Some(handle) = self.app_handle.clone() {
                    self.services
                        .cancel_requested
                        .store(false, Ordering::SeqCst);
                    let services = Arc::clone(&self.services);
                    let config = self.effective_config();
                    let key_out = key.clone();
                    spawn_async(
                        handle,
                        "appwatch check app",
                        move || check_one(services, app, config),
                        move |s, outcome| {
                            s.is_busy = false;
                            match outcome {
                                Ok(result) => {
                                    let status = result.status;
                                    s.update_results
                                        .lock()
                                        .unwrap()
                                        .insert(key_out.clone(), result.clone());
                                    if let Some(existing) = s
                                        .tracked_apps
                                        .iter_mut()
                                        .find(|a| a.name.eq_ignore_ascii_case(&key_out))
                                    {
                                        *existing = result.app.clone();
                                    }
                                    let status_text =
                                        s.t(crate::components::ui::status_key(Some(status)));
                                    s.notify(s.ts(
                                        "status.check_result",
                                        &[("app", &key_out), ("status", &status_text)],
                                    ));
                                    let _ = s.save_config();
                                }
                                Err(e) => {
                                    s.notify(s.ts(
                                        "status.checking_failed",
                                        &[("app", &key_out), ("error", &e)],
                                    ));
                                }
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::CheckAllUpdates => {
                let apps = self.tracked_apps.clone();
                self.status_message =
                    Some(self.ts("status.checking_all", &[("n", &apps.len().to_string())]));
                self.is_busy = true;
                if apps.is_empty() {
                    self.is_busy = false;
                    self.notify(self.t("tracked.empty"));
                    return CommandResult::Ok;
                }
                if let Some(handle) = self.app_handle.clone() {
                    self.services
                        .cancel_requested
                        .store(false, Ordering::SeqCst);
                    let services = Arc::clone(&self.services);
                    let config = self.effective_config();
                    spawn_async(
                        handle,
                        "appwatch check all",
                        move || async move {
                            let mut results: Vec<(String, Result<UpdateCheckResult, String>)> =
                                Vec::new();
                            for app in apps {
                                if services.cancel_requested.load(Ordering::SeqCst) {
                                    break;
                                }
                                let name = app.name.clone();
                                let res =
                                    check_one(Arc::clone(&services), app, config.clone()).await;
                                results.push((name, res));
                            }
                            Ok(results)
                        },
                        move |s, outcome| {
                            s.is_busy = false;
                            match outcome {
                                Ok(results) => {
                                    let cancelled =
                                        s.services.cancel_requested.load(Ordering::SeqCst);
                                    let mut updates = 0usize;
                                    let mut errors = 0usize;
                                    for (name, res) in results {
                                        match res {
                                            Ok(r) => {
                                                if r.status == UpdateStatus::UpdateAvailable {
                                                    updates += 1;
                                                }
                                                s.update_results
                                                    .lock()
                                                    .unwrap()
                                                    .insert(name.clone(), r.clone());
                                                if let Some(existing) = s
                                                    .tracked_apps
                                                    .iter_mut()
                                                    .find(|a| a.name.eq_ignore_ascii_case(&name))
                                                {
                                                    *existing = r.app.clone();
                                                }
                                            }
                                            Err(e) => {
                                                errors += 1;
                                                let _ = e;
                                            }
                                        }
                                    }
                                    s.notify(if cancelled {
                                        s.t("status.cancelled")
                                    } else {
                                        s.ts(
                                            "status.check_complete",
                                            &[
                                                ("updates", &updates.to_string()),
                                                ("errors", &errors.to_string()),
                                            ],
                                        )
                                    });
                                    let _ = s.save_config();
                                }
                                Err(e) => {
                                    s.notify(s.ts("status.check_all_failed", &[("error", &e)]));
                                }
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::CancelCheck => {
                self.services.cancel_requested.store(true, Ordering::SeqCst);
                self.is_busy = false;
                self.notify(self.t("status.cancelled"));
                CommandResult::Ok
            }
            HostCommand::UpdateApp { key } => {
                let app = match self.find_tracked_app(&key) {
                    Some(a) => a,
                    None => {
                        return CommandResult::Error {
                            message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                        };
                    }
                };
                self.start_apply(app, ApplyVerb::Update)
            }
            HostCommand::UpdateAll => {
                let apps = self.tracked_apps.clone();
                self.status_message =
                    Some(self.ts("status.updating_all", &[("n", &apps.len().to_string())]));
                self.is_busy = true;
                if apps.is_empty() {
                    self.is_busy = false;
                    self.notify(self.t("tracked.empty"));
                    return CommandResult::Ok;
                }
                if let Some(handle) = self.app_handle.clone() {
                    self.services
                        .cancel_requested
                        .store(false, Ordering::SeqCst);
                    let services = Arc::clone(&self.services);
                    let config = self.effective_config();
                    let paths = self.paths.clone();
                    spawn_async(
                        handle,
                        "appwatch update all",
                        move || async move {
                            let mut outcomes: Vec<(String, Result<AppliedApp, String>)> =
                                Vec::new();
                            for app in apps {
                                if services.cancel_requested.load(Ordering::SeqCst) {
                                    break;
                                }
                                let name = app.name.clone();
                                let res = update_one(
                                    Arc::clone(&services),
                                    app,
                                    config.clone(),
                                    paths.clone(),
                                )
                                .await;
                                outcomes.push((name, res));
                            }
                            Ok(outcomes)
                        },
                        move |s, outcome| {
                            s.is_busy = false;
                            match outcome {
                                Ok(outcomes) => {
                                    let mut ok = 0usize;
                                    let mut fail = 0usize;
                                    for (name, res) in outcomes {
                                        match res {
                                            Ok((updated_app, apply_result, version, notes)) => {
                                                ok += 1;
                                                let from_version = s
                                                    .tracked_apps
                                                    .iter()
                                                    .find(|a| a.name.eq_ignore_ascii_case(&name))
                                                    .and_then(|a| a.current_version.clone())
                                                    .unwrap_or_default();
                                                if let Some(existing) = s
                                                    .tracked_apps
                                                    .iter_mut()
                                                    .find(|a| a.name.eq_ignore_ascii_case(&name))
                                                {
                                                    *existing = updated_app;
                                                }
                                                s.update_results.lock().unwrap().remove(&name);
                                                s.add_update_history(UpdateHistoryEntry {
                                                    app_name: name.clone(),
                                                    from_version,
                                                    to_version: version,
                                                    timestamp: appwatch_core::models::now_utc(),
                                                    success: true,
                                                    detail: Some(apply_result_detail(
                                                        &apply_result,
                                                    )),
                                                    release_notes: notes,
                                                });
                                            }
                                            Err(e) => {
                                                // "already up to date" is not a failure.
                                                if e.contains("already up to date") {
                                                    continue;
                                                }
                                                fail += 1;
                                                s.add_update_history(UpdateHistoryEntry {
                                                    app_name: name.clone(),
                                                    from_version: String::new(),
                                                    to_version: String::new(),
                                                    timestamp: appwatch_core::models::now_utc(),
                                                    success: false,
                                                    detail: Some(e),
                                                    release_notes: None,
                                                });
                                            }
                                        }
                                    }
                                    let cancelled =
                                        s.services.cancel_requested.load(Ordering::SeqCst);
                                    s.notify(if cancelled {
                                        s.ts(
                                            "status.stopped",
                                            &[("ok", &ok.to_string()), ("fail", &fail.to_string())],
                                        )
                                    } else {
                                        s.ts(
                                            "status.updated",
                                            &[("ok", &ok.to_string()), ("fail", &fail.to_string())],
                                        )
                                    });
                                    let _ = s.save_config();
                                }
                                Err(e) => {
                                    s.notify(s.ts("status.update_all_failed", &[("error", &e)]));
                                }
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::RollbackApp { key, version } => {
                // Rollback restores an archived version via VersionStore.
                let app = match self.find_tracked_app(&key) {
                    Some(a) => a,
                    None => {
                        return CommandResult::Error {
                            message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                        };
                    }
                };
                let install_dir = app
                    .install_directory
                    .as_ref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.paths.apps_root.join(&app.name));
                // Rollback rewrites the install directory — boundary-check it
                // before the store touches it (defence in depth; the intake
                // validation already rejected malformed apps).
                if let Err(e) = appwatch_core::path_safety::validate_install_dir(
                    &install_dir,
                    &appwatch_protected_paths(&self.paths),
                ) {
                    return CommandResult::Error {
                        message: format!("rollback target {install_dir:?}: {e}"),
                    };
                }
                let store = VersionStore::new(self.paths.versions_root.clone());
                let app_name = app.name.clone();
                let version_out = version.clone();
                self.status_message = Some(self.ts(
                    "status.rolling_back",
                    &[("app", key.as_str()), ("version", version.as_str())],
                ));
                if let Some(handle) = self.app_handle.clone() {
                    let app_key = key.clone();
                    spawn_async(
                        handle,
                        "appwatch rollback",
                        move || async move {
                            store
                                .rollback(&app_name, &version_out, &install_dir)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        move |s, outcome| match outcome {
                            Ok(_) => {
                                if let Some(a) = s
                                    .tracked_apps
                                    .iter_mut()
                                    .find(|a| a.name.eq_ignore_ascii_case(&app_key))
                                {
                                    a.current_version = Some(version.clone());
                                }
                                s.notify(s.ts(
                                    "status.rolled_back",
                                    &[("app", app_key.as_str()), ("version", version.as_str())],
                                ));
                                s.add_update_history(UpdateHistoryEntry {
                                    app_name: app_key.clone(),
                                    from_version: String::new(),
                                    to_version: version.clone(),
                                    timestamp: appwatch_core::models::now_utc(),
                                    success: true,
                                    detail: Some("rollback".to_string()),
                                    release_notes: None,
                                });
                                let _ = s.save_config();
                            }
                            Err(e) => {
                                s.notify(s.ts("status.rollback_failed", &[("error", &e)]));
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::TogglePinVersion { key } => {
                if let Some(app) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&key))
                {
                    if app.pinned_version.is_some() {
                        app.pinned_version = None;
                    } else {
                        app.pinned_version = app.current_version.clone();
                    }
                    CommandResult::Updated
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::ToggleSkipVersion { key } => {
                if let Some(app) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&key))
                {
                    if app.skipped_version.is_some() {
                        app.skipped_version = None;
                    } else {
                        app.skipped_version = app.current_version.clone();
                    }
                    CommandResult::Updated
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::ResetRules { key } => {
                if let Some(app) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&key))
                {
                    app.pinned_version = None;
                    app.skipped_version = None;
                    CommandResult::Updated
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::InstallApp { key } => {
                let app = match self.find_tracked_app(&key) {
                    Some(a) => a,
                    None => {
                        return CommandResult::Error {
                            message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                        };
                    }
                };
                self.start_apply(app, ApplyVerb::Install)
            }
            HostCommand::UninstallApp { key } => {
                let app = match self.find_tracked_app(&key) {
                    Some(a) => a,
                    None => {
                        return CommandResult::Error {
                            message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                        };
                    }
                };
                self.status_message =
                    Some(self.ts("status.uninstalling", &[("app", key.as_str())]));
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    let services = Arc::clone(&self.services);
                    let config = self.effective_config();
                    let key_out = key.clone();
                    let paths = self.paths.clone();
                    spawn_async(
                        handle,
                        "appwatch uninstall",
                        move || uninstall_one(services, app, config, paths),
                        move |s, outcome| {
                            s.is_busy = false;
                            match outcome {
                                Ok(result) => {
                                    s.tracked_apps
                                        .retain(|a| !a.name.eq_ignore_ascii_case(&key_out));
                                    s.update_results.lock().unwrap().remove(&key_out);
                                    s.add_update_history(UpdateHistoryEntry {
                                        app_name: key_out.clone(),
                                        from_version: String::new(),
                                        to_version: String::new(),
                                        timestamp: appwatch_core::models::now_utc(),
                                        success: true,
                                        detail: Some(apply_result_detail(&result)),
                                        release_notes: None,
                                    });
                                    s.notify(s.ts("status.uninstalled", &[("app", &key_out)]));
                                    let _ = s.save_config();
                                }
                                Err(e) => {
                                    s.notify(s.ts(
                                        "status.uninstall_failed",
                                        &[("app", &key_out), ("error", &e)],
                                    ));
                                }
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::LaunchApp { key } => {
                let Some(app) = self.find_tracked_app(&key) else {
                    return CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    };
                };
                let install_dir = app
                    .install_directory
                    .as_ref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.paths.apps_root.join(&app.name));
                let exe_name = app
                    .executable_name
                    .clone()
                    .unwrap_or_else(|| format!("{}.exe", app.name));
                let exe_path = install_dir.join(exe_name);
                let exe_str = exe_path.to_string_lossy().to_string();
                #[cfg(windows)]
                let launched = self
                    .services
                    .launcher
                    .as_ref()
                    .map(|l| l.lock().unwrap().launch_simple(&exe_str))
                    .unwrap_or(false);
                #[cfg(not(windows))]
                let launched = {
                    let _ = &exe_str;
                    false
                };
                if launched {
                    self.notify(self.ts("status.launched", &[("app", key.as_str())]));
                    CommandResult::Ok
                } else {
                    self.notify(self.ts(
                        "status.launch_failed",
                        &[("app", key.as_str()), ("path", &exe_str)],
                    ));
                    CommandResult::Error {
                        message: self.ts(
                            "status.launch_failed",
                            &[("app", key.as_str()), ("path", &exe_str)],
                        ),
                    }
                }
            }
            HostCommand::CreateDesktopShortcut { key } => {
                let Some(app) = self.find_tracked_app(&key) else {
                    return CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    };
                };
                let install_dir = app
                    .install_directory
                    .as_ref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.paths.apps_root.join(&app.name));
                let exe = install_dir
                    .join(
                        app.executable_name
                            .clone()
                            .unwrap_or_else(|| format!("{}.exe", app.name)),
                    )
                    .to_string_lossy()
                    .to_string();
                #[cfg(windows)]
                let ok = self
                    .services
                    .shortcuts
                    .as_ref()
                    .map(|s| {
                        s.lock().unwrap().create_desktop_shortcut(
                            &app.name,
                            &exe,
                            "",
                            &install_dir.to_string_lossy(),
                        )
                    })
                    .unwrap_or(false);
                #[cfg(not(windows))]
                let ok = {
                    let _ = exe;
                    false
                };
                self.notify(if ok {
                    self.ts("status.shortcut_desktop_created", &[("app", key.as_str())])
                } else {
                    self.ts("status.shortcut_desktop_failed", &[("app", key.as_str())])
                });
                CommandResult::Ok
            }
            HostCommand::CreateStartMenuShortcut { key } => {
                let Some(app) = self.find_tracked_app(&key) else {
                    return CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    };
                };
                let install_dir = app
                    .install_directory
                    .as_ref()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| self.paths.apps_root.join(&app.name));
                let exe = install_dir
                    .join(
                        app.executable_name
                            .clone()
                            .unwrap_or_else(|| format!("{}.exe", app.name)),
                    )
                    .to_string_lossy()
                    .to_string();
                #[cfg(windows)]
                let ok = self
                    .services
                    .shortcuts
                    .as_ref()
                    .map(|s| {
                        s.lock().unwrap().create_start_menu_shortcut(
                            &app.name,
                            &exe,
                            "",
                            &install_dir.to_string_lossy(),
                        )
                    })
                    .unwrap_or(false);
                #[cfg(not(windows))]
                let ok = {
                    let _ = exe;
                    false
                };
                self.notify(if ok {
                    self.ts("status.shortcut_start_created", &[("app", key.as_str())])
                } else {
                    self.ts("status.shortcut_start_failed", &[("app", key.as_str())])
                });
                CommandResult::Ok
            }
            HostCommand::ScanSystem => {
                self.status_message = Some(self.t("status.scanning"));
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    let _ = std::thread::Builder::new()
                        .name("appwatch system scan".to_string())
                        .spawn(move || {
                            let scanner = SystemScanner::new();
                            let apps = scanner.scan();
                            let handle = handle.clone();
                            handle.update(move |s, _| {
                                s.is_busy = false;
                                let n = apps.len();
                                for app in &apps {
                                    // Add discovered apps to tracked apps if not already present.
                                    if !s
                                        .tracked_apps
                                        .iter()
                                        .any(|a| a.name.eq_ignore_ascii_case(&app.name))
                                    {
                                        let mut tracked = TrackedApp::new(
                                            app.name.clone(),
                                            "unknown".to_string(),
                                            "unknown".to_string(),
                                        );
                                        tracked.description = app.publisher.clone();
                                        tracked.install_directory = app
                                            .install_location
                                            .clone()
                                            .and_then(|p| p.to_str().map(|s| s.to_string()));
                                        tracked.current_version = app.version.clone();
                                        tracked.source_origin =
                                            appwatch_core::models::AppSourceOrigin::LocalInPlace;
                                        tracked.enabled = true;
                                        s.tracked_apps.push(tracked);
                                    }
                                }
                                s.notify(s.ts("status.scan_complete", &[("n", &n.to_string())]));
                                let _ = s.save_config();
                            });
                        })
                        .map_err(|e| {
                            self.notify(
                                self.ts("status.scan_failed", &[("error", &e.to_string())]),
                            );
                        });
                }
                CommandResult::Ok
            }
            HostCommand::BatchImport => {
                #[cfg(windows)]
                {
                    let picked = DialogService::new().open_file_dialog(
                        "Import apps from JSON",
                        "json",
                        "JSON files|*.json;*.jsonc|All files|*.*",
                    );
                    let Some(path) = picked else {
                        self.notify(self.t("status.batch_cancelled"));
                        return CommandResult::Ok;
                    };
                    match std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|json| {
                            serde_json::from_str::<Vec<TrackedApp>>(&json)
                                .map_err(|e| e.to_string())
                        }) {
                        Ok(apps) => {
                            let n = apps.len();
                            for app in apps {
                                if let Some(existing) = self
                                    .tracked_apps
                                    .iter_mut()
                                    .find(|a| a.name.eq_ignore_ascii_case(&app.name))
                                {
                                    *existing = app;
                                } else {
                                    self.tracked_apps.push(app);
                                }
                            }
                            self.notify(self.ts(
                                "status.batch_imported",
                                &[("n", &n.to_string()), ("path", path.as_str())],
                            ));
                            let _ = self.save_config();
                            CommandResult::Updated
                        }
                        Err(e) => {
                            self.notify(self.ts("status.batch_failed", &[("error", &e)]));
                            CommandResult::Error {
                                message: format!("batch import failed: {e}"),
                            }
                        }
                    }
                }
                #[cfg(not(windows))]
                {
                    self.notify(self.t("status.batch_unavailable"));
                    CommandResult::Ok
                }
            }
            HostCommand::ImportFromStars { username } => {
                self.status_message =
                    Some(self.ts("status.stars_importing", &[("username", username.as_str())]));
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    // Decrypt the stored token (DPAPI ciphertext or legacy
                    // plaintext) — the client must never see the ciphertext.
                    let token =
                        AppConfig::effective_github_token(self.github_token_encrypted.as_deref());
                    let username_clone = username.clone();
                    spawn_async(
                        handle,
                        "appwatch import stars",
                        move || async move {
                            let mut client = GitHubClient::new(token);
                            let starred = client
                                .get_starred_async(&username_clone)
                                .await
                                .map_err(|e| e.to_string())?;
                            Ok::<Vec<appwatch_infra::github_client::StarredRepo>, String>(starred)
                        },
                        move |s, outcome| {
                            s.is_busy = false;
                            match outcome {
                                Ok(starred) => {
                                    let mut imported = 0usize;
                                    for repo in starred {
                                        let parts: Vec<&str> = repo.full_name.split('/').collect();
                                        if parts.len() != 2 {
                                            continue;
                                        }
                                        let (owner, repo_name) = (parts[0], parts[1]);
                                        // Filter noise repos (docs/samples/awesome/etc.) —
                                        // RepositoryBlacklistFilter (C# parity: stars import).
                                        if appwatch_core::repository_blacklist_filter::is_blacklisted(
                                            Some(owner),
                                            repo_name,
                                            None,
                                        ) {
                                            continue;
                                        }
                                        let app_name = repo_name.to_string();
                                        if s.tracked_apps
                                            .iter()
                                            .any(|a| a.name.eq_ignore_ascii_case(&app_name))
                                        {
                                            continue;
                                        }
                                        let mut app = TrackedApp::new(
                                            app_name.clone(),
                                            owner.to_string(),
                                            repo_name.to_string(),
                                        );
                                        app.description = repo.description.clone();
                                        app.source_origin =
                                            appwatch_core::models::AppSourceOrigin::GitHubRelease;
                                        s.tracked_apps.push(app);
                                        imported += 1;
                                    }
                                    s.notify(s.ts(
                                        "status.stars_imported",
                                        &[("n", &imported.to_string()), ("username", &username)],
                                    ));
                                    let _ = s.save_config();
                                }
                                Err(e) => {
                                    s.notify(s.ts("status.stars_failed", &[("error", &e)]));
                                }
                            }
                        },
                    );
                }
                CommandResult::Ok
            }
            HostCommand::AppDetails { key } => {
                self.selected_app = Some(key.clone());
                self.active_tab = Tab::AppDetails;
                self.status_message = Some(self.ts("status.details_for", &[("app", key.as_str())]));
                CommandResult::Updated
            }
            HostCommand::SetViewModeCards => {
                self.view_mode_cards = true;
                CommandResult::Updated
            }
            HostCommand::SetViewModeCompact => {
                self.view_mode_cards = false;
                CommandResult::Updated
            }
            HostCommand::SetFilterAll => {
                self.tracked_filter = TrackedFilter::All;
                CommandResult::Updated
            }
            HostCommand::SetFilterUpdates => {
                self.tracked_filter = TrackedFilter::Updates;
                CommandResult::Updated
            }
            HostCommand::SetFilterErrors => {
                self.tracked_filter = TrackedFilter::Errors;
                CommandResult::Updated
            }
            HostCommand::SetFilterUpToDate => {
                self.tracked_filter = TrackedFilter::UpToDate;
                CommandResult::Updated
            }
            HostCommand::SetFilterDisabled => {
                self.tracked_filter = TrackedFilter::Disabled;
                CommandResult::Updated
            }
            HostCommand::SortByName => {
                self.tracked_sort = SortMode::Name;
                CommandResult::Updated
            }
            HostCommand::SortByCategory => {
                self.tracked_sort = SortMode::Category;
                CommandResult::Updated
            }
            HostCommand::SortBySource => {
                self.tracked_sort = SortMode::Source;
                CommandResult::Updated
            }
            HostCommand::SortByStatus => {
                self.tracked_sort = SortMode::Status;
                CommandResult::Updated
            }

            // Winget
            HostCommand::WingetScan => self.start_winget_scan(),
            HostCommand::WingetSelectAll => {
                for u in &mut self.winget_upgrades {
                    u.selected = true;
                }
                CommandResult::Updated
            }
            HostCommand::WingetDeselectAll => {
                for u in &mut self.winget_upgrades {
                    u.selected = false;
                }
                CommandResult::Updated
            }
            HostCommand::WingetUpdateSelected => {
                let ids: Vec<(String, String, String)> = self
                    .winget_upgrades
                    .iter()
                    .filter(|u| u.selected)
                    .map(|u| {
                        (
                            u.package_id.clone(),
                            u.name.clone(),
                            u.current_version.clone(),
                        )
                    })
                    .collect();
                self.start_winget_upgrades(ids)
            }
            HostCommand::WingetInstall { package_id } => {
                self.status_message = Some(self.ts(
                    "status.winget_installing",
                    &[("package", package_id.as_str())],
                ));
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    let services = Arc::clone(&self.services);
                    let pid = package_id.clone();
                    let _ = rune::task::spawn("appwatch winget install", move || {
                        let outcome = {
                            let svc = services.winget_service.lock().unwrap();
                            // Install-by-ID is reachable without a prior
                            // scan — gate on winget presence here too.
                            if !svc.is_available() {
                                Err(WINGET_UNAVAILABLE.to_string())
                            } else {
                                svc.install_async(&pid)
                                    .map(|_| ())
                                    .map_err(|e| e.to_string())
                            }
                        };
                        handle.update(move |s, _| {
                            s.is_busy = false;
                            match outcome {
                                Ok(()) => {
                                    s.notify(s.ts(
                                        "status.winget_installed",
                                        &[("package", &package_id)],
                                    ));
                                }
                                Err(e) if e == WINGET_UNAVAILABLE => {
                                    s.notify(s.t("status.winget_unavailable"));
                                }
                                Err(e) => {
                                    s.notify(s.ts(
                                        "status.winget_install_failed",
                                        &[("package", &package_id), ("error", &e)],
                                    ));
                                }
                            }
                        });
                    });
                }
                CommandResult::Ok
            }
            HostCommand::WingetUpgradeOne { package_id } => {
                // No display name available on this command path — the
                // --location retry is skipped for it (name is empty). The
                // pre-upgrade version rides along for the batch's
                // post-upgrade verification.
                let before = self
                    .winget_upgrades
                    .iter()
                    .find(|u| u.package_id == package_id)
                    .map(|u| u.current_version.clone())
                    .unwrap_or_default();
                self.start_winget_upgrades(vec![(package_id, String::new(), before)])
            }

            // Package tools
            HostCommand::PackageToolsInstall { tool, name } => {
                self.status_message = Some(if name.is_empty() {
                    self.ts("status.pkg_manager_installing", &[("tool", &tool)])
                } else {
                    self.ts("status.pkg_installing", &[("name", &name), ("tool", &tool)])
                });
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    let tool_c = tool.clone();
                    let name_c = name.clone();
                    // Pre-translate the worker's success messages (the worker
                    // thread has no AppState); the language is frozen for this
                    // single operation, which is fine here.
                    let msg_manager_installed = self
                        .t("status.pkg_installed_manager")
                        .replace("{tool}", &tool_c);
                    let msg_package_installed = self
                        .t("status.pkg_installed_package")
                        .replace("{name}", &name_c);
                    let unknown_tool_msg =
                        self.t("status.pkg_unknown_tool").replace("{tool}", &tool_c);
                    let _ = rune::task::spawn("appwatch package tool install", move || {
                        let result: Result<String, String> = if name_c.is_empty() {
                            // Install the package manager itself.
                            let script = match tool_c.as_str() {
                                "scoop" => "iwr -useb get.scoop.sh | iex",
                                "choco" => {
                                    "Set-ExecutionPolicy Bypass -Scope Process -Force; [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; iex ((New-Object System.Net.WebClient).DownloadString('https://community.chocolatey.org/install.ps1'))"
                                }
                                _ => {
                                    let msg = unknown_tool_msg.clone();
                                    handle.update(move |s, _| {
                                        s.is_busy = false;
                                        s.notify(msg);
                                    });
                                    return;
                                }
                            };
                            let mut ps = appwatch_core::process_utils::hidden_command("powershell");
                            ps.args([
                                "-NoProfile",
                                "-ExecutionPolicy",
                                "Bypass",
                                "-Command",
                                script,
                            ])
                            .output()
                            .map_err(|e| e.to_string())
                            .and_then(|o| {
                                if o.status.success() {
                                    Ok(msg_manager_installed)
                                } else {
                                    Err(String::from_utf8_lossy(&o.stderr).to_string())
                                }
                            })
                        } else {
                            let cmd = match tool_c.as_str() {
                                "scoop" => "powershell",
                                "choco" => "choco",
                                "winget" => "winget",
                                _ => tool_c.as_str(),
                            };
                            let mut c = appwatch_core::process_utils::hidden_command(cmd);
                            if tool_c == "scoop" {
                                c.args([
                                    "-NoProfile",
                                    "-Command",
                                    &format!("scoop install {name_c}"),
                                ]);
                            } else if tool_c == "winget" {
                                // --id --exact: a positional name is a fuzzy query
                                // that can abort with "Multiple installed packages
                                // found matching input criteria".
                                c.args([
                                    "install",
                                    "--id",
                                    &name_c,
                                    "--exact",
                                    "--silent",
                                    "--accept-source-agreements",
                                    "--accept-package-agreements",
                                    "--disable-interactivity",
                                ]);
                            } else {
                                c.args(["install", &name_c, "-y"]);
                            }
                            c.output().map_err(|e| e.to_string()).and_then(|o| {
                                if o.status.success() {
                                    Ok(msg_package_installed)
                                } else {
                                    Err(String::from_utf8_lossy(&o.stderr).to_string())
                                }
                            })
                        };
                        handle.update(move |s, _| {
                            s.is_busy = false;
                            s.notify(match result {
                                Ok(msg) => msg,
                                Err(e) => s.ts("status.pkg_failed", &[("error", &e)]),
                            });
                        });
                    });
                } else if name.is_empty() {
                    self.is_busy = false;
                    self.notify(self.ts("status.pkg_requires_ui", &[("tool", &tool)]));
                }
                CommandResult::Ok
            }
            HostCommand::PackageToolsUpdateSelected => {
                self.status_message = Some(self.t("status.pkg_updating_all"));
                self.is_busy = true;
                if let Some(handle) = self.app_handle.clone() {
                    let services = Arc::clone(&self.services);
                    let _ = rune::task::spawn("appwatch package tools update", move || {
                        let outcome: Result<(usize, usize), String> = (|| {
                            let svc = services.winget_service.lock().unwrap();
                            let pkgs = svc.get_upgrades_async().map_err(|e| e.to_string())?;
                            let mut ok = 0usize;
                            let mut not_applied = 0usize;
                            for p in pkgs {
                                let before = p.current_version.clone().unwrap_or_default();
                                if svc
                                    .upgrade_package_async(&p.package_id, Some(&p.name))
                                    .is_ok()
                                {
                                    // Same verification as the WinGet page:
                                    // exit code 0 alone does not prove the
                                    // registered version moved.
                                    match svc.installed_version(&p.package_id).ok().flatten() {
                                        Some(v) if v != before => ok += 1,
                                        Some(_) => not_applied += 1,
                                        // Unverifiable — trust winget.
                                        None => ok += 1,
                                    }
                                } else {
                                    not_applied += 1;
                                }
                            }
                            Ok((ok, not_applied))
                        })();
                        handle.update(move |s, _| {
                            s.is_busy = false;
                            s.notify(match outcome {
                                Ok((ok, 0)) => {
                                    s.ts("status.pkg_updated", &[("n", &ok.to_string())])
                                }
                                Ok((ok, not_applied)) => s.ts(
                                    "status.pkg_updated_with_noop",
                                    &[("ok", &ok.to_string()), ("noop", &not_applied.to_string())],
                                ),
                                Err(e) => s.ts("status.pkg_update_failed", &[("error", &e)]),
                            });
                        });
                    });
                }
                CommandResult::Ok
            }

            // History
            HostCommand::HistoryFilterAll => {
                self.history_filter = HistoryFilter::All;
                CommandResult::Updated
            }
            HostCommand::HistoryFilterErrors => {
                self.history_filter = HistoryFilter::Errors;
                CommandResult::Updated
            }
            HostCommand::HistoryFilterSuccess => {
                self.history_filter = HistoryFilter::Success;
                CommandResult::Updated
            }
            HostCommand::HistoryClear => {
                self.update_history.clear();
                if let Some(handle) = self.app_handle.clone() {
                    let path = self.paths.history_file.clone();
                    spawn_async(
                        handle,
                        "appwatch clear history",
                        move || async move {
                            let store = UpdateHistoryStore::new(path);
                            store.clear().await.map_err(|e| e.to_string())
                        },
                        |s, outcome| {
                            s.notify(match outcome {
                                Ok(()) => s.t("status.history_cleared"),
                                Err(e) => s.ts("status.history_clear_failed", &[("error", &e)]),
                            });
                        },
                    );
                }
                CommandResult::Updated
            }

            // Catalog
            HostCommand::CatalogInstall { name } => {
                let tracked = if let Some(entry) = self
                    .catalog_entries
                    .iter()
                    .find(|e| e.name.eq_ignore_ascii_case(&name))
                    .cloned()
                {
                    let (owner, repo) = if entry.repo_owner.is_empty() && entry.repo_name.is_empty()
                    {
                        entry
                            .package_id
                            .split_once('/')
                            .unwrap_or(("", entry.package_id.as_str()))
                    } else {
                        (entry.repo_owner.as_str(), entry.repo_name.as_str())
                    };
                    let mut app =
                        TrackedApp::new(entry.name.clone(), owner.to_string(), repo.to_string());
                    app.description = Some(entry.description.clone()).filter(|d| !d.is_empty());
                    app.current_version = entry.current_version.clone();
                    app.update_kind = update_kind_from_key(&entry.update_kind);
                    app.executable_name = entry.executable_name.clone();
                    app.process_name = entry.process_name.clone();
                    app.winget_package_id = entry.winget_package_id.clone();
                    app.ignore_prereleases = entry.ignore_prereleases;
                    app.category = category_from_key(&entry.category);
                    app.strategy = match app.update_kind {
                        UpdateKind::WingetPackage => UpdateStrategy::Winget,
                        UpdateKind::Installer => UpdateStrategy::Auto,
                        UpdateKind::PortableZip | UpdateKind::PortableExe => {
                            UpdateStrategy::PortableReplace
                        }
                        UpdateKind::External => UpdateStrategy::ExternalLauncher,
                        UpdateKind::FeedOrWeb => UpdateStrategy::Auto,
                    };
                    if owner.is_empty() && app.winget_package_id.is_none() {
                        app.winget_package_id = Some(entry.package_id.clone());
                    }
                    app
                } else {
                    let svc = self.services.catalog_service.lock().unwrap();
                    match svc.find(&name) {
                        Ok(e) => {
                            let mut app = TrackedApp::new(
                                e.name.clone(),
                                e.repo_owner.clone(),
                                e.repo_name.clone(),
                            );
                            app.description = e.description.clone();
                            app.strategy = e.strategy;
                            app.winget_package_id = e.winget_package_id.clone();
                            app.update_kind = e.update_kind;
                            app
                        }
                        Err(e) => {
                            return CommandResult::Error {
                                message: self.ts(
                                    "status.catalog_entry_not_found",
                                    &[("error", &e.to_string())],
                                ),
                            };
                        }
                    }
                };

                if let Some(existing) = self
                    .tracked_apps
                    .iter_mut()
                    .find(|a| a.name.eq_ignore_ascii_case(&tracked.name))
                {
                    *existing = tracked.clone();
                } else {
                    self.tracked_apps.push(tracked.clone());
                }
                let _ = self.save_config();
                self.start_apply(tracked, ApplyVerb::Install)
            }
            HostCommand::CatalogAddSource { name, url } => {
                let name = name.trim().to_string();
                let url = url.trim().to_string();
                if name.is_empty() || url.is_empty() {
                    return CommandResult::Error {
                        message: self.t("status.catalog_source_required"),
                    };
                }
                // Scheme gate at add time — a cleartext source can be MITM'd
                // into injecting fake app entries.
                if !appwatch_infra::github_client::is_safe_url(&url) {
                    return CommandResult::Error {
                        message: self.t("catalog.source_invalid_url"),
                    };
                }
                if self
                    .config
                    .catalog_sources
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(&name))
                {
                    return CommandResult::Error {
                        message: self.ts("status.catalog_source_exists", &[("name", &name)]),
                    };
                }
                self.config
                    .catalog_sources
                    .push(appwatch_core::models::CatalogSourceConfig {
                        name: name.clone(),
                        url: url.clone(),
                        enabled: true,
                    });
                {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    svc.add_remote_source(&name, &url, true);
                }
                self.new_source_name = TextEdit::default();
                self.new_source_url = TextEdit::default();
                self.notify(self.ts(
                    "status.catalog_source_added",
                    &[("name", &name), ("url", &url)],
                ));
                let _ = self.save_config();
                CommandResult::Updated
            }
            HostCommand::CatalogRemoveSource { name } => {
                let res = {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    let res = svc.remove_source(&name);
                    if res.is_ok() {
                        svc.clear_source_entries(&format!("remote:{name}"));
                    }
                    res
                };
                match res {
                    Ok(()) => {
                        self.config.catalog_sources.retain(|s| s.name != name);
                        self.reload_catalog();
                        let _ = self.save_config();
                        self.notify(self.ts("status.catalog_source_removed", &[("name", &name)]));
                        CommandResult::Updated
                    }
                    Err(e) => CommandResult::Error {
                        message: e.to_string(),
                    },
                }
            }
            HostCommand::CatalogToggleSource { name } => {
                let res = {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    let current = svc.sources().into_iter().find_map(|src| match src {
                        appwatch_infra::catalog::CatalogSource::Remote {
                            name: n, enabled, ..
                        } if n == &name => Some(*enabled),
                        _ => None,
                    });
                    match current {
                        Some(enabled) => svc.set_source_enabled(&name, !enabled),
                        None => Err(appwatch_infra::catalog::CatalogError::SourceNotFound {
                            source_name: name.clone(),
                        }),
                    }
                };
                match res {
                    Ok(()) => {
                        for s in &mut self.config.catalog_sources {
                            if s.name == name {
                                s.enabled = !s.enabled;
                            }
                        }
                        let _ = self.save_config();
                        self.notify(self.ts("status.catalog_source_toggled", &[("name", &name)]));
                        CommandResult::Updated
                    }
                    Err(e) => CommandResult::Error {
                        message: e.to_string(),
                    },
                }
            }
            HostCommand::CatalogRefreshSource { name } => {
                let remote =
                    {
                        let svc = self.services.catalog_service.lock().unwrap();
                        svc.sources().into_iter().find_map(|s| match s {
                            appwatch_infra::catalog::CatalogSource::Remote {
                                name: n, url, ..
                            } if n == &name => Some(url.clone()),
                            _ => None,
                        })
                    };
                let Some(url) = remote else {
                    return CommandResult::Error {
                        message: self.ts("status.catalog_entry_not_found", &[("error", &name)]),
                    };
                };
                self.status_message =
                    Some(self.ts("status.catalog_refreshing", &[("name", &name)]));
                if let Some(handle) = self.app_handle.clone() {
                    let name_c = name.clone();
                    let url_c = url.clone();
                    let spawned = std::thread::Builder::new()
                        .name("appwatch catalog refresh".to_string())
                        .spawn(move || {
                            let outcome = fetch_remote_catalog(&url_c)
                                .map(|body| parse_catalog_json(&body, "remote"));
                            handle.update(move |s, _| match outcome {
                                Ok(entries) => s.add_remote_catalog_entries(&name_c, entries),
                                Err(e) => {
                                    s.notify(s.ts(
                                        "status.catalog_refresh_failed",
                                        &[("name", &name_c), ("error", &e)],
                                    ));
                                }
                            });
                        });
                    if let Err(e) = spawned {
                        self.notify(self.ts(
                            "status.catalog_refresh_start_failed",
                            &[("error", &e.to_string())],
                        ));
                    }
                } else {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    svc.merge_from_config(&self.config);
                    let count = svc.list(None).len();
                    drop(svc);
                    self.reload_catalog();
                    self.notify(self.ts(
                        "status.catalog_refreshed",
                        &[("name", &name), ("count", &count.to_string())],
                    ));
                }
                CommandResult::Ok
            }
            HostCommand::CatalogClearMy => {
                let removed = {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    svc.clear_source_entries("user")
                };
                self.reload_catalog();
                self.notify(self.ts(
                    "status.catalog_user_cleared",
                    &[("removed", &removed.to_string())],
                ));
                CommandResult::Updated
            }
            // Settings
            HostCommand::SettingsSave {
                language,
                theme,
                auto_check_enabled,
                auto_apply_updates,
                check_interval_hours,
                install_root,
                github_token,
                show_onboarding,
                toast_notifications_enabled,
                sound_effects_enabled,
                auto_refresh_icons,
                autostart_enabled,
                strict_verification,
                vt_check_enabled,
                vt_api_key,
                self_update_install_on_quit,
            } => {
                if let Some(lang) = language {
                    self.language = match lang.as_str() {
                        "ru" => Language::Russian,
                        _ => Language::English,
                    };
                }
                if let Some(t) = theme {
                    self.theme = match t.as_str() {
                        "dark" => AppTheme::Dark,
                        "light" => AppTheme::Light,
                        _ => AppTheme::System,
                    };
                }
                if let Some(v) = auto_check_enabled {
                    self.auto_check_enabled = v;
                }
                if let Some(v) = auto_apply_updates {
                    self.auto_apply_updates = v;
                }
                if let Some(v) = check_interval_hours {
                    self.config.check_interval_hours = v;
                }
                if let Some(v) = install_root {
                    self.config.install_root = Some(v);
                }
                if let Some(v) = github_token
                    && !v.is_empty()
                {
                    match appwatch_core::models::AppConfig::encrypt_github_token(&v) {
                        Ok(enc) => self.github_token_encrypted = Some(enc),
                        Err(e) => {
                            return CommandResult::Error {
                                message: self
                                    .ts("status.pat_encrypt_failed", &[("error", &e.to_string())]),
                            };
                        }
                    }
                }
                if let Some(v) = show_onboarding {
                    self.show_onboarding = v;
                }
                if let Some(v) = toast_notifications_enabled {
                    self.config.toast_notifications_enabled = v;
                }
                if let Some(v) = sound_effects_enabled {
                    self.config.sound_effects_enabled = v;
                }
                if let Some(v) = auto_refresh_icons {
                    self.config.auto_refresh_icons = v;
                }
                if let Some(v) = autostart_enabled {
                    self.config.autostart_enabled = v;
                    #[cfg(windows)]
                    if let Some(autostart) = &self.services.autostart {
                        let svc = autostart.lock().unwrap();
                        if !svc.set_enabled(v) {
                            return CommandResult::Error {
                                message: self.t("status.autostart_failed"),
                            };
                        }
                        self.autostart_enabled = svc.is_enabled();
                    }
                    #[cfg(not(windows))]
                    {
                        self.autostart_enabled = v;
                    }
                }
                // Download hardening: strict verification reads from the
                // per-call config snapshot (effective immediately); the
                // VirusTotal client is attached at engine construction —
                // its hint says a restart is needed.
                if let Some(v) = strict_verification {
                    self.config.strict_verification = v;
                }
                if let Some(v) = vt_check_enabled {
                    self.config.vt_check_enabled = v;
                }
                if let Some(v) = vt_api_key {
                    let trimmed = v.trim();
                    if trimmed.is_empty() {
                        self.config.vt_api_key = String::new();
                    } else {
                        // S7: encrypt the key with DPAPI before it reaches the
                        // config (and disk), mirroring the GitHub PAT. A failure
                        // here must not silently store plaintext.
                        match appwatch_core::models::AppConfig::encrypt_github_token(trimmed) {
                            Ok(enc) => self.config.vt_api_key = enc,
                            Err(e) => {
                                return CommandResult::Error {
                                    message: self.ts(
                                        "status.vt_key_encrypt_failed",
                                        &[("error", &e.to_string())],
                                    ),
                                };
                            }
                        }
                    }
                    // Keep the masked input in sync with the DECRYPTED key.
                    self.vt_key_input =
                        TextEdit::new(appwatch_core::models::AppConfig::effective_vt_api_key(
                            &self.config.vt_api_key,
                        ));
                }
                if let Some(v) = self_update_install_on_quit {
                    self.config.self_update_install_on_quit = v;
                    #[cfg(windows)]
                    if let Some(u) = self.updater.as_mut() {
                        u.set_install_on_quit(v);
                    }
                }
                // Keep the tray menu's autostart check in sync with the registry.
                if let Some(shared) = &self.tray_shared {
                    shared.set(self.autostart_enabled, self.language);
                }
                if let Some(v) = auto_check_enabled {
                    // Keep the monitor's config mirror current so the next tick
                    // observes the new value without waiting for a full save.
                    if let Ok(mut cfg) = self.services.monitor_config.try_write() {
                        cfg.auto_check_enabled = v;
                    }
                }
                match self.save_config() {
                    Ok(()) => CommandResult::Updated,
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::SettingsSavePat => {
                let token = self.pat_input.text.trim().to_string();
                if token.is_empty() {
                    return CommandResult::Error {
                        message: self.t("status.pat_empty"),
                    };
                }
                match appwatch_core::models::AppConfig::encrypt_github_token(&token) {
                    Ok(enc) => {
                        self.github_token_encrypted = Some(enc);
                        self.pat_input = TextEdit::default();
                        match self.save_config() {
                            Ok(()) => {
                                self.notify(self.t("status.pat_saved"));
                                CommandResult::Updated
                            }
                            Err(e) => CommandResult::Error { message: e },
                        }
                    }
                    Err(e) => CommandResult::Error {
                        message: self.ts("status.pat_encrypt_failed", &[("error", &e.to_string())]),
                    },
                }
            }
            HostCommand::SettingsClearPat => {
                self.github_token_encrypted = None;
                self.pat_input = TextEdit::default();
                match self.save_config() {
                    Ok(()) => {
                        self.notify(self.t("status.pat_cleared"));
                        CommandResult::Updated
                    }
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::SettingsBrowsePortableDir => {
                #[cfg(windows)]
                let picked = DialogService::new()
                    .select_folder_dialog(&self.t("settings.install_folder_title"));
                #[cfg(not(windows))]
                let picked: Option<String> = None;
                match picked {
                    Some(dir) => {
                        self.config.install_root = Some(dir.clone());
                        self.notify(self.ts("status.install_folder_set", &[("dir", &dir)]));
                        let _ = self.save_config();
                        CommandResult::Updated
                    }
                    None => {
                        self.notify(self.t("status.folder_cancelled"));
                        CommandResult::Ok
                    }
                }
            }
            HostCommand::SettingsResetPortableDir => {
                self.config.install_root = None;
                let _ = self.save_config();
                CommandResult::Updated
            }
            HostCommand::SettingsExportApps => {
                let path = self.paths.data_root.join("apps_export.json");
                match serde_json::to_string_pretty(&self.tracked_apps)
                    .map_err(|e| e.to_string())
                    .and_then(|json| {
                        std::fs::create_dir_all(&self.paths.data_root)
                            .map_err(|e| e.to_string())?;
                        std::fs::write(&path, json).map_err(|e| e.to_string())
                    }) {
                    Ok(()) => {
                        self.notify(self.ts(
                            "status.export_complete",
                            &[
                                ("n", &self.tracked_apps.len().to_string()),
                                ("path", &path.display().to_string()),
                            ],
                        ));
                        CommandResult::Ok
                    }
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::SettingsImportApps => {
                let path = self.paths.data_root.join("apps_export.json");
                match std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|json| {
                        serde_json::from_str::<Vec<TrackedApp>>(&json).map_err(|e| e.to_string())
                    }) {
                    Ok(apps) => {
                        // Intake validation: an exported file is untrusted
                        // input — a malicious one must not smuggle app names
                        // or install directories into the destructive paths.
                        // The whole import is refused on the first offender
                        // (partial imports leave the user guessing).
                        for app in &apps {
                            if let Err(e) = validate_tracked_app_intake(app, &self.paths) {
                                return CommandResult::Error {
                                    message: format!("import rejected ({}): {e}", app.name),
                                };
                            }
                        }
                        let n = apps.len();
                        for app in apps {
                            if let Some(existing) = self
                                .tracked_apps
                                .iter_mut()
                                .find(|a| a.name.eq_ignore_ascii_case(&app.name))
                            {
                                *existing = app;
                            } else {
                                self.tracked_apps.push(app);
                            }
                        }
                        self.notify(self.ts("status.import_complete", &[("n", &n.to_string())]));
                        let _ = self.save_config();
                        CommandResult::Updated
                    }
                    Err(e) => CommandResult::Error {
                        message: self.ts("status.import_failed", &[("error", &e)]),
                    },
                }
            }
            HostCommand::SettingsExportFullBackup => {
                let backup = self.paths.data_root.join("backup.json");
                let payload = serde_json::json!({
                    "config": self.effective_config(),
                    "history": self.update_history.len(),
                });
                match serde_json::to_string_pretty(&payload)
                    .map_err(|e| e.to_string())
                    .and_then(|json| std::fs::write(&backup, json).map_err(|e| e.to_string()))
                {
                    Ok(()) => {
                        self.notify(self.ts(
                            "status.backup_saved",
                            &[("path", &backup.display().to_string())],
                        ));
                        CommandResult::Ok
                    }
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::SettingsRestoreFullBackup => {
                let backup = self.paths.data_root.join("backup.json");
                match std::fs::read_to_string(&backup)
                    .map_err(|e| e.to_string())
                    .and_then(|json| {
                        serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())
                    }) {
                    Ok(value) => {
                        if let Some(cfg) = value.get("config")
                            && let Ok(config) = serde_json::from_value::<AppConfig>(cfg.clone())
                        {
                            // Intake validation, same as import: the backup
                            // file is untrusted input.
                            for app in &config.tracked_apps {
                                if let Err(e) = validate_tracked_app_intake(app, &self.paths) {
                                    return CommandResult::Error {
                                        message: format!("restore rejected ({}): {e}", app.name),
                                    };
                                }
                            }
                            self.config = config.clone();
                            self.tracked_apps = config.tracked_apps.clone();
                            self.language = match config.language.as_str() {
                                "ru" => Language::Russian,
                                _ => Language::English,
                            };
                            self.localization.set_language(self.language);
                            self.theme = config.theme;
                            // The backdrop itself follows the restored flag at the
                            // next toggle or the next launch (this path has no `Tx`
                            // to hot-apply it with).
                            self.win11_style = config.win11_style;
                            self.auto_check_enabled = config.auto_check_enabled;
                            self.auto_apply_updates = config.auto_apply_updates;
                            self.notify(self.t("status.backup_restored"));
                            let _ = self.save_config();
                            CommandResult::Updated
                        } else {
                            CommandResult::Error {
                                message: self.t("status.backup_invalid"),
                            }
                        }
                    }
                    Err(e) => CommandResult::Error {
                        message: self.ts("status.restore_failed", &[("error", &e)]),
                    },
                }
            }
            HostCommand::SettingsCleanTempFiles => {
                let staging = self.paths.data_root.join("staging");
                let removed = remove_dir_contents(&staging);
                self.notify(self.ts("status.temp_cleaned", &[("removed", &removed.to_string())]));
                CommandResult::Ok
            }
            HostCommand::SettingsClearVersionCache => {
                // O4: the version cache can hold several full app versions and
                // the recursive delete is blocking IO — run it off the UI thread
                // and report the count back through the done callback. The
                // headless/test path (no app handle) falls back to synchronous.
                let versions_root = self.paths.versions_root.clone();
                if let Some(handle) = self.app_handle.clone() {
                    spawn_async(
                        handle,
                        "appwatch clear version cache",
                        move || async move {
                            // Runs on this task's dedicated background runtime,
                            // so the blocking delete never touches the UI thread.
                            let removed = remove_dir_contents(&versions_root);
                            Ok::<usize, String>(removed)
                        },
                        move |s: &mut AppState, outcome| {
                            let removed = outcome.unwrap_or(0);
                            s.notify(s.ts(
                                "status.version_cache_cleared",
                                &[("removed", &removed.to_string())],
                            ));
                        },
                    );
                } else {
                    let removed = remove_dir_contents(&versions_root);
                    self.notify(self.ts(
                        "status.version_cache_cleared",
                        &[("removed", &removed.to_string())],
                    ));
                }
                CommandResult::Ok
            }
            HostCommand::SettingsRefreshIconsNow => {
                #[cfg(windows)]
                if let Some(icons) = &self.services.icons {
                    icons.lock().unwrap().clear_cache();
                }
                self.notify(self.t("status.icons_refreshed"));
                CommandResult::Ok
            }
            HostCommand::SettingsTestSound => {
                #[cfg(windows)]
                let played = self
                    .services
                    .sound
                    .as_ref()
                    .map(|s| s.lock().unwrap().play_notification())
                    .unwrap_or(false);
                #[cfg(not(windows))]
                let played = false;
                self.notify(if played {
                    self.t("status.test_sound_played")
                } else {
                    self.t("status.sound_unavailable")
                });
                CommandResult::Ok
            }
            HostCommand::SelfUpdateCheck => {
                #[cfg(windows)]
                updater::dispatch_check(self);
                #[cfg(not(windows))]
                self.notify(self.t("status.self_update_unavailable"));
                CommandResult::Ok
            }
            HostCommand::SelfUpdateInstall => {
                #[cfg(windows)]
                updater::dispatch_install(self);
                CommandResult::Ok
            }
            HostCommand::SettingsOpenDataFolder => {
                let dir = self.paths.data_root.to_string_lossy().to_string();
                let opened = std::process::Command::new("explorer")
                    .arg(&dir)
                    .spawn()
                    .is_ok();
                self.notify(if opened {
                    self.ts("status.folder_opened", &[("dir", &dir)])
                } else {
                    self.ts("status.data_folder", &[("dir", &dir)])
                });
                CommandResult::Ok
            }
            HostCommand::SettingsCopySystemInfo => {
                let info = format!(
                    "AppWatch {} / {} / {}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH
                );
                let copied = copy_to_clipboard(&info);
                self.notify(if copied {
                    self.t("status.system_info_copied")
                } else {
                    self.t("status.copy_failed")
                });
                CommandResult::Ok
            }

            // Onboarding
            HostCommand::OnboardingComplete | HostCommand::OnboardingSkip => {
                self.show_onboarding = false;
                if self.active_tab == Tab::Onboarding {
                    self.active_tab = Tab::Apps;
                }
                match self.save_config() {
                    Ok(()) => CommandResult::Updated,
                    Err(e) => CommandResult::Error { message: e },
                }
            }

            // Language / theme
            HostCommand::SetLanguage { lang } => {
                self.language = lang;
                // Hot-switch: update the localization service so every view
                // re-renders in the new language without a restart.
                self.localization.set_language(lang);
                // The tray menu rebuilds its labels from the shared language.
                if let Some(shared) = &self.tray_shared {
                    shared.set(self.autostart_enabled, lang);
                }
                match self.save_config() {
                    Ok(()) => CommandResult::Updated,
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::SetTheme { theme } => {
                self.theme = theme;
                match self.save_config() {
                    Ok(()) => CommandResult::Updated,
                    Err(e) => CommandResult::Error { message: e },
                }
            }
            HostCommand::CatalogAddToCatalog {
                name,
                repo_owner,
                repo_name,
                description,
                category,
                source,
                update_kind,
                strategy,
                winget_package_id,
            } => {
                let mut svc = self.services.catalog_service.lock().unwrap();
                svc.add_entry(appwatch_infra::catalog::CatalogEntry {
                    name: name.clone(),
                    repo_owner,
                    repo_name,
                    description,
                    category,
                    source: source.clone(),
                    update_kind,
                    strategy,
                    winget_package_id,
                });
                drop(svc);
                self.reload_catalog();
                self.notify(self.ts(
                    "status.catalog_entry_added",
                    &[("name", &name), ("source", &source)],
                ));
                CommandResult::Updated
            }
            HostCommand::CatalogRemoveFromCatalog { entry_id } => {
                let result = {
                    let mut svc = self.services.catalog_service.lock().unwrap();
                    svc.remove_entry(&entry_id)
                };
                match result {
                    Ok(()) => {
                        self.reload_catalog();
                        self.notify(self.ts("status.catalog_entry_removed", &[("id", &entry_id)]));
                        CommandResult::Updated
                    }
                    Err(_) => CommandResult::Error {
                        message: self.ts("status.catalog_entry_not_found", &[("error", &entry_id)]),
                    },
                }
            }
            HostCommand::RefreshIcon { key } => {
                if self
                    .tracked_apps
                    .iter()
                    .any(|a| a.name.eq_ignore_ascii_case(&key))
                {
                    let lower = key.to_lowercase();
                    self.refresh_icons_for(|name| name.to_lowercase() == lower);
                    self.notify(self.ts("status.icon_refreshed", &[("app", key.as_str())]));
                    CommandResult::Ok
                } else {
                    CommandResult::Error {
                        message: self.ts("status.app_not_found", &[("app", key.as_str())]),
                    }
                }
            }
            HostCommand::TrayShow => {
                #[cfg(windows)]
                {
                    let live = self.tray_slot.lock().map(|g| g.is_some()).unwrap_or(false);
                    if !live
                        && let (Some(handle), Some(shared)) =
                            (self.app_handle.clone(), self.tray_shared.clone())
                    {
                        // Recreate the icon after a hide (or if startup failed).
                        tray::create_tray(handle, Arc::clone(&self.tray_slot), shared);
                    }
                }
                self.notify(self.t("status.tray_shown"));
                CommandResult::Ok
            }
            HostCommand::TrayHide => {
                #[cfg(windows)]
                {
                    // Take the icon out of the slot, then drop it *outside* the
                    // lock: dropping a tray removes the icon and joins its
                    // worker thread, which may be inside the MenuOpened handler
                    // waiting for this same lock.
                    let previous = self.tray_slot.lock().ok().and_then(|mut g| g.take());
                    drop(previous);
                }
                self.notify(self.t("status.tray_hidden"));
                CommandResult::Ok
            }
            HostCommand::NotificationShow { title, body } => {
                // The notification toast IS the user-facing feedback; the
                // confirmation stays a plain status write (no second toast).
                post_toast(&title, &body);
                self.status_message = Some(self.ts(
                    "status.notification_posted",
                    &[("title", &title), ("body", &body)],
                ));
                CommandResult::Ok
            }
        };

        if needs_save {
            let _ = self.save_config();
        }

        result
    }

    /// Save the open Add/Edit App dialog: validate fields, build or update the
    /// tracked app, persist config, and close the dialog (or show an error).
    pub fn save_app_dialog(&mut self) {
        let Some(d) = self.dialog.clone() else {
            return;
        };
        let name = d.name.text.trim().to_string();
        let mut owner = d.owner.text.trim().to_string();
        let mut repo = d.repo.text.trim().to_string();
        // Accept "owner/repo" or a full GitHub URL in the repo field.
        if owner.is_empty()
            && let Some((o, r)) = views::dialogs::parse_repo_reference(&repo)
        {
            owner = o;
            repo = r;
        }
        let description = d.description.text.trim().to_string();
        let executable = d.executable.text.trim().to_string();
        let install_dir = d.install_dir.text.trim().to_string();
        let winget = d.winget_id.text.trim().to_string();

        if name.is_empty() {
            let msg = self.t("dialog.error_name_required");
            if let Some(d) = self.dialog.as_mut() {
                d.error = Some(msg);
            }
            return;
        }
        let has_repo = !owner.is_empty() && !repo.is_empty();
        if !has_repo && winget.is_empty() {
            let msg = self.t("dialog.error_repo_required");
            if let Some(d) = self.dialog.as_mut() {
                d.error = Some(msg);
            }
            return;
        }
        let editing = d.editing_key.clone();
        if editing.is_none()
            && self
                .tracked_apps
                .iter()
                .any(|a| a.name.eq_ignore_ascii_case(&name))
        {
            let msg = self.t("dialog.error_duplicate").replace("{name}", &name);
            if let Some(d) = self.dialog.as_mut() {
                d.error = Some(msg);
            }
            return;
        }

        let strategy = match d.update_kind {
            UpdateKind::WingetPackage => UpdateStrategy::Winget,
            UpdateKind::External => UpdateStrategy::ExternalLauncher,
            UpdateKind::PortableZip | UpdateKind::PortableExe => UpdateStrategy::PortableReplace,
            UpdateKind::Installer | UpdateKind::FeedOrWeb => UpdateStrategy::Auto,
        };

        let mut app = if let Some(key) = &editing {
            self.tracked_apps
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(key))
                .cloned()
                .unwrap_or_else(|| TrackedApp::new(name.clone(), owner.clone(), repo.clone()))
        } else {
            TrackedApp::new(name.clone(), owner.clone(), repo.clone())
        };
        app.name = name.clone();
        app.repo_owner = owner;
        app.repo_name = repo;
        app.description = if description.is_empty() {
            None
        } else {
            Some(description)
        };
        app.executable_name = if executable.is_empty() {
            None
        } else {
            Some(executable)
        };
        app.install_directory = if install_dir.is_empty() {
            None
        } else {
            Some(install_dir)
        };
        app.winget_package_id = if winget.is_empty() {
            None
        } else {
            Some(winget)
        };
        app.category = d.category;
        app.update_kind = d.update_kind;
        app.strategy = strategy;

        let res = match editing {
            Some(key) => self.dispatch(HostCommand::EditTrackedApp {
                key,
                app: app.clone(),
            }),
            None => self.dispatch(HostCommand::AddTrackedApp { app: app.clone() }),
        };
        if let CommandResult::Error { message } = res {
            if let Some(d) = self.dialog.as_mut() {
                d.error = Some(message);
            }
            return;
        }
        if d.add_to_catalog {
            let _ = self.dispatch(HostCommand::CatalogAddToCatalog {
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
        self.notify(format!("{}: {}", self.t("app.saved"), app.name));
        self.close_dialog();
    }

    /// Submit the "Import from Stars" dialog using its username field.
    pub fn submit_import_stars_dialog(&mut self) {
        let Some(d) = self.dialog.clone() else {
            return;
        };
        let username = d.name.text.trim().to_string();
        if username.is_empty() {
            let msg = self.t("dialog.error_username_required");
            if let Some(d) = self.dialog.as_mut() {
                d.error = Some(msg);
            }
            return;
        }
        self.stars_username = TextEdit::new(username.clone());
        self.close_dialog();
        let _ = self.dispatch(HostCommand::ImportFromStars { username });
    }

    /// Determine whether a command should trigger a config save.
    fn command_needs_save(cmd: &HostCommand) -> bool {
        matches!(
            cmd,
            HostCommand::AddTrackedApp { .. }
                | HostCommand::EditTrackedApp { .. }
                | HostCommand::RemoveTrackedApp { .. }
                | HostCommand::TogglePinVersion { .. }
                | HostCommand::ToggleSkipVersion { .. }
                | HostCommand::ResetRules { .. }
                | HostCommand::SetViewModeCards
                | HostCommand::SetViewModeCompact
                | HostCommand::SetFilterAll
                | HostCommand::SortByName
                | HostCommand::SortByCategory
                | HostCommand::SortBySource
                | HostCommand::SortByStatus
                | HostCommand::CatalogAddSource { .. }
                | HostCommand::CatalogRemoveSource { .. }
                | HostCommand::CatalogToggleSource { .. }
                | HostCommand::CatalogClearMy
                | HostCommand::SettingsSave { .. }
                | HostCommand::OnboardingComplete
                | HostCommand::OnboardingSkip
                | HostCommand::SetLanguage { .. }
                | HostCommand::SetTheme { .. }
                | HostCommand::CatalogAddToCatalog { .. }
                | HostCommand::CatalogRemoveFromCatalog { .. }
                | HostCommand::RefreshIcon { .. }
                | HostCommand::TrayShow
                | HostCommand::TrayHide
                | HostCommand::NotificationShow { .. }
        )
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn consented_app(name: &str) -> TrackedApp {
        let mut app = TrackedApp::new(name.to_string(), "owner".to_string(), "repo".to_string());
        app.auto_apply_consent = true;
        app.launch_after_update = true;
        app
    }

    #[test]
    fn cycle_theme_walks_the_three_modes() {
        let mut s = AppState::new();
        s.theme = AppTheme::System;
        s.cycle_theme();
        assert_eq!(s.theme, AppTheme::Light);
        s.cycle_theme();
        assert_eq!(s.theme, AppTheme::Dark);
        s.cycle_theme();
        assert_eq!(s.theme, AppTheme::System);
    }

    #[test]
    fn auto_apply_fires_with_full_consent() {
        let mut s = AppState::new();
        // Status messages are localized (default config language is Russian);
        // pin English so the assertion below is stable.
        s.localization.set_language(Language::English);
        // The global flag lives on the live UI field (effective_config reads
        // it from there, not from s.config).
        s.auto_apply_updates = true;
        s.tracked_apps.push(consented_app("ConsentedApp"));

        s.auto_apply_if_consented("ConsentedApp");

        assert!(s.is_busy, "apply should be in flight");
        let msg = s.status_message.unwrap_or_default();
        assert!(msg.contains("Auto-applying ConsentedApp"), "status: {msg}");
        assert!(
            s.update_progress
                .lock()
                .unwrap()
                .contains_key("ConsentedApp")
        );
    }

    #[test]
    fn auto_apply_blocked_without_global_flag() {
        let mut s = AppState::new();
        s.auto_apply_updates = false;
        s.tracked_apps.push(consented_app("ConsentedApp"));

        s.auto_apply_if_consented("ConsentedApp");

        assert!(!s.is_busy);
        assert!(s.update_progress.lock().unwrap().is_empty());
    }

    #[test]
    fn auto_apply_blocked_without_app_consent() {
        let mut s = AppState::new();
        s.auto_apply_updates = true;
        let mut app = consented_app("NoConsent");
        app.auto_apply_consent = false;
        s.tracked_apps.push(app);

        s.auto_apply_if_consented("NoConsent");

        assert!(!s.is_busy);
    }

    #[test]
    fn auto_apply_blocked_without_launch_after_update() {
        let mut s = AppState::new();
        s.auto_apply_updates = true;
        let mut app = consented_app("NoLaunch");
        app.launch_after_update = false;
        s.tracked_apps.push(app);

        s.auto_apply_if_consented("NoLaunch");

        assert!(!s.is_busy);
    }

    #[test]
    fn auto_apply_unknown_app_is_noop() {
        let mut s = AppState::new();
        s.auto_apply_updates = true;
        s.auto_apply_if_consented("Ghost");
        assert!(!s.is_busy);
    }
}
