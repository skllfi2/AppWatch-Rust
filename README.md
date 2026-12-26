# AppWatch-Rust

Full port of [AppWatch](https://github.com/skllfi2/AppWatch) from C#/.NET + WinUI 3 to **Rust + Rune**.

[![CI](https://img.shields.io/github/actions/workflow/status/skllfi2/AppWatch-Rust/ci.yml?branch=master&label=CI)](https://github.com/skllfi2/AppWatch-Rust/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.100+-orange.svg)](https://rust-lang.org)

## Project Structure

```
AppWatch-Rust/
├── CONSTITUTION.md   # Project principles (spec-kit)
├── SPEC.md           # Full specification (spec-kit)
├── PLAN.md           # Implementation plan (spec-kit)
├── TASKS.md          # Atomic task decomposition (spec-kit)
├── Cargo.toml        # Rust workspace root
├── rune.toml         # Rune UI configuration
├── rust/
│   ├── appwatch-core/     # Domain logic (ported from C# AppWatch.Core)
│   ├── appwatch-ui/       # Rune UI (ported from C# AppWatch.App)
│   ├── appwatch-platform/ # Windows-specific code (tray, notifications, registry)
│   └── appwatch-infra/    # Infrastructure (GitHub API, file store, WinGet, config)
├── tests/
│   └── integration/       # End-to-end integration tests
├── docs/                  # Architecture and migration docs
└── scripts/               # Build, package, sign scripts
```

## Status

Porting progress vs original C# AppWatch (`github.com/skllfi2/AppWatch`, master, pushed 2026-12-21). Overall implementation coverage: **~25–30%** (see `docs/DIFF_VS_CSHARP.md` for the full diff matrix).

| Wave | Module | Status | Coverage |
|------|--------|--------|----------|
| 1 | `appwatch-core` — domain models, decision engine, policy, gate, trust policy | ✅ Implemented | ~45–50% of Core modules ported |
| 1 | `appwatch-core` — version parser, checksum parser, markdown cleaner, asset content, profile manager | ✅ Implemented | |
| 2 | `appwatch-infra` — file store, version store, GitHub client, config store, catalog, background monitor, update engine | ⚠️ Partial | ~35–40% of Infra modules ported |
| 3 | `appwatch-platform` — process service, trust service, elevation, autostart, launcher, tray, notifications | ⚠️ Partial | ~45% (services exist, not wired to UI) |
| 4 | `appwatch-ui` — Rune views (main, tracked apps, catalog, winget, settings, dialogs, app details) + components | ⚠️ Partial | ~15–20% of UI functionality |
| 4.5 | UI Lane A — JS PsychoScript plugins (add-edit-app, batch-import, system-scanner, settings-*) + contract.json | ✅ Scaffolded | Not loaded by Rune host |
| 5 | Packaging (rune bundle → win-zip) | ✅ Implemented (`scripts/package.ps1`) | win-zip x64 only |
| 5 | Code signing (Authenticode) | 📋 Ready (`scripts/sign.ps1`, requires PFX) | Not configured |
| 5 | CI/CD pipeline | ✅ Implemented (`.github/workflows/ci.yml`) | check, test, clippy, fmt |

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

This port follows the [spec-kit](https://github.com/github/spec-kit) methodology:

1. **Constitution** — project principles (`CONSTITUTION.md`)
2. **Spec** — what to build and why (`SPEC.md`)
3. **Plan** — implementation roadmap (`PLAN.md`)
4. **Tasks** — atomic, testable units (`TASKS.md`)
5. **Implement** → **Converge** (repeat until `Converged`)

Each module is ported using [rust-anything](https://github.com/anomalyco/rust-anything):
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
# also: --scene catalog|winget|settings|about
```

## License

MIT License. See [LICENSE](LICENSE) for details.
