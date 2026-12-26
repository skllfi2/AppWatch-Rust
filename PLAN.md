# AppWatch-Rust Implementation Plan

Based on SPEC.md and CONSTITUTION.md.

## Current status (2026-12-26)

Overall porting coverage vs original C# AppWatch: **~25–30%** (see `docs/DIFF_VS_CSHARP.md` for the full diff matrix).

- **Wave 1 (Core)**: ~45–50% of modules ported — models, decision engine, policy, gate, trust policy, version/checksum/markdown parsers, asset content, profile manager all ported and tested.
- **Wave 2 (Infra)**: ~35–40% ported — FileStore, VersionStore, history/journal stores, GitHub/GitLab/GitVerse/Feed clients, config store, catalog (basic), background monitor (basic), UpdateEngine (partial). SelfUpdateService is a stub.
- **Wave 3 (Platform)**: ~45% — all services implemented but most not wired to UI (tray, toast not connected).
- **Wave 4 (UI)**: ~15–20% — main navigation, tracked apps, catalog, updates, package tools, history, about views ported; settings, winget, dialogs partial; localization partially connected.
- **Wave 5 (Packaging/CI)**: win-zip x64 built; MSIX not built; code signing not configured; CI pipeline implemented.

## Wave 1: Domain Core (appwatch-core) — Weeks 1-4

### Wave 1.1: Data Models
- [ ] Port `TrackedApp` struct with all fields
- [ ] Port `AppConfig` with defaults
- [ ] Port `ReleaseInfo`, `ReleaseAsset`
- [ ] Port `UpdateStatus`, `UpdateKind`, `UpdateStrategy` enums
- [ ] Port `AppTheme`, `AppCategory`, `AppSourceOrigin`, `SystemArchitecture`
- [ ] Port `UpdateCheckResult`, `UpdateHistoryEntry`
- [ ] Unit tests: defaults are safe, serialization roundtrip

### Wave 1.2: UpdateDecisionEngine
- [ ] Port `evaluate()` — version comparison, asset selection, quarantine
- [ ] Port `determine_strategy()` — auto strategy selection
- [ ] Port `get_asset_priority()` — extension priority by strategy
- [ ] Unit tests: up-to-date, update available, pinned, disabled, no matching asset

### Wave 1.3: UpdatePolicy
- [ ] Port `should_auto_apply()` — consent gate
- [ ] Unit tests: default off, per-app consent off, all flags on, null checks

### Wave 1.4: UpdateGate
- [ ] Port `try_acquire()` / `release()` — per-app mutex lock
- [ ] Unit tests: acquire/release, double-acquire returns null

### Wave 1.5: InstallerTrustPolicy
- [ ] Port `can_run()` — trust level gating
- [ ] Port `refusal_reason()` — human-readable reasons
- [ ] Unit tests: all trust levels with/without consent

### Wave 1.6: VersionParser
- [ ] Port semantic version parsing
- [ ] Port `is_newer()` comparison
- [ ] Unit tests: various version formats

### Wave 1.7: ChecksumParser
- [ ] Port checksum file parsing (GNU, BSD, single hash)
- [ ] Port `find_checksum_in_release_body()`
- [ ] Port `find_companion_checksum_asset()`
- [ ] Unit tests: various checksum formats

### Wave 1.8: MarkdownCleaner
- [ ] Port markdown to text cleaning
- [ ] Unit tests: headers, links, images, HTML tags, entities

### Wave 1.9: AssetContent
- [ ] Port archive vs single-file classification
- [ ] Unit tests: zip, 7z, tar.gz, exe, msi

### Wave 1.10: ProfileManager
- [ ] Port manifest export/import
- [ ] Port path macro expansion/contraction
- [ ] Unit tests: dedupe, secrets excluded, path macros

**Wave 1 Gate:** `rust-anything gate` passes, `diff` vs C# N/N for all recorded cases

---

## Wave 2: Infrastructure (appwatch-infra) — Weeks 5-8

### Wave 2.1: FileStore
- [ ] Port `verify_digest_async()` — SHA-256 file verification
- [ ] Port `extract_to_staging()` — zip/single-file extraction with tag sanitization
- [ ] Port `safe_replace_file()` — atomic file replacement
- [ ] Port `replace_with_rollback()` — directory move with backup
- [ ] Port `restore_backup()`, `discard_backup()`
- [ ] Unit tests: path traversal protection, corrupted zip, cross-volume move

### Wave 2.2: VersionStore
- [ ] Port archive backup, list, rollback, prune
- [ ] Unit tests: newest-first order, prune keeps N

### Wave 2.3: GitHub API Client
- [ ] Port `get_releases_async()` with ETag caching
- [ ] Port `download_file_async()` with retry, resume, mirrors
- [ ] Port rate-limit tracking (X-RateLimit-Remaining, X-RateLimit-Reset)
- [ ] Port `try_find_repo_icon_url_async()`
- [ ] Unit tests: cache hit/miss, rate limit, retry on failure

### Wave 2.4: WingetService
- [ ] Port `get_upgrades_async()` — run winget, parse output
- [ ] Port `upgrade_package_async()` with progress streaming
- [ ] Port `search_async()`, `install_async()`, `uninstall_async()`
- [ ] Port exit code handling (catalog broken, already installed)
- [ ] Bindings to C# if winget parsing differs

### Wave 2.5: Config Store
- [ ] Port `JsonConfigStore` — atomic write (tmp + rename)
- [ ] Port corrupted JSON handling (backup + default)
- [ ] Port deduplication of tracked apps
- [ ] Unit tests: corrupted JSON, valid JSON, dedupe

### Wave 2.6: CatalogService
- [ ] Port catalog entry management (seed, user, remote)
- [ ] Port remote source download + cache
- [ ] Port source enable/disable/remove
- [ ] Unit tests: merge sources, cache hit/miss

**Wave 2 Gate:** `rust-anything gate` passes, integration tests for download+verify

---

## Wave 3: Platform (appwatch-platform) — Weeks 9-12

### Wave 3.1: ProcessService
- [ ] Port `is_running()` — `Process::get_processes_by_name`
- [ ] Port `kill()` — kill process tree with access-denied tolerance
- [ ] Unit tests: current process, non-existent process

### Wave 3.2: InstallerTrustService
- [ ] Port Authenticode verification via WinVerifyTrust
- [ ] Port fallback via PowerShell `Get-AuthenticodeSignature`
- [ ] Port certificate extraction and pinning
- [ ] Unit tests: signed vs unsigned vs invalid signature

### Wave 3.3: ElevationService
- [ ] Port `is_elevated()` — token elevation type check
- [ ] Port `run_elevated()` — ShellExecuteW "runas"

### Wave 3.4: AutostartService
- [ ] Port HKCU\Run registry read/write
- [ ] Unit tests: enable/disable autostart

### Wave 3.5: AppLauncher
- [ ] Port `launch()` — `Process::start`

### Wave 3.6: System Tray (Win32)
- [ ] Implement tray icon via `Shell_NotifyIconW`
- [ ] Context menu: show, check updates, autostart toggle, exit
- [ ] Balloon notifications

### Wave 3.7: Windows Toast Notifications
- [ ] Implement toast via Win32 API or `windows-toast` crate

**Wave 3 Gate:** Tray icon visible, context menu works, toast notifications show

---

## Wave 4: UI (appwatch-ui, Rune) — Weeks 13-20

### Wave 4.1: Rune App Skeleton
- [ ] `rune new` project structure
- [ ] Main app loop with state management
- [ ] Window creation with title and size

### Wave 4.2: Theme System
- [ ] Port DesignSystem colors (semantic, accent, card)
- [ ] Dark/Light/System theme switching
- [ ] Rune theme integration (`tok::theme()`)

### Wave 4.3: Localization
- [ ] Port en.json + ru.json strings
- [ ] Language switching without restart
- [ ] `Loc`-equivalent wrapper

### Wave 4.4: MainView (Navigation)
- [ ] NavigationView equivalent (Apps / Catalog / Winget / Settings / About)
- [ ] Footer with status summary
- [ ] Tab switching

### Wave 4.5: Tracked Apps Page
- [ ] App cards with name, icon, version, status
- [ ] Status dot (running/error/up-to-date)
- [ ] Update button per app
- [ ] Filters: all, updates, errors, up-to-date, disabled
- [ ] Search

### Wave 4.6: Catalog Page
- [ ] Catalog entries from seed + user + remote
- [ ] Install button per entry
- [ ] Categories filter

### Wave 4.7: Winget Page
- [ ] List WinGet upgrades with checkboxes
- [ ] Upgrade selected packages
- [ ] Progress per package

### Wave 4.8: Settings Page
- [ ] Language, theme, auto-check interval
- *GitHub PAT (encrypted)*
- *Auto-apply updates toggle*
- *Version cache count*
- *Self-update check (Velopack shim or Rust equivalent)*

### Wave 4.9: Dialogs
- [ ] Add/Edit App dialog
- [ ] Batch Import dialog
- [ ] System Scanner dialog
- [ ] Self-Update dialog
- [ ] About dialog

### Wave 4.10: App Details Page
- [ ] Release notes display
- [ ] Version history / rollback
- [ ] Pin/skip version controls

### Wave 4.5: UI Lane A — JS PsychoScript Plugins (temporary bridge)
- [ ] Scaffold `rust/appwatch-ui/plugins/` directory with `plugin.toml` per plugin
- [ ] Migrate Add/Edit App dialog to JS plugin (`plugins/add-edit-app/`)
- [ ] Migrate Batch Import dialog to JS plugin (`plugins/batch-import/`)
- [ ] Migrate System Scanner dialog to JS plugin (`plugins/system-scanner/`)
- [ ] Migrate Settings page sub-sections (auto-check, auto-apply, PAT) to JS plugins
- [ ] Define `contract.json` for reusable UI primitives (dialog, popover, settings page)
- [ ] Each JS plugin must have `// TEMPORARY: replace with native Rune element when available` annotation
- [ ] Tests: plugin loads, dialog opens/closes, form submission works
- **Dependency:** When Rune adds native equivalent → migrate plugin to native Rust → delete plugin

**Wave 4 Gate:** Rune headless render produces valid PNG for each view, all interactions functional

---

## Wave 5: Integration & Distribution — Weeks 21-24

### Wave 5.1: End-to-End Flow
- [ ] Check updates → download → verify SHA-256 → apply (portable replace)
- [ ] Rollback on health-check failure
- [ ] Background check cycle
- [ ] System tray + notifications integration

### Wave 5.2: Packaging
- [ ] `rune bundle` for Windows distribution
- [ ] Code signing (Authenticode) for release
- [ ] Installer creation (or portable zip)

### Wave 5.3: CI/CD
- [ ] GitHub Actions workflow: build → test → bundle → release
- [ ] `cargo test` in CI
- [ ] `rust-anything gate` in CI

### Wave 5.4: Documentation
- [ ] Migration guide from C# to Rust
- [ ] API documentation
- [ ] User guide

**Final Gate:** All waves converged, app passes all quality gates
