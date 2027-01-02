//! Scroll bars: a window's own, and as a control. Calm ones, like the desktop's: no arrows, only what moves.

use std::cell::Cell;

use super::{desk, look, msg, n::*, paint, us, w, Bar};
use crate::{gdi::{self, draw::mix, region::{Point, Rect}}, win::*};

/// Whether the one that goes up and down, and the one that goes across, are there.
pub fn shown(h: usize) -> (bool, bool) { w(h, |w| (w.style & WS_VSCROLL != 0, w.style & WS_HSCROLL != 0)).unwrap_or_default() }
fn place_of(h: usize, v: bool) -> Rect {
    if super::class_is(h, "ScrollBar") { return super::size_of(h, false) }
    let (i, b) = (w(h, |w| w.inner).unwrap_or_default(), super::bar_size());
    if v { Rect::new(i.r, i.t, i.r + b, i.b) } else { Rect::new(i.l, i.b, i.r, i.b + b) }
}
/// Which bar a point of the whole window is on.
pub fn at(h: usize, x: i32, y: i32) -> Option<bool> { let (v, u) = shown(h); if v && place_of(h, true).has(x, y) { Some(true) } else if u && place_of(h, false).has(x, y) { Some(false) } else { None } }
fn is_control(h: usize) -> bool { super::class_is(h, "ScrollBar") }
fn bar_of(h: usize, v: bool) -> Bar { w(h, |w| w.bars[v as usize]).unwrap_or_default() }

/// How long what moves is, and where it begins, on a way this long.
fn thumb(b: &Bar, long: i32) -> (i32, i32) {
    let range = (b.max as i64 - b.min as i64 + 1).max(1);
    let size = if b.page > 0 { (long as i64 * b.page as i64 / range) as i32 } else { look::scaled(40) }.clamp(look::scaled(24).min(long), long);
    let ways = if b.page > 0 { range - b.page as i64 } else { range - 1 };
    if ways <= 0 { return (long, 0) }
    (size, ((long - size) as i64 * (b.pos as i64 - b.min as i64).clamp(0, ways) / ways) as i32)
}
fn last(b: &Bar) -> i32 { if b.page > 0 { (b.max - b.page + 1).max(b.min) } else { b.max } }

pub unsafe fn draw(h: usize) {
    let (v, u) = shown(h);
    for (on, v) in [(v, true), (u, false)] { if on { draw_one(h, v, true); } }
    if v && u { if let Some(s) = paint::aim(h, true) { let i = w(h, |w| w.inner).unwrap_or_default(); let b = super::bar_size(); s.solid(Rect::new(i.r, i.b, i.r + b, i.b + b), ground(h)); desk::stirred(); } }
}
unsafe fn ground(h: usize) -> u32 { if super::class_is(h, "Edit") || super::class_is(h, "ListBox") || super::class_is(h, "ComboLBox") { gdi::draw::swap(paint::field_color(h)) } else { look::look().page } }
unsafe fn draw_one(h: usize, v: bool, whole: bool) {
    let Some(s) = paint::aim(h, whole) else { return };
    let (r, b, l) = (place_of(h, v), bar_of(h, v), look::look());
    let back = ground(h);
    s.solid(r, back);
    desk::stirred();
    if b.off || w(h, |w| w.style & WS_DISABLED != 0).unwrap_or(false) { return }
    let gap = look::scaled(3);
    let long = if v { r.h() } else { r.w() } - gap * 2;
    let (size, from) = thumb(&b, long);
    if size >= long { return }
    let held = HELD.with(|x| x.get()) == (h, v);
    let c = mix(back, l.dim, if held { 200 } else { 120 });
    let n = look::scaled(4);
    let t = if v { Rect::new(r.l + n, r.t + gap + from, r.r - n, r.t + gap + from + size) } else { Rect::new(r.l + gap + from, r.t + n, r.l + gap + from + size, r.b - n) };
    s.round(t, 99.0, Some(c), None);
}
thread_local! { static HELD: Cell<(usize, bool)> = const { Cell::new((0, false)) }; }

unsafe fn say(h: usize, v: bool, code: u32, pos: i32) {
    let (to, from) = if is_control(h) { (w(h, |w| w.parent).unwrap_or(0), h as isize) } else { (h, 0) };
    msg::send(to, if v { WM_VSCROLL } else { WM_HSCROLL }, code as usize | ((if code == 4 || code == 5 { pos } else { 0 }) as usize & 0xffff) << 16, from);
}
const AGAIN: usize = 0xffff_fff2;
/// The mouse went down on a bar: it's followed until it's let go.
pub unsafe fn pressed(h: usize, v: bool, p: Point) {
    let b = bar_of(h, v);
    if b.off { return }
    let whole = !is_control(h);
    let o = if whole { let r = super::rect_of(h); Point { x: r.l, y: r.t } } else { super::origin(h) };
    let r = place_of(h, v).moved(o.x, o.y);
    let gap = look::scaled(3);
    let long = if v { r.h() } else { r.w() } - gap * 2;
    let along = move |p: Point| if v { p.y - r.t - gap } else { p.x - r.l - gap };
    let (size, from) = thumb(&b, long);
    let down = along(p);
    super::input::SetCapture(h);
    let over = Cell::new(false);
    if down >= from && down < from + size && size < long {
        HELD.with(|x| x.set((h, v)));
        draw_one(h, v, whole);
        let ways = (last(&b) - b.min) as i64;
        msg::until(|m| match m.m {
            WM_MOUSEMOVE => {
                let at = (along(super::input::cursor()) - (down - from)).clamp(0, long - size);
                let pos = b.min + ((at as i64 * ways + (long - size) as i64 / 2) / (long - size).max(1) as i64) as i32;
                let was = w(h, |w| std::mem::replace(&mut w.bars[v as usize].track, pos)).unwrap_or(pos);
                if was != pos { say(h, v, 5, pos); draw_one(h, v, whole); }
                true
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => { over.set(true); true }
            WM_KEYDOWN | WM_KEYUP => true,
            _ => false,
        }, &|| over.get() || us(|u| u.capture) != h);
        let pos = bar_of(h, v).track;
        HELD.with(|x| x.set((0, false)));
        say(h, v, 4, pos);
    } else if size < long {
        let code = if down < from { 2 } else { 3 };
        say(h, v, code, 0);
        msg::SetTimer(h, AGAIN, 320, 0);
        msg::until(|m| match m.m {
            WM_TIMER if m.a == AGAIN => {
                let (size, from) = thumb(&bar_of(h, v), long);
                let at = along(super::input::cursor());
                if if code == 2 { at < from } else { at >= from + size } { say(h, v, code, 0); }
                msg::SetTimer(h, AGAIN, 50, 0);
                true
            }
            WM_LBUTTONUP => { over.set(true); true }
            _ => false,
        }, &|| over.get() || us(|u| u.capture) != h);
        msg::KillTimer(h, AGAIN);
    }
    if us(|u| u.capture) == h { super::input::ReleaseCapture(); }
    say(h, v, 8, 0);
    draw_one(h, v, whole);
}

/// Changes a bar's numbers. `f`: which of them (SIF_…). Gives where it is then.
pub unsafe fn set(h: usize, which: i32, f: u32, n: Bar, redraw: bool) -> i32 {
    let control = which == 2;
    let v = if control { w(h, |w| w.style & 1 != 0).unwrap_or(false) } else { which == 1 };
    let style = if v { WS_VSCROLL } else { WS_HSCROLL };
    let Some((was, b, had)) = w(h, |w| {
        let b = &mut w.bars[v as usize];
        let was = *b;
        if f & 1 != 0 { b.min = n.min; b.max = n.max.max(n.min); }
        if f & 2 != 0 { b.page = n.page.clamp(0, b.max.saturating_sub(b.min).saturating_add(1)); }
        if f & 4 != 0 { b.pos = n.pos; }
        let most = if b.page > 0 { (b.max - b.page + 1).max(b.min) } else { b.max };
        b.pos = b.pos.clamp(b.min, most);
        b.track = b.pos;
        let needed = if b.page > 0 { b.page <= b.max - b.min } else { b.max > b.min };
        if f & 3 != 0 { b.off = !needed; }
        (was, *b, w.style & style != 0)
    }) else { return 0 };
    if !control {
        // (one that has nothing to do goes away, unless it's asked to stay)
        let want = if f & 3 != 0 { !b.off || f & 8 != 0 } else { had };
        if want != had { w(h, |w| if want { w.style |= style } else { w.style &= !style }); changed(h); return b.pos }
    }
    if redraw && (was.pos, was.page, was.min, was.max, was.off) != (b.pos, b.page, b.min, b.max, b.off) { draw_one(h, v, !control); }
    b.pos
}
/// A bar came or went: the client area is another size now.
unsafe fn changed(h: usize) { super::place(h, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED); let i = super::size_of(h, false); msg::send(h, WM_SIZE, if w(h, |w| w.is(WS_MAXIMIZE) && !w.child()).unwrap_or(false) { 2 } else { 0 }, super::pack(i.r, i.b)); }

/// The class "ScrollBar".
pub unsafe extern "win64" fn bar(h: usize, m: u32, a: usize, b: isize) -> isize {
    let v = w(h, |w| w.style & 1 != 0).unwrap_or(false);
    match m {
        WM_CREATE => { let c = &*(b as *const super::Cs); let z = look::scaled(14); if c.style & 0x18 == 0 && c.style & 6 != 0 { let r = w(h, |w| w.rect).unwrap_or_default(); if v { super::place(h, 0, 0, 0, z, r.h(), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); } else { super::place(h, 0, 0, 0, r.w(), z, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); } } 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { let mut p = paint::Ps::default(); paint::BeginPaint(h, &mut p); if w(h, |w| w.style & 0x18 == 0).unwrap_or(false) { draw_one(h, v, false); } else if let Some(s) = paint::aim(h, false) { s.solid(super::size_of(h, false), paint::behind(h)); } paint::EndPaint(h, &p); 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let o = super::origin(h); let p = super::unpack(b); if w(h, |w| w.style & WS_TABSTOP != 0).unwrap_or(false) { super::input::focus(h); } pressed(h, v, Point { x: p.x + o.x, y: p.y + o.y }); 0 }
        WM_KEYDOWN => { let c = match a as u32 { VK_UP | VK_LEFT => 0, VK_DOWN | VK_RIGHT => 1, VK_PRIOR => 2, VK_NEXT => 3, VK_HOME => 6, VK_END => 7, _ => return 0 }; say(h, v, c, 0); say(h, v, 8, 0); 0 }
        WM_ENABLE => { paint::again(h); 0 }
        WM_GETDLGCODE => DLGC_WANTARROWS as isize,
        0xe0 => { let was = bar_of(h, v).pos; set(h, 2, 4, Bar { pos: a as i32, ..Bar::default() }, b != 0); was as isize }
        0xe1 => bar_of(h, v).pos as isize,
        0xe2 | 0xe6 => { let was = bar_of(h, v).pos; set(h, 2, 1, Bar { min: a as i32, max: b as i32, ..Bar::default() }, m == 0xe6); was as isize }
        0xe3 => { let x = bar_of(h, v); *(a as *mut i32) = x.min; *(b as *mut i32) = x.max; 0 }
        0xe9 => SetScrollInfo(h, 2, b as *const i32, a as i32) as isize,
        0xea => GetScrollInfo(h, 2, b as *mut i32) as isize,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn which(h: usize, k: i32) -> bool { if k == 2 { w(h, |w| w.style & 1 != 0).unwrap_or(false) } else { k == 1 } }

win! {
    fn SetScrollInfo(h: usize, k: i32, p: *const i32, redraw: i32) -> i32 { let g = |i: usize| *p.add(i); set(h, k, g(1) as u32, Bar { min: g(2), max: g(3), page: if g(1) & 2 != 0 { g(4) } else { 0 }, pos: if g(1) & 4 != 0 { g(5) } else { 0 }, ..Bar::default() }, redraw != 0) }
    fn GetScrollInfo(h: usize, k: i32, p: *mut i32) -> i32 { if w(h, |_| ()).is_none() { return 0 } let b = bar_of(h, which(h, k)); let f = *p.add(1); if f & 1 != 0 { *p.add(2) = b.min; *p.add(3) = b.max; } if f & 2 != 0 { *p.add(4) = b.page; } if f & 4 != 0 { *p.add(5) = b.pos; } if f & 0x10 != 0 { *p.add(6) = b.track; } 1 }
    fn SetScrollPos(h: usize, k: i32, pos: i32, redraw: i32) -> i32 { let was = bar_of(h, which(h, k)).pos; set(h, k, 4, Bar { pos, ..Bar::default() }, redraw != 0); was }
    fn GetScrollPos(h: usize, k: i32) -> i32 { bar_of(h, which(h, k)).pos }
    fn SetScrollRange(h: usize, k: i32, min: i32, max: i32, redraw: i32) -> i32 { set(h, k, 1, Bar { min, max, ..Bar::default() }, redraw != 0); 1 }
    fn GetScrollRange(h: usize, k: i32, min: *mut i32, max: *mut i32) -> i32 { let b = bar_of(h, which(h, k)); *min = b.min; *max = b.max; 1 }
    fn ShowScrollBar(h: usize, k: i32, on: i32) -> i32 {
        if k == 2 { super::show(h, if on != 0 { 8 } else { 0 }); return 1 }
        let s = match k { 0 => WS_HSCROLL, 1 => WS_VSCROLL, _ => WS_HSCROLL | WS_VSCROLL };
        let was = w(h, |w| { let was = w.style; if on != 0 { w.style |= s } else { w.style &= !s } was != w.style }).unwrap_or(false);
        if was { changed(h); }
        1
    }
    fn EnableScrollBar(h: usize, k: u32, how: u32) -> i32 { w(h, |w| { for i in 0..2 { if k == 3 || k == 2 || k == i { w.bars[i as usize].off = how == 3; } } }); paint::draw_frame(h); 1 }
    fn GetScrollBarInfo(h: usize, k: i32, p: *mut i32) -> i32 { let v = k as u32 == 0xffff_fffb; let r = place_of(h, v); let o = super::rect_of(h); *(p.add(1) as *mut Rect) = r.moved(o.l, o.t); *p.add(5) = 0; 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_moves_is_as_long_as_whats_seen() {
        let b = Bar { min: 0, max: 99, page: 50, pos: 50, ..Bar::default() };
        assert_eq!((thumb(&b, 200), last(&b)), ((100, 100), 50));
        assert_eq!(thumb(&Bar { min: 0, max: 9, page: 10, ..Bar::default() }, 200), (200, 0));
        assert_eq!(thumb(&Bar { pos: 0, ..b }, 200), (100, 0));
    }
}
