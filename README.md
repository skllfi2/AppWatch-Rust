# AppWatch-Rust

Full port of [AppWatch](https://github.com/skllfi2/AppWatch) from C#/.NET + WinUI 3 to **Rust + Rune**.

[![CI](https://img.shields.io/github/actions/workflow/status/skllfi2/AppWatch-Rust/ci.yml?branch=main&label=CI)](https://github.com/skllfi2/AppWatch-Rust/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)

## Installation

Download the latest release: **[Releases → AppWatch v0.1.0](https://github.com/skllfi2/AppWatch-Rust/releases/latest)**

| Package | How to install |
|---------|----------------|
| `appwatch-ui-windows-x86_64-setup.exe` | Recommended: run the installer — self-extracts, installs per-user (no UAC), Start-menu shortcut, uninstall via "Apps & features" |
| `appwatch-ui-windows-x86_64.zip` | Portable: extract anywhere and run `appwatch-ui.exe` |
| `appwatch-ui-windows-x86_64.msix` | Double-click or `Add-AppxPackage` (requires developer mode while unsigned) |

> **Note:** packages are currently **unsigned** — SmartScreen may show a warning on first run ("More info" → "Run anyway"). User documentation: [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md).

## Project Structure

```
AppWatch-Rust/
├── Cargo.toml        # Rust workspace root
├── rune.toml         # Rune UI configuration (bundle: msix, win-zip, win-setup)
├── rust-toolchain.toml
├── rust/
│   ├── appwatch-core/     # Domain logic (ported from C# AppWatch.Core)
│   ├── appwatch-ui/       # Rune UI (ported from C# AppWatch.App) + integration tests
│   ├── appwatch-platform/ # Windows-specific code (tray, notifications, registry)
│   └── appwatch-infra/    # Infrastructure (GitHub API, file store, WinGet, config) + e2e tests
├── docs/                  # Architecture, migration and user documentation
└── scripts/               # Build, package, sign scripts
```

## Status

Porting progress vs original C# AppWatch (`github.com/skllfi2/AppWatch`, master, pushed 2026-12-21). Overall implementation coverage: **~85%** (see `docs/DIFF_VS_CSHARP.md` for the full diff matrix).

| Wave | Module | Status | Coverage |
|------|--------|--------|----------|
| 1 | `appwatch-core` — domain models, decision engine, policy, gate, trust policy, parsers | ✅ Ported | ~98% of Core modules |
| 1.1 | `appwatch-core` — missing domain modules (preflight, health check, error hints, blacklist filter, version archive, path macros, catalog merger/search, adoption scanner, console tool runner, shim service) | ✅ Ported | |
| 2 | `appwatch-infra` — file store, version store, GitHub client, config store, catalog, background monitor, update engine, winget, self-update | ✅ Ported | Full C# cycle semantics (T-037) |
| 3 | `appwatch-platform` — process, trust (native WinVerifyTrust), elevation, autostart, launcher, tray, notifications, sound, icons, theme, shortcuts, system scanner | ✅ Ported + wired | |
| 4 | `appwatch-ui` — Rune views (8 sections), dialogs, onboarding, localization (587 keys en/ru), theme | ✅ Mostly ported | Settings ~15% of the original 18 |
| 4.5 | UI Lane A — JS PsychoScript plugins | ✅ Converged → removed (T-048) | Native dialogs won; `contract.json` kept |
| 5 | Packaging (rune bundle → win-setup + win-zip + MSIX) | ✅ Implemented (`scripts/package.ps1`) | all three formats via `rune bundle`; unsigned (SmartScreen notice in USER_GUIDE) |
| 5 | Code signing (Authenticode) | 📋 Ready (`scripts/sign.ps1`, requires PFX) | Not configured |
| 5 | CI/CD pipeline | ✅ Implemented (`.github/workflows/ci.yml`) | check, test, clippy, fmt, package, release on `v*` tags |

## Build

```bash
# Build core (tested)
cargo build -p appwatch-core

# Run core tests
cargo test -p appwatch-core

# Check entire workspace
cargo check --workspace

# Run rust-anything gate
rust-anything gate rust/appwatch-core
```

## Migration Approach

This port followed the [spec-kit](https://github.com/github/spec-kit) methodology —
Constitution → Spec → Plan → atomic Tasks → Implement/Converge. The working planning
artifacts are private developer documents and are not part of this public repository;
the verified end state lives in `docs/` (architecture, diff matrix, migration) and the
status table above.

Each module was ported using [rust-anything](https://github.com/anomalyco/rust-anything):
- `bridge` → generate crate skeleton
- `record` → capture C# behavior on edge cases
- `port` → write Rust implementation in `src/port.rs`
- `build` → compile
- `diff` → verify N/N behavior match vs C#
- `gate` → fmt, clippy, tests, no unwrap/panic in error paths

## UI Framework: Rune

AppWatch-Rust uses [Rune](https://github.com/anomalyco/rune), a native GPU-rendered Rust UI framework:

- Declarative Rust API: `fn view(s: &State, _: &mut Cx<State>) -> El`
- GPU-accelerated rendering
- Cross-platform (Windows primary target)
- Headless rendering for tests (PNG output, element tree inspection)
- Hot-reload dev loop (`rune dev`)

The app is bootstrapped through the full `rune::App` host (same rev `591bc516` and feature set as
OpenCode Desktop), not the lean `rune::run` flat-core runner, so nested layouts and headless
tooling work. Render the UI to PNG without opening a window:

```powershell
cargo run --release -p appwatch-ui -- --snap preview.png --scale 1
# also: --scene updates|catalog|winget|settings|package-tools|history|about|app-details|onboarding|add-app-dialog
```

## License

MIT License. See [LICENSE](LICENSE) for details.
