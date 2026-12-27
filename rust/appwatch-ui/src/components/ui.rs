//! Shared UI building blocks for AppWatch views (rune-kit buttons, fields, cards).

use crate::{AppState, Language};
use appwatch_core::models::{AppCategory, AppTheme, UpdateStatus};
use rune::{Color, Cx, El, TextStyle, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

/// Large page title.
pub const PAGE_TITLE: TextStyle = TextStyle::new(22.0, 700.0);
/// Card / row title.
pub const CARD_TITLE: TextStyle = TextStyle::new(15.0, 600.0);
/// Small caption.
pub const CAPTION: TextStyle = TextStyle::new(11.5, 400.0);
/// Section heading.
pub const SECTION: TextStyle = TextStyle::new(13.0, 600.0);

/// Neutral rune-kit theme for the active appearance.
pub fn kit(is_dark: bool) -> Kit {
    Kit::neutral(is_dark)
}

/// Resolve the active appearance and color theme.
pub fn appearance(s: &AppState, cx: &Cx<AppState>) -> (bool, rune::tok::Theme) {
    let is_dark = s.is_dark(cx);
    (is_dark, rune::tok::theme(is_dark))
}

/// Styled button.
pub fn button(label: impl Into<String>, variant: ButtonVariant, _k: &Kit) -> Button {
    Button::new(label).variant(variant)
}

/// Switch toggle component (replaces On/Off buttons).
/// Creates a modern switch-like toggle with animated state indication.
pub fn switch_toggle(
    label: &str,
    description: &str,
    on: bool,
    t: &rune::tok::Theme,
    _k: &Kit,
    on_press: impl Fn(&mut AppState) + Send + Sync + 'static,
) -> El {
    // Modern switch design: rounded track with sliding thumb
    let track_width = 44.0;
    let track_height = 24.0;
    let thumb_size = 18.0;
    let thumb_offset = if on { track_width - thumb_size - 3.0 } else { 3.0 };
    
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(label).font(rune::tok::type_::BODY).color(t.text))
                .child(text(description).font(CAPTION).color(t.text_secondary)),
        )
        .child(
            // Switch track
            row()
                .w(track_width)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(if on { t.text } else { t.card_border })
                .items_center()
                .px(3.0)
                .child(
                    // Switch thumb
                    row()
                        .w(thumb_size)
                        .h(thumb_size)
                        .radius(thumb_size / 2.0)
                        .fill(t.bg)
                        .ml(thumb_offset - 3.0),
                )
                .on_press(on_press),
        )
}

/// Modern card component with optional header and actions.
pub fn modern_card(
    t: &rune::tok::Theme,
    title: Option<&str>,
    children: Vec<El>,
) -> El {
    let mut card = col()
        .w_full()
        .padding(16.0)
        .gap(12.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0);
    
    if let Some(title_text) = title {
        card = card.child(
            text(title_text)
                .font(CARD_TITLE)
                .color(t.text)
        );
    }
    
    for child in children {
        card = card.child(child);
    }
    
    card
}

/// Progress bar component.
pub fn progress_bar(
    t: &rune::tok::Theme,
    progress: f32, // 0.0 to 1.0
    label: Option<&str>,
) -> El {
    let clamped = progress.clamp(0.0, 1.0);
    
    let mut col = col()
        .w_full()
        .gap(4.0);
    
    if let Some(label_text) = label {
        col = col.child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text(label_text).font(CAPTION).color(t.text_secondary))
                .child(text(format!("{:.0}%", clamped * 100.0)).font(CAPTION).color(t.text_secondary)),
        );
    }
    
    // Background track with proportional foreground bar (w_frac = % of parent).
    col.child(
        row()
            .w_full()
            .h(8.0)
            .radius(4.0)
            .fill(t.control_track)
            .child(
                row()
                    .h(8.0)
                    .radius(4.0)
                    .fill(rune::tok::accent(0, t_is_dark_hint(t)))
                    // Keep a sliver visible at 0% so the track doesn't look broken.
                    .w_frac(clamped.max(0.01)),
            ),
    )
}

/// Badge component for status indicators.
pub fn badge(
    t: &rune::tok::Theme,
    text_content: &str,
    variant: BadgeVariant,
) -> El {
    let color = match variant {
        BadgeVariant::Success => rune::tok::accent(4, t_is_dark_hint(t)),
        BadgeVariant::Error => rune::tok::accent(2, t_is_dark_hint(t)),
        BadgeVariant::Warning => rune::tok::accent(3, t_is_dark_hint(t)),
        BadgeVariant::Info => t.text_secondary,
    };

    row()
        .px(8.0)
        .py(4.0)
        .radius(12.0)
        .fill(t.control_track)
        .child(
            text(text_content)
                .font(CAPTION)
                .color(color),
        )
}

/// Heuristic: dark theme detection from the background's linear-sRGB luminance.
fn t_is_dark_hint(t: &rune::tok::Theme) -> bool {
    // Linear sRGB luminance; dark backgrounds sit well below 0.5.
    t.bg.r * 0.2126 + t.bg.g * 0.7152 + t.bg.b * 0.0722 < 0.5
}

/// Badge variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Success,
    Error,
    Warning,
    Info,
}

/// Divider component.
pub fn divider(t: &rune::tok::Theme) -> El {
    row()
        .w_full()
        .h(1.0)
        .fill(t.card_border)
}

/// Stat card for displaying metrics.
pub fn stat_card(
    t: &rune::tok::Theme,
    label: &str,
    value: &str,
    icon: Option<&str>,
) -> El {
    col()
        .w_full()
        .padding(12.0)
        .gap(4.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(8.0)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(
                    text(icon.unwrap_or("📊"))
                        .font(CARD_TITLE)
                        .color(t.text_secondary),
                )
                .child(
                    text(label)
                        .font(CAPTION)
                        .color(t.text_secondary),
                ),
        )
        .child(
            text(value)
                .font(PAGE_TITLE)
                .color(t.text),
        )
}

/// Page header: title and subtitle.
pub fn page_header(t: &rune::tok::Theme, title: String, subtitle: String) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(title).font(PAGE_TITLE).color(t.text))
        .child(text(subtitle).color(t.text_secondary))
}

/// A monogram tile used as a compact app icon.
pub fn monogram(name: &str, is_dark: bool, t: &rune::tok::Theme) -> El {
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
        .child(
            text(letter)
                .font(TextStyle::new(17.0, 700.0))
                .color(rune::tok::accent(0, is_dark)),
        )
}

/// Card container with border and rounded corners.
pub fn card(t: &rune::tok::Theme) -> El {
    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .fill(t.card)
        .border(1.0, t.card_border)
        .radius(12.0)
}

/// Text input styling shared by all form fields.
pub fn style_input(e: El, t: &rune::tok::Theme) -> El {
    e.w_full()
        .fill(t.control_track)
        .border(1.0, t.card_border)
        .focus_border(rune::tok::accent(0, true))
        .radius(8.0)
        .px(10.0)
        .h(36.0)
        .color(t.text)
}

/// A labeled single-line form field.
pub fn labeled_input(label: String, input: El, t: &rune::tok::Theme) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(label).font(CAPTION).color(t.text_secondary))
        .child(input)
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

/// Map an update status to a badge variant for consistent status colours.
pub fn status_badge_variant(status: Option<UpdateStatus>) -> BadgeVariant {
    match status {
        Some(UpdateStatus::UpdateAvailable) => BadgeVariant::Info,
        Some(UpdateStatus::UpToDate) => BadgeVariant::Success,
        Some(UpdateStatus::Error) => BadgeVariant::Error,
        Some(UpdateStatus::Pinned) => BadgeVariant::Warning,
        Some(UpdateStatus::Disabled) => BadgeVariant::Warning,
        Some(UpdateStatus::NoMatchingAsset) => BadgeVariant::Warning,
        None => BadgeVariant::Info,
    }
}

/// Status colour: orange for updates, green for up to date, red for errors, purple for pinned.
pub fn status_color(status: Option<UpdateStatus>, is_dark: bool, t: &rune::tok::Theme) -> Color {
    match status {
        Some(UpdateStatus::UpdateAvailable) => rune::tok::accent(3, is_dark),
        Some(UpdateStatus::UpToDate) => rune::tok::accent(4, is_dark),
        Some(UpdateStatus::Error) => rune::tok::accent(2, is_dark),
        Some(UpdateStatus::Pinned) => rune::tok::accent(1, is_dark),
        _ => t.text_secondary,
    }
}

/// Category keys selectable in the Add/Edit App dialog and catalog filter.
pub const CATEGORY_KEYS: [&str; 7] = [
    "tracked.category_utility",
    "tracked.category_development",
    "tracked.category_media",
    "tracked.category_network",
    "tracked.category_productivity",
    "tracked.category_ai",
    "tracked.category_security",
];

/// Ordered category list paired with their localization keys.
pub const CATEGORIES: [(AppCategory, &str); 7] = [
    (AppCategory::SystemUtilities, "tracked.category_utility"),
    (AppCategory::DevToolsAndCli, "tracked.category_development"),
    (AppCategory::Media, "tracked.category_media"),
    (AppCategory::Network, "tracked.category_network"),
    (AppCategory::Productivity, "tracked.category_productivity"),
    (AppCategory::AiAndLlm, "tracked.category_ai"),
    (AppCategory::Uncategorized, "tracked.category_security"),
];

/// Localized label for a category.
pub fn category_label(s: &AppState, category: AppCategory) -> String {
    let key = CATEGORIES
        .iter()
        .find(|(c, _)| *c == category)
        .map(|(_, k)| *k)
        .unwrap_or("tracked.category_security");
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

/// Text for the language label used in Settings.
pub fn language_name(lang: Language, s: &AppState) -> String {
    match lang {
        Language::English => s.t("language.english"),
        Language::Russian => "Русский".to_string(),
    }
}

/// Small caption line.
pub fn caption(t: &rune::tok::Theme, s: String) -> El {
    text(s).font(CAPTION).color(t.text_secondary)
}

/// Small pill showing a metric / count.
pub fn metric_chip(label: String, t: &rune::tok::Theme) -> El {
    text(label)
        .font(CAPTION)
        .color(t.text_secondary)
        .fill(t.control_track)
        .radius(10.0)
        .px(8.0)
        .py(3.0)
}

/// A horizontal row of buttons/spacers.
pub fn bar() -> El {
    row().w_full().gap(8.0).items_center()
}

/// Section heading with secondary color.
pub fn section_title(t: &rune::tok::Theme, s: String) -> El {
    text(s).font(SECTION).color(t.text_secondary)
}

/// Effective theme helper for views that only received `cx`.
pub fn is_dark_now(s: &AppState, cx: &Cx<AppState>) -> bool {
    match s.theme {
        AppTheme::System => s.system_dark.unwrap_or_else(|| cx.system_dark()),
        AppTheme::Dark => true,
        AppTheme::Light => false,
    }
}
