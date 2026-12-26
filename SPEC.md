# AppWatch-Rust Specification

## Overview

Full port of AppWatch from C#/.NET + WinUI 3 to Rust + Rune.

**Source repo:** https://github.com/skllfi2/AppWatch  
**Target framework:** Rune (https://github.com/anomalyco/rune)  
**Target language:** Rust 2024 edition  
**Primary platform:** Windows 10/11 (x64)

## Modules to Port

| Module | Source | Target | End State | Priority |
|--------|--------|--------|-----------|----------|
| Domain models | `AppWatch.Core/Domain/Models/` | `rust/appwatch-core/src/models.rs` | `replace` | P0 |
| UpdateDecisionEngine | `AppWatch.Core/Domain/UpdateDecisionEngine.cs` | `rust/appwatch-core/src/decision_engine.rs` | `replace` | P0 |
| UpdatePolicy | `AppWatch.Core/Domain/UpdatePolicy.cs` | `rust/appwatch-core/src/policy.rs` | `replace` | P0 |
| UpdateGate | `AppWatch.Core/Domain/UpdateGate.cs` | `rust/appwatch-core/src/gate.rs` | `replace` | P0 |
| InstallerTrustPolicy | `AppWatch.Core/Domain/InstallerTrustPolicy.cs` | `rust/appwatch-core/src/trust_policy.rs` | `replace` | P0 |
| VersionParser | `AppWatch.Core/Domain/VersionParser.cs` | `rust/appwatch-core/src/version_parser.rs` | `replace` | P0 |
| ChecksumParser | `AppWatch.Core/Domain/ChecksumParser.cs` | `rust/appwatch-core/src/checksum_parser.rs` | `replace` | P0 |
| MarkdownCleaner | `AppWatch.Core/Domain/MarkdownCleaner.cs` | `rust/appwatch-core/src/markdown_cleaner.rs` | `replace` | P0 |
| AssetContent | `AppWatch.Core/Domain/AssetContent.cs` | `rust/appwatch-core/src/asset_content.rs` | `replace` | P0 |
| ProfileManager | `AppWatch.Core/Domain/ProfileManager.cs` | `rust/appwatch-core/src/profile_manager.rs` | `replace` | P0 |
| FileStore | `AppWatch.Infrastructure/System/FileStore.cs` | `rust/appwatch-infra/src/file_store.rs` | `replace` | P1 |
| VersionStore | `AppWatch.Infrastructure/System/VersionStore.cs` | `rust/appwatch-infra/src/version_store.rs` | `replace` | P1 |
| GitHubApiClient | `AppWatch.Infrastructure/GitHub/GitHubApiClient.cs` | `rust/appwatch-infra/src/github_client.rs` | `replace` | P1 |
| WingetService | `AppWatch.Infrastructure/WingetService.cs` | `rust/appwatch-infra/src/winget.rs` | `bindings` | P1 |
| ProcessService | `AppWatch.Infrastructure/System/ProcessService.cs` | `rust/appwatch-platform/src/process.rs` | `replace` | P1 |
| InstallerTrustService | `AppWatch.Infrastructure/System/InstallerTrustService.cs` | `rust/appwatch-platform/src/trust.rs` | `replace` | P1 |
| ElevationService | `AppWatch.Infrastructure/System/ElevationService.cs` | `rust/appwatch-platform/src/elevation.rs` | `replace` | P1 |
| AutostartService | `AppWatch.Infrastructure/AutostartService.cs` | `rust/appwatch-platform/src/autostart.rs` | `replace` | P1 |
| AppLauncher | `AppWatch.Infrastructure/System/AppLauncher.cs` | `rust/appwatch-platform/src/launcher.rs` | `replace` | P1 |
| BackgroundMonitor | `AppWatch.Infrastructure/BackgroundMonitor.cs` | `rust/appwatch-infra/src/background_monitor.rs` | `replace` | P2 |
| SelfUpdateService | `AppWatch.Infrastructure/SelfUpdateService.cs` | `rust/appwatch-infra/src/self_update.rs` | `keep C#` | P2 |
| CatalogService | `AppWatch.App/Catalog/CatalogService.cs` | `rust/appwatch-infra/src/catalog.rs` | `replace` | P2 |
| MainViewModel | `AppWatch.App/ViewModels/MainViewModel.cs` | `rust/appwatch-ui/src/main_state.rs` | `replace` | P2 |
| SettingsViewModel | `AppWatch.App/ViewModels/SettingsViewModel.cs` | `rust/appwatch-ui/src/settings_state.rs` | `replace` | P2 |
| All 28 Views | `AppWatch.App/Views/*.xaml(.cs)` | `rust/appwatch-ui/src/views/*.rs` | `replace` | P2 |
| Localization | `AppWatch.App/Localization/*.json` | `rust/appwatch-ui/src/localization.rs` | `replace` | P2 |
| Theme/Styles | `AppWatch.App/Styles/`, `Themes/` | `rust/appwatch-ui/src/theme.rs` | `replace` | P2 |
| UI Lane A (JS plugins) | `AppWatch.App/Views/*.Dialog.xaml(.cs)` | `rust/appwatch-ui/plugins/` | `add` | P2 |

## Requirements

### R7: UI Lane A (JS PsychoScript plugins)
- Used for dialogs, settings pages, popovers, commands, shortcuts — **only** when native Rune element is not yet available
- Plugin contract via `contract.json` (additive in 1.x)
- Must be removed and replaced with native Rust when Rune adds equivalent element
- Zero Rust compile time; hot-reload in `rune dev` mode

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
|------|------------|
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
