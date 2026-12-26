# AppWatch-Rust Constitution

## Project Purpose

Port AppWatch (Windows desktop app manager for GitHub Releases, WinGet, and portable apps)
from C#/.NET + WinUI 3 to pure Rust + Rune (https://github.com/anomalyco/rune).

## Core Principles

### 1. Security by Default
- No auto-updates without explicit per-app consent (`AutoApplyConsent = false` by default)
- SHA-256 verification of all downloaded assets before extraction
- Authenticode signature verification for installers before launch
- Certificate pinning with thumbprint/subject validation
- GitHub PAT encrypted at rest (DPAPI on Windows)

### 2. Rust-First
- All new code written in Rust
- C#/.NET retained only where no Rust equivalent exists (Velopack auto-update, WinUI 3 UI if Rune proves insufficient)
- FFI boundaries minimized; prefer pure Rust crates

### 3. Rune UI Framework
- Use Rune (https://github.com/anomalyco/rune) as the UI toolkit
- Declarative Rust API (`fn view(s: &State, _: &mut Cx<State>) -> El`)
- GPU-rendered, cross-platform (Windows primary target)
- Headless rendering support for testing (PNG output, element tree inspection)

### 4. Testability
- Domain logic fully unit-testable (no I/O in pure functions)
- Headless UI tests via Rune headless mode
- Integration tests for critical paths (download + verify + apply)
- 436+ test coverage from original C# ported or exceeded

### 5. Windows-First, Cross-Platform Capable
- Primary target: Windows 10/11
- Windows-specific features (registry, tray, notifications, elevation) via `windows` crate
- Core logic portable to Linux/macOS via Rune

### 6. No Speculative Generality
- Build only what the spec requires
- No abstractions "for future use"
- YAGNI: delete code that isn't needed

### 7. Convergence-Driven
- Implement → Converge → Repeat until `Converged`
- Each feature must pass `gate` (fmt, clippy, tests, diff vs C# behavior)
- No `unwrap`, `expect`, or `panic!` in error-returning functions

### 8. Documentation-First
- Every public API documented
- Architecture decisions recorded in `docs/`
- Migration status tracked per module

### 9. UI Layering (OpenCode desktop Three-Lane Rule)
- **Lane A (Default — JS/PsychoScript plugins):** Dialogs, settings pages, popovers, commands, shortcuts, composer pills — zero Rust compile time, hot-reload via `rune` dev mode. Used ONLY when native Rune element is not yet available.
- **Lane B (Rust features):** GPU shaders, heavy indexing, OS engines, sub-ms hot paths — leaf crates only, no cross-feature deps.
- **Lane C (Reusable crates):** Shared libraries embeddable by other Rune apps.
- **Constraint:** Lane A JS plugins are a **temporary bridge** — when Rune adds a native equivalent, the JS plugin MUST be removed and replaced with native Rust code. Never bridge a Lane B Rust engine through a thin Lane A JS shell.

## Quality Gates

| Gate | Requirement |
|------|-------------|
| `rust-anything gate` | fmt, clippy (warnings as errors), cargo tests, no `unwrap`/`expect` in error paths |
| `diff` vs C# | Behavior must match original C# implementation (recorded cases) |
| Headless UI test | Rune renders without errors, element tree inspectable |
| Security review | No secrets in code, no hardcoded tokens, PAT encrypted |

## Out of Scope

- Full WinUI 3 → Rune port of all 28 views in one pass (iterate per-view)
- Velopack replacement in v1 (keep C# shim if needed)
- Mobile targets (iOS/Android) in v1
- Android NDK, Java, Kotlin, PHP, Swift toolchains (not required for Windows desktop)
