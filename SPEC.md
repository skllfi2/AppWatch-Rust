# AppWatch-Rust Specification

## Overview

Full port of AppWatch from C#/.NET + WinUI 3 to Rust + Rune.

**Source repo:** https://github.com/skllfi2/AppWatch  
**Target framework:** Rune (https://github.com/anomalyco/rune)  
**Target language:** Rust 2024 edition  
**Primary platform:** Windows 10/11 (x64)

## Module porting status

Status key: `replace` = ported to Rust, `bindings` = thin wrapper around CLI/tool, `keep C#` = C# shim retained, `stub` = placeholder only, `missing` = not ported.

| Module | Source | Target | End State | Priority | Status |
|---|---|---|---|---|---|
| TrackedApp model | `AppWatch.Core/Domain/Models/TrackedApp.cs` | `rust/appwatch-core/src/models.rs` | `replace` | P0 | ✅ Ported |
| AppConfig model | `AppWatch.Core/Domain/Models/AppConfig.cs` | `rust/appwatch-core/src/models.rs` | `replace` | P0 | ✅ Ported |
| ReleaseInfo / ReleaseAsset | `AppWatch.Core/Domain/Models/ReleaseInfo.cs` | `rust/appwatch-core/src/models.rs` | `replace` | P0 | ✅ Ported |
| UpdateKind / UpdateStrategy / UpdateStatus | `AppWatch.Core/Domain/Models/*.cs` | `rust/appwatch-core/src/models.rs` | `replace` | P0 | ✅ Ported |
| UpdateDecisionEngine | `AppWatch.Core/Domain/UpdateDecisionEngine.cs` | `rust/appwatch-core/src/decision_engine.rs` | `replace` | P0 | ✅ Ported |
| UpdatePolicy | `AppWatch.Core/Domain/UpdatePolicy.cs` | `rust/appwatch-core/src/policy.rs` | `replace` | P0 | ✅ Ported |
| UpdateGate | `AppWatch.Core/Domain/UpdateGate.cs` | `rust/appwatch-core/src/gate.rs` | `replace` | P0 | ✅ Ported |
| InstallerTrustPolicy | `AppWatch.Core/Domain/InstallerTrustPolicy.cs` | `rust/appwatch-core/src/trust_policy.rs` | `replace` | P0 | ✅ Ported |
| VersionParser | `AppWatch.Core/Domain/VersionParser.cs` | `rust/appwatch-core/src/version_parser.rs` | `replace` | P0 | ✅ Ported |
| ChecksumParser | `AppWatch.Core/Domain/ChecksumParser.cs` | `rust/appwatch-core/src/checksum_parser.rs` | `replace` | P0 | ✅ Ported |
| MarkdownCleaner | `AppWatch.Core/Domain/MarkdownCleaner.cs` | `rust/appwatch-core/src/markdown_cleaner.rs` | `replace` | P0 | ✅ Ported |
| AssetContent | `AppWatch.Core/Domain/AssetContent.cs` | `rust/appwatch-core/src/asset_content.rs` | `replace` | P0 | ✅ Ported |
| ProfileManager | `AppWatch.Core/Domain/ProfileManager.cs` | `rust/appwatch-core/src/profile_manager.rs` | `replace` | P0 | ✅ Ported |
| VersionDetector | `AppWatch.Core/Domain/VersionDetection/VersionDetector.cs` | `rust/appwatch-core/src/version_detector.rs` | `replace` | P1 | ✅ Ported |
| AssetSelector | `AppWatch.Core/Domain/AssetSelection/AssetSelector.cs` | `rust/appwatch-core/src/asset_selector.rs` | `replace` | P1 | ⚠️ Partial |
| AppPaths | `AppWatch.Core/Domain/AppPaths.cs` | `rust/appwatch-core/src/app_paths.rs` | `replace` | P1 | ⚠️ Partial |
| UpdateSourceRegistry | `AppWatch.Core/Domain/UpdateSourceRegistry.cs` | `rust/appwatch-core/src/update_sources.rs` | `replace` | P1 | ⚠️ Partial |
| FileStore | `AppWatch.Infrastructure/System/FileStore.cs` | `rust/appwatch-infra/src/file_store.rs` | `replace` | P1 | ✅ Ported |
| VersionStore | `AppWatch.Infrastructure/System/VersionStore.cs` | `rust/appwatch-infra/src/version_store.rs` | `replace` | P1 | ✅ Ported |
| UpdateHistoryStore | `AppWatch.Infrastructure/UpdateHistoryStore.cs` | `rust/appwatch-infra/src/update_history_store.rs` | `replace` | P1 | ✅ Ported |
| UpdateJournalStore | `AppWatch.Infrastructure/UpdateJournalStore.cs` | `rust/appwatch-infra/src/update_journal_store.rs` | `replace` | P1 | ✅ Ported |
| GitHub API Client | `AppWatch.Infrastructure/GitHub/GitHubApiClient.cs` | `rust/appwatch-infra/src/github_client.rs` | `replace` | P1 | ✅ Ported |
| GitLab API Client | `AppWatch.Infrastructure/Git/GitLabApiClient.cs` | `rust/appwatch-infra/src/sources/gitlab.rs` | `replace` | P1 | ✅ Ported |
| GitVerse API Client | `AppWatch.Infrastructure/Git/GitVerseApiClient.cs` | `rust/appwatch-infra/src/sources/gitverse.rs` | `replace` | P1 | ✅ Ported |
| Feed client | `AppWatch.Core/Domain/FeedWebReleaseClient.cs` | `rust/appwatch-infra/src/sources/feed.rs` | `replace` | P1 | ✅ Ported |
| WingetService | `AppWatch.Infrastructure/WingetService.cs` | `rust/appwatch-infra/src/winget.rs` | `bindings` | P1 | ⚠️ Simplified parser |
| JsonConfigStore | `AppWatch.Infrastructure/Config/JsonConfigStore.cs` | `rust/appwatch-infra/src/config_store.rs` | `replace` | P1 | ✅ Ported |
| CatalogService | `AppWatch.App/Catalog/CatalogService.cs` | `rust/appwatch-infra/src/catalog.rs` | `replace` | P2 | ⚠️ Basic |
| BackgroundMonitor | `AppWatch.Infrastructure/BackgroundMonitor.cs` | `rust/appwatch-infra/src/background_monitor.rs` | `replace` | P2 | ⚠️ Basic |
| UpdateEngine | `AppWatch.Infrastructure/UpdateEngine.cs` | `rust/appwatch-infra/src/update_engine.rs` | `replace` | P2 | ⚠️ Partial |
| SelfUpdateService | `AppWatch.Infrastructure/SelfUpdateService.cs` | `rust/appwatch-infra/src/self_update.rs` | `stub` | P2 | ❌ Stub |
| ProcessService | `AppWatch.Infrastructure/System/ProcessService.cs` | `rust/appwatch-platform/src/process.rs` | `replace` | P1 | ✅ Ported |
| ElevationService | `AppWatch.Infrastructure/System/ElevationService.cs` | `rust/appwatch-platform/src/elevation.rs` | `replace` | P1 | ✅ Ported |
| AutostartService | `AppWatch.Infrastructure/AutostartService.cs` | `rust/appwatch-platform/src/autostart.rs` | `replace` | P1 | ✅ Ported |
| AppLauncher | `AppWatch.Infrastructure/System/AppLauncher.cs` | `rust/appwatch-platform/src/launcher.rs` | `replace` | P1 | ✅ Ported |
| InstallerTrustService | `AppWatch.Infrastructure/System/InstallerTrustService.cs` | `rust/appwatch-platform/src/trust.rs` | `replace` | P1 | ✅ Ported |
| TrayService | `AppWatch.App/Platform/TrayService.cs` | `rust/appwatch-platform/src/tray.rs` | `replace` | P2 | ⚠️ Not wired to UI |
| ToastService | `AppWatch.Infrastructure/BackgroundMonitor.cs` (IToastService) | `rust/appwatch-platform/src/notifications.rs` | `replace` | P2 | ⚠️ Not wired to UI |
| MainViewModel | `AppWatch.App/ViewModels/MainViewModel.cs` | `rust/appwatch-ui/src/main_state.rs` | `replace` | P2 | ⚠️ Partial |
| SettingsViewModel | `AppWatch.App/ViewModels/SettingsViewModel.cs` | `rust/appwatch-ui/src/settings_state.rs` | `replace` | P2 | ⚠️ Partial |
| MainWindow view | `AppWatch.App/Views/MainWindow.xaml(.cs)` | `rust/appwatch-ui/src/views/main.rs` | `replace` | P2 | ⚠️ |
| TrackedAppsPage view | `AppWatch.App/Views/TrackedAppsPage.xaml(.cs)` | `rust/appwatch-ui/src/views/tracked_apps.rs` | `replace` | P2 | ⚠️ |
| CatalogPage view | `AppWatch.App/Views/CatalogPage.xaml(.cs)` | `rust/appwatch-ui/src/views/catalog.rs` | `replace` | P2 | ✅ |
| WingetPage view | `AppWatch.App/Views/WingetPage.xaml(.cs)` | `rust/appwatch-ui/src/views/winget.rs` | `replace` | P2 | ⚠️ Demo data |
| UpdatesPage view | `AppWatch.App/Views/UpdatesPage.xaml(.cs)` | `rust/appwatch-ui/src/views/updates.rs` | `replace` | P2 | ✅ |
| PackageToolsPage view | `AppWatch.App/Views/PackageToolsPage.xaml(.cs)` | `rust/appwatch-ui/src/views/package_tools.rs` | `replace` | P2 | ✅ |
| HistoryPage view | `AppWatch.App/Views/HistoryPage.xaml(.cs)` | `rust/appwatch-ui/src/views/history.rs` | `replace` | P2 | ✅ |
| AboutPage view | `AppWatch.App/Views/AboutPage.xaml(.cs)` | `rust/appwatch-ui/src/views/about.rs` | `replace` | P2 | ✅ |
| SettingsPage view | `AppWatch.App/Views/SettingsPage.xaml(.cs)` | `rust/appwatch-ui/src/views/settings.rs` | `replace` | P2 | ⚠️ ~15% |
| AppDetailsDialog view | `AppWatch.App/Views/AppDetailsDialog.xaml(.cs)` | `rust/appwatch-ui/src/views/app_details.rs` | `replace` | P2 | ⚠️ |
| AddEditAppDialog view | `AppWatch.App/Views/AddEditAppDialog.xaml(.cs)` | `rust/appwatch-ui/src/views/dialogs.rs` | `replace` | P2 | ⚠️ |
| BatchImportDialog view | `AppWatch.App/Views/BatchImportDialog.xaml(.cs)` | `rust/appwatch-ui/src/views/dialogs.rs` | `replace` | P2 | ⚠️ |
| SystemScannerDialog view | `AppWatch.App/Views/SystemScannerDialog.cs` | `rust/appwatch-ui/src/views/dialogs.rs` | `replace` | P2 | ⚠️ |
| OnboardingDialog view | `AppWatch.App/Views/OnboardingDialog.xaml(.cs)` | `rust/appwatch-ui/src/views/onboarding.rs` | `replace` | P2 | ⚠️ |
| RollbackVersionDialog view | `AppWatch.App/Views/RollbackVersionDialog.xaml(.cs)` | `rust/appwatch-ui/src/views/dialogs.rs` | `replace` | P2 | ⚠️ |
| SelfUpdateDialog view | `AppWatch.App/Views/SelfUpdateDialog.xaml.cs` | `rust/appwatch-ui/src/views/dialogs.rs` | `replace` | P2 | ⚠️ |
| ImportFromStarsDialog view | `AppWatch.App/Views/ImportFromStarsDialog.xaml.cs` | — | `missing` | P2 | ❌ Not ported |
| Localization | `AppWatch.App/Localization/en.json`, `ru.json` | `rust/appwatch-ui/src/localization.rs` | `replace` | P2 | ⚠️ Partial keys |
| Theme/Styles | `AppWatch.App/Styles/`, `Themes/` | `rust/appwatch-ui/src/theme.rs` | `replace` | P2 | ⚠️ |
| UI Lane A (JS plugins) | `AppWatch.App/Views/*.Dialog.xaml(.cs)` | `rust/appwatch-ui/plugins/` | `add` | P2 | ✅ Converged → removed (native dialogs; see `docs/UI_LANE_A_PLUGINS_MIGRATION.md`) |

## Requirements

### R7: UI Lane A (JS PsychoScript plugins)
- Used for dialogs, settings pages, popovers, commands, shortcuts — **only** when native Rune element is not yet available
- Plugin contract via `contract.json` (additive in 1.x)
- Must be removed and replaced with native Rust when Rune adds equivalent element
- Zero Rust compile time; hot-reload in `rune dev` mode
- **Status (2026-12-27): converged.** `rune-plugin-spec` never existed in any Rune rev; native dialogs (`views/dialogs.rs`) were the actual implementation. Dormant plugin dirs removed (T-048); `contract.json` kept as the contract record.

### R1: Domain Logic Port
- All pure functions from `AppWatch.Core` ported to Rust with identical behavior
- `UpdateDecisionEngine.evaluate()` — same version comparison, asset selection, quarantine logic
- `UpdatePolicy.should_auto_apply()` — same consent gate (global + per-app + launch_after)
- `UpdateGate.try_acquire()` — same per-app mutex lock
- `InstallerTrustPolicy.can_run()` — same trust level gating

### R2: Security
- SHA-256 verification of all downloaded assets
- Authenticode verification via WinVerifyTrust (Windows) before launching installers
- Certificate pinning support
- GitHub PAT encrypted at rest using DPAPI

### R3: Rune UI
- MainWindow equivalent: Rune app window with navigation
- Catalog page: browse and install apps from catalog
- Tracked apps page: list tracked apps with update status
- Settings page: language, theme, auto-check, GitHub PAT, self-update
- Winget page: list and upgrade WinGet packages
- Dialogs: add/edit app, batch import, system scanner, self-update

### R4: Platform Integration
- Windows registry autostart (HKCU\Run)
- System tray icon with context menu
- Windows toast notifications
- Process kill/wait for file replacement
- Elevation (UAC) for installer launch
- Path sanitization (no path traversal via release tags)

### R5: Testing
- Unit tests for all domain modules (cargo test)
- Headless UI tests via Rune headless mode
- Integration tests for download + verify + apply cycle
- Behavior diff vs C# original using rust-anything `diff`

### R6: Build & Distribution
- `cargo build --release` produces standalone Windows executable
- Rune `rune bundle` for packaging
- Code signing support (Authenticode) for release builds

## Non-Goals (v1)

- iOS, Android, web targets (Rune supports them, but AppWatch is Windows-first)
- Full Velopack replacement (keep C# shim if Rune can't handle auto-update)
- MSIX packaging (unpackaged only, per original design)
- SQLite migration (keep JSON config for v1)

## Success Criteria

1. `cargo build --release` succeeds with zero warnings
2. `cargo test` passes all tests
3. `rust-anything gate` passes for each ported module
4. `diff` vs C# shows N/N matching behavior for recorded cases
5. Rune headless render produces valid PNG for each view
6. App can check for updates, download, verify SHA-256, and apply (portable replace)
7. App can show system tray icon and context menu
8. App can show Windows toast notification

## Risks

| Risk | Mitigation |
|---|---|
| Rune pre-release API instability | Pin specific dev rev; don't auto-update; monitor via automation |
| No system tray in Rune | Implement via `windows` crate Win32 API |
| No Windows toast in Rune | Implement via `windows` crate Win32 API |
| No Velopack equivalent | Keep C# shim for auto-update; document gap |
| UTF-16 vs UTF-8 string handling | Use `windows` crate strings; validate paths as ASCII |
| C# `Task<T>` async model | Map to Rust `tokio` or Rune's event loop |
| Missing native Rune UI element | Use Lane A JS plugin (Psychoscript) as temporary bridge; replace with native Rust when available |
| Plugin API drift vs Rune dev branch | Automation checks daily for Rune/OpenCode desktop updates; pin rev on convergence |

## Dependencies to Add

```toml
[dependencies]
# Rune UI
rune = { git = "https://github.com/anomalyco/rune", rev = "dev" }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "dev" }

# Windows API
windows = "0.59"

# HTTP
reqwest = { version = "0.12", features = ["json", "blocking"] }
tokio = { version = "1", features = ["full"] }

# Crypto
sha2 = "0.10"
hex = "0.4"

# Serialization
serde = { version = "1", features = ["derive"] }
serde_json = "1"

# Files
walkdir = "2"
flate2 = "1"
tempfile = "3"

# Testing
rstest = "0.19"
mockall = "0.12"
```

## Timeline (Estimated)

| Phase | Duration | Deliverable |
|-------|----------|-------------|
| Phase 1: Domain core | 3-4 weeks | appwatch-core fully ported + tested |
| Phase 2: Infrastructure | 3-4 weeks | appwatch-infra fully ported + tested |
| Phase 3: Platform | 3-4 weeks | appwatch-platform (tray, notifications, registry) |
| Phase 4: UI (Rune) | 6-8 weeks | appwatch-ui with all major views |
| Phase 5: Integration & polish | 2-4 weeks | Full app working, bundled |
| **Total** | **17-24 weeks** | **Production-ready Rust + Rune app** |
