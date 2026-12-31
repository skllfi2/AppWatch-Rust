# AppWatch User Guide

AppWatch is an application update manager for Windows. It tracks your installed applications, checks for updates, and helps you keep everything up to date securely.

## Getting Started

### First Launch

Download one of the following from the [Releases page](https://github.com/skllfi2/AppWatch-Rust/releases):

| Package | How to install |
|---------|----------------|
| `appwatch-ui-windows-x86_64-setup.exe` | Recommended: run the installer — it self-extracts and installs AppWatch |
| `appwatch-ui-windows-x86_64.zip` | Portable: extract anywhere and run `appwatch-ui.exe` |
| `appwatch-ui-windows-x86_64.msix` | Double-click or `Add-AppxPackage` (requires developer mode while unsigned) |

> **Note:** the packages are currently **unsigned** — Windows SmartScreen may show a warning on first run. Choose "More info" → "Run anyway".

1. Run AppWatch (`appwatch-ui.exe`)
2. The onboarding wizard will guide you through initial setup

### Main Window

The main window has eight sections:

| Section | Description |
|---------|-------------|
| **Apps** | Tracked applications with update status |
| **Updates** | Summary of available updates with Quick Check / Update All |
| **Catalog** | Browse and install applications from the catalog |
| **WinGet** | Manage WinGet packages and upgrades |
| **Package Tools** | Scoop / Choco / Global package updates |
| **History** | Update journal with filters (all / success / errors) |
| **Settings** | Configure AppWatch behavior |
| **About** | Version and license information |

## Tracking Applications

### Add an Application

1. Go to the **Apps** tab
2. Click **Add / Edit App**
3. Enter:
   - Application name
   - GitHub repository (owner/repo)
   - Install directory (optional)
   - Executable name (optional)

### Edit an Application

1. Select the app from the tracked apps list
2. Click **Add / Edit App**
3. Modify settings and save

### Remove an Application

Select the app and remove it from the tracked list. The application files are not affected.

## Checking for Updates

### Manual Check

1. Go to the **Apps** tab
2. Click **Check for Updates** on any app card
3. AppWatch queries GitHub for new releases

### Automatic Check

Enable **Auto-check for updates** in **Settings**. AppWatch checks every N hours (configurable, default: 6).

## Applying Updates

### Update Flow

When an update is available:

1. AppWatch downloads the release asset
2. SHA-256 digest is verified
3. Current version is archived (for rollback)
4. New version is installed
5. Health check is performed
6. On failure: automatic rollback to previous version

### Auto-Apply

Enable **Auto-apply updates** in **Settings** to automatically install updates without prompting. Requires per-app consent (`auto_apply_consent`).

### Manual Approval

Without auto-apply, you'll see an **Update** button on each app card when an update is available.

## Self-Update (AppWatch Itself)

AppWatch updates itself the same way OpenCode Desktop does: one button, download with
progress, then "Restart and install" — the app quits, the installer swaps in the new
version, and AppWatch relaunches running it.

### How it works

1. **Settings → Self-Update** (or the tray menu **Check for updates**) opens the
   self-update dialog and queries the release feed
   (`skllfi2/AppWatch-Rust` → `releases/latest/download/latest.json`, zero rate limit).
2. If a newer version exists, AppWatch downloads the bare `appwatch-ui.exe` asset with a
   progress bar and verifies its SHA-256 digest against the manifest.
3. Once verified, the dialog offers **Restart and install**. Clicking it asks for quit
   consent, then AppWatch exits so the `--apply-update` supervisor can stage the new
   build into the install root and relaunch it.
4. On relaunch, AppWatch shows the new version; the update receipt is refreshed
   automatically.

### Background check and toasts

AppWatch checks for its own updates on a schedule (first check ~45 seconds after start,
then on the auto-check interval). When a new version lands you get a toast
("AppWatch x.y.z is ready — restart to install") with **Restart and install** / **Later**
buttons; **Later** dismisses the toast and leaves the update staged for the dialog,
tray, or install-on-quit.

### Install on quit

The setting **Install self-update on quit** (Settings → Self-Update, on by default)
installs a staged update automatically when you quit AppWatch, so the new version runs
next time you open it — no extra click required.

## WinGet Integration

AppWatch integrates with the Windows Package Manager (WinGet):

1. Go to the **WinGet** tab
2. See packages with available upgrades
3. Select packages to upgrade
4. Click **Upgrade Selected**

## Catalog

The catalog contains applications available for installation:

1. Go to the **Catalog** tab
2. Browse applications by name and description
3. Click **Install** to add an app to tracking
4. Installed apps appear in the **Apps** tab

## Package Tools

AppWatch can update packages managed by Scoop, Chocolatey, or installed globally:

1. Go to the **Package Tools** tab
2. Scan for available updates
3. Select packages and update them

## History

The **History** tab shows the update journal:

- Filter by all / successful / failed updates
- Each entry records the app, versions, timestamp, and outcome

## Notifications and Tray

- Windows toast notifications alert you when background checks find updates —
  one summary toast per check cycle (toggle in **Settings**)
- AppWatch runs in the system tray: closing the window keeps checking for
  updates in the background; right-click the tray icon for Show / Check for
  updates / Launch at startup / Exit

## Settings

### Language

Switch between English and Russian. Changes take effect immediately (no restart required).

### Theme

Choose **System**, **Dark**, or **Light** theme.

### Updates

| Setting | Description |
|---------|-------------|
| Auto-check | Automatically check for updates on schedule |
| Auto-apply | Automatically install updates (requires per-app consent) |
| Check interval | Hours between automatic checks (default: 6) |

### GitHub Personal Access Token

Set a GitHub PAT for higher API rate limits (5000/hour vs 60/hour without token).

The token is encrypted via Windows DPAPI and bound to your user account.

## Version Controls

### Pin Version

Pin an app to its current version. AppWatch will not suggest updates for pinned apps.

### Skip Version

Skip a specific version. AppWatch will not suggest this version but will notify about newer ones.

### Rollback

If an update causes issues, rollback to the previous version. AppWatch keeps archived versions for rollback.

## Security

### Authenticode Verification

All installers are verified for Authenticode signatures before execution:
- **Trusted**: Signed and certificate chain validates
- **Unsigned**: No signature (blocked by default)
- **Invalid**: Broken or revoked signature (blocked)

### SHA-256 Verification

Every download is verified against its expected SHA-256 digest. Mismatched downloads are rejected.

### Token Encryption

GitHub PATs are encrypted using Windows DPAPI and can only be decrypted by your user account on this machine.

## Troubleshooting

### Update Check Fails

- Check your internet connection
- Verify GitHub API rate limit (consider setting a PAT)
- Check the app's GitHub repository exists

### Update Installation Fails

- Verify you have write permissions to the install directory
- Check available disk space
- Review the health check failure reason

### Rollback

If an update causes problems:
1. Go to **App Details** for the affected app
2. Click **Rollback to Previous**
3. AppWatch restores the archived version

## Command Line

AppWatch is a GUI application; it does not parse command-line arguments. The
**installer** (`appwatch-ui-windows-x86_64-setup.exe`) does:

| Flag | Meaning |
|------|---------|
| `--install-windows [--root DIR] [--no-launch] [--quiet] [--desktop-shortcut]` | Per-user install into `%LOCALAPPDATA%\Programs\AppWatch` (or `--root`). `--desktop-shortcut` also creates a Desktop shortcut. `--quiet` suppresses all UI. |
| `--uninstall [--quiet] [--purge]` | Uninstall. `--purge` also removes AppWatch user data (`%LOCALAPPDATA%\AppWatchData`, `%APPDATA%\AppWatch`). |
| `--uninstall-cleanup` | Internal: detached helper used by `--uninstall`; not invoked by hand. |

### Installer notes

- The registered **AppUserModelID** is `com.appwatch.desktop` (toast identity and
  Start menu shortcut are stamped with it).
- Installing **without** `--no-launch` from a scripted shell (`Start-Process -Wait`)
  can hang because the launched GUI keeps the job handle — use `--no-launch` or poll
  for process exit instead.
- The **MSIX** package is unsigned and requires **Developer Mode** to install; use the
  `setup.exe` installer for ordinary rollout.
- Code signing (Authenticode) lands separately (T-039, PFX pending); until then
  SmartScreen may warn — choose "More info" → "Run anyway".

- **Single instance**: launching AppWatch again focuses the running instance
  (restoring it if it was closed into the tray).
- **Tray**: closing the main window hides AppWatch into the system tray —
  update checks keep running in the background. Right-click the tray icon for
  Show / Check for updates / Launch at startup / Exit.
- **Headless scenes** (development/testing): the Rune runtime can render named
  scenes for headless snapshots.

## Installer Limitations (known)

The current `setup.exe` is a silent per-user installer driven by `rune bundle`
(win-setup format). It installs AppWatch for the current user only into
`%LOCALAPPDATA%\Programs\AppWatch` and registers it in Apps & Features. The
following parameters are available on the command line, but there is **no
interactive installer wizard yet**:

| Flag | Meaning |
|------|---------|
| `--install-windows [--root DIR] [--no-launch] [--quiet] [--desktop-shortcut]` | Per-user install. `--root` overrides the install directory (default: `%LOCALAPPDATA%\Programs\AppWatch`). `--desktop-shortcut` also creates a Desktop shortcut. `--quiet` suppresses all UI. |
| `--uninstall [--quiet] [--purge]` | Uninstall. `--purge` also removes AppWatch user data. |

### Known limitations

- **No install location picker:** the interactive setup window shows only a
  progress bar; there is no "Browse" dialog to choose another folder. Use
  `--root <DIR>` from the command line if you need a custom location.
- **No installer theme picker:** the setup window follows the system theme;
  there is no light/dark/system option during installation. The app theme can
  be changed later in Settings → Theme.
- **No language picker during setup:** the installer uses the persisted
  AppWatch language if a previous version is already installed, otherwise
  English. Language can be changed after first launch in Settings → Language.
- **MSIX requires Developer Mode:** the `.msix` package is unsigned and can only
  be installed with Developer Mode enabled. Use `setup.exe` for ordinary rollout.
- **Code signing is pending (T-039):** packages are currently unsigned. Windows
  SmartScreen may show a warning on first run — choose "More info" → "Run
  anyway". Authenticode signing lands when a PFX certificate becomes available.

## Support

- Report issues: https://github.com/yourorg/appwatch/issues
- Documentation: https://github.com/yourorg/appwatch/wiki