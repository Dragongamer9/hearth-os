//! Menus: a window's bar, what drops down from it, and the ones that open where the mouse is. They look like the desktop's own.

use std::{collections::HashMap, sync::atomic::{AtomicBool, Ordering::*}};

use super::{button::Draw, convert, desk, exists, input, list::Measure, look, msg::{self, Msg}, n::*, paint, res, w, Create, Lock, Named};
use crate::{gdi::{self, draw::{mix, swap, Ink, Surf}, region::{Point, Rect}, text::Font}, win::*};

/// Who a key or the mouse is for while a menu is open.
pub const MENU: usize = 0x1_0008;
const GRAY: u32 = 3; const CHECKED: u32 = 8; const DEFAULT: u32 = 0x1000;
const PICTURE: u32 = 4; const BAR_BREAK: u32 = 0x20; const BREAK: u32 = 0x40; const OWN: u32 = 0x100; const RADIO: u32 = 0x200; const LINE: u32 = 0x800; const RIGHT: u32 = 0x4000;

#[derive(Clone, Default)]
struct Item { text: String, id: u32, state: u32, kind: u32, sub: usize, picture: usize, checks: (usize, usize), data: usize }
#[derive(Clone, Default)]
struct Menu { items: Vec<Item>, style: u32, data: usize, help: u32, back: usize }
static ALL: Lock<Option<(usize, HashMap<usize, Menu>)>> = Lock::new(None);
#[track_caller]
fn all<T>(f: impl FnOnce(&mut HashMap<usize, Menu>) -> T) -> T { f(&mut ALL.lock().get_or_insert_with(|| (0x0300_0000, HashMap::new())).1) }
fn give(m: Menu) -> usize { let mut a = ALL.lock(); let (n, all) = a.get_or_insert_with(|| (0x0300_0000, HashMap::new())); *n += 4; all.insert(*n, m); *n }
fn items(h: usize) -> Vec<Item> { all(|a| a.get(&h).map(|m| m.items.clone())).unwrap_or_default() }
pub fn destroy(h: usize) -> bool { let Some(m) = all(|a| a.remove(&h)) else { return false }; for i in m.items { if i.sub != 0 { destroy(i.sub); } } true }
/// A window's menu bar.
pub fn of(h: usize) -> usize { w(h, |w| if w.child() { 0 } else { w.id }).unwrap_or(0) }

/// Where an item is: its menu, and its place in it. By its number, menus inside are looked through too.
fn at(h: usize, which: u32, by_place: bool) -> Option<(usize, usize)> {
    fn go(a: &HashMap<usize, Menu>, h: usize, id: u32) -> Option<(usize, usize)> { let m = a.get(&h)?; m.items.iter().position(|i| i.id == id && i.sub == 0 && i.kind & LINE == 0).map(|i| (h, i)).or_else(|| m.items.iter().find_map(|i| go(a, i.sub, id))) }
    all(|a| if by_place { (a.get(&h)?.items.len() > which as usize).then_some((h, which as usize)) } else { go(a, h, which) })
}
fn change<T>(h: usize, which: u32, by_place: bool, f: impl FnOnce(&mut Item) -> T) -> Option<T> { let (m, i) = at(h, which, by_place)?; all(|a| a.get_mut(&m).map(|m| f(&mut m.items[i]))) }
fn look_at<T>(h: usize, which: u32, by_place: bool, f: impl FnOnce(&Item) -> T) -> Option<T> { change(h, which, by_place, |i| f(i)) }

// ---- out of a program's resources
struct Read<'a> { b: &'a [u8], at: usize }
impl Read<'_> {
    fn two(&mut self) -> Option<u16> { let v = self.b.get(self.at..self.at + 2)?; self.at += 2; Some(u16::from_le_bytes([v[0], v[1]])) }
    fn four(&mut self) -> Option<u32> { Some(self.two()? as u32 | (self.two()? as u32) << 16) }
    fn text(&mut self) -> Option<String> { let mut v = Vec::new(); loop { match self.two()? { 0 => return Some(String::from_utf16_lossy(&v)), c => v.push(c) } } }
}
fn old_kind(r: &mut Read, deep: u32) -> Option<usize> {
    let mut m = Menu::default();
    loop {
        let f = r.two()? as u32;
        let id = if f & 0x10 == 0 { r.two()? as u32 } else { 0 };
        let text = r.text()?;
        let line = f & 0x10 == 0 && id == 0 && text.is_empty() || f & LINE != 0;
        let sub = if f & 0x10 != 0 { if deep > 20 { return None } old_kind(r, deep + 1)? } else { 0 };
        m.items.push(Item { text, id, state: f & (3 | CHECKED), kind: f & (BAR_BREAK | BREAK | RIGHT) | if line { LINE } else { 0 }, sub, ..Item::default() });
        if f & 0x80 != 0 { return Some(give(m)) }
    }
}
fn new_kind(r: &mut Read, deep: u32) -> Option<usize> {
    let mut m = Menu::default();
    loop {
        r.at = r.at.next_multiple_of(4);
        let (kind, state, id, f) = (r.four()?, r.four()?, r.four()?, r.two()?);
        let text = r.text()?;
        r.at = r.at.next_multiple_of(4);
        let sub = if f & 1 != 0 { if deep > 20 { return None } let help = r.four()?; let s = new_kind(r, deep + 1)?; all(|a| if let Some(s) = a.get_mut(&s) { s.help = help; }); s } else { 0 };
        m.items.push(Item { text, id, state, kind, sub, ..Item::default() });
        if f & 0x80 != 0 { return Some(give(m)) }
    }
}
fn read(b: &[u8]) -> usize {
    let mut r = Read { b, at: 0 };
    let (v, n) = (r.two().unwrap_or(9), r.two().unwrap_or(0) as usize);
    r.at = 4 + n;
    match v { 0 => old_kind(&mut r, 0), 1 => new_kind(&mut r, 0), _ => None }.unwrap_or(0)
}
pub fn load(m: usize, name: &Named) -> usize { match res::find_res(m, &Named::Id(res::MENU), name) { Some(b) => read(b), None => { set_error(1814); 0 } } }
/// One of our own: each item's text, its number (none for a line) and whether it can be picked.
pub fn simple(t: &[(&str, u32, bool)]) -> usize { give(Menu { items: t.iter().map(|t| Item { text: t.0.into(), id: t.1, state: if t.2 { 0 } else { GRAY }, kind: if t.0.is_empty() { LINE } else { 0 }, ..Item::default() }).collect(), ..Menu::default() }) }

// ---- how it looks
/// "Save\tCtrl+S" as the desktop says it: "Save", "Ctrl S".
fn halves(t: &str) -> (&str, String) { let (a, b) = t.split_once(['\t', '\x08']).unwrap_or((t, "")); let mut k = b.trim().replace('+', " ").trim_end().to_string(); if b.ends_with('+') { k.push_str(" +"); } (a, k) }
fn wide_of(f: &Font, t: &str) -> i32 { f.width(&crate::win::w(&paint::amp(t).0)) }
fn fonts() -> (std::sync::Arc<Font>, std::sync::Arc<Font>) { (gdi::font(gdi::SYSTEM_FONT), gdi::font(gdi::GUI_FONT)) }

/// Each name on a window's bar, from the window's own corner.
fn bar(h: usize) -> Vec<Rect> {
    let Some((inner, wide)) = w(h, |w| (w.inner, w.rect.w())) else { return Vec::new() };
    let (f, z) = (fonts().0, look::menu_bar());
    let mut x = look::scaled(9);
    let all = items(of(h));
    let mut v: Vec<Rect> = all.iter().map(|i| { let n = if i.kind & PICTURE != 0 { look::scaled(20) } else { wide_of(&f, &i.text) } + look::scaled(20); let r = Rect::new(x, inner.t - z + look::scaled(4), x + n, inner.t - look::scaled(4)); x += n + look::scaled(3); r }).collect();
    // (the ones from a "right" one on are at the other end)
    if let Some(k) = all.iter().position(|i| i.kind & RIGHT != 0) { let by = wide - look::scaled(9) - v.last().map_or(0, |r| r.r); if by > 0 { for r in &mut v[k..] { *r = r.moved(by, 0); } } }
    v
}
/// A window's bar, or one name on it (from 1), on the screen; its menu; and whether it's the one the keys are at.
pub fn bar_info(h: usize, k: i32) -> Option<(Rect, usize, bool)> {
    let (inner, o) = (w(h, |w| w.inner)?, super::rect_of(h));
    let m = of(h);
    if m == 0 { return None }
    let r = if k == 0 { Rect::new(0, inner.t - look::menu_bar(), o.w(), inner.t) } else { *bar(h).get(k as usize - 1)? };
    Some((r.moved(o.l, o.t), m, T.lock().as_ref().is_some_and(|t| t.owner == h && t.bar && (k == 0 || t.hot == k - 1))))
}
pub fn draw_bar(h: usize) {
    let (Some(s), Some((inner, wide))) = (paint::aim(h, true), w(h, |w| (w.inner, w.rect.w()))) else { return };
    let (l, f) = (look::look(), fonts().0);
    s.solid(Rect::new(0, inner.t - look::menu_bar(), wide, inner.t), l.bar);
    let hot = T.lock().as_ref().filter(|t| t.owner == h && t.bar).map_or(-1, |t| t.hot);
    for (k, (i, r)) in items(of(h)).iter().zip(bar(h)).enumerate() {
        if k as i32 == hot { s.round(r, look::fine(5.0), Some(l.hot), None); }
        let (t, line) = paint::amp(&i.text);
        let x = r.l + look::scaled(10);
        gdi::write(&s, &f, x, &r, &crate::win::w(&t), if i.state & GRAY != 0 { l.dim } else { l.text });
        under(&s, &f, x, &r, &t, line, l.text);
    }
    desk::stirred();
}
fn under(s: &Surf, f: &Font, x: i32, r: &Rect, t: &str, at: Option<usize>, ink: u32) {
    let Some(k) = at.filter(|_| input::cues()) else { return };
    let (a, b): (String, String) = (t.chars().take(k).collect(), t.chars().skip(k).take(1).collect());
    let one = look::scaled(1).max(1);
    let (a, y) = (x + f.width(&crate::win::w(&a)), r.t + (r.h() - f.height()) / 2 + f.up + one);
    s.solid(Rect::new(a, y, a + f.width(&crate::win::w(&b)), y + one), ink);
}

// ---- open ones
#[derive(Clone, Default)]
struct Open { menu: usize, win: usize, hot: i32, rects: Vec<Rect>, size: (i32, i32), scroll: i32, left: i32 }
impl Open {
    fn tall(&self) -> i32 { self.rects.iter().map(|r| r.b).max().unwrap_or(0) + look::scaled(5) }
}
/// `hot`: which name of the bar. `dropped`: it's open, not only marked. `later`: which one opens when the mouse stays on it.
struct Track { owner: usize, bar: bool, hot: i32, dropped: bool, open: Vec<Open>, flags: u32, from: Point, moved: bool, chosen: Option<(usize, usize)>, over: bool, later: Option<(usize, i32)> }
static T: Lock<Option<Track>> = Lock::new(None);
static ON: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { ON.load(SeqCst) }
#[track_caller]
fn t<R: Default>(f: impl FnOnce(&mut Track) -> R) -> R { T.lock().as_mut().map(f).unwrap_or_default() }

/// Where each item of a menu is in its window, and how big that is.
unsafe fn arrange(owner: usize, menu: usize) -> Open {
    let (f, small) = fonts();
    let all = items(menu);
    let pad = look::scaled(5);
    let marks = all.iter().any(|i| i.state & CHECKED != 0 || i.picture != 0 && i.kind & PICTURE == 0 || i.checks.1 != 0);
    let left = look::scaled(if marks { 34 } else { 12 });
    let mut out: Vec<Rect> = Vec::new();
    let (mut x, mut y, mut wide, mut from, mut tall) = (pad, pad, look::scaled(130), 0, 0);
    let most = look::screen().1 - look::scaled(20);
    for (k, i) in all.iter().enumerate() {
        if k > 0 && i.kind & (BREAK | BAR_BREAK) != 0 { for r in &mut out[from..] { r.r = x + wide; } x += wide + pad; y = pad; wide = 0; from = k; }
        let (mut n, mut h) = (0, look::scaled(32));
        if i.kind & OWN != 0 { let mut m = Measure { kind: 1, id: 0, item: i.id, w: 0, h: 0, data: i.data }; msg::send(owner, WM_MEASUREITEM, 0, &mut m as *mut Measure as isize); n = m.w as i32 + left; h = (m.h as i32).max(1); }
        else if i.kind & LINE != 0 { h = look::scaled(9); }
        else if i.kind & PICTURE != 0 { if let Some(b) = gdi::bitmap(i.picture) { n = b.w + left + pad * 2; h = h.max(b.h + pad); } }
        else { let (a, b) = halves(&i.text); n = left + wide_of(&f, a) + if b.is_empty() { look::scaled(if i.sub != 0 { 34 } else { 24 }) } else { look::scaled(92) + small.width(&crate::win::w(&b)) }; }
        wide = wide.max(n);
        out.push(Rect::new(x, y, x, y + h));
        y += h;
        tall = tall.max(y);
    }
    for r in &mut out[from..] { r.r = x + wide; }
    Open { menu, win: 0, hot: -1, rects: out, size: (x + wide + pad, (tall.max(pad) + pad).min(most)), scroll: 0, left }
}

unsafe fn draw(h: usize) {
    let Some((o, owner)) = T.lock().as_ref().and_then(|t| t.open.iter().find(|o| o.win == h).map(|o| (o.clone(), t.owner))) else { return };
    let mut p = paint::Ps::default();
    let d = paint::BeginPaint(h, &mut p);
    if let Some(s) = paint::aim(h, false) { draw_items(&s, d, &o, owner, super::size_of(h, false)); }
    paint::EndPaint(h, &p);
}
unsafe fn draw_items(s: &Surf, d: usize, o: &Open, owner: usize, r: Rect) {
    let (l, (f, small), one) = (look::look(), fonts(), look::scaled(1).max(1));
    s.solid(r, l.popup);
    for (k, (i, q)) in items(o.menu).iter().zip(&o.rects).enumerate() {
        let q = q.moved(0, -o.scroll);
        if q.b <= 0 || q.t >= r.b { continue }
        let (hot, off) = (o.hot == k as i32, i.state & GRAY != 0);
        let (ink, soft) = if off { let c = mix(l.popup, l.dim, 150); (c, c) } else { (l.text, l.dim) };
        if i.kind & LINE != 0 && i.kind & OWN == 0 { let y = (q.t + q.b) / 2; s.solid(Rect::new(q.l + look::scaled(10), y, q.r - look::scaled(10), y + one), l.line); continue }
        if hot && !off { s.round(q, look::fine(6.0), Some(l.hot), None); }
        if i.kind & OWN != 0 {
            let was = gdi::select(d, gdi::SYSTEM_FONT);
            gdi::SetTextColor(d, swap(ink));
            gdi::SetBkColor(d, swap(if hot { l.hot } else { l.popup }));
            let di = Draw { kind: 1, id: 0, item: i.id, action: 1, state: hot as u32 | if off { 6 } else { 0 } | i.state & CHECKED, h: o.menu, dc: d, r: q, data: i.data };
            msg::send(owner, WM_DRAWITEM, 0, &di as *const Draw as isize);
            gdi::select(d, was);
            continue
        }
        let z = look::scaled(16);
        let mark = Rect::new(q.l + look::scaled(9), (q.t + q.b - z) / 2, q.l + look::scaled(9) + z, (q.t + q.b + z) / 2);
        let middle = |b: &gdi::draw::Bits, x: i32| b.rect().moved(x, (q.t + q.b - b.h) / 2);
        if let Some(b) = gdi::bitmap(if i.state & CHECKED != 0 { i.checks.0 } else { i.checks.1 }) { s.copy(middle(&b, mark.l), &b, b.rect(), 0xcc, &Ink::None, None, false); }
        else if i.state & CHECKED != 0 { if i.kind & RADIO != 0 { s.round(mark.inner(z * 5 / 16, z * 5 / 16), 99.0, Some(ink), None); } else { look::check(s, mark, ink); } }
        else if let Some(b) = gdi::bitmap(i.picture).filter(|_| i.kind & PICTURE == 0) { s.blend(middle(&b, mark.l), &b, b.rect(), if off { 110 } else { 255 }, b.bpp == 32); }
        if i.kind & PICTURE != 0 { if let Some(b) = gdi::bitmap(i.picture) { s.copy(middle(&b, q.l + o.left), &b, b.rect(), 0xcc, &Ink::None, None, false); } continue }
        let (a, b) = halves(&i.text);
        let (a, line) = paint::amp(a);
        gdi::write(s, &f, q.l + o.left, &q, &crate::win::w(&a), ink);
        under(s, &f, q.l + o.left, &q, &a, line, ink);
        let b = crate::win::w(&b);
        gdi::write(s, &small, q.r - look::scaled(12) - small.width(&b), &q, &b, soft);
        if i.sub != 0 { look::chevron(s, Rect::new(q.r - look::scaled(24), q.t, q.r - look::scaled(8), q.b), 3, soft); }
    }
    // (more than fits: what's above and below is said by a small arrow)
    for (on, y, way) in [(o.scroll > 0, 0, 1), (o.tall() - o.scroll > r.b, r.b - look::scaled(18), 0)] { if on { let q = Rect::new(0, y, r.r, y + look::scaled(18)); s.solid(q, l.popup); look::chevron(s, q, way, l.dim); } }
    s.round(r, look::fine(8.0), None, Some((l.line, look::fine(1.0).max(1.0))));
}
/// The window a menu is in (the class "#32768").
pub unsafe extern "win64" fn popup(h: usize, m: u32, a: usize, b: isize) -> isize { match m { WM_PAINT => { draw(h); 0 } WM_ERASEBKGND => 1, WM_NCHITTEST => HTCLIENT as isize, WM_MOUSEACTIVATE => 3, 0x1e1 => t(|t| t.open.iter().find(|o| o.win == h).map_or(0, |o| o.menu as isize)), _ => msg::DefWindowProcW(h, m, a, b) } }

/// Opens a menu. `beside`: what it belongs to, which it may not cover: it's below that, or next to it for a menu in a menu.
unsafe fn open(menu: usize, place: u32, beside: Rect, inner: bool, first: bool) {
    let (owner, deep, flags) = t(|t| (t.owner, t.open.len(), t.flags));
    msg::send(owner, WM_INITMENUPOPUP, menu, (place & 0xffff) as isize);
    if !exists(owner) || items(menu).is_empty() { return }
    let mut o = arrange(owner, menu);
    let (sw, sh) = look::screen();
    let (cx, cy) = o.size;
    let (mut x, mut y) = if inner { (beside.r + look::scaled(2), beside.t - look::scaled(5)) } else { (beside.l, beside.b) };
    if !inner && deep == 0 { if flags & 8 != 0 { x -= cx; } else if flags & 4 != 0 { x -= cx / 2; } if flags & 0x20 != 0 { y -= cy; } else if flags & 0x10 != 0 { y -= cy / 2; } }
    // (where a window really is on the screen only the desktop knows, and it moves what would stick out; a window that fills the screen we know)
    let on = super::rect_of(super::top_of(owner));
    if on.w() >= sw { if x + cx > sw { x = if inner { beside.l - cx - look::scaled(2) } else { sw - cx }; } x = x.max(0); }
    if on.h() >= sh && y + cy > sh { y = if inner || beside.h() == 0 { (sh - cy).max(0) } else { (beside.t - cy).max(0) }; }
    let parent = if deep > 0 { t(|t| t.open[deep - 1].win) } else { owner };
    let h = super::create(Create { ex: WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, class: Named::Text("#32768".into()), text: Vec::new(), style: WS_POPUP, x, y, w: cx, h: cy, parent, menu: 0, inst: 0, with: 0 });
    if h == 0 { return }
    o.win = h;
    if let Some(p) = w(h, |w| w.top.clone()).flatten() { p.round.store(look::scaled(8), Relaxed); p.shadow.store(true, Relaxed); }
    if first { o.hot = step(menu, -1, 1); }
    t(|t| t.open.push(o));
    super::show(h, 8);
    if first { mark(deep); }
}
unsafe fn close_to(n: usize) {
    while let Some(o) = t(|t| if t.open.len() > n { t.open.pop() } else { None }) {
        super::destroy(o.win, true);
        let owner = t(|t| t.owner);
        msg::send(owner, WM_UNINITMENUPOPUP, o.menu, 0);
    }
}
/// The next item that can be marked, one way or the other, around the ends.
fn step(menu: usize, from: i32, by: i32) -> i32 { let v = items(menu); let n = v.len() as i32; (1..=n).map(|k| if from < 0 && by < 0 { n - k } else { (from + k * by).rem_euclid(n) }).find(|i| v[*i as usize].kind & LINE == 0).unwrap_or(-1) }
/// Shows, and tells the program, which item is marked now.
unsafe fn mark(deep: usize) {
    let Some((owner, menu, hot, win)) = T.lock().as_ref().and_then(|t| t.open.get(deep).map(|o| (t.owner, o.menu, o.hot, o.win))) else { return };
    paint::again(win);
    if hot < 0 { return }
    if let Some((id, state)) = look_at(menu, hot as u32, true, |i| (if i.sub != 0 { hot as u32 } else { i.id }, i.state | i.kind & 0xff00 | if i.sub != 0 { 0x10 } else { 0 })) { msg::send(owner, WM_MENUSELECT, id as usize & 0xffff | ((state | 0x80) as usize & 0xffff) << 16, menu as isize); }
}
/// Moves a long menu so that the marked item is in it.
fn see(deep: usize) {
    t(|t| {
        let Some(o) = t.open.get_mut(deep) else { return };
        let (tall, room) = (o.tall(), look::scaled(20));
        let Some(r) = o.rects.get(o.hot.max(0) as usize).filter(|_| tall > o.size.1) else { return };
        if r.t - o.scroll < room { o.scroll = (r.t - room).max(0); } else if r.b - o.scroll > o.size.1 - room { o.scroll = (r.b + room - o.size.1).min(tall - o.size.1); }
    })
}
/// Opens what's in an item.
unsafe fn into(deep: usize, first: bool) -> bool {
    let Some((menu, hot, win, r)) = T.lock().as_ref().and_then(|t| t.open.get(deep).filter(|o| o.hot >= 0).map(|o| (o.menu, o.hot, o.win, o.rects[o.hot as usize].moved(0, -o.scroll)))) else { return false };
    let Some(sub) = look_at(menu, hot as u32, true, |i| if i.state & GRAY == 0 { i.sub } else { 0 }).filter(|s| *s != 0) else { return false };
    close_to(deep + 1);
    let p = super::rect_of(win);
    open(sub, hot as u32, r.moved(p.l, p.t), true, first);
    true
}
unsafe fn drop_down(k: i32, first: bool) {
    close_to(0);
    let (h, was) = t(|t| { t.dropped = true; (t.owner, std::mem::replace(&mut t.hot, k)) });
    if was != k { draw_bar(h); }
    let (r, o) = (bar(h).get(k.max(0) as usize).copied().unwrap_or_default().moved(super::rect_of(h).l, super::rect_of(h).t), look_at(of(h), k as u32, true, |i| (i.sub, i.state & GRAY)));
    match o {
        Some((0, 0)) if first => t(|t| { t.chosen = Some((0, k as usize)); t.over = true; }),
        Some((sub, 0)) if sub != 0 => open(sub, k as u32, Rect::new(r.l, r.t, r.r, r.b + look::scaled(5)), false, first),
        _ => {}
    }
}
/// Which name of a window's bar is at a point.
fn bar_at(h: usize, p: Point) -> i32 { let o = super::rect_of(h); bar(h).iter().position(|r| r.moved(o.l, o.t).inner(-look::scaled(1), -look::scaled(4)).has(p.x, p.y)).map_or(-1, |i| i as i32) }
/// Which menu a point is in, and which item.
fn item_at(p: Point) -> Option<(usize, i32)> {
    let open = t(|t| t.open.clone());
    open.iter().enumerate().rev().find_map(|(d, o)| { let r = super::rect_of(o.win); r.has(p.x, p.y).then(|| (d, o.rects.iter().position(|q| q.has(p.x - r.l, p.y - r.t + o.scroll)).map_or(-1, |i| i as i32))) })
}
unsafe fn choose(deep: usize, k: i32) {
    if k < 0 { return }
    let menu = t(|t| t.open.get(deep).map_or(0, |o| o.menu));
    let Some((off, sub)) = look_at(menu, k as u32, true, |i| (i.state & GRAY != 0 || i.kind & LINE != 0, i.sub)) else { return };
    if off { return }
    t(|t| t.open[deep].hot = k);
    if sub != 0 { if t(|t| t.open.len()) == deep + 1 { into(deep, false); } return }
    t(|t| { t.chosen = Some((menu, k as usize)); t.over = true; });
}

const LATER: usize = 0xffff_fff3;
unsafe fn heard(m: &Msg) -> bool {
    if m.m == WM_TIMER && m.h == 0 && m.a == LATER {
        msg::KillTimer(0, LATER);
        if let Some((d, k)) = t(|t| t.later.take()) { if t(|t| t.open.get(d).is_some_and(|o| o.hot == k)) && !into(d, false) { close_to(d + 1); } }
        return true
    }
    if msg::hook_filter(2, m) { return true }
    if m.h != MENU { return false }
    let (p, owner, is_bar) = (super::unpack(m.b), t(|t| t.owner), t(|t| t.bar));
    match m.m {
        WM_MOUSEMOVE => {
            if t(|t| { t.moved |= (t.from.x - p.x).abs() > 3 || (t.from.y - p.y).abs() > 3; !t.moved }) { return true }
            if let Some((d, k)) = item_at(p) {
                if t(|t| std::mem::replace(&mut t.open[d].hot, k) != k) { t(|t| t.later = Some((d, k))); mark(d); msg::own_timer(LATER, 220); }
                // (the ones it came through stay marked)
                return true
            }
            let b = if is_bar { bar_at(owner, p) } else { -1 };
            if b >= 0 { if t(|t| t.hot) != b { if t(|t| t.dropped) { drop_down(b, false); } else { t(|t| t.hot = b); draw_bar(owner); } } return true }
            let gone = t(|t| t.open.last_mut().filter(|o| o.hot >= 0).map(|o| { o.hot = -1; o.win }));
            if let Some(win) = gone { paint::again(win); }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            t(|t| t.moved = true);
            if item_at(p).is_some() { return true }
            let b = if is_bar { bar_at(owner, p) } else { -1 };
            if b >= 0 && !t(|t| t.dropped && t.hot == b) { drop_down(b, false); } else { t(|t| t.over = true); }
        }
        WM_LBUTTONUP | WM_RBUTTONUP => { if t(|t| !t.moved) || m.m == WM_RBUTTONUP && (is_bar || t(|t| t.flags & 2 == 0)) { return true } if let Some((d, k)) = item_at(p) { choose(d, k); } }
        WM_MOUSEWHEEL => if let Some((d, _)) = item_at(input::cursor()) { let by = ((m.a as u32 >> 16) as i16 as i32) * look::scaled(64) / 120; let win = t(|t| { let o = &mut t.open[d]; o.scroll = (o.scroll - by).clamp(0, (o.tall() - o.size.1).max(0)); o.win }); paint::again(win); },
        WM_CANCELMODE => t(|t| t.over = true),
        WM_KEYDOWN | WM_SYSKEYDOWN => key(m.a as u32, &input::text_of(m.b)),
        _ => {}
    }
    true
}
unsafe fn key(k: u32, text: &str) {
    let (owner, bar_on, hot, dropped, deep) = t(|t| (t.owner, t.bar, t.hot, t.dropped, t.open.len()));
    let n = items(of(owner)).len().max(1) as i32;
    let side = |by: i32| (hot + by).rem_euclid(n);
    if deep == 0 {
        match k {
            VK_LEFT | VK_RIGHT => { let b = side(if k == VK_LEFT { -1 } else { 1 }); t(|t| t.hot = b); draw_bar(owner); }
            VK_DOWN | VK_UP | VK_RETURN => drop_down(hot, true),
            VK_ESCAPE | VK_MENU | VK_F10 => t(|t| t.over = true),
            _ => if let Some(b) = lettered(of(owner), text, -1).first() { drop_down(*b, true); } else if !text.is_empty() { t(|t| t.over = true); },
        }
        return
    }
    let d = deep - 1;
    let (menu, at) = t(|t| (t.open[d].menu, t.open[d].hot));
    let go = |to: i32| unsafe { t(|t| t.open[d].hot = to); see(d); mark(d); };
    match k {
        VK_DOWN => go(step(menu, at, 1)),
        VK_UP => go(step(menu, at, -1)),
        VK_HOME | VK_PRIOR => go(step(menu, -1, 1)),
        VK_END | VK_NEXT => go(step(menu, -1, -1)),
        VK_RIGHT => if !into(d, true) && bar_on && dropped { drop_down(side(1), true); },
        VK_LEFT => if d > 0 { close_to(d); } else if bar_on { drop_down(side(-1), true); },
        VK_ESCAPE => if d > 0 { close_to(d); } else if bar_on { close_to(0); t(|t| t.dropped = false); } else { t(|t| t.over = true); },
        VK_RETURN => if !into(d, true) { choose(d, at); },
        VK_MENU | VK_F10 => t(|t| t.over = true),
        _ => match lettered(menu, text, at).as_slice() { [] => {} [one] => { go(*one); if !into(d, true) { choose(d, *one); } } [first, ..] => go(*first) },
    }
}
/// The items a letter stands for, the next after `from` first: what has a line under it, or else what begins with it.
fn lettered(menu: usize, t: &str, from: i32) -> Vec<i32> {
    let low = |c: char| c.to_lowercase().to_string();
    let Some(c) = t.chars().next().filter(|c| !c.is_control()).map(low) else { return Vec::new() };
    let v = items(menu);
    let under: Vec<Option<String>> = v.iter().map(|i| { let (t, k) = paint::amp(halves(&i.text).0); k.and_then(|k| t.chars().nth(k)).map(low) }).collect();
    let mut out: Vec<i32> = (0..v.len()).filter(|i| under[*i].as_ref() == Some(&c)).map(|i| i as i32).collect();
    if out.is_empty() { out = (0..v.len()).filter(|i| under[*i].is_none() && v[*i].kind & LINE == 0 && v[*i].text.to_lowercase().starts_with(&c)).map(|i| i as i32).collect(); }
    let k = out.iter().position(|i| *i > from).unwrap_or(0);
    out.rotate_left(k);
    out
}

/// Runs a menu until something is picked or it's put away. Gives the item that was picked.
unsafe fn run(owner: usize, is_bar: bool, flags: u32, start: impl FnOnce()) -> Option<(usize, usize)> {
    super::tray::offer_off();
    if ON.swap(true, SeqCst) { return None }
    *T.lock() = Some(Track { owner, bar: is_bar, hot: -1, dropped: false, open: Vec::new(), flags, from: input::cursor(), moved: false, chosen: None, over: false, later: None });
    msg::send(owner, WM_ENTERMENULOOP, !is_bar as usize, 0);
    input::SetCursor(res::standard_cursor(32512));
    if is_bar { msg::send(owner, WM_INITMENU, of(owner), 0); }
    start();
    if is_bar || t(|t| !t.open.is_empty()) { msg::until(|m| heard(m), &|| T.lock().as_ref().is_none_or(|t| t.over || !exists(t.owner))); }
    let got = t(|t| t.chosen);
    msg::KillTimer(0, LATER);
    close_to(0);
    *T.lock() = None;
    ON.store(false, SeqCst);
    if is_bar { draw_bar(owner); if got.is_none() { input::show_cues(false); } }
    msg::send(owner, WM_MENUSELECT, 0xffff_0000, 0);
    msg::send(owner, WM_EXITMENULOOP, !is_bar as usize, 0);
    got
}
fn by_place(m: usize) -> bool { all(|a| a.get(&m).is_some_and(|m| m.style & 0x800_0000 != 0)) }
fn picked(owner: usize, top: usize, got: Option<(usize, usize)>) {
    let Some((m, k)) = got else { return };
    let m = if m == 0 { top } else { m };
    if by_place(top) || by_place(m) { msg::post(owner, WM_MENUCOMMAND, k, m as isize); return }
    let Some(id) = look_at(m, k as u32, true, |i| i.id) else { return };
    let system = w(owner, |w| w.props.iter().find(|p| p.0 == SYSTEM).map(|p| p.1)).flatten().is_some_and(|s| within(s, m));
    msg::post(owner, if system { WM_SYSCOMMAND } else { WM_COMMAND }, id as usize & 0xffff, 0);
}
fn within(top: usize, m: usize) -> bool { top == m || items(top).iter().any(|i| i.sub != 0 && within(i.sub, m)) }
/// Opens a menu at a place on the screen. With 0x100 in `flags` it gives the number of what was picked.
/// A line of a menu for the desktop: its own number, the one it's under, and where it is in which menu. `check`: it can have a mark, and whether a round one.
pub struct Told { pub id: i32, pub under: i32, pub menu: usize, pub place: usize, pub text: String, pub line: bool, pub off: bool, pub check: Option<bool>, pub checked: bool, pub more: bool }
pub unsafe fn told(m: usize, owner: usize, under: i32, out: &mut Vec<Told>) {
    if out.len() > 2000 { return }
    msg::send(owner, WM_INITMENUPOPUP, m, 0);
    for (place, i) in items(m).into_iter().enumerate() {
        let id = out.len() as i32 + 1;
        let checked = i.state & CHECKED != 0;
        out.push(Told { id, under, menu: m, place, text: i.text, line: i.kind & LINE != 0, off: i.state & GRAY != 0, check: (checked || i.kind & RADIO != 0).then_some(i.kind & RADIO != 0), checked, more: i.sub != 0 });
        if i.sub != 0 && under < 1000 { told(i.sub, owner, id, out); }
    }
}
pub unsafe fn track(m: usize, flags: u32, p: Point, owner: usize, not: Option<Rect>) -> u32 {
    if let Some(got) = super::tray::take(m, owner) {
        if flags & 0x100 != 0 { return got.and_then(|(m, k)| look_at(m, k as u32, true, |i| i.id)).unwrap_or(0) }
        picked(owner, m, got);
        return 1
    }
    let at = not.filter(|r| r.has(p.x, p.y)).unwrap_or(Rect::new(p.x, p.y, p.x, p.y));
    let got = run(owner, false, flags, || open(m, 0, at, false, false));
    if flags & 0x100 != 0 { return got.and_then(|(m, k)| look_at(m, k as u32, true, |i| i.id)).unwrap_or(0) }
    picked(owner, m, got);
    1
}
pub unsafe fn by_mouse(h: usize) {
    let k = bar_at(h, input::cursor());
    if k < 0 { return }
    let got = run(h, true, 0, || { t(|t| t.moved = true); let plain = look_at(of(h), k as u32, true, |i| i.sub == 0) == Some(true); drop_down(k, plain); });
    picked(h, of(h), got);
}
pub unsafe fn by_keys(h: usize, c: u32) {
    if c == 32 { return system(h) }
    let m = of(h);
    if m == 0 { return }
    let first = match char::from_u32(c).filter(|_| c != 0) { Some(c) => match lettered(m, &c.to_string(), -1).first() { Some(k) => Some(*k), None => return }, None => None };
    input::show_cues(true);
    let got = run(h, true, 0, || match first { Some(k) => drop_down(k, true), None => { t(|t| t.hot = 0); draw_bar(h); } });
    picked(h, m, got);
}

// ---- what belongs to the window itself (Move, Close): some programs put more in it
const SYSTEM: &str = "#its own menu";
fn system_of(h: usize, fresh: bool) -> usize {
    let was = w(h, |w| w.props.iter().find(|p| p.0 == SYSTEM).map(|p| p.1)).flatten();
    if fresh { if let Some(m) = was { destroy(m); w(h, |w| w.props.retain(|p| p.0 != SYSTEM)); } return 0 }
    if let Some(m) = was { return m }
    let m = simple(&[("&Restore", 0xf120, true), ("&Move", 0xf010, true), ("&Size", 0xf000, true), ("Mi&nimize", 0xf020, true), ("Ma&ximize", 0xf030, true), ("", 0, true), ("&Close\tAlt+F4", 0xf060, true)]);
    w(h, |w| w.props.push((SYSTEM.into(), m)));
    m
}
pub unsafe fn system(h: usize) {
    let m = system_of(h, false);
    let (big, thick) = w(h, |w| (w.is(WS_MAXIMIZE), w.is(WS_THICKFRAME))).unwrap_or_default();
    for (id, on) in [(0xf120, big), (0xf010, !big), (0xf000, !big && thick), (0xf030, !big && thick)] { change(m, id, false, |i| i.state = i.state & !GRAY | if on { 0 } else { GRAY }); }
    let o = super::origin(h);
    track(m, 0, Point { x: o.x, y: o.y }, h, None);
}

unsafe fn new_item(f: u32, id: usize, t: usize, wide_ones: bool) -> Item {
    let sub = f & 0x10 != 0;
    let mut i = Item { id: if sub { 0 } else { id as u32 }, sub: if sub { id } else { 0 }, state: f & (3 | CHECKED | DEFAULT), kind: f & (PICTURE | OWN | LINE | BREAK | BAR_BREAK | RIGHT), ..Item::default() };
    if f & OWN != 0 { i.data = t; } else if f & PICTURE != 0 { i.picture = t; } else if f & LINE == 0 && t > 65535 { i.text = if wide_ones { wide(t as _) } else { narrow(t as _) }; }
    i
}
/// Puts an item before another one, or last.
fn insert(h: usize, which: u32, by_place: bool, i: Item) -> i32 {
    let (m, k) = if which == u32::MAX { None } else { at(h, which, by_place) }.unwrap_or((h, usize::MAX));
    all(|a| match a.get_mut(&m) { Some(m) => { let k = k.min(m.items.len()); m.items.insert(k, i); 1 } None => 0 })
}
fn modify(h: usize, which: u32, f: u32, n: Item) -> i32 { let Some(s) = change(h, which, f & 0x400 != 0, |i| { let s = i.sub; *i = n.clone(); if s != n.sub { s } else { 0 } }) else { return 0 }; if s != 0 { destroy(s); } 1 }
/// MENUITEMINFO into an item, and out of one. (its fields: what's meant 4, kind 8, state 12, number 16, menu in it 24, marks 32 and 40, data 48, text 56 and how long 64, picture 72)
unsafe fn from_info(i: &mut Item, p: *const u8, wide_ones: bool) {
    let d = |o: usize| *(p.add(o) as *const u32);
    let q = |o: usize| *(p.add(o) as *const usize);
    let f = d(4);
    if f & 1 != 0 { i.state = d(12); }
    if f & 2 != 0 { i.id = d(16); }
    if f & 4 != 0 { i.sub = q(24); }
    if f & 8 != 0 { i.checks = (q(32), q(40)); }
    if f & 0x20 != 0 { i.data = q(48); }
    if f & 0x80 != 0 { i.picture = q(72); i.kind &= !PICTURE; }
    if f & 0x110 != 0 { i.kind = d(8); }
    if f & 0x40 != 0 || f & 0x10 != 0 && i.kind & (PICTURE | LINE | OWN) == 0 { let t = q(56); i.text = if t == 0 { String::new() } else if wide_ones { wide(t as _) } else { narrow(t as _) }; }
    if f & 0x10 != 0 && i.kind & PICTURE != 0 { i.picture = q(56); }
}
unsafe fn to_info(i: &Item, p: *mut u8, wide_ones: bool) {
    let d = |o: usize, v: u32| *(p.add(o) as *mut u32) = v;
    let q = |o: usize, v: usize| *(p.add(o) as *mut usize) = v;
    let f = *(p.add(4) as *const u32);
    if f & 1 != 0 { d(12, i.state); }
    if f & 2 != 0 { d(16, i.id); }
    if f & 4 != 0 { q(24, i.sub); }
    if f & 8 != 0 { q(32, i.checks.0); q(40, i.checks.1); }
    if f & 0x20 != 0 { q(48, i.data); }
    if f & 0x80 != 0 { q(72, i.picture); }
    if f & 0x110 != 0 { d(8, i.kind); }
    if f & 0x50 != 0 {
        let (to, room) = (*(p.add(56) as *const usize), *(p.add(64) as *const u32) as usize);
        let v = crate::win::w(&i.text);
        let n = if wide_ones { v.len() } else { i.text.len() };
        if to != 0 { if wide_ones { convert::put_most(&v, to as *mut u16, room, true); } else { convert::put_most(i.text.as_bytes(), to as *mut u8, room, true); } }
        d(64, if to == 0 { n } else { n.min(room.saturating_sub(1)) } as u32);
    }
}
/// The bar changed: the window is asked where its inside is now.
unsafe fn bar_changed(h: usize) { super::place(h, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED); }

// ---- keys that do what an item does, without opening the menu
type Short = (u8, u16, u16);
static KEYS: Lock<Vec<(usize, Vec<Short>)>> = Lock::new(Vec::new());
fn keep_keys(v: Vec<Short>) -> usize { let mut k = KEYS.lock(); let h = k.last().map_or(0x0310_0000, |x| x.0) + 4; k.push((h, v)); h }
fn load_keys(m: usize, n: &Named) -> usize { let Some(b) = res::find_res(m, &Named::Id(res::KEYS), n) else { set_error(1814); return 0 }; let s = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]); keep_keys((0..b.len() / 8).map(|i| (s(i * 8) as u8 & 0x7f, s(i * 8 + 2), s(i * 8 + 4))).collect()) }
unsafe fn by_shortcut(h: usize, keys: usize, m: &Msg) -> i32 {
    let down = matches!(m.m, WM_KEYDOWN | WM_SYSKEYDOWN);
    if !down && !matches!(m.m, WM_CHAR | WM_SYSCHAR) { return 0 }
    let held = (input::held(VK_SHIFT) as u8) << 2 | (input::held(VK_CONTROL) as u8) << 3 | (input::held(VK_MENU) as u8) << 4;
    let fits = |a: &&Short| a.1 as usize == m.a && if a.0 & 1 != 0 { down && a.0 & 0x1c == held } else { !down && (a.0 & 0x10 != 0) == (m.m == WM_SYSCHAR) };
    let Some(id) = KEYS.lock().iter().find(|k| k.0 == keys).and_then(|k| k.1.iter().find(fits).map(|a| a.2)) else { return 0 };
    let own = w(h, |w| w.props.iter().find(|p| p.0 == SYSTEM).map(|p| p.1)).flatten().unwrap_or(0);
    for (menu, what) in [(own, WM_SYSCOMMAND), (of(h), WM_COMMAND)] {
        let Some((sub, k)) = at(menu, id as u32, false) else { continue };
        // (the program gets to say first whether it can be done now)
        msg::send(h, WM_INITMENU, menu, 0);
        if sub != menu { let place = items(menu).iter().position(|i| within(i.sub, sub)).unwrap_or(0); msg::send(h, WM_INITMENUPOPUP, sub, place as isize); }
        if !look_at(sub, k as u32, true, |i| i.state & GRAY != 0).unwrap_or(false) { msg::send(h, what, id as usize | if what == WM_COMMAND { 1 << 16 } else { 0 }, 0); }
        return 1
    }
    msg::send(h, WM_COMMAND, id as usize | 1 << 16, 0);
    1
}

win! {
    fn CreateMenu() -> usize { give(Menu::default()) }
    fn CreatePopupMenu() -> usize { give(Menu::default()) }
    fn DestroyMenu(h: usize) -> i32 { destroy(h) as i32 }
    fn IsMenu(h: usize) -> i32 { all(|a| a.contains_key(&h)) as i32 }
    fn LoadMenuW(m: usize, n: *const u16) -> usize { load(m, &Named::w(n)) }
    fn LoadMenuA(m: usize, n: *const u8) -> usize { load(m, &Named::a(n)) }
    fn GetMenu(h: usize) -> usize { of(h) }
    fn SetMenu(h: usize, m: usize) -> i32 {
        let Some((had, hidden, r)) = w(h, |w| if w.child() { None } else { Some((std::mem::replace(&mut w.id, m), !w.is(WS_VISIBLE), w.rect)) }).flatten() else { return 0 };
        bar_changed(h);
        // (ours is higher than Windows': a window that got one before it's seen grows by that, or its last row would be cut off)
        if had == 0 && m != 0 && hidden { super::place(h, 0, 0, 0, r.w(), r.h() + look::menu_bar() - look::scaled(20), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
        1
    }
    fn DrawMenuBar(h: usize) -> i32 { bar_changed(h); 1 }
    fn GetSystemMenu(h: usize, back: i32) -> usize { if !exists(h) { return 0 } system_of(h, back != 0) }
    fn GetSubMenu(h: usize, k: i32) -> usize { look_at(h, k as u32, true, |i| i.sub).unwrap_or(0) }
    fn GetMenuItemCount(h: usize) -> i32 { all(|a| a.get(&h).map_or(-1, |m| m.items.len() as i32)) }
    fn GetMenuItemID(h: usize, k: i32) -> u32 { look_at(h, k as u32, true, |i| if i.sub != 0 { u32::MAX } else { i.id }).unwrap_or(u32::MAX) }
    fn GetMenuState(h: usize, which: u32, f: u32) -> u32 { match look_at(h, which, f & 0x400 != 0, |i| (i.state | i.kind, i.sub)) { None => u32::MAX, Some((s, 0)) => s, Some((s, m)) => s & 0xff | 0x10 | (items(m).len() as u32) << 8 } }
    fn AppendMenuW(h: usize, f: u32, id: usize, t: usize) -> i32 { insert(h, u32::MAX, true, new_item(f, id, t, true)) }
    fn AppendMenuA(h: usize, f: u32, id: usize, t: usize) -> i32 { insert(h, u32::MAX, true, new_item(f, id, t, false)) }
    fn InsertMenuW(h: usize, which: u32, f: u32, id: usize, t: usize) -> i32 { insert(h, which, f & 0x400 != 0, new_item(f, id, t, true)) }
    fn InsertMenuA(h: usize, which: u32, f: u32, id: usize, t: usize) -> i32 { insert(h, which, f & 0x400 != 0, new_item(f, id, t, false)) }
    fn ModifyMenuW(h: usize, which: u32, f: u32, id: usize, t: usize) -> i32 { modify(h, which, f, new_item(f, id, t, true)) }
    fn ModifyMenuA(h: usize, which: u32, f: u32, id: usize, t: usize) -> i32 { modify(h, which, f, new_item(f, id, t, false)) }
    fn RemoveMenu(h: usize, which: u32, f: u32) -> i32 { let Some((m, k)) = at(h, which, f & 0x400 != 0) else { return 0 }; all(|a| if let Some(m) = a.get_mut(&m) { m.items.remove(k); }); 1 }
    fn DeleteMenu(h: usize, which: u32, f: u32) -> i32 { let Some((m, k)) = at(h, which, f & 0x400 != 0) else { return 0 }; let s = all(|a| a.get_mut(&m).map_or(0, |m| m.items.remove(k).sub)); if s != 0 { destroy(s); } 1 }
    fn CheckMenuItem(h: usize, which: u32, f: u32) -> u32 { change(h, which, f & 0x400 != 0, |i| { let was = i.state & CHECKED; i.state = i.state & !CHECKED | f & CHECKED; was }).unwrap_or(u32::MAX) }
    fn CheckMenuRadioItem(h: usize, a: u32, b: u32, on: u32, f: u32) -> i32 { for k in a..=b { change(h, k, f & 0x400 != 0, |i| if k == on { i.state |= CHECKED; i.kind |= RADIO; } else { i.state &= !CHECKED; i.kind &= !RADIO; }); } 1 }
    fn EnableMenuItem(h: usize, which: u32, f: u32) -> i32 { change(h, which, f & 0x400 != 0, |i| { let was = i.state & GRAY; i.state = i.state & !GRAY | f & GRAY; was as i32 }).unwrap_or(-1) }
    fn SetMenuDefaultItem(h: usize, which: u32, by: u32) -> i32 { all(|a| if let Some(m) = a.get_mut(&h) { for i in &mut m.items { i.state &= !DEFAULT; } }); if which == u32::MAX { return 1 } change(h, which, by != 0, |i| i.state |= DEFAULT).is_some() as i32 }
    fn GetMenuDefaultItem(h: usize, by: u32, f: u32) -> u32 { items(h).iter().enumerate().find(|i| i.1.state & DEFAULT != 0).map_or(u32::MAX, |i| if by != 0 { i.0 as u32 } else { i.1.id }) }
    fn SetMenuItemBitmaps(h: usize, which: u32, f: u32, off: usize, on: usize) -> i32 { change(h, which, f & 0x400 != 0, |i| i.checks = (on, off)).is_some() as i32 }
    fn GetMenuCheckMarkDimensions() -> i32 { let z = look::scaled(16); z << 16 | z }
    fn GetMenuStringW(h: usize, which: u32, to: *mut u16, n: i32, f: u32) -> i32 { let Some(t) = look_at(h, which, f & 0x400 != 0, |i| i.text.clone()) else { return 0 }; let v = crate::win::w(&t); if to.is_null() || n == 0 { return v.len() as i32 } convert::put_most(&v, to, n as usize, true) as i32 }
    fn GetMenuStringA(h: usize, which: u32, to: *mut u8, n: i32, f: u32) -> i32 { let Some(t) = look_at(h, which, f & 0x400 != 0, |i| i.text.clone()) else { return 0 }; if to.is_null() || n == 0 { return t.len() as i32 } convert::put_most(t.as_bytes(), to, n as usize, true) as i32 }
    fn InsertMenuItemW(h: usize, which: u32, by_place: i32, p: *const u8) -> i32 { let mut i = Item::default(); from_info(&mut i, p, true); insert(h, which, by_place != 0, i) }
    fn InsertMenuItemA(h: usize, which: u32, by_place: i32, p: *const u8) -> i32 { let mut i = Item::default(); from_info(&mut i, p, false); insert(h, which, by_place != 0, i) }
    fn SetMenuItemInfoW(h: usize, which: u32, by_place: i32, p: *const u8) -> i32 { change(h, which, by_place != 0, |i| from_info(i, p, true)).is_some() as i32 }
    fn SetMenuItemInfoA(h: usize, which: u32, by_place: i32, p: *const u8) -> i32 { change(h, which, by_place != 0, |i| from_info(i, p, false)).is_some() as i32 }
    fn GetMenuItemInfoW(h: usize, which: u32, by_place: i32, p: *mut u8) -> i32 { look_at(h, which, by_place != 0, |i| to_info(i, p, true)).is_some() as i32 }
    fn GetMenuItemInfoA(h: usize, which: u32, by_place: i32, p: *mut u8) -> i32 { look_at(h, which, by_place != 0, |i| to_info(i, p, false)).is_some() as i32 }
    fn SetMenuInfo(h: usize, p: *const u8) -> i32 { let f = *(p.add(4) as *const u32); all(|a| { let Some(m) = a.get_mut(&h) else { return 0 }; if f & 0x10 != 0 { m.style = *(p.add(8) as *const u32); } if f & 2 != 0 { m.back = *(p.add(16) as *const usize); } if f & 4 != 0 { m.help = *(p.add(24) as *const u32); } if f & 8 != 0 { m.data = *(p.add(32) as *const usize); } 1 }) }
    fn GetMenuInfo(h: usize, p: *mut u8) -> i32 { let f = *(p.add(4) as *const u32); all(|a| { let Some(m) = a.get(&h) else { return 0 }; if f & 0x10 != 0 { *(p.add(8) as *mut u32) = m.style; } if f & 2 != 0 { *(p.add(16) as *mut usize) = m.back; } if f & 4 != 0 { *(p.add(24) as *mut u32) = m.help; } if f & 8 != 0 { *(p.add(32) as *mut usize) = m.data; } 1 }) }
    fn GetMenuItemRect(h: usize, m: usize, k: u32, r: *mut Rect) -> i32 {
        let q = T.lock().as_ref().and_then(|t| t.open.iter().find(|x| x.menu == m).map(|x| (x.win, x.rects.get(k as usize).copied())));
        let (o, q) = match q { Some((win, q)) => (super::rect_of(win), q), None => (super::rect_of(h), bar(h).get(k as usize).copied()) };
        let Some(q) = q else { return 0 };
        *r = q.moved(o.l, o.t);
        1
    }
    fn MenuItemFromPoint(h: usize, m: usize, p: u64) -> i32 { let p = Point { x: p as i32, y: (p >> 32) as i32 }; if of(h) == m { bar_at(h, p) } else { item_at(p).map_or(-1, |i| i.1) } }
    fn TrackPopupMenu(m: usize, f: u32, x: i32, y: i32, z: i32, h: usize, r: usize) -> i32 { if !exists(h) { set_error(1400); return 0 } track(m, f, Point { x, y }, h, None) as i32 }
    fn TrackPopupMenuEx(m: usize, f: u32, x: i32, y: i32, h: usize, p: *const u8) -> i32 { if !exists(h) { set_error(1400); return 0 } track(m, f, Point { x, y }, h, if p.is_null() { None } else { Some(*(p.add(4) as *const Rect)) }) as i32 }
    fn EndMenu() -> i32 { if !on() { return 0 } t(|t| t.over = true); msg::made(MENU, WM_NULL, 0, 0); 1 }

    fn LoadAcceleratorsW(m: usize, n: *const u16) -> usize { load_keys(m, &Named::w(n)) }
    fn LoadAcceleratorsA(m: usize, n: *const u8) -> usize { load_keys(m, &Named::a(n)) }
    fn CreateAcceleratorTableW(p: *const u16, n: i32) -> usize { keep_keys((0..n.max(0) as usize).map(|i| { let p = p.add(i * 3); (*p as u8 & 0x7f, *p.add(1), *p.add(2)) }).collect()) }
    fn CreateAcceleratorTableA(p: *const u16, n: i32) -> usize { CreateAcceleratorTableW(p, n) }
    fn CopyAcceleratorTableW(h: usize, to: *mut u16, n: i32) -> i32 { let k = KEYS.lock(); let Some(k) = k.iter().find(|k| k.0 == h) else { return 0 }; if to.is_null() { return k.1.len() as i32 } let n = k.1.len().min(n.max(0) as usize); for (i, a) in k.1.iter().take(n).enumerate() { let p = to.add(i * 3); *p = a.0 as u16; *p.add(1) = a.1; *p.add(2) = a.2; } n as i32 }
    fn CopyAcceleratorTableA(h: usize, to: *mut u16, n: i32) -> i32 { CopyAcceleratorTableW(h, to, n) }
    fn DestroyAcceleratorTable(h: usize) -> i32 { let mut k = KEYS.lock(); let n = k.len(); k.retain(|x| x.0 != h); (k.len() != n) as i32 }
    fn TranslateAcceleratorW(h: usize, k: usize, m: *const Msg) -> i32 { by_shortcut(h, k, &*m) }
    fn TranslateAcceleratorA(h: usize, k: usize, m: *const Msg) -> i32 { by_shortcut(h, k, &*m) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_are_read_and_letters_found() {
        // File: Save Ctrl+S, a line, Exit (gray)
        let mut b: Vec<u8> = vec![0, 0, 0, 0];
        let mut add = |v: &[u16], t: &str| { for x in v.iter().copied().chain(t.encode_utf16()).chain([0]) { b.extend(x.to_le_bytes()); } };
        add(&[0x90], "&File");
        add(&[0, 7], "&Save\tCtrl+S");
        add(&[0, 0], "");
        add(&[0x81, 9], "E&xit");
        let m = read(&b);
        let f = items(m)[0].sub;
        assert_eq!((items(m).len(), items(f).len()), (1, 3));
        assert_eq!((at(m, 9, false), at(m, 8, false)), (Some((f, 2)), None));
        assert_eq!((lettered(f, "x", -1), lettered(f, "S", -1), lettered(f, "q", -1)), (vec![2], vec![0], vec![]));
        assert_eq!((step(f, 0, 1), step(f, 2, 1), step(f, -1, -1)), (2, 0, 2));
        assert_eq!(halves("&Save\tCtrl+S"), ("&Save", "Ctrl S".into()));
        assert_eq!(halves("In\tCtrl++").1, "Ctrl +");
        assert!(destroy(m) && items(f).is_empty());
    }
}
