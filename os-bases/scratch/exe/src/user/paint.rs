//! What of a window has to be painted again, where it may draw, its frame, its caret, and texts in boxes.

use std::sync::Arc;

use super::{class_is, convert, desk, exists, input, look, me, menu, msg, n::*, scroll, seen, us, w, Lock, DESKTOP};
use crate::{gdi::{self, draw::{swap, Bits, Ink, Surf}, region::{self, Point, Rect, Region}, text::Font}, win::*};

/// Where a window's drawing goes: the desktop's window it's in, and the parts of it nothing else covers.
pub fn aim(h: usize, whole: bool) -> Option<Surf> {
    us(|u| {
        let mut t = u.wins.get(&h)?;
        while t.child() { t = u.wins.get(&t.parent)?; }
        let desk = t.top.clone()?;
        // (one whose whole picture the program gives isn't painted in)
        if !u.seen(h) || desk.given() { return None }
        let bits = desk.bits();
        let (ox, oy) = (t.rect.l, t.rect.t + t.cap);
        let me = u.wins.get(&h)?;
        // (each one's corner on the picture, from it up to the top)
        let corner = |h: usize| { let (mut x, mut y, mut h) = (0, 0, h); while let Some(w) = u.wins.get(&h) { x += w.rect.l; y += w.rect.t; if !w.child() { break } let Some(p) = u.wins.get(&w.parent) else { break }; x += p.inner.l; y += p.inner.t; h = w.parent; } (x - ox, y - oy) };
        let (x, y) = corner(h);
        let inner = me.inner.moved(x, y);
        let own = if whole { Rect::size(me.rect.w(), me.rect.h()).moved(x, y) } else { inner };
        let mut clip = region::of(own.and(&bits.rect()));
        if me.style & WS_CLIPCHILDREN != 0 || whole { for k in &me.kids { let k = &u.wins[k]; if k.style & WS_VISIBLE != 0 && (me.style & WS_CLIPCHILDREN != 0) { clip = region::minus_one(&clip, &k.rect.moved(inner.l, inner.t)); } } }
        let mut at = h;
        while let Some(w) = u.wins.get(&at) {
            if !w.child() || clip.is_empty() { break }
            let p = u.wins.get(&w.parent)?;
            let (px, py) = corner(w.parent);
            let inner = p.inner.moved(px, py);
            clip = region::and_one(&clip, &inner);
            if w.style & WS_CLIPSIBLINGS != 0 { for k in p.kids.iter().take_while(|k| **k != at) { let k = &u.wins[k]; if k.style & WS_VISIBLE != 0 { clip = region::minus_one(&clip, &k.rect.moved(inner.l, inner.t)); } } }
            at = w.parent;
        }
        let (x, y) = if whole { (x, y) } else { (inner.l, inner.t) };
        Some(Surf { bits, x, y, clip, seen: Some(desk.seen.clone()) })
    })
}

/// Says that (a part of) a window has to be painted again. `kids`: and what's in it there; when nothing's said, only if it would draw over them.
pub fn invalidate(h: usize, r: Option<&[Rect]>, erase: bool, kids: Option<bool>) {
    let mut threads = Vec::new();
    us(|u| {
        let mut todo = vec![(h, r.map(|r| r.to_vec()))];
        // (what lies over it is painted again too, or it would be gone)
        if let Some((w, p)) = u.wins.get(&h).filter(|w| w.child() && w.style & WS_CLIPSIBLINGS == 0).and_then(|w| Some((w, u.wins.get(&w.parent)?))) {
            let o = (w.rect.l + w.inner.l, w.rect.t + w.inner.t);
            let mine: Region = match r { Some(r) => r.iter().map(|r| r.moved(o.0, o.1)).collect(), None => region::of(w.rect) };
            for k in p.kids.iter().skip_while(|k| **k != h).skip(1) { let Some(c) = u.wins.get(k).filter(|c| c.style & WS_VISIBLE != 0) else { continue }; let hit: Region = mine.iter().filter(|r| !r.and(&c.rect).empty()).map(|r| r.moved(-c.rect.l - c.inner.l, -c.rect.t - c.inner.t)).collect(); if !hit.is_empty() { todo.push((*k, Some(hit))); } }
        }
        while let Some((h, r)) = todo.pop() {
            let Some(w) = u.wins.get_mut(&h) else { continue };
            if w.style & WS_VISIBLE == 0 { continue }
            let all = Rect::size(w.inner.w(), w.inner.h());
            let new = match &r { Some(r) => region::and_one(r, &all), None => region::of(all) };
            if kids.unwrap_or(w.style & WS_CLIPCHILDREN == 0) {
                let list = w.kids.clone();
                for k in list { let Some(c) = u.wins.get_mut(&k) else { continue };
                    let Some(r) = &r else { c.frame = true; todo.push((k, None)); continue };
                    let hit: Region = r.iter().filter(|r| !r.and(&c.rect).empty()).map(|r| r.moved(-c.rect.l - c.inner.l, -c.rect.t - c.inner.t)).collect();
                    if !hit.is_empty() { c.frame = true; todo.push((k, Some(hit))); }
                }
            }
            let Some(w) = u.wins.get_mut(&h) else { continue };
            w.erase |= erase;
            if !new.is_empty() {
                w.stale = if w.stale.len() > 40 { region::of(region::around(&w.stale).or(&region::around(&new))) } else { region::or(&w.stale, &new) };
                if !threads.contains(&w.thread) { threads.push(w.thread); }
            } else if w.frame { w.stale = region::of(Rect::size(1, 1)); if !threads.contains(&w.thread) { threads.push(w.thread); } }
        }
    });
    for t in threads { msg::poke(t); }
}
pub fn spoil(h: usize, r: Option<&[Rect]>, erase: bool) { invalidate(h, r, erase, Some(true)) }
/// For our own controls: all of it, over what's there.
pub fn again(h: usize) { invalidate(h, None, false, Some(false)) }

/// Paints what has to be, now.
pub unsafe fn update(h: usize) {
    let me = me();
    let all: Vec<usize> = us(|u| { let mut v = Vec::new(); u.tree(h, &mut v); v.retain(|h| u.wins[h].thread == me); v });
    for h in all { if w(h, |w| !w.stale.is_empty() && !w.mute).unwrap_or(false) && seen(h) { msg::send(h, WM_PAINT, 0, 0); } }
}

/// PAINTSTRUCT.
#[repr(C)]
#[derive(Default)]
pub struct Ps { pub dc: usize, pub erase: i32, pub r: Rect, pub rest: [u32; 10] }

/// The color a control's round corners leave free: what its window is filled with.
pub fn behind(h: usize) -> u32 {
    let p = w(h, |w| w.parent).unwrap_or(0);
    let b = w(p, |w| w.class.brush).unwrap_or(0);
    if class_is(p, "#32770") || b == 0 { return look::look().page }
    match gdi::brush_of(b) { gdi::Brush::Solid(c) => swap(c), _ => look::look().page }
}

/// A window's frame: a menu bar, scroll bars, and the line around a box.
pub unsafe fn draw_frame(h: usize) {
    let Some((style, ex, child, inner, size, menu)) = w(h, |w| (w.style, w.ex, w.child(), w.inner, Rect::size(w.rect.w(), w.rect.h()), if w.child() { 0 } else { w.id })) else { return };
    if menu != 0 && inner.t > 0 { menu::draw_bar(h); }
    let Some(s) = aim(h, true) else { return };
    let l = look::look();
    let f = super::frame(style, ex, false);
    let edge = f.l;
    if edge > 0 {
        let mut out = s.clone();
        let (sx, sy) = (s.x, s.y);
        // (the client area isn't the frame's to draw on)
        let (v, u) = scroll::shown(h);
        let b = super::bar_size();
        let hole = Rect::new(inner.l, inner.t, inner.r + if v { b } else { 0 }, inner.b + if u { b } else { 0 }).moved(sx, sy);
        out.clip = region::minus_one(&out.clip, &hole);
        let soft = class_is(h, "Edit") || class_is(h, "ListBox") || class_is(h, "ComboLBox") || class_is(h, "Static") || ex & WS_EX_CLIENTEDGE != 0;
        let focus = us(|u| u.focus) == h && class_is(h, "Edit");
        if !child { out.fill(&size, &Ink::Solid(l.field_line), 13); }
        else if soft {
            out.solid(size, behind(h));
            let fill = if class_is(h, "Edit") || class_is(h, "ListBox") { swap(field_color(h)) } else if class_is(h, "Static") { behind(h) } else { l.field };
            out.round(size, look::fine(6.0), Some(fill), Some(if focus { (l.accent, look::fine(2.0)) } else { (l.field_line, look::fine(1.0).max(1.0)) }));
        } else { for r in [Rect::new(0, 0, size.r, 1), Rect::new(0, size.b - 1, size.r, size.b), Rect::new(0, 0, 1, size.b), Rect::new(size.r - 1, 0, size.r, size.b)] { out.solid(r, l.field_line); } }
        desk::stirred();
    }
    scroll::draw(h);
}
/// What an edit box or a list is filled with: its window may have a wish.
pub unsafe fn field_color(h: usize) -> u32 {
    if let Some(c) = super::rich::ground(h) { return c }
    let d = gdi::window_dc(h, false, Some(Vec::new()), false);
    let p = w(h, |w| w.parent).unwrap_or(0);
    let (style, edit) = (w(h, |w| w.style).unwrap_or(0), class_is(h, "Edit"));
    let m = if edit && style & (WS_DISABLED | 0x800) != 0 { WM_CTLCOLORSTATIC } else if edit { WM_CTLCOLOREDIT } else { WM_CTLCOLORLISTBOX };
    let b = msg::send(p, m, d, h as isize) as usize;
    gdi::done_with(d);
    match gdi::brush_of(b) { gdi::Brush::Solid(c) => c, _ => look::sys(40) }
}

// ---- the caret
/// `bits`: the picture a program gave for it. `under`: where it's seen now, and for our own text boxes what's under it; others are turned around
/// twice, as Windows does it: what a program draws there meanwhile stays (PuTTY's is an empty picture, only for who reads the screen out loud).
struct Caret { h: usize, x: i32, y: i32, w: i32, t: i32, hidden: i32, bits: Option<Arc<Bits>>, under: Option<(Rect, Option<Arc<Bits>>)> }
static CARET: Lock<Caret> = Lock::new(Caret { h: 0, x: 0, y: 0, w: 1, t: 10, hidden: 1, bits: None, under: None });
const BLINK: usize = 0xffff_fff1;
fn caret_off() {
    let (h, u, own) = { let mut c = CARET.lock(); (c.h, c.under.take(), c.bits.clone()) };
    let (Some((r, b)), Some(s)) = (u, aim(h, false)) else { return };
    match b { Some(b) => s.copy(r, &b, b.rect(), 0xcc, &Ink::None, None, false), None => caret_turn(&s, r, own.as_deref()) }
    desk::stirred();
}
/// Once: it's seen. Twice: it was never there.
fn caret_turn(s: &Surf, r: Rect, own: Option<&Bits>) { match own { Some(b) => s.copy(r, b, b.rect(), 0x66, &Ink::None, b.mono().then_some((0, 0xffffff)), false), None => s.pattern(&r, &Ink::None, 0x55) } }
fn caret_on() {
    let (h, r) = { let c = CARET.lock(); if c.h == 0 || c.hidden > 0 || c.under.is_some() { return } (c.h, Rect::new(c.x, c.y, c.x + c.w.max(1), c.y + c.t)) };
    let Some(s) = aim(h, false) else { return };
    let under = class_is(h, "Edit").then(|| {
        let b = Arc::new(Bits::screen(r.w(), r.h()));
        Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None }.copy(b.rect(), &s.bits, r.moved(s.x, s.y), 0xcc, &Ink::None, None, false);
        b
    });
    if under.is_some() { s.solid(r, look::look().accent); } else { let own = CARET.lock().bits.clone(); caret_turn(&s, r, own.as_deref()); }
    CARET.lock().under = Some((r, under));
    desk::stirred();
}
unsafe extern "win64" fn blink(_: usize, _: u32, _: usize, _: u32) { let on = CARET.lock().under.is_some(); if on { caret_off() } else { caret_on() } desk::flush(); }

/// The device context a kind of window gets: one of its own that stays as it was, or a new one.
fn kept(h: usize) -> bool { w(h, |w| w.class.style & (CS_OWNDC | CS_CLASSDC) != 0).unwrap_or(false) }

// ---- texts in boxes
const CENTER: u32 = 1; const RIGHT: u32 = 2; const MIDDLE: u32 = 4; const BOTTOM: u32 = 8; const WORDS: u32 = 0x10; const ONE: u32 = 0x20; const TABS: u32 = 0x40; const TABSTOP: u32 = 0x80; const FREE: u32 = 0x100; const ONLY: u32 = 0x400; const PLAIN: u32 = 0x800; const PATH_DOTS: u32 = 0x4000; const DOTS: u32 = 0x8000; const WORD_DOTS: u32 = 0x40000; const HIDE: u32 = 0x100000;
/// A text with & before a letter: without it, and where the line under it goes.
pub fn amp(t: &str) -> (String, Option<usize>) {
    let (mut out, mut at, mut c) = (String::new(), None, t.chars().peekable());
    while let Some(x) = c.next() { if x == '&' { if c.peek() == Some(&'&') { c.next(); out.push('&'); } else if c.peek().is_some() { at = Some(out.chars().count()); } } else { out.push(x); } }
    (out, at)
}
/// Where a text's lines are broken to fit in a width.
pub fn lines(f: &Font, t: &str, width: i32, words: bool) -> Vec<String> {
    let mut out = Vec::new();
    let wd = |s: &str| f.width(&crate::win::w(s));
    for l in t.replace("\r\n", "\n").split(['\n', '\r']) {
        if !words || wd(l) <= width { out.push(l.to_string()); continue }
        let mut line = String::new();
        let mut x = 0;
        for word in l.split_inclusive([' ', '\t']) {
            let (all, bare) = (wd(word), wd(word.trim_end()));
            if x > 0 && x + bare > width { out.push(line.trim_end().to_string()); line.clear(); x = 0; }
            line.push_str(word);
            x += all;
        }
        out.push(line.trim_end_matches(' ').to_string());
    }
    out
}
pub fn dotted(f: &Font, t: &str, width: i32, path: bool) -> String {
    let wd = |s: &str| f.width(&crate::win::w(s));
    if wd(t) <= width { return t.into() }
    if path { if let Some(i) = t.rfind(['\\', '/']) { let (mut a, b) = (t[..i].to_string(), &t[i..]); while !a.is_empty() && wd(&format!("{a}…{b}")) > width { a.pop(); } if !a.is_empty() { return format!("{a}…{b}") } } }
    let mut s = t.to_string();
    while !s.is_empty() && wd(&format!("{s}…")) > width { s.pop(); }
    format!("{}…", s.trim_end())
}
/// Draws (or only measures) a text in a box. Gives how high it is.
pub fn text_in(dc: usize, t: &str, r: &mut Rect, f: u32) -> i32 {
    let Some(d) = gdi::dc(dc) else { return 0 };
    let font = gdi::font(d.font);
    let (t, under) = if f & PLAIN != 0 { (t.to_string(), None) } else { amp(t) };
    let t = if f & TABS != 0 { t } else { t.replace('\t', " ") };
    let one = f & ONE != 0;
    let mut all = if one { vec![t.replace(['\r', '\n'], " ")] } else { lines(&font, &t, r.w(), f & WORDS != 0) };
    if f & (DOTS | PATH_DOTS | WORD_DOTS) != 0 { for l in &mut all { *l = dotted(&font, l, r.w(), f & PATH_DOTS != 0); } }
    let tab = if f & TABSTOP != 0 { (f >> 8 & 255) as i32 } else { 8 } * font.average;
    let cells = |l: &str| -> (Vec<(Vec<u16>, i32)>, i32) { let (mut x, mut v) = (0, Vec::new()); for (i, c) in l.split('\t').enumerate() { if i > 0 { x = (x / tab.max(1) + 1) * tab; } let u = crate::win::w(c); let n = font.width(&u); v.push((u, x)); x += n; } (v, x) };
    let high = font.height() + if f & 0x200 != 0 { font.gap } else { 0 };
    let (wide, tall) = (all.iter().map(|l| cells(l).1).max().unwrap_or(0), high * all.len() as i32);
    let top = if one && f & MIDDLE != 0 { r.t + (r.h() - tall) / 2 } else if one && f & BOTTOM != 0 { r.b - tall } else { r.t };
    if f & ONLY != 0 { if f & CENTER == 0 && f & RIGHT == 0 || wide > r.w() { r.r = r.l + wide; } r.b = top + tall; return r.b - r.t }
    let (ink, paper, clear) = (swap(d.ink), swap(d.paper), d.clear);
    gdi::on(dc, |_, s| {
        let mut before = 0;
        for (i, l) in all.iter().enumerate() {
            let (v, n) = cells(l);
            let x = if f & CENTER != 0 { r.l + (r.w() - n) / 2 } else if f & RIGHT != 0 { r.r - n } else { r.l };
            let y = top + i as i32 * high;
            if f & FREE == 0 && y >= r.b && i > 0 { break }
            let within = (f & FREE == 0).then_some(&*r);
            let b = Rect::new(x, y, x + n, y + font.height());
            let b = within.map_or(b, |w| b.and(w));
            if !clear { s.solid(b, paper); }
            let ink = look::ink_on(s, b, ink, (!clear).then_some(paper));
            for (u, at) in &v { font.draw(s, x + at, y + font.up, &font.laid(u, 0), ink, within); }
            let count = l.chars().count();
            if let Some(k) = under.filter(|k| *k >= before && *k < before + count && f & HIDE == 0 && input::cues()) {
                let (a, b): (String, String) = (l.chars().take(k - before).collect(), l.chars().skip(k - before).take(1).collect());
                let a = font.width(&crate::win::w(&a));
                let b = Rect::new(x + a, y + font.up + look::scaled(1).max(1), x + a + font.width(&crate::win::w(&b)), y + font.up + look::scaled(1).max(1) * 2);
                s.solid(within.map_or(b, |w| b.and(w)), ink);
            }
            before += count + 1;
        }
    });
    if one && f & MIDDLE != 0 { return top + tall - r.t }
    tall
}

/// Standard parts a program draws itself (DrawFrameControl).
unsafe fn part(dc: usize, r: &Rect, kind: u32, state: u32) {
    let l = look::look();
    let (off, down) = (state & 0x100 != 0, state & 0x200 != 0);
    gdi::on(dc, |c, s| {
        let r = &r.moved(c.shift().x, c.shift().y);
        let ink = if off { l.dim } else { l.text };
        match kind {
            4 => match state & 0x1f { 0x10 => s.round(r.inner(1, 1), r.h() as f32 / 2.0, Some(if down { l.button_hot } else { l.button }), None), 4 | 8 => super::button::ring(s, *r, state & 0x400 != 0, off), _ => super::button::tick(s, *r, (state & 0x400 != 0) as u32, off) },
            3 => { s.solid(*r, if down { l.hot } else { l.panel }); look::arrow(s, *r, [1, 0, 2, 3, 0][(state & 0xf).min(4) as usize], ink); }
            2 => { let c = Rect::new(r.l, r.t, r.l + r.w().min(r.h()), r.t + r.w().min(r.h())); match state & 15 { 0 => look::chevron(s, c, 3, l.text), 2 => s.round(c.inner(c.w() / 3, c.w() / 3), 99.0, Some(l.text), None), _ => look::check(s, c, l.text) } }
            1 => { s.solid(*r, if down { l.hot } else { l.bar }); if state & 15 == 0 { look::cross(s, *r, ink); } }
            _ => {}
        }
    });
}

unsafe fn dc_of(h: usize, whole: bool) -> usize { let h = if h == DESKTOP { 0 } else { h }; if h != 0 && !exists(h) { set_error(1400); return 0 } gdi::window_dc(h, whole, None, !whole && h != 0 && kept(h)) }
unsafe fn rects(r: *const Rect) -> Option<Vec<Rect>> { (!r.is_null()).then(|| vec![*r]) }

win! {
    fn GetDC(h: usize) -> usize { dc_of(h, false) }
    fn GetWindowDC(h: usize) -> usize { dc_of(h, true) }
    fn GetDCEx(h: usize, r: usize, f: u32) -> usize { let d = dc_of(h, f & 1 != 0); if f & 0x80 != 0 { if let Some(r) = gdi::region_of(r) { let p = super::rect_of(h); let o = if f & 1 != 0 { Point { x: p.l, y: p.t } } else { super::origin(h) }; gdi::with(d, (), |d| d.only = Some(region::moved(&r, -o.x, -o.y))); } } d }
    fn ReleaseDC(h: usize, d: usize) -> i32 { gdi::done_with(d); 1 }
    fn BeginPaint(h: usize, p: *mut Ps) -> usize {
        let Some((stale, erase, frame)) = w(h, |w| (std::mem::take(&mut w.stale), std::mem::take(&mut w.erase), std::mem::take(&mut w.frame))) else { return 0 };
        let mine = CARET.lock().h == h;
        if mine { caret_off(); }
        if frame { msg::send(h, WM_NCPAINT, 1, 0); }
        let r = region::around(&stale);
        let d = gdi::window_dc(h, false, Some(stale), kept(h));
        let p = &mut *p;
        *p = Ps { dc: d, erase: 0, r, rest: [0; 10] };
        if erase { p.erase = (msg::send(h, WM_ERASEBKGND, d, 0) == 0) as i32; }
        d
    }
    fn EndPaint(h: usize, p: *const Ps) -> i32 { let d = (*p).dc; gdi::with(d, (), |d| d.only = None); gdi::done_with(d); if CARET.lock().h == h { caret_on(); } desk::stirred(); 1 }
    fn InvalidateRect(h: usize, r: *const Rect, erase: i32) -> i32 { if h == 0 { let all = us(|u| u.tops.clone()); for h in all { spoil(h, None, true); } return 1 } invalidate(h, rects(r).as_deref(), erase != 0, None); 1 }
    fn InvalidateRgn(h: usize, r: usize, erase: i32) -> i32 { invalidate(h, if r == 0 { None } else { gdi::region_of(r) }.as_deref(), erase != 0, None); 1 }
    fn ValidateRect(h: usize, r: *const Rect) -> i32 { let r = rects(r); w(h, |w| { w.stale = match &r { Some(r) => region::minus(&w.stale, r), None => Vec::new() }; if w.stale.is_empty() { w.erase = false; } }); 1 }
    fn ValidateRgn(h: usize, r: usize) -> i32 { let r = if r == 0 { None } else { gdi::region_of(r) }; w(h, |w| { w.stale = match &r { Some(r) => region::minus(&w.stale, r), None => Vec::new() }; if w.stale.is_empty() { w.erase = false; } }); 1 }
    fn UpdateWindow(h: usize) -> i32 { update(h); 1 }
    fn RedrawWindow(h: usize, r: *const Rect, rgn: usize, f: u32) -> i32 {
        let h = if h == 0 { us(|u| u.tops.first().copied()).unwrap_or(0) } else { h };
        let part = if rgn != 0 { gdi::region_of(rgn) } else { rects(r) };
        let kids = if f & 0x80 != 0 { Some(true) } else if f & 0x40 != 0 { Some(false) } else { None };
        if f & 1 != 0 { if f & 0x400 != 0 { w(h, |w| w.frame = true); } invalidate(h, part.as_deref(), f & 4 != 0, kids); }
        if f & 8 != 0 { w(h, |w| { w.stale = match &part { Some(r) => region::minus(&w.stale, r), None => Vec::new() }; }); }
        if f & 0x100 != 0 { update(h); }
        1
    }
    fn GetUpdateRect(h: usize, r: *mut Rect, erase: i32) -> i32 { let s = w(h, |w| region::around(&w.stale)).unwrap_or_default(); if !r.is_null() { *r = s; } !s.empty() as i32 }
    fn GetUpdateRgn(h: usize, r: usize, erase: i32) -> i32 { let s = w(h, |w| w.stale.clone()).unwrap_or_default(); gdi::set_region(r, s) }
    fn ExcludeUpdateRgn(d: usize, h: usize) -> i32 { 1 }
    fn LockWindowUpdate(h: usize) -> i32 { 1 }
    fn PrintWindow(h: usize, d: usize, f: u32) -> i32 { let Some(s) = aim(h, f & 1 == 0) else { return 0 }; let z = super::size_of(h, f & 1 == 0); gdi::on(d, |_, t| t.copy(z, &s.bits, z.moved(s.x, s.y), 0xcc, &Ink::None, None, false)) }

    fn ScrollWindowEx(h: usize, dx: i32, dy: i32, r: *const Rect, clip: *const Rect, gone: usize, bounds: *mut Rect, f: u32) -> i32 {
        let all = super::size_of(h, false);
        let r0 = if r.is_null() { all } else { (*r).and(&all) };
        let c = if clip.is_null() { all } else { (*clip).and(&all) };
        let to = if r.is_null() { c } else { r0.moved(dx, dy).or(&r0).and(&c) };
        let caret = CARET.lock().h == h;
        if caret { caret_off(); }
        let landed = r0.moved(dx, dy).and(&to);
        if let Some(mut s) = aim(h, false) { s.clip = region::and_one(&s.clip, &to.moved(s.x, s.y)); let b = s.bits.clone(); s.copy(landed, &b, landed.moved(s.x - dx, s.y - dy), 0xcc, &Ink::None, None, false); desk::stirred(); }
        // (what was to be painted there moved too)
        let bare = region::minus_one(&region::of(to.and(&r0.or(&landed))), &landed);
        w(h, |w| { let m = region::and_one(&region::moved(&region::and_one(&w.stale, &r0), dx, dy), &to); w.stale = region::or(&region::minus_one(&w.stale, &to), &m); });
        if f & 1 != 0 {
            let kids = us(|u| u.wins.get(&h).map(|w| w.kids.clone()).unwrap_or_default());
            for k in kids { let Some(q) = w(k, |w| w.rect) else { continue }; if r.is_null() || !q.and(&r0).empty() { super::place(k, 0, q.l + dx, q.t + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } }
        }
        if f & 2 != 0 || f == 0 && gone == 0 && bounds.is_null() { invalidate(h, Some(&bare), f & 4 != 0 || f == 0, Some(false)); }
        if !bounds.is_null() { *bounds = region::around(&bare); }
        let k = bare.len();
        if gone != 0 { gdi::set_region(gone, bare); }
        if caret { { let mut c = CARET.lock(); c.x += dx; c.y += dy; } caret_on(); }
        if k > 1 { 3 } else { k as i32 + 1 }
    }
    fn ScrollWindow(h: usize, dx: i32, dy: i32, r: *const Rect, clip: *const Rect) -> i32 { ScrollWindowEx(h, dx, dy, r, clip, 0, std::ptr::null_mut(), 2 | 4 | r.is_null() as u32); 1 }
    fn ScrollDC(d: usize, dx: i32, dy: i32, r: *const Rect, clip: *const Rect, gone: usize, bounds: *mut Rect) -> i32 {
        let Some(c) = gdi::dc(d) else { return 0 };
        let all = if c.hwnd != 0 { super::size_of(c.hwnd, false) } else { let mut r = Rect::default(); gdi::GetClipBox(d, &mut r); r };
        let r0 = if r.is_null() { all } else { *r };
        let k = if clip.is_null() { all } else { *clip };
        let landed = r0.moved(dx, dy).and(&k);
        gdi::BitBlt(d, landed.l, landed.t, landed.w(), landed.h(), d, landed.l - dx, landed.t - dy, 0xcc0020);
        let bare = region::minus_one(&region::of(r0.and(&k)), &landed);
        if !bounds.is_null() { *bounds = region::around(&bare); }
        if gone != 0 { gdi::set_region(gone, bare); }
        1
    }

    fn CreateCaret(h: usize, b: usize, cx: i32, cy: i32) -> i32 { DestroyCaret(); let bits = if b > 1 { gdi::bitmap(b) } else { None }; let (cx, cy) = match &bits { Some(b) => (b.w, b.h), None => (cx.max(look::scaled(1)), cy) }; *CARET.lock() = Caret { h, x: 0, y: 0, w: cx, t: cy.max(1), hidden: 1, bits, under: None }; 1 }
    fn DestroyCaret() -> i32 { let h = CARET.lock().h; if h == 0 { return 0 } caret_off(); msg::KillTimer(h, BLINK); CARET.lock().h = 0; 1 }
    fn SetCaretPos(x: i32, y: i32) -> i32 { let (h, same) = { let c = CARET.lock(); (c.h, c.x == x && c.y == y) }; if h == 0 { return 0 } if same { return 1 } caret_off(); { let mut c = CARET.lock(); c.x = x; c.y = y; } caret_on(); if CARET.lock().hidden <= 0 { msg::SetTimer(h, BLINK, 530, blink as *const () as usize); } 1 }
    fn GetCaretPos(p: *mut Point) -> i32 { let c = CARET.lock(); *p = Point { x: c.x, y: c.y }; 1 }
    fn ShowCaret(h: usize) -> i32 { let (o, n) = { let mut c = CARET.lock(); if c.h == 0 || h != 0 && c.h != h { return 0 } c.hidden -= 1; (c.h, c.hidden) }; if n <= 0 { caret_on(); msg::SetTimer(o, BLINK, 530, blink as *const () as usize); } 1 }
    fn HideCaret(h: usize) -> i32 { { let mut c = CARET.lock(); if c.h == 0 || h != 0 && c.h != h { return 0 } c.hidden += 1; } caret_off(); 1 }
    fn GetCaretBlinkTime() -> u32 { 530 }
    fn SetCaretBlinkTime(n: u32) -> i32 { 1 }

    fn DrawTextW(d: usize, t: *const u16, n: i32, r: *mut Rect, f: u32) -> i32 { text_in(d, &String::from_utf16_lossy(&gdi::letters_w(t, n)), &mut *r, f) }
    fn DrawTextA(d: usize, t: *const u8, n: i32, r: *mut Rect, f: u32) -> i32 { text_in(d, &String::from_utf16_lossy(&gdi::letters(t, n)), &mut *r, f) }
    fn DrawTextExW(d: usize, t: *const u16, n: i32, r: *mut Rect, f: u32, p: *const i32) -> i32 { let mut f = f; if !p.is_null() && f & TABSTOP != 0 { f = f & !0xff00 | ((*p.add(1)) as u32 & 255) << 8; } text_in(d, &String::from_utf16_lossy(&gdi::letters_w(t, n)), &mut *r, f) }
    fn DrawTextExA(d: usize, t: *const u8, n: i32, r: *mut Rect, f: u32, p: *const i32) -> i32 { text_in(d, &String::from_utf16_lossy(&gdi::letters(t, n)), &mut *r, f) }
    fn TabbedTextOutW(d: usize, x: i32, y: i32, t: *const u16, n: i32, k: i32, stops: *const i32, from: i32) -> u32 {
        let Some(c) = gdi::dc(d) else { return 0 };
        let f = gdi::font(c.font);
        let all = gdi::letters_w(t, n);
        let stops = gdi::slice(stops, k);
        let mut at = x;
        for (i, p) in all.split(|c| *c == 9).enumerate() {
            if i > 0 { let rel = at - from; at = from + stops.iter().copied().find(|s| *s > rel).unwrap_or_else(|| { let s = stops.first().copied().filter(|s| *s > 0 && stops.len() == 1).unwrap_or(f.average * 8).max(1); (rel / s + 1) * s }); }
            gdi::TextOutW(d, at, y, p.as_ptr(), p.len() as i32);
            at += f.width(p);
        }
        (f.height() as u32) << 16 | (at - x) as u32 & 0xffff
    }
    fn TabbedTextOutA(d: usize, x: i32, y: i32, t: *const u8, n: i32, k: i32, stops: *const i32, from: i32) -> u32 { let v = gdi::letters(t, n); TabbedTextOutW(d, x, y, v.as_ptr(), v.len() as i32, k, stops, from) }
    fn GetTabbedTextExtentA(d: usize, t: *const u8, n: i32, k: i32, stops: *const i32) -> u32 { let v = gdi::letters(t, n); GetTabbedTextExtentW(d, v.as_ptr(), v.len() as i32, k, stops) }
    fn GetTabbedTextExtentW(d: usize, t: *const u16, n: i32, k: i32, stops: *const i32) -> u32 { let Some(c) = gdi::dc(d) else { return 0 }; let f = gdi::font(c.font); let mut x = 0; for (i, p) in gdi::letters_w(t, n).split(|c| *c == 9).enumerate() { if i > 0 { let s = gdi::slice(stops, k).iter().copied().find(|s| *s > x); x = s.unwrap_or((x / (f.average * 8).max(1) + 1) * f.average * 8); } x += f.width(p); } (f.height() as u32) << 16 | x as u32 & 0xffff }
    fn GrayStringW(d: usize, b: usize, f: usize, t: *const u16, n: i32, x: i32, y: i32, cx: i32, cy: i32) -> i32 { if f != 0 { return 0 } let was = gdi::SetTextColor(d, look::sys(17)); let v = gdi::letters_w(t, if n == 0 { -1 } else { n }); gdi::TextOutW(d, x, y, v.as_ptr(), v.len() as i32); gdi::SetTextColor(d, was); 1 }
    fn DrawFrameControl(d: usize, r: *const Rect, kind: u32, state: u32) -> i32 { part(d, &*r, kind, state); 1 }
    fn DrawStateW(d: usize, b: usize, f: usize, l: isize, a: usize, x: i32, y: i32, cx: i32, cy: i32, k: u32) -> i32 {
        let off = k & 0x20 != 0;
        match k & 15 {
            1 | 2 => { let t = if a == 0 { wide(l as _) } else { String::from_utf16_lossy(gdi::slice(l as _, a as i32)) }; let was = off.then(|| gdi::SetTextColor(d, look::sys(17))); let m = gdi::SetBkMode(d, 1); let mut r = Rect::new(x, y, x + if cx == 0 { 9999 } else { cx }, y + if cy == 0 { 9999 } else { cy }); text_in(d, &t, &mut r, if k & 15 == 2 { 0 } else { PLAIN } | FREE); gdi::SetBkMode(d, m); if let Some(c) = was { gdi::SetTextColor(d, c); } }
            3 => { super::res::DrawIconEx(d, x, y, l as usize, 0, 0, 0, 0, 3); }
            4 => if let Some(b) = gdi::bitmap(l as usize) { gdi::on(d, |_, s| s.blend(b.rect().moved(x, y), &b, b.rect(), if off { 110 } else { 255 }, false)); },
            _ => return 0,
        }
        1
    }
}
/// (kept together with the texts it's used for)
pub fn said(h: usize) -> String { unsafe { let n = msg::send(h, WM_GETTEXTLENGTH, 0, 0).max(0) as usize; let mut v = vec![0u16; n + 2]; let k = msg::send(h, WM_GETTEXT, n + 1, v.as_mut_ptr() as isize).max(0) as usize; String::from_utf16_lossy(&v[..k.min(n)]) } }
pub fn say(h: usize, t: &str) { let t = convert::w0(t); unsafe { msg::send(h, WM_SETTEXT, 0, t.as_ptr() as isize); } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gdi::text::Asked;

    #[test]
    fn lines_break_between_words() {
        let f = Font::new(Asked { height: -12, ..Default::default() }, 1.0);
        let all = lines(&f, "one two three four\r\nfive", f.width(&crate::win::w("three fou")), true);
        assert_eq!(all, ["one two", "three", "four", "five"]);
        assert_eq!(lines(&f, "one two", 1, false), ["one two"]);
        assert_eq!(amp("&Save && go"), ("Save & go".into(), Some(0)));
        assert_eq!(amp("Save &as"), ("Save as".into(), Some(5)));
    }
}
