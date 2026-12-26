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
| `asset_selector` | Asset selection by strategy | ⚠️ Partial |
| `app_paths` | Application filesystem directory management | ⚠️ Partial |
| `update_sources` | Update source registry | ⚠️ Partial |

Missing from original (not ported): `Preflight`, `UpdateHealthCheck`, `UpdateErrorHints`, `RepositoryBlacklistFilter`, `ShimService`, `StarsImportHeuristics`, `SystemAdoptionScanner`, `PathMacroResolver`, `BackgroundCheckOrder`, `CheckSchedule`, `CatalogMerger`, `CatalogSearch`, `ConsoleToolRunner`, `VersionArchive`, `VirusTotalClient`, `AssetSelection/*`, `WingetOutputParser`, `WingetUpgradeFilter`, `ETagReleaseCache`, `DownloadMirrors`, `ObservableCollectionExtensions`.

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
| `winget` | Winget CLI wrapper, exit code mapping, package upgrades | ⚠️ Simplified parser |
| `config_store` | Atomic JSON config (tmp + rename), corruption recovery, deduplication | ✅ Ported |
| `catalog` | Seed/user/remote catalog entries, source enable/disable/remove | ⚠️ Basic |
| `background_monitor` | Scheduled update checks, rate-limit aware, event broadcasting | ⚠️ Basic |
| `self_update` | AppWatch self-update via UpdateEngine | ❌ Stub |
| `update_engine` | Full update flow: check → download → verify SHA-256 → apply → rollback | ⚠️ Partial |

Missing from original: `ExternalUpdateSourceProvider`, `PackageToolUpdateSourceProvider`, `WingetUpdateSourceProvider`, `NativeMethods.g.cs`, `NativeSystemBridge`, `ArchitectureDetector`, `PackageToolScanner`, `SystemVersionResolver`, `GitHubStarsService`, `InstalledAppScanner`, `PackageToolScanner`, `CatalogMonitor`, `AppImportCoordinator`.

### appwatch-platform (Platform Layer)

Windows-specific APIs:

| Module | Responsibility | Status |
|--------|---------------|--------|
| `process` | Process enumeration, check, kill via ToolHelp32 API | ✅ Ported |
| `elevation` | is_elevated via OpenProcessToken/GetTokenInformation, run_elevated via ShellExecuteW "runas" | ✅ Ported |
| `autostart` | HKCU\Run registry read/write via Win32 Registry API | ✅ Ported |
| `launcher` | Process launch via std::process::Command (CreateProcessW) | ✅ Ported |
| `trust` | Authenticode verification via PowerShell Get-AuthenticodeSignature | ✅ Ported |
| `tray` | System tray icon via Shell_NotifyIconW with context menu | ⚠️ Not wired to UI |
| `notifications` | Balloon toast notifications via Shell_NotifyIconW NIF_INFO | ⚠️ Not wired to UI |
| `sound` | Sound service stub | ✅ Stub |
| `single_instance` | Named mutex for single instance | ✅ Ported |
| `icons` | Icon extractor stub | ✅ Stub |
| `theme` | Theme service stub | ✅ Stub |
| `shortcuts` | Shortcut service stub | ✅ Stub |
| `dialog_service` | Dialog service stub | ✅ Stub |
| `native_bridge` | Native system bridge stub | ✅ Stub |
| `system_scanner` | System scanner stub | ✅ Stub |

### appwatch-ui (Presentation Layer)

Rune-based UI with:

| Module | Responsibility | Status |
|--------|---------------|--------|
| `lib.rs` | AppState — all UI state, service wiring, host commands | ✅ Wired |
| `views/main.rs` | Shell navigation sidebar (Apps / Catalog / Winget / Settings / About) | ⚠️ 5 of 7 items |
| `views/tracked_apps.rs` | App cards with version status and update buttons | ⚠️ Partial |
| `views/catalog.rs` | Catalog browsing with install buttons | ✅ Ported |
| `views/winget.rs` | WinGet package upgrades with select/upgrade | ⚠️ Demo data |
| `views/updates.rs` | Updates summary with QuickCheck / Update All | ✅ Ported |
| `views/package_tools.rs` | Scoop / Choco / Global packages | ✅ Ported |
| `views/history.rs` | Update journal with filters | ✅ Ported |
| `views/about.rs` | Version, platform, paths, license, links | ✅ Ported |
| `views/settings.rs` | Language, theme, auto-check, auto-apply, GitHub PAT | ⚠️ ~15% |
| `views/app_details.rs` | Release notes, version history, rollback, pin/skip | ⚠️ Partial |
| `views/dialogs.rs` | Add/Edit, Batch Import, System Scanner, Self-Update, About dialogs | ⚠️ Partial |
| `views/onboarding.rs` | Onboarding dialog | ⚠️ Partial |
| `localization.rs` | en/ru string lookup with hot switching | ⚠️ Partial keys |
| `theme.rs` | System/Dark/Light theme management | ⚠️ Partial |

Missing views from original: `ImportFromStarsDialog`.

## Security Model

1. **No auto-updates without consent**: `auto_apply_consent` per app, `auto_apply_updates` globally
2. **SHA-256 verification**: All downloads verified against expected digest before installation
3. **Authenticode verification**: Installer signatures verified before launch (`InstallerTrustService`)
4. **DPAPI encryption**: GitHub PAT encrypted via Windows `CryptProtectData`/`CryptUnprotectData`
5. **Path traversal protection**: ZIP extraction validated against directory traversal
6. **Rollback on failure**: Previous version archived before update, restored on health-check failure
7. **Secret filtering**: Profile export excludes `github_token` by default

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
8. BackgroundMonitor emits MonitorEvent for UI notification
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
