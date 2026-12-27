# AppWatch-Rust Implementation Plan

Based on SPEC.md and CONSTITUTION.md.

Status markers: `[x]` done, `[~]` partial/in progress, `[ ]` not started.

## Current status (2026-12-26)

Overall porting coverage vs original C# AppWatch: **~25–30%** (see `docs/DIFF_VS_CSHARP.md` for the full diff matrix).

| Wave | Module | Coverage | Status |
|------|--------|----------|--------|
| Wave 1 | `appwatch-core` — domain models, decision engine, policy, gate, trust policy | ~45–50% | `[~]` Core ported, ~18 of ~35 modules missing |
| Wave 1 | `appwatch-core` — parsers, asset content, profile manager | ~45–50% | `[~]` |
| Wave 2 | `appwatch-infra` — file store, version store, GitHub client, config store, catalog | ~35–40% | `[~]` Basic implementations, UpdateEngine partial |
| Wave 3 | `appwatch-platform` — process, trust, elevation, autostart, launcher | ~45% | `[~]` Services implemented, not wired to UI |
| Wave 4 | `appwatch-ui` — Rune views (catalog, updates, package tools, history, about) | ~15–20% | `[~]` Settings, winget, dialogs partial |
| Wave 4.5 | UI Lane A — JS PsychoScript plugins + contract.json | — | `[~]` Scaffolded, not loaded by Rune host |
| Wave 5 | Packaging (win-zip x64) | ~40% | `[~]` MSIX not built, signing not configured |
| Wave 5 | CI/CD pipeline | — | `[x]` Implemented |

**Top P1 priorities** (see `docs/DIFF_VS_CSHARP.md` §11):
1. Connect UI to `AppConfig` / `JsonConfigStore` / `AppPaths` — replace demo data with real data
2. `UpdateEngine`: all 5 strategies, install/uninstall, process-aware restart, health check, journal/pending, rollback
3. Update sources (GitHub/GitLab/GitVerse/Feed/WinGet/PackageTools/External), `AssetSelector`, `VersionDetector`, `WingetOutputParser`

---

## Wave 1: Domain Core (appwatch-core) — Weeks 1-4

### Wave 1.1: Data Models
- [x] Port `TrackedApp` struct with all fields
- [x] Port `AppConfig` with defaults
- [x] Port `ReleaseInfo`, `ReleaseAsset`
- [x] Port `UpdateStatus`, `UpdateKind`, `UpdateStrategy` enums
- [x] Port `AppTheme`, `AppCategory`, `AppSourceOrigin`, `SystemArchitecture`
- [x] Port `UpdateCheckResult`, `UpdateHistoryEntry`
- [x] Unit tests: defaults are safe, serialization roundtrip

### Wave 1.2: UpdateDecisionEngine
- [x] Port `evaluate()` — version comparison, asset selection, quarantine
- [x] Port `determine_strategy()` — auto strategy selection
- [x] Port `get_asset_priority()` — extension priority by strategy
- [x] Unit tests: up-to-date, update available, pinned, disabled, no matching asset

### Wave 1.3: UpdatePolicy
- [x] Port `should_auto_apply()` — consent gate
- [x] Unit tests: default off, per-app consent off, all flags on, null checks

### Wave 1.4: UpdateGate
- [x] Port `try_acquire()` / `release()` — per-app mutex lock
- [x] Unit tests: acquire/release, double-acquire returns null

### Wave 1.5: InstallerTrustPolicy
- [x] Port `can_run()` — trust level gating
- [x] Port `refusal_reason()` — human-readable reasons
- [x] Unit tests: all trust levels with/without consent

### Wave 1.6: VersionParser
- [x] Port semantic version parsing
- [x] Port `is_newer()` comparison
- [x] Unit tests: various version formats

### Wave 1.7: ChecksumParser
- [x] Port checksum file parsing (GNU, BSD, single hash)
- [x] Port `find_checksum_in_release_body()`
- [x] Port `find_companion_checksum_asset()`
- [x] Unit tests: various checksum formats

### Wave 1.8: MarkdownCleaner
- [x] Port markdown to text cleaning
- [x] Unit tests: headers, links, images, HTML tags, entities

### Wave 1.9: AssetContent
- [x] Port archive vs single-file classification
- [x] Unit tests: zip, 7z, tar.gz, exe, msi

### Wave 1.10: ProfileManager
- [x] Port manifest export/import
- [x] Port path macro expansion/contraction
- [x] Unit tests: dedupe, secrets excluded, path macros

### Wave 1.11: Missing Core Modules (NEW — from diff analysis)
- [ ] Port `AppPaths` — complete: `%LocalAppData%\AppWatchData`, portable mode via `portable.flag`, legacy path migration
- [ ] Port `Preflight` — disk-space guard before update application
- [ ] Port `UpdateHealthCheck` — post-update health verification (process alive for observation window)
- [ ] Port `PathMacroResolver` — path macro expansion/contraction
- [ ] Port `VersionArchive` — newest-first ordering, prune targets selection
- [ ] Complete `AssetSelector` — asset architecture matching, platform filtering
- [ ] Complete `WingetOutputParser` — full WinGet output parsing (currently simplified split)

**Wave 1 Gate:** `rust-anything gate` passes, `diff` vs C# N/N for all recorded cases

---

## Wave 2: Infrastructure (appwatch-infra) — Weeks 5-8

### Wave 2.1: FileStore
- [x] Port `verify_digest_async()` — SHA-256 file verification
- [x] Port `extract_to_staging()` — zip/single-file extraction with tag sanitization
- [x] Port `safe_replace_file()` — atomic file replacement
- [x] Port `replace_with_rollback()` — directory move with backup
- [x] Port `restore_backup()`, `discard_backup()`
- [x] Unit tests: path traversal protection, corrupted zip, cross-volume move

### Wave 2.2: VersionStore
- [x] Port archive backup, list, rollback, prune
- [x] Unit tests: newest-first order, prune keeps N

### Wave 2.3: UpdateHistoryStore & UpdateJournalStore
- [x] Port `UpdateHistoryStore` — history in `history.json`, up to 500 entries
- [x] Port `UpdateJournalStore` — journal in `journal.json`, stages Downloading→Done

### Wave 2.4: GitHub API Client
- [x] Port `get_releases_async()` with ETag caching
- [x] Port `download_file_async()` with retry, resume, mirrors
- [x] Port rate-limit tracking (X-RateLimit-Remaining, X-RateLimit-Reset)
- [ ] Port `try_find_repo_icon_url_async()`
- [x] Unit tests: cache hit/miss, rate limit, retry on failure

### Wave 2.5: GitLab / GitVerse / Feed Clients
- [x] Port `GitLabApiClient` — GitLab releases API
- [x] Port `GitVerseApiClient` — GitVerse (Gitee) releases API
- [x] Port `FeedWebReleaseClient` — generic web/feed release client

### Wave 2.6: WingetService
- [~] Port `get_upgrades_async()` — run winget, parse output (simplified split parser)
- [~] Port `upgrade_package_async()` with progress streaming
- [ ] Port `search_async()`, `install_async()`, `uninstall_async()`
- [ ] Port exit code handling (catalog broken, already installed)
- [ ] Complete `WingetOutputParser` — full parsing, not split-by-space

### Wave 2.7: Config Store
- [x] Port `JsonConfigStore` — atomic write (tmp + rename)
- [x] Port corrupted JSON handling (backup + default)
- [x] Port deduplication of tracked apps
- [x] Unit tests: corrupted JSON, valid JSON, dedupe

### Wave 2.8: CatalogService
- [~] Port catalog entry management (seed, user, remote) — basic merge only
- [ ] Port remote source download + cache
- [ ] Port source enable/disable/remove
- [ ] Port 16 real seed catalog entries from original `catalog.json`
- [x] Unit tests: merge sources, cache hit/miss

### Wave 2.9: BackgroundMonitor
- [~] Port scheduled-check cycle (basic)
- [ ] Port check order (`BackgroundCheckOrder`) and schedule (`CheckSchedule`)
- [ ] Port catalog-aware checks
- [ ] Rate-limit aware scheduling

### Wave 2.10: UpdateEngine
- [~] Port all 5 strategies (PortableReplace, Winget, BuiltInUpdater, SilentInstaller, ExternalLauncher)
- [ ] Port `InstallAsync` / `UninstallAsync`
- [ ] Port process-aware stop/start for file replacement
- [ ] Port health check + rollback on failure
- [ ] Port journal (`UpdateJournalStore`) + history (`UpdateHistoryStore`) integration

### Wave 2.11: SelfUpdateService
- [ ] Port self-update via GitHub releases (Velopack replacement)
- [ ] Verify SHA-256 before applying self-update

**Wave 2 Gate:** `rust-anything gate` passes, integration test: download + verify + apply cycle

---

## Wave 3: Platform (appwatch-platform) — Weeks 9-12

### Wave 3.1: ProcessService
- [x] Port `is_running()` — ToolHelp32 API
- [x] Port `kill()` — kill process tree with access-denied tolerance
- [x] Unit tests: current process, non-existent process

### Wave 3.2: InstallerTrustService
- [x] Port Authenticode verification via WinVerifyTrust (direct, not PowerShell)
- [x] Port certificate extraction and pinning
- [x] Unit tests: signed vs unsigned vs invalid signature

### Wave 3.3: ElevationService
- [x] Port `is_elevated()` — token elevation type check
- [x] Port `run_elevated()` — ShellExecuteW "runas"

### Wave 3.4: AutostartService
- [x] Port HKCU\Run registry read/write
- [x] Unit tests: enable/disable autostart

### Wave 3.5: AppLauncher
- [x] Port `launch()` — `Command` / CreateProcessW

### Wave 3.6: System Tray (Win32)
- [~] Implement tray icon via `Shell_NotifyIconW`
- [ ] Context menu: show, check updates, autostart toggle, exit
- [ ] Balloon notifications
- [ ] **Wire tray to UI** (main app window show/hide, check updates trigger)

### Wave 3.7: Windows Toast Notifications
- [~] Implement toast via `Shell_NotifyIconW` NIF_INFO (not WinRT Toast)
- [ ] **Wire toast to UI** (BackgroundMonitor → toast on updates found)

### Wave 3.8: Remaining Platform Services
- [~] `SoundService` — stub, needs implementation
- [~] `IconExtractor` — stub, needs exe icon extraction
- [~] `ThemeService` — stub, needs system theme detection
- [~] `ShortcutService` — stub
- [~] `DialogService` — stub
- [~] `SingleInstance` — named mutex, implemented
- [~] `NativeSystemBridge` — stub
- [~] `SystemScanner` — stub

**Wave 3 Gate:** Tray icon visible, context menu works, toast notifications display, services wired to UI

---

## Wave 4: UI (appwatch-ui, Rune) — Weeks 13-20

### Wave 4.1: Rune App Skeleton
- [x] `rune new` project structure
- [x] Main app loop with state management
- [x] Window creation with title and size

### Wave 4.2: Theme System
- [~] Port DesignSystem colors (semantic, accent, card)
- [ ] Dark/Light/System theme switching
- [ ] Rune theme integration (`tok::theme()`)

### Wave 4.3: Localization
- [~] Port en.json + ru.json strings (partial keys, need full 516+516)
- [~] Language switching without restart
- [ ] `Loc`-equivalent wrapper connected to all views

### Wave 4.4: MainView (Navigation)
- [~] NavigationView: 5 of 7 items (missing Updates, Package Tools as top-level)
- [ ] Footer with status summary
- [ ] Tab switching

### Wave 4.5: Tracked Apps Page
- [~] App cards with name, icon, version, status
- [~] Status dot (running/error/up-to-date)
- [~] Update button per app
- [ ] Filters: all, updates, errors, up-to-date, disabled
- [ ] Search
- [ ] **Connect to real `AppConfig.tracked_apps`** (replace demo data)

### Wave 4.6: Catalog Page
- [x] Catalog entries from seed `catalog.json` (16 entries)
- [ ] Install button per entry (wired to UpdateEngine)
- [ ] Categories filter
- [ ] Search

### Wave 4.7: Winget Page
- [~] List WinGet upgrades (demo data)
- [ ] Upgrade selected packages (wired to WingetService)
- [ ] Progress per package

### Wave 4.8: Settings Page
- [~] Language, theme, auto-check interval (~15% of original 18 settings)
- [ ] GitHub PAT (encrypted via DPAPI)
- [ ] Auto-apply updates toggle
- [ ] Version cache count
- [ ] Self-update check

### Wave 4.9: Dialogs
- [~] Add/Edit App dialog
- [~] Batch Import dialog
- [~] System Scanner dialog
- [~] Self-Update dialog
- [~] About dialog
- [ ] ImportFromStarsDialog (not ported)
- [ ] RollbackVersionDialog

### Wave 4.10: App Details Page
- [x] Release notes display (`release_notes_card`: latest notes + view button)
- [x] Version history / rollback (rollback dialog + engine rollback, integration-tested)
- [x] Pin/skip version controls (`pin_skip_card`, toggle/reset rules, integration-tested)

### Wave 4.5: UI Lane A — JS PsychoScript Plugins (temporary bridge) — CONVERGED 2026-12-27
- [x] Scaffold `rust/appwatch-ui/plugins/` directory with `plugin.toml` per plugin
- [x] Add/Edit App dialog — superseded: native dialog (`views/dialogs.rs`), plugin removed
- [x] Batch Import dialog — superseded: native flow, plugin removed
- [x] System Scanner dialog — superseded: native flow, plugin removed
- [x] Settings page sub-sections — superseded: native settings, plugins removed
- [x] Define `contract.json` for reusable UI primitives (kept as the contract record)
- [x] TEMPORARY annotations — present in every plugin file (files now removed; in git history)
- [x] Tests — native views covered by integration suites (dialogs_masters, host_commands, all_gaps)
- **Dependency:** RESOLVED — `rune-plugin-spec` never existed in any Rune rev; native dialogs were the actual implementation; dormant plugins deleted (T-048, see `docs/UI_LANE_A_PLUGINS_MIGRATION.md`)

**Wave 4 Gate:** Rune headless render produces valid PNG for each view, all interactions functional, UI connected to real data

---

## Wave 5: Integration & Distribution — Weeks 21-24

### Wave 5.1: End-to-End Flow (P1)
- [ ] Check updates → download → verify SHA-256 → apply (portable replace)
- [ ] Rollback on health-check failure
- [ ] Background check cycle integrated with UI notifications
- [ ] System tray + notifications integration
- [ ] UI connected to `AppConfig` / `JsonConfigStore` / `AppPaths` — real data, no demo

### Wave 5.2: Packaging
- [ ] `rune bundle` for Windows distribution (win-zip x64 built)
- [ ] MSIX packaging (`makeappx` or rune bundle --format msix)
- [ ] Portable zip distribution

### Wave 5.3: Code Signing
- [ ] Authenticode sign with `signtool.exe` (requires PFX)
- [ ] Sign release binaries and installers

### Wave 5.4: CI/CD
- [x] GitHub Actions workflow: build → test → bundle
- [ ] GitHub Releases on `v*` tags
- [ ] `cargo test` in CI
- [ ] `rust-anything gate` in CI

### Wave 5.5: Security Hardening (P3)
- [ ] WinVerifyTrust / DPAPI directly (replace PowerShell wrappers)
- [ ] Release quarantine
- [ ] Repository blacklist
- [ ] Preflight checks (disk space)
- [ ] VirusTotal integration
- [ ] Portable mode (`portable.flag`)

### Wave 5.6: Testing & Documentation
- [ ] Tests to ~500+ cases (original: ~505)
- [ ] UI headless tests for all views
- [ ] README.ru
- [ ] CHANGELOG

**Final Gate:** All waves converged, app passes all quality gates, `cargo build --release` with zero warnings, `cargo test` passes all tests
