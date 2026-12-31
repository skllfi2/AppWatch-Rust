# AppWatch v0.3.1

Icons and branding from the original C# AppWatch project.

## New

- **App icon and tray icon from C# project** — `appwatch.ico`, `appwatch.png` and
  `tray-icon.png` copied from `mydev\AppWatch\src\AppWatch.App\Assets`. Tray icon
  now loaded from PNG via `TrayIcon::from_png` instead of a programmatic clock
  glyph; removed unused `segment_dist` helper.

## Fixed

- None.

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

**Full Changelog**: https://github.com/skllfi2/AppWatch-Rust/compare/v0.3.0...v0.3.1