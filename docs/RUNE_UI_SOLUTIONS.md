# Rune UI Solutions Research — off-the-shelf components for AppWatch

Research date: 2026-12-27. Sources: the locally pinned Rune checkout
(`C:\Users\dexox\.cargo\git\checkouts\rune-c9b805e9ed8a3730\591bc51`), fresh shallow clones of
`anomalyco/anomaly-rune-ui` and `anomalyco/opencode-rune`
(`C:\Users\dexox\AppData\Local\Temp\opencode\research\`). All clones succeeded; no GitHub MCP
fallback was needed.

> **Status update (2026-12-29):** this document is a point-in-time research
> artifact. The bump it described as blocked has since landed: AppWatch now
> pins rev `fe9b5cfd` (whole stack: rune, rune-kit, rune-theme-opencode,
> rune-notify, rune-update) and depends on `anomaly-rune-ui` (rev `c173ff53`,
> same pin as Zapret GUI). First adoption: the Ctrl+K `CommandPalette`
> (`rust/appwatch-ui/src/views/palette.rs`). Section E's "rev-bump only"
> blockers (SettingsRow/SettingsShell, StatusPill, ToastOverlay, Wizard,
> AboutPane, …) remain available and unbuilt — candidates for a follow-up
> design-layer pass. Everything below still reflects the 591bc516-era API.

## Rev alignment (read this first)

| Repo | Rune rev pinned | Date | Relationship to AppWatch's pin |
|---|---|---|---|
| **AppWatch-Rust** (`Cargo.toml:19`) | `591bc516d500b169855c176a50eab40f38c11dec` | 2026-12-22 | — (baseline) |
| **opencode-rune** (OpenCode Desktop, `Cargo.toml:80-94`) | `d1bc8097ac0fc9231a1e20c6ba032f9107046232` | 2026-12-13 | **Ancestor**, 3,282 commits *behind* AppWatch |
| **anomaly-rune-ui** (`Cargo.toml` workspace.dependencies) | `fe9b5cfd5409a32d66958d3ecad4645197ae2c75` | 2026-12-23 | **Descendant**, 300 commits *ahead* |

(Verified with `git merge-base --is-ancestor` / `rev-list --count` against the bare repo
`C:\Users\dexox\.cargo\git\db\rune-c9b805e9ed8a3730`.)

Consequences:

- **OpenCode Desktop patterns are safe**: every titlebar/chrome/shell API the Desktop uses was
  verified to exist in AppWatch's pinned rev (Section B). The Desktop was written against an
  *older* rev than AppWatch, so nothing it does is unavailable to us.
- **anomaly-rune-ui cannot be consumed as a dependency at the pinned rev** (Section E). It is
  "Git-pinned only and never published; it breaks freely while it settles"
  (`anomaly-rune-ui/crates/anomaly-rune-ui/src/lib.rs:10-11`). Two different Rune revs in one
  dependency graph compile two copies of `rune` and produce incompatible `El`/`Cx`/`Kit` types,
  so vendoring/adoption requires either bumping AppWatch's rev to `fe9b5cfd`+ or copying
  component code.

---

## 1. TL;DR

| # | Solution | Source (repo + path) | Replaces / adds in AppWatch | Effort | Priority |
|---|---|---|---|---|---|
| 1 | `WindowTitlebar` + `App::titlebar` + `cx.chrome_insets()` | rune-kit `crates/rune-kit-core/src/shell/titlebar.rs`; rune `crates/rune-el/src/window/titlebar.rs`, `crates/rune-el/src/runtime/cx/window.rs:331` | Custom 36px dead titlebar in `views/main.rs:45-73` → real draggable titlebar with Rune-drawn min/max/close, Aero Snap, Alt+Space | S | **P1** |
| 2 | `Badge` + `BadgeVariant` + `Divider` | rune-kit `crates/rune-kit-core/src/containers/badge.rs` | `badge()` (`ui.rs:153-175`), `metric_chip()` (`ui.rs:401-409`), `divider()` (`ui.rs:193-198`) | S | **P1** |
| 3 | `Switch` | rune-kit `crates/rune-kit-core/src/controls/switch.rs` | `switch_toggle()` (`ui.rs:35-80`) — label+description built in | S | **P1** |
| 4 | `Progress` / `ProgressCircle` | rune-kit `crates/rune-kit-core/src/feedback.rs:201-395` | `progress_bar()` (`ui.rs:112-150`); `None` value = true indeterminate bar (fixes the fake `0.5` at `views/updates.rs:102`) | S | **P1** |
| 5 | `rune-theme-opencode::kit(dark)` | rune repo `themes/opencode/src/lib.rs:8` (git dep at same rev) | `Kit::neutral` → full OpenCode semantic palette + icons + fonts (Section D) | M | **P2** |
| 6 | Shell: `Sidebar`/`SidebarSection`/`SidebarRow` + `SplitView` + `Toolbar` | rune-kit `crates/rune-kit-core/src/shell/` (feature `shell-layout`, already on) | Hand-rolled 160px button sidebar (`views/main.rs:76-126`) → resizable/collapsible/keyboard-navigable sidebar | M | **P2** |
| 7 | `Combobox` (virtualized) | rune-kit `crates/rune-kit-core/src/overlays/combobox.rs` | Catalog search suggestions, package-id / source pickers in dialogs | M | **P2** |
| 8 | `context_menu` + `MenuItem` (feature `menu`, already on) | rune-kit `crates/rune-kit-core/src/overlays/menu/` | Right-click actions on tracked-app / catalog / history rows | S | **P2** |
| 9 | `Table` (needs feature `table`) | rune-kit `crates/rune-kit-core/src/containers/table.rs` | Version-history list, catalog entries, winget list → sortable/virtualized columns | M | **P2** |
| 10 | `Tooltip`, `CopyButton`, `SegmentedControl`, `Collapsible`, `Skeleton`/`Spinner`, `TextInput` | rune-kit (various; `extra-widgets` already on for CopyButton/Collapsible-adjacent) | Hover help, copy package id, view-mode toggles, settings sections, loading states, form fields | S | **P3** |
| 11 | `Toast`/`ToastRegion`/`ToastStack` | rune-kit `crates/rune-kit-core/src/overlays/toast/` | In-app update-result notifications beside the existing rune-notify OS toasts | M | **P3** |
| 12 | `Markdown` (needs feature `markdown`) | rune-kit `crates/rune-kit-core/src/markdown/` | Release notes in history / app details (currently plain-text 280-char cut, `views/history.rs:198-207`) | M | **P3** |
| 13 | anomaly-rune-ui (`StatusPill`, `SettingsRow`, `EmptyState`, `CommandPalette`, …) | `anomaly-rune-ui/crates/anomaly-rune-ui/src/` | Design-layer upgrade; **requires rev bump to `fe9b5cfd`+** | L | **P3** |

Effort: S = < 1 day, M = 1–3 days, L = > 1 week. Priority: P1 = do now (cheap, high payoff),
P2 = next iteration, P3 = when the need arises.

---

## 2. Section A — Replacements for AppWatch custom widgets

AppWatch's hand-rolled widgets live in `rust/appwatch-ui/src/components/ui.rs`. Component names
below are re-exported from `rune_kit` (the facade at
`crates/rune-kit/src/lib.rs:12` re-exports everything from `rune_kit_core`; canonical exports at
`crates/rune-kit-core/src/lib.rs`).

### A.1 `switch_toggle` (`ui.rs:35-80`) → **`rune_kit::Switch` — replace**

- Source: `crates/rune-kit-core/src/controls/switch.rs:8-105`; export `crates/rune-kit-core/src/lib.rs:172`.
- The kit `Switch` has exactly the AppWatch layout: label + description on one side, animated
  track/thumb on the other. `Switch::label()` (switch.rs:45), `Switch::description()`
  (switch.rs:54), three appearances — compact NSSwitch-like (default), `.web()` (24×16 web switch,
  switch.rs:66), `.standard()` (larger, switch.rs:59) — plus `ControlSize` (switch.rs:92),
  `track_on_color` override (switch.rs:85), and `on_toggle`/`on_toggle_tx` callbacks
  (switch.rs:98-105). Focus ring and disabled dimming come free (switch.rs:116-118).
- Minimal replacement for the `settings.rs:33` usage:

```rust
use rune_kit::Switch;

Switch::new(on)
    .label(s.t("settings.autostart"))
    .description(s.t("settings.autostart_desc"))
    .on_toggle(|s: &mut AppState| { s.toggle_autostart(); })
    .build(&k)
```

- Note: `on_toggle` takes `impl Fn(&mut S) + 'static` (no `Send + Sync` — UI-thread closures),
  so drop those bounds from AppWatch's callback type. AppWatch's current toggle has no animation,
  no focus ring, no a11y role; the kit version has all three.

### A.2 `modern_card` (`ui.rs:83-109`) → **keep custom** (closest kit component is a different design)

- The kit's `Card` (`crates/rune-kit-core/src/containers/card.rs:8-100`, export lib.rs:89) is an
  OpenCode-style *list-item card*: 2pt left accent rule, title with leading icon, description,
  action row — and **no fill/border of its own** (card.rs:95 builds a bare `row().role("group")`).
  AppWatch's `modern_card` is a filled, bordered, rounded *panel* (`t.card` + `t.card_border`,
  ui.rs:88-94). They are not interchangeable.
- Verdict: **keep `modern_card`**, but two improvements are cheap:
  1. Use `k.radius.lg`/`k.radius.md` from the kit instead of the hardcoded `12.0` (Section D).
  2. If the OpenCode look is adopted (Section D.2), consider adding a kit-`Card`-style variant
     (accent rule) as an *additional* widget rather than replacing panels.

### A.3 `progress_bar` (`ui.rs:112-150`) → **`rune_kit::Progress` — replace**

- Source: `crates/rune-kit-core/src/feedback.rs:201-337` (export lib.rs:192); circular variant
  `ProgressCircle` at feedback.rs:339-395 (export lib.rs:193).
- `Progress::new(value: Option<f32>)` — value is `0..=1`, **`None` renders a true indeterminate
  sweeping bar** (feedback.rs:214-226). This directly fixes `views/updates.rs:102`, which fakes
  progress with `ui::progress_bar(&t, 0.5, ...)` during "checking updates".
- Label + percent header, custom value text, height, colors all supported (feedback.rs:234-263);
  a11y `role="progressbar"` + `aria-valuetext` built in (feedback.rs:268, 290).
- Minimal replacement:

```rust
use rune_kit::Progress;

Progress::new(Some(frac))          // or None while indeterminate
    .label(label)                  // optional
    .show_value()                  // renders "{n}%"
    .build(&k)
```

### A.4 `badge` (`ui.rs:153-175`) → **`rune_kit::Badge` — replace**

- Source: `crates/rune-kit-core/src/containers/badge.rs:45-328`; exports lib.rs:85-86.
- Kit `BadgeVariant` (badge.rs:7-19): `Neutral`, `Accent`, `Subtle`, `Warning`, `Danger`,
  `Success` — semantic status surfaces read from kit colors (`c.success.bg/fg/border` etc.,
  badge.rs:260-270). Mapping for AppWatch's `BadgeVariant` (ui.rs:184-190):

| AppWatch | rune_kit |
|---|---|
| `Success` | `BadgeVariant::Success` |
| `Error` | `BadgeVariant::Danger` |
| `Warning` | `BadgeVariant::Warning` |
| `Info` | `BadgeVariant::Neutral` (or `Subtle`) |

- Extras over the custom badge: leading vector icon (`.icon()`, badge.rs:101), trailing slot
  (`.trailing()`, badge.rs:116), `.mono()` for versions/counts (badge.rs:144), `.truncate()` /
  `.wrap_anywhere()` (badge.rs:181-190), `.standard()` larger tag, `.high_contrast()`, fill/fg/
  border overrides (badge.rs:121-141), a11y role/label control (badge.rs:156-177), and
  pre-layout measurement `size(k)`/`measure_width(k)` (badge.rs:233-256).
- Minimal replacement:

```rust
use rune_kit::{Badge, BadgeVariant as KitBadge};

Badge::new(text).variant(KitBadge::Success).build(&k)
```

- Naming note: AppWatch's own `BadgeVariant` enum (ui.rs:184) collides by name — import the kit
  one aliased, or migrate `status_badge_variant()` (ui.rs:312-322) to return the kit enum and
  delete the custom one.

### A.5 `divider` (`ui.rs:193-198`) → **`rune_kit::Divider` — replace**

- Source: `crates/rune-kit-core/src/containers/badge.rs:331-352`; export lib.rs:87.
- `Divider::horizontal().build(&k)` — 1pt rule in `k.c.border_base`, `role("separator")`;
  `Divider::vertical()` for column separators. Direct 1:1 replacement; also picks up
  `k.divider_thickness()` theming.

### A.6 `stat_card` (`ui.rs:201-234`) → **keep custom** (no equivalent)

- Nothing in rune-kit or (at the pinned rev) anomaly-rune-ui renders a label+value+icon metric
  tile. Closest anomaly-rune-ui pieces (`FactRow`, `empty_state`) are a different pattern and are
  rev-bump-only anyway.
- Cheap improvement while keeping it: replace the emoji icons passed at call sites
  (`views/updates.rs:80-83` "🔄⚠️✅📱", `views/catalog.rs:194-197` "📚👁️✅🔗",
  `views/history.rs:118-119`) with kit vector glyphs — `rune_kit::glyphs` statics
  (`crates/rune-kit-core/src/tokens/glyphs.rs:9-76`: `CHECK`, `SEARCH`, `CIRCLE_X`, `LOCK`,
  `EYE`, …) or the full `rune_theme_opencode::icons` catalog (Section D.2). Emoji render
  inconsistently and don't tint with the theme.

### A.7 `metric_chip` (`ui.rs:401-409`) → **`rune_kit::Badge` (Subtle/Neutral) — replace**

- The kit badge *is* a pill: compact height, `px` padding, radius, muted fill.
  `Badge::new(label).variant(BadgeVariant::Subtle).build(&k)` matches `metric_chip`'s look
  (control_track fill + caption text) and adds truncate/a11y. Used at `views/catalog.rs:253-254`.
- Alternatively keep custom if pixel-exact current look is required; the kit badge is the intended
  off-the-shelf equivalent.

### A.8 `monogram` (`ui.rs:246-264`) → **keep custom** (no equivalent at pinned rev)

- No rune-kit component draws an initial-letter tile. anomaly-rune-ui has `app_mark`
  (`anomaly-rune-ui/crates/anomaly-rune-ui/src/about.rs`, export lib.rs:57) and
  `rune-theme-opencode` ships an `app_icons` module (`themes/opencode/src/app_icons.rs`) — but the
  former is rev-bump-only and the latter is for real extracted app icons, not letter fallbacks.
- AppWatch already extracts real app icons (workspace `ico`/`png` rune features,
  `Cargo.toml:33,40`; `AppState::apply_startup` icon extraction per `src/main.rs:73-75`), so the
  monogram is the fallback path. **Keep custom**; optionally tint with the kit palette accent.

### A.9 Bonus: fonts and status colors

- `CARD_TITLE`/`CAPTION`/`PAGE_TITLE`/`SECTION` (`ui.rs:9-15`) duplicate what the kit's `Type`
  roles provide (`k.ty.body`, `k.ty.small`, `k.ty.text_small`, … — used throughout kit components,
  e.g. badge.rs:207, feedback.rs:273). When adopting Section D tokens, map these to `k.ty.*`.
- `t_is_dark_hint()` (`ui.rs:178-181`, luminance < 0.5) exists only because `rune::tok::Theme`
  carries no appearance flag. The kit's `Kit` has `.dark` and `KitEnv` reads the real system state
  (`crates/rune-kit-core/src/tokens/theme.rs:22-39`) — the heuristic disappears with the kit
  theme. OpenCode Desktop does the same luminance trick for caption symbols only
  (`opencode-rune/apps/desktop/src/shell/view/chrome.rs:226-228`, threshold 0.179).

---

## 3. Section B — Shell & titlebar (the deferred `WindowTitlebar` integration)

**Verdict: NOT blocked. The entire API exists at the pinned rev; the earlier search simply missed
where `chrome_insets` lives.** It is a method on `rune::Cx` defined in `rune-el`, not a free
function or a `rune-core` item.

### B.1 The API surface at rev `591bc516` (all verified locally)

| Piece | Path:line | What it is |
|---|---|---|
| `Cx::chrome_insets()` | `crates/rune-el/src/runtime/cx/window.rs:322-331` | `pub fn chrome_insets(&self) -> crate::ChromeInsets` — "What the window's own controls take of a titlebar the app draws (`App::titlebar`)… Zero where the native frame stays." |
| `ChromeInsets` | `crates/rune-el/src/window/titlebar.rs:148-202` | `{ leading, trailing, height, top }` in view points; view re-runs when it changes (fullscreen, scale, `Cx::titlebar_height`, `Cx::set_titlebar`). |
| `rune::Titlebar` POD | `crates/rune-el/src/window/titlebar.rs:32-120` | `Titlebar::new(height)` (:43), `.traffic_lights(x, y)` macOS-only (:50), `.controls(bool)` (:64, default true — set false to draw your own window controls), `.own_frame(bool)` Linux (:93), `CAPTION_BUTTON_WIDTH = 46.0` (:41). |
| Windows behavior | `crates/rune-el/src/window/titlebar.rs:9-12` | "no native title bar. The window keeps its resize edges, Aero Snap, the snap layouts flyout over maximize (Windows 11), the window menu (Alt+Space, or a right-click on a `.window_drag()` region) and its animations; Rune draws the three caption buttons over the trailing edge at the band's height, as Electron's `titleBarOverlay` does." |
| Caption buttons are Rune's job | `crates/rune-el/src/runtime_pods/titlebar.rs:10-16, 55-66, 104-254`; `crates/rune-host/src/window/surface/win.rs:661` | `CaptionButton::{Minimize,Maximize,Close}`, `Caption::hit()` hit-testing (:240-245), Win32 non-client handling. **App code never draws or hit-tests the buttons.** |
| `App::titlebar(...)` builder | `crates/rune-host/src/app.rs:145-146` (fields); `crates/rune-host/src/app/options/window_policy.rs:130-135` (setter) | "Draw this window's titlebar in the view, `Titlebar::height` points tall… macOS keeps its traffic lights, Windows gets caption buttons Rune draws, and `Cx::chrome_insets` says what they take. Mark the band `.window_drag()`." |
| `rune::Chrome` | `crates/rune-el/src/chrome.rs:7-24` | `{ full_size_content, traffic_lights, drag_regions }`, `Chrome::DEFAULT`. |
| `rune_kit::shell::WindowTitlebar` | `crates/rune-kit-core/src/shell/titlebar.rs:19-217` (feature `shell-layout` — **already enabled** in AppWatch); re-export `crates/rune-kit-core/src/lib.rs:340` | `WindowTitlebar::from_insets(cx.chrome_insets())` (:40) + `.leading(el)` / `.tabs(strip)` / `.title(str)` / `.center(el)` / `.trailing(el)` / `.height()` / `.fill()` / `.direction()` → `.build(&kit)`. The built band is `.window_drag()` (:192, :213): gaps move the window, double-click zooms, Windows right-click opens the window menu. |

Why it looked missing before: `chrome_insets` is documented on `Cx` in `rune-el` (re-exported as
`rune::Cx`), and insets are **zero unless `App::titlebar` is declared**
(`window/titlebar.rs:166-169`: "0 where the native frame stays (no `App::titlebar`, …)"). AppWatch
never calls `App::titlebar`, so even after finding the method the insets would read zero.

### B.2 How OpenCode Desktop wires it (exact code)

1. **Window declaration** — `opencode-rune/apps/desktop/src/lib.rs:471-476`:

```rust
.titlebar(rune::Titlebar::new(view::TITLEBAR_H))
.chrome(rune::Chrome {
    full_size_content: true,
    traffic_lights: Some((20.0, 25.0)),
    drag_regions: true,
}),
```

   where `TITLEBAR_H = 44.0` on Windows/Linux, `48.0` on macOS
   (`apps/desktop/src/shell/view/chrome.rs:23`), and `titlebar_height(zoom) = TITLEBAR_H * max(zoom, 1)`
   (`chrome.rs:74-76`).

2. **Per-frame chrome record** — `apps/desktop/src/shell/view/mod.rs:187` calls
   `set_chrome(cx.chrome_insets(), zoom, cx.env().scale, layout, narrow, …)`; `set_chrome`
   (`chrome.rs:120-139`) stores `{ lights_end: insets.leading, caption_w: insets.trailing,
   row_h, row_pad, … }` in a thread-local for the view.

3. **The band itself** — `apps/desktop/src/shell/view/titlebar.rs:83-93, 178`:

```rust
let insets = cx.chrome_insets();
let mut bar = WindowTitlebar::from_insets(insets)
    .key("titlebar")
    .height(chrome.row_h)
    .top_padding(chrome.row_pad)
    .leading_padding(/* platform-specific, titlebar.rs:185-194 */)
    .fill(p.bg_deep)
    .direction(ui_direction());
// … .leading(app_menu_button), .tabs(tab_strip) or .title("Document") …
bar.build(&crate::palette::kit(p))
```

4. **Second window (Settings pop-out)** — same pattern with a 42pt macOS / 44pt Windows band:
   `apps/desktop/src/shell/view/settings_window.rs:24-58` (manual `.window_drag()` row there, but
   the main shell uses `WindowTitlebar`).

5. **macOS traffic lights in a sidebar shell** — `rune_kit::shell::SplitView` takes
   `.titlebar_inset(cx.titlebar_inset())`
   (`crates/rune-kit/tests/integration/shell.rs:102`; `Cx::titlebar_inset` at
   `crates/rune-el/src/runtime/cx/window.rs:312-321`).

### B.3 Concrete adoption plan for AppWatch

Current state: `views/main.rs:45-73` draws a 36px `col()` titlebar with **no `.window_drag()`**, no
window controls, while the OS native frame stays on top (the comment at `views/main.rs:43-44`
admits this). `src/main.rs:56` builds `rune::App` without `.titlebar(...)`.

**Step 1 — declare the custom frame** (`rust/appwatch-ui/src/main.rs:56`):

```rust
let mut app = rune::App::new(spec)
    .color_scheme(rune::ColorScheme::System)
    .titlebar(rune::Titlebar::new(36.0)); // AppWatch's band height; 44.0 matches Windows convention
```

On Windows this immediately: removes the native titlebar, keeps resize edges + Aero Snap + snap
layouts + Alt+Space menu, and gives Rune-drawn minimize/maximize/close at the trailing edge
(46pt each, `Titlebar::CAPTION_BUTTON_WIDTH`). No new Cargo features needed — `desktop-shell`
(`Cargo.toml:22`) already provides the native window host.

**Step 2 — render the band** (`rust/appwatch-ui/src/views/main.rs:45-73`, replace `title_bar`):

```rust
use rune_kit::shell::WindowTitlebar;

let title_bar = WindowTitlebar::from_insets(cx.chrome_insets())
    .key("appwatch-titlebar")
    .title(s.t("app.title"))          // or .center(...) for the "title • subtitle" pair
    .fill(t.card)                     // keep current color
    .build(&k);
```

`from_insets` reserves the caption-button width automatically (`titlebar.rs:45-46, 140-143,
208-209`), so the centered title clears the buttons. The band gets drag/zoom/right-click behavior
for free.

**Step 3 (optional) — app menu + trailing controls**: `.leading(...)` for a menu button (Desktop's
`crate::app_menu::button`, titlebar.rs:96), `.trailing(...)` for update-check/settings icon
buttons (`IconButton`, rune-kit export lib.rs:115-116).

**Step 4 (optional) — sidebar shell upgrade**: swap the hand-rolled sidebar + scroll column
(`views/main.rs:76-155`) for `rune_kit::shell::SplitView` with `Sidebar`/`Toolbar`
(`crates/rune-kit/tests/integration/shell.rs:69-104`), passing `.titlebar_inset(cx.titlebar_inset())`
for macOS parity.

**What AppWatch does NOT need to do**: draw or hit-test min/max/close (Rune's Win32 layer does —
`runtime_pods/titlebar.rs:55-66` explains the system answers presses as non-client hits), manage
drag regions manually (`.window_drag()` is inside `WindowTitlebar::build`), or handle maximize
state (Rune tracks it; `Caption::maximized` etc. are internal).

**Risk check**: `App::titlebar` interacts with the tray/`keep_running` flow
(`src/main.rs:90-95`) — window close still routes through the same close path; with caption
buttons Rune draws, Close behaves as a normal window close. Worth one manual test, no code
changes expected.

---

## 4. Section C — High-value components AppWatch lacks

All items below exist at the pinned rev. "Feature" column: what must be added to
`rust/appwatch-ui/Cargo.toml:18` (current features: `shell-layout`, `extra-widgets`, `menu`;
feature list at `crates/rune-kit/Cargo.toml:12-51`). Overlay components (Combobox, Select, Menu,
Tooltip, Toast) build their popup into a `layer: Vec<El>` and must be mounted with
`rune_kit::root(body, layer)` — AppWatch already does this for dialogs
(`views/main.rs:157-160`; documented at `crates/rune-kit-core/src/lib.rs:12-14`).

| Component | Source (rune-kit-core unless noted) | Feature | Where it fits in AppWatch | Effort |
|---|---|---|---|---|
| **Combobox** (virtualized filterable dropdown) | `overlays/combobox.rs`; exports `lib.rs:261-269`; usage `tests/integration/combobox.rs:13-16` | base | Catalog search suggestions (`views/catalog.rs:33-44` currently a plain `rune::text_input`), package-id picker in Add/Edit App (`views/dialogs.rs`), winget id autocomplete. Virtualized popup: 200 options render < 50 rows (`combobox.rs` test :76-80). `ComboboxState` in `AppState`, `.on_choose(...)`. | M |
| **Select** | `overlays/select.rs`; exports `lib.rs:294-300`; usage `tests/integration/select_options.rs:42-50` | base | Update-kind picker + category dropdown in Add/Edit dialog (today plain buttons/`text_input`), Settings language/theme pickers (`views/settings.rs`). `SelectOption::new(id, label).detail(...)`, `SelectAppearance::Field`. Works inside dialogs (`tests/integration/dialog_select.rs:9-16`). | S |
| **context_menu / Menu / MenuItem / Menubar / native_menu_bar** | `overlays/menu/`; exports `lib.rs:277-281`; usage `tests/integration/context_menu.rs:9-16` | `menu` (on) | Right-click on tracked-app rows (`views/tracked_apps.rs`): Check now / Uninstall / Remove / Copy id — via `.on_secondary_press` storing a `PointerPress`. `native_menu_bar` for a Win32 File/Edit/View/Help menu (note: custom-titlebar windows keep the Win32 menubar unattached, `rune-host/src/app/menu.rs:12-13`). | S |
| **Tooltip** | `overlays/overlay.rs`; exports `lib.rs:284-286`; usage `tests/integration/tooltip.rs:20-31` | base | Hover help on status badges, truncated app names, version strings; `Tooltip::new(k).trigger(el).text(&kit, s)` or `.label(...)`. | S |
| **Table** | `containers/table.rs`; exports `lib.rs:106-109`; usage `tests/integration/table.rs:44-62` | **`table` (add)** | Version history (`views/history.rs` — currently stacked cards, :151-153), catalog entries (`views/catalog.rs:221-223`), winget package list (`views/winget.rs`). Virtualized rows, sortable/resizable columns (`TableColumn::new(...).flex(1.0).sortable()`), `Cell::text(...).mono()`, zebra, selection, `on_sort`/`on_open`. `TableState` per view. | M |
| **EditableGrid** | `containers/editable_grid/`; exports `lib.rs:93-99` | `table` | Catalog source editing, TSV import/export of tracked apps (`format_tsv`/`parse_tsv` helpers). | M |
| **Tree / FileTree** | `tree.rs`; exports `lib.rs:398-408` | base | Catalog sources tree, package-tools grouping. Lower priority than Table. | M |
| **TabStrip** | `shell/tab_strip.rs`; exports `lib.rs:339`, `shell/mod.rs:59`; usage `examples/tab_strip.rs:12` | `shell-layout` (on) | App-details tabs (`views/app_details.rs`) — but TabStrip is a heavy drag/tear-out component; for static tabs prefer **SegmentedControl** below. | M |
| **SegmentedControl** | `controls/segmented.rs`; exports `lib.rs:165`; usage `tests/integration/segmented.rs:16` | base | History filters (All/Success/Errors) and view-mode toggle — implemented with rune_kit::SegmentedControl (`views/history.rs`, `views/tracked_apps.rs`); settings sections remain. Sliding indicator included. | S |
| **Collapsible** | `containers/collapsible.rs`; exports `lib.rs:90`; usage `tests/integration/collapsible.rs:19-30` | base | Settings sections (`views/settings.rs`), catalog "add source" form (`views/catalog.rs:232+`), app-details detail rows. `.on_toggle(...)`, trailing controls that don't toggle. | S |
| **Accordion / AccordionItem** | `containers/accordion.rs`; exports `lib.rs:83-84` | `extra-widgets` (on) | Same as Collapsible, multi-section variant. | S |
| **Toast / ToastRegion / ToastStack** | `overlays/toast/`; exports `lib.rs:306-316`; usage `tests/integration/toast.rs:34-36` | base | In-app notifications for check/uninstall results, complementing the OS toasts already posted via rune-notify (`src/main.rs:14-20`). `Toast::new(title, desc).closable().build(&k)` inside `ToastRegion::new().toast(t).build(&k)`; `ToastStack` for queued/auto-dismissing stacks. Desktop's richer Sonner-style stack lives in `opencode-rune/crates/opencode-ui/src/toast/view.rs` (pattern only — old rev, OpenCode-specific). | M |
| **CopyButton** | `controls/copy_button.rs`; exports `lib.rs:120-123`; usage `tests/integration/copy_button.rs:22-29` | `extra-widgets` (on) | Copy package id / repo URL / version in dialogs and details rows. `CopyButton::new(value).bind(&state, ...).build(&k)` with copied-feedback. | S |
| **Keybind** (shortcut chip display) | `containers/keybind.rs`; exports `lib.rs:100-101`; usage `tests/integration/keybind.rs:15-19` | base | Render `["Ctrl","K"]`-style key caps in menus, onboarding (`views/onboarding.rs`), shortcuts help. | S |
| **ShortcutRecorder** | `controls/shortcut_recorder.rs`; exports `lib.rs:166-170`; `examples/shortcut_recorder.rs` | `extra-widgets` (on) | Future Settings → keyboard shortcuts page; conflict detection (`shortcut_error_message`). | M |
| **Spinner / Loader / Skeleton** | `feedback.rs:30,107,544`; exports `lib.rs:191,194-195` | base | Loading states during catalog refresh / update checks / winget scan — replaces the "…" text (`views/main.rs:110-125`) and fake 50% bar (`views/updates.rs:102`). | S |
| **TextInput / TextField / TextArea** | `controls/text_input/`; exports `lib.rs:173-175` | base | Replace hand-styled `rune::text_input` (`views/catalog.rs:33-44`, `ui::style_input` `ui.rs:278-287`): placeholder, focus ring, edit hooks, read-only mode (`tests/integration/text_input_read_only.rs`). | S |
| **Checkbox / RadioGroup / RadioItem** | `controls/checkbox.rs`, `controls/radio.rs`; exports `lib.rs:117,160-162` | base | Multi-select in catalog/source dialogs, settings radios (theme, language). | S |
| **Slider / RangeSlider / NumberField** | `controls/slider.rs`, `controls/range_slider.rs`, `controls/number_field/`; exports `lib.rs:171,163-164,148-159` | RangeSlider: `extra-widgets` (on) | Settings numeric values (check interval, retry count); `NumberField` codecs (`Int64Codec`, `Uint64Codec`, `FixedDecimalCodec`). | S |
| **DatePicker / DateTimeField / TimeField** | `controls/date_picker/`, `controls/time_field/`; exports `lib.rs:124-141,176-190` | base | History date-range filter (`views/history.rs` currently filters by text only). | M |
| **ImageZoom / Preview / Stage** | `image_zoom/`; exports `lib.rs:208-212`; `tests/integration/image_zoom.rs` | base | App-icon / screenshot preview in app details. | M |
| **HoverCard** | `overlays/hover_card.rs`; exports `lib.rs:276`; `tests/integration/hover_card.rs` | base | Hover a monogram/icon → app info card (name, version, source). | M |
| **Markdown** | `markdown/`; exports `lib.rs:213-219`; `examples/markdown_math.rs` | **`markdown` (add)** + `syntax` for code fences | Release notes rendering in history (`views/history.rs:198-207` — plain text cut at 280 chars) and app details. Tables, task lists, links, code highlighting built in. | M |
| **Diff** | `diff/` (pub mod, `lib.rs:27`); `tests/integration/diff.rs`, `examples/diff.rs` | base | Changelog version-to-version diff view in history/app details. | M |
| **List / ListItem / ListRow** | `containers/list.rs`, `list_row.rs`; exports `lib.rs:102-104` | base | Structured rows where Table is overkill (settings sub-lists). Keyboard nav tests: `tests/integration/list_keyboard.rs`. | S |
| **ScrollBar / ScrollOverflow** | `scroll_bar.rs`, `scroll_overflow.rs`; exports `lib.rs:325-328` | base | Styled scrollbars for the content pane / history list. | S |
| **Drawer / Sheet** | `overlays/drawer.rs`, `overlays/sheet.rs`; exports `lib.rs:271-275,301-305` | `extra-widgets` (on) | Side drawer for app quick-details; bottom sheet on narrow windows. | M |
| **Sidebar / SidebarSection / SidebarRow / SplitView / Toolbar / Page / MasterDetail / NavigationStack** | `shell/`; exports `lib.rs:329-337`; usage `tests/integration/shell.rs:69-104` | `shell-layout` (on) | **The shell upgrade (Section B.3 step 4)**: resizable/collapsible sidebar with selection, subtitles, rename-in-place, virtual rows, `is_sidebar_toggle` shortcut; `SplitView` + `Toolbar` for the content area. | M |
| **Command palette / search** | `search.rs` (pub mod, `lib.rs:49`) | base | Global "find app / jump to page" (future). OpenCode Desktop's ⌘K is plugin-driven; anomaly-rune-ui's `CommandPalette` is rev-bump-only. | L |

**i18n note**: AppWatch has its own localization layer (`src/localization.rs`, `s.t(key)`);
`rune-i18n` exists in the repo (`crates/rune-i18n`) but there is no reason to switch — kit
components take label strings, so localized text flows in unchanged. RTL: kit components support
`Direction` (badge.rs:193, titlebar.rs:128-136) if Russian/Arabic layouts ever matter.

---

## 5. Section D — Design tokens / theming

### D.1 What AppWatch uses today

- `rune::tok::Theme` — `crates/rune-core/src/tok.rs:209-227`: `bg, card, card_border, text,
  text_secondary, separator, control_track, control_off, indicator, knob, hover, press, shadow,
  shadow_soft, edge, knob_shadow`. Built by `tok::theme(dark)` (tok.rs:229-269, OKLCH-derived).
- `rune::tok::accent(i, dark)` — tok.rs:273-283; 6 accents `ACCENT_NAMES = ["blue","purple","pink",
  "orange","green","graphite"]` (tok.rs:271). AppWatch maps statuses onto these indices
  (`ui.rs:159-163, 325-333`) — brittle: "success = accent(4)" breaks if the palette changes.
- `rune::tok::type_` — tok.rs:194-201: `BODY 13/400`, `LABEL 12/500`, `SECTION 11.5/600`,
  `TITLE 13/600`, `MONO_CAPTION 12/500`. AppWatch adds its own `PAGE_TITLE 22/700`, `CARD_TITLE
  15/600`, `CAPTION 11.5/400` (`ui.rs:9-15`).
- `rune_kit::Kit::neutral(is_dark)` (`crates/rune-kit-core/src/tokens/neutral.rs:17`) for buttons
  (`ui.rs:18-20`) — the neutral fallback theme, not the OpenCode one.

### D.2 The upgrade path at the pinned rev: `rune-theme-opencode`

The Rune repo ships the **full OpenCode design language as a theme crate** at the same rev:
`themes/opencode/` (workspace path dep, root `Cargo.toml:309`). AppWatch can depend on it via git:

```toml
rune-theme-opencode = { git = "https://github.com/anomalyco/rune", rev = "591bc516d500b169855c176a50eab40f38c11dec" }
```

What it provides (`themes/opencode/src/lib.rs`):

- `kit(dark) -> Kit` (lib.rs:5-12 doc example) — the complete semantic kit: palette, light/dark
  token sets from `assets/theme.json` (lib.rs:75), computed shadows, radii, type roles, motion,
  elevation. This is the theme OpenCode Desktop's components actually render with; `Kit::neutral`
  is the bare fallback.
- Fonts: **Inter Variable** + **IBM Plex Mono** embedded (lib.rs:70-72) — AppWatch currently
  renders with Rune's built-in Inter (`AppSpec` default families, `rune-host/src/app/spec.rs:71`).
- Icon catalogs: `icons` (UI glyph set), `file_icons`, `provider_icons`, `tree_icons`,
  `app_icons` (lib.rs:16-24) — vector replacements for the emoji in stat cards (Section A.6).
- Semantic status colors that kit badges read: `c.success.{bg,fg,border}`, `c.warning.*`,
  `c.danger.*`, `c.bg_accent`, `c.text_contrast` etc. (used at `containers/badge.rs:260-270`) —
  replaces AppWatch's `accent(index)` status mapping (`ui.rs:159-163, 325-333`) with role-based
  colors.

### D.3 Kit token schema (what components read)

`Kit` and friends are exported at `crates/rune-kit-core/src/lib.rs:366-397`: `Kit`, `Palette`,
`Radius` (xs…xl), `Type`, `TextRoles`/`TextRole`, `Motion`, `Elevation`, `Glyphs`, `StateColors`,
`Metrics`/`BySize` (per-component metrics), `KitExt`/`KitExtensions`, `KitTheme`/`KitCx`/`KitEnv`
(`tokens/theme.rs:20-67`), `TEXT_SCALES`, `legible()`/`legible_on_all()` contrast helpers
(`tokens/legible.rs`).

`KitEnv::of(cx)` (theme.rs:57-67) reads the *real* system environment: `cx.system_dark()`,
`srgb_blend`, **`cx.system_increased_contrast()`**, `cx.accent()`, **`cx.system_text_scale()`**,
hour cycle, touch controls. Adopting `KitCx`/`KitEnv` gives AppWatch OS accessibility integration
(increased contrast, text scaling) for free — today `ui::appearance()` (`ui.rs:23-26`) only knows
dark/light.

Concrete token adoptions for AppWatch without any new dependency:

| AppWatch hardcoded | Kit token |
|---|---|
| radius `12.0` / `8.0` / `10.0` (ui.rs:94, 213, 256, 283) | `k.radius.lg` / `k.radius.md` / `k.radius.sm` |
| `CARD_TITLE 15/600`, `CAPTION 11.5/400`, `SECTION 13/600` (ui.rs:11-15) | `k.ty.body_medium`, `k.ty.small`, `k.ty.ui_medium` (kit usage e.g. badge.rs:207, feedback.rs:273) |
| `t.control_track` fills for chips/inputs (ui.rs:169, 257, 280) | `k.c.layer_02` / `k.c.layer_03` / `k.c.surface_base` |
| `accent(0..4)` status colors (ui.rs:159-163, 325-333) | `k.c.success.*` / `k.c.warning.*` / `k.c.danger.*` / `k.c.bg_accent` |
| `t_is_dark_hint()` luminance heuristic (ui.rs:178-181) | `kit.dark` / `KitEnv::of(cx).dark` |

### D.4 anomaly-rune-ui tokens (rev-bump only — Section E)

`anomaly-rune-ui/crates/anomaly-rune-ui/src/theme.rs`: `Tone` enum (theme.rs:324-332: Muted,
Neutral, Accent, Success, Warning, Danger), `Paint` (theme.rs:351-382: kit + density rails +
device hairline + reduced-motion), `DensityProfile` Utility/Vault/Workspace (theme.rs:30-38),
`Radii` xs–xl (theme.rs:79-100), `Metrics` rails (theme.rs:106-120), optical tracking constants
(theme.rs:334-344), and a type scale (`title()/label()/row_title()/strong()/description()/meta()/
tag()`, theme.rs:398-429). Its status colors build on `rune-theme-opencode` underneath
(theme.rs:1-7: "The neutral palette, type, elevation and fonts are OpenCode's"). If AppWatch ever
bumps the rev, this is the design layer to adopt for settings rows, pills, and empty states.

---

## 6. Section E — Not applicable / requires rev bump

### E.1 anomaly-rune-ui components (rev bump required)

Repo: `anomaly-rune-ui` (cloned to `C:\Users\dexox\AppData\Local\Temp\opencode\research\anomaly-rune-ui`).
Pins rune `fe9b5cfd` (2026-12-23) — **300 commits ahead of AppWatch's pin** — and states it is
"Git-pinned only and never published; it breaks freely while it settles"
(`crates/anomaly-rune-ui/src/lib.rs:10-11`). MIT licensed, workspace = crate + showcase app.

Component inventory (`crates/anomaly-rune-ui/src/lib.rs:25-171`), with AppWatch relevance:

| Component | Path | AppWatch relevance |
|---|---|---|
| `StatusPill` / `PillColors` | `status_pill.rs` | Prettier badge/pill with tone wash + dot; overlaps kit `Badge` (available now) |
| `SettingsRow` / `SettingsCard` / `SettingsSection` / `SettingsDisclosure` / `SettingsShell` / `SettingsSelect` / `NavItem` | `settings.rs` (SettingsRow::switch at settings.rs:137) | **Full settings-page system** — would replace `views/settings.rs` wholesale; the strongest reason to consider the bump |
| `EmptyState` | `empty_state.rs` | Replaces hand-rolled empty cards (`views/catalog.rs:203-220`, `views/history.rs:124-149`) |
| `FactRow` / `SecretRow` / `OtpRow` | `fact_row.rs` | Secret/OTP display (not AppWatch's domain) |
| `CommandPalette` / `PaletteItem` / `palette_trigger` | `palette.rs` | ⌘K-style global search (future) |
| `ConfirmButton` | `confirm_button.rs` | Armed-then-confirm destructive actions (uninstall/remove) |
| `ActionMenu` / `MenuItem` | `menu.rs` | Row action menus |
| `Picker` / `PickerOption` | `picker.rs` | List picker |
| `ModalPanel` / `ModalSheet` | `modal.rs` | Modal chrome (kit `Dialog` already covers this) |
| `Wizard` / `StepIndicator` / `DropZone` | `wizard.rs` | Onboarding flow (`views/onboarding.rs`) |
| `AboutPane` / `app_mark` / `UpdateStatus` / `Channel` | `about.rs` | About page + app mark (monogram alternative) |
| `Toast` / `ToastHost` / `ToastOverlay` | `toast.rs` | Toast layer (kit Toast available now) |
| `ShortcutRecorder` | `shortcut_recorder.rs` | Duplicate of kit's (extra-widgets, available now) |
| `Segmented` / `Callout` / `CopyButton` / `Button` / `Keycaps` | respective files | Duplicates of kit components |
| `Permissions` / `Decision` / `Color` (CVD/wcag) | respective files | Not AppWatch domain (CVD-safe status palette testing is interesting though) |

**Adoption options** (pick one, all cost more than staying put):

1. **Bump the workspace rune rev** `591bc516 → fe9b5cfd`+ (`Cargo.toml:19,47`) and add
   `anomaly-rune-ui` as a git dependency at a pinned commit. Cost: re-validate the 300-commit
   delta (rune is pre-1.0 and breaks freely), plus anomaly-rune-ui itself "breaks freely".
2. **Vendor selected components** (e.g. `empty_state.rs`, `settings.rs` rows) into
   `appwatch-ui/src/components/`, adapted to the pinned rev's rune-kit API. MIT license permits
   this; cost is ongoing drift.
3. **Stay and copy patterns**: the token/density ideas (Section D.4) can be approximated at the
   pinned rev with `rune-theme-opencode` + kit metrics. **Recommended for now.**

### E.2 OpenCode Desktop's `opencode-ui` crate (not applicable as dependency)

`opencode-rune/crates/opencode-ui/src/lib.rs:1-42` — palette/themes/style/dialog/focus/scroller/
odometer/sheet/popover/keymap/widgets/panel_chrome/popup/toast. Pinned to the *older* rune rev
`d1bc8097` (opencode-rune `Cargo.toml:80-94`) and saturated with OpenCode domain concerns
(`model_paint.rs`, `provider_mark.rs`, `terminal_font.rs`, `prompt_history.rs`, `secret_bar.rs`).
Use it as a **pattern reference only** (toast view: `crates/opencode-ui/src/toast/view.rs`;
dialog sizing: `dialog.rs`; focus ring: `focus.rs`). Everything generic in it has a pinned-rev
rune-kit equivalent (Section C).

### E.3 Rune-kit features not yet enabled (available at the pinned rev — flag flips, no bump)

`crates/rune-kit/Cargo.toml:37-51`: `ansi-log`, `chart`, `code-editor`, `markdown`, `mermaid`,
`math`, `media-viewer`, `node-graph`, `number-pad`, `sortable` (drag-reorder lists — nice for
catalog source ordering), `swipe-row` (swipe actions on rows — mobile-style), `table` (Section C),
`timeline`, `wheel-picker`, `zoom-pan`, `syntax`, `serde`, `studio`. AppWatch's current three
(`shell-layout`, `extra-widgets`, `menu`) + `table` + `markdown` would cover everything this doc
recommends.

### E.4 Things checked and confirmed NOT missing

- `TabOrientation`, `TabOverflow`, `TabBreak`, `TabItemStatus` — present at pinned rev
  (`crates/rune-kit-core/src/shell/mod.rs:59`), i.e. the Desktop's tab-strip titlebar code
  (titlebar.rs:149, 165, 272) would compile against AppWatch's rev if tabs are ever adopted.
- `rune::TitlebarAction`, `Tx::minimize()`, `Tx::toggle_maximized()` — referenced by
  `rune-el/src/window/titlebar.rs:58-61`; available for apps that draw their own window controls
  (`.controls(false)`).
- Overlay `root()` mounting — `rune_kit::root` (`lib.rs:324`), already used by AppWatch
  (`views/main.rs:160`).

---

## 7. Sources cited

### AppWatch-Rust (read-only inspection)
- `Cargo.toml` (workspace root) — rune rev + features (lines 18-47)
- `rust/appwatch-ui/Cargo.toml` — rune-kit features (line 18)
- `rust/appwatch-ui/src/main.rs` — App bootstrap, no `App::titlebar` (lines 37-97)
- `rust/appwatch-ui/src/views/main.rs` — custom titlebar (45-73), sidebar (76-126), scroll (129-139), overlay root (157-160)
- `rust/appwatch-ui/src/components/ui.rs` — switch_toggle (35-80), modern_card (83-109), progress_bar (112-150), badge (153-175), t_is_dark_hint (178-181), Divider (193-198), stat_card (201-234), monogram (246-264), style_input (278-287), status_badge_variant (312-322), status_color (325-333), metric_chip (401-409)
- `rust/appwatch-ui/src/views/settings.rs` (20, 33), `updates.rs` (80-83, 102, 157, 178), `tracked_apps.rs` (351, 564-571, 623), `catalog.rs` (33-44, 104-120, 194-197, 203-220, 253-254, 410), `history.rs` (118-119, 151-153, 189, 198-207), `winget.rs` (76-82, 249, 321-322), `package_tools.rs` (45, 91), `about.rs` (33, 138, 149), `app_details.rs` (252, 288, 514), `dialogs.rs` (8, 21-27)
- `rust/appwatch-ui/src/theme.rs` — theme service (whole file)

### Rune framework @ `591bc516d500b169855c176a50eab40f38c11dec` (local checkout `C:\Users\dexox\.cargo\git\checkouts\rune-c9b805e9ed8a3730\591bc51`)
- `crates/rune-kit/src/lib.rs` — facade re-export (12)
- `crates/rune-kit/Cargo.toml` — feature matrix (12-51)
- `crates/rune-kit-core/src/lib.rs` — canonical exports (68-415), overlay/root docs (12-14)
- `crates/rune-kit-core/src/containers/badge.rs` — Badge (7-328), Divider (331-352)
- `crates/rune-kit-core/src/containers/card.rs` — Card (8-100)
- `crates/rune-kit-core/src/controls/switch.rs` — Switch (8-120)
- `crates/rune-kit-core/src/feedback.rs` — Progress (201-305), ProgressCircle (339-395), Spinner (30), Loader (107), Skeleton (544)
- `crates/rune-kit-core/src/shell/titlebar.rs` — WindowTitlebar (19-217)
- `crates/rune-kit-core/src/shell/mod.rs` — tab_strip exports (59)
- `crates/rune-kit-core/src/tokens/neutral.rs` — `Kit::neutral` (17)
- `crates/rune-kit-core/src/tokens/theme.rs` — KitEnv/KitCx/KitTheme (20-100)
- `crates/rune-kit-core/src/tokens/glyphs.rs` — glyph statics (9-76)
- `crates/rune-kit/tests/integration/` — combobox.rs (13-16, 76-80), select_options.rs (42-50), context_menu.rs (9-16), tooltip.rs (20-31), table.rs (44-62), collapsible.rs (19-30), toast.rs (34-36), copy_button.rs (22-29), keybind.rs (15-19), segmented.rs (16), shell.rs (69-104, 102), dialog_select.rs (9-16, 48-50)
- `crates/rune-kit/examples/tab_strip.rs` (12)
- `crates/rune-el/src/runtime/cx/window.rs` — `titlebar_inset` (312-321), `chrome_insets` (322-331)
- `crates/rune-el/src/window/titlebar.rs` — Titlebar (32-120), ChromeInsets (148-202), Windows behavior (9-12)
- `crates/rune-el/src/chrome.rs` — Chrome (7-24)
- `crates/rune-el/src/runtime_pods/titlebar.rs` — CaptionButton/Caption/CaptionState (10-254)
- `crates/rune-el/src/runtime/cx.rs` — `titlebar_height` (341)
- `crates/rune-runtime/src/runtime/input/titlebar/chrome.rs` (17), `crates/rune-runtime/src/runtime/input/api/surfaces.rs` (81-82)
- `crates/rune-host/src/app.rs` — App chrome/titlebar fields (143-146)
- `crates/rune-host/src/app/spec.rs` — AppSpec (9-76)
- `crates/rune-host/src/app/options/window_policy.rs` — `titlebar` setter (130-135)
- `crates/rune-host/src/window/surface/win.rs` — `titlebar_action` (661)
- `crates/rune-host/src/app/menu.rs` — menu bar vs custom titlebar (12-13)
- `crates/rune-core/src/tok.rs` — type_ (194-201), Theme (209-227), theme() (229-269), ACCENT_NAMES/accent (271-283)
- `themes/opencode/src/lib.rs` — rune-theme-opencode kit/fonts/THEME (1-80)

### OpenCode Desktop @ `015fd91` (clone `C:\Users\dexox\AppData\Local\Temp\opencode\research\opencode-rune`)
- `Cargo.toml` — rune rev `d1bc8097` pin (80-94)
- `apps/desktop/src/lib.rs` — `.titlebar(Titlebar::new(TITLEBAR_H))` + `.chrome(...)` (471-476)
- `apps/desktop/src/shell/view/chrome.rs` — TITLEBAR_H (23), titlebar_height (74-76), mac_titlebar (83-89), set_chrome (120-139), caption_color (226-228)
- `apps/desktop/src/shell/view/mod.rs` — set_chrome call (187), cx.set_titlebar (194-197)
- `apps/desktop/src/shell/view/titlebar.rs` — titlebar() composition (78-179), leading_pad (185-194)
- `apps/desktop/src/shell/view/settings_window.rs` — popped-out settings titlebar (24-58)
- `crates/opencode-ui/src/lib.rs` — module inventory (1-42)
- `crates/opencode-ui/src/toast/view.rs` — Sonner-style toast stack (1-50)

### anomaly-rune-ui @ clone `C:\Users\dexox\AppData\Local\Temp\opencode\research\anomaly-rune-ui`
- `Cargo.toml` — rune rev `fe9b5cfd` pin (workspace.dependencies)
- `crates/anomaly-rune-ui/src/lib.rs` — module/component inventory (1-171), "never published" (10-11)
- `crates/anomaly-rune-ui/src/theme.rs` — DensityProfile (30-38), Radii (79-100), Metrics (106-120), Tone (324-332), Paint (351-429)
- `crates/anomaly-rune-ui/src/status_pill.rs` — StatusPill (1-100)
- `crates/anomaly-rune-ui/src/settings.rs` — SettingsRow::switch (137)

### Rev-relationship verification
- `git -C C:\Users\dexox\.cargo\git\db\rune-c9b805e9ed8a3730 log/merge-base/rev-list` — dates and ancestry of `d1bc8097` (2026-12-13, ancestor), `591bc516` (2026-12-22, baseline), `fe9b5cfd` (2026-12-23, descendant +300).