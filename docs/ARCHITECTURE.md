# AppWatch Architecture

## Overview

AppWatch is a Windows application update manager ported from C#/.NET WinUI 3 to Rust + Rune. The architecture follows a clean separation into four crates:

```
appwatch-core    — Domain models and business logic (pure Rust)
appwatch-infra   — Infrastructure (file store, GitHub client, Winget, etc.)
appwatch-platform — Windows platform APIs (registry, tray, elevation, trust)
appwatch-ui      — Rune-based user interface
```

## Crate Responsibilities

### appwatch-core (Domain Layer)

Pure Rust, no UI or OS dependencies. Contains:

| Module | Responsibility |
|--------|---------------|
| `models` | TrackedApp, AppConfig, ReleaseInfo, UpdateStatus, UpdateStrategy, etc. |
| `decision_engine` | Update decision logic — evaluate releases against pinned/skipped/quarantine rules |
| `policy` | UpdatePolicy — consent gate for auto-applying updates |
| `gate` | UpdateGate — per-app update lock to prevent concurrent updates |
| `trust_policy` | InstallerTrustPolicy — Authenticode signature gating |
| `version_parser` | Semantic version parsing and comparison |
| `checksum_parser` | SHA-256 checksum parsing (GNU/BSD formats) |
| `markdown_cleaner` | Lightweight markdown → plain text for release notes |
| `asset_content` | Archive vs single-file classification |
| `profile_manager` | Export/import manifests with secret filtering |

### appwatch-infra (Infrastructure Layer)

| Module | Responsibility |
|--------|---------------|
| `file_store` | SHA-256 verify, zip extraction, path-traversal protection, atomic replace with rollback |
| `version_store` | Archive backup, list newest-first, rollback, prune keeps N |
| `github_client` | GitHub API releases, assets, ETag caching, retry/mirror downloads, rate-limit tracking |
| `winget` | Winget CLI wrapper, exit code mapping, package upgrades |
| `config_store` | Atomic JSON config (tmp + rename), corruption recovery, deduplication |
| `catalog` | Seed/user/remote catalog entries, source enable/disable/remove |
| `background_monitor` | Scheduled update checks, rate-limit aware, event broadcasting |
| `self_update` | AppWatch self-update via UpdateEngine |
| `update_engine` | Full update flow: check → download → verify SHA-256 → apply → rollback |

### appwatch-platform (Platform Layer)

Windows-specific APIs:

| Module | Responsibility |
|--------|---------------|
| `process` | Process enumeration, check, kill via ToolHelp32 API |
| `elevation` | is_elevated via OpenProcessToken/GetTokenInformation, run_elevated via ShellExecuteW "runas" |
| `autostart` | HKCU\Run registry read/write via Win32 Registry API |
| `launcher` | Process launch via std::process::Command (CreateProcessW) |
| `trust` | Authenticode verification via PowerShell Get-AuthenticodeSignature |
| `tray` | System tray icon via Shell_NotifyIconW with context menu |
| `notifications` | Balloon toast notifications via Shell_NotifyIconW NIF_INFO |

### appwatch-ui (Presentation Layer)

Rune-based UI with:

| Module | Responsibility |
|--------|---------------|
| `lib.rs` | AppState — all UI state (tracked apps, catalog, winget, settings, theme, language) |
| `views/main.rs` | Shell navigation sidebar (Apps / Catalog / Winget / Settings / About) |
| `views/tracked_apps.rs` | App cards with version status and update buttons |
| `views/catalog.rs` | Catalog browsing with install buttons |
| `views/winget.rs` | WinGet package upgrades with select/upgrade |
| `views/settings.rs` | Language, theme, auto-check, auto-apply, GitHub PAT toggles |
| `views/dialogs.rs` | Add/Edit, Batch Import, System Scanner, Self-Update, About dialogs |
| `views/app_details.rs` | Release notes, version history, rollback, pin/skip controls |
| `localization.rs` | en/ru string lookup with hot switching |
| `theme.rs` | System/Dark/Light theme management |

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