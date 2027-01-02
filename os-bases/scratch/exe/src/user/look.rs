//! How the desktop looks: its colors, how big things are, and what the standard parts of a window are drawn with.

use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, Mutex};

use super::desk;
use crate::gdi::{self, draw::{swap, Surf}, region::Rect, text};

/// Colors as 0xRRGGBB.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub dark: bool, pub page: u32, pub panel: u32, pub bar: u32, pub field: u32, pub field_line: u32, pub popup: u32, pub hot: u32, pub button: u32, pub button_hot: u32, pub text: u32, pub dim: u32, pub line: u32, pub accent: u32, pub on_accent: u32, pub select: u32, pub on_select: u32 }

const DARK: Look = Look { dark: true, page: 0x1f1f21, panel: 0x29292c, bar: 0x232325, field: 0x1b1b1d, field_line: 0x3c3c3e, popup: 0x29292c, hot: 0x39393c, button: 0x3f3f44, button_hot: 0x4a4a50, text: 0xececee, dim: 0xa3a3a8, line: 0x3a3a3c, accent: 0xf7630c, on_accent: 0x1b0b02, select: 0x6b3313, on_select: 0xffffff };
const LIGHT: Look = Look { dark: false, page: 0xfafafb, panel: 0xf1f1f4, bar: 0xf3f3f5, field: 0xffffff, field_line: 0xcccccf, popup: 0xffffff, hot: 0xe6e6eb, button: 0xe2e2e7, button_hot: 0xd6d6dc, text: 0x1a1a1c, dim: 0x66666b, line: 0xd8d8dc, accent: 0xf7630c, on_accent: 0x1b0b02, select: 0xfbc4a3, on_select: 0x1a1a1c };

fn brightness(c: u32) -> u32 { ((c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114) / 1000 }
fn made(t: &str) -> Look {
    let v: serde_json::Value = serde_json::from_str(t).unwrap_or_default();
    let c = |k: &str| v[k].as_str().and_then(|s| u32::from_str_radix(s.trim_start_matches('#').get(..6)?, 16).ok());
    let mut l = if c("surface").is_some_and(|c| brightness(c) > 128) { LIGHT } else { DARK };
    if let Some(a) = c("primary_container").filter(|_| v["surface"].is_string()) {
        l.accent = a;
        l.on_accent = if brightness(a) > 110 { gdi::draw::mix(0x000000, a, 28) & 0xffffff } else { 0xffffff };
        l.select = gdi::draw::mix(l.page, a, if l.dark { 92 } else { 95 }) & 0xffffff;
        l.on_select = if brightness(l.select) > 140 { 0x1a1a1c } else { 0xffffff };
    }
    l
}

static LOOK: Mutex<Option<(Look, Option<std::time::SystemTime>)>> = Mutex::new(None);
fn file() -> std::path::PathBuf { std::env::var_os("XDG_STATE_HOME").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")).join("brackhorn/colors.json") }
fn when() -> Option<std::time::SystemTime> { std::fs::metadata(file()).and_then(|m| m.modified()).ok() }
pub fn look() -> Look { LOOK.lock().unwrap().get_or_insert_with(|| (made(&std::fs::read_to_string(file()).unwrap_or_default()), when())).0 }
/// Whether the desktop's colors were changed since.
pub fn changed() -> bool {
    let w = when();
    let mut l = LOOK.lock().unwrap();
    let Some((was, at)) = *l else { return false };
    if at == w { return false }
    let new = made(&std::fs::read_to_string(file()).unwrap_or_default());
    *l = Some((new, w));
    new != was
}

/// GetSysColor's numbers, as COLORREF.
pub fn sys(i: i32) -> u32 {
    let l = look();
    swap(match i {
        0 => l.panel, 1 => l.page, 2 | 9 | 27 => l.bar, 3 | 11 | 28 => l.page, 4 | 30 => l.bar, 5 => l.page, 6 => l.line, 7 | 8 | 18 | 23 => l.text, 10 => l.line, 12 => l.panel, 13 | 29 => l.select, 14 => l.on_select,
        15 => l.page, 16 => l.line, 17 => l.dim, 19 => l.dim, 20 | 22 => l.hot, 21 => l.line, 24 => l.popup, 26 => l.accent, 40 => l.field, _ => l.page,
    })
}
/// The colors a window's device context begins with. Black on white is right for a window that says it's white; one that leaves it to Windows
/// gets the desktop's.
pub fn paper(hwnd: usize) -> (u32, u32) {
    let Some(b) = super::w(hwnd, |w| w.class.brush) else { return (0, 0xffffff) };
    match b { 1..=64 => (sys(8), sys(b as i32 - 1)), _ => match gdi::brush_of(b) { gdi::Brush::Solid(c) if brightness(c) < 100 => (0xffffff, c), _ => (0, 0xffffff) } }
}
/// The color a text is written in, so that it can be read. A program that leaves one of the two colors to Windows and picks the other itself was made for
/// a light desktop: on a dark one its letters would be light on its own light ground, or its black ones on the desktop's dark. `ink` and `paper` as 0xRRGGBB;
/// without a paper, what's there under `r` already is looked at.
pub fn ink_on(s: &Surf, r: Rect, ink: u32, paper: Option<u32>) -> u32 {
    let l = look();
    if !l.dark || s.bits.mono() { return ink }
    let (x, y) = ((r.l + r.r) / 2, (r.t + r.b) / 2);
    let Some(on) = paper.or_else(|| s.look(x, y)).or_else(|| s.look(r.l, y)).or_else(|| s.look(r.r - 1, y)) else { return ink };
    readable(&l, ink, on)
}
fn readable(l: &Look, ink: u32, on: u32) -> u32 {
    if ink == l.text && brightness(on) > 150 { return LIGHT.text }
    if brightness(ink) < 75 && [l.page, l.panel, l.bar, l.field, l.popup, l.hot, l.button].contains(&on) { return if ink == 0 { l.text } else { l.dim } }
    ink
}

/// 0: it knows nothing of sizes, and is made bigger whole. 1: it asks once. 2: it follows from screen to screen.
static AWARE: AtomicU32 = AtomicU32::new(99);
/// How big the desktop wants things, in 120ths.
static SCALE: AtomicU32 = AtomicU32::new(0);
pub fn aware() -> u32 {
    let a = AWARE.load(Relaxed);
    if a != 99 { return a }
    // (what it says about itself in its manifest)
    let t = super::res::manifest().to_lowercase();
    let said = |tag: &str| t.split(&format!("<{tag}")).nth(1).and_then(|r| r.split_once('>')).map(|r| r.1.split('<').next().unwrap_or("").to_string()).unwrap_or_default();
    let a = if said("dpiawareness").contains("permonitor") || said("dpiaware").contains("pm") || said("dpiaware").contains("per monitor") { 2 } else if said("dpiawareness").contains("system") || said("dpiaware").contains("true") { 1 } else { 0 };
    let _ = AWARE.compare_exchange(99, a, Relaxed, Relaxed);
    AWARE.load(Relaxed)
}
pub fn set_aware(a: u32) -> bool { if AWARE.load(Relaxed) == a { return true } AWARE.store(a, Relaxed); true }
pub fn scale120() -> u32 { if aware() == 0 { return 120 } let s = SCALE.load(Relaxed); if s != 0 { return s } let s = desk::info().scale; let _ = SCALE.compare_exchange(0, s, Relaxed, Relaxed); s }
pub fn set_scale(s: u32) { SCALE.store(s, Relaxed); }
/// A size the way the program counts: what's `n` at 100 %.
pub fn scaled(n: i32) -> i32 { let s = scale120() as i32; (n * s + 60) / 120 }
pub fn fine(n: f32) -> f32 { n * scale120() as f32 / 120.0 }
pub fn dpi() -> i32 { scaled(96) }
/// How big the screen is, the way the program counts.
pub fn screen() -> (i32, i32) { let i = desk::info(); (scaled(i.w), scaled(i.h)) }
/// How high the desktop's bar at the bottom is.
pub fn bar() -> i32 { if desk::there() && desk::info().h > 400 { scaled(44) } else { 0 } }
/// The screen without it.
pub fn work() -> Rect { let (w, h) = screen(); Rect::new(0, 0, w, h - bar()) }
/// How high the desktop's own title bar is.
pub fn title() -> i32 { scaled(38) }
pub fn menu_bar() -> i32 { scaled(32) }

pub fn ui_font() -> std::sync::Arc<text::Font> { gdi::font(gdi::GUI_FONT) }

// ---- marks, drawn instead of taken from a font
pub fn check(s: &Surf, r: Rect, c: u32) { let (x, y, w) = (r.l as f64, r.t as f64, r.w() as f64); s.stroke(&vec![vec![(x + w * 0.27, y + w * 0.52), (x + w * 0.43, y + w * 0.68), (x + w * 0.74, y + w * 0.34)]], false, (w / 9.0).max(1.4), c, 13); }
/// A small filled arrow in the middle of `r`. `way`: 0 down, 1 up, 2 left, 3 right.
pub fn arrow(s: &Surf, r: Rect, way: u32, c: u32) {
    let (x, y, k) = ((r.l + r.r) as f64 / 2.0, (r.t + r.b) as f64 / 2.0, fine(1.0) as f64);
    let (a, b) = (4.0 * k, 2.6 * k);
    let p = match way { 0 => vec![(x - a, y - b), (x + a, y - b), (x, y + b * 1.2)], 1 => vec![(x - a, y + b), (x + a, y + b), (x, y - b * 1.2)], 2 => vec![(x + b, y - a), (x + b, y + a), (x - b * 1.2, y)], _ => vec![(x - b, y - a), (x - b, y + a), (x + b * 1.2, y)] };
    s.shape(&vec![p], true, true, &gdi::draw::Ink::Solid(c), 13);
}
/// A thin one like those of the desktop's menus.
pub fn chevron(s: &Surf, r: Rect, way: u32, c: u32) {
    let (x, y, k) = ((r.l + r.r) as f64 / 2.0, (r.t + r.b) as f64 / 2.0, fine(1.0) as f64);
    let (a, b) = (4.0 * k, 2.0 * k);
    let p = match way { 0 => vec![(x - a, y - b), (x, y + b), (x + a, y - b)], 1 => vec![(x - a, y + b), (x, y - b), (x + a, y + b)], 2 => vec![(x + b, y - a), (x - b, y), (x + b, y + a)], _ => vec![(x - b, y - a), (x + b, y), (x - b, y + a)] };
    s.stroke(&vec![p], false, 1.3 * k, c, 13);
}
pub fn cross(s: &Surf, r: Rect, c: u32) { let (x, y, a) = ((r.l + r.r) as f64 / 2.0, (r.t + r.b) as f64 / 2.0, 4.0 * fine(1.0) as f64); s.stroke(&vec![vec![(x - a, y - a), (x + a, y + a)], vec![(x + a, y - a), (x - a, y + a)]], false, 1.4 * fine(1.0) as f64, c, 13); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktops_colors_are_followed() {
        assert_eq!(made(""), DARK);
        let l = made(r##"{"surface":"#1f1f21","primary_container":"#f7630c"}"##);
        assert!(l.dark && l.accent == 0xf7630c && brightness(l.on_accent) < 60);
        // (as the approved picture has it)
        let d = |a: u32, b: u32, s: u32| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs();
        assert!([0, 8, 16].iter().all(|s| d(l.select, 0x6b3313, *s) < 8), "{:x}", l.select);
        // what a program leaves to us can be read on what it picked itself, and the other way round; what it picked both of stays as it is
        let l2 = made("");
        assert_eq!([readable(&l2, l2.text, 0xcddef5), readable(&l2, 0, l2.page), readable(&l2, l2.text, l2.page), readable(&l2, 0, 0xffffff), readable(&l2, 0x101010, 0x202020)], [LIGHT.text, l2.text, l2.text, 0, 0x101010]);
        let l = made(r##"{"surface":"#ffffff","primary_container":"#0078d7"}"##);
        assert!(!l.dark && l.on_accent == 0xffffff && l.accent == 0x0078d7);
    }
}
