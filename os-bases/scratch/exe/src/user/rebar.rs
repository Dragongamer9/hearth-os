//! Strips for rows of buttons (ReBarWindow32): each has one window in it, beside or below the one before, and its name in front of it when it has one.

use super::{convert, images, look, msg, n::*, paint, w, Kept};
use crate::{gdi::{self, region::Rect}, win::*};

#[derive(Clone, Default)]
struct Band { style: u32, text: String, image: i32, child: usize, least: (i32, i32), cx: i32, id: u32, ideal: i32, data: usize, head: i32, r: Rect, row: usize }
#[derive(Default)]
struct Bar { all: Vec<Band>, font: usize, images: usize, high: i32, back: u32, ink: u32 }
static ALL: Kept<Bar> = Kept::new();
const BREAK: u32 = 1; const HIDDEN: u32 = 8; const NO_TITLE: u32 = 0x400;
const NONE: u32 = 0xff00_0000;
/// How long the struct of the oldest programs is, which ends before the ideal width: in 64 and in 32 bit.
const NEWER: [usize; 2] = [88, 60];

/// REBARBANDINFO into a strip: what's meant 4, style 8, text 24, picture 36, window 40, its least size 48, width 56, number 72, ideal width 88, data 96, head 104.
unsafe fn from(b: &mut Band, p: *const u8, two: bool) {
    let d = |o: usize| *(p.add(o) as *const u32);
    let q = |o: usize| *(p.add(o) as *const usize);
    // (older programs' is shorter: what isn't there isn't read)
    let (m, size) = (d(4), d(0) as usize);
    if m & 1 != 0 { b.style = d(8); }
    if m & 4 != 0 { b.text = if q(24) == 0 { String::new() } else if two { wide(q(24) as _) } else { narrow(q(24) as _) }; }
    if m & 8 != 0 { b.image = d(36) as i32; }
    if m & 0x10 != 0 { b.child = q(40); }
    if m & 0x20 != 0 { b.least = (d(48) as i32, d(52) as i32); }
    if m & 0x40 != 0 { b.cx = d(56) as i32; }
    if m & 0x100 != 0 { b.id = d(72); }
    if m & 0x200 != 0 && size > NEWER[crate::old::on() as usize] { b.ideal = d(88) as i32; }
    if m & 0x400 != 0 && size > NEWER[crate::old::on() as usize] { b.data = q(96); }
    if m & 0x800 != 0 && size > NEWER[crate::old::on() as usize] { b.head = d(104) as i32; }
}
fn head(b: &Band, font: &gdi::text::Font, images: usize) -> i32 {
    if b.head > 0 { return b.head }
    let t = if b.style & NO_TITLE != 0 || b.text.is_empty() { 0 } else { font.width(&crate::win::w(&b.text)) + look::scaled(10) };
    look::scaled(4) + t + if b.image >= 0 && images != 0 { images::size(images).0 + look::scaled(6) } else { 0 }
}
/// Puts every strip and what's in it where it belongs: as many beside each other as said, the last of a row as wide as there's room.
unsafe fn settle(h: usize) {
    let wide = super::size_of(h, false).w();
    let Some((was, high, moves)) = ALL.with(h, |x| {
        let f = if x.font == 0 { look::ui_font() } else { gdi::font(x.font) };
        let (images, mut rows) = (x.images, Vec::<Vec<usize>>::new());
        let mut used = 0;
        for i in 0..x.all.len() {
            let b = &x.all[i];
            if b.style & HIDDEN != 0 { continue }
            let need = head(b, &f, images) + b.least.0.max(0);
            if rows.is_empty() || b.style & BREAK != 0 || used + need > wide { rows.push(Vec::new()); used = 0; }
            used += need.max(b.cx);
            if let Some(r) = rows.last_mut() { r.push(i); }
        }
        let (mut y, mut moves) = (0, Vec::new());
        for (k, row) in rows.iter().enumerate() {
            let tall = row.iter().map(|i| x.all[*i].least.1).max().unwrap_or(0).max(if row.iter().any(|i| !x.all[*i].text.is_empty()) { f.height() + look::scaled(6) } else { 0 }) + look::scaled(4);
            let mut at = 0;
            for (j, i) in row.iter().enumerate() {
                let later: i32 = row[j + 1..].iter().map(|i| head(&x.all[*i], &f, images) + x.all[*i].least.0.max(0)).sum();
                let b = &mut x.all[*i];
                let hd = head(b, &f, images);
                let cx = if j + 1 == row.len() { wide - at } else { b.cx.max(hd + b.least.0.max(0)).min((wide - at - later).max(0)) };
                (b.r, b.row) = (Rect::new(at, y, at + cx, y + tall), k);
                at += cx;
                if b.child != 0 { let c = b.least.1.max(0).min(tall); moves.push((b.child, Rect::new(b.r.l + hd, y + (tall - c) / 2, b.r.r, y + (tall - c) / 2 + c))); }
            }
            y += tall;
        }
        (std::mem::replace(&mut x.high, y), y, moves)
    }) else { return };
    for (c, r) in moves { super::place(c, 0, r.l, r.t, r.w().max(0), r.h(), SWP_NOZORDER | SWP_NOACTIVATE); }
    if was != high {
        // (it's as high as its rows, and the window around it makes room)
        if w(h, |w| w.style & 4 == 0).unwrap_or(false) { let r = super::rect_of(h); super::place(h, 0, 0, 0, r.w(), high, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        super::common::tell(h, -831, &[]);
    }
    paint::again(h);
}
unsafe fn draw(h: usize) {
    let Some((all, font, images, back, ink)) = ALL.with(h, |x| (x.all.clone(), x.font, x.images, x.back, x.ink)) else { return };
    let l = look::look();
    super::button::painted(h, font, WM_CTLCOLORSTATIC, false, |d, s, r, _| {
        s.solid(r, if back == NONE { l.page } else { gdi::draw::swap(back) });
        let f = gdi::font(gdi::dc(d).map_or(0, |d| d.font));
        for b in all.iter().filter(|b| b.style & HIDDEN == 0) {
            let mut x = b.r.l + look::scaled(4);
            if b.r.l > 0 { s.solid(Rect::new(b.r.l, b.r.t + look::scaled(5), b.r.l + 1, b.r.b - look::scaled(5)), l.line); }
            if b.image >= 0 && images != 0 { let z = images::size(images); images::paint(s, images, b.image, x, b.r.t + (b.r.h() - z.1) / 2, false); x += z.0 + look::scaled(6); }
            if b.style & NO_TITLE == 0 && !b.text.is_empty() { gdi::write(s, &f, x, &b.r, &crate::win::w(&b.text), if ink == NONE { l.text } else { gdi::draw::swap(ink) }); }
        }
    })
}

pub unsafe extern "win64" fn rebar(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Bar { back: NONE, ink: NONE, ..Bar::default() }); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let n = ALL.with(h, |x| x.all.len()).unwrap_or(0);
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_SIZE => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => { ALL.with(h, |x| x.font = a); settle(h); 0 }
        WM_GETFONT => ALL.with(h, |x| x.font as isize).unwrap_or(0),
        // (what's in a strip tells the window around it all)
        WM_COMMAND | WM_NOTIFY | WM_DRAWITEM | WM_MEASUREITEM => msg::send(w(h, |w| w.parent).unwrap_or(0), m, a, b),
        0x401 | 0x40a => {
            let mut x = Band { image: -1, ..Band::default() };
            from(&mut x, b as _, m == 0x40a);
            if x.child != 0 { super::misc::SetParent(x.child, h); super::show(x.child, if x.style & HIDDEN != 0 { 0 } else { 5 }); }
            ALL.with(h, |y| { let i = if a as i32 == -1 { n } else { a.min(n) }; y.all.insert(i, x); });
            settle(h);
            1
        }
        0x402 => { if a >= n { return 0 } let c = ALL.with(h, |x| x.all.remove(a).child).unwrap_or(0); if c != 0 { super::show(c, 0); } settle(h); 1 }
        0x403 => { let p = b as *mut u8; if *(p.add(4) as *const u32) & 1 != 0 { *(p.add(8) as *mut usize) = ALL.with(h, |x| x.images).unwrap_or(0); } 1 }
        0x404 => { let p = b as *const u8; if *(p.add(4) as *const u32) & 1 != 0 { let i = *(p.add(8) as *const usize); ALL.with(h, |x| x.images = i); settle(h); } 1 }
        0x406 | 0x40b => { if a >= n { return 0 } let was = ALL.with(h, |x| x.all[a].child).unwrap_or(0); ALL.with(h, |x| from(&mut x.all[a], b as _, m == 0x40b)); let c = ALL.with(h, |x| x.all[a].child).unwrap_or(0); if c != was && c != 0 { super::misc::SetParent(c, h); } settle(h); 1 }
        0x407 => { let was = w(h, |w| w.parent).unwrap_or(0); was as isize }
        0x409 => { let Some(r) = ALL.with(h, |x| x.all.get(a).map(|b| b.r)).flatten() else { return 0 }; *(b as *mut Rect) = r; 1 }
        0x40c => n as isize,
        0x40d => ALL.with(h, |x| x.all.iter().filter(|b| b.style & HIDDEN == 0).map(|b| b.row + 1).max().unwrap_or(0) as isize).unwrap_or(0),
        0x40e => ALL.with(h, |x| x.all.get(a).map_or(0, |b| b.r.h() as isize)).unwrap_or(0),
        0x410 => ALL.with(h, |x| x.all.iter().position(|b| b.id == a as u32).map_or(-1, |i| i as isize)).unwrap_or(-1),
        0x413 => { let was = ALL.with(h, |x| std::mem::replace(&mut x.back, b as u32)).unwrap_or(0); paint::again(h); was as isize }
        0x414 => ALL.with(h, |x| x.back as isize).unwrap_or(0),
        0x415 => { let was = ALL.with(h, |x| std::mem::replace(&mut x.ink, b as u32)).unwrap_or(0); paint::again(h); was as isize }
        0x416 => ALL.with(h, |x| x.ink as isize).unwrap_or(0),
        0x41b => ALL.with(h, |x| x.high as isize).unwrap_or(0),
        0x41c | 0x41d => {
            let Some(x) = ALL.with(h, |x| x.all.get(a).cloned()).flatten() else { return 0 };
            let p = b as *mut u8;
            let (m2, size) = (*(p.add(4) as *const u32), *(p as *const u32) as usize);
            let d = |o: usize, v: u32| *(p.add(o) as *mut u32) = v;
            if m2 & 1 != 0 { d(8, x.style); }
            if m2 & 4 != 0 { let (to, room) = (*(p.add(24) as *const usize), *(p.add(32) as *const u32) as usize); if m == 0x41c { convert::put_most(&crate::win::w(&x.text), to as *mut u16, room, true); } else { convert::put_most(x.text.as_bytes(), to as *mut u8, room, true); } }
            if m2 & 8 != 0 { d(36, x.image as u32); }
            if m2 & 0x10 != 0 { *(p.add(40) as *mut usize) = x.child; }
            if m2 & 0x20 != 0 { d(48, x.least.0 as u32); d(52, x.least.1 as u32); }
            if m2 & 0x40 != 0 { d(56, x.r.w() as u32); }
            if m2 & 0x100 != 0 { d(72, x.id); }
            if m2 & 0x200 != 0 && size > NEWER[crate::old::on() as usize] { d(88, x.ideal as u32); }
            if m2 & 0x400 != 0 && size > NEWER[crate::old::on() as usize] { *(p.add(96) as *mut usize) = x.data; }
            if m2 & 0x800 != 0 && size > NEWER[crate::old::on() as usize] { d(104, x.head as u32); }
            1
        }
        0x423 => { let Some(c) = ALL.with(h, |x| x.all.get_mut(a).map(|x| { if b != 0 { x.style &= !HIDDEN } else { x.style |= HIDDEN } x.child })).flatten() else { return 0 }; if c != 0 { super::show(c, if b != 0 { 5 } else { 0 }); } settle(h); 1 }
        0x427 => { let to = b as usize; if a >= n || to >= n { return 0 } ALL.with(h, |x| { let k = x.all.remove(a); x.all.insert(to, k); }); settle(h); 1 }
        0x417 => { settle(h); 1 }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
