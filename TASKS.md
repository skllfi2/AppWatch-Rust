# AppWatch-Rust Tasks

Generated from PLAN.md using spec-kit task decomposition methodology.

Each task is atomic, testable, and maps to a spec-kit unit.

## Current status (2026-12-26)

Overall porting coverage vs original C# AppWatch: **~25–30%** (see `docs/DIFF_VS_CSHARP.md`).

- **Phase 1 (Core)**: T-001 through T-012 ported; Gate 1 passed for ported modules.
- **Phase 2 (Infra)**: T-013 through T-018 ported; Gate 2 partial — download+verify+apply integration not fully wired.
- **Phase 3 (Platform)**: T-019 through T-025 ported; Gate 3 partial — services implemented but tray/toast not wired to UI.
- **Phase 4 (UI)**: T-026 through T-035 ported; Gate 4 partial — headless render works for main views, but localization not fully connected, demo data in some views.
- **Phase 4.5 (UI Lane A)**: T-042 through T-047 scaffolded; plugins not loaded by Rune host.
- **Phase 5 (Integration/Distribution)**: T-036 through T-041 not started — end-to-end flow, packaging (win-zip only), CI/CD implemented, code signing not configured.

## Phase 1: Domain Core (Week 1-4)

### T-001: Port TrackedApp model
- **File:** `rust/appwatch-core/src/models.rs`
- **Source:** `AppWatch.Core/Domain/Models/TrackedApp.cs`
- **End state:** `replace`
- **Tests:** `TrackedApp::new()` sets safe defaults; `auto_apply_consent=false`, `allow_unsigned_installer=false`, `enabled=true`, `ignore_prereleases=true`
- **Depends on:** None

### T-002: Port AppConfig model
- **File:** `rust/appwatch-core/src/models.rs`
- **Source:** `AppWatch.Core/Domain/Models/AppConfig.cs`
- **End state:** `replace`
- **Tests:** `AppConfig::default()` has `schema_version=2`, `auto_apply_updates=false`, `release_quarantine_hours=2`
- **Depends on:** T-001

### T-003: Port ReleaseInfo, ReleaseAsset, enums
- **File:** `rust/appwatch-core/src/models.rs`
- **Source:** `AppWatch.Core/Domain/Models/ReleaseInfo.cs`, `UpdateKind.cs`, `UpdateStrategy.cs`, `UpdateStatus.cs`
- **End state:** `replace`
- **Tests:** Enum serialization roundtrip
- **Depends on:** None

### T-004: Port UpdateDecisionEngine
- **File:** `rust/appwatch-core/src/decision_engine.rs`
- **Source:** `AppWatch.Core/Domain/UpdateDecisionEngine.cs`
- **End state:** `replace`
- **Tests:** up-to-date, update available, pinned, disabled, no matching asset, quarantine
- **Depends on:** T-001, T-002, T-003

### T-005: Port UpdatePolicy
- **File:** `rust/appwatch-core/src/policy.rs`
- **Source:** `AppWatch.Core/Domain/UpdatePolicy.cs`
- **End state:** `replace`
- **Tests:** default off, per-app consent off, all flags on, null config/app throws
- **Depends on:** T-001

### T-006: Port UpdateGate
- **File:** `rust/appwatch-core/src/gate.rs`
- **Source:** `AppWatch.Core/Domain/UpdateGate.cs`
- **End state:** `replace`
- **Tests:** acquire/release, double-acquire returns None, case-insensitive app key
- **Depends on:** None

### T-007: Port InstallerTrustPolicy
- **File:** `rust/appwatch-core/src/trust_policy.rs`
- **Source:** `AppWatch.Core/Domain/InstallerTrustPolicy.cs`
- **End state:** `replace`
- **Tests:** all 9 trust level + consent combinations from C# tests
- **Depends on:** None

### T-008: Port VersionParser
- **File:** `rust/appwatch-core/src/version_parser.rs`
- **Source:** `AppWatch.Core/Domain/VersionParser.cs`
- **End state:** `replace`
- **Tests:** various version formats, `is_newer()` comparison
- **Depends on:** None

### T-009: Port ChecksumParser
- **File:** `rust/appwatch-core/src/checksum_parser.rs`
- **Source:** `AppWatch.Core/Domain/ChecksumParser.cs`
- **End state:** `replace`
- **Tests:** GNU, BSD, single hash formats; `find_checksum_in_release_body()`; `find_companion_checksum_asset()`
- **Depends on:** None

### T-010: Port MarkdownCleaner
- **File:** `rust/appwatch-core/src/markdown_cleaner.rs`
- **Source:** `AppWatch.Core/Domain/MarkdownCleaner.cs`
- **End state:** `replace`
- **Tests:** headers, links, images, HTML tags, HTML entities
- **Depends on:** None

### T-011: Port AssetContent
- **File:** `rust/appwatch-core/src/asset_content.rs`
- **Source:** `AppWatch.Core/Domain/AssetContent.cs`
- **End state:** `replace`
- **Tests:** zip/7z/tar.gz = archive; exe/msi = single file
- **Depends on:** None

### T-012: Port ProfileManager
- **File:** `rust/appwatch-core/src/profile_manager.rs`
- **Source:** `AppWatch.Core/Domain/ProfileManager.cs`
- **End state:** `replace`
- **Tests:** manifest export/import, dedupe, secrets excluded, path macro expansion
- **Depends on:** T-001

**Gate 1:** `rust-anything gate` for appwatch-core; `diff` vs C# N/N for all recorded cases

---

## Phase 2: Infrastructure (Week 5-8)

### T-013: Port FileStore
- **File:** `rust/appwatch-infra/src/file_store.rs`
- **Source:** `AppWatch.Infrastructure/System/FileStore.cs`
- **End state:** `replace`
- **Tests:** SHA-256 verification, zip extraction, path traversal protection (tag sanitization), safe_replace_file, replace_with_rollback, restore_backup
- **Depends on:** T-001

### T-014: Port VersionStore
- **File:** `rust/appwatch-infra/src/version_store.rs`
- **Source:** `AppWatch.Infrastructure/System/VersionStore.cs`
- **End state:** `replace`
- **Tests:** archive backup, list newest-first, rollback, prune keeps N
- **Depends on:** T-013

### T-015: Port GitHub API Client
- **File:** `rust/appwatch-infra/src/github_client.rs`
- **Source:** `AppWatch.Infrastructure/GitHub/GitHubApiClient.cs`
- **End state:** `replace`
- **Tests:** ETag cache hit/miss, rate limit tracking, retry on failure, mirror rotation
- **Depends on:** T-001

### T-016: Port WingetService
- **File:** `rust/appwatch-infra/src/winget.rs`
- **Source:** `AppWatch.Infrastructure/WingetService.cs`
- **End state:** `bindings` (if C# shim needed)
- **Tests:** `get_upgrades_async()`, `upgrade_package_async()` with progress, exit code handling
- **Depends on:** T-001

### T-017: Port JsonConfigStore
- **File:** `rust/appwatch-infra/src/config_store.rs`
- **Source:** `AppWatch.Infrastructure/Config/JsonConfigStore.cs`
- **End state:** `replace`
- **Tests:** atomic write, corrupted JSON backup + default, dedupe tracked apps
- **Depends on:** T-001

### T-018: Port CatalogService
- **File:** `rust/appwatch-infra/src/catalog.rs`
- **Source:** `AppWatch.App/Catalog/CatalogService.cs`
- **End state:** `replace`
- **Tests:** merge seed+user+remote, cache hit/miss, source enable/disable/remove
- **Depends on:** T-001, T-017

**Gate 2:** `rust-anything gate` for appwatch-infra; integration test: download + verify + apply cycle

---

## Phase 3: Platform (Week 9-12)

### T-019: Port ProcessService
- **File:** `rust/appwatch-platform/src/process.rs`
- **Source:** `AppWatch.Infrastructure/System/ProcessService.cs`
- **End state:** `replace`
- **Tests:** `is_running()` current process, `is_running()` non-existent, `kill()` with access-denied tolerance
- **Depends on:** None

### T-020: Port InstallerTrustService
- **File:** `rust/appwatch-platform/src/trust.rs`
- **Source:** `AppWatch.Infrastructure/System/InstallerTrustService.cs`
- **End state:** `replace`
- **Tests:** Authenticode verification via WinVerifyTrust, PowerShell fallback, certificate pinning
- **Depends on:** T-007

### T-021: Port ElevationService
- **File:** `rust/appwatch-platform/src/elevation.rs`
- **Source:** `AppWatch.Infrastructure/System/ElevationService.cs`
- **End state:** `replace`
- **Tests:** `is_elevated()`, `run_elevated()` via ShellExecuteW "runas"
- **Depends on:** None

### T-022: Port AutostartService
- **File:** `rust/appwatch-platform/src/autostart.rs`
- **Source:** `AppWatch.Infrastructure/AutostartService.cs`
- **End state:** `replace`
- **Tests:** HKCU\Run read/write, enable/disable
- **Depends on:** None

### T-023: Port AppLauncher
- **File:** `rust/appwatch-platform/src/launcher.rs`
- **Source:** `AppWatch.Infrastructure/System/AppLauncher.cs`
- **End state:** `replace`
- **Tests:** `launch()` starts executable
- **Depends on:** None

### T-024: Implement System Tray (Win32)
- **File:** `rust/appwatch-platform/src/tray.rs`
- **Source:** `AppWatch.App/Platform/TrayService.cs`
- **End state:** `replace` (new implementation)
- **Tests:** tray icon visible, context menu items (show, check updates, autostart toggle, exit)
- **Depends on:** T-021, T-022

### T-025: Implement Windows Toast Notifications
- **File:** `rust/appwatch-platform/src/notifications.rs`
- **Source:** `AppWatch.Infrastructure/BackgroundMonitor.cs` (IToastService)
- **End state:** `replace` (new implementation)
- **Tests:** toast shows summary count
- **Depends on:** None

**Gate 3:** Tray icon visible in system tray, context menu works, toast notifications display

---

## Phase 4: UI / Rune (Week 13-20)

### T-026: Rune app skeleton
- **File:** `rust/appwatch-ui/src/main.rs`, `lib.rs`
- **Source:** New (Rune `rune new`)
- **End state:** `replace`
- **Tests:** app starts, window creates, headless render produces PNG
- **Depends on:** None

### T-027: Theme system
- **File:** `rust/appwatch-ui/src/theme.rs`
- **Source:** `AppWatch.App/Styles/DesignSystem.xaml`, `Themes/Dark.xaml`, `Themes/Light.xaml`
- **End state:** `replace`
- **Tests:** dark/light/system theme switching, color constants
- **Depends on:** T-026

### T-028: Localization
- **File:** `rust/appwatch-ui/src/localization.rs`
- **Source:** `AppWatch.App/Localization/en.json`, `ru.json`
- **End state:** `replace`
- **Tests:** language switch without restart, string lookup
- **Depends on:** T-026

### T-029: MainView (navigation)
- **File:** `rust/appwatch-ui/src/views/main.rs`
- **Source:** `AppWatch.App/Views/MainWindow.xaml(.cs)`, `AppWatch.App/ViewModels/MainViewModel.cs`
- **End state:** `replace`
- **Tests:** navigation between tabs, footer status summary
- **Depends on:** T-026, T-027, T-028

### T-030: Tracked Apps Page
- **File:** `rust/appwatch-ui/src/views/tracked_apps.rs`
- **Source:** `AppWatch.App/Views/TrackedAppsPage.xaml(.cs)`, `AppWatch.App/ViewModels/TrackedAppItem.cs`
- **End state:** `replace`
- **Tests:** app cards, status dot, update button, filters, search
- **Depends on:** T-029

### T-031: Catalog Page
- **File:** `rust/appwatch-ui/src/views/catalog.rs`
- **Source:** `AppWatch.App/Views/CatalogPage.xaml(.cs)`, `AppWatch.App/ViewModels/CatalogItem.cs`
- **End state:** `replace`
- **Tests:** catalog entries, install button, categories filter
- **Depends on:** T-029

### T-032: Winget Page
- **File:** `rust/appwatch-ui/src/views/winget.rs`
- **Source:** `AppWatch.App/Views/WingetPage.xaml(.cs)`, `AppWatch.App/ViewModels/WingetItem.cs`
- **End state:** `replace`
- **Tests:** WinGet upgrades list, checkboxes, upgrade selected
- **Depends on:** T-029, T-016

### T-033: Settings Page
- **File:** `rust/appwatch-ui/src/views/settings.rs`
- **Source:** `AppWatch.App/Views/SettingsPage.xaml(.cs)`, `AppWatch.App/ViewModels/SettingsViewModel.cs`
- **End state:** `replace`
- **Tests:** language, theme, auto-check, GitHub PAT, version cache
- **Depends on:** T-029, T-017

### T-034: Dialogs (add/edit, batch import, system scanner, self-update, about)
- **File:** `rust/appwatch-ui/src/views/dialogs.rs`
- **Source:** `AppWatch.App/Views/*.Dialog.xaml(.cs)`
- **End state:** `replace`
- **Tests:** dialog open/close, form submission
- **Depends on:** T-029

### T-035: App Details Page
- **File:** `rust/appwatch-ui/src/views/app_details.rs`
- **Source:** `AppWatch.App/Views/AppDetailsDialog.xaml(.cs)`, `AppWatch.App/ViewModels/AppDetailsViewModel.cs`
- **End state:** `replace`
- **Tests:** release notes, version history, rollback, pin/skip
- **Depends on:** T-029

**Gate 4:** Rune headless render produces valid PNG for each view, all interactions functional

---

## Phase 5: Integration & Distribution (Week 21-24)

### T-036: End-to-end update flow
- **File:** `rust/appwatch-ui/src/main.rs` + integration tests
- **Source:** `AppWatch.Infrastructure/UpdateEngine.cs`
- **End state:** `replace`
- **Tests:** check → download → verify SHA-256 → apply (portable replace), rollback on health-check failure
- **Depends on:** All T-001 through T-035

### T-037: Background check cycle
- **File:** `rust/appwatch-infra/src/background_monitor.rs`
- **Source:** `AppWatch.Infrastructure/BackgroundMonitor.cs`
- **End state:** `replace`
- **Tests:** scheduled check, rate-limit aware, toast on updates found
- **Depends on:** T-015, T-025

### T-038: Packaging (rune bundle)
- **File:** `scripts/package.ps1`, `rune.toml`
- **Source:** New
- **End state:** `replace`
- **Tests:** `rune bundle` produces standalone Windows executable
- **Depends on:** T-036

### T-039: Code signing
- **File:** `scripts/sign.ps1`
- **Source:** New (Authenticode)
- **End state:** `replace`
- **Tests:** release binary signed
- **Depends on:** T-038

### T-040: CI/CD pipeline
- **File:** `.github/workflows/ci.yml`
- **Source:** `AppWatch/.github/workflows/ci.yml`
- **End state:** `replace`
- **Tests:** build → test → bundle → release in CI
- **Depends on:** T-038

### T-041: Documentation
- **File:** `docs/`
- **Source:** `AppWatch/DESIGN.md`, `ROADMAP_AND_POSITIONING.md`
- **End state:** `replace`
- **Tests:** N/A (documentation review)
- **Depends on:** All

---
## Phase 4.5: UI Lane A — JS PsychoScript Plugins

### T-042: Scaffold JS plugin infrastructure
- **File:** `rust/appwatch-ui/plugins/`, `rust/appwatch-ui/Cargo.toml`
- **Source:** OpenCode desktop `packages/desktop/plugins/` pattern
- **End state:** `add`
- **Tests:** `rune dev` loads plugins, `plugin.toml` valid, `contract.json` defined
- **Depends on:** T-026 (Rune app skeleton)

### T-043: Migrate Add/Edit App dialog to JS plugin
- **File:** `rust/appwatch-ui/plugins/add-edit-app/`
- **Source:** `AppWatch.App/Views/AddEditAppDialog.xaml(.cs)`
- **End state:** `add` (Lane A temporary bridge)
- **Tests:** dialog opens/closes, form submission adds TrackedApp to AppState
- **Annotation:** `// TEMPORARY: replace with native Rune element when available`
- **Depends on:** T-042, T-029

### T-044: Migrate Batch Import dialog to JS plugin
- **File:** `rust/appwatch-ui/plugins/batch-import/`
- **Source:** `AppWatch.App/Views/BatchImportDialog.xaml(.cs)`
- **End state:** `add` (Lane A temporary bridge)
- **Tests:** dialog opens, file selection, import manifest
- **Annotation:** `// TEMPORARY: replace with native Rune element when available`
- **Depends on:** T-042, T-029

### T-045: Migrate System Scanner dialog to JS plugin
- **File:** `rust/appwatch-ui/plugins/system-scanner/`
- **Source:** `AppWatch.App/Views/SystemScannerDialog.xaml(.cs)`
- **End state:** `add` (Lane A temporary bridge)
- **Tests:** dialog opens, scan start/stop, results displayed
- **Annotation:** `// TEMPORARY: replace with native Rune element when available`
- **Depends on:** T-042, T-029

### T-046: Migrate Settings sub-sections to JS plugins
- **File:** `rust/appwatch-ui/plugins/settings-auto-check/`, `plugins/settings-auto-apply/`, `plugins/settings-pat/`
- **Source:** `AppWatch.App/Views/SettingsPage.xaml(.cs)`
- **End state:** `add` (Lane A temporary bridge)
- **Tests:** toggle auto-check, toggle auto-apply, set PAT
- **Annotation:** `// TEMPORARY: replace with native Rune element when available`
- **Depends on:** T-042, T-033

### T-047: Define contract.json for reusable UI primitives
- **File:** `rust/appwatch-ui/plugins/contract.json`
- **Source:** OpenCode desktop `crates/opencode-plugin-spec/contract.json`
- **End state:** `add`
- **Tests:** contract validates, no engine-specific UI nodes added
- **Depends on:** T-042

### T-048: Convergence check — replace JS plugins with native Rune when available
- **File:** `rust/appwatch-ui/plugins/*`, `rust/appwatch-ui/src/views/*.rs`
- **Source:** Rune dev branch releases
- **End state:** `replace` (remove JS plugin, add native Rust)
- **Tests:** native Rune view renders identically to JS plugin, plugin removed
- **Trigger:** Automation detects Rune/OpenCode desktop update with native equivalent
- **Depends on:** T-043 through T-047

**Gate 4.5:** JS plugins load in `rune dev`, all dialogs functional, each has TEMPORARY annotation; convergence removes plugin when native Rune element available

**Final Gate:** All waves converged, app passes all quality gates
