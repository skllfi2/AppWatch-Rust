# Migration Guide: C#/.NET WinUI 3 → Rust + Rune

This document describes the migration from the original C# AppWatch (WinUI 3) to the Rust port (Rune UI).

## Motivation

- **Security**: Rust's memory safety eliminates entire classes of vulnerabilities
- **Performance**: Native binary, no .NET runtime required
- **Distribution**: Single executable, no VC++ redistributables
- **Transparency**: Full source auditability

## Crate Mapping

| C# Project | Rust Crate | Notes |
|------------|-----------|-------|
| `AppWatch.Core` | `appwatch-core` | Domain models, decision engine, policies |
| `AppWatch.Infrastructure` | `appwatch-infra` | File store, GitHub client, Winget, config, update engine |
| `AppWatch.Platform` | `appwatch-platform` | Win32 API: registry, tray, elevation, trust, process |
| `AppWatch.App` | `appwatch-ui` | Rune UI: views, state, localization, theme |

## Module Mapping

### Core Domain

| C# Class | Rust Module | Status |
|----------|------------|--------|
| `TrackedApp` | `models::TrackedApp` | ✅ Full port |
| `AppConfig` | `models::AppConfig` | ✅ Full port |
| `ReleaseInfo` / `ReleaseAsset` | `models::{ReleaseInfo, ReleaseAsset}` | ✅ Full port |
| `UpdateStatus` | `models::UpdateStatus` | ✅ Full port |
| `UpdateStrategy` | `models::UpdateStrategy` | ✅ Full port |
| `UpdateDecisionEngine` | `decision_engine::evaluate()` | ✅ Full port |
| `UpdatePolicy` | `policy::should_auto_apply()` | ✅ Full port |
| `UpdateGate` | `gate::UpdateGate` | ✅ Full port |
| `InstallerTrustPolicy` | `trust_policy::InstallerTrustPolicy` | ✅ Full port |
| `VersionParser` | `version_parser::VersionParser` | ✅ Full port |
| `ChecksumParser` | `checksum_parser::ChecksumParser` | ✅ Full port |
| `MarkdownCleaner` | `markdown_cleaner::MarkdownCleaner` | ✅ Full port |
| `AssetContent` | `asset_content::AssetContent` | ✅ Full port |
| `ProfileManager` | `profile_manager::ProfileManager` | ✅ Full port |
| `VersionDetector` | `version_detector.rs` | ✅ Full port |
| `AssetSelector` | `asset_selector.rs` | ✅ Full port |
| `AppPaths` | `app_paths.rs` | ✅ Full port (portable mode + legacy migration) |
| `UpdateSourceRegistry` | `update_sources.rs` | ⚠️ Partial |

Ported since the initial scaffold: `Preflight`, `UpdateHealthCheck`, `UpdateErrorHints`, `RepositoryBlacklistFilter`, `ShimService`, `SystemAdoptionScanner`, `PathMacroResolver`, `BackgroundCheckOrder`, `CatalogMerger`, `CatalogSearch`, `ConsoleToolRunner`, `VersionArchive`, `VirusTotal` (parse + client), `WingetOutputParser`, `WingetUpgradeFilter`; ETag caching and download mirrors live inside `github_client`. Not ported as standalone modules: `StarsImportHeuristics`, `CheckSchedule`, `ObservableCollectionExtensions` (C# UI plumbing).

### Infrastructure

| C# Class | Rust Module | Status |
|----------|------------|--------|
| `FileStore` | `file_store::FileStore` | ✅ Full port |
| `VersionStore` | `version_store::VersionStore` | ✅ Full port |
| `UpdateHistoryStore` | `update_history_store::UpdateHistoryStore` | ✅ Full port |
| `UpdateJournalStore` | `update_journal_store::UpdateJournalStore` | ✅ Full port |
| `GitHubApiClient` | `github_client::GitHubClient` | ✅ Full port |
| `GitLabApiClient` | `sources::gitlab::GitLabClient` | ✅ Full port |
| `GitVerseApiClient` | `sources::gitverse::GitVerseClient` | ✅ Full port |
| `FeedWebReleaseClient` | `sources::feed::FeedClient` | ✅ Full port |
| `WingetService` | `winget::WingetService` | ✅ Full port (real HRESULT codes + retries) |
| `JsonConfigStore` | `config_store::JsonConfigStore` | ✅ Full port |
| `CatalogService` | `catalog::CatalogService` | ✅ Full port (CatalogMerger parity) |
| `BackgroundMonitor` | `background_monitor::BackgroundMonitor` | ✅ Full port (full C# cycle semantics) |
| `SelfUpdateService` | `self_update::SelfUpdateService` | ✅ Full port |
| `UpdateEngine` | `update_engine::UpdateEngine` | ✅ Full port (5 strategies + rollback) |

### Platform

| C# Class | Rust Module | Status |
|----------|------------|--------|
| `ProcessService` | `process::ProcessService` | ✅ Full port |
| `ElevationService` | `elevation::ElevationService` | ✅ Full port |
| `AutostartService` | `autostart::AutostartService` | ✅ Full port |
| `AppLauncher` | `launcher::AppLauncher` | ✅ Full port |
| `InstallerTrustService` | `trust::InstallerTrustService` | ✅ Full port |
| `TrayService` | `tray::TrayService` | ✅ Full port + wired (T-060) |
| `ToastService` | `notifications::NotificationsService` | ✅ Full port + wired (T-061, rune-notify) |
| `SoundService` | `sound::SoundService` | ✅ Full port (PlaySoundW) |
| `SingleInstance` | `single_instance::SingleInstance` | ✅ Full port |
| `IconExtractor` | `icons::IconExtractor` | ✅ Full port (ExtractIconExW + HICON cache) |
| `ThemeService` | `theme::ThemeService` | ✅ Full port (registry AppsUseLightTheme) |
| `ShortcutService` | `shortcuts::ShortcutService` | ✅ Full port (COM IShellLinkW) |
| `DialogService` | `dialog_service::DialogService` | ✅ Stub |
| `NativeSystemBridge` | `native_bridge::NativeBridge` | ✅ Stub |

### UI Views

| C# View | Rust Module | Status |
|---------|------------|--------|
| `MainWindow` / `MainViewModel` | `views::main_view` + `main_state.rs` | ✅ Full port (8 nav sections) |
| `TrackedAppsPage` | `views::tracked_apps` | ✅ Full port (search/filter/sort/cards+compact) |
| `CatalogPage` | `views::catalog` | ✅ Full port |
| `WingetPage` | `views::winget` | ✅ Full port (real scans) |
| `UpdatesPage` | `views::updates` | ✅ Full port |
| `PackageToolsPage` | `views::package_tools` | ✅ Full port |
| `HistoryPage` | `views::history` | ✅ Full port |
| `AboutPage` | `views::about` | ✅ Full port |
| `SettingsPage` | `views::settings` | ⚠️ ~15% of the original 18 settings |
| `AppDetailsDialog` | `views::app_details` | ✅ Full port (notes/history/rollback/pin-skip) |
| `AddEditDialog` | `views::dialogs` | ✅ Full port |
| `BatchImportDialog` | `views::dialogs` | ✅ Ported (file-dialog import flow) |
| `SystemScannerDialog` | `views::dialogs` | ✅ Ported (scan via host command, dispatch tested) |
| `OnboardingDialog` | `views::onboarding` | ✅ Full port (complete/skip tested) |
| `RollbackVersionDialog` | `views::dialogs` | ✅ Full port |
| `SelfUpdateDialog` | `views::dialogs` | ✅ Full port |
| `ImportFromStarsDialog` | `views::dialogs` + `ImportFromStars` host command | ✅ Ported (username-input flow) |

## Key Behavioral Changes

### 1. Authenticode Verification

**C#**: Used `WinVerifyTrust` directly via P/Invoke.

**Rust**: Uses native `WinVerifyTrust` via windows-rs (wintrust.dll, `trust.rs`) — the same API as C#, no PowerShell. Maps `TRUST_E_NOSIGNATURE` / success / broken-chain to trust levels.

### 2. GitHub Token Storage

**C#**: Stored in secure string / Windows Credential Manager.

**Rust**: Encrypted via native Windows DPAPI (`CryptProtectData`/`CryptUnprotectData` through windows-rs, no PowerShell), strict UTF-8 round-trip, output blobs freed via `LocalFree`, base64-encoded ciphertext stored in config.

### 3. UI Framework

**C#**: WinUI 3 (XAML-based, Win32 desktop).

**Rust**: Rune (immediate-mode, GPU-accelerated, cross-platform capable).

### 4. Self-Update

**C#**: Velopack-based auto-updater.

**Rust**: Stub delegating to C# shim. Full Rust implementation via `UpdateEngine` available but not wired as default self-updater.

### 5. Configuration Format

**C#**: JSON via `JsonConfigStore`.

**Rust**: Same JSON format via `config_store::JsonConfigStore` with atomic writes and corruption recovery.

### 6. Packaging

**C#**: MSIX / unpackaged.

**Rust**: Unpackaged ZIP distribution via `scripts/package.ps1`. MSIX not planned for v1.

### 7. Paths

**C#**: `AppPaths` centralizes `%LocalAppData%\AppWatchData\{Apps,Versions,logs}`, `%AppData%\AppWatch\config.json`, portable mode via `portable.flag`, legacy path migration.

**Rust**: `app_paths.rs` partially ported; portable mode and legacy migration not implemented.

## Breaking Changes

| Area | C# Behavior | Rust Behavior |
|------|------------|---------------|
| Auto-update | Velopack automatic | Disabled by default (C# shim) |
| Packaging | MSIX available | ZIP only (v1) |
| Trust API | Native WinVerifyTrust | PowerShell wrapper |
| Config location | `%APPDATA%\AppWatch` | Same (via config_store) |
| Portable mode | `portable.flag` supported | Not implemented |

## Compatibility

- **Config files**: JSON format is compatible — v1 Rust can read C# v2 config
- **Profiles**: Export/import manifests are compatible
- **Version store**: Archive directory format is compatible
- **Catalog**: Seed catalog entries are compatible

## Testing

| C# Test Project | Rust Equivalent | Count |
|-----------------|----------------|-------|
| `AppWatch.Core.Tests` | `appwatch-core` unit tests | 57 |
| `AppWatch.Integration.Tests` | `appwatch-core` integration tests | 3 |
| `AppWatch.Infrastructure.Tests` | `appwatch-infra` unit tests | 42 |
| `AppWatch.Platform.Tests` | `appwatch-platform` unit tests | 18 |
| `AppWatch.UITests` | N/A (Rune UI — manual testing) | 0 |

**Total: 120 tests, 0 failures** (original: ~505 test cases)

## Rollback Plan

If issues arise with the Rust port:

1. Keep C# build as fallback
2. Config JSON is format-compatible — v1 Rust can read C# v2 config
3. Version archives can be shared between C# and Rust
4. Profile manifests are interoperable

Run both side-by-side during migration period.
