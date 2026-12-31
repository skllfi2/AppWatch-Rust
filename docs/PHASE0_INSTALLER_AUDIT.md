# Phase 0 — Installer Audit Report (2026-12-31)

Artifact audited: `dist/appwatch-ui-windows-x86_64-setup.exe` (rune bundle win-setup,
build 2026-12-28, version 0.1.0 per `dist/appwatch-ui.bundle.json`).
Host contract: `rune-update` win_install @ rune rev `08f34d9` (fleet pin).
Host wiring: `rust/appwatch-ui/src/main.rs` → `run_if_asked_with_product`
(ProductSpec `AppWatch` / `com.appwatch.desktop` / `appwatch-ui.exe`,
protected data dirs, homepage).

## Method

Every check ran on the live machine (user `dexox`, session 1): install over an
existing install, overlay double-click simulation (`--quiet --no-launch`),
registry/shell verification, launch, uninstall with and without `--purge`,
`--desktop-shortcut` round-trip. Machine state restored afterwards
(installed, not running, data intact).

## Contract results — VERIFIED OK

| # | Check | Result |
|---|-------|--------|
| 1 | `--install-windows --quiet --no-launch` | exit 0, no UI, installs to `%LOCALAPPDATA%\Programs\AppWatch` |
| 2 | Overlay double-click path (`setup.exe --quiet --no-launch`, no mode flag) | exit 0 — `MaybeOverlay` interception works, `RNWINSETUP_V1` overlay marker present, payload SHA-256 verified by the overlay path |
| 3 | Install OVER an existing install | clean: old exe replaced, no `.install-staging-*` / `.install-old-*` leftovers in `Programs` |
| 4 | `install.json` receipt | correct schema: `app`, `app_id`, `artifact`, `channel: stable`, `method: direct`, `root`, `shortcut_basename`, `scheme` |
| 5 | Apps & Features entry (`HKCU\...\Uninstall\com.appwatch.desktop`) | all fields: DisplayName, DisplayVersion, DisplayIcon, Publisher, InstallLocation, UninstallString, QuietUninstallString, URLInfoAbout, NoModify=1, NoRepair=1, EstimatedSize |
| 6 | Start menu shortcut | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\AppWatch.lnk`, target/icon correct, `System.AppUserModel.ID` = `com.appwatch.desktop` stamped |
| 7 | Toast identity | `HKCU\Software\Classes\AppUserModelId\com.appwatch.desktop` (DisplayName + CustomActivator CLSID), `CLSID\{6521573f-...}\LocalServer32` = `"<root>\appwatch-ui.exe" --toast-activated` |
| 8 | URL scheme | `HKCU\Software\Classes\appwatch\shell\open\command` = `"<root>\appwatch-ui.exe" "%1"` |
| 9 | Launch after install | app starts, window "AppWatch" visible and responding, tray icon live (class `RuneWindow`/`RuneTray`) |
| 10 | Single instance | second launch exits via mutex; `FindWindowW(null,"AppWatch")` finds the window from a normal process context (verified with a Rust probe — the first PowerShell probe failure was an Add-Type marshalling artifact, NOT an app bug) |
| 11 | `--uninstall --quiet` (no purge) | exit 0: root, registry entry, Start menu shortcut, AUMID, scheme all removed; `%LOCALAPPDATA%\AppWatchData` AND `%APPDATA%\AppWatch` data intact |
| 12 | `--uninstall --quiet --purge` | exit 0: same as #11 PLUS `%LOCALAPPDATA%\AppWatchData` removed (see finding F1 — config dir survives) |
| 13 | `--desktop-shortcut` | `setup.exe --install-windows --quiet --no-launch --desktop-shortcut` creates `%USERPROFILE%\Desktop\AppWatch.lnk`; uninstall removes it |
| 14 | Uninstall from inside the install root | the detached `%TEMP%\rune-uninstall-*` helper path works: parent exits 0 immediately, helper re-verifies ownership, waits for the parent PID, removes everything, sweeps its own temp dir (no leftovers) |

## Findings (input to Phase 3)

### F1 — `--purge` does not remove the config directory (HIGH)

`--purge` deletes only `data_root` (`%LOCALAPPDATA%\AppWatchData`). The config
directory `%APPDATA%\AppWatch` (config.json, history, journal) survives.
Root cause: the `data_dir` callback in `main.rs` returns only
`AppPaths::resolve(...).data_root`.

Secondary edge case: the detached `--uninstall-cleanup` helper re-derives paths
from ITS OWN `current_exe()` (staged in `%TEMP%`). In portable mode
(`portable.flag` next to the installed exe) the helper resolves the standard
(non-portable) paths and would purge the wrong directory. The `data_dir`
callback receives no install-root argument, so it cannot detect portable mode
from the helper.

Fix (Phase 3): register a `before_remove` hook via
`WinInstallHostOptions::with_before_remove`. The hook receives
`UninstallContext { root, purge, quiet }` — with `root` it can resolve
AppPaths correctly for BOTH normal and portable mode and remove
`data_root` + `config_directory` (and any other app-owned dir) when `purge`.
Keep the `data_dir` callback as-is for the non-helper path, or drop it in
favour of the hook (the hook runs on both paths).

Also harden: the `data_dir` callback's `.unwrap_or_default()` yields an empty
PathBuf on resolve failure; return `None` instead (fail closed in
`checked_path`).

### F2 — Installer UI is not localized (MEDIUM)

`run_if_asked_with_product` uses `InstallUiText::default()` — English strings
("AppWatch Setup", "Installing AppWatch...", "Uninstalling AppWatch...").
Fix (Phase 3): switch to `run_if_asked_with_options` /
`apply::run_if_asked_with_windows_ui` with an `InstallUiText` built from the
persisted AppWatch language (read `config.json` directly — the interception
runs before app init) with an OS-locale fallback (ru detection via
`GetUserDefaultLocaleName` or registry `Locale`), en otherwise.

### F3 — No desktop-shortcut UI (LOW, document)

`--desktop-shortcut` works end-to-end (verified, finding #13) but there is no
UI checkbox: the interactive progress window (`ProgressWindow`) is a minimal
Win32 window owned by rune-update (pinned rev — not modifiable here).
Resolution: document `setup.exe --desktop-shortcut` in USER_GUIDE.md.
`rune bundle` has no `--desktop-shortcut` bake-in option either.

### F4 — No PE version resource in the exe (LOW, cosmetic)

`appwatch-ui.exe` carries no VersionInfo resource (file Properties show no
version). DisplayVersion in Apps & Features works (comes from the overlay
meta / registry). Defer unless a cheap `build.rs` version-resource embedding
is added; not part of the update contract.

### F5 — MSIX is unsigned (document)

`dist/appwatch-ui-windows-x86_64.msix` is unsigned → installation requires
Developer Mode. win-setup is the primary installer; note this in
USER_GUIDE.md (Phase 3). Signing itself is T-039 (PFX pending).

### F6 — Test hygiene: %TEMP% leak (LOW)

Thousands of `appwatch-test-<pid>-<n>` directories in `%TEMP%` —
`AppState::new()` creates an isolated temp dir per call and never removes it.
Fix (Phase 4): a Drop guard around the temp dir or a stable per-PID directory
reused across calls.

### F7 — Operational: `Start-Process -Wait` hangs when the installer launches the GUI app

Installing WITHOUT `--no-launch` from a scripted shell hangs `Start-Process
-Wait` (the launched GUI app keeps the job handle). Not an app bug — record
as an operational gotcha: script the installer with `--no-launch` or poll for
process exit.

## Not tested here (deferred to Phase 3/4 E2E)

- Interactive (non-quiet) double-click install/uninstall with the progress
  window visible — will be re-checked after F2 lands.
- `--apply-update` supervisor path — does not exist yet (Phase 1 wires
  `apply::run_if_asked_with` into `main.rs`).
- Self-update in-app flow — Phase 1 (UpdaterService) + manual E2E checklist.