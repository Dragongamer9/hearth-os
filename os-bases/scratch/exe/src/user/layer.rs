//! Windows one can see through: all of them a little, where they have a certain color, dot by dot as the program says, or only in a shape. It's done to the
//! picture on its way to the desktop; where nothing is left of a window the mouse goes through it too, as on Windows.

use super::{desk, exists, n::*, paint, us, w, Kept};
use crate::{gdi::{self, draw::{swap, Bits}, region::{self, Point, Rect, Region}}, win::*};

/// How much of a window is seen. `alpha`: of all of it (255: everything). `key`: a color that isn't there. `own`: each dot says it itself, in its fourth
/// byte, and is made weaker by it already. `shape`: only this much of it is there, from the picture's corner. `through`: the mouse never stops at it.
#[derive(Clone)]
pub struct Veil { pub alpha: u8, pub key: Option<u32>, pub own: bool, pub shape: Option<Region>, pub through: bool }
impl Default for Veil { fn default() -> Veil { Veil { alpha: 255, key: None, own: false, shape: None, through: false } } }
impl Veil { pub fn on(&self) -> bool { self.alpha != 255 || self.key.is_some() || self.own || self.shape.is_some() || self.through } }

/// The window's picture as the desktop gets it, line by line into `row`. Gives where there's something for the mouse to stop at.
pub fn dress<'a>(v: &Veil, b: &Bits, row: impl Fn(i32) -> &'a mut [u32]) -> Region {
    let (mut all, mut last): (Region, (Vec<(i32, i32)>, i32)) = (Vec::new(), (Vec::new(), 0));
    let much = v.alpha as u32;
    let weaker = |c: u32, a: u32| (c * a + 127) / 255;
    for y in 0..b.h {
        let (from, to) = (b.line(y, 0, b.w), row(y));
        to.fill(0);
        let mut there: Vec<(i32, i32)> = Vec::new();
        let mut spans: Vec<(i32, i32)> = match &v.shape { None => vec![(0, b.w)], Some(s) => s.iter().filter(|r| y >= r.t && y < r.b).map(|r| (r.l.max(0), r.r.min(b.w))).filter(|s| s.0 < s.1).collect() };
        spans.sort_unstable();
        for (l, r) in spans { for x in l..r {
            let p = from[x as usize];
            let own = if v.own { p >> 24 } else { 255 };
            if own == 0 || much == 0 || v.key == Some(p & 0xffffff) { continue }
            // (a dot that's brighter than it may be by its own fourth byte would shine: it's held to that)
            let c = |s: u32| weaker((p >> s & 255).min(own), much);
            to[x as usize] = weaker(own, much) << 24 | c(16) << 16 | c(8) << 8 | c(0);
            match there.last_mut() { Some(t) if t.1 == x => t.1 = x + 1, _ => there.push((x, x + 1)) }
        } }
        if there != last.0 { all.extend(last.0.iter().map(|s| Rect::new(s.0, last.1, s.1, y))); last = (there, y); }
    }
    all.extend(last.0.iter().map(|s| Rect::new(s.0, last.1, s.1, b.h)));
    if v.through { Vec::new() } else { all }
}

/// What a program said of a window of its: color, how much, and which of the two count (LWA_), or that it gives the whole picture itself.
struct Said { color: u32, alpha: u8, flags: u32, own: bool, whole: bool }
static SAID: Kept<Said> = Kept::new();
pub fn gone(h: usize) { SAID.take(h); }

/// Something about it changed: the desktop's side of it is told.
pub fn changed(h: usize) {
    let Some((top, ex, shape, cap, open)) = w(h, |w| (w.top.clone(), w.ex, w.shape.clone(), w.cap, w.open && !w.popup)) else { return };
    let Some(top) = top else { return };
    if ex & WS_EX_LAYERED == 0 { SAID.take(h); }
    let mut v = Veil { shape: shape.as_deref().map(|s| region::moved(s, 0, -cap)), ..Veil::default() };
    if ex & WS_EX_LAYERED != 0 {
        v.through = ex & WS_EX_TRANSPARENT != 0;
        // (one that hasn't said how it's seen yet isn't)
        v.alpha = 0;
        SAID.with(h, |s| { v.alpha = if s.flags & 2 != 0 { s.alpha } else { 255 }; v.key = (s.flags & 1 != 0).then(|| swap(s.color) & 0xffffff); v.own = s.own; });
    }
    // A shape without the title bar: the desktop leaves its own away.
    if open && cap > 0 { let bare = shape.as_ref().is_some_and(|s| region::around(s).t >= cap); desk::tell(desk::Do::Framed(h, !bare)); }
    top.dress(v);
}

/// UpdateLayeredWindow: the whole picture at once, and where it is.
#[allow(clippy::too_many_arguments)]
unsafe fn whole(h: usize, at: *const Point, size: *const Point, from: usize, corner: *const Point, color: u32, blend: *const u8, f: u32) -> i32 {
    let fits = w(h, |w| !w.child() && w.ex & WS_EX_LAYERED != 0).unwrap_or(false);
    if !fits || SAID.with(h, |s| !s.whole) == Some(true) || from != 0 && size.is_null() { set_error(if exists(h) { 87 } else { 1400 }); return 0 }
    let was = us(|u| u.wins.get(&h).map(|w| w.rect)).unwrap_or_default();
    let (x, y) = if at.is_null() { (was.l, was.t) } else { ((*at).x, (*at).y) };
    let (cx, cy) = if size.is_null() { (was.w(), was.h()) } else { ((*size).x, (*size).y) };
    if (x, y, cx, cy) != (was.l, was.t, was.w(), was.h()) {
        super::place(h, 0, x, y, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE | if at.is_null() { SWP_NOMOVE } else { 0 } | if size.is_null() { SWP_NOSIZE } else { 0 });
    }
    let (alpha, mut own) = if f & 2 != 0 && !blend.is_null() { (*blend.add(2), *blend.add(3) & 1 != 0) } else { (255, false) };
    if from != 0 {
        let (Some(d), Some((top, cap))) = (gdi::dc(from), w(h, |w| w.top.clone().map(|t| (t, w.cap))).flatten()) else { return 0 };
        let (s, to) = (d.surf(), top.bits());
        own &= s.bits.bpp == 32;
        let c = if corner.is_null() { Point::default() } else { *corner };
        let all = s.bits.rect();
        for y in 0..to.h { let l = to.line(y, 0, to.w); for x in 0..to.w {
            let (sx, sy) = (x + c.x + s.x, y + cap + c.y + s.y);
            l[x as usize] = if all.has(sx, sy) { s.bits.get(sx, sy) } else { 0 };
        } }
    } else { own = SAID.with(h, |s| s.own).unwrap_or(own); }
    SAID.put(h, Said { color, alpha, flags: f & 3, own, whole: true });
    changed(h);
    desk::flush();
    1
}

win! {
    fn SetLayeredWindowAttributes(h: usize, color: u32, alpha: u8, f: u32) -> i32 {
        let fits = w(h, |w| !w.child() && w.ex & WS_EX_LAYERED != 0).unwrap_or(false);
        if !fits || f & !3 != 0 { set_error(if exists(h) { 87 } else { 1400 }); return 0 }
        SAID.put(h, Said { color, alpha, flags: f, own: false, whole: false });
        changed(h);
        1
    }
    fn GetLayeredWindowAttributes(h: usize, color: *mut u32, alpha: *mut u8, f: *mut u32) -> i32 {
        let Some(s) = SAID.with(h, |s| (!s.whole).then_some((s.color, s.alpha, s.flags))).flatten() else { set_error(if exists(h) { 87 } else { 1400 }); return 0 };
        if !color.is_null() { *color = s.0; }
        if !alpha.is_null() { *alpha = s.1; }
        if !f.is_null() { *f = s.2; }
        1
    }
    fn UpdateLayeredWindow(h: usize, d: usize, at: *const Point, size: *const Point, from: usize, corner: *const Point, color: u32, blend: *const u8, f: u32) -> i32 { whole(h, at, size, from, corner, color, blend, f) }
    fn UpdateLayeredWindowIndirect(h: usize, p: *const u8) -> i32 {
        // (UPDATELAYEREDWINDOWINFO)
        let q = |o: usize| *(p.add(o) as *const usize);
        whole(h, q(16) as _, q(24) as _, q(32), q(40) as _, *(p.add(48) as *const u32), q(56) as _, *(p.add(64) as *const u32))
    }
    fn SetWindowRgn(h: usize, r: usize, draw: i32) -> i32 {
        if !exists(h) { set_error(1400); return 0 }
        let s = if r == 0 { None } else { gdi::region_of(r) };
        w(h, |w| w.shape = s);
        changed(h);
        // (the window keeps the region: the program doesn't have it any more)
        if r != 0 { gdi::DeleteObject(r); }
        if draw != 0 { paint::spoil(h, None, true); }
        1
    }
    fn GetWindowRgn(h: usize, r: usize) -> i32 { match w(h, |w| w.shape.clone()).flatten() { Some(s) => gdi::set_region(r, s), None => 0 } }
    fn GetWindowRgnBox(h: usize, r: *mut Rect) -> i32 { match w(h, |w| w.shape.clone()).flatten() { Some(s) => { *r = region::around(&s); if s.len() > 1 { 3 } else { 2 } } None => 0 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_see_through_and_where_the_mouse_stops() {
        let b = Bits::screen(4, 2);
        b.line(0, 0, 4).copy_from_slice(&[0xff0000, 0x00ff00, 0xff0000, 0xff0000]);
        b.line(1, 0, 4).copy_from_slice(&[0x80404040, 0x00ffffff, 0x80ff0000, 0xff0000ff]);
        let got = |v: Veil| { let o = Bits::screen(4, 2); let r = dress(&v, &b, |y| unsafe { std::slice::from_raw_parts_mut(o.line(y, 0, 4).as_mut_ptr(), 4) }); (o.line(0, 0, 4).to_vec(), o.line(1, 0, 4).to_vec(), r) };
        let (a, _, r) = got(Veil { key: Some(0xff00), ..Veil::default() });
        assert_eq!(a, [0xffff0000, 0, 0xffff0000, 0xffff0000]);
        assert_eq!(r, [Rect::new(0, 0, 1, 1), Rect::new(2, 0, 4, 1), Rect::new(0, 1, 4, 2)]);
        let (_, c, r) = got(Veil { own: true, shape: Some(vec![Rect::new(0, 1, 4, 2)]), ..Veil::default() });
        assert_eq!(c, [0x80404040, 0, 0x80800000, 0xff0000ff]);
        assert_eq!(r, [Rect::new(0, 1, 1, 2), Rect::new(2, 1, 4, 2)]);
        assert_eq!(got(Veil { alpha: 128, ..Veil::default() }).0[0], 0x80800000);
        assert!(got(Veil { through: true, ..Veil::default() }).2.is_empty() && got(Veil { alpha: 0, ..Veil::default() }).2.is_empty());
    }
}
