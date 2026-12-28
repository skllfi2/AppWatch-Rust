# UI Lane A — JS PsychoScript Plugins Migration Plan

Based on OpenCode desktop Three-Lane Feature Rule (Tier 1: `plugins/`).

## Rationale

Rune is on `dev` branch (pre-release). Some native UI elements may not yet exist. OpenCode desktop — same developer (anomalyco/Hona) — uses JS plugins (PsychoScript) as **Lane A** for dialogs, settings, popovers, commands, shortcuts with **0 ms compile time** and hot reload.

This plan defines when and how to use JS plugins as a **temporary bridge**, with mandatory convergence to native Rust when Rune adds equivalent elements.

> **Status (2026-12-27): CONVERGED.** The native dialogs (`src/views/dialogs.rs`) were the
> actual implementation all along; the dormant Lane A plugin directories have been removed
> per the constraint above. Details: [Convergence Outcome](#convergence-outcome-2026-12-27).

## Three-Lane Rule (from the project constitution, Principle 9 — internal development doc)

| Lane | Location | For what | Compile cost |
|------|----------|----------|--------------|
| **Lane A (Default)** | `plugins/<id>/` | Dialogs, settings pages, popovers, commands, shortcuts, composer pills | 0 ms (JS hot reload) |
| **Lane B** | `features/<id>/` | GPU shaders, heavy indexing, OS engines, sub-ms hot paths | Leaf crate only |
| **Lane C** | `crates/<id>/` | Reusable libraries shared with other Rune apps | Leaf crate only |

**Constraint:** Lane A JS plugins are a **temporary bridge**. When Rune adds a native equivalent, the JS plugin MUST be removed and replaced with native Rust code. Never bridge a Lane B Rust engine through a thin Lane A JS shell.

## Target Views for Lane A Migration

| # | View | Source C# | Plugin dir | Temp annotation | Depends on |
|---|------|-----------|------------|-----------------|------------|
| T-043 | Add/Edit App dialog | `AddEditAppDialog.xaml(.cs)` | `plugins/add-edit-app/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-029 |
| T-044 | Batch Import dialog | `BatchImportDialog.xaml(.cs)` | `plugins/batch-import/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-029 |
| T-045 | System Scanner dialog | `SystemScannerDialog.xaml(.cs)` | `plugins/system-scanner/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-029 |
| T-046 | Settings: auto-check | `SettingsPage.xaml(.cs)` | `plugins/settings-auto-check/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-033 |
| T-046 | Settings: auto-apply | `SettingsPage.xaml(.cs)` | `plugins/settings-auto-apply/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-033 |
| T-046 | Settings: GitHub PAT | `SettingsPage.xaml(.cs)` | `plugins/settings-pat/` | `// TEMPORARY: replace with native Rune element when available` | T-042, T-033 |

## Convergence Trigger (T-048)

Automation (`check-rune-and-opencode-updates`) runs daily at 09:00 MSK and checks:
- `https://api.github.com/repos/anomalyco/rune/commits/dev` — latest Rune commit
- `https://api.github.com/repos/anomalyco/opencode/commits/dev/packages/desktop` — latest OpenCode desktop commit

If Rune/OpenCode desktop adds a native equivalent of any JS plugin element:
1. Create task to replace JS plugin with native Rust view
2. Verify native Rune view renders identically (headless PNG test)
3. Remove JS plugin directory
4. Update `contract.json` if needed

## Plugin Structure

Each plugin follows OpenCode desktop pattern:

```
plugins/<id>/
├── plugin.toml          # Plugin manifest
├── init.js              # PsychoScript entry point (CommonJS)
└── locales/
    └── en.json          # English strings
```

`plugin.toml` example:
```toml
[id] = "add-edit-app"
[name] = "Add / Edit App"
[contract] = "dialog"
```

`init.js` example (CommonJS, not ESM):
```js
const { ctx } = require('rune-plugin-spec');

ctx.AddDialog({
  id: 'add-edit-app',
  title: 'Add / Edit App',
  onSubmit: (data) => {
    ctx.CallHost('appwatch.add_tracked_app', data);
  },
});

ctx.AddCommand({
  id: 'appwatch.add-edit-app',
  label: 'Add / Edit App',
  bind: 'mod+a',
  onRun: () => {
    ctx.OpenDialog('add-edit-app');
  },
});
```

`contract.json` (shared, additive):
```json
{
  "ui_nodes": ["dialog", "popover", "settings_page"],
  "services": ["appwatch.host"],
  "version": "1.0"
}
```

## Quality Gates

| Gate | Requirement |
|------|-------------|
| Lane A load | Plugin loads in `rune dev` without Rust recompile |
| Dialog open/close | Plugin dialog opens and closes correctly |
| Form submission | Data flows from plugin to Rust AppState via host call |
| TEMPORARY annotation | Every plugin file has `// TEMPORARY: ...` comment |
| Convergence | When native Rune element available → plugin removed, native view added |

## Risks

| Risk | Mitigation |
|------|------------|
| Plugin API drift vs Rune dev branch | Automation checks daily; pin rev on convergence |
| Two code bases for UI (Rust + JS) | Plugins marked TEMPORARY; removed when native element available |
| Testing JS logic not covered by cargo test | Plugin tests in `rune dev` headless mode; manual verification |

## References

- OpenCode desktop ARCHITECTURE.md: https://github.com/anomalyco/opencode/blob/dev/packages/desktop/ARCHITECTURE.md
- OpenCode desktop plugins pattern: https://github.com/anomalyco/opencode/tree/dev/packages/desktop/plugins
- Rune plugin spec: `crates/opencode-plugin-spec/contract.json`
- Project constitution Principle 9 — UI Layering (internal development doc, not published)

## Convergence Outcome (2026-12-27)

The automation trigger fired (Rune dev HEAD `96d7c0cb` ≠ script pin). Investigation before
acting:

- `rune-plugin-spec` — the module every `init.js` requires — **does not exist** in the pinned
  Rune rev (`591bc516`) **or** in current dev HEAD (`96d7c0cb`): no such crate in either
  revision's `crates/` listing (verified locally + GitHub API).
- No plugin host wiring exists in the app or `rune.toml` — the plugins were never loaded at
  runtime; they were scaffolding against a hypothetical API.
- The native dialogs (`rust/appwatch-ui/src/views/dialogs.rs` — add/edit, confirm, rollback,
  self-update, plus batch import and system scanner flows) were the actual implementation:
  wired into all views and covered by integration tests (host commands, dialogs_masters,
  all_gaps suites).

Per the Lane A constraint ("When Rune adds a native equivalent, the JS plugin MUST be
removed"), convergence resolved via the native path:

1. Removed the 6 dormant plugin directories (`add-edit-app`, `batch-import`, `system-scanner`,
   `settings-auto-check`, `settings-auto-apply`, `settings-pat`) — recoverable from git history.
2. Kept `contract.json` (T-047 deliverable) as the record of the intended plugin contract.
3. Fixed `scripts/check-rune-update.ps1` to read the pin from `Cargo.toml` (the hardcoded
   `fe9b5cfd` had drifted from the actual build pin `591bc516`).

Tasks T-043..T-046 are superseded by the native implementation; T-048 closed. A future Rune
rev that ships a real plugin runtime would restart this plan from scratch — the removed
`init.js` files remain in history as the reference design.