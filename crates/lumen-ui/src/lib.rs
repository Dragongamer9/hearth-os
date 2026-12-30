//! Shared drawing toolkit and theme access for Lumen and its apps.

pub mod canvas;
pub mod controls;
pub mod glyph;
pub mod palette;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    #[test]
    fn transparent_palette_colors_round_trip() {
        let color = Color::from_u8(0, 120, 215).with_alpha(0.28);
        let parsed = Color::from_hex(&color.css_hex()).unwrap();
        assert_eq!((parsed.r, parsed.g, parsed.b), (color.r, color.g, color.b));
        assert!((parsed.a - color.a).abs() <= 1.0 / 255.0);
        assert_eq!(color.css_hex(), "#0078d747");
    }

    #[test]
    fn solid_accent_foregrounds_have_readable_contrast() {
        let luminance = |c: Color| {
            let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let color = Color::from_u8(r, g, b);
                    let (a, z) = (luminance(color), luminance(color.contrasting_text()));
                    assert!((a.max(z) + 0.05) / (a.min(z) + 0.05) >= 4.5);
                    let thumb = luminance(color.contrasting_thumb());
                    assert!((a.max(thumb) + 0.05) / (a.min(thumb) + 0.05) >= 3.0);
                }
            }
        }
    }
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_u8(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }

    /// Parses `#rrggbb` or CSS `#rrggbbaa`.
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim().trim_start_matches('#');
        let v = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            6 => Some(Self::from_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)),
            8 => Some(Self::from_u8((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8)
                .with_alpha((v as u8) as f32 / 255.0)),
            _ => None,
        }
    }

    /// CSS hex preserving opacity for exported native-app palettes.
    pub fn css_hex(self) -> String {
        if self.a >= 1.0 {
            self.hex()
        } else {
            format!("{}{:02x}", self.hex(), (self.a.clamp(0.0, 1.0) * 255.0).round() as u8)
        }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a: self.a * a, ..self }
    }

    fn luminance(self) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 { channel / 12.92 }
            else { ((channel + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Prefer a white switch thumb, using black on bright accents for contrast.
    pub fn contrasting_thumb(self) -> Self {
        if 1.05 / (self.luminance() + 0.05) >= 3.0 {
            Self::from_u8(255, 255, 255)
        } else {
            Self::from_u8(0, 0, 0)
        }
    }

    /// Black or white foreground with the greater sRGB contrast ratio.
    pub fn contrasting_text(self) -> Self {
        let luminance = self.luminance();
        if (luminance + 0.05) / 0.05 >= 1.05 / (luminance + 0.05) {
            Self::from_u8(0, 0, 0)
        } else {
            Self::from_u8(255, 255, 255)
        }
    }

    /// Material state layer: `overlay` blended over `self` at `opacity`.
    pub fn layer(self, overlay: Color, opacity: f32) -> Self {
        let t = opacity.clamp(0.0, 1.0);
        Self {
            r: self.r + (overlay.r - self.r) * t,
            g: self.g + (overlay.g - self.g) * t,
            b: self.b + (overlay.b - self.b) * t,
            a: self.a,
        }
    }

    pub fn to_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(tiny_skia::Color::BLACK)
    }

    pub fn to_array(self) -> [f32; 4] {
        // Premultiplied, as smithay expects for solid colours.
        [self.r * self.a, self.g * self.a, self.b * self.a, self.a]
    }

    pub fn hex(self) -> String {
        format!(
            "#{:02x}{:02x}{:02x}",
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8
        )
    }
}

