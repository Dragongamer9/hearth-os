//! The six faces (board 1), each drawn into one 640 x 480 picture on the CPU: the same picture goes on the cooler's
//! screen, in the app's preview and in CI's pictures. Shapes with tiny-skia, words with fontdue in Inter (Hearth's
//! font; DejaVu Sans where Inter isn't). A value the PC doesn't report shows "—", never a made-up number.

use crate::conf::Conf;
use crate::data::Data;
use crate::warn::Hot;
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tiny_skia::{Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, Shader, SpreadMode, Stroke, Transform};

const W: f32 = crate::W as f32;
const H: f32 = crate::H as f32;

/// The board's colours (the accent is the person's).
const BG: [u8; 3] = [0x0d, 0x0b, 0x0e];
const TEXT: [u8; 3] = [0xf4, 0xec, 0xe6];
const MUTED: [u8; 3] = [0x9d, 0x93, 0x99];
const GOLD: [u8; 3] = [0xff, 0xc5, 0x6b];
const TRACK: [u8; 3] = [0x2a, 0x23, 0x28];
const HOT: [u8; 3] = [0xff, 0x5a, 0x3d];

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}
fn paint(c: [u8; 3]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgb(c));
    p.anti_alias = true;
    p
}
fn hex(s: &str) -> [u8; 3] {
    let s = s.trim_start_matches('#');
    let b = |i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    [b(0), b(2), b(4)]
}

// ------------------------------------------------------------------ words

struct Fonts {
    regular: Option<Font>,
    bold: Option<Font>,
}

fn load_font(pattern: &str) -> Option<Font> {
    // fontconfig knows where Inter is (Debian's fonts-inter), and which face of a collection
    let found = hearth_g15::run_out(&["fc-match", "-f", "%{file}\t%{index}", pattern], 3);
    let mut tries: Vec<(String, u32)> = Vec::new();
    if let Some(f) = found {
        let mut it = f.split('\t');
        if let (Some(file), idx) = (it.next(), it.next().and_then(|i| i.trim().parse().ok()).unwrap_or(0)) {
            tries.push((file.to_string(), idx));
        }
    }
    for f in ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"] {
        tries.push((f.to_string(), 0));
    }
    for (file, idx) in tries {
        if let Ok(bytes) = std::fs::read(&file) {
            if let Ok(f) = Font::from_bytes(bytes, FontSettings { collection_index: idx, scale: 40.0, ..FontSettings::default() }) {
                return Some(f);
            }
        }
    }
    None
}

fn fonts() -> &'static Fonts {
    static F: OnceLock<Fonts> = OnceLock::new();
    F.get_or_init(|| Fonts { regular: load_font("Inter:weight=regular"), bold: load_font("Inter:weight=bold") })
}

type Glyph = (fontdue::Metrics, Vec<u8>);
fn glyph(bold: bool, ch: char, px: f32) -> Option<Glyph> {
    static CACHE: OnceLock<Mutex<HashMap<(bool, char, u32), Glyph>>> = OnceLock::new();
    let key = (bold, ch, (px * 4.0) as u32);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(g) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return Some(g);
    }
    let f = fonts();
    let font = if bold { f.bold.as_ref().or(f.regular.as_ref()) } else { f.regular.as_ref().or(f.bold.as_ref()) }?;
    let g = font.rasterize(ch, px);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 4000 {
            c.clear();
        }
        c.insert(key, g.clone());
    }
    Some(g)
}

/// How wide these words are at this size.
pub fn width(s: &str, px: f32, bold: bool) -> f32 {
    s.chars().filter_map(|c| glyph(bold, c, px)).map(|g| g.0.advance_width).sum()
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// Words on the picture; `y` is the baseline.
fn text(pm: &mut Pixmap, s: &str, x: f32, y: f32, px: f32, bold: bool, c: [u8; 3], align: Align) -> f32 {
    let w = width(s, px, bold);
    let mut pen = match align {
        Align::Left => x,
        Align::Center => x - w / 2.0,
        Align::Right => x - w,
    };
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for ch in s.chars() {
        let Some((m, bmp)) = glyph(bold, ch, px) else { continue };
        let gx = (pen + m.xmin as f32).round() as i32;
        let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
        for row in 0..m.height as i32 {
            for col in 0..m.width as i32 {
                let a = bmp[(row * m.width as i32 + col) as usize] as u32;
                let (px_, py_) = (gx + col, gy + row);
                if a == 0 || px_ < 0 || py_ < 0 || px_ >= pw || py_ >= ph {
                    continue;
                }
                let i = ((py_ * pw + px_) * 4) as usize;
                for k in 0..3 {
                    let under = data[i + k] as u32;
                    data[i + k] = ((c[k] as u32 * a + under * (255 - a)) / 255) as u8;
                }
                data[i + 3] = 255;
            }
        }
        pen += m.advance_width;
    }
    w
}

/// Words wrapped to `max` wide, centred on `x`, lines `lh` apart from the baseline `y`; returns the lines' count.
fn wrapped(pm: &mut Pixmap, s: &str, x: f32, y: f32, max: f32, px: f32, lh: f32, c: [u8; 3]) -> usize {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        let next = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if width(&next, px, false) > max && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines.truncate(4);
    for (i, l) in lines.iter().enumerate() {
        text(pm, l, x, y + i as f32 * lh, px, false, c, Align::Center);
    }
    lines.len()
}

// ------------------------------------------------------------------ shapes

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_rrect(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, p: &Paint) {
    if let Some(path) = rrect(x, y, w, h, r) {
        pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
    }
}

/// A bar: its track and `frac` of it filled.
fn bar(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, frac: f32, c: [u8; 3]) {
    fill_rrect(pm, x, y, w, h, h / 2.0, &paint(TRACK));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        fill_rrect(pm, x, y, (w * f).max(h), h, h / 2.0, &paint(c));
    }
}

/// A three-quarter ring (from the bottom left round to the bottom right), `frac` of it lit.
fn ring(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, frac: f32, c: [u8; 3], w: f32) {
    let arc = |from: f32, to: f32| -> Option<tiny_skia::Path> {
        let mut pb = PathBuilder::new();
        let steps = 90;
        for i in 0..=steps {
            let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        pb.finish()
    };
    let stroke = Stroke { width: w, line_cap: LineCap::Round, ..Stroke::default() };
    if let Some(p) = arc(135.0, 405.0) {
        pm.stroke_path(&p, &paint(TRACK), &stroke, Transform::identity(), None);
    }
    let f = frac.clamp(0.0, 1.0);
    if f > 0.005 {
        if let Some(p) = arc(135.0, 135.0 + 270.0 * f) {
            pm.stroke_path(&p, &paint(c), &stroke, Transform::identity(), None);
        }
    }
}

fn radial(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, stops: &[(f32, [u8; 3])]) {
    let st: Vec<GradientStop> = stops.iter().map(|(p, c)| GradientStop::new(*p, rgb(*c))).collect();
    if let Some(sh) = RadialGradient::new(Point::from_xy(cx, cy), Point::from_xy(cx, cy), r, st, SpreadMode::Pad, Transform::identity()) {
        fill_all(pm, sh);
    }
}
fn linear(pm: &mut Pixmap, from: (f32, f32), to: (f32, f32), stops: &[(f32, [u8; 3])]) {
    let st: Vec<GradientStop> = stops.iter().map(|(p, c)| GradientStop::new(*p, rgb(*c))).collect();
    if let Some(sh) = LinearGradient::new(Point::from_xy(from.0, from.1), Point::from_xy(to.0, to.1), st, SpreadMode::Pad, Transform::identity()) {
        fill_all(pm, sh);
    }
}
fn fill_all(pm: &mut Pixmap, sh: Shader<'static>) {
    let p = Paint { shader: sh, anti_alias: true, ..Paint::default() };
    if let Some(r) = Rect::from_xywh(0.0, 0.0, W, H) {
        pm.fill_rect(r, &p, Transform::identity(), None);
    }
}
/// The ember glow most faces sit on (the boards' radial-gradient at 50% 115%).
fn glow(pm: &mut Pixmap) {
    pm.fill(rgb(BG));
    radial(pm, W / 2.0, H * 1.15, W * 0.62, &[(0.0, hex("4a220d")), (0.5, hex("1a1013")), (1.0, BG)]);
}

// ------------------------------------------------------------------ the faces

pub struct Ctx<'a> {
    pub conf: &'a Conf,
    pub data: &'a Data,
    pub accent: [u8; 3],
    pub hot: Option<&'a Hot>,
    /// your picture (or the GIF's frame showing now), already 640 x 480, premultiplied RGBA
    pub picture: Option<&'a [u8]>,
    pub picture_name: &'a str,
    pub picture_moves: bool,
}

fn deg(c: Option<f64>, unit_f: bool) -> String {
    match c {
        Some(v) => format!("{:.0}°", crate::temp_in(v, unit_f)),
        None => "—".into(),
    }
}
fn deg_u(c: Option<f64>, unit_f: bool) -> String {
    match c {
        Some(v) => format!("{:.0}°{}", crate::temp_in(v, unit_f), if unit_f { "F" } else { "C" }),
        None => "—".into(),
    }
}
fn pct(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "—".into())
}

/// What a ring or the bottom calls a value, and how it's written.
fn named(id: &str, d: &Data, unit_f: bool) -> (&'static str, String, Option<f32>) {
    match id {
        "cpu.temp" => ("CPU", deg(d.cpu_t, unit_f), d.cpu_t.map(|c| (c / 100.0) as f32)),
        "gpu.temp" => ("GPU", deg(d.gpu_t, unit_f), d.gpu_t.map(|c| (c / 100.0) as f32)),
        "coolant" => ("Coolant", deg(d.coolant_t, unit_f), d.coolant_t.map(|c| (c / 60.0) as f32)),
        "drive" => ("Drive", deg(d.drive_t, unit_f), d.drive_t.map(|c| (c / 80.0) as f32)),
        "cpu.use" => ("CPU load", pct(d.cpu_use), d.cpu_use.map(|v| (v / 100.0) as f32)),
        "gpu.use" => ("GPU load", pct(d.gpu_use), d.gpu_use.map(|v| (v / 100.0) as f32)),
        "fans" => ("Fans", d.fans.map(crate::commas).unwrap_or_else(|| "—".into()), None),
        "pump" => ("Pump", d.pump.map(crate::commas).unwrap_or_else(|| "—".into()), None),
        _ => ("", "—".into(), None),
    }
}

pub fn temps(pm: &mut Pixmap, x: &Ctx) {
    let (c, d) = (x.conf, x.data);
    glow(pm);
    let hot = x.hot.is_some();
    for (i, id) in [&c.ring_left, &c.ring_right].iter().enumerate() {
        let cx = if i == 0 { 170.0 } else { 470.0 };
        let (label, value, frac) = named(id, d, c.unit_f);
        let col = if hot { HOT } else if i == 0 { x.accent } else { GOLD };
        ring(pm, cx, 210.0, 118.0, frac.unwrap_or(0.0), col, 18.0);
        text(pm, &value, cx, 236.0, 72.0, true, TEXT, Align::Center);
        text(pm, if frac.is_some() || value != "—" { label } else { "not reported" }, cx, 268.0, 20.0, false, MUTED, Align::Center);
    }
    // along the bottom: "Coolant 86°F   Fans 1,150   Pump 2,400"
    let items: Vec<(String, String)> = c
        .bottom
        .iter()
        .map(|id| {
            let (l, v, _) = named(id, d, c.unit_f);
            let v = match id.as_str() {
                "coolant" | "drive" => deg_u(d.value(id), c.unit_f),
                _ => v,
            };
            (l.to_string(), v)
        })
        .collect();
    let gap = 44.0;
    let widths: Vec<f32> = items.iter().map(|(l, v)| width(l, 21.0, false) + 7.0 + width(v, 21.0, true)).collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * (items.len().saturating_sub(1)) as f32;
    let mut px = W / 2.0 - total / 2.0;
    for ((l, v), w) in items.iter().zip(widths) {
        let lw = text(pm, l, px, 448.0, 21.0, false, MUTED, Align::Left);
        text(pm, v, px + lw + 7.0, 448.0, 21.0, true, TEXT, Align::Left);
        px += w + gap;
    }
    if let Some(h) = x.hot {
        if let Some(r) = Rect::from_xywh(0.0, 0.0, W, 54.0) {
            pm.fill_rect(r, &paint(HOT), Transform::identity(), None);
        }
        text(pm, &h.words(c.unit_f), W / 2.0, 36.0, 22.0, true, hex("1c0806"), Align::Center);
    }
}

pub fn clock(pm: &mut Pixmap, x: &Ctx) {
    let (c, d) = (x.conf, x.data);
    glow(pm);
    let (h, m) = d.local();
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    text(pm, &format!("{h12}:{m:02}"), W / 2.0, 222.0, 150.0, true, TEXT, Align::Center);
    text(pm, &d.date_words(), W / 2.0, 280.0, 28.0, false, x.accent, Align::Center);
    let mut bits = vec![format!("CPU {}", deg_u(d.cpu_t, c.unit_f)), format!("GPU {}", deg_u(d.gpu_t, c.unit_f))];
    if let Some(w) = d.weather {
        bits.push(format!("{} outside", deg_u(Some(w), c.unit_f)));
    }
    text(pm, &bits.join(" · "), W / 2.0, 448.0, 22.0, false, MUTED, Align::Center);
}

pub fn game(pm: &mut Pixmap, x: &Ctx) {
    let (c, d) = (x.conf, x.data);
    pm.fill(rgb(BG));
    linear(pm, (0.0, 0.0), (W * 0.55, H * 0.95), &[(0.0, hex("20303a")), (0.7, BG)]);
    let name = d.game.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| "No game running".into());
    let shown = crate::face::fit(&name, 23.0, true, 400.0);
    let w = text(pm, &shown, 40.0, 60.0, 23.0, true, TEXT, Align::Left);
    if d.game.is_some() {
        text(pm, " · playing", 40.0 + w, 60.0, 23.0, false, MUTED, Align::Left);
    }
    let show = |k: &str| c.game_show.iter().any(|s| s == k);
    if show("fps") {
        text(pm, &d.fps.map(|f| format!("{f:.0}")).unwrap_or_else(|| "—".into()), 36.0, 222.0, 150.0, true, TEXT, Align::Left);
        text(pm, if d.fps.is_some() { "frames a second" } else { "frames a second: not reported" }, 40.0, 262.0, 23.0, false, MUTED, Align::Left);
    }
    let mut rows: Vec<(&str, String, f32)> = Vec::new();
    if show("gpu.temp") {
        rows.push(("GPU", deg_u(d.gpu_t, c.unit_f), d.gpu_t.map(|t| (t / 100.0) as f32).unwrap_or(0.0)));
    }
    if show("gpu.use") {
        rows.push(("GPU load", pct(d.gpu_use), d.gpu_use.map(|v| (v / 100.0) as f32).unwrap_or(0.0)));
    }
    if show("cpu.use") {
        rows.push(("CPU", pct(d.cpu_use), d.cpu_use.map(|v| (v / 100.0) as f32).unwrap_or(0.0)));
    }
    if show("vram") {
        rows.push(("VRAM", d.vram.map(|(u, t)| format!("{u:.1} of {t:.0} GB")).unwrap_or_else(|| "—".into()), d.vram.map(|(u, t)| (u / t) as f32).unwrap_or(0.0)));
    }
    let (rx, rw) = (370.0, 230.0);
    for (i, (l, v, f)) in rows.iter().enumerate() {
        let y = 116.0 + i as f32 * 72.0;
        text(pm, l, rx, y, 20.0, false, MUTED, Align::Left);
        text(pm, v, rx + rw, y, 20.0, true, TEXT, Align::Right);
        bar(pm, rx, y + 12.0, rw, 8.0, *f, x.accent);
    }
    if show("played") {
        if let Some(g) = &d.game {
            let mins = (d.now.max(0) as u64).saturating_sub(g.since);
            let mut l = format!("Played {}", crate::played(mins));
            if !d.screen_word.is_empty() {
                l.push_str(&format!(" · {}", d.screen_word));
            }
            text(pm, &l, 40.0, 452.0, 20.0, false, MUTED, Align::Left);
        }
    }
}

pub fn picture(pm: &mut Pixmap, x: &Ctx) {
    match x.picture {
        Some(px) if px.len() == pm.data().len() => pm.data_mut().copy_from_slice(px),
        _ => {
            pm.fill(rgb(BG));
            radial(pm, W * 0.3, H * 0.4, W * 0.75, &[(0.0, hex("ffb36b")), (0.25, hex("ff7a3d")), (0.6, hex("6b2a3e")), (1.0, hex("1b1026"))]);
            text(pm, "Pick a picture or GIF", W / 2.0, H / 2.0, 30.0, true, TEXT, Align::Center);
            text(pm, "in Hearth Cooler Screen", W / 2.0, H / 2.0 + 36.0, 22.0, false, TEXT, Align::Center);
            return;
        }
    }
    if !x.picture_name.is_empty() {
        let cap = if x.picture_moves { format!("{} · plays on its own", x.picture_name) } else { x.picture_name.to_string() };
        let w = width(&cap, 18.0, false);
        let mut p = Paint::default();
        p.set_color(Color::from_rgba8(0, 0, 0, 115));
        fill_rrect(pm, 24.0, H - 56.0, w + 24.0, 34.0, 8.0, &p);
        text(pm, &cap, 36.0, H - 33.0, 18.0, false, TEXT, Align::Left);
    }
}

pub fn music(pm: &mut Pixmap, x: &Ctx) {
    let d = x.data;
    glow(pm);
    let mut art = Paint::default();
    art.anti_alias = true;
    let st = vec![GradientStop::new(0.0, rgb(x.accent)), GradientStop::new(1.0, rgb(hex("6b2a3e")))];
    if let Some(sh) = LinearGradient::new(Point::from_xy(44.0, 70.0), Point::from_xy(294.0, 320.0), st, SpreadMode::Pad, Transform::identity()) {
        art.shader = sh;
    }
    fill_rrect(pm, 44.0, 70.0, 250.0, 250.0, 14.0, &art);
    let Some(s) = &d.song else {
        text(pm, "Nothing playing", 326.0, 190.0, 32.0, true, TEXT, Align::Left);
        return;
    };
    text(pm, "Now playing", 326.0, 128.0, 20.0, false, MUTED, Align::Left);
    text(pm, &fit(&s.title, 40.0, true, 290.0), 326.0, 178.0, 40.0, true, TEXT, Align::Left);
    text(pm, &fit(&s.artist, 22.0, false, 290.0), 326.0, 212.0, 22.0, false, x.accent, Align::Left);
    let f = if s.len > 0.0 { (s.pos / s.len) as f32 } else { 0.0 };
    bar(pm, 44.0, 398.0, W - 88.0, 8.0, f, x.accent);
    let mmss = |t: f64| format!("{}:{:02}", (t / 60.0) as u64, (t % 60.0) as u64);
    text(pm, &mmss(s.pos), 44.0, 434.0, 18.0, false, MUTED, Align::Left);
    if s.len > 0.0 {
        text(pm, &mmss(s.len), W - 44.0, 434.0, 18.0, false, MUTED, Align::Right);
    }
}

/// Ithil's face: her room (room.rs) in the look and style she has, with her words in a bubble over it while they're
/// new (the Ithil room boards). If her room's picture can't be read, her orb from board 1 instead.
pub fn ithil(pm: &mut Pixmap, x: &Ctx) {
    let c = x.conf;
    let name = crate::room::art_name(c, x.data);
    match crate::room::art(&name) {
        Some(px) if px.len() == pm.data().len() => pm.data_mut().copy_from_slice(px),
        _ => return ithil_orb(pm, x),
    }
    if crate::room::says_now(c, x.data) {
        if let Some(t) = &x.data.ithil {
            bubble(pm, t);
        }
    }
}

/// Her words in a white bubble at the top right, its tail toward her (the boards': 300 wide, 15 px words).
fn bubble(pm: &mut Pixmap, words: &str) {
    const INK: [u8; 3] = [0x1d, 0x1a, 0x22];
    let (bw, px, lh) = (300.0, 15.0, 22.0);
    let mut lines: Vec<String> = Vec::new();
    for w in words.split_whitespace() {
        let joined = lines.last().map(|l| format!("{l} {w}"));
        match joined {
            Some(j) if width(&j, px, true) <= bw - 28.0 => {
                if let Some(l) = lines.last_mut() {
                    *l = j;
                }
            }
            _ => lines.push(w.to_string()),
        }
    }
    if lines.len() > 4 {
        lines.truncate(4);
        let last = lines[3].clone();
        lines[3] = fit(&format!("{last}…"), px, true, bw - 28.0);
    }
    let bh = 20.0 + lines.len() as f32 * lh;
    let (bx, by) = (W - bw - 14.0, 14.0);
    let mut p = paint(hex("fbf7f1"));
    p.set_color(Color::from_rgba8(0xfb, 0xf7, 0xf1, 245));
    fill_rrect(pm, bx, by, bw, bh, 12.0, &p);
    let mut tail = PathBuilder::new();
    tail.move_to(bx + 60.0, by + bh);
    tail.line_to(bx + 42.0, by + bh + 22.0);
    tail.line_to(bx + 76.0, by + bh);
    tail.close();
    if let Some(t) = tail.finish() {
        pm.fill_path(&t, &p, FillRule::Winding, Transform::identity(), None);
    }
    for (i, l) in lines.iter().enumerate() {
        text(pm, l, bx + 14.0, by + 25.0 + i as f32 * lh, px, true, INK, Align::Left);
    }
}

/// Board 1's Ithil: her orb with eyes, what she says, Ithil · listening.
fn ithil_orb(pm: &mut Pixmap, x: &Ctx) {
    pm.fill(rgb(BG));
    radial(pm, W / 2.0, H * 0.4, W * 0.7, &[(0.0, hex("2c2340")), (1.0, BG)]);
    radial_circle(pm, 320.0, 156.0, 100.0, &[(0.0, hex("bfb3ff")), (0.6, hex("6b5bd6")), (1.0, hex("2c2340"))]);
    for ex in [287.0, 353.0] {
        if let Some(p) = PathBuilder::from_oval(Rect::from_xywh(ex - 11.0, 140.0, 22.0, 30.0).unwrap_or(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap())) {
            pm.fill_path(&p, &paint(hex("1b1530")), FillRule::Winding, Transform::identity(), None);
        }
    }
    match &x.data.ithil {
        Some(t) => {
            wrapped(pm, &format!("\u{201c}{t}\u{201d}"), W / 2.0, 318.0, 520.0, 27.0, 36.0, TEXT);
        }
        None => {
            wrapped(pm, "Ithil hasn't said anything for the cooler's screen yet.", W / 2.0, 318.0, 520.0, 24.0, 32.0, MUTED);
        }
    }
    text(pm, "Ithil · listening", W / 2.0, 458.0, 18.0, false, MUTED, Align::Center);
}

fn radial_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, stops: &[(f32, [u8; 3])]) {
    let st: Vec<GradientStop> = stops.iter().map(|(p, c)| GradientStop::new(*p, rgb(*c))).collect();
    let Some(sh) = RadialGradient::new(Point::from_xy(cx, cy - r * 0.1), Point::from_xy(cx, cy - r * 0.1), r * 1.05, st, SpreadMode::Pad, Transform::identity()) else { return };
    let p = Paint { shader: sh, anti_alias: true, ..Paint::default() };
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
    }
}

/// Words cut to fit `max` wide ("A long name…").
pub fn fit(s: &str, px: f32, bold: bool, max: f32) -> String {
    if width(s, px, bold) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        if width(&format!("{out}{ch}…"), px, bold) > max {
            break;
        }
        out.push(ch);
    }
    format!("{}…", out.trim_end())
}

/// One face drawn, then the brightness and the turn applied (the picture the cooler's screen shows).
pub fn draw(face: &str, x: &Ctx, brightness: u32, upside_down: bool) -> Pixmap {
    let mut pm = Pixmap::new(crate::W, crate::H).expect("640 x 480");
    match face {
        "clock" => clock(&mut pm, x),
        "game" => game(&mut pm, x),
        "picture" => picture(&mut pm, x),
        "music" => music(&mut pm, x),
        "ithil" => ithil(&mut pm, x),
        _ => temps(&mut pm, x),
    }
    finish(&mut pm, brightness, upside_down);
    pm
}

/// Brightness (the screen's own can't be set over DisplayPort: the picture is dimmed instead) and the 180° turn.
pub fn finish(pm: &mut Pixmap, brightness: u32, upside_down: bool) {
    let b = brightness.clamp(5, 100);
    let data = pm.data_mut();
    if b < 100 {
        for px in data.chunks_exact_mut(4) {
            for v in px.iter_mut().take(3) {
                *v = (*v as u32 * b / 100) as u8;
            }
        }
    }
    if upside_down {
        let n = data.len() / 4;
        for i in 0..n / 2 {
            let j = n - 1 - i;
            for k in 0..4 {
                data.swap(i * 4 + k, j * 4 + k);
            }
        }
    }
}

/// The accent the person picked (their look), as the faces use it.
pub fn accent_of(p: &hearth_ui::Pal) -> [u8; 3] {
    let c = p.accent;
    [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8]
}

/// A picture made to fill the screen (cut to 4:3 from its middle), premultiplied RGBA.
pub fn cover(img: &image::RgbaImage) -> Vec<u8> {
    let (iw, ih) = (img.width().max(1) as f32, img.height().max(1) as f32);
    let scale = (W / iw).max(H / ih);
    let (cw, ch) = (W / scale, H / scale);
    let (ox, oy) = ((iw - cw) / 2.0, (ih - ch) / 2.0);
    let mut out = vec![0u8; (crate::W * crate::H * 4) as usize];
    for y in 0..crate::H {
        for x in 0..crate::W {
            let sx = (ox + (x as f32 + 0.5) / scale).clamp(0.0, iw - 1.0) as u32;
            let sy = (oy + (y as f32 + 0.5) / scale).clamp(0.0, ih - 1.0) as u32;
            let p = img.get_pixel(sx, sy).0;
            let a = p[3] as u32;
            let i = ((y * crate::W + x) * 4) as usize;
            // over the screen's black
            out[i] = (p[0] as u32 * a / 255) as u8;
            out[i + 1] = (p[1] as u32 * a / 255) as u8;
            out[i + 2] = (p[2] as u32 * a / 255) as u8;
            out[i + 3] = 255;
        }
    }
    out
}

/// Your picture or GIF, read once: its frames (each with how long it shows, ms) at the screen's size.
pub fn load_picture(path: &str) -> Result<Vec<(Vec<u8>, u32)>, String> {
    use image::AnimationDecoder;
    let p = std::path::Path::new(path);
    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("gif")).unwrap_or(false) {
        let f = std::fs::File::open(p).map_err(|e| format!("Couldn't open {path}: {e}"))?;
        let dec = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(f)).map_err(|e| format!("Couldn't read the GIF: {e}"))?;
        let mut out = Vec::new();
        for fr in dec.into_frames().take(600) {
            let fr = fr.map_err(|e| format!("Couldn't read the GIF: {e}"))?;
            let (n, d) = fr.delay().numer_denom_ms();
            let ms = (n / d.max(1)).clamp(20, 10_000);
            out.push((cover(fr.buffer()), ms));
        }
        if out.is_empty() {
            return Err("The GIF has no pictures in it".into());
        }
        return Ok(out);
    }
    let img = image::open(p).map_err(|e| format!("Couldn't read {}: {e}", p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()))?;
    Ok(vec![(cover(&img.to_rgba8()), 0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Data;

    fn ctx<'a>(c: &'a Conf, d: &'a Data, hot: Option<&'a Hot>) -> Ctx<'a> {
        Ctx { conf: c, data: d, accent: hex("ff8a3d"), hot, picture: None, picture_name: "", picture_moves: false }
    }

    #[test]
    fn every_face_draws_at_the_screens_size() {
        let c = Conf::default();
        let d = Data { cpu_t: Some(42.0), gpu_t: Some(55.0), ..Data::default() };
        for f in ["temps", "clock", "game", "picture", "music", "ithil"] {
            let pm = draw(f, &ctx(&c, &d, None), 100, false);
            assert_eq!((pm.width(), pm.height()), (640, 480));
            assert!(pm.data().chunks_exact(4).all(|p| p[3] == 255), "{f}: the screen has no see-through parts");
        }
    }

    #[test]
    fn ithils_room_with_her_words_in_a_bubble() {
        let c = Conf::default();
        let mut d = Data { now: 1_796_515_200 + 12 * 3600, ..Data::default() };
        let quiet = draw("ithil", &ctx(&c, &d, None), 100, false);
        let room = crate::room::art(&crate::room::art_name(&c, &d)).unwrap();
        assert_eq!(quiet.data(), room, "no words: just her room, as rendered");
        d.ithil = Some("The coolant's a calm 86°F. Want me to start your Iron Horizon save?".into());
        d.ithil_at = d.now * 1000;
        let says = draw("ithil", &ctx(&c, &d, None), 100, false);
        let at = |pm: &Pixmap, x: usize, y: usize| pm.data()[(y * 640 + x) * 4..(y * 640 + x) * 4 + 3].to_vec();
        let paper = at(&says, 640 - 14 - 290, 20);
        assert!(paper.iter().all(|v| *v > 230), "the bubble's white at the top right: {paper:?}");
        assert_ne!(says.data(), quiet.data());
    }

    #[test]
    fn the_hot_line_is_drawn_at_the_top() {
        let c = Conf::default();
        let d = Data { cpu_t: Some(90.0), ..Data::default() };
        let h = Hot::Part("CPU", 90.0);
        let pm = draw("temps", &ctx(&c, &d, Some(&h)), 100, false);
        let top = &pm.data()[(10 * 640 + 5) * 4..(10 * 640 + 5) * 4 + 3];
        assert_eq!(top, &HOT, "board 5's orange line");
    }

    #[test]
    fn brightness_and_the_turn() {
        let mut pm = Pixmap::new(2, 1).unwrap();
        pm.data_mut().copy_from_slice(&[200, 100, 50, 255, 10, 20, 30, 255]);
        finish(&mut pm, 50, true);
        assert_eq!(pm.data(), &[5, 10, 15, 255, 100, 50, 25, 255]);
    }

    #[test]
    fn a_picture_fills_the_screen_from_its_middle() {
        let mut img = image::RgbaImage::new(1600, 900);
        for (x, _, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba(if x < 800 { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
        }
        let out = cover(&img);
        assert_eq!(out.len(), 640 * 480 * 4);
        assert_eq!(&out[0..3], &[255, 0, 0]);
        assert_eq!(&out[(639) * 4..(639) * 4 + 3], &[0, 0, 255]);
    }
}
