//! Brackhorn's colours, dark and light, as the installer uses them.

use iced::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vars {
    /// Behind everything, and the window's own.
    pub bg: Color,
    pub bg2: Color,
    /// A box on the window, a field, and what's a step lighter than both.
    pub panel: Color,
    pub panel2: Color,
    pub panel3: Color,
    /// The window's left side, top and bottom.
    pub side: Color,
    pub side2: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub danger: Color,
    pub accent: Color,
    /// The main button, top and bottom, and what's written on it.
    pub hot: Color,
    pub btn_hi: Color,
    pub ink: Color,
    pub soft: Color,
    pub accent_line: Color,
    pub glow: Color,
    pub ok: Color,
    pub warm: Color,
    pub win: Color,
    pub scrim: Color,
    pub r: f32,
    pub light: bool,
}

pub fn hex(s: &str) -> Option<Color> {
    let n = u32::from_str_radix(s.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
    Some(Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8))
}
pub fn a(c: Color, a: f32) -> Color {
    Color { a, ..c }
}
pub fn mix(x: Color, y: Color, t: f32) -> Color {
    Color::from_rgb(x.r + (y.r - x.r) * t, x.g + (y.g - x.g) * t, x.b + (y.b - x.b) * t)
}

pub fn vars(light: bool) -> Vars {
    let c = |s: &str| hex(s).unwrap_or(Color::BLACK);
    let accent = c(if light { "#c44a16" } else { "#ff9a52" });
    if light {
        Vars {
            bg: c("#f3dcc8"), bg2: c("#fdfaf8"), panel: c("#ffffff"), panel2: c("#ffffff"), panel3: c("#eadfd7"), side: c("#ffe6d1"), side2: c("#fbf1ea"), line: a(Color::BLACK, 0.12), text: c("#2a2022"), muted: c("#74645f"), danger: c("#c0341d"),
            accent, hot: c("#e0601f"), btn_hi: c("#c44a16"), ink: Color::WHITE, soft: c("#ffe2cb"), accent_line: a(accent, 0.45), glow: a(accent, 0.20), ok: c("#2f7f42"), warm: c("#b5521c"), win: c("#2f6fd6"), scrim: Color::from_rgba8(60, 38, 26, 0.45), r: 14.0, light,
        }
    } else {
        Vars {
            bg: c("#0c090b"), bg2: c("#1b1719"), panel: c("#262224"), panel2: c("#141012"), panel3: c("#3a3336"), side: c("#2a1c1a"), side2: c("#151113"), line: a(Color::WHITE, 0.11), text: c("#f4ebe3"), muted: c("#ab9f9b"), danger: c("#ff6a55"),
            accent, hot: c("#ff9a4c"), btn_hi: c("#e8641f"), ink: c("#1d0b02"), soft: c("#442c22"), accent_line: a(accent, 0.45), glow: a(c("#ff7a2a"), 0.26), ok: c("#7fd6a0"), warm: c("#ffb066"), win: c("#6f9be0"), scrim: a(c("#0c090b"), 0.72), r: 14.0, light,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How easily one colour is read on another (WCAG's own way of counting it).
    fn plain_to_see(x: Color, y: Color) -> f32 {
        let l = |c: Color| {
            let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        let (x, y) = (l(x).max(l(y)), l(x).min(l(y)));
        (x + 0.05) / (y + 0.05)
    }

    #[test]
    fn everything_written_can_be_read_dark_and_light() {
        for v in [vars(false), vars(true)] {
            for (what, c, on) in [("text", v.text, v.bg2), ("text on a box", v.text, v.panel), ("small text", v.muted, v.bg2), ("small text on a box", v.muted, v.panel), ("small text on the picked one", v.muted, v.soft), ("a warning", v.danger, v.bg2), ("the main button, top", v.ink, v.hot), ("the main button, bottom", v.ink, v.btn_hi)] {
                let n = plain_to_see(c, on);
                assert!(n >= if what.starts_with("the main") { 3.0 } else { 4.4 }, "{what}, light {}: {n:.2}", v.light);
            }
        }
    }
}
