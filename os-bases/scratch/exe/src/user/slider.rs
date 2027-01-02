//! Sliders (msctls_trackbar32): a knob on a line, for how loud or how bright. Drawn like the desktop's own.

use super::{button::painted, exists, input, kit::*, look, msg, n::*, paint, w, Create, Kept, Named};
use crate::{facts::ui::*, gdi::region::{Point, Rect}};

/// `held`: how far from the knob's middle the mouse took it. `goes`: which way a click beside it moves it, for as long as the button's down.
struct Slider { min: i32, max: i32, pos: i32, step: i32, leap: i32, picked: (i32, i32), marks: Vec<i32>, every: i32, knob: i32, hot: bool, held: Option<i32>, goes: i32, turned: i32, beside: [usize; 2], tip: usize, side: u32 }
static ALL: Kept<Slider> = Kept::new();
const AGAIN: usize = 0xffff_fff1;
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn get<T: Default>(h: usize, f: impl FnOnce(&mut Slider) -> T) -> T { ALL.with(h, f).unwrap_or_default() }

/// Where things are: the line from its least to its most, along and across, and how big the knob is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Way { upright: bool, from: i32, to: i32, mid: i32, z: i32 }
impl Way {
    fn new(r: Rect, s: u32, z: i32) -> Way {
        let upright = s & TBS_VERT != 0;
        let (long, wide) = if upright { (r.h(), r.w()) } else { (r.w(), r.h()) };
        let z = z.min(wide).max(2);
        // (marks on one side need room there, so the line isn't in the middle then)
        let room = look::scaled(9);
        let mid = if s & (TBS_BOTH | TBS_NOTICKS) != 0 || wide < z + room { wide / 2 } else if s & TBS_TOP != 0 { ((wide + room) / 2).min(wide - z / 2) } else { ((wide - room) / 2).max(z / 2) };
        Way { upright, from: z / 2 + look::scaled(2), to: (long - z / 2 - look::scaled(2)).max(z / 2 + look::scaled(2)), mid, z }
    }
    fn at(&self, v: i32, min: i32, max: i32) -> i32 { let n = (max as i64 - min as i64).max(1); self.from + (((v as i64 - min as i64).clamp(0, n) * (self.to - self.from) as i64 + n / 2) / n) as i32 }
    fn value(&self, p: i32, min: i32, max: i32) -> i32 { let n = (self.to - self.from).max(1) as i64; (min as i64 + ((p.clamp(self.from, self.to) - self.from) as i64 * (max as i64 - min as i64) + n / 2) / n) as i32 }
    fn along(&self, p: Point) -> i32 { if self.upright { p.y } else { p.x } }
    /// A piece of it: from `a` to `b` along the line, `c` to `d` across it.
    fn rect(&self, a: i32, b: i32, c: i32, d: i32) -> Rect { if self.upright { Rect::new(c, a, d, b) } else { Rect::new(a, c, b, d) } }
    fn knob(&self, at: i32) -> Rect { self.rect(at - self.z / 2, at - self.z / 2 + self.z, self.mid - self.z / 2, self.mid - self.z / 2 + self.z) }
}
fn way(h: usize) -> Way { Way::new(super::size_of(h, false), style(h), get(h, |t| t.knob)) }
fn knob(h: usize) -> Rect { let y = way(h); let (p, a, b) = get(h, |t| (t.pos, t.min, t.max)); y.knob(y.at(p, a, b)) }
/// Every mark there is: the two ends, the ones a program put, and the ones at every so many.
fn marks(t: &Slider, s: u32) -> Vec<i32> {
    if s & TBS_NOTICKS != 0 { return Vec::new() }
    let mut v = vec![t.min];
    if s & TBS_AUTOTICKS != 0 && t.every > 0 { let n = (t.max as i64 - t.min as i64) / t.every as i64; if n < 20_000 { v.extend((1..=n).map(|k| (t.min as i64 + k * t.every as i64) as i32)); } }
    v.extend(t.marks.iter().copied().filter(|m| *m > t.min && *m < t.max));
    v.push(t.max);
    v.sort_unstable();
    v.dedup();
    v
}

unsafe fn draw(h: usize) {
    let (s0, l, y) = (style(h), look::look(), way(h));
    let Some((min, max, pos, picked, on, hot)) = ALL.with(h, |t| (t.min, t.max, t.pos, t.picked, t.held.is_some(), t.hot)) else { return };
    let all = get(h, |t| marks(t, s0));
    let off = s0 & WS_DISABLED != 0;
    let focus = super::us(|u| u.focus) == h;
    painted(h, 0, WM_CTLCOLORSTATIC, true, |d, s, r, _| {
        let at = |v: i32| y.at(v, min, max);
        // A program may draw some of it itself, each part when it's its turn.
        let mut x = Drawn { stage: CDDS_PREPAINT, dc: d, r, ..Drawn::default() };
        let how = unsafe { note(h, NM_CUSTOMDRAW, &mut x) } as u32;
        if how & CDRF_SKIPDEFAULT != 0 { return }
        let part = |k: u32, r: Rect, state: u32| how & CDRF_NOTIFYITEMDRAW != 0 && unsafe { note(h, NM_CUSTOMDRAW, &mut Drawn { stage: CDDS_ITEMPREPAINT, dc: d, r, spec: k as usize, state, data: 0 }) } as u32 & CDRF_SKIPDEFAULT != 0;
        let n = look::scaled(4);
        if !all.is_empty() && !part(TBCD_TICS, r, 0) {
            let (long, thin, gap) = (look::scaled(4), look::scaled(1).max(1), y.z / 2 + look::scaled(3));
            let mut last = i32::MIN;
            for m in &all {
                let p = at(*m);
                // (closer together they'd be one grey line)
                if p < last.saturating_add(look::scaled(3)) && *m != max { continue }
                last = p;
                if s0 & (TBS_BOTH | TBS_TOP) != 0 { s.solid(y.rect(p, p + thin, y.mid - gap - long, y.mid - gap), l.dim); }
                if s0 & TBS_BOTH != 0 || s0 & TBS_TOP == 0 { s.solid(y.rect(p, p + thin, y.mid + gap, y.mid + gap + long), l.dim); }
            }
        }
        let line = y.rect(y.from, y.to, y.mid - n / 2, y.mid - n / 2 + n);
        if !part(TBCD_CHANNEL, line, 0) {
            s.round(line, 99.0, Some(if l.dark { l.button } else { l.line }), None);
            // (upright ones count from the top, and programs turn that round as they like: nothing there says which side is "much")
            let (a, b) = if s0 & TBS_ENABLESELRANGE != 0 { (at(picked.0), at(picked.1)) } else if y.upright { (0, 0) } else { (y.from, at(pos)) };
            if b > a { s.round(y.rect(a, b.max(a + n), y.mid - n / 2, y.mid - n / 2 + n), 99.0, Some(if off { l.dim } else { l.accent }), None); }
        }
        let k = y.knob(at(pos));
        if s0 & TBS_NOTHUMB == 0 && !part(TBCD_THUMB, k, if on { CDIS_SELECTED } else if hot { CDIS_HOT } else { 0 } | if off { CDIS_DISABLED } else { 0 }) {
            s.round(k, 99.0, Some(if l.dark { l.button_hot } else { 0xffffff }), Some((l.line, look::fine(1.0).max(1.0))));
            // (what's in it grows under the mouse and shrinks when it's held)
            let m = (y.z * if on { 32 } else if hot { 22 } else { 27 } + 50) / 100;
            s.round(k.inner(m, m), 99.0, Some(if off { l.dim } else { l.accent }), None);
        }
        if focus && input::cues() { s.round(r, look::fine(6.0), None, Some((l.text, look::fine(1.0).max(1.0)))); }
        if how & CDRF_NOTIFYPOSTPAINT != 0 { x.stage = CDDS_POSTPAINT; unsafe { note(h, NM_CUSTOMDRAW, &mut x); } }
    })
}

/// Tells the window around it what happened (TB_…), and where the knob is when it was taken there.
unsafe fn say(h: usize, code: u32) {
    let (p, pos) = (w(h, |w| w.parent).unwrap_or(0), get(h, |t| t.pos));
    msg::send(p, if style(h) & TBS_VERT != 0 { WM_VSCROLL } else { WM_HSCROLL }, code as usize | if code == TB_THUMBPOSITION || code == TB_THUMBTRACK { (pos as usize & 0xffff) << 16 } else { 0 }, h as isize);
}
fn put(h: usize, v: i32) -> bool { let was = get(h, |t| { let v = v.clamp(t.min, t.max.max(t.min)); std::mem::replace(&mut t.pos, v) != v }); if was { paint::again(h); } was }
/// Somebody moves it. The program hears where it would go first, if it wants to, and can keep it where it is.
unsafe fn go(h: usize, v: i32, code: u32) {
    let (v, was) = get(h, |t| (v.clamp(t.min, t.max.max(t.min)), t.pos));
    if v != was && style(h) & TBS_NOTIFYBEFOREMOVE != 0 && note(h, TRBN_THUMBPOSCHANGING, &mut [v as u32, code]) != 0 { return }
    if !exists(h) { return }
    let moved = put(h, v);
    if code != TB_THUMBTRACK || moved { say(h, code); }
}
unsafe fn leap(h: usize, by: i32) { let (p, n) = get(h, |t| (t.pos, t.leap)); go(h, p.saturating_add(n.saturating_mul(by)), if by < 0 { TB_PAGEUP } else { TB_PAGEDOWN }); }

/// The little window with the number, over the knob.
unsafe fn tip(h: usize, on: bool) {
    let t = get(h, |t| t.tip);
    if t == 0 || !exists(t) { return }
    let me = [72u64, h as u64, h as u64, 0, 0, 0, u64::MAX, 0, 0, 0];
    if !on { msg::send(t, TTM_TRACKACTIVATE, 0, me.as_ptr() as isize); return }
    let (k, o) = (knob(h), super::origin(h));
    msg::send(t, TTM_TRACKACTIVATE, 1, me.as_ptr() as isize);
    let z = super::size_of(t, true);
    let gap = look::scaled(6);
    let p = if style(h) & TBS_VERT != 0 { (if get(h, |t| t.side) == TBTS_RIGHT { k.r + gap } else { k.l - gap - z.w() }, (k.t + k.b - z.h()) / 2) } else { ((k.l + k.r - z.w()) / 2, if get(h, |t| t.side) == TBTS_BOTTOM { k.b + gap } else { k.t - gap - z.h() }) };
    msg::send(t, TTM_TRACKPOSITION, 0, super::pack(p.0 + o.x, p.1 + o.y));
}
const TBTS_BOTTOM: u32 = 2; const TBTS_RIGHT: u32 = 3;

/// What a program puts at its two ends (a picture, a word) stands beside it, in the middle.
unsafe fn settle(h: usize) {
    let (at, p, both) = (w(h, |w| w.rect).unwrap_or_default(), w(h, |w| w.parent).unwrap_or(0), get(h, |t| t.beside));
    for (i, b) in both.into_iter().enumerate().filter(|b| b.1 != 0 && exists(b.1)) {
        let z = super::size_of(b, true);
        let (x, y) = if style(h) & TBS_VERT != 0 { ((at.l + at.r - z.w()) / 2, if i == 0 { at.t - z.h() } else { at.b }) } else { (if i == 0 { at.l - z.w() } else { at.r }, (at.t + at.b - z.h()) / 2) };
        if w(b, |w| w.parent) != Some(p) { super::misc::SetParent(b, p); }
        super::place(b, 0, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}
unsafe fn let_go(h: usize) {
    let (held, goes) = get(h, |t| (t.held.take(), std::mem::take(&mut t.goes)));
    if held.is_none() && goes == 0 { return }
    msg::KillTimer(h, AGAIN);
    if held.is_some() { tip(h, false); say(h, TB_THUMBPOSITION); }
    if !exists(h) { return }
    say(h, TB_ENDTRACK);
    note_only(h, NM_RELEASEDCAPTURE);
    paint::again(h);
}

pub unsafe extern "win64" fn slider(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE {
        ALL.put(h, Slider { min: 0, max: 100, pos: 0, step: 1, leap: 20, picked: (0, 0), marks: Vec::new(), every: 1, knob: look::scaled(18), hot: false, held: None, goes: 0, turned: 0, beside: [0; 2], tip: 0, side: 0 });
        w(h, |w| { w.style &= !WS_BORDER; w.ex &= !(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE); });
        return msg::DefWindowProcW(h, m, a, b)
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let s = style(h);
    let again = || { paint::again(h); 0 };
    match m {
        WM_CREATE => {
            if s & TBS_TOOLTIPS != 0 {
                let t = super::create(Create { ex: 0, class: Named::Text("tooltips_class32".into()), text: Vec::new(), style: WS_POPUP, x: 0, y: 0, w: 0, h: 0, parent: h, menu: 0, inst: 0, with: 0 });
                get(h, |x| x.tip = t);
                // (a tool that's asked for its text each time: size and flags, window, number, and the text last)
                if t != 0 { let me = [72u64 | (TTF_TRACK as u64) << 32, h as u64, h as u64, 0, 0, 0, u64::MAX, 0, 0, 0]; msg::send(t, TTM_ADDTOOLW, 0, me.as_ptr() as isize); }
            }
            0
        }
        // The tip asks: the number, and then whatever the program would rather have there.
        WM_NOTIFY if b != 0 && matches!(*((b + 16) as *const u32), TTN_GETDISPINFOW | TTN_GETDISPINFOA) => {
            let pos = get(h, |t| t.pos).to_string();
            text_to(&pos, b as usize + 32, 80, *((b + 16) as *const u32) == TTN_GETDISPINFOW);
            msg::send(w(h, |w| w.parent).unwrap_or(0), m, a, b)
        }
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SIZE | WM_MOVE => { settle(h); again() }
        WM_ENABLE | WM_STYLECHANGED => again(),
        WM_SETFOCUS | WM_KILLFOCUS => { paint::again(h); note_only(h, if m == WM_SETFOCUS { NM_SETFOCUS } else { NM_KILLFOCUS }); 0 }
        WM_GETDLGCODE => DLGC_WANTARROWS as isize,

        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (p, y, k) = (super::unpack(b), way(h), knob(h));
            if s & WS_TABSTOP != 0 { input::focus(h); }
            input::SetCapture(h);
            if s & TBS_NOTHUMB == 0 && k.has(p.x, p.y) { let at = y.along(p) - (y.along(Point { x: k.l, y: k.t }) + y.z / 2); get(h, |t| t.held = Some(at)); paint::again(h); tip(h, true); return 0 }
            let by = if y.along(p) < y.along(Point { x: k.l, y: k.t }) { -1 } else { 1 };
            get(h, |t| t.goes = by);
            leap(h, by);
            if exists(h) { msg::SetTimer(h, AGAIN, 320, 0); }
            0
        }
        WM_TIMER if a == AGAIN => {
            let by = get(h, |t| t.goes);
            let (o, p, y, k) = (super::origin(h), input::cursor(), way(h), knob(h));
            let (at, from) = (y.along(Point { x: p.x - o.x, y: p.y - o.y }), y.along(Point { x: k.l, y: k.t }));
            if by < 0 && at < from || by > 0 && at > from + y.z { leap(h, by); }
            if exists(h) { msg::SetTimer(h, AGAIN, 50, 0); }
            0
        }
        WM_MOUSEMOVE => {
            let p = super::unpack(b);
            if let Some(from) = ALL.with(h, |t| t.held).flatten() {
                let y = way(h);
                let v = get(h, |t| y.value(y.along(p) - from, t.min, t.max));
                if v != get(h, |t| t.pos) { go(h, v, TB_THUMBTRACK); if exists(h) { tip(h, true); } }
                return 0
            }
            let on = knob(h).has(p.x, p.y);
            if get(h, |t| std::mem::replace(&mut t.hot, on)) != on { paint::again(h); watch_leaving(h); }
            0
        }
        WM_MOUSELEAVE => { get(h, |t| t.hot = false); again() }
        WM_LBUTTONUP => { if super::us(|u| u.capture) == h { input::ReleaseCapture(); } 0 }
        WM_CAPTURECHANGED => { let_go(h); 0 }
        WM_MOUSEWHEEL => {
            let n = get(h, |t| { t.turned += (a as u32 >> 16) as i16 as i32; let n = t.turned / 120; t.turned -= n * 120; n });
            for _ in 0..n.abs() { let (p, k) = get(h, |t| (t.pos, t.step)); go(h, p.saturating_sub(k.saturating_mul(n.signum())), if n > 0 { TB_LINEUP } else { TB_LINEDOWN }); if !exists(h) { return 0 } }
            if n != 0 { say(h, TB_ENDTRACK); }
            0
        }
        WM_KEYDOWN => {
            // (on a level one "down" can mean to the left, if the program wants it so)
            let turn = s & TBS_DOWNISLEFT != 0 && s & TBS_VERT == 0;
            let side = s & TBS_DOWNISLEFT != 0 && s & TBS_VERT != 0;
            let (p, k, n, min, max) = get(h, |t| (t.pos, t.step, t.leap, t.min, t.max));
            let (to, code) = match a as u32 {
                VK_LEFT => if side { (p.saturating_add(k), TB_LINEDOWN) } else { (p.saturating_sub(k), TB_LINEUP) },
                VK_RIGHT => if side { (p.saturating_sub(k), TB_LINEUP) } else { (p.saturating_add(k), TB_LINEDOWN) },
                VK_UP => if turn { (p.saturating_add(k), TB_LINEDOWN) } else { (p.saturating_sub(k), TB_LINEUP) },
                VK_DOWN => if turn { (p.saturating_sub(k), TB_LINEUP) } else { (p.saturating_add(k), TB_LINEDOWN) },
                VK_PRIOR => if turn { (p.saturating_add(n), TB_PAGEDOWN) } else { (p.saturating_sub(n), TB_PAGEUP) },
                VK_NEXT => if turn { (p.saturating_sub(n), TB_PAGEUP) } else { (p.saturating_add(n), TB_PAGEDOWN) },
                VK_HOME => (min, TB_TOP), VK_END => (max, TB_BOTTOM), _ => return 0,
            };
            go(h, to, code);
            0
        }
        WM_KEYUP => { if matches!(a as u32, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END) { say(h, TB_ENDTRACK); } 0 }

        WM_USER => get(h, |t| t.pos) as isize,
        TBM_GETRANGEMIN => get(h, |t| t.min) as isize,
        TBM_GETRANGEMAX => get(h, |t| t.max) as isize,
        TBM_SETPOS => { put(h, b as i32); 0 }
        TBM_SETPOSNOTIFY => { put(h, b as i32); say(h, TB_THUMBPOSITION); 0 }
        TBM_SETRANGE | TBM_SETRANGEMIN | TBM_SETRANGEMAX => {
            get(h, |t| {
                match m { TBM_SETRANGE => (t.min, t.max) = (b as i16 as i32, (b >> 16) as i16 as i32), TBM_SETRANGEMIN => t.min = b as i32, _ => t.max = b as i32 }
                if t.max < t.min { if m == TBM_SETRANGEMIN { t.max = t.min } else { t.min = t.max } }
                // (until a program says otherwise it leaps a fifth of the way)
                t.pos = t.pos.clamp(t.min, t.max);
                t.picked = (t.picked.0.clamp(t.min, t.max), t.picked.1.clamp(t.min, t.max));
                t.leap = ((t.max as i64 - t.min as i64) / 5).clamp(1, i32::MAX as i64) as i32;
                let (min, max) = (t.min, t.max);
                t.marks.retain(|m| *m > min && *m < max);
            });
            if a != 0 || m == TBM_SETRANGE { paint::again(h); }
            0
        }
        TBM_GETLINESIZE => get(h, |t| t.step) as isize,
        TBM_SETLINESIZE => get(h, |t| std::mem::replace(&mut t.step, b as i32)) as isize,
        TBM_GETPAGESIZE => get(h, |t| t.leap) as isize,
        TBM_SETPAGESIZE => get(h, |t| std::mem::replace(&mut t.leap, if b as i32 == -1 { ((t.max as i64 - t.min as i64) / 5).max(1) as i32 } else { b as i32 })) as isize,

        TBM_SETTICFREQ => { get(h, |t| t.every = a as i32); again() }
        TBM_SETTIC => { let ok = get(h, |t| { let ok = (t.min..=t.max).contains(&(b as i32)); if ok { t.marks.push(b as i32); t.marks.sort_unstable(); t.marks.dedup(); } ok }); paint::again(h); ok as isize }
        TBM_CLEARTICS => { get(h, |t| { t.marks.clear(); t.every = 0; }); if a != 0 { paint::again(h); } 0 }
        TBM_GETNUMTICS => get(h, |t| marks(t, s).len()) as isize,
        // (the two at the ends don't count for these)
        TBM_GETTIC | TBM_GETTICPOS => {
            let Some(v) = get(h, |t| marks(t, s).get(a + 1).copied().filter(|v| *v < t.max)) else { return -1 };
            if m == TBM_GETTIC { v as isize } else { let y = way(h); get(h, |t| y.at(v, t.min, t.max)) as isize }
        }

        TBM_SETSEL => { get(h, |t| t.picked = ((b as i16 as i32).clamp(t.min, t.max), ((b >> 16) as i16 as i32).clamp(t.min, t.max))); if a != 0 { paint::again(h); } 0 }
        TBM_SETSELSTART => { get(h, |t| t.picked.0 = (b as i32).clamp(t.min, t.max)); if a != 0 { paint::again(h); } 0 }
        TBM_SETSELEND => { get(h, |t| t.picked.1 = (b as i32).clamp(t.min, t.max)); if a != 0 { paint::again(h); } 0 }
        TBM_GETSELSTART => get(h, |t| t.picked.0) as isize,
        TBM_GETSELEND => get(h, |t| t.picked.1) as isize,
        TBM_CLEARSEL => { get(h, |t| t.picked = (t.min, t.min)); if a != 0 { paint::again(h); } 0 }

        TBM_GETTHUMBRECT => { *(b as *mut Rect) = knob(h); 0 }
        TBM_GETCHANNELRECT => { let (y, n) = (way(h), look::scaled(4)); *(b as *mut Rect) = y.rect(y.from, y.to, y.mid - n / 2, y.mid - n / 2 + n); 0 }
        TBM_GETTHUMBLENGTH => get(h, |t| t.knob) as isize,
        // (only the ones that say so can have another; and round it has to be big enough to take)
        TBM_SETTHUMBLENGTH => { if s & TBS_FIXEDLENGTH != 0 { get(h, |t| t.knob = (a as i32).clamp(look::scaled(8), look::scaled(40))); } again() }
        TBM_GETBUDDY => get(h, |t| t.beside[(a == 0) as usize]) as isize,
        TBM_SETBUDDY => { let was = get(h, |t| std::mem::replace(&mut t.beside[(a == 0) as usize], b as usize)); settle(h); was as isize }
        TBM_GETTOOLTIPS => get(h, |t| t.tip) as isize,
        TBM_SETTOOLTIPS => { get(h, |t| t.tip = a); if a != 0 && exists(a) { let me = [72u64 | (TTF_TRACK as u64) << 32, h as u64, h as u64, 0, 0, 0, u64::MAX, 0, 0, 0]; msg::send(a, TTM_ADDTOOLW, 0, me.as_ptr() as isize); } 0 }
        TBM_SETTIPSIDE => get(h, |t| std::mem::replace(&mut t.side, a as u32)) as isize,
        TBM_SETUNICODEFORMAT | TBM_GETUNICODEFORMAT => 1,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_has_its_place_and_comes_back() {
        let y = Way { upright: false, from: 11, to: 211, mid: 15, z: 18 };
        assert_eq!((y.at(0, 0, 100), y.at(50, 0, 100), y.at(100, 0, 100)), (11, 111, 211));
        for v in -50..=50 { assert_eq!(y.value(y.at(v, -50, 50), -50, 50), v); }
        assert_eq!((y.value(-400, 0, 7), y.value(900, 0, 7)), (0, 7));
        // (nothing to choose from, and as much as there can be)
        assert_eq!((y.at(3, 3, 3), y.value(100, 3, 3)), (11, 3));
        assert_eq!((y.at(i32::MAX, i32::MIN, i32::MAX), y.value(211, i32::MIN, i32::MAX)), (211, i32::MAX));
    }

    #[test]
    fn marks_are_at_every_so_many_and_at_the_ends() {
        let t = |every, marks: &[i32]| Slider { min: 0, max: 10, pos: 0, step: 1, leap: 2, picked: (0, 0), marks: marks.to_vec(), every, knob: 18, hot: false, held: None, goes: 0, turned: 0, beside: [0; 2], tip: 0, side: 0 };
        assert_eq!(marks(&t(4, &[]), TBS_AUTOTICKS), [0, 4, 8, 10]);
        assert_eq!(marks(&t(4, &[3, 8, 10]), 0), [0, 3, 8, 10]);
        assert!(marks(&t(1, &[]), TBS_NOTICKS).is_empty());
    }
}
