//! Lists: as a box of its own, and the one that drops down from a field.

use super::{button::{painted, Draw}, combo, convert, input, look, msg, n::*, paint, scroll, us, w, Bar, Kept};
use crate::{gdi::{self, draw::swap, region::Rect}, win::*};

#[derive(Clone, Default)]
struct Item { text: String, data: usize, on: bool, /// when each has its own
    high: i32 }
impl List {
    fn high(&self, i: i32) -> i32 { self.all.get(i as usize).map_or(self.row, |x| if x.high > 0 { x.high } else { self.row }).max(1) }
    /// How far below the top one a row begins.
    fn down(&self, i: i32) -> i32 { if i >= self.top { (self.top..i).map(|k| self.high(k)).sum() } else { -(i..self.top).map(|k| self.high(k)).sum::<i32>() } }
    /// How many of the rows up to the n-th fit in a height.
    fn up_to(&self, n: i32, room: i32) -> i32 { let (mut k, mut y) = (0, 0); while k < n { y += self.high(n - 1 - k); if y > room { break } k += 1; } k.max(1) }
}
#[derive(Default)]
struct List { all: Vec<Item>, cur: i32, anchor: i32, top: i32, font: usize, row: i32, tab: i32, field: usize, drag: bool, typed: String, when: u32 }
static ALL: Kept<List> = Kept::new();
const SORT: u32 = 2; const MANY: u32 = 8; const MORE: u32 = 0x800; const OWN: u32 = 0x30; const TEXTS: u32 = 0x40; const COLUMNS: u32 = 0x200; const NONE: u32 = 0x4000;
const EACH: u32 = 0x20; // (LBS_OWNERDRAWVARIABLE: its owner says of each row how high it is)

/// MEASUREITEMSTRUCT.
#[repr(C)]
pub struct Measure { pub kind: u32, pub id: u32, pub item: u32, pub w: u32, pub h: u32, pub data: usize }

fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
pub fn set_field(h: usize, field: usize) { ALL.with(h, |l| l.field = field); }
pub fn row(h: usize) -> i32 { ALL.with(h, |l| l.row).unwrap_or(16) }
pub fn count(h: usize) -> i32 { ALL.with(h, |l| l.all.len() as i32).unwrap_or(0) }
fn texts(s: u32) -> bool { s & OWN == 0 || s & TEXTS != 0 }
fn fit(h: usize) -> i32 { let r = super::size_of(h, false).h(); if style(h) & EACH != 0 { ALL.with(h, |l| l.up_to(l.all.len() as i32, r)).unwrap_or(1) } else { (r / row(h).max(1)).max(1) } }

unsafe fn notify(h: usize, code: u32) {
    let f = ALL.with(h, |l| l.field).unwrap_or(0);
    if f != 0 { combo::from_list(f, code); } else if style(h) & 1 != 0 || code > 3 { super::button::notify(h, code); }
}
/// Its rows are as high as its letters, or what its owner says.
unsafe fn measure(h: usize) {
    let (s, id, p) = (style(h), w(h, |w| w.id).unwrap_or(0), w(h, |w| w.parent).unwrap_or(0));
    let (f, field) = ALL.with(h, |l| (l.font, l.field)).unwrap_or_default();
    let f = if f == 0 { look::ui_font() } else { gdi::font(f) };
    let mut row = f.height() + look::scaled(if field != 0 { 12 } else { 4 });
    if s & OWN != 0 && s & EACH == 0 && field == 0 { let mut m = Measure { kind: 2, id: id as u32, item: 0, w: super::size_of(h, false).w() as u32, h: row as u32, data: 0 }; msg::send(p, WM_MEASUREITEM, id, &mut m as *mut Measure as isize); row = (m.h as i32).max(1); }
    ALL.with(h, |l| l.row = row);
}
unsafe fn settle(h: usize) {
    let (s, n, fit) = (style(h), count(h), fit(h));
    let top = ALL.with(h, |l| { l.top = l.top.clamp(0, (n - fit).max(0)); l.top }).unwrap_or(0);
    // (one that asked for no bar at all has none)
    if s & WS_VSCROLL != 0 || w(h, |w| w.extra[0] == 1).unwrap_or(false) { w(h, |w| w.extra[0] = 1); scroll::set(h, 1, 7 | if s & 0x1000 != 0 { 8 } else { 0 }, Bar { min: 0, max: (n - 1).max(0), page: fit, pos: top, ..Bar::default() }, true); }
    paint::again(h);
}
unsafe fn into_view(h: usize, i: i32) { let r = super::size_of(h, false).h(); ALL.with(h, |l| if i < l.top { l.top = i.max(0) } else { l.top = l.top.max(i + 1 - l.up_to(i + 1, r)) }); settle(h); }

unsafe fn draw(h: usize) {
    let Some((font, field, top)) = ALL.with(h, |l| (l.font, l.field, l.top)) else { return };
    let (s, id, p, focus, l) = (style(h), w(h, |w| w.id).unwrap_or(0), w(h, |w| w.parent).unwrap_or(0), us(|u| u.focus) == h, look::look());
    let off = s & WS_DISABLED != 0;
    let draw = |d: usize, sf: &gdi::draw::Surf, r: Rect, ink: u32| {
        let many = s & (MANY | MORE) != 0;
        let n = count(h);
        let mut y = r.t;
        for i in top..n {
            let row = ALL.with(h, |l| l.high(i)).unwrap_or(1);
            let b = Rect::new(r.l, y, r.r, y + row);
            y += row;
            if b.t >= r.b { break }
            let Some((t, data, on)) = ALL.with(h, |x| { let it = &x.all[i as usize]; (it.text.clone(), it.data, if many { it.on } else { x.cur == i }) }) else { break };
            if s & OWN != 0 {
                let (to, kind, id) = if field != 0 { let (p, id) = w(field, |w| (w.parent, w.id)).unwrap_or_default(); (p, 3, id) } else { (p, 2, id) };
                let c = ALL.with(h, |x| x.cur).unwrap_or(-1);
                gdi::SetTextColor(d, look::sys(if on { 14 } else { 8 }));
                gdi::SetBkColor(d, look::sys(if on { 13 } else { 40 }));
                let di = Draw { kind, id: id as u32, item: i as u32, action: 1, state: on as u32 | (off as u32) << 2 | ((focus && c == i) as u32) << 4, h: if field != 0 { field } else { h }, dc: d, r: b, data };
                msg::send(to, WM_DRAWITEM, id, &di as *const Draw as isize);
                continue
            }
            if on && !off { sf.round(b.inner(look::scaled(2), look::scaled(1).min(row / 12)), look::fine(5.0), Some(if field != 0 { l.hot } else { l.select }), None); }
            if many && focus && input::cues() && ALL.with(h, |x| x.cur) == Some(i) { sf.round(b.inner(look::scaled(2), 0), look::fine(5.0), None, Some((l.dim, 1.0))); }
            gdi::SetBkMode(d, 1);
            gdi::SetTextColor(d, swap(if off { l.dim } else if on && field == 0 { l.on_select } else { ink }));
            let pad = look::scaled(if field != 0 { 10 } else { 6 });
            let f = gdi::font(gdi::dc(d).map_or(0, |d| d.font));
            let mut x = b.l + pad;
            let tab = ALL.with(h, |x| x.tab).filter(|t| *t > 0).unwrap_or(f.average * 8);
            for (k, part) in t.split('\t').enumerate() { if k > 0 { x = b.l + pad + ((x - b.l - pad) / tab + 1) * tab; } let u = crate::win::w(part); gdi::write(sf, &f, x, &Rect::new(b.l, b.t, b.r - look::scaled(2), b.b), &u, gdi::dc(d).map_or(0, |d| swap(d.ink))); x += f.width(&u); }
        }
    };
    if field != 0 {
        let mut ps = paint::Ps::default();
        let d = paint::BeginPaint(h, &mut ps);
        let was = gdi::select(d, if font != 0 { font } else { gdi::GUI_FONT });
        let r = super::size_of(h, false);
        if let Some(sf) = paint::aim(h, false) { sf.solid(r, l.popup); draw(d, &sf, r.inner(look::scaled(3), look::scaled(4)), l.text); sf.round(r, look::fine(8.0), None, Some((l.line, look::fine(1.0).max(1.0)))); }
        gdi::select(d, was);
        paint::EndPaint(h, &ps);
    } else { painted(h, font, WM_CTLCOLORLISTBOX, true, draw); }
}

/// Which row a point is on, the nearest when it's outside.
fn at(h: usize, b: isize) -> (i32, bool) {
    let (p, r) = (super::unpack(b), super::size_of(h, false));
    let (n, field) = ALL.with(h, |l| (l.all.len() as i32, l.field)).unwrap_or((0, 0));
    let y = p.y - if field != 0 { look::scaled(4) } else { 0 };
    let i = ALL.with(h, |l| { if y < 0 { return l.top + y.div_euclid(l.row.max(1)) } let (mut i, mut at) = (l.top, l.high(l.top)); while at <= y { i += 1; at += l.high(i); } i }).unwrap_or(0);
    (i.clamp(0, (n - 1).max(0)), r.has(p.x, p.y) && i >= 0 && i < n)
}
fn clear(l: &mut List) { for i in &mut l.all { i.on = false; } }
fn span(l: &mut List, a: i32, b: i32) { for (i, x) in l.all.iter_mut().enumerate() { x.on = (i as i32) >= a.min(b) && (i as i32) <= a.max(b); } }
/// Somebody picked a row, with the mouse or the keys.
unsafe fn pick(h: usize, i: i32, shift: bool, ctrl: bool, by_key: bool) {
    let s = style(h);
    if s & NONE != 0 { return }
    let changed = ALL.with(h, |l| {
        if i < 0 || i >= l.all.len() as i32 { return false }
        let was = (l.cur, l.all.iter().map(|x| x.on).collect::<Vec<_>>());
        if s & MORE != 0 { if shift { let a = l.anchor.max(0); span(l, a, i); } else if ctrl { if !by_key { l.all[i as usize].on ^= true; } l.anchor = i; } else { clear(l); l.all[i as usize].on = true; l.anchor = i; } }
        else if s & MANY != 0 { if !by_key { l.all[i as usize].on ^= true; } }
        l.cur = i;
        if s & (MANY | MORE) != 0 { was.1 != l.all.iter().map(|x| x.on).collect::<Vec<_>>() } else { was.0 != i }
    }).unwrap_or(false);
    into_view(h, i);
    if changed || ALL.with(h, |l| l.field) == Some(0) && !by_key { notify(h, 1); }
}
fn look_for(h: usize, from: i32, t: &str, whole: bool) -> i32 {
    let t = t.to_lowercase();
    ALL.with(h, |l| { let n = l.all.len() as i32; (1..=n).map(|k| (from.max(-1) + k).rem_euclid(n)).find(|i| { let x = l.all[*i as usize].text.to_lowercase(); if whole { x == t } else { x.starts_with(&t) } }).unwrap_or(-1) }).unwrap_or(-1)
}
unsafe fn add(h: usize, at: i32, b: isize, sort: bool) -> isize {
    let s = style(h);
    let (text, data) = if texts(s) { (wide(b as _), 0) } else { (String::new(), b as usize) };
    let r = ALL.with(h, |l| {
        let i = if sort && texts(s) { let k = text.to_lowercase(); l.all.iter().position(|x| x.text.to_lowercase() > k).unwrap_or(l.all.len()) } else if at < 0 { l.all.len() } else { at as usize };
        if i > l.all.len() { return -1 }
        l.all.insert(i, Item { text, data, on: false, high: 0 });
        if l.cur >= i as i32 { l.cur += 1; }
        i as isize
    }).unwrap_or(-1);
    // (only now: its owner may look at the row)
    if r >= 0 && s & EACH != 0 {
        let (id, p) = w(h, |w| (w.id, w.parent)).unwrap_or_default();
        let (data, row) = ALL.with(h, |l| (l.all[r as usize].data, l.row)).unwrap_or_default();
        let mut m = Measure { kind: 2, id: id as u32, item: r as u32, w: super::size_of(h, false).w() as u32, h: row as u32, data };
        msg::send(p, WM_MEASUREITEM, id, &mut m as *mut Measure as isize);
        ALL.with(h, |l| if let Some(x) = l.all.get_mut(r as usize) { x.high = (m.h as i32).max(1); });
    }
    settle(h);
    r
}

pub unsafe extern "win64" fn list(h: usize, m: u32, a: usize, b: isize) -> isize {
    let s = style(h);
    // (rows are never wider than the list here yet: a bar for that would be there for nothing)
    if m == WM_NCCREATE { w(h, |w| w.style &= !WS_HSCROLL); ALL.put(h, List { cur: -1, anchor: -1, row: 16, ..List::default() }); if s & WS_VSCROLL != 0 { w(h, |w| { w.extra[0] = 1; if s & 0x1000 == 0 { w.style &= !WS_VSCROLL; } }); } return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let n = count(h);
    let good = |i: i32| i >= 0 && i < n;
    match m {
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_CREATE => {
            measure(h);
            // (only whole rows are seen, unless it's asked otherwise)
            let c = &*(b as *const super::Cs);
            if c.style & (0x100 | COLUMNS | EACH) == 0 && c.style & WS_CHILD != 0 { whole_rows(h); }
            settle(h);
            0
        }
        WM_SIZE => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => { ALL.with(h, |l| l.font = a); measure(h); if s & (0x100 | COLUMNS | EACH) == 0 && s & WS_CHILD != 0 { whole_rows(h); } settle(h); 0 }
        WM_GETFONT => ALL.with(h, |l| l.font as isize).unwrap_or(0),
        WM_ENABLE => { paint::again(h); 0 }
        WM_SETREDRAW => { let r = msg::DefWindowProcW(h, m, a, b); if a != 0 { settle(h); } r }
        WM_GETDLGCODE => (DLGC_WANTARROWS | DLGC_WANTCHARS) as isize,
        WM_SETFOCUS => { paint::again(h); notify(h, 4); 0 }
        WM_KILLFOCUS => { paint::again(h); notify(h, 5); 0 }
        WM_LBUTTONDOWN => {
            let (i, inside) = at(h, b);
            let field = ALL.with(h, |l| l.field).unwrap_or(0);
            if field != 0 { if !super::size_of(h, false).has(super::unpack(b).x, super::unpack(b).y) { combo::close(field, false); } return 0 }
            input::focus(h);
            if !inside || n == 0 { return 0 }
            input::SetCapture(h);
            ALL.with(h, |l| l.drag = true);
            pick(h, i, a & 4 != 0, a & 8 != 0, false);
            0
        }
        WM_MOUSEMOVE => {
            let (i, inside) = at(h, b);
            let (field, drag) = ALL.with(h, |l| (l.field, l.drag)).unwrap_or_default();
            if field != 0 { if inside && ALL.with(h, |l| std::mem::replace(&mut l.cur, i) != i) == Some(true) { paint::again(h); } return 0 }
            if drag && ALL.with(h, |l| l.cur) != Some(i) && s & MANY == 0 { pick(h, i, s & MORE != 0, false, false); }
            0
        }
        WM_LBUTTONUP => {
            let (i, inside) = at(h, b);
            let (field, drag) = ALL.with(h, |l| (l.field, std::mem::take(&mut l.drag))).unwrap_or_default();
            if field != 0 { if inside { ALL.with(h, |l| l.cur = i); combo::close(field, true); } return 0 }
            if drag { input::ReleaseCapture(); }
            0
        }
        WM_CAPTURECHANGED => { ALL.with(h, |l| l.drag = false); let f = ALL.with(h, |l| l.field).unwrap_or(0); if f != 0 && b as usize != h { combo::lost(f); } 0 }
        WM_LBUTTONDBLCLK => { let f = ALL.with(h, |l| l.field).unwrap_or(0); if f == 0 { list(h, WM_LBUTTONDOWN, a, b); notify(h, 2); } 0 }
        WM_MOUSEWHEEL => { let by = -((a as u32 >> 16) as i16 as i32) * 3 / 120; ALL.with(h, |l| l.top += by); settle(h); 0 }
        WM_VSCROLL => { let f = fit(h); let t = w(h, |w| w.bars[1].track).unwrap_or(0); ALL.with(h, |l| match a & 0xffff { 0 => l.top -= 1, 1 => l.top += 1, 2 => l.top -= f, 3 => l.top += f, 4 | 5 => l.top = t, 6 => l.top = 0, 7 => l.top = n, _ => {} }); settle(h); 0 }
        WM_KEYDOWN => {
            let k = a as u32;
            if s & 0x400 != 0 { let c = ALL.with(h, |l| l.cur).unwrap_or(0); let r = msg::send(w(h, |w| w.parent).unwrap_or(0), WM_VKEYTOITEM, a & 0xffff | (c as usize & 0xffff) << 16, h as isize); if r == -2 { return 0 } if r >= 0 { pick(h, r as i32, false, false, true); return 0 } }
            let (c, f) = (ALL.with(h, |l| l.cur).unwrap_or(-1), fit(h));
            let to = match k { VK_UP | VK_LEFT => (c - 1).max(0), VK_DOWN | VK_RIGHT => (c + 1).min(n - 1), VK_PRIOR => (c - f).max(0), VK_NEXT => (c + f).min(n - 1), VK_HOME => 0, VK_END => n - 1, VK_SPACE => { if s & (MANY | MORE) != 0 { pick(h, c, false, true, false); } return 0 } _ => return 0 };
            if n > 0 { pick(h, to, input::held(VK_SHIFT), input::held(VK_CONTROL), true); }
            0
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(a as u32).filter(|c| !c.is_control()) {
                // (letters typed soon after each other are one name)
                let t = msg::now();
                let (name, from) = ALL.with(h, |l| { if t.wrapping_sub(l.when) > 900 { l.typed.clear(); } l.when = t; l.typed.push(c); (l.typed.clone(), if l.typed.chars().count() == 1 { l.cur } else { l.cur - 1 }) }).unwrap_or_default();
                let i = look_for(h, from, &name, false);
                if i >= 0 { pick(h, i, false, false, true); }
            }
            0
        }
        0x180 => add(h, -1, b, s & SORT != 0),
        0x181 => add(h, a as i32, b, false),
        0x182 => { if !good(a as i32) { return -1 } ALL.with(h, |l| { l.all.remove(a); if l.cur == a as i32 { l.cur = -1; } else if l.cur > a as i32 { l.cur -= 1; } }); settle(h); n as isize - 1 }
        0x184 => { ALL.with(h, |l| { l.all.clear(); l.cur = -1; l.anchor = -1; l.top = 0; }); settle(h); 0 }
        0x185 => { if b == -1 { ALL.with(h, |l| for x in &mut l.all { x.on = a != 0; }); } else if good(b as i32) { ALL.with(h, |l| { l.all[b as usize].on = a != 0; l.cur = b as i32; l.anchor = b as i32; }); into_view(h, b as i32); } else { return -1 } paint::again(h); 0 }
        0x186 => { let i = a as i32; if i == -1 { ALL.with(h, |l| l.cur = -1); paint::again(h); return -1 } if !good(i) { return -1 } ALL.with(h, |l| l.cur = i); into_view(h, i); a as isize }
        0x187 => if good(a as i32) { ALL.with(h, |l| if s & (MANY | MORE) != 0 { l.all[a].on } else { l.cur == a as i32 } as isize).unwrap_or(0) } else { -1 },
        0x188 => ALL.with(h, |l| l.cur as isize).unwrap_or(-1),
        0x189 => { if !good(a as i32) { return -1 } let (t, d) = ALL.with(h, |l| (l.all[a].text.clone(), l.all[a].data)).unwrap_or_default(); if !texts(s) { *(b as *mut usize) = d; return 8 } let t = crate::win::w(&t); convert::put_most(&t, b as *mut u16, usize::MAX, true) }
        0x18a => if good(a as i32) { ALL.with(h, |l| l.all[a].text.encode_utf16().count() as isize).unwrap_or(0) } else { -1 },
        0x18b => n as isize,
        0x18c | 0x18f | 0x1a2 => { let i = if texts(s) { look_for(h, a as i32, &wide(b as _), m == 0x1a2) } else { ALL.with(h, |l| l.all.iter().position(|x| x.data == b as usize).map_or(-1, |i| i as i32)).unwrap_or(-1) }; if m == 0x18c && i >= 0 { ALL.with(h, |l| l.cur = i); into_view(h, i); } i as isize }
        0x18e => ALL.with(h, |l| l.top as isize).unwrap_or(0),
        0x190 => if s & (MANY | MORE) != 0 { ALL.with(h, |l| l.all.iter().filter(|x| x.on).count() as isize).unwrap_or(0) } else { -1 },
        0x191 => { if s & (MANY | MORE) == 0 { return -1 } let v: Vec<i32> = ALL.with(h, |l| l.all.iter().enumerate().filter(|x| x.1.on).map(|x| x.0 as i32).take(a).collect()).unwrap_or_default(); std::ptr::copy_nonoverlapping(v.as_ptr(), b as *mut i32, v.len()); v.len() as isize }
        0x192 => { let t = if a > 0 && b != 0 { *(b as *const i32) } else { 0 }; let f = gdi::font(ALL.with(h, |l| l.font).unwrap_or(0)); ALL.with(h, |l| l.tab = t * f.average / 4); paint::again(h); 1 }
        0x193 => 0,
        0x194 | 0x195 | 0x1a5 | 0x1a8 => 0,
        0x197 => { ALL.with(h, |l| l.top = a as i32); settle(h); 0 }
        0x198 => { let (y, row) = ALL.with(h, |l| (l.down(a as i32), l.high(a as i32))).unwrap_or_default(); let r = super::size_of(h, false); *(b as *mut Rect) = Rect::new(0, y, r.r, y + row); good(a as i32) as isize }
        0x199 => if good(a as i32) { ALL.with(h, |l| l.all[a].data as isize).unwrap_or(0) } else { -1 },
        0x19a => if good(a as i32) { ALL.with(h, |l| l.all[a].data = b as usize); 0 } else { -1 },
        0x19b | 0x183 => { let (x, y) = if m == 0x19b { ((b & 0xffff) as i32, (b >> 16 & 0xffff) as i32) } else { (a as i32, b as i32) }; let on = if m == 0x19b { a != 0 } else { a as i32 <= b as i32 }; ALL.with(h, |l| for (i, q) in l.all.iter_mut().enumerate() { if i as i32 >= x.min(y) && i as i32 <= x.max(y) { q.on = on; } }); paint::again(h); 0 }
        0x19c => { ALL.with(h, |l| l.anchor = a as i32); 0 }
        0x19d => ALL.with(h, |l| l.anchor as isize).unwrap_or(-1),
        0x19e => { if s & (MANY | MORE) != 0 { ALL.with(h, |l| l.cur = a as i32); into_view(h, a as i32); } 0 }
        0x19f => ALL.with(h, |l| l.cur.max(0) as isize).unwrap_or(0),
        0x1a0 => { ALL.with(h, |l| { let n = (b & 0xffff).max(1) as i32; if s & EACH != 0 { if let Some(x) = l.all.get_mut(a) { x.high = n; } } else { l.row = n; } }); settle(h); 0 }
        0x1a1 => if s & EACH != 0 { ALL.with(h, |l| l.high(a as i32) as isize).unwrap_or(-1) } else { row(h) as isize },
        0x1a7 => { ALL.with(h, |l| l.all.resize(a, Item::default())); settle(h); 0 }
        0x1a9 => { let (i, inside) = at(h, b); i as isize | (!inside as isize) << 16 }
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
unsafe fn whole_rows(h: usize) {
    let Some((r, i)) = w(h, |w| (w.rect, w.inner)) else { return };
    let row = row(h);
    let extra = i.h() % row;
    if extra > 0 && i.h() > row { super::place(h, 0, 0, 0, r.w(), r.h() - extra, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
}
