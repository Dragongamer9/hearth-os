//! Picking a color (ChooseColor): the usual ones, the program's own sixteen, and any other by hand.

use super::*;
use crate::{facts::ui::*, gdi::draw::{swap, Bits, Ink}};

/// `rgb` is what counts; hue, saturation and brightness (0 to 1) are kept beside it, because a grey has no hue of its own.
struct Color { p: Theirs, hook: Hook, rgb: u32, was: u32, hsv: [f32; 3], own: [u32; 16], next: usize, busy: bool }
static OPEN: Kept<Color> = Kept::new();

const USUAL: usize = 100; const OWN: usize = 101; const SHADE: usize = 102; const HUE: usize = 103; const SHOWN: usize = 104; const ADD: usize = 105;
const HEX: usize = 110; const RED: usize = 111; const HELP: usize = 9;
const ACROSS: i32 = 8;

pub fn rgb([h, s, v]: [f32; 3]) -> u32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let part = |n: f32| { let k = (n + h) % 6.0; ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32 };
    part(5.0) << 16 | part(3.0) << 8 | part(1.0)
}
pub fn hsv(c: u32, hue: f32) -> [f32; 3] {
    let [r, g, b] = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let d = most - least;
    let h = if d == 0.0 { hue } else if most == r { ((g - b) / d).rem_euclid(6.0) / 6.0 } else if most == g { ((b - r) / d + 2.0) / 6.0 } else { ((r - g) / d + 4.0) / 6.0 };
    [h, if most == 0.0 { 0.0 } else { d / most }, most]
}
/// The usual colors: eight hues from light to dark, and the greys.
pub fn usual(i: usize) -> u32 {
    let (col, row) = (i % 8, i / 8);
    if row == 5 { let v = (col * 255 / 7) as u32; return v << 16 | v << 8 | v }
    let (s, v) = [(0.35, 1.0), (0.65, 1.0), (1.0, 1.0), (1.0, 0.72), (1.0, 0.45)][row];
    rgb([[0.0, 0.075, 0.15, 0.33, 0.47, 0.58, 0.73, 0.88][col], s, v])
}
/// A color as people write it: #F7630C, f7630c or #f60.
pub fn read(t: &str) -> Option<u32> {
    let t = t.trim().trim_start_matches('#');
    let v = u32::from_str_radix(t, 16).ok()?;
    match t.len() { 6 => Some(v), 3 => Some([v >> 8 & 15, v >> 4 & 15, v & 15].iter().fold(0, |a, x| a << 8 | x * 17)), _ => None }
}

unsafe fn repaint(h: usize) { for id in [USUAL, OWN, SHADE, HUE, SHOWN] { let k = GetDlgItem(h, id as i32); if k != 0 { paint::again(k); } } }
/// Another color: every field but the one it's from says it.
unsafe fn pick(h: usize, c: u32, hsv_now: Option<[f32; 3]>, from: usize) {
    if OPEN.with(h, |o| { o.hsv = hsv_now.unwrap_or_else(|| hsv(c, o.hsv[0])); o.rgb = c; std::mem::replace(&mut o.busy, true) }) != Some(false) { return }
    if from != HEX { paint::say(GetDlgItem(h, HEX as i32), &format!("#{c:06X}")); }
    for i in 0..3 { if from != RED + i { paint::say(GetDlgItem(h, (RED + i) as i32), &(c >> (16 - 8 * i) & 255).to_string()); } }
    OPEN.with(h, |o| o.busy = false);
    repaint(h);
}

/// Squares of colors. The arrow keys go from one to the next.
unsafe fn squares(k: usize, m: u32, a: usize, b: isize) -> Option<isize> {
    let (h, own) = (parent_of(k), id_of(k) == OWN);
    let (z, step) = (look::scaled(26), look::scaled(30));
    let n = if own { 16 } else { 48 };
    let color = |i: usize| if own { OPEN.with(h, |o| o.own[i]).unwrap_or(0) } else { usual(i) };
    let at = |b: isize| { let p = crate::user::unpack(b); let (x, y) = (p.x / step, p.y / step); let i = (y * ACROSS + x) as usize; (p.x >= 0 && p.y >= 0 && x < ACROSS && p.x % step < z && p.y % step < z && i < n).then_some(i) };
    let chosen = || { let now = OPEN.with(h, |o| (o.rgb, o.next)).unwrap_or_default(); if own && color(now.1) == now.0 { Some(now.1) } else { (0..n).find(|i| color(*i) == now.0) } };
    Some(match m {
        WM_PAINT => {
            let (on, l) = (chosen(), look::look());
            drawn(k, |_, s, _| for i in 0..n {
                let (x, y) = (i as i32 % ACROSS * step, i as i32 / ACROSS * step);
                let r = Rect::new(x, y, x + z, y + z);
                s.round(r, look::fine(6.0), Some(color(i)), Some((l.line, look::fine(1.0))));
                if on == Some(i) { s.round(r, look::fine(6.0), None, Some((if has_keys(k) { l.accent } else { l.text }, look::fine(2.0)))); s.round(r.inner(look::scaled(2), look::scaled(2)), look::fine(4.0), None, Some((l.page, look::fine(1.0)))); }
                else if on.is_none() && i == 0 && has_keys(k) { marked(s, r, look::fine(6.0)); }
            });
            0
        }
        WM_GETDLGCODE => DLGC_WANTARROWS as isize,
        WM_LBUTTONDOWN => { input::focus(k); if let Some(i) = at(b) { if own { OPEN.with(h, |o| o.next = i); } pick(h, color(i), None, 0); } 0 }
        WM_LBUTTONDBLCLK => { if at(b).is_some() { msg::post(h, WM_COMMAND, 1, 0); } 0 }
        WM_KEYDOWN => {
            let i = chosen().unwrap_or(0) as i32;
            let to = match a as u32 { VK_LEFT => i - 1, VK_RIGHT => i + 1, VK_UP => i - ACROSS, VK_DOWN => i + ACROSS, VK_HOME => 0, VK_END => n as i32 - 1, VK_SPACE => i, _ => return Some(0) };
            if (0..n as i32).contains(&to) { if own { OPEN.with(h, |o| o.next = to as usize); } pick(h, color(to as usize), None, 0); }
            0
        }
        _ => return None,
    })
}
/// The field of one hue (to the right more of it, upwards brighter), and the strip of all hues beside it.
unsafe fn shades(k: usize, m: u32, a: usize, b: isize) -> Option<isize> {
    let (h, hue) = (parent_of(k), id_of(k) == HUE);
    let z = crate::user::size_of(k, false);
    let now = || OPEN.with(h, |o| o.hsv).unwrap_or_default();
    let take = |p: crate::gdi::region::Point| {
        let mut v = now();
        let (x, y) = ((p.x as f32 / (z.r - 1).max(1) as f32).clamp(0.0, 1.0), (p.y as f32 / (z.b - 1).max(1) as f32).clamp(0.0, 1.0));
        if hue { v[0] = y.min(0.9999); } else { (v[1], v[2]) = (x, 1.0 - y); }
        unsafe { pick(h, rgb(v), Some(v), 0) }
    };
    Some(match m {
        WM_PAINT => {
            let v = now();
            drawn(k, |_, s, r| {
                let b = Bits::screen(r.w(), r.h());
                for y in 0..r.h() {
                    let row = b.line(y, 0, r.w());
                    let f = y as f32 / (r.h() - 1).max(1) as f32;
                    if hue { row.fill(rgb([f.min(0.9999), 1.0, 1.0])); } else { for (x, d) in row.iter_mut().enumerate() { *d = rgb([v[0], x as f32 / (r.w() - 1).max(1) as f32, 1.0 - f]); } }
                }
                s.copy(r, &b, b.rect(), 0xcc, &Ink::None, None, false);
                let n = look::scaled(7);
                let (x, y) = if hue { (r.w() / 2, (v[0] * (r.h() - 1) as f32) as i32) } else { ((v[1] * (r.w() - 1) as f32) as i32, ((1.0 - v[2]) * (r.h() - 1) as f32) as i32) };
                let at = if hue { Rect::new(r.l, y - look::scaled(3), r.r, y + look::scaled(4)) } else { Rect::new(x - n, y - n, x + n, y + n) };
                // (dark and light, so it's seen on every color)
                s.round(at, 99.0, None, Some((0x000000, look::fine(4.0))));
                s.round(at, 99.0, None, Some((0xffffff, look::fine(2.0))));
                if has_keys(k) { marked(s, r, 0.0); }
            });
            0
        }
        WM_GETDLGCODE => DLGC_WANTARROWS as isize,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { input::focus(k); input::SetCapture(k); take(crate::user::unpack(b)); 0 }
        WM_MOUSEMOVE => { if us(|u| u.capture) == k { take(crate::user::unpack(b)); } 0 }
        WM_LBUTTONUP => { if us(|u| u.capture) == k { input::ReleaseCapture(); } 0 }
        WM_KEYDOWN => {
            let mut v = now();
            let n = if input::held(VK_CONTROL) { 0.1 } else { 0.01 };
            let (x, y) = match a as u32 { VK_LEFT => (-n, 0.0), VK_RIGHT => (n, 0.0), VK_UP => (0.0, n), VK_DOWN => (0.0, -n), _ => return Some(0) };
            if hue { v[0] = (v[0] + x - y).clamp(0.0, 0.9999); } else { (v[1], v[2]) = ((v[1] + x).clamp(0.0, 1.0), (v[2] + y).clamp(0.0, 1.0)); }
            pick(h, rgb(v), Some(v), 0);
            0
        }
        _ => return None,
    })
}
/// The color as it is now, above the one it was.
unsafe fn shown(k: usize, m: u32, _a: usize, b: isize) -> Option<isize> {
    let h = parent_of(k);
    Some(match m {
        WM_PAINT => {
            let (now, was) = OPEN.with(h, |o| (o.rgb, o.was)).unwrap_or_default();
            drawn(k, |_, s, r| {
                let l = look::look();
                s.round(r, look::fine(8.0), Some(was), None);
                let half = Rect::new(r.l, r.t, r.r, (r.t + r.b) / 2);
                s.round(half, look::fine(8.0), Some(now), None);
                s.solid(Rect::new(half.l, half.b - look::scaled(10), half.r, half.b), now);
                s.round(r, look::fine(8.0), None, Some((l.line, look::fine(1.0))));
            });
            0
        }
        // (a click on the old one takes it back)
        WM_LBUTTONDOWN => { let p = crate::user::unpack(b); if p.y > crate::user::size_of(k, false).b / 2 { let was = OPEN.with(h, |o| o.was).unwrap_or(0); pick(h, was, None, 0); } 0 }
        _ => return None,
    })
}

unsafe extern "win64" fn window_proc(h: usize, m: u32, a: usize, b: isize) -> isize {
    let Some((p, hook, c)) = OPEN.with(h, |o| (o.p, o.hook, o.rgb)) else { return 0 };
    if m == WM_COMMAND && a & 0xffff == 1 && a >> 16 == 0 {
        // (the program may say this one won't do, by a message it has registered)
        let was = p.four("rgbResult");
        p.set_four("rgbResult", swap(c));
        if hook.says(h, misc_message(&convert::w0("commdlg_ColorOK")), 0, p.at as isize) { if exists(h) { p.set_four("rgbResult", was); } return 1 }
        EndDialog(h, 1);
        return 1
    }
    if hook.says(h, m, a, b) { return 1 }
    if m >= 0xc000 && m == misc_message(&convert::w0("commdlg_SetRGBColor")) { pick(h, swap(b as u32 & 0xff_ffff), None, 0); return 1 }
    if m != WM_COMMAND { return 0 }
    match (a & 0xffff, a >> 16) {
        (2, 0) => { EndDialog(h, 0); }
        (HELP, 0) => help(h, p.long("hwndOwner"), p.at),
        (ADD, 0) => { OPEN.with(h, |o| { o.own[o.next] = o.rgb; o.next = (o.next + 1) % 16; }); repaint(h); }
        (id @ HEX..=113, 0x300) => {
            if OPEN.with(h, |o| o.busy) != Some(false) { return 1 }
            let t = paint::said(GetDlgItem(h, id as i32));
            let c = if id == HEX { read(&t) } else { let at = 16 - 8 * (id - RED); t.trim().parse::<u32>().ok().filter(|v| *v < 256).map(|v| c & !(255 << at) | v << at) };
            if let Some(c) = c { pick(h, c, None, id); }
        }
        _ => return 0,
    }
    1
}

unsafe fn choose(at: usize, wide: bool) -> i32 {
    if at == 0 { return crate::shell::failed(CDERR_INITIALIZATION) }
    let p = Theirs::new(at, "CHOOSECOLORW");
    if p.four("lStructSize") as usize != p.size() { return crate::shell::failed(CDERR_STRUCTSIZE) }
    crate::shell::failed(0);
    let f = p.four("Flags");
    let (s, own_at) = (look::scaled, p.long("lpCustColors") as *mut u32);
    let mut own = [0xffffff; 16];
    if !own_at.is_null() { for (i, c) in own.iter_mut().enumerate() { *c = swap(own_at.add(i).read_unaligned() & 0xff_ffff); } }
    let first = if f & CC_RGBINIT != 0 { swap(p.four("rgbResult") & 0xff_ffff) } else { 0 };
    let full = f & CC_PREVENTFULLOPEN == 0;
    let size = if full { (s(572), s(420)) } else { (s(276), s(390)) };
    let Some(q) = window(p.long("hwndOwner"), "Color", size, window_proc, 1, 0) else { return crate::shell::failed(CDERR_DIALOGFAILURE) };
    let h = q.h;
    OPEN.put(h, Color { p, hook: Hook::new(f & CC_ENABLEHOOK != 0, p.long("lpfnHook"), wide), rgb: first, was: first, hsv: hsv(first, 0.0), own, next: 0, busy: false });
    let r = |x: i32, y: i32, w: i32, h: i32| Rect::new(s(x), s(y), s(x) + s(w), s(y) + s(h));
    label(h, "&Basic colors", r(20, 16, 236, 20));
    let begin = piece(h, squares, WS_TABSTOP | WS_GROUP, r(20, 38, 236, 176), USUAL);
    label(h, "&Custom colors", r(20, 226, 236, 20));
    piece(h, squares, WS_TABSTOP | WS_GROUP, r(20, 248, 236, 56), OWN);
    if full {
        kid(h, "Button", "&Add to custom colors", WS_TABSTOP | WS_GROUP, r(20, 316, 236, 32), ADD);
        label(h, "Any color", r(280, 16, 240, 20));
        piece(h, shades, WS_TABSTOP | WS_GROUP, r(280, 38, 240, 176), SHADE);
        piece(h, shades, WS_TABSTOP | WS_GROUP, r(532, 38, 20, 176), HUE);
        piece(h, shown, 0, r(280, 226, 84, 122), SHOWN);
        for (i, t) in ["He&x", "&Red", "&Green", "Bl&ue"].iter().enumerate() {
            let y = 226 + 32 * i as i32;
            label(h, t, r(384, y + 4, 54, 20));
            let e = kid(h, "Edit", "", WS_TABSTOP | WS_BORDER | 0x80 | if i > 0 { 0x2000 } else { 0 }, r(440, y, 112, 26), HEX + i);
            msg::send(e, 0xc5, if i == 0 { 7 } else { 3 }, 0);
        }
    }
    let mut row = vec![("OK", 1), ("Cancel", 2)];
    if f & CC_SHOWHELP != 0 { row.push(("&Help", HELP)); }
    buttons(h, size, &row, 1);
    pick(h, first, None, 0);
    OPEN.with(h, |o| o.hook).unwrap_or_default().says(h, WM_INITDIALOG, begin, at as isize);
    let ok = q.answer(begin) == 1;
    if let Some(o) = OPEN.take(h) {
        // (its own colors stay, also when no color was picked)
        if !own_at.is_null() { for (i, c) in o.own.iter().enumerate() { own_at.add(i).write_unaligned(swap(*c)); } }
    }
    ok as i32
}

/// The same for one of our own windows.
pub unsafe fn ask(owner: usize, c: u32) -> Option<u32> {
    static OWN: std::sync::Mutex<[u32; 16]> = std::sync::Mutex::new([0xffffff; 16]);
    let mut own = *OWN.lock().unwrap();
    let l = crate::com::Low::room(Theirs::new(0, "CHOOSECOLORW").size());
    let p = Theirs::new(l.at(), "CHOOSECOLORW");
    let colors = crate::com::Low::bytes(&own.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>());
    p.set_four("lStructSize", p.size() as u32);
    p.set_long("hwndOwner", owner);
    p.set_four("rgbResult", swap(c));
    p.set_long("lpCustColors", colors.at());
    p.set_four("Flags", CC_RGBINIT | CC_FULLOPEN);
    let ok = choose(l.at(), true) != 0;
    for (i, c) in own.iter_mut().enumerate() { *c = (colors.at() as *const u32).add(i).read_unaligned(); }
    *OWN.lock().unwrap() = own;
    ok.then(|| swap(p.four("rgbResult")))
}

win! {
    fn ChooseColorW(p: usize) -> i32 { choose(p, true) }
    fn ChooseColorA(p: usize) -> i32 { choose(p, false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_goes_to_hue_and_back() {
        for c in [0, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0xf7630c, 0x123456, 0x808080, 0xfe01ff, 0x00ffff] { assert_eq!(rgb(hsv(c, 0.3)), c, "{c:06x}"); }
        assert_eq!(hsv(0x808080, 0.3)[0], 0.3);
        assert_eq!((read("#F7630C"), read(" f60 "), read("12345"), read("zzzzzz")), (Some(0xf7630c), Some(0xff6600), None, None));
        assert_eq!((usual(40), usual(47), usual(16)), (0, 0xffffff, 0xff0000));
    }
}
