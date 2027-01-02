//! Buttons, checks, choices, boxes around a group, and labels.

use super::{input, look, msg, n::*, paint, res, us, w, Kept};
use crate::{gdi::{self, draw::{mix, swap, Surf}, region::Rect}, win::*};

struct Button { note: String, font: usize, check: u32, down: bool, hot: bool, picture: usize, keeps: bool }
static ALL: Kept<Button> = Kept::new();

/// Paints a control: its font and its colors are picked (its window may have a wish about those), and what it stands on is filled.
pub unsafe fn painted(h: usize, font: usize, m: u32, fill: bool, f: impl FnOnce(usize, &Surf, Rect, u32)) {
    let mut p = paint::Ps::default();
    let d = paint::BeginPaint(h, &mut p);
    if d == 0 { return }
    let was = if font != 0 { gdi::select(d, font) } else { gdi::select(d, gdi::GUI_FONT) };
    let r = super::size_of(h, false);
    let brush = msg::send(w(h, |w| w.parent).unwrap_or(0), m, d, h as isize) as usize;
    if fill && brush != 0 { gdi::FillRect(d, &r, brush); }
    let (s, ink) = match gdi::dc(d) { Some(c) => (c.surf(), swap(c.ink)), None => return };
    // (formatted text can have a ground of its own, and then its letters are what can be read on it)
    let ink = match super::rich::ground(h) { Some(c) => { s.solid(r, swap(c)); if (c & 255) * 3 + (c >> 8 & 255) * 6 + (c >> 16 & 255) > 1280 { 0 } else { 0xffffff } } None => ink };
    f(d, &s, r, ink);
    gdi::select(d, was);
    paint::EndPaint(h, &p);
}
/// A check's box, with what's in it: 0 nothing, 1 checked, 2 in between.
pub fn tick(s: &Surf, r: Rect, state: u32, off: bool) {
    let l = look::look();
    let r = Rect::new(r.l, r.t, r.l + r.w().min(r.h()), r.t + r.w().min(r.h()));
    let round = r.w() as f32 * 0.27;
    if state == 0 { return s.round(r, round, Some(l.field), Some((if off { l.line } else { mix(l.field_line, l.dim, 90) }, look::fine(1.0).max(1.0)))) }
    s.round(r, round, Some(if off { l.button } else { l.accent }), None);
    let ink = if off { l.dim } else { l.on_accent };
    if state == 2 { let m = r.w() * 3 / 10; s.round(Rect::new(r.l + m, (r.t + r.b) / 2 - look::scaled(1), r.r - m, (r.t + r.b) / 2 + look::scaled(1)), 2.0, Some(ink), None); } else { look::check(s, r, ink); }
}
pub fn ring(s: &Surf, r: Rect, on: bool, off: bool) {
    let l = look::look();
    let r = Rect::new(r.l, r.t, r.l + r.w().min(r.h()), r.t + r.w().min(r.h()));
    if !on { return s.round(r, 999.0, Some(l.field), Some((if off { l.line } else { mix(l.field_line, l.dim, 90) }, look::fine(1.0).max(1.0)))) }
    s.round(r, 999.0, Some(if off { l.button } else { l.accent }), None);
    let m = (r.w() * 3 + 5) / 10;
    s.round(r.inner(m, m), 999.0, Some(if off { l.dim } else { l.on_accent }), None);
}
/// Where the keys are, when they're what's being used.
fn marked(s: &Surf, r: Rect, round: f32) { s.round(r, round, None, Some((look::look().text, look::fine(1.5)))); }

/// A picture on a button or a label.
fn show_picture(s: &Surf, r: Rect, p: usize, icon: bool, off: bool) {
    if icon { if let Some(i) = res::pic(p) { let (x, y) = (r.l + (r.w() - i.bits.w) / 2, r.t + (r.h() - i.bits.h) / 2); s.blend(i.bits.rect().moved(x, y), &i.bits, i.bits.rect(), if off { 110 } else { 255 }, true); } }
    else if let Some(b) = gdi::bitmap(p) { let (x, y) = (r.l + (r.w() - b.w) / 2, r.t + (r.h() - b.h) / 2); s.copy(b.rect().moved(x, y), &b, b.rect(), 0xcc, &gdi::draw::Ink::None, None, false); }
}
pub unsafe fn notify(h: usize, code: u32) { let (p, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default(); msg::send(p, WM_COMMAND, id & 0xffff | (code as usize) << 16, h as isize); }
fn kind(h: usize) -> u32 { w(h, |w| w.style & 15).unwrap_or(0) }

/// DRAWITEMSTRUCT: what somebody who draws it is told.
#[repr(C)]
pub struct Draw { pub kind: u32, pub id: u32, pub item: u32, pub action: u32, pub state: u32, pub h: usize, pub dc: usize, pub r: Rect, pub data: usize }

unsafe fn draw(h: usize) {
    let Some((font, check, down, hot, picture)) = ALL.with(h, |b| (b.font, b.check, b.down, b.hot, b.picture)) else { return };
    let (style, id, parent) = w(h, |w| (w.style, w.id, w.parent)).unwrap_or_default();
    let (k, off, l) = (style & 15, style & WS_DISABLED != 0, look::look());
    let focus = us(|u| u.focus) == h;
    let text = paint::said(h);
    let like_push = style & 0x1000 != 0;
    if k == 11 {
        return painted(h, font, WM_CTLCOLORBTN, false, |d, _, r, _| { let i = Draw { kind: 4, id: id as u32, item: 0, action: 1, state: down as u32 | (off as u32) << 2 | (focus as u32) << 4, h, dc: d, r, data: 0 }; msg::send(parent, WM_DRAWITEM, id, &i as *const Draw as isize); })
    }
    if k == 7 {
        return painted(h, font, WM_CTLCOLORSTATIC, false, |d, s, r, ink| {
            let f = gdi::font(gdi::dc(d).map_or(0, |d| d.font));
            let (t, _) = paint::amp(&text);
            let n = f.width(&crate::win::w(&t));
            let (pad, top) = (look::scaled(9), if t.is_empty() { 0 } else { f.height() / 2 });
            let back = paint::behind(h);
            // (only its line is drawn: what's in it is others')
            let mut edge = s.clone();
            if !t.is_empty() { edge.clip = gdi::region::minus_one(&s.clip, &Rect::new(r.l + pad - look::scaled(4), r.t, r.l + pad + n + look::scaled(4), r.t + f.height()).moved(s.x, s.y)); }
            edge.round(Rect::new(r.l, r.t + top, r.r, r.b), look::fine(8.0), None, Some((l.line, look::fine(1.0).max(1.0))));
            let mut tr = Rect::new(r.l + pad, r.t, r.r - pad, r.t + f.height());
            if !t.is_empty() { s.solid(Rect::new(tr.l - look::scaled(4), tr.t, tr.l + n + look::scaled(4), tr.b), back); }
            gdi::SetBkMode(d, 1);
            gdi::SetTextColor(d, swap(if off { l.dim } else if ink == l.text { l.dim } else { ink }));
            paint::text_in(d, &text, &mut tr, 0x20);
        })
    }
    if matches!(k, 14 | 15) && !like_push {
        let note = ALL.with(h, |b| b.note.clone()).unwrap_or_default();
        return painted(h, font, WM_CTLCOLORBTN, true, |_, s, r, _| draw_command(s, r, &gdi::font(font), &paint::amp(&text).0, &note, [off, hot, down, k == 15, focus && input::cues()], picture))
    }
    if matches!(k, 0 | 1 | 8 | 10 | 12..=15) || like_push {
        return painted(h, font, WM_CTLCOLORBTN, true, |d, s, r, _| {
            let first = (k == 1 || k == 13 || k == 15) && !like_push || like_push && check == 1;
            let (mut fill, mut ink) = if first { (l.accent, l.on_accent) } else { (if hot { l.button_hot } else { l.button }, l.text) };
            if first && hot { fill = mix(fill, 0xffffff, 28); }
            if down { fill = mix(fill, if l.dark { 0x000000 } else { 0x404040 }, 50); }
            if off { fill = mix(l.page, l.button, 130); ink = mix(l.page, l.dim, 150); }
            let b = r.inner(0, if r.h() > look::scaled(22) { look::scaled(1) } else { 0 });
            let round = if b.h() <= look::scaled(44) { b.h() as f32 / 2.0 } else { look::fine(10.0) };
            s.round(b, round, Some(fill), None);
            if focus && input::cues() { marked(s, b, round); }
            if style & 0x40 != 0 || style & 0x80 != 0 { if picture != 0 { return show_picture(s, r, picture, style & 0x40 != 0, off) } }
            gdi::SetBkMode(d, 1);
            gdi::SetTextColor(d, swap(ink));
            let mut t = r.inner(look::scaled(if r.w() > look::scaled(50) { 8 } else { 1 }), 0);
            let picture_first = if picture != 0 { res::pic(picture).map_or(0, |p| p.bits.w) } else { 0 };
            if picture_first > 0 { show_picture(s, Rect::new(t.l, t.t, t.l + picture_first, t.b), picture, true, off); t.l += picture_first + look::scaled(6); }
            let side = match style & 0x300 { 0x100 => 0, 0x200 => 2, _ => 1 };
            if style & 0x2000 != 0 || text.contains('\n') { let mut m = t; let n = paint::text_in(d, &text, &mut m, 0x10 | 0x400); t.t += (t.h() - n) / 2; paint::text_in(d, &text, &mut t, side | 0x10); } else { paint::text_in(d, &text, &mut t, side | 0x24); }
        })
    }
    painted(h, font, WM_CTLCOLORSTATIC, true, |d, s, r, ink| {
        let z = look::scaled(16).min(r.h());
        let f = gdi::font(gdi::dc(d).map_or(0, |d| d.font));
        let y = if style & 0xc00 == 0x400 { r.t + (f.height() - z).max(0) / 2 } else { r.t + (r.h() - z) / 2 };
        let after = style & 0x20 != 0;
        let b = if after { Rect::new(r.r - z, y, r.r, y + z) } else { Rect::new(r.l, y, r.l + z, y + z) };
        if matches!(k, 4 | 9) { ring(s, b, check == 1, off); } else { tick(s, b, check, off); }
        if focus && input::cues() { marked(s, b, if matches!(k, 4 | 9) { 999.0 } else { z as f32 * 0.27 }); }
        let mut t = if after { Rect::new(r.l, r.t, r.r - z - look::scaled(6), r.b) } else { Rect::new(r.l + z + look::scaled(6), r.t, r.r, r.b) };
        gdi::SetBkMode(d, 1);
        gdi::SetTextColor(d, swap(if off { l.dim } else { ink }));
        if style & 0x2000 != 0 { let mut m = t; let n = paint::text_in(d, &text, &mut m, 0x410); if n < t.h() { t.t += (t.h() - n) / 2; } paint::text_in(d, &text, &mut t, 0x10); } else { paint::text_in(d, &text, &mut t, 0x24); }
    })
}

// ---- a button that says what it does (BS_COMMANDLINK): an arrow, its name, and a few words more below it
fn inside_command() -> [i32; 4] { [look::scaled(42), look::scaled(11), look::scaled(14), look::scaled(3)] }
/// How high one is with these words in this width.
pub fn command_height(f: &gdi::text::Font, text: &str, note: &str, width: i32) -> i32 {
    let [l, t, r, gap] = inside_command();
    let n = |t: &str| paint::lines(f, t, (width - l - r).max(1), true).len() as i32 * f.height();
    (2 * t + n(text) + if note.is_empty() { 0 } else { gap + n(note) }).max(look::scaled(42))
}
fn draw_command(s: &Surf, r: Rect, f: &gdi::text::Font, text: &str, note: &str, [off, hot, down, first, keys]: [bool; 5], picture: usize) {
    let (l, [left, top, right, gap]) = (look::look(), inside_command());
    let fill = if off { l.page } else if down { mix(l.button, 0x000000, 40) } else if hot { l.hot } else { l.panel };
    s.round(r, look::fine(8.0), Some(fill), Some(if first && !off { (l.accent, look::fine(1.5)) } else { (l.line, look::fine(1.0).max(1.0)) }));
    if keys { marked(s, r, look::fine(8.0)); }
    let high = command_height(f, text, note, r.w());
    let mut y = r.t + (r.h() - high).max(0) / 2 + top;
    let (ink, dim) = if off { (l.dim, l.line) } else { (l.text, l.dim) };
    if picture != 0 { let z = look::scaled(20); res::draw_icon(s, picture, Rect::new(r.l + look::scaled(12), y - look::scaled(1), r.l + look::scaled(12) + z, y - look::scaled(1) + z)); }
    else {
        let (k, x, m) = (look::fine(1.0) as f64, (r.l + look::scaled(21)) as f64, (y + f.height() / 2) as f64);
        s.stroke(&vec![vec![(x - 7.0 * k, m), (x + 6.0 * k, m)], vec![(x + 1.0 * k, m - 5.0 * k), (x + 6.0 * k, m), (x + 1.0 * k, m + 5.0 * k)]], false, 1.6 * k, if off { l.dim } else { l.accent }, 13);
    }
    for (i, (t, c)) in [(text, ink), (note, dim)].into_iter().enumerate() {
        if i == 1 { if note.is_empty() { break } y += gap; }
        for line in paint::lines(f, t, (r.w() - left - right).max(1), true) { f.draw(s, r.l + left, y + f.up, &f.laid(&crate::win::w(&line), 0), c, Some(&r)); y += f.height(); }
    }
}

/// It was clicked: a check turns, and the window is told.
unsafe fn clicked(h: usize) {
    let Some(c) = ALL.with(h, |b| b.check) else { return };
    match kind(h) {
        3 => { msg::send(h, 0xf1, (c == 0) as usize, 0); }
        6 => { msg::send(h, 0xf1, ((c + 1) % 3) as usize, 0); }
        9 => { msg::send(h, 0xf1, 1, 0); for o in super::dialog::group(h) { if o != h && super::class_is(o, "Button") && kind(o) == 9 { msg::send(o, 0xf1, 0, 0); } } }
        _ => {}
    }
    if super::exists(h) { notify(h, 0); }
}
fn press(h: usize, on: bool) { if ALL.with(h, |b| std::mem::replace(&mut b.down, on) != on) == Some(true) { paint::again(h); } }

pub unsafe extern "win64" fn button(h: usize, m: u32, a: usize, b: isize) -> isize {
    let k = kind(h);
    match m {
        WM_NCCREATE => { ALL.put(h, Button { note: String::new(), font: 0, check: 0, down: false, hot: false, picture: 0, keeps: false }); msg::DefWindowProcW(h, m, a, b) }
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_NCHITTEST if k == 7 => HTTRANSPARENT as isize,
        WM_SETFONT => { ALL.with(h, |x| x.font = a); if b != 0 { paint::again(h); } 0 }
        WM_GETFONT => ALL.with(h, |x| x.font as isize).unwrap_or(0),
        WM_SETTEXT => { let r = msg::DefWindowProcW(h, m, a, b); if k == 7 { let p = w(h, |w| (w.parent, w.rect)).unwrap_or_default(); paint::spoil(p.0, Some(&[p.1]), true); } else { paint::again(h); } r }
        WM_ENABLE => { paint::again(h); 0 }
        WM_GETDLGCODE => match k { 0 | 8 | 12 | 14 | 10 => 0x2020, 1 | 13 | 15 => 0x2010, 4 | 9 => 0x2040, 7 => 0x100, _ => 0x2000 },
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            if k == 7 { return 0 }
            if m == WM_LBUTTONDBLCLK && (matches!(k, 4 | 8 | 11) || w(h, |w| w.style & 0x4000 != 0).unwrap_or(false)) { notify(h, 5); if !super::exists(h) { return 0 } }
            input::focus(h);
            input::SetCapture(h);
            ALL.with(h, |x| x.keeps = true);
            press(h, true);
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            let inside = super::size_of(h, false).has(p.x, p.y);
            if ALL.with(h, |x| x.keeps) == Some(true) { press(h, inside); }
            else if ALL.with(h, |x| !std::mem::replace(&mut x.hot, true)) == Some(true) { let t = [24u32, 2, h as u32, (h >> 32) as u32, 0, 0]; input::TrackMouseEvent(t.as_ptr()); if matches!(k, 0 | 1 | 8 | 12..=15) { paint::again(h); } }
            0
        }
        WM_MOUSELEAVE => { ALL.with(h, |x| x.hot = false); if matches!(k, 0 | 1 | 8 | 12..=15) { paint::again(h); } 0 }
        WM_LBUTTONUP => {
            if ALL.with(h, |x| std::mem::take(&mut x.keeps)) != Some(true) { return 0 }
            let on = ALL.with(h, |x| x.down) == Some(true);
            press(h, false);
            input::ReleaseCapture();
            if on { clicked(h); }
            0
        }
        WM_CAPTURECHANGED => { ALL.with(h, |x| x.keeps = false); press(h, false); 0 }
        WM_KEYDOWN => { if a as u32 == VK_SPACE { press(h, true); } 0 }
        WM_KEYUP => { if a as u32 == VK_SPACE && ALL.with(h, |x| x.down) == Some(true) { press(h, false); clicked(h); } 0 }
        WM_SETFOCUS => { paint::again(h); if w(h, |w| w.style & 0x4000 != 0 || k == 4 || k == 9).unwrap_or(false) { notify(h, 6); } 0 }
        WM_KILLFOCUS => { press(h, false); paint::again(h); if w(h, |w| w.style & 0x4000 != 0).unwrap_or(false) { notify(h, 7); } 0 }
        0xf0 => ALL.with(h, |x| x.check as isize).unwrap_or(0),
        0xf1 => { let n = (a as u32).min(2); if ALL.with(h, |x| std::mem::replace(&mut x.check, n) != n) == Some(true) { paint::again(h); } if matches!(k, 4 | 9) { w(h, |w| if n == 1 { w.style |= WS_TABSTOP } else { w.style &= !WS_TABSTOP }); } 0 }
        0xf2 => { let f = us(|u| u.focus) == h; ALL.with(h, |x| (x.check | (x.down as u32) << 2 | (f as u32) << 3) as isize).unwrap_or(0) }
        0xf3 => { press(h, a != 0); 0 }
        0xf4 => { w(h, |w| w.style = w.style & !15 | a as u32 & 15); if b != 0 { paint::again(h); } 0 }
        0xf5 => { msg::send(h, WM_LBUTTONDOWN, 1, 0); msg::send(h, WM_LBUTTONUP, 0, 0); 0 }
        0xf6 => ALL.with(h, |x| x.picture as isize).unwrap_or(0),
        0xf7 => { let r = ALL.with(h, |x| std::mem::replace(&mut x.picture, b as usize)).unwrap_or(0); paint::again(h); r as isize }
        0xf8 => 0,
        // (BCM_SETNOTE, BCM_GETNOTE, BCM_GETNOTELENGTH, BCM_SETSHIELD: the words below a button that says what it does, and that it asks for the password)
        0x1609 => { let t = wide(b as _); ALL.with(h, |x| x.note = t); paint::again(h); 1 }
        0x160a => { let t = ALL.with(h, |x| x.note.clone()).unwrap_or_default(); let room = *(a as *const u32) as usize; *(a as *mut u32) = t.encode_utf16().count() as u32 + 1; super::convert::put_most(&crate::win::w(&t), b as *mut u16, room, true); (!t.is_empty()) as isize }
        0x160b => ALL.with(h, |x| x.note.encode_utf16().count() as isize).unwrap_or(0),
        0x160c => { let p = if b != 0 { res::LoadIconW(0, 32518 as _) } else { 0 }; ALL.with(h, |x| x.picture = p); paint::again(h); 1 }
        0x1601 => { let f = gdi::font(ALL.with(h, |x| x.font).unwrap_or(0)); let t = paint::amp(&paint::said(h)).0; let n = f.width(&crate::win::w(&t)); *(b as *mut [i32; 2]) = [n + look::scaled(32), f.height() + look::scaled(13)]; 1 }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

struct Label { font: usize, picture: usize, own: bool }
static LABELS: Kept<Label> = Kept::new();
unsafe fn draw_label(h: usize) {
    let Some((font, picture)) = LABELS.with(h, |x| (x.font, x.picture)) else { return };
    let (style, id, parent) = w(h, |w| (w.style, w.id, w.parent)).unwrap_or_default();
    let (k, l) = (style & 0x1f, look::look());
    painted(h, font, WM_CTLCOLORSTATIC, !matches!(k, 4..=9 | 16..=18), |d, s, r, ink| {
        let line = |s: &Surf| s.round(r, look::fine(6.0), None, Some((l.line, look::fine(1.0).max(1.0))));
        match k {
            3 | 14 => if picture != 0 { let z = if k == 3 { res::pic(picture).map(|p| (p.bits.w, p.bits.h)) } else { gdi::bitmap(picture).map(|b| (b.w, b.h)) }.unwrap_or_default(); show_picture(s, if style & 0x200 != 0 { r } else { Rect::size(z.0, z.1) }, picture, k == 3, false); },
            4 => s.solid(r, l.line), 5 => s.solid(r, l.button), 6 => s.solid(r, l.page),
            7..=9 | 18 => line(s),
            16 => s.solid(Rect::new(r.l, r.t, r.r, r.t + look::scaled(1).max(1)), l.line),
            17 => s.solid(Rect::new(r.l, r.t, r.l + look::scaled(1).max(1), r.b), l.line),
            13 => { let i = Draw { kind: 5, id: id as u32, item: 0, action: 1, state: 0, h, dc: d, r, data: 0 }; msg::send(parent, WM_DRAWITEM, id, &i as *const Draw as isize); }
            _ => {
                let t = paint::said(h);
                gdi::SetBkMode(d, 1);
                gdi::SetTextColor(d, swap(if style & WS_DISABLED != 0 { l.dim } else { ink }));
                let mut f = match k { 1 => 1, 2 => 2, _ => 0 } | 0x40;
                if matches!(k, 0..=2) { f |= 0x10; }
                if style & 0x80 != 0 { f |= 0x800; }
                if style & 0xc000 != 0 { f = f & !0x10 | if style & 0xc000 == 0x8000 { 0x4000 } else { 0x8000 } | 0x20; }
                if style & 0x200 != 0 { f = f & !0x10 | 0x24; }
                if k == 11 { f |= 0x20; }
                paint::text_in(d, &t, &mut { r }, f);
            }
        }
    })
}
pub unsafe extern "win64" fn stat(h: usize, m: u32, a: usize, b: isize) -> isize {
    let k = w(h, |w| w.style & 0x1f).unwrap_or(0);
    match m {
        WM_NCCREATE => {
            LABELS.put(h, Label { font: 0, picture: 0, own: false });
            let c = &*(b as *const super::Cs);
            if matches!(k, 3 | 14) {
                // (its text is the picture's name)
                let name = if (c.text as usize) > 65535 && *c.text == 0xffff { super::Named::Id(*c.text.add(1)) } else { super::Named::w(c.text) };
                let none = matches!(&name, super::Named::None) || matches!(&name, super::Named::Text(t) if t.is_empty());
                if !none { let p = match &name { super::Named::Id(n) => *n as usize as *const u16, super::Named::Text(t) => keep_w(t), _ => std::ptr::null() }; let i = if k == 3 { let i = res::LoadIconW(c.inst, p); if i == 0 { res::LoadCursorW(c.inst, p) } else { i } } else { res::LoadBitmapW(c.inst, p) }; stat(h, 0x172, (k == 3) as usize, i as isize); LABELS.with(h, |x| x.own = true); }
                return 1
            }
            msg::DefWindowProcW(h, m, a, b)
        }
        WM_NCDESTROY => { if let Some(l) = LABELS.take(h) { if l.own { if k == 3 { res::DestroyIcon(l.picture); } else { gdi::DeleteObject(l.picture); } } } 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw_label(h); 0 }
        WM_NCHITTEST => if w(h, |w| w.style & 0x100 != 0).unwrap_or(false) { HTCLIENT as isize } else { HTTRANSPARENT as isize },
        WM_SETFONT => { LABELS.with(h, |x| x.font = a); if b != 0 { paint::again(h); } 0 }
        WM_GETFONT => LABELS.with(h, |x| x.font as isize).unwrap_or(0),
        WM_SETTEXT => { let r = msg::DefWindowProcW(h, m, a, b); paint::again(h); r }
        WM_ENABLE => { paint::again(h); 0 }
        WM_GETDLGCODE => DLGC_STATIC as isize,
        WM_LBUTTONDOWN => { notify(h, 0); 0 }
        WM_LBUTTONDBLCLK => { notify(h, 1); 0 }
        0x170 => stat(h, 0x172, 1, a as isize),
        0x171 | 0x173 => LABELS.with(h, |x| x.picture as isize).unwrap_or(0),
        0x172 => {
            let was = LABELS.with(h, |x| { x.own = false; std::mem::replace(&mut x.picture, b as usize) }).unwrap_or(0);
            // (it's as big as its picture, unless the picture is to be in its middle)
            let z = if k == 3 { res::pic(b as usize).map(|p| (p.bits.w, p.bits.h)) } else { gdi::bitmap(b as usize).map(|b| (b.w, b.h)) };
            if let Some((cx, cy)) = z { if w(h, |w| w.style & 0x240 == 0).unwrap_or(false) { super::place(h, 0, 0, 0, cx, cy, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); } }
            paint::spoil(h, None, true);
            was as isize
        }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
