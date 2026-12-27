# AppWatch Architecture

## Overview

AppWatch is a Windows application update manager ported from C#/.NET WinUI 3 to Rust + Rune. The architecture follows a clean separation into four crates:

```
appwatch-core    — Domain models and business logic (pure Rust)
appwatch-infra   — Infrastructure (file store, GitHub client, Winget, etc.)
appwatch-platform — Windows platform APIs (registry, tray, elevation, trust)
appwatch-ui      — Rune-based user interface
```

Porting status is tracked per module (see `docs/DIFF_VS_CSHARP.md` for the full diff matrix).

## Crate Responsibilities

### appwatch-core (Domain Layer)

Pure Rust, no UI or OS dependencies. Contains:

| Module | Responsibility | Status |
|--------|---------------|--------|
| `models` | TrackedApp, AppConfig, ReleaseInfo, UpdateStatus, UpdateStrategy, etc. | ✅ ~90% |
| `decision_engine` | Update decision logic — evaluate releases against pinned/skipped/quarantine rules | ✅ Ported |
| `policy` | UpdatePolicy — consent gate for auto-applying updates | ✅ Ported |
| `gate` | UpdateGate — per-app update lock to prevent concurrent updates | ✅ Ported |
| `trust_policy` | InstallerTrustPolicy — Authenticode signature gating | ✅ Ported |
| `version_parser` | Semantic version parsing and comparison | ✅ Ported |
| `checksum_parser` | SHA-256 checksum parsing (GNU/BSD formats) | ✅ Ported |
| `markdown_cleaner` | Lightweight markdown → plain text for release notes | ✅ Ported |
| `asset_content` | Archive vs single-file classification | ✅ Ported |
| `profile_manager` | Export/import manifests with secret filtering | ✅ Ported |
| `version_detector` | Version detection heuristics | ✅ Ported |
| `asset_selector` | Asset selection by strategy + platform/arch filtering | ✅ Ported |
| `app_paths` | Application filesystem directories incl. portable mode + legacy migration | ✅ Ported |
| `update_sources` | Update source registry | ⚠️ Partial |

Ported since the initial scaffold: `Preflight`, `UpdateHealthCheck`, `UpdateErrorHints`, `RepositoryBlacklistFilter`, `ShimService`, `SystemAdoptionScanner`, `PathMacroResolver`, `BackgroundCheckOrder`, `CatalogMerger`, `CatalogSearch`, `ConsoleToolRunner`, `VersionArchive`, `VirusTotal` (report parsing + client), `WingetOutputParser`, `WingetUpgradeFilter`; ETag caching and download mirrors live inside `github_client`. Not ported as standalone modules: `StarsImportHeuristics`, `CheckSchedule`, `ObservableCollectionExtensions` (C# UI plumbing).

### appwatch-infra (Infrastructure Layer)

| Module | Responsibility | Status |
|--------|---------------|--------|
| `file_store` | SHA-256 verify, zip extraction, path-traversal protection, atomic replace with rollback | ✅ Ported |
| `version_store` | Archive backup, list newest-first, rollback, prune keeps N | ✅ Ported |
| `update_history_store` | Update history in `history.json`, up to 500 entries | ✅ Ported |
| `update_journal_store` | Journal of pending operations in `journal.json` | ✅ Ported |
| `github_client` | GitHub API releases, assets, ETag caching, retry/mirror downloads, rate-limit tracking | ✅ Ported |
| `sources/gitlab` | GitLab releases API client | ✅ Ported |
| `sources/gitverse` | GitVerse (Gitee) releases API client | ✅ Ported |
| `sources/feed` | Generic web/feed release client | ✅ Ported |
| `winget` | Winget CLI wrapper, real HRESULT exit codes, transient/location retries | ✅ Ported |
| `config_store` | Atomic JSON config (tmp + rename), corruption recovery, deduplication | ✅ Ported |
| `catalog` | Seed/user/remote catalog entries, CatalogMerger override semantics, source management | ✅ Ported |
| `background_monitor` | Scheduled checks, rate-limit headroom, record_outcome, summary events, schedule persistence | ✅ Ported |
| `self_update` | AppWatch self-update via UpdateEngine | ✅ Ported |
| `update_engine` | Full update flow: check → download → verify SHA-256 → apply → rollback; 5 strategies | ✅ Ported |

Ported since the scaffold: `SystemVersionResolver` (version_detector), `GitHubStarsService` (github_client stars API), `InstalledAppScanner` (platform `system_scanner`, Add/Remove Programs), `ArchitectureDetector` (UI `detect_arch`), `PackageToolScanner`/`ConsoleToolRunner`/`PackageToolUpdate` (core). Still missing/stub: `ExternalUpdateSourceProvider` + `PackageToolUpdateSourceProvider` + `WingetUpdateSourceProvider` (source registry partial), `CatalogMonitor`, `AppImportCoordinator`, `NativeSystemBridge` (stub), `NativeMethods.g.cs` (C# P/Invoke — N/A in Rust).

### appwatch-platform (Platform Layer)

Windows-specific APIs:

| Module | Responsibility | Status |
|--------|---------------|--------|
| `process` | Process enumeration, check, kill via ToolHelp32 API | ✅ Ported |
| `elevation` | is_elevated via OpenProcessToken/GetTokenInformation, run_elevated via ShellExecuteW "runas" | ✅ Ported |
| `autostart` | HKCU\Run registry read/write via Win32 Registry API | ✅ Ported |
| `launcher` | Process launch via std::process::Command (CreateProcessW) | ✅ Ported |
| `trust` | Authenticode verification via native WinVerifyTrust (wintrust.dll) | ✅ Ported |
| `tray` | System tray icon via Shell_NotifyIconW with context menu | ✅ Ported + wired |
| `notifications` | Toast notifications (rune-notify) | ✅ Ported + wired |
| `sound` | System sounds via PlaySoundW (winmm) | ✅ Ported |
| `single_instance` | Named mutex for single instance | ✅ Ported |
| `icons` | Icon extraction via ExtractIconExW with HICON cache | ✅ Ported |
| `theme` | System theme detection via registry (AppsUseLightTheme) | ✅ Ported |
| `shortcuts` | Shortcut creation via COM IShellLinkW + IPersistFile | ✅ Ported |
| `dialog_service` | Dialog service stub | ✅ Stub |
| `native_bridge` | Native system bridge stub | ✅ Stub |
| `system_scanner` | Installed-app discovery via Add/Remove Programs registry | ✅ Ported |

### appwatch-ui (Presentation Layer)

Rune-based UI with:

| Module | Responsibility | Status |
|--------|---------------|--------|
| `lib.rs` | AppState — all UI state, service wiring, host commands | ✅ Wired |
| `views/main.rs` | Shell navigation sidebar (8 sections: Apps / Updates / Catalog / WinGet / Settings / Package Tools / History / About) | ✅ Ported |
| `views/tracked_apps.rs` | App cards with version status, search, filters, sort, cards/compact modes | ✅ Ported |
| `views/catalog.rs` | Catalog browsing with install buttons | ✅ Ported |
| `views/winget.rs` | WinGet package upgrades with select/upgrade (real scans) | ✅ Ported |
| `views/updates.rs` | Updates summary with QuickCheck / Update All | ✅ Ported |
| `views/package_tools.rs` | Scoop / Choco / Global packages | ✅ Ported |
| `views/history.rs` | Update journal with filters | ✅ Ported |
| `views/about.rs` | Version, platform, paths, license, links | ✅ Ported |
| `views/settings.rs` | Language, theme, auto-check, auto-apply, GitHub PAT | ⚠️ ~15% |
| `views/app_details.rs` | Release notes, version history, rollback, pin/skip | ✅ Ported |
| `views/dialogs.rs` | Add/Edit, Confirm, Rollback, Self-Update dialogs + stars/batch-import flows | ✅ Ported |
| `views/onboarding.rs` | Onboarding dialog (complete/skip lifecycle tested) | ✅ Ported |
| `localization.rs` | en/ru string lookup with hot switching — 570 keys each, parity + coverage tests | ✅ Ported |
| `theme.rs` | System/Dark/Light theme management (rune-theme-opencode) | ✅ Ported |

Stars import is implemented as a host-command flow (`ImportFromStars` with username input in the stars dialog); a dedicated dialog view was not needed.

## Security Model

1. **No auto-updates without consent**: `auto_apply_consent` per app, `auto_apply_updates` globally
2. **SHA-256 verification**: All downloads verified against expected digest before installation
3. **Authenticode verification**: Installer signatures verified before launch (`InstallerTrustService`)
4. **DPAPI encryption**: GitHub PAT encrypted via Windows `CryptProtectData`/`CryptUnprotectData`
5. **Path traversal protection**: ZIP extraction validated against directory traversal
6. **Rollback on failure**: Previous version archived before update, restored on health-check failure
7. **Secret filtering**: Profile export excludes `github_token` by default
8. **Release quarantine**: Fresh releases held back for a configurable window before auto-apply
9. **Repository blacklist**: Noise/malicious repo patterns blocked at check time and stars import
10. **Preflight**: Disk-space guard before applying updates

## Update Flow

```
1. BackgroundMonitor triggers check cycle
   ↓
2. UpdateEngine.check_for_updates() → GitHubClient.get_releases_async()
   ↓
3. decision_engine::evaluate() → UpdateStatus (UpdateAvailable / UpToDate / Pinned / ...)
   ↓
4. If UpdateAvailable and should_auto_apply(config, app):
   ↓
5. download_and_verify() → download asset, verify SHA-256 digest
   ↓
6. apply_update() → archive current version → extract → replace → health check
   ↓
7. On health check failure: restore_backup() → rollback
   ↓
8. BackgroundMonitor emits CycleCompleted → UI shows one summary toast per cycle
   and persists the next-run schedule (background_check_next_run_utc)
```

## Data Flow

```
AppConfig (JSON, atomic write)
    ↕
ConfigStore ←→ FileStore ←→ VersionStore (archived backups)
    ↕
GitHubClient (ETag cache, rate-limit)
    ↕
UpdateEngine → decision_engine → UpdateCheckResult
    ↕
UI (AppState) → Rune views → rendered frame
```

## Build & Distribution

| Tool | Purpose |
|------|---------|
| `scripts/package.ps1` | Build release binary, create rune bundle (MSIX + ZIP) |
| `scripts/sign.ps1` | Authenticode sign with signtool.exe |
| `.github/workflows/ci.yml` | CI: check, test, clippy, fmt, package, release |
| `rune bundle` | Built-in cross-platform packaging — Windows `.msix`, `.win-zip`, `.win-setup`; macOS `.app`, `.dmg`; Linux `.deb`, `.AppImage` |

### Windows Installer (MSIX)

AppWatch uses [`rune bundle --format msix`](https://github.com/anomalyco/rune) to produce a signed, installable MSIX package on Windows. This replaces the legacy unpackaged ZIP distribution and provides:

- Proper Windows Start menu shortcuts
- Code signing via `signtool.exe` (Authenticode)
- SHA-256 / BLAKE3 receipts in `<stem>.bundle.json`
- Support for `--publisher`, `--icon`, `--shortcut-basename` metadata

To build locally:
```powershell
# Install rune-cli
cargo install --git https://github.com/anomalyco/rune --branch dev rune-cli

# Build release binary
cargo build --release -p appwatch-ui

# Package as MSIX + portable ZIP
.\scripts\package.ps1 -BundleFormat "msix,win-zip"
```

## Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| `chrono` | 0.4 | Date/time handling |
| `thiserror` | 2.0 | Error types |
| `reqwest` | 0.13 | HTTP client |
| `walkdir` | 3 | Directory walking |
| `sha2` | 0.11 | SHA-256 hashing |
| `zip` | 9 | ZIP archive handling |
| `mockall` | 0.15 | Mocking for tests |
| `rstest` | 0.29 | Test fixtures |
| `async-trait` | 0.1 | Async traits |
| `windows` | 0.101 | Win32 API bindings |
| `rune` | git dev | Rune UI framework |
| `rune-kit` | git dev | Rune UI kit |
