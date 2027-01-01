# AppWatch

**Native Windows update manager for your applications — written in Rust on
[Rune](https://github.com/anomalyco/rune), a GPU-rendered native UI framework.**

AppWatch keeps the software you actually use up to date: it tracks applications
across GitHub, GitLab, Gitee, WinGet and web feeds, checks them in the
background, and applies updates only after every integrity check passes — from
one fast, native window with tray, toasts and keyboard-driven navigation.

[![CI](https://img.shields.io/github/actions/workflow/status/skllfi2/AppWatch-Rust/ci.yml?branch=main&label=CI)](https://github.com/skllfi2/AppWatch-Rust/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)

## Features

### Update sources & strategies

- **GitHub releases** — SHA-256 digests straight from the API
- **GitLab & Gitee** release sources
- **WinGet packages** — scan, upgrade, install and uninstall through the
  winget CLI, with post-upgrade version verification (an "upgrade" that didn't
  move the version is reported as *not applied*, never as success)
- **RSS/Atom/web feeds** with configurable version regexes
- Per-app **update strategies**: portable replace, silent installer (MSI/EXE),
  WinGet, built-in updater, external launcher
- Background update monitor with rate-limit awareness and consent-gated
  auto-apply

### Safety & integrity

- **SHA-256 verification** of every download — API digest, release-body hash
  or companion `.sha256` asset; *strict mode* refuses downloads with no
  verifiable checksum; unattended (auto-)apply **always** requires verification
- **Authenticode gating** (`WinVerifyTrust`): installers and portable payloads
  are signature-checked before they run — invalid or mismatched signatures are
  refused even with consent; unsigned installers need explicit per-app consent
- **Optional VirusTotal reputation check** — hash lookup only, the file is
  never uploaded; a multi-engine malicious consensus blocks the apply
- **Release quarantine** — freshly published releases are held back before
  auto-apply (supply-chain compromise window)
- **Auto-apply is quadruple opt-in**: global flag + app enabled + per-app
  consent + relaunch preference
- **HTTPS-only downloads** with a redirect policy (cleartext http only on
  loopback mirrors)
- **Install-directory boundary validation** — updates can never touch Windows,
  Program Files roots, or AppWatch's own data; path macros
  (`%LOCALAPPDATA%`, `%APPS%`, …) expand safely
- **Per-app update gate** — background auto-apply and manual clicks can't race
  on the same app; **health check with automatic rollback** (the updated
  executable is launched and observed; failure restores the previous version)
- **GitHub PAT stored encrypted** with Windows DPAPI
- winget's own engine (App Installer) is **never upgraded through winget**
- Single-instance mutex, atomic config writes, version-archive pruning,
  update journal for crash recovery

### Experience

- 8 navigation sections + App Details + Onboarding; **command palette
  (Ctrl+K)**; keyboard shortcuts (Ctrl+1…8 sections, Ctrl+9 App Details,
  Ctrl+R check all, Ctrl+Alt+T theme, Escape closes overlays)
- Cards / compact view modes, filters, sorting, search
- **Dark / light / system themes**; **EN + RU localization** with hot
  switching (479 keys)
- **Windows 11 style (Mica)** — optional translucent Fluent appearance: the
  system Mica material shows through the titlebar, sidebar and content panel
  (dense cards on top, Windows accent colour), toggled in Settings and applied
  instantly without recreating the window (Windows 11 22H2+)
- Tray icon, Windows **toast notifications**, **WinUI3-style interaction
  sounds** — the actual `ElementSoundPlayer` assets from `%SystemRoot%\Media`
  (Invoke/Show/Hide), toggleable in settings
- Self-update (receipt-based, SHA-256 verified, with rollback), app export/
  import, full backup & restore, update history with per-version rollback
- Per-monitor DPI awareness (correct sizing on 125–150% displays)

## Installation

Download the latest release: **[Releases](https://github.com/skllfi2/AppWatch-Rust/releases/latest)**

| Package | How to install |
|---------|----------------|
| `appwatch-ui-windows-x86_64-setup.exe` | Recommended: run the installer — self-extracts, installs per-user (no UAC), Start-menu shortcut, uninstall via "Apps & features" |
| `appwatch-ui-windows-x86_64.zip` | Portable: extract anywhere and run `appwatch-ui.exe` |
| `appwatch-ui-windows-x86_64.msix` | Double-click or `Add-AppxPackage` (requires developer mode while unsigned) |

> **Note:** packages are currently **unsigned** — SmartScreen may show a
> warning on first run ("More info" → "Run anyway").
> User documentation: [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md).

## Tech stack

- **Rust** (edition 2024, stable toolchain via `rust-toolchain.toml`)
- **[Rune](https://github.com/anomalyco/rune)** — native GPU-rendered UI:
  declarative Rust views (`fn view(&State, &mut Cx<State>) -> El`), headless
  rendering for snapshot tests, hot-reload dev loop
- **windows-rs** — tray, registry (autostart), Authenticode (`WinVerifyTrust`),
  single-instance mutex, UI sounds (waveOut), process management
- **tokio + reqwest/rustls**, **sha2**, **zip/tar**, thiserror, rstest/mockall

## Project structure

```
AppWatch-Rust/
├── Cargo.toml        # Rust workspace root
├── rune.toml         # Rune UI configuration (bundle: msix, win-zip, win-setup)
├── rust-toolchain.toml
├── rust/
│   ├── appwatch-core/     # Domain logic: decision engine, policies, trust
│   │                      # policy, version/checksum parsers, path safety
│   ├── appwatch-infra/    # GitHub/GitLab/Gitee clients, file & version
│   │                      # stores, update engine, WinGet, self-update,
│   │                      # background monitor
│   ├── appwatch-platform/ # Windows integration: tray, toasts, registry
│   │                      # autostart, Authenticode, single instance,
│   │                      # UI sounds, DPI awareness, shortcuts
│   └── appwatch-ui/       # Rune UI: views, dialogs, localization (en/ru),
│                          # integration tests
├── docs/                  # User guide, architecture
└── scripts/               # Build, package, sign scripts (PowerShell)
```

## Building from source

```bash
# Run the app (debug)
cargo run -p appwatch-ui

# Full workspace test suite (560+ tests across core / infra / ui)
cargo test --workspace

# Compile + lint checks
cargo check --workspace --tests
```

Requirements: Rust stable (pinned by `rust-toolchain.toml`); Windows is the
primary target (the core domain layer is platform-independent).

Render the UI to PNG without opening a window (headless snapshot testing):

```powershell
cargo run --release -p appwatch-ui -- --snap preview.png --scale 1
# scenes: default|apps|updates|catalog|winget|settings|package-tools|
#         history|about|app-details|onboarding|add-app-dialog
```

Packaging (setup.exe / zip / msix via `rune bundle`): `scripts/package.ps1`;
Authenticode signing (requires a PFX): `scripts/sign.ps1`.

## Documentation

- [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md) — installing, tracking apps,
  updating, settings reference
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — crate layout and data flow

## License

MIT License. See [LICENSE](LICENSE) for details.
