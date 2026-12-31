# AppWatch v0.3.0

Self-update for AppWatch itself (OpenCode Desktop pattern) plus installer polish
and the `latest.json` release manifest published as a GitHub Release asset.

## New

- **AppWatch self-update** — one button → download with progress bar →
  "Restart and install" → the app quits, the `--apply-update` supervisor swaps
  the install root, and AppWatch relaunches running the new version. Silent
  auto-check on startup (~45 s initial delay, then every 6 h) with a quiet
  toast/badge "Доступно обновление: x.y.z" and [Download] / [Later] buttons.
  Manual check from Settings → Self-Update or the tray menu.

- **Install-on-quit** — a verified staged update installs automatically when
  AppWatch quits (enabled by default in Settings → Self-Update).

- **CI publishes `latest.json`** — `scripts/make-manifest.ps1` generates a
  `schema: 1` manifest (bare `windows-x86_64` exe + `windows-x64-setup`
  installer with SHA-256 + size, `sequence` from `GITHUB_RUN_NUMBER`) and the
  release job uploads it as a GitHub Release asset. Zero-rate-limit CDN feed
  (`releases/latest/download/latest.json`) with debug-only
  `APPWATCH_UPDATE_FEED` override.

- **Localized installer UI** — `win-setup` progress/uninstall window strings
  (ru/en) read from the persisted config language before GUI loads.

- **`--purge` data cleanup** — `--uninstall --purge` now removes AppWatch user
  data (`%LOCALAPPDATA%\AppWatchData`, `%APPDATA%\AppWatch`) via a
  `before_remove` hook in the detached uninstall-cleanup helper.

- **`--desktop-shortcut`** — optional Desktop shortcut during install
  (`setup.exe --install-windows --desktop-shortcut`).

## Security & integrity

- Installer contract audited end-to-end: install receipt (`install.json`),
  Apps & Features entry, Start menu shortcut + toast AUMID
  (`com.appwatch.desktop`), URL scheme `appwatch://`, single-instance mutex,
  launch, uninstall with/without `--purge` — all verified on the live machine
  (see `docs/PHASE0_INSTALLER_AUDIT.md`).

- Self-update integrity carried by per-target SHA-256 in `latest.json`
  (Authenticode publisher check and Ed25519 manifest signatures stay disabled
  until T-039 / PFX arrives).

## Fixed

- Installer no longer leaves `%LOCALAPPDATA%\AppWatchData` or
  `%APPDATA%\AppWatch` behind on `--uninstall --purge` (previously only the
  install root was removed).

- `AppState::new()` temp directories no longer leak into `%TEMP%` (Drop guard
  added).

- `FindWindowW` single-instance focus verified working from a normal process
  context (earlier PowerShell probe failure was an Add-Type marshalling
  artifact, not an app bug).

## Known limitations

- No interactive installer wizard yet: no folder picker, theme picker, or
  language picker during setup. Use
  `setup.exe --install-windows --root <DIR> --desktop-shortcut --quiet` from
  the command line for custom installs.

- MSIX requires Developer Mode (unsigned). Use `setup.exe` for ordinary
  rollout.

- Bare `.exe` on Windows is treated as `PayloadFormat::Installer`, so the
  self-update flow goes through the external `setup.exe` download rather than
  in-app rename-swap.

## Performance

- Config saves stay on the latest-wins writer thread (off the UI thread).

## Cleanup

- `self_update.rs` (hand-rolled download + `--install-windows` spawn +
  rename-swap) removed; replaced by `rune-update` `UpdaterService`.

- Old `SettingsSelfUpdateCheck` / `SettingsSelfUpdateApply` commands and
  stale `self_update.*` i18n keys removed.

**Full Changelog**: https://github.com/skllfi2/AppWatch-Rust/compare/v0.2.0...v0.3.0