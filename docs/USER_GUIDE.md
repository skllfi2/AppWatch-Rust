# AppWatch User Guide

AppWatch is an application update manager for Windows. It tracks your installed applications, checks for updates, and helps you keep everything up to date securely.

## Getting Started

### First Launch

1. Download and extract the AppWatch package
2. Run `appwatch.exe`
3. The onboarding wizard will guide you through initial setup

### Main Window

The main window has five tabs:

| Tab | Description |
|-----|-------------|
| **Apps** | Tracked applications with update status |
| **Catalog** | Browse and install applications from the catalog |
| **WinGet** | Manage WinGet packages and upgrades |
| **Settings** | Configure AppWatch behavior |
| **About** | Version and license information |

## Tracking Applications

### Add an Application

1. Go to the **Apps** tab
2. Click **Add / Edit App** in the dialogs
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

AppWatch is primarily a GUI application. Command-line options:

```
appwatch.exe --help      Show help
appwatch.exe --version   Show version
appwatch.exe --check     Check for updates (headless)
```

## Support

- Report issues: https://github.com/yourorg/appwatch/issues
- Documentation: https://github.com/yourorg/appwatch/wiki