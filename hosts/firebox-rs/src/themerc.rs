//! Mantel's window colors: the themerc files labwc-theme(5) describes (themerc-override in the config folder, which
//! Hearth writes). Only read. What isn't in the file has that page's default.

use std::{collections::HashMap, sync::RwLock};

use crate::theme::Rgba;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Themerc(HashMap<String, String>);

/// "#rgb", "#rrggbb", "#rrggbbaa", "#rrggbb 40" (a share in percent).
pub fn color(s: &str) -> Option<Rgba> {
    let (h, share) = match s.trim().split_once(char::is_whitespace) {
        Some((h, a)) => (h, a.trim().parse::<f32>().ok()),
        None => (s.trim(), None),
    };
    let digits = h.strip_prefix('#')?;
    let long = if digits.len() == 3 { digits.chars().flat_map(|c| [c, '0']).collect::<String>() } else { digits.to_string() };
    let mut c = crate::theme::hex(&format!("#{long}"))?;
    if let Some(a) = share {
        c[3] = (a / 100.0).clamp(0.0, 1.0);
    }
    Some(c)
}

pub fn parse(text: &str) -> Themerc {
    let mut m = HashMap::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!')) {
        if let Some((k, v)) = l.split_once(':') {
            m.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    Themerc(m)
}

impl Themerc {
    pub fn color(&self, key: &str, default: &str) -> Rgba {
        self.0.get(key).and_then(|v| color(v)).unwrap_or_else(|| color(default).unwrap_or([0.0, 0.0, 0.0, 1.0]))
    }
}

/// A window frame's colors, in front or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub border: Rgba,
    pub title: Rgba,
    pub text: Rgba,
    pub buttons: Rgba,
    pub hover: Rgba,
}

impl Themerc {
    pub fn frame(&self, active: bool) -> Frame {
        let k = |rest: &str| format!("window.{}.{rest}", if active { "active" } else { "inactive" });
        Frame {
            border: self.color(&k("border.color"), "#aaaaaa"),
            title: self.color(&k("title.bg.color"), if active { "#e1dedb" } else { "#f6f5f4" }),
            text: self.color(&k("label.text.color"), "#000000"),
            buttons: self.color(&k("button.unpressed.image.color"), "#000000"),
            hover: self.color("window.button.hover.bg.color", "#80808020"),
        }
    }
}

static NOW: RwLock<Option<Themerc>> = RwLock::new(None);

/// Reads it again. True when something changed.
pub fn reload() -> bool {
    let next = crate::session::files("themerc-override")
        .last()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse(&t))
        .unwrap_or_default();
    let mut now = NOW.write().unwrap();
    let changed = now.as_ref() != Some(&next);
    *now = Some(next);
    changed
}

pub fn frame(active: bool) -> Frame {
    if NOW.read().unwrap().is_none() {
        reload();
    }
    NOW.read().unwrap().clone().unwrap_or_default().frame(active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mantels_colors_are_the_ones_measured() {
        let t = parse(include_str!("../tests/mantel-themerc"));
        let hex = |c: Rgba| format!("{:02x}{:02x}{:02x}", (c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8);
        let (a, i) = (t.frame(true), t.frame(false));
        // read off today's Firebox's own picture (run 51926998494, open-today.png)
        assert_eq!([hex(a.border), hex(a.title), hex(a.buttons)], ["3b2e26", "1c1512", "f4ece3"]);
        assert_eq!(hex(i.title), "140f0c");
    }

    #[test]
    fn colors_as_the_manual_writes_them() {
        assert_eq!(color("#ff8a3d33").unwrap()[3], 0x33 as f32 / 255.0);
        assert_eq!(color("#000000 50").unwrap()[3], 0.5);
        assert_eq!(color("#fff"), color("#f0f0f0"));
        assert_eq!(color("nonsense"), None);
        assert_eq!(parse("").frame(true).border, color("#aaaaaa").unwrap());
    }
}
