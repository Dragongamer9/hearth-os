//! Material You palette generation.
//!
//! The scheme is derived from the wallpaper (or an explicit accent colour) using
//! the HCT colour space via `material-colors`, then flattened into the roles the
//! shell UI draws with.

use std::{path::Path, sync::Arc};

use image::{RgbaImage, imageops::FilterType};
use material_colors::{
    color::Rgb,
};
use tracing::{info, warn};

use crate::config::{Appearance, state_dir};

/// Fallback accent: Windows 10's default blue.
const DEFAULT_SEED: u32 = 0x0078D7;

pub use lumen_ui::Color;

/// The colour roles used by the shell.
#[derive(Debug, Clone)]
pub struct Palette {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,
    pub error: Color,
    pub surface: Color,
    pub surface_dim: Color,
    pub surface_bright: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub shadow: Color,
    pub scrim: Color,
}

fn hex(v: u32) -> Color {
    Color::from_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Makes a colour taken from a wallpaper as rich as a Windows accent:
/// saturated, mid lightness, never muddy.
fn vivid(c: Color) -> Color {
    let (h, s, l) = to_hsl(c);
    if s < 0.08 {
        // Near-grey wallpapers keep a neutral (Windows' "storm" grey) accent.
        return hex(0x68768A);
    }
    from_hsl(h, s.max(0.7), l.clamp(0.42, 0.52))
}

fn to_hsl(c: Color) -> (f32, f32, f32) {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == c.r {
        (c.g - c.b) / d + if c.g < c.b { 6.0 } else { 0.0 }
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Color::rgba(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0), 1.0)
}

/// The plain desktop background for an accent: a light version of its hue in
/// light mode and a deep one in dark mode, so greys stay grey.
pub fn background_tint(accent: Color, dark: bool) -> Color {
    let (h, s, l) = to_hsl(accent);
    if dark && is_yellow(h) {
        return background_gradient(accent, true).0;
    }
    if dark {
        return from_hsl(h, s * 0.6, 0.12 + l * 0.12);
    }
    if accent.hex() == "#ffb900" {
        return hex(0xFFF4B8);
    }
    from_hsl(h, s, 0.86)
}

/// How much of the accent shows in a selection fill. Light and dark share it so
/// a highlight is the same transparent colour in both, and it stays high enough
/// that white surfaces do not wash it out to a pastel.
const SELECTION_ALPHA: f32 = 0.60;

/// Yellow hues, which turn brown or olive at the lightness other accents use in
/// dark mode, so they need their own, brighter treatment there.
fn is_yellow(hue: f32) -> bool {
    (40.0 / 360.0..65.0 / 360.0).contains(&hue)
}

/// The generated wallpaper as (top, bottom) colours. Light mode is a flat light
/// tint of the accent; dark mode is a deep, rich accent fading towards near-black.
pub fn background_gradient(accent: Color, dark: bool) -> (Color, Color) {
    if !dark {
        let tint = background_tint(accent, false);
        return (tint, tint);
    }
    let (mut h, s, _) = to_hsl(accent);
    if is_yellow(h) {
        // Dark yellow is brown, so the top stays a bright gold (about #CC9C00 for
        // the yellow swatch) and only the bottom fades towards black.
        return (from_hsl(h + 2.5 / 360.0, s.max(0.9), 0.40), from_hsl(h, s * 0.7, 0.08));
    }
    // Neighbouring hues go olive when darkened; lean them towards orange.
    if (35.0 / 360.0..75.0 / 360.0).contains(&h) {
        h -= 12.0 / 360.0;
    }
    let top = from_hsl(h, (s * 0.95).min(0.9), 0.24);
    let bottom = from_hsl(h, s * 0.45, 0.05);
    (top, bottom)
}

impl Palette {
    /// The same control roles are used by shell and application surfaces.
    pub fn controls(&self) -> lumen_ui::controls::ControlStyle {
        lumen_ui::controls::ControlStyle {
            accent: self.primary_container, on_accent: self.on_primary_container,
            secondary: self.secondary_container, on_secondary: self.on_secondary_container,
            surface_highest: self.surface_container_highest, outline: self.outline,
            text: self.on_surface,
        }
    }

    /// The exact selected swatch and its theme-appropriate text color.
    pub fn accent_fill(&self) -> (Color, Color) {
        (self.primary_container, self.on_primary_container)
    }

    /// Windows 10 colours: neutral greys for every surface and one rich accent
    /// for selection, buttons and highlights.
    pub(crate) fn windows(accent: Color, dark: bool) -> Self {
        let white = hex(0xFFFFFF);
        let black = hex(0x000000);
        let on_accent = accent.contrasting_text();
        // Preserve the swatch RGB; let the actual surface show through.
        let selected = accent.with_alpha(SELECTION_ALPHA);
        let surface = if dark { hex(0x101010) } else { white };
        let on_selected = surface.layer(accent, selected.a).contrasting_text();
        if dark {
            Self {
                primary: accent,
                on_primary: on_accent,
                primary_container: accent,
                on_primary_container: on_accent,
                secondary: accent,
                secondary_container: selected,
                on_secondary_container: on_selected,
                tertiary: accent,
                tertiary_container: selected,
                on_tertiary_container: on_selected,
                error: hex(0xFF99A4),
                // Like light mode, one surface colour everywhere: windows match
                // the taskbar, and edges are marked by `outline_variant` lines,
                // never by a second shade of grey.
                surface: hex(0x101010),
                surface_dim: hex(0x101010),
                surface_bright: hex(0x101010),
                surface_container_lowest: hex(0x101010),
                surface_container_low: hex(0x101010),
                surface_container: hex(0x101010),
                surface_container_high: hex(0x101010),
                surface_container_highest: hex(0x101010),
                on_surface: white,
                on_surface_variant: hex(0xB4B4B4),
                outline: hex(0x6B6B6B),
                outline_variant: hex(0x3F3F3F),
                inverse_surface: hex(0xF2F2F2),
                inverse_on_surface: hex(0x1E1E1E),
                shadow: black,
                scrim: black,
            }
        } else {
            Self {
                primary: accent,
                on_primary: on_accent,
                primary_container: accent,
                on_primary_container: on_accent,
                secondary: accent,
                secondary_container: selected,
                on_secondary_container: on_selected,
                tertiary: accent,
                tertiary_container: selected,
                on_tertiary_container: on_selected,
                error: hex(0xC42B1C),
                // Light mode has no grey: every surface is white, edges are
                // marked by thin `outline_variant` lines, and all text and
                // symbols are black. (The user's rule for Lumen's look.)
                surface: hex(0xFFFFFF),
                surface_dim: white,
                surface_bright: white,
                surface_container_lowest: white,
                surface_container_low: white,
                surface_container: white,
                surface_container_high: white,
                surface_container_highest: white,
                on_surface: black,
                on_surface_variant: black,
                outline: hex(0x8A8A8A),
                outline_variant: hex(0xCCCCCC),
                inverse_surface: hex(0x2B2B2B),
                inverse_on_surface: white,
                shadow: black,
                scrim: black,
            }
        }
    }
}

#[cfg(test)]
mod background_tests {
    use super::*;

    #[test]
    fn yellow_accent_stays_yellow_in_dark_mode() {
        let (top, bottom) = background_gradient(hex(0xFFB900), true);
        let (hue, saturation, lightness) = to_hsl(top);
        assert!((40.0..60.0).contains(&(hue * 360.0)), "hue drifted: {}", top.hex());
        assert!(saturation > 0.85 && lightness >= 0.38, "too brown: {}", top.hex());
        assert!(to_hsl(bottom).2 < 0.12, "dark mode lost its dark end: {}", bottom.hex());
        assert_eq!(background_tint(hex(0xFFB900), true).hex(), top.hex());
    }

    #[test]
    fn light_mode_background_is_a_flat_light_tint_of_the_accent() {
        assert_eq!(background_tint(hex(0xFFB900), false).hex(), "#fff4b8");
        for swatch in crate::ui::settings::ACCENTS.iter().flatten() {
            let (top, bottom) = background_gradient(hex(*swatch), false);
            assert_eq!(top.hex(), bottom.hex(), "{swatch:06x} is not flat");
            assert!(to_hsl(top).2 >= 0.85, "{swatch:06x} is not light: {}", top.hex());
        }
    }

    #[test]
    fn grey_accents_stay_grey() {
        let (_, saturation, _) = to_hsl(background_tint(hex(0x808080), false));
        assert!(saturation < 0.01);
        let (_, saturation, _) = to_hsl(background_tint(hex(0x808080), true));
        assert!(saturation < 0.01);
    }

    #[test]
    fn dark_mode_gets_a_deep_tint_of_every_accent() {
        let mut seen = std::collections::HashSet::new();
        for swatch in crate::ui::settings::ACCENTS.iter().flatten() {
            let tint = background_tint(hex(*swatch), true);
            assert!(seen.insert(tint.hex()), "{swatch:06x} shares a background");
            let (hue, ..) = to_hsl(hex(*swatch));
            if is_yellow(hue) {
                continue; // brighter on purpose, see yellow_accent_stays_yellow_in_dark_mode
            }
            let (tint_hue, _, lightness) = to_hsl(tint);
            assert!(lightness < 0.25, "{swatch:06x} gave a light background");
            let drift = (hue - tint_hue).abs();
            assert!(drift.min(1.0 - drift) < 0.01, "{swatch:06x} changed hue");
        }
    }

    #[test]
    fn dark_gradient_is_deep_and_never_grey_for_colour_accents() {
        for swatch in crate::ui::settings::ACCENTS.iter().flatten() {
            let (top, bottom) = background_gradient(hex(*swatch), true);
            let (hue, ..) = to_hsl(hex(*swatch));
            let (_, _, lt) = to_hsl(top);
            let (_, _, lb) = to_hsl(bottom);
            let max_top = if is_yellow(hue) { 0.45 } else { 0.3 };
            assert!(lt < max_top && lb < lt, "{swatch:06x}: {} -> {}", top.hex(), bottom.hex());
        }
    }
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn filled_controls_match_every_swatch_in_both_appearances() {
        for dark in [false, true] {
            for swatch in crate::ui::settings::ACCENTS.into_iter().flatten() {
                let accent = hex(swatch);
                let palette = Palette::windows(accent, dark);
                let (fill, foreground) = palette.accent_fill();
                assert_eq!(fill.hex(), accent.hex());
                assert_eq!(fill.a, 1.0);
                assert!(matches!(foreground.hex().as_str(), "#000000" | "#ffffff"));
                // Selection keeps the swatch color with lower opacity.
                assert_eq!(palette.secondary_container.hex(), fill.hex());
                assert!(palette.secondary_container.a < fill.a);
            }
        }
    }

    #[test]
    fn switching_scheme_does_not_change_accent_roles() {
        let accent = hex(0xE04F2F);
        let light = Palette::windows(accent, false);
        let dark = Palette::windows(accent, true);
        assert_eq!(light.primary.hex(), dark.primary.hex());
        assert_eq!(light.primary_container.hex(), dark.primary_container.hex());
        assert_eq!(light.on_primary_container.hex(), dark.on_primary_container.hex());
        assert_eq!(light.secondary_container, dark.secondary_container);
        assert_eq!(dark.surface.hex(), "#101010");
    }

    #[test]
    fn selections_preserve_swatch_rgb_and_transparency_with_readable_text() {
        for swatch in crate::ui::settings::ACCENTS.into_iter().flatten()
            .chain([0x000000, 0xFFFFFF])
        {
            let accent = hex(swatch);
            for dark in [false, true] {
                let palette = Palette::windows(accent, dark);
                let selected = palette.secondary_container;
                assert_eq!((selected.r, selected.g, selected.b), (accent.r, accent.g, accent.b));
                assert_eq!(selected.a, SELECTION_ALPHA);
                assert_eq!(palette.tertiary_container, selected);
                assert_eq!(palette.on_tertiary_container, palette.on_secondary_container);
                let luminance = |c: Color| {
                    let linear = |v: f32| if v <= 0.04045 { v / 12.92 }
                        else { ((v + 0.055) / 1.055).powf(2.4) };
                    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
                };
                let bg = luminance(palette.surface.layer(selected, selected.a));
                let fg = luminance(palette.on_secondary_container);
                assert!((bg.max(fg) + 0.05) / (bg.min(fg) + 0.05) >= 4.5);
            }
        }
    }
}

pub struct Theme {
    pub palette: Palette,
    pub seed: Color,
    pub dark: bool,
    pub radius: f32,
    /// Decoded wallpaper, if one was configured and could be read.
    pub wallpaper: Option<Arc<RgbaImage>>,
}

fn parse_hex(hex: &str) -> Option<Rgb> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(Rgb::from_u32)
}

fn load_wallpaper(path: &Path) -> Option<RgbaImage> {
    match image::open(path) {
        Ok(img) => Some(img.to_rgba8()),
        Err(err) => {
            warn!(?path, "failed to load wallpaper: {err}");
            None
        }
    }
}

fn seed_from_image(img: &RgbaImage) -> Rgb {
    let small = image::imageops::resize(img, 128, 128, FilterType::Triangle);
    let pixels: Vec<Rgb> = small
        .pixels()
        .filter(|p| p[3] > 128)
        .map(|p| Rgb::new(p[0], p[1], p[2]))
        .collect();
    if pixels.is_empty() {
        return Rgb::from_u32(DEFAULT_SEED);
    }
    material_colors::image::extract_color(&pixels)
}

impl Theme {
    pub fn new(appearance: &Appearance) -> Self {
        let wallpaper = appearance.wallpaper.as_deref().and_then(load_wallpaper);
        // Keep the wallpaper seed independent of a manually selected accent,
        // so choosing "follow wallpaper" later restores the correct colour.
        let seed = wallpaper.as_ref().map(seed_from_image)
            .unwrap_or(Rgb::from_u32(DEFAULT_SEED));

        // Windows 10 style: neutral surfaces and one rich accent. A picked
        // swatch is used exactly; a wallpaper colour is made vivid first.
        let accent = appearance.accent.as_deref().and_then(parse_hex)
            .map(|rgb| Color::from_u8(rgb.red, rgb.green, rgb.blue))
            .unwrap_or_else(|| vivid(Color::from_u8(seed.red, seed.green, seed.blue)));
        let palette = Palette::windows(accent, appearance.dark);
        let seed = Color::from_u8(seed.red, seed.green, seed.blue);
        info!(seed = seed.hex(), primary = palette.primary.hex(), "generated palette");

        let theme = Theme {
            palette,
            seed,
            dark: appearance.dark,
            radius: appearance.corner_radius.max(0.0),
            wallpaper: wallpaper.map(Arc::new),
        };
        theme.export();
        theme
    }

    /// Rebuilds only palette-dependent data while retaining the already
    /// decoded wallpaper. Accent and scheme changes should not synchronously
    /// decode a large image or make the renderer re-import it.
    pub fn recolor(&self, appearance: &Appearance) -> Self {
        let accent = appearance
            .accent
            .as_deref()
            .and_then(parse_hex)
            .map(|rgb| Color::from_u8(rgb.red, rgb.green, rgb.blue))
            .unwrap_or_else(|| vivid(self.seed));
        let palette = Palette::windows(accent, appearance.dark);
        let theme = Theme {
            palette,
            seed: self.seed,
            dark: appearance.dark,
            radius: appearance.corner_radius.max(0.0),
            wallpaper: self.wallpaper.clone(),
        };
        theme.export();
        theme
    }

    /// Writes the palette to `~/.local/state/lumen/` so other programs (GTK
    /// stylesheets, terminals, scripts) can pick it up.
    fn export(&self) {
        let dir = state_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let p = &self.palette;
        let roles: [(&str, Color); 21] = [
            ("primary", p.primary),
            ("on_primary", p.on_primary),
            ("primary_container", p.primary_container),
            ("on_primary_container", p.on_primary_container),
            ("secondary", p.secondary),
            ("secondary_container", p.secondary_container),
            ("on_secondary_container", p.on_secondary_container),
            ("tertiary", p.tertiary),
            ("tertiary_container", p.tertiary_container),
            ("on_tertiary_container", p.on_tertiary_container),
            ("error", p.error),
            ("surface", p.surface),
            ("surface_container_low", p.surface_container_low),
            ("surface_container", p.surface_container),
            ("surface_container_high", p.surface_container_high),
            ("surface_container_highest", p.surface_container_highest),
            ("on_surface", p.on_surface),
            ("on_surface_variant", p.on_surface_variant),
            ("outline", p.outline),
            ("outline_variant", p.outline_variant),
            ("scrim", p.scrim),
        ];

        let css: String = roles
            .iter()
            .map(|(name, color)| format!("@define-color md_{name} {};\n", color.css_hex()))
            .chain([
                format!("@define-color accent_bg_color {};\n", p.primary.hex()),
                format!("@define-color accent_fg_color {};\n", p.on_primary.hex()),
                format!("@define-color accent_color {};\n", p.primary.hex()),
                format!("@define-color window_bg_color {};\n", p.surface.hex()),
                format!("@define-color window_fg_color {};\n", p.on_surface.hex()),
                format!("@define-color headerbar_bg_color {};\n", p.surface_container.hex()),
                format!("@define-color view_bg_color {};\n", p.surface_container_low.hex()),
                format!("@define-color card_bg_color {};\n", p.surface_container.hex()),
                format!("@define-color popover_bg_color {};\n", p.surface_container_high.hex()),
                format!("@define-color dialog_bg_color {};\n", p.surface_container_high.hex()),
            ])
            .collect();
        let json = format!(
            "{{\n  \"seed\": \"{}\",\n  \"dark\": {},\n{}\n}}\n",
            self.seed.hex(),
            self.dark,
            roles
                .iter()
                .map(|(name, color)| format!("  \"{name}\": \"{}\"", color.css_hex()))
                .collect::<Vec<_>>()
                .join(",\n")
        );
        let _ = std::fs::write(dir.join("colors.css"), css);
        let _ = std::fs::write(dir.join("colors.json"), json);
    }
}
