//! Shared UI building blocks for AppWatch views (rune-kit buttons, fields, cards).

use crate::AppState;
use appwatch_core::models::{AppCategory, UpdateStatus};
use rune::{Cx, El, Icon, TextStyle, col, row, text};
use rune_kit::{
    Badge as KitBadge, BadgeVariant as KitBadgeVariant, Button, ButtonVariant,
    Divider as KitDivider, Kit, Progress as KitProgress,
};

/// Kit badge variants re-exported for views (`ui::BadgeVariant::Success` etc.).
pub use rune_kit::BadgeVariant;

/// Large page title — AppWatch's own display scale. The pinned OpenCode
/// theme has no 22 pt kit role, so this stays a local constant.
pub const PAGE_TITLE: TextStyle = TextStyle::new(22.0, 700.0);
/// Card / row title — exact mirror of the kit role `Kit.ty.body_medium`
/// (Inter 14/500, line 21) from the pinned OpenCode theme.
pub const CARD_TITLE: TextStyle = TextStyle::new(14.0, 500.0).lh(21.0);
/// Small caption — exact mirror of `Kit.ty.small` (Inter 11/440, line 12,
/// tracking 0.05).
pub const CAPTION: TextStyle = TextStyle::new(11.0, 440.0).lh(12.0).tracking(0.05);
/// Section heading — exact mirror of `Kit.ty.ui_medium` (Inter 13/530, line
/// 20, tracking -0.04).
pub const SECTION: TextStyle = TextStyle::new(13.0, 530.0).lh(20.0).tracking(-0.04);

/// The OpenCode design-language kit for the active appearance (same pinned
/// rev as rune-kit): semantic palette, status colors (success/warning/danger
/// surfaces that kit Badge/Progress read), type roles, radii, elevation and
/// motion. `Kit::neutral` was the bare fallback; this is the theme OpenCode
/// Desktop's components render with.
///
/// The standard kit — views under an active «Windows 11 Style» must use
/// [`kit_for`] instead so the translucent Fluent tokens paint.
pub fn kit(is_dark: bool) -> Kit {
    rune_theme_opencode::kit(is_dark).clone()
}

/// Whether the «Windows 11 Style» palette is live this frame: the persisted
/// flag AND the OS having actually activated the backdrop. `cx.window_backdrop()`
/// never flips optimistically — it reports what DWM accepted — so on Windows 10,
/// WARP, the CPU painter or a refused attribute the standard opaque theme stays
/// on its own (the safe fallback).
pub fn win11_active(s: &AppState, cx: &Cx<AppState>) -> bool {
    s.win11_style && cx.window_backdrop().is_active()
}

/// The kit for one view frame: the Win11 «layer on Mica» kit while the style is
/// active, the standard OpenCode kit otherwise. Takes `s`/`cx` because the gate
/// reads the live backdrop state.
pub fn kit_for(s: &AppState, cx: &Cx<AppState>, is_dark: bool) -> Kit {
    if win11_active(s, cx) {
        crate::win11::kit(is_dark).clone()
    } else {
        kit(is_dark)
    }
}

/// Resolve the active appearance and color theme.
///
/// Under an active «Windows 11 Style» the theme carries the translucent Fluent
/// surfaces ([`crate::win11::theme`]); every other case is the standard opaque
/// theme. The window shell (titlebar, sidebar, content column) paints the
/// ground/panel explicitly — see [`crate::win11::ground`] /
/// [`crate::win11::panel_wash`].
pub fn appearance(s: &AppState, cx: &Cx<AppState>) -> (bool, rune::tok::Theme) {
    let is_dark = s.is_dark(cx);
    let t = if win11_active(s, cx) {
        crate::win11::theme(is_dark)
    } else {
        rune::tok::theme(is_dark)
    };
    (is_dark, t)
}

/// Styled button.
pub fn button(label: impl Into<String>, variant: ButtonVariant) -> Button {
    Button::new(label).variant(variant)
}

/// OpenCode-style compact switch (mirrors `features/settings/src/rows.rs::switch` in OpenCode
/// desktop): the `.web()` variant of `rune_kit::Switch` — 24×16 track, 4 pt corners, 12 pt thumb —
/// with the 4 pt padding a settings row gives it. The accessible name stays on the control
/// itself. `f` runs on every toggle (dispatch a `HostCommand` or mutate state directly).
pub fn switch(
    k: &rune_kit::Kit,
    key: &str,
    label: &str,
    on: bool,
    f: impl Fn(&mut AppState) + 'static,
) -> El {
    rune_kit::Switch::new(on)
        .web()
        .label(label.to_string())
        .hide_label()
        .on_toggle(f)
        .build(k)
        .key(key)
        .padding(4.0)
}

/// [`switch`] with `Tx` access — for toggles that must reach the window itself
/// (the «Windows 11 Style» hot-toggle writes the DWM backdrop attribute through
/// `Tx::set_window_backdrop`). Like [`switch`], the callback flips the state
/// itself on every press.
pub fn switch_tx(
    k: &rune_kit::Kit,
    key: &str,
    label: &str,
    on: bool,
    f: impl Fn(&mut AppState, &mut rune::Tx) + 'static,
) -> El {
    rune_kit::Switch::new(on)
        .web()
        .label(label.to_string())
        .hide_label()
        .on_toggle_tx(f)
        .build(k)
        .key(key)
        .padding(4.0)
}

/// Modern card component with optional header and actions.
pub fn modern_card(t: &rune::tok::Theme, title: Option<&str>, children: Vec<El>) -> El {
    // Radius matches the OpenCode theme's largest kit stop (`k.radius.xl` =
    // 10 pt); the old hardcoded 12 pt was outside the design language.
    let mut card = col()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(10.0);

    if let Some(title_text) = title {
        card = card.child(text(title_text).font(CARD_TITLE).color(t.text));
    }

    for child in children {
        card = card.child(child);
    }

    card
}

/// Progress bar — delegates to `rune_kit::Progress`.
///
/// `value` is `0.0..=1.0`; **`None` renders a true indeterminate sweeping bar**
/// (use while an operation's progress is unknown, e.g. "checking updates").
/// Determinate bars show the "{n}%" value automatically.
pub fn progress_bar(k: &Kit, value: Option<f32>, label: Option<&str>) -> El {
    let mut p = KitProgress::new(value);
    if let Some(l) = label {
        p = p.label(l);
    }
    if value.is_some() {
        p = p.show_value();
    }
    p.build(k)
}

/// Badge component for status indicators — delegates to `rune_kit::Badge`
/// (semantic success/warning/danger surfaces, a11y role, truncate/mono extras).
pub fn badge(k: &Kit, text_content: &str, variant: KitBadgeVariant) -> El {
    KitBadge::new(text_content).variant(variant).build(k)
}

/// Indeterminate progress banner shown on a page while [`AppState::is_busy`]
/// — page-level proof that an operation is running. The sidebar footer is
/// the always-on status channel, but it is easy to miss; pages that kick
/// off long work (WinGet batches, installs) mount this instead. Returns
/// `None` when idle so callers can `if let Some(banner) = ...`.
pub fn busy_banner(s: &AppState, k: &Kit) -> Option<El> {
    if !s.is_busy {
        return None;
    }
    let label = s.status_message.clone().unwrap_or_default();
    Some(if label.is_empty() {
        progress_bar(k, None, None)
    } else {
        progress_bar(k, None, Some(&label))
    })
}

/// Divider component — delegates to `rune_kit::Divider` (1pt rule,
/// `k.c.border_base`, role "separator", theme-aware thickness).
pub fn divider(k: &Kit) -> El {
    KitDivider::horizontal().build(k)
}

/// Stat card for displaying metrics. `icon` is a theme SVG glyph (`rune_theme_opencode::icons::*`
/// or `rune_kit::glyphs::*`) drawn at 14 pt — never an emoji, which renders with platform-font
/// metrics and colours foreign to the design language.
pub fn stat_card(
    t: &rune::tok::Theme,
    label: &str,
    value: &str,
    icon: Option<&'static Icon>,
) -> El {
    let mut head = row().items_center().gap(8.0);
    if let Some(i) = icon {
        head = head.child(rune::icon(i, 14.0));
    }
    // grow + min width, NOT w_full: stat cards sit in `flex_wrap` metric rows,
    // and a width:100% item monopolises its line — the whole row used to stack
    // one card per line (vertical waste, empty right halves). With grow the
    // cards share the row and wrap to a grid only when the window is narrow.
    col()
        .grow(1.0)
        .min_w(140.0)
        .padding(12.0)
        .gap(4.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(8.0)
        .child(head.child(text(label).font(CAPTION).color(t.text_secondary)))
        .child(text(value).font(PAGE_TITLE).color(t.text))
}

/// Page header: title and subtitle.
pub fn page_header(t: &rune::tok::Theme, title: String, subtitle: String) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(title).font(PAGE_TITLE).color(t.text))
        .child(text(subtitle).color(t.text_secondary))
}

/// App avatar tile: the app's extracted icon when `refresh_icons` rasterized
/// one, otherwise the letter monogram. Both measure [`crate::ICON_TILE_PT`] so
/// rows do not jump between the two.
pub fn app_avatar(s: &AppState, name: &str, is_dark: bool, t: &rune::tok::Theme) -> El {
    if let Some((w, h, px)) = s.app_icon_pixels.get(name) {
        return col()
            .w(40.0)
            .h(40.0)
            .center()
            .radius(10.0)
            .fill(t.control_track)
            .shrink()
            .child(rune::el().size(*w as f32, *h as f32).pixels(px));
    }
    monogram(name, monogram_accent(s, is_dark), t)
}

/// Accent colour for app-letter monograms: the system accent while the
/// «Windows 11 Style» flag is on (the letter follows the Fluent accent like
/// every other accent role), the standard theme accent otherwise. Gated on the
/// persisted flag alone — the card helpers this runs inside carry no `Cx`, and
/// in the degenerate flag-on-but-backdrop-inactive case (Windows 10, WARP) the
/// user's Windows accent still reads as intentional.
pub fn monogram_accent(s: &AppState, is_dark: bool) -> rune::Color {
    if s.win11_style {
        crate::win11::accent(is_dark)
    } else {
        rune::tok::accent(0, is_dark)
    }
}

/// A monogram tile used as a compact app icon. The letter takes the accent
/// colour ([`monogram_accent`] resolves it per appearance).
pub fn monogram(name: &str, accent: rune::Color, t: &rune::tok::Theme) -> El {
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    col()
        .w(40.0)
        .h(40.0)
        .center()
        .radius(10.0)
        .fill(t.control_track)
        .shrink()
        .child(text(letter).font(TextStyle::new(17.0, 700.0)).color(accent))
}

/// Localized status label for a tracked app's last check status.
pub fn status_key(status: Option<UpdateStatus>) -> &'static str {
    match status {
        Some(UpdateStatus::UpdateAvailable) => "tracked.status_update_available",
        Some(UpdateStatus::UpToDate) => "tracked.status_up_to_date",
        Some(UpdateStatus::Pinned) => "tracked.status_pinned",
        Some(UpdateStatus::Disabled) => "tracked.status_disabled",
        Some(UpdateStatus::Error) => "tracked.status_error",
        Some(UpdateStatus::NoMatchingAsset) => "tracked.status_no_matching_asset",
        None => "tracked.status_unknown",
    }
}

/// Map an update status to a rune-kit badge variant for consistent status colours.
pub fn status_badge_variant(status: Option<UpdateStatus>) -> KitBadgeVariant {
    match status {
        Some(UpdateStatus::UpdateAvailable) => KitBadgeVariant::Accent,
        Some(UpdateStatus::UpToDate) => KitBadgeVariant::Success,
        Some(UpdateStatus::Error) => KitBadgeVariant::Danger,
        Some(UpdateStatus::Pinned) => KitBadgeVariant::Neutral,
        Some(UpdateStatus::Disabled) => KitBadgeVariant::Neutral,
        Some(UpdateStatus::NoMatchingAsset) => KitBadgeVariant::Warning,
        None => KitBadgeVariant::Neutral,
    }
}

/// Ordered category list paired with their localization keys.
///
/// The single source of truth for selectable categories — the old duplicate
/// `CATEGORY_KEYS` constant had drifted (it listed a nonexistent `security`
/// category and omitted `uncategorized`) and was deleted in the P2 audit pass.
pub const CATEGORIES: [(AppCategory, &str); 7] = [
    (AppCategory::SystemUtilities, "tracked.category_utility"),
    (AppCategory::DevToolsAndCli, "tracked.category_development"),
    (AppCategory::Media, "tracked.category_media"),
    (AppCategory::Network, "tracked.category_network"),
    (AppCategory::Productivity, "tracked.category_productivity"),
    (AppCategory::AiAndLlm, "tracked.category_ai"),
    (AppCategory::Uncategorized, "tracked.category_uncategorized"),
];

/// Localized label for a category.
pub fn category_label(s: &AppState, category: AppCategory) -> String {
    let key = CATEGORIES
        .iter()
        .find(|(c, _)| *c == category)
        .map(|(_, k)| *k)
        .unwrap_or("tracked.category_uncategorized");
    s.t(key)
}

/// Localized source origin label for a tracked app.
pub fn source_label(s: &AppState, app: &appwatch_core::models::TrackedApp) -> String {
    use appwatch_core::models::{AppSourceOrigin, UpdateKind};
    if app.source_origin == AppSourceOrigin::LocalInPlace {
        return s.t("tracked.source_inplace");
    }
    if app.source_origin == AppSourceOrigin::GitLab {
        return s.t("tracked.source_gitlab");
    }
    if app.source_origin == AppSourceOrigin::GitVerse {
        return s.t("tracked.source_gitverse");
    }
    match app.update_kind {
        UpdateKind::WingetPackage => s.t("tracked.source_winget"),
        UpdateKind::External => s.t("tracked.source_external"),
        UpdateKind::FeedOrWeb => s.t("tracked.source_feed"),
        _ => s.t("tracked.source_github"),
    }
}

/// Small caption line.
pub fn caption(t: &rune::tok::Theme, s: String) -> El {
    text(s).font(CAPTION).color(t.text_secondary)
}

/// Small pill showing a metric / count — a subtle `rune_kit::Badge`.
pub fn metric_chip(k: &Kit, label: String) -> El {
    KitBadge::new(label)
        .variant(KitBadgeVariant::Subtle)
        .build(k)
}

/// Section heading with secondary color.
pub fn section_title(t: &rune::tok::Theme, s: String) -> El {
    text(s).font(SECTION).color(t.text_secondary)
}

/// Standard empty-state panel: one secondary message in the shared card
/// chrome, with an optional action element below it. Replaces the
/// hand-rolled empty cards that drifted across views (padding/radius copies).
pub fn empty_state(
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    message: &str,
    action: Option<El>,
) -> El {
    let mut card = col()
        .w_full()
        .padding(24.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(k.radius.xl)
        .child(text(message).color(t.text_secondary));
    if let Some(a) = action {
        card = card.child(a);
    }
    card
}

/// Empty state with a strong title, an optional hint and an optional action
/// row (the "no app selected" / "history empty" pattern).
pub fn empty_state_rich(
    t: &rune::tok::Theme,
    k: &rune_kit::Kit,
    title: &str,
    hint: Option<&str>,
    action: Option<El>,
) -> El {
    let mut card = col()
        .w_full()
        .padding(24.0)
        .gap(8.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(k.radius.xl)
        .child(text(title).font(CARD_TITLE).color(t.text));
    if let Some(h) = hint {
        card = card.child(text(h).color(t.text_secondary));
    }
    if let Some(a) = action {
        card = card.child(a);
    }
    card
}
