//! Windows 11 (Fluent / Mica) appearance.
//!
//! The «Windows 11 Style» setting asks Rune for the whole-window system backdrop
//! ([`rune::WindowBackdrop::Mica`] — the documented `DWMWA_SYSTEMBACKDROP_TYPE`
//! attribute on Windows 11 build 22621+). Rune owns the whole platform half: the
//! transparent DirectComposition swap chain (`WS_EX_NOREDIRECTIONBITMAP` +
//! `DxgiFromVisual`, premultiplied alpha), the DWM attribute writes (backdrop,
//! `DWMWA_USE_IMMERSIVE_DARK_MODE` re-synced on every theme change, corner/NC
//! policy), and the safe fallback — on Windows 10, WARP, the CPU painter or a
//! refused attribute, [`Cx::window_backdrop`](rune::Cx) stays [`None`](rune::WindowBackdrop::None)
//! and this module's palettes are simply not used.
//!
//! This module is the app half: the Fluent surface palette. [`paint`] swaps the
//! kit's surface tokens for the «layer on Mica» values (a whisper of white for
//! the window ground, a thin veil for the content panel, the system accent for
//! every accent role), [`theme`] maps the same values onto [`rune::tok::Theme`]
//! for the app's own surfaces, [`ground`]/[`panel_wash`] feed the shell's
//! explicit fills (titlebar, sidebar, content column), and [`accent`] reads the
//! user's Windows accent colour from `HKCU\Software\Microsoft\Windows\DWM\AccentColor`
//! (DWORD `0xAABBGGRR`) with the Fluent fallbacks `#60CDFF` (dark) / `#005FB8`
//! (light).
//!
//! The palettes are pure data — safe on every target — but the backdrop itself
//! only activates on Windows, so the view gates them on
//! `cx.window_backdrop().is_active()`.
//!
//! Architecture note (ZYD-0003 parity): the startup request (`App::window_backdrop`
//! at window creation) and the Settings hot-toggle (`Tx::set_window_backdrop`)
//! both go through [`requested_backdrop`] so the two paths can never drift apart.

use rune::Color;
use rune::tok;
use rune_kit::Kit;
use std::sync::OnceLock;

// ---------------------------------------------------------------------------
// Surface palette (the Fluent token table, sRGB-authored; the window blends in
// sRGB by default, so the colours composite exactly as written).
// ---------------------------------------------------------------------------

/// Window ground: the titlebar band, the sidebar and the recessed ground around
/// the content panel — a whisper of white over Mica (dark), a soft white wash
/// (light).
pub fn ground(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.03)
    } else {
        Color::WHITE.alpha(0.40)
    }
}

/// The content panel's wash: a thin veil that lets the window material read
/// through the content area — the Win11 pattern of the material behind the
/// whole window with solid cards on top. A dense fill here hid the material
/// almost completely (the first ZYD feedback: «the effect applied to the
/// window backdrop, not the app»).
pub fn panel_wash(dark: bool) -> Color {
    if dark {
        Color::BLACK.alpha(0.15)
    } else {
        // Light keeps the dense paper: the light-mode segmented pill reads
        // `bg_base` directly and needs an opaque-ish ground.
        Color::WHITE.alpha(0.75)
    }
}

/// The card capsule's fill under the style: the app's own card components
/// ([`crate::components::ui::modern_card`] via [`tok::Theme::card`]). A lifted,
/// nearly opaque charcoal capsule — a clear step above the panel veil so cards
/// read as raised solids on the material (the Win11 hierarchy: material under
/// the whole window, dense cards on top), keeping a breath of translucency so
/// the material still lives under the content. Light: the kit's own paper
/// capsule, where the hierarchy is already correct. (Parity with ZYD's
/// «Изменение 3»: the old dense 72% charcoal read as «as before» on the Mica
/// panel; the lifted capsule is the verified Win11 card step.)
fn card_fill(dark: bool) -> Color {
    if dark {
        // rgba(46, 46, 49, ~0.92) — 235/255 ≈ 0.92
        Color::srgba_u8(46, 46, 49, 235)
    } else {
        Color::srgb_u8(0xF7, 0xF7, 0xF8)
    }
}

/// Elevated surface: menus, dialogs, tooltips — nearly dense so words on them
/// never fight the material behind.
fn surface_elevated(dark: bool) -> Color {
    if dark {
        // rgba(44, 44, 44, 0.94) — 240/255 ≈ 0.94
        Color::srgba_u8(44, 44, 44, 240)
    } else {
        // rgba(252, 252, 252, 0.94)
        Color::srgba_u8(252, 252, 252, 240)
    }
}

/// Control rest fill: buttons and fields.
fn control_fill(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.06)
    } else {
        Color::WHITE.alpha(0.70)
    }
}

/// Control hover fill.
fn control_hover(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.09)
    } else {
        // rgba(249, 249, 249, 0.50) — 128/255 ≈ 0.50
        Color::srgba_u8(249, 249, 249, 128)
    }
}

/// Control press fill: one step past hover (the Fluent spec fixes hover only;
/// press derives).
fn control_press(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.12)
    } else {
        // rgba(243, 243, 243, 0.60)
        Color::srgba_u8(243, 243, 243, 153)
    }
}

/// Card hairline (Stroke).
fn card_border(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.08)
    } else {
        Color::BLACK.alpha(0.06)
    }
}

/// Control hairline (Stroke).
fn control_border(dark: bool) -> Color {
    if dark {
        Color::WHITE.alpha(0.09)
    } else {
        Color::BLACK.alpha(0.08)
    }
}

/// The Fluent fallback accents: `#60CDFF` (dark), `#005FB8` (light).
fn fallback_accent(dark: bool) -> Color {
    if dark {
        Color::srgb_u8(0x60, 0xCD, 0xFF)
    } else {
        Color::srgb_u8(0x00, 0x5F, 0xB8)
    }
}

// ---------------------------------------------------------------------------
// System accent (HKCU\Software\Microsoft\Windows\DWM\AccentColor, DWORD 0xAABBGGRR)
// ---------------------------------------------------------------------------

/// The accent the Win11 palette paints with: the user's Windows accent when the
/// registry carries one, the Fluent fallback otherwise. Cached per process — the
/// accent changes only through Windows Settings, and a restart picks it up like
/// every other system preference the app reads once (OS build, DoH state).
pub fn accent(dark: bool) -> Color {
    system_accent().unwrap_or_else(|| fallback_accent(dark))
}

/// Read once per process: `None` when the user never customised the accent (the
/// common case — Windows keeps the default until a colour is picked) or the read
/// failed.
#[cfg(target_os = "windows")]
fn system_accent() -> Option<Color> {
    static ACCENT: OnceLock<Option<Color>> = OnceLock::new();
    *ACCENT.get_or_init(read_registry_accent)
}

#[cfg(not(target_os = "windows"))]
fn system_accent() -> Option<Color> {
    None
}

/// `HKCU\Software\Microsoft\Windows\DWM\AccentColor` as `(R, G, B)`. The value is a
/// DWORD in `0xAABBGGRR` order (the alpha byte is unused by Windows); its absence
/// means the user left the system default, which is not a failure — `None` either
/// way and the caller falls back.
#[cfg(target_os = "windows")]
fn read_registry_accent() -> Option<Color> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::w;

    // SAFETY: `HKEY_CURRENT_USER` is a live well-known handle; the subkey and value
    // names are static NUL-terminated strings; the buffers outlive the calls; the
    // key is closed on every path.
    unsafe {
        let mut key = HKEY(std::ptr::null_mut());
        let opened = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            None,
            KEY_READ,
            &mut key,
        );
        if !opened.is_ok() {
            return None;
        }
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let queried = RegQueryValueExW(
            key,
            w!("AccentColor"),
            None,
            None,
            Some(std::ptr::from_mut(&mut value).cast::<u8>()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if !queried.is_ok() || size < std::mem::size_of::<u32>() as u32 {
            return None;
        }
        Some(accent_color_from_dword(value))
    }
}

/// A `0xAABBGGRR` DWORD (the `AccentColor` packing) as an sRGB colour. The
/// channel order matters and is easy to invert: **the red channel is the LOW
/// byte** (bits 0-7), blue is bits 16-23, green bits 8-15. Verified live against
/// the rendered Windows accent (a lilac `0xFFAB6766` must come out (102,103,171),
/// not the R/B-swapped (171,103,102)) — the ZYD original of this function had the
/// channels swapped, caught by a pixel measurement of the painted UI, not by the
/// registry value itself.
fn accent_color_from_dword(value: u32) -> Color {
    let r = (value & 0xFF) as u8;
    let g = ((value >> 8) & 0xFF) as u8;
    let b = ((value >> 16) & 0xFF) as u8;
    Color::srgb_u8(r, g, b)
}

// ---------------------------------------------------------------------------
// The Win11 kit, paint and tok::Theme
// ---------------------------------------------------------------------------

static WIN11_KITS: [OnceLock<Kit>; 2] = [const { OnceLock::new() }, const { OnceLock::new() }];

/// The Win11 kit for one appearance: the OpenCode kit AppWatch paints with
/// everywhere else (neutrals, type, elevation, the Utility rails) with its
/// surface tokens replaced by the Fluent «layer on Mica» values and every
/// accent role repointed at the system accent. Built once per appearance.
pub fn kit(dark: bool) -> &'static Kit {
    WIN11_KITS[dark as usize].get_or_init(|| build(dark))
}

fn build(dark: bool) -> Kit {
    let mut k = rune_theme_opencode::kit(dark).clone();
    // The checkbox base before the palette borrow below takes `&mut k.c`.
    let checkbox_base = rune_kit::CheckboxColors::kit(&k);
    let c = &mut k.c;
    let accent = accent(dark);

    // Surfaces: the window ground is a whisper over Mica, the panel a thin veil
    // so the material reads through the content area; the page behind
    // components is the (transparent) window.
    c.page = Color::TRANSPARENT;
    c.bg_deep = ground(dark);
    c.bg_base = panel_wash(dark);

    // Quiet layers (callout grounds, keycap faces, quiet toasts): translucent
    // lifts, so they sit on the material like the rest of the style instead of
    // as solid charcoal patches (parity with ZYD's «Изменение 3»).
    c.layer_01 = if dark {
        Color::WHITE.alpha(0.05)
    } else {
        Color::BLACK.alpha(0.04)
    };
    c.layer_02 = if dark {
        Color::WHITE.alpha(0.08)
    } else {
        Color::BLACK.alpha(0.06)
    };

    // Controls: rest fill, hover, press, hairlines.
    c.bg_button_neutral = control_fill(dark);
    c.hover = control_hover(dark);
    c.pressed = control_press(dark);
    c.border_base = card_border(dark);
    c.border_muted = control_border(dark);

    // Accent roles: fill, ink, links, focus ring. The ink on an accent button
    // takes whichever of white/black contrasts more (Win11 flips the label the
    // same way for a light accent); accent *copy* falls back to the Fluent
    // accent when the user's own would not read on the card (a pale yellow on a
    // light panel).
    let card = c.bg_base;
    c.bg_accent = accent;
    c.border_focus = accent;
    let ink = if accent.contrast(Color::WHITE) >= accent.contrast(Color::BLACK) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    c.submit_fg = ink;
    c.submit_icon = ink;
    let accent_ink = if accent.contrast(card) >= 3.0 {
        accent
    } else {
        fallback_accent(dark)
    };
    c.text_accent = accent_ink;
    c.icon_accent = accent_ink;

    // A checked box is an on switch in miniature (the OpenCode kit's own rule):
    // the accent with the theme's mark, never the grey of a disabled control.
    k.metrics.checkbox = Some(rune_kit::CheckboxColors {
        fill: accent,
        border: accent,
        mark: c.knob_on,
        ..checkbox_base
    });

    // The legacy "standard appearance" surface family older components still
    // read.
    c.surface_base = c.bg_base;
    c.surface_weak = control_fill(dark);
    c.surface_hover = control_hover(dark);
    c.surface_raised = surface_elevated(dark);
    c.surface_raised_base = surface_elevated(dark);
    c.surface_raised_hover = control_hover(dark);
    c.surface_float = surface_elevated(dark);
    c.border_weak = card_border(dark);
    c.border_hover = control_hover(dark);
    c.border_active = accent;

    k
}

/// The [`anomaly_rune_ui::Paint`] every anomaly-rune-ui component draws with
/// (the command palette), carrying the Win11 kit instead of the standard one.
/// Everything else (rails, layout, motion preference, hairline) is exactly
/// [`anomaly_rune_ui::Paint::from_cx`]'s.
pub fn paint<S>(dark: bool, cx: &rune::Cx<S>) -> anomaly_rune_ui::Paint {
    let mut p =
        anomaly_rune_ui::Paint::from_cx(cx, Some(dark), anomaly_rune_ui::DensityProfile::Utility);
    p.k = kit(dark);
    p
}

/// The Win11 [`tok::Theme`] for the app's own surfaces (the settings cards, the
/// page header, the monogram tiles): the lifted card capsule ([`card_fill`]),
/// the Fluent hairlines and control states. Text and shadow tokens stay the
/// standard ones — they were authored for these surfaces and keep their
/// contrast. `bg` keeps the standard theme's window background role; the shell
/// paints the Win11 ground/panel explicitly (see [`ground`] / [`panel_wash`]),
/// it never reads `bg` while the style is active.
pub fn theme(dark: bool) -> tok::Theme {
    let mut t = tok::theme(dark);
    t.card = card_fill(dark);
    t.card_border = card_border(dark);
    t.separator = card_border(dark);
    t.hover = control_hover(dark);
    t.press = control_press(dark);
    t
}

/// The backdrop the «Windows 11 Style» setting asks for: [`rune::WindowBackdrop::Mica`]
/// when on, [`rune::WindowBackdrop::None`] when off. Passing the result to
/// [`Tx::set_window_backdrop`](rune::Tx::set_window_backdrop) (or `App::window_backdrop`
/// at creation) is the whole hot-toggle: Rune writes the DWM attribute, keeps the
/// dark-mode tint in sync, and reports what the OS actually activated through
/// `Cx::window_backdrop`. On systems that cannot draw Mica the request simply
/// never activates and the view keeps the standard opaque theme. The single
/// source for BOTH the startup request and the Settings hot-toggle — the two
/// paths must never drift apart (a ZYD lesson: the startup path once hardcoded
/// Mica while the toggle moved on, caught only by the DWM attribute).
pub fn requested_backdrop(enabled: bool) -> rune::WindowBackdrop {
    if enabled {
        rune::WindowBackdrop::Mica
    } else {
        rune::WindowBackdrop::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_tokens_match_the_fluent_table() {
        // Dark surfaces.
        assert!((ground(true).a - 0.03).abs() < 1e-6);
        assert!((control_fill(true).a - 0.06).abs() < 1e-6);
        assert!((control_hover(true).a - 0.09).abs() < 1e-6);
        assert!((card_border(true).a - 0.08).abs() < 1e-6);
        assert!((control_border(true).a - 0.09).abs() < 1e-6);
        // Light surfaces.
        assert!((ground(false).a - 0.40).abs() < 1e-6);
        assert!((control_fill(false).a - 0.70).abs() < 1e-6);
        let hover = control_hover(false);
        assert!((hover.a - 0.50).abs() < 0.01);
        assert_eq!(hover, Color::srgba_u8(249, 249, 249, 128));
        assert!((card_border(false).a - 0.06).abs() < 1e-6);
        assert!((control_border(false).a - 0.08).abs() < 1e-6);
    }

    #[test]
    fn card_fill_is_the_lifted_win11_capsule() {
        // Dark: a clear step above the panel veil (the card must read raised on
        // the material), with a breath of translucency.
        let dark = card_fill(true);
        assert_eq!(dark, Color::srgba_u8(46, 46, 49, 235));
        assert!(dark.a > 0.85);
        // Light: the paper capsule (ZYD parity — the kit's SurfaceLevel::Card
        // light value, where the hierarchy is already correct).
        assert_eq!(card_fill(false), Color::srgb_u8(0xF7, 0xF7, 0xF8));
    }

    #[test]
    fn fallback_accents_are_the_fluent_pair() {
        assert_eq!(fallback_accent(true), Color::srgb_u8(0x60, 0xCD, 0xFF));
        assert_eq!(fallback_accent(false), Color::srgb_u8(0x00, 0x5F, 0xB8));
    }

    /// `0xAABBGGRR` channel order: red is the LOW byte. A lilac accent stored as
    /// `0xFFAB6766` must decode to (102,103,171) — the R/B-swapped reading
    /// (171,103,102, the ZYD original's bug) paints a rose the user never picked;
    /// caught live by measuring the painted Windows accent (Settings showed the
    /// same value as "Сиреневый").
    #[test]
    fn registry_dword_decodes_red_from_the_low_byte() {
        assert_eq!(
            accent_color_from_dword(0xFFAB6766),
            Color::srgb_u8(0x66, 0x67, 0xAB)
        );
        // The classic Windows blue #0078D4 stores as 0xFFD47800 under the same
        // packing (BB=D4, GG=78, RR=00).
        assert_eq!(
            accent_color_from_dword(0xFFD47800),
            Color::srgb_u8(0x00, 0x78, 0xD4)
        );
        // Pure red #FF0000 stores as 0xFF0000FF (RR in the low byte); pure blue
        // #0000FF as 0xFFFF0000 (BB in bits 16-23).
        assert_eq!(
            accent_color_from_dword(0xFF0000FF),
            Color::srgb_u8(0xFF, 0x00, 0x00)
        );
        assert_eq!(
            accent_color_from_dword(0xFFFF0000),
            Color::srgb_u8(0x00, 0x00, 0xFF)
        );
    }

    #[test]
    fn requested_backdrop_maps_the_flag() {
        assert_eq!(requested_backdrop(true), rune::WindowBackdrop::Mica);
        assert_eq!(requested_backdrop(false), rune::WindowBackdrop::None);
    }

    #[test]
    fn panel_wash_is_a_thin_veil_so_the_material_reads_through() {
        // The style's whole point: Mica shows on the content area, not just the
        // titlebar/sidebar. A dense fill hid it.
        let wash = panel_wash(true);
        assert_eq!(wash, Color::BLACK.alpha(0.15));
        assert!(wash.a < 0.2, "the panel veil must stay thin");
        // Light keeps the dense paper: the light-mode segmented pill reads
        // bg_base directly and needs an opaque-ish ground.
        assert_eq!(panel_wash(false), Color::WHITE.alpha(0.75));
    }

    #[test]
    fn win11_theme_carries_the_translucent_surfaces() {
        let t = theme(true);
        // The card is the lifted capsule; the hairlines match the kit.
        assert_eq!(t.card, card_fill(true));
        assert!(t.card_border.a > 0.0 && t.card_border.a < 0.2);
        assert!(t.hover.a > 0.0 && t.hover.a < 0.2);
        let lt = theme(false);
        assert_eq!(lt.card, card_fill(false));
    }

    #[test]
    fn win11_kit_is_stable_and_carries_the_palette() {
        let a = kit(true);
        let b = kit(true);
        // One cached kit per appearance (same reference, like the upstream kits).
        assert!(std::ptr::eq(a, b));
        assert_eq!(a.c.page, Color::TRANSPARENT);
        assert_eq!(a.c.bg_deep, ground(true));
        assert_eq!(a.c.bg_base, panel_wash(true));
        assert_eq!(a.c.bg_accent, accent(true));
        // Quiet layers are translucent lifts over the material, not solid fills.
        assert_eq!(a.c.layer_01, Color::WHITE.alpha(0.05));
        assert_eq!(a.c.layer_02, Color::WHITE.alpha(0.08));
        let light = kit(false);
        assert_eq!(light.c.bg_base, panel_wash(false));
        assert_eq!(light.c.layer_01, Color::BLACK.alpha(0.04));
        assert_eq!(light.c.layer_02, Color::BLACK.alpha(0.06));
    }

    #[test]
    fn accent_ink_picks_the_contrasting_label() {
        // The dark fallback accent is bright: white-on-accent loses to black, so
        // the submit ink must be black there.
        let bright = fallback_accent(true);
        assert!(bright.contrast(Color::BLACK) > bright.contrast(Color::WHITE));
        // The light fallback is a deep blue: white wins.
        let deep = fallback_accent(false);
        assert!(deep.contrast(Color::WHITE) > deep.contrast(Color::BLACK));
    }
}
