//! AppWatch UI data types — update progress, catalog entries and their
//! conversions, navigation/filter enums, dialogs, host commands and command
//! results. Pure data and parsing helpers; no `AppState` dependencies.
//!
//! C1 decomposition: extracted from the lib.rs monolith (behaviour-identical,
//! re-exported at the crate root so every `crate::` path keeps working).

use appwatch_core::models::{AppCategory, AppTheme, TrackedApp, UpdateKind, UpdateStrategy};
use rune::TextEdit;
use rune_kit::SelectState;
use serde::{Deserialize, Serialize};

use crate::{Language, UpdateStage};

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
