//! The eight looks, from the page's own data (ui/installer-looks.js, made from Mantel's palettes.json), turned into colours
//! the way the approved page does it (ui/installer.html: lookVars, SHAPE).

use iced::Color;
use serde_json::Value;

const DATA: &str = include_str!("../../../../../ui/installer-looks.js");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frame {
    Plain,
    Chamfer,
    Frost,
    Neon,
    Wood,
}

/// A look's colours, by the page's names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vars {
    pub bg: Color,
    pub bg2: Color,
    pub panel: Color,
    pub panel2: Color,
    pub panel3: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub danger: Color,
    pub accent: Color,
    pub accent2: Color,
    pub ink: Color,
    pub soft: Color,
    pub accent_line: Color,
    pub glow: Color,
    pub soft2: Color,
    pub btn_hi: Color,
    pub ok: Color,
    pub warm: Color,
    pub win: Color,
    pub scrim: Color,
    pub r: f32,
    pub light: bool,
    pub frame: Frame,
    pub scanlines: bool,
    /// The TV look's bigger letters and buttons.
    pub big: bool,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub id: String,
    pub label: String,
    pub desc: String,
    data: Value,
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

/// The looks in the page's order. Empty when the data can't be read: then the picker isn't offered.
pub fn all() -> Vec<Look> {
    let (Some(i), Some(j)) = (DATA.find("= {"), DATA.rfind('}')) else { return Vec::new() };
    let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&DATA[i + 2..=j]) else { return Vec::new() };
    let mut v: Vec<(i64, Look)> = m
        .into_iter()
        .filter(|(_, d)| d["dark"].is_object())
        .map(|(id, d)| (d["order"].as_i64().unwrap_or(99), Look { label: d["label"].as_str().unwrap_or(&id).into(), desc: d["desc"].as_str().unwrap_or("").into(), id, data: d }))
        .collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).filter(|l| vars(l, false).is_some() && vars(l, true).is_some()).collect()
}

pub fn vars(l: &Look, light: bool) -> Option<Vars> {
    let p = &l.data[if light { "light" } else { "dark" }];
    let c = |k: &str| hex(p[k].as_str()?);
    let (ember, flame, bg, text) = (c("ember")?, c("flame")?, c("bg")?, c("text")?);
    let r = match l.id.as_str() { "steam" => 6.0, "gaming" => 4.0, "zen" => 14.0, "glass" => 18.0, "synthwave" => 10.0, "cabin" => 12.0, "console" => 20.0, _ => 16.0 };
    Some(Vars {
        bg,
        bg2: c("bg2")?,
        panel: if light { a(c("panel")?, 0.88) } else { a(c("panel2")?, 0.78) },
        panel2: if light { a(Color::BLACK, 0.045) } else { a(Color::WHITE, 0.055) },
        panel3: c("panel3")?,
        line: a(ember, if light { 0.22 } else { 0.12 }),
        text,
        muted: c("muted")?,
        danger: c("danger")?,
        accent: ember,
        accent2: flame,
        ink: c("ink")?,
        soft: a(ember, if light { 0.12 } else { 0.14 }),
        accent_line: a(ember, 0.3),
        glow: a(ember, if light { 0.16 } else { 0.22 }),
        soft2: a(flame, if light { 0.25 } else { 0.2 }),
        btn_hi: mix(ember, flame, 0.35),
        ok: hex(if light { "#2f8f46" } else { "#7fd88f" })?,
        warm: if light { mix(ember, text, 0.2) } else { mix(ember, flame, 0.5) },
        win: hex(if light { "#2f6fd6" } else { "#6fa3ff" })?,
        scrim: if light { Color::from_rgba8(40, 30, 20, 0.35) } else { a(bg, 0.6) },
        r,
        light,
        frame: match l.data["frame"].as_str() { Some("chamfer") => Frame::Chamfer, Some("frost") => Frame::Frost, Some("neon") => Frame::Neon, Some("wood") => Frame::Wood, _ => Frame::Plain },
        scanlines: l.data["scanlines"] == true,
        big: l.data["islandStyle"] == "shelf" || l.data["hints"] == true,
    })
}

/// Hearth's own look, dark: what the page starts with, and falls back to.
pub fn plain() -> Vars {
    all().iter().find(|l| l.id == "hearth").and_then(|l| vars(l, false)).unwrap_or_else(|| {
        let c = |s: &str| hex(s).unwrap_or(Color::BLACK);
        let e = c("#ff8a3d");
        Vars {
            bg: c("#0f0b09"), bg2: c("#17110e"), panel: a(c("#261d18"), 0.78), panel2: a(Color::WHITE, 0.055), panel3: c("#33271f"), line: a(e, 0.12), text: c("#f4ece3"), muted: c("#a69484"), danger: c("#ff5d5d"),
            accent: e, accent2: c("#ffd166"), ink: c("#2a1206"), soft: a(e, 0.14), accent_line: a(e, 0.3), glow: a(e, 0.22), soft2: a(c("#ffd166"), 0.2), btn_hi: c("#ffa34b"), ok: c("#7fd88f"), warm: c("#ffae52"),
            win: c("#6fa3ff"), scrim: a(c("#0f0b09"), 0.6), r: 16.0, light: false, frame: Frame::Plain, scanlines: false, big: false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_looks_are_there_in_the_pages_order_in_both_modes() {
        let v = all();
        assert_eq!(v.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["hearth", "steam", "gaming", "zen", "glass", "synthwave", "cabin", "console"]);
        let h = plain();
        assert_eq!((h.accent, h.bg, h.r), (hex("#ff8a3d").unwrap(), hex("#0f0b09").unwrap(), 16.0));
        assert_eq!(h.btn_hi.into_rgba8()[..3], [0xff, 0xa3, 0x4b], "the page's own --btn-hi");
        assert!(vars(&v[7], false).unwrap().big && vars(&v[5], false).unwrap().scanlines && vars(&v[2], true).unwrap().frame == Frame::Chamfer);
    }
}
