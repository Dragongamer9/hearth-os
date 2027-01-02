//! A list whose rows have more rows in them (SysTreeView32).

use super::{button::painted, common::tell, convert, images, input, look, msg, n::*, paint, scroll, us, w, Bar, Kept};
use crate::{gdi::{self, draw::swap, region::Rect}, win::*};

#[derive(Clone, Default)]
struct Node { id: usize, parent: usize, text: Option<String>, state: u32, image: i32, chosen: i32, more: i32, data: usize, kids: Vec<usize> }
#[derive(Default)]
struct Tree { all: std::collections::HashMap<usize, Node>, root: Vec<usize>, next: usize, cur: usize, top: i32, font: usize, row: i32, indent: i32, images: usize, marks: usize, back: u32, ink: u32, drop: usize }
static ALL: Kept<Tree> = Kept::new();
const PICKED: u32 = 2; const BOLD: u32 = 0x10; const OPEN: u32 = 0x20; const WAS_OPEN: u32 = 0x40;
const NONE: u32 = u32::MAX;
const BOXES: u32 = 0x100; // (TVS_CHECKBOXES: the tree looks after the checks itself)

impl Tree {
    fn kids(&self, h: usize) -> &[usize] { if h == 0 { &self.root } else { self.all.get(&h).map_or(&[], |n| &n.kids) } }
    /// Every row that can be seen by scrolling, and how deep it is.
    fn rows(&self) -> Vec<(usize, i32)> { fn go(t: &Tree, h: usize, deep: i32, out: &mut Vec<(usize, i32)>) { for k in t.kids(h) { out.push((*k, deep)); if t.all[k].state & OPEN != 0 { go(t, *k, deep + 1, out); } } } let mut v = Vec::new(); go(self, 0, 0, &mut v); v }
    fn take(&mut self, h: usize, out: &mut Vec<Node>) { if let Some(n) = self.all.remove(&h) { for k in &n.kids { self.take(*k, out); } out.push(n); } }
    fn beside(&self, h: usize, by: isize) -> usize { let Some(n) = self.all.get(&h) else { return 0 }; let l = self.kids(n.parent); l.iter().position(|k| *k == h).and_then(|i| i.checked_add_signed(by)).and_then(|i| l.get(i)).copied().unwrap_or(0) }
}
fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
/// Where a row's parts begin: what opens it, its mark (a check, mostly), its picture, its text.
fn across(h: usize, deep: i32) -> (i32, i32, i32, i32) {
    let s = style(h);
    let (ind, im, marks) = ALL.with(h, |t| (t.indent, t.images, t.marks)).unwrap_or_default();
    let has = s & 5 == 5 || s & 1 != 0 && deep > 0;
    let x = look::scaled(4) + (deep + has as i32) * ind;
    let m = x + if marks != 0 { images::size(marks).0 + look::scaled(4) } else if s & BOXES != 0 { look::scaled(22) } else { 0 };
    (x - ind, x, m, m + if im != 0 { images::size(im).0 + look::scaled(5) } else { 0 })
}
fn text_of(h: usize, n: &Node) -> String { match &n.text { Some(t) => t.clone(), None => unsafe { asked(h, n, 1).0 } } }
/// What the program keeps itself is asked for (TVN_GETDISPINFO).
unsafe fn asked(h: usize, n: &Node, what: u32) -> (String, i32) {
    let wide_ones = w(w(h, |w| w.parent).unwrap_or(0), |w| w.wide).unwrap_or(false);
    let mut room = [0u16; 260];
    let mut v = item(n, what);
    v[3] = room.as_mut_ptr() as u64;
    v[4] = 260;
    tell_in(h, if wide_ones { -452 } else { -403 }, &mut v);
    (if wide_ones { wide(v[3] as _) } else { narrow(v[3] as _) }, (v[4] >> 32) as i32)
}
unsafe fn tell_in(h: usize, code: i32, more: &mut [u64]) { let (p, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default(); let mut v = vec![h as u64, id as u64, code as u32 as u64]; v.extend_from_slice(more); msg::send(p, WM_NOTIFY, id, v.as_mut_ptr() as isize); more.copy_from_slice(&v[3..]); }
/// TVITEM: what's meant, which, state and its mask, text, its room and picture, picked picture and whether it has more, data.
fn item(n: &Node, mask: u32) -> [u64; 7] { [mask as u64, n.id as u64, n.state as u64 | 0xffff_ffff << 32, 0, (n.image as u32 as u64) << 32, n.chosen as u32 as u64 | (n.more as u32 as u64) << 32, n.data as u64] }
/// NMTREEVIEW: what's done, the one before, the new one.
unsafe fn say(h: usize, code: i32, action: u32, old: Option<&Node>, new: Option<&Node>) -> isize {
    let wide_ones = w(w(h, |w| w.parent).unwrap_or(0), |w| w.wide).unwrap_or(false);
    let mut v = vec![action as u64];
    for n in [old, new] { v.extend(n.map_or([0; 7], |n| item(n, 0x1c))); }
    let p = input::cursor();
    v.push(p.x as u32 as u64 | (p.y as u64) << 32);
    tell(h, if wide_ones { code - 49 } else { code }, &v)
}
unsafe fn settle(h: usize) {
    let (s, r) = (style(h), super::size_of(h, false));
    let Some((n, row, top)) = ALL.with(h, |t| { let n = t.rows().len() as i32; let fit = (r.h() / t.row.max(1)).max(1); t.top = t.top.clamp(0, (n - fit).max(0)); (n, t.row, t.top) }) else { return };
    if s & 0x2000 == 0 { scroll::set(h, 1, 7, Bar { min: 0, max: (n - 1).max(0), page: (r.h() / row.max(1)).max(1), pos: top, ..Bar::default() }, true); }
    paint::again(h);
}
unsafe fn measure(h: usize) { let font = ALL.with(h, |t| t.font).unwrap_or(0); let f = if font == 0 { look::ui_font() } else { gdi::font(font) }; ALL.with(h, |t| { t.row = (f.height() + look::scaled(8)).max(if t.images != 0 { images::size(t.images).1 + look::scaled(4) } else { 0 }); t.indent = look::scaled(19); }); }
unsafe fn draw(h: usize) {
    let Some((rows, top, row, font, im, marks, cur, back, ink, drop)) = ALL.with(h, |t| (t.rows(), t.top, t.row, t.font, t.images, t.marks, t.cur, t.back, t.ink, t.drop)) else { return };
    let (s, focus, l) = (style(h), us(|u| u.focus) == h, look::look());
    painted(h, font, WM_CTLCOLORLISTBOX, false, |d, sf, r, _| {
        sf.solid(r, if back == NONE { l.field } else { swap(back) });
        let f = gdi::font(gdi::dc(d).map_or(0, |d| d.font));
        for (i, (k, deep)) in rows.iter().enumerate().skip(top as usize) {
            let y = (i as i32 - top) * row;
            if y >= r.b { break }
            let Some(n) = ALL.with(h, |t| t.all.get(k).cloned()).flatten() else { continue };
            let (a, k0, b, c) = across(h, *deep);
            let t = crate::win::w(&text_of(h, &n));
            let on = *k == cur || *k == drop;
            let x1 = (c + f.width(&t) + look::scaled(8)).min(r.r - look::scaled(3)).max(c + 1);
            if on && (focus || s & 0x20 != 0 || *k == drop) { sf.round(Rect::new(c - look::scaled(6), y + 1, if s & 0x1000 != 0 { r.r - look::scaled(3) } else { x1 }, y + row - 1), look::fine(5.0), Some(l.select), None); }
            else if on { sf.round(Rect::new(c - look::scaled(6), y + 1, x1, y + row - 1), look::fine(5.0), Some(l.hot), None); }
            if s & 1 != 0 && a >= 0 && (n.more > 0 || !n.kids.is_empty()) { look::chevron(sf, Rect::new(a, y, k0 - look::scaled(4), y + row), if n.state & OPEN != 0 { 0 } else { 3 }, l.dim); }
            let mark = n.state >> 12 & 15;
            if mark != 0 { if marks != 0 { let (_, ih) = images::size(marks); images::paint(sf, marks, mark as i32, k0, y + (row - ih) / 2, false); } else if s & BOXES != 0 { let z = look::scaled(16); super::button::tick(sf, Rect::new(k0, y + (row - z) / 2, k0 + z, y + (row + z) / 2), (mark == 2) as u32, s & WS_DISABLED != 0); } }
            if im != 0 { let (_, ih) = images::size(im); let p = if on { n.chosen } else { n.image }; let p = if p == -1 { asked(h, &n, 2).1 } else { p }; images::paint(sf, im, p, b, y + (row - ih) / 2, false); }
            let col = if on && focus { l.on_select } else if ink != NONE { swap(ink) } else { l.text };
            let fb;
            let f = if n.state & BOLD != 0 { fb = gdi::text::Font::new(gdi::text::Asked { weight: 700, ..f.asked.clone() }, 1.0); &fb } else { &*f };
            gdi::write(sf, f, c, &Rect::new(r.l, y, r.r, y + row), &t, if s & WS_DISABLED != 0 { l.dim } else { col });
        }
    })
}
/// Which row a point is on, and on what of it: 2 picture, 0x40 mark, 4 text, 0x10 what opens it, 0x20 right of it, 8 left of it.
fn hit(h: usize, x: i32, y: i32) -> (usize, u32) {
    let Some((k, deep, font, more)) = ALL.with(h, |t| { let i = y.div_euclid(t.row.max(1)) + t.top; t.rows().get(i.max(0) as usize).filter(|_| y >= 0).map(|r| (r.0, r.1, t.font, t.all[&r.0].more > 0 || !t.all[&r.0].kids.is_empty())) }).flatten() else { return (0, 1) };
    let (a, k0, b, c) = across(h, deep);
    let n = ALL.with(h, |t| t.all.get(&k).cloned()).flatten().unwrap_or_default();
    let f = if font == 0 { look::ui_font() } else { gdi::font(font) };
    let e = c + f.width(&crate::win::w(&text_of(h, &n)));
    (k, if x >= a && x < k0 && style(h) & 1 != 0 && more { 0x10 } else if x < k0 { 8 } else if x < b { 0x40 } else if x < c { 2 } else if x <= e + look::scaled(6) { 4 } else { 0x20 })
}
/// A check that's the tree's own: on, or off.
unsafe fn turn(h: usize, k: usize) { ALL.with(h, |t| if let Some(n) = t.all.get_mut(&k) { let was = n.state >> 12 & 15; n.state = n.state & !0xf000 | if was == 2 { 0x1000 } else { 0x2000 }; }); paint::again(h); }
unsafe fn pick(h: usize, k: usize, how: u32) -> bool {
    let get = |k: usize| ALL.with(h, |t| t.all.get(&k).cloned()).flatten();
    let cur = ALL.with(h, |t| t.cur).unwrap_or(0);
    if cur == k { return true }
    let (old, new) = (get(cur), get(k));
    if k != 0 && new.is_none() { return false }
    if say(h, -401, how, old.as_ref(), new.as_ref()) != 0 { return false }
    ALL.with(h, |t| { if let Some(o) = t.all.get_mut(&cur) { o.state &= !PICKED; } if let Some(n) = t.all.get_mut(&k) { n.state |= PICKED; } t.cur = k; });
    see(h, k);
    let (old, new) = (get(cur), get(k));
    say(h, -402, how, old.as_ref(), new.as_ref());
    true
}
unsafe fn open(h: usize, k: usize, how: u32) -> bool {
    let Some(n) = ALL.with(h, |t| t.all.get(&k).cloned()).flatten() else { return false };
    let is = n.state & OPEN != 0;
    let want = match how & 3 { 1 => false, 2 => true, _ => !is };
    if want == is || want && n.kids.is_empty() && n.more <= 0 { return false }
    let action = if want { 2 } else { 1 };
    if (!want || n.state & WAS_OPEN == 0) && say(h, -405, action, None, Some(&n)) != 0 { return false }
    // (what's picked inside is out of sight then: this one is picked)
    if !want { let cur = ALL.with(h, |t| t.cur).unwrap_or(0); let inside = ALL.with(h, |t| { let mut x = cur; while let Some(n) = t.all.get(&x) { x = n.parent; if x == k { return true } } false }); if inside == Some(true) { pick(h, k, 0); } }
    let had = n.state & WAS_OPEN != 0;
    ALL.with(h, |t| if let Some(n) = t.all.get_mut(&k) { if want { n.state |= OPEN | WAS_OPEN } else { n.state &= !OPEN } });
    settle(h);
    if !want || !had { let n = ALL.with(h, |t| t.all.get(&k).cloned()).flatten(); say(h, -406, action, None, n.as_ref()); }
    true
}
unsafe fn see(h: usize, k: usize) {
    // (everything around it is opened)
    let up: Vec<usize> = ALL.with(h, |t| { let mut v = Vec::new(); let mut x = t.all.get(&k).map_or(0, |n| n.parent); while x != 0 { v.push(x); x = t.all.get(&x).map_or(0, |n| n.parent); } v }).unwrap_or_default();
    for p in up.into_iter().rev() { open(h, p, 2); }
    let high = super::size_of(h, false).h();
    ALL.with(h, |t| if let Some(i) = t.rows().iter().position(|r| r.0 == k) { let (i, fit) = (i as i32, (high / t.row.max(1)).max(1)); if i < t.top { t.top = i } else if i >= t.top + fit { t.top = i - fit + 1 } });
    settle(h);
}
/// TVITEM of the program's into a row.
unsafe fn from(n: &mut Node, p: *const u8, two: bool) {
    let d = |o: usize| *(p.add(o) as *const u32);
    let q = |o: usize| *(p.add(o) as *const usize);
    let m = d(0);
    if m & 1 != 0 { n.text = match q(24) { usize::MAX => None, 0 => Some(String::new()), t => Some(if two { wide(t as _) } else { narrow(t as _) }) }; }
    if m & 2 != 0 { n.image = d(36) as i32; }
    if m & 0x20 != 0 { n.chosen = d(40) as i32; }
    if m & 4 != 0 { n.data = q(48); }
    if m & 8 != 0 { n.state = n.state & !d(20) | d(16) & d(20); }
    if m & 0x40 != 0 { n.more = d(44) as i32; }
}

pub unsafe extern "win64" fn tree(h: usize, m: u32, a: usize, b: isize) -> isize {
    if m == WM_NCCREATE { ALL.put(h, Tree { next: 0x100, row: 20, indent: 19, back: NONE, ink: NONE, ..Tree::default() }); w(h, |w| if w.style & WS_BORDER != 0 { w.style &= !WS_BORDER; w.ex |= WS_EX_CLIENTEDGE; }); return msg::DefWindowProcW(h, m, a, b) }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    let cur = ALL.with(h, |t| t.cur).unwrap_or(0);
    let s = style(h);
    match m {
        WM_CREATE => { measure(h); settle(h); 0 }
        WM_NCDESTROY => { ALL.take(h); 0 }
        WM_SIZE => { settle(h); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => { ALL.with(h, |t| t.font = a); measure(h); settle(h); 0 }
        WM_GETFONT => ALL.with(h, |t| t.font as isize).unwrap_or(0),
        WM_ENABLE => { paint::again(h); 0 }
        WM_SETREDRAW => { let r = msg::DefWindowProcW(h, m, a, b); if a != 0 { settle(h); } r }
        WM_GETDLGCODE => (DLGC_WANTARROWS | DLGC_WANTCHARS) as isize,
        WM_SETFOCUS => { if cur == 0 { let f = ALL.with(h, |t| t.root.first().copied().unwrap_or(0)).unwrap_or(0); if f != 0 { pick(h, f, 0); } } paint::again(h); tell(h, -7, &[]); 0 }
        WM_KILLFOCUS => { paint::again(h); tell(h, -8, &[]); 0 }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            input::focus(h);
            let p = super::unpack(b);
            let (k, on) = hit(h, p.x, p.y);
            if on == 0x10 { open(h, k, 3); return 0 }
            if tell(h, if m == WM_LBUTTONDOWN { -2 } else { -3 }, &[]) != 0 { return 0 }
            if on == 0x40 && s & BOXES != 0 && ALL.with(h, |t| t.marks) == Some(0) { turn(h, k); return 0 }
            if k != 0 && (on & 6 != 0 || s & 0x1000 != 0) { if m == WM_LBUTTONDBLCLK { open(h, k, 3); } else { pick(h, k, 1); } }
            0
        }
        WM_RBUTTONDOWN => { input::focus(h); if tell(h, -5, &[]) == 0 { let p = input::cursor(); msg::send(w(h, |w| w.parent).unwrap_or(0), WM_CONTEXTMENU, h, super::pack(p.x, p.y)); } 0 }
        WM_MOUSEWHEEL => { ALL.with(h, |t| t.top -= ((a as u32 >> 16) as i16 as i32) * 3 / 120); settle(h); 0 }
        WM_VSCROLL => { let fit = (super::size_of(h, false).h() / ALL.with(h, |t| t.row).unwrap_or(1).max(1)).max(1); let at = w(h, |w| w.bars[1].track).unwrap_or(0); ALL.with(h, |t| match a & 0xffff { 0 => t.top -= 1, 1 => t.top += 1, 2 => t.top -= fit, 3 => t.top += fit, 4 | 5 => t.top = at, 6 => t.top = 0, 7 => t.top = i32::MAX / 2, _ => {} }); settle(h); 0 }
        WM_KEYDOWN => {
            tell(h, -412, &[a as u64 & 0xffff]);
            let (rows, parent, is_open, first) = ALL.with(h, |t| { let n = t.all.get(&cur); (t.rows(), n.map_or(0, |n| n.parent), n.is_some_and(|n| n.state & OPEN != 0), n.and_then(|n| n.kids.first().copied()).unwrap_or(0)) }).unwrap_or_default();
            let at = rows.iter().position(|r| r.0 == cur).unwrap_or(0) as i32;
            let fit = (super::size_of(h, false).h() / ALL.with(h, |t| t.row).unwrap_or(1).max(1)).max(1);
            let to = match a as u32 { VK_UP => at - 1, VK_DOWN => at + 1, VK_HOME => 0, VK_END => rows.len() as i32 - 1, VK_PRIOR => at - fit, VK_NEXT => at + fit,
                VK_LEFT => { if is_open { open(h, cur, 1); } else if parent != 0 { pick(h, parent, 2); } return 0 }
                VK_RIGHT => { if is_open && first != 0 { pick(h, first, 2); } else { open(h, cur, 2); } return 0 }
                0x6b => { open(h, cur, 2); return 0 } 0x6d => { open(h, cur, 1); return 0 }
                _ => return 0 };
            if let Some(r) = rows.get(to.clamp(0, rows.len().max(1) as i32 - 1) as usize) { pick(h, r.0, 2); }
            0
        }
        WM_CHAR if a == 32 && s & BOXES != 0 && cur != 0 => { turn(h, cur); 0 }
        WM_CHAR => { let Some(c) = char::from_u32(a as u32).filter(|c| !c.is_control() && *c != ' ') else { if a == 13 { tell(h, -4, &[]); } return 0 }; let low = c.to_lowercase().to_string(); let rows = ALL.with(h, |t| t.rows()).unwrap_or_default(); let at = rows.iter().position(|r| r.0 == cur).unwrap_or(0); for i in 1..=rows.len() { let k = rows[(at + i) % rows.len()].0; let n = ALL.with(h, |t| t.all.get(&k).cloned()).flatten().unwrap_or_default(); if text_of(h, &n).to_lowercase().starts_with(&low) { pick(h, k, 2); break } } 0 }
        0x1100 | 0x1132 => {
            let (parent, after) = (*(b as *const usize), *(b as *const usize).add(1));
            let parent = if parent == (-0x10000isize) as usize { 0 } else { parent };
            let mut n = Node { more: 0, ..Node::default() };
            from(&mut n, (b as usize + 16) as _, m == 0x1132);
            if s & BOXES != 0 && n.state & 0xf000 == 0 { n.state |= 0x1000; }
            let text = n.text.clone().unwrap_or_default().to_lowercase();
            let id = ALL.with(h, |t| {
                if parent != 0 && !t.all.contains_key(&parent) { return 0 }
                t.next += 8;
                let id = t.next;
                (n.id, n.parent) = (id, parent);
                let at = { let l = t.kids(parent); match after as isize { -0xffff => 0, -0xfffe | 0 => l.len(), -0xfffd => l.iter().position(|k| t.all[k].text.as_ref().is_some_and(|x| x.to_lowercase() > text)).unwrap_or(l.len()), k => l.iter().position(|x| *x == k as usize).map_or(l.len(), |i| i + 1) } };
                t.all.insert(id, n);
                if parent == 0 { t.root.insert(at, id); } else if let Some(p) = t.all.get_mut(&parent) { p.kids.insert(at, id); }
                id
            }).unwrap_or(0);
            settle(h);
            id as isize
        }
        0x1101 => {
            let whole = b == 0 || b == -0x10000;
            let gone = ALL.with(h, |t| { let mut out = Vec::new(); if whole { for k in std::mem::take(&mut t.root) { t.take(k, &mut out); } } else { let p = t.all.get(&(b as usize)).map_or(0, |n| n.parent); if p == 0 { t.root.retain(|k| *k != b as usize); } else if let Some(p) = t.all.get_mut(&p) { p.kids.retain(|k| *k != b as usize); } t.take(b as usize, &mut out); } out }).unwrap_or_default();
            if gone.iter().any(|n| n.id == cur) { let next = ALL.with(h, |t| { t.cur = 0; let p = gone.last().map_or(0, |n| n.parent); if p != 0 && t.all.contains_key(&p) { p } else { t.root.first().copied().unwrap_or(0) } }).unwrap_or(0); if next != 0 && !whole { pick(h, next, 0); } }
            for n in &gone { say(h, -409, 0, Some(n), None); }
            settle(h);
            1
        }
        0x1102 => { let r = open(h, b as usize, a as u32); if a & 0x8000 != 0 && a & 3 == 1 { ALL.with(h, |t| { let mut out = Vec::new(); let k = t.all.get_mut(&(b as usize)).map(|n| { n.state &= !WAS_OPEN; std::mem::take(&mut n.kids) }).unwrap_or_default(); for k in k { t.take(k, &mut out); } }); settle(h); } r as isize }
        0x1104 => {
            let k = (b as *const usize).read_unaligned();
            let Some((i, deep, row, top, font)) = ALL.with(h, |t| t.rows().iter().position(|r| r.0 == k).map(|i| (i as i32, t.rows()[i].1, t.row, t.top, t.font))).flatten() else { return 0 };
            let r = super::size_of(h, false);
            let y = (i - top) * row;
            let c = across(h, deep).3;
            let n = ALL.with(h, |t| t.all.get(&k).cloned()).flatten().unwrap_or_default();
            let f = if font == 0 { look::ui_font() } else { gdi::font(font) };
            *(b as *mut Rect) = if a != 0 { Rect::new(c - look::scaled(3), y, c + f.width(&crate::win::w(&text_of(h, &n))) + look::scaled(3), y + row) } else { Rect::new(0, y, r.r, y + row) };
            (y + row > 0 && y < r.b) as isize
        }
        0x1105 => ALL.with(h, |t| t.all.len() as isize).unwrap_or(0),
        0x1106 => ALL.with(h, |t| t.indent as isize).unwrap_or(0),
        0x1107 => { ALL.with(h, |t| t.indent = (a as i32).max(look::scaled(10))); paint::again(h); 0 }
        0x1108 => ALL.with(h, |t| match a { 0 => t.images as isize, 2 => t.marks as isize, _ => 0 }).unwrap_or(0),
        0x1109 => { if !matches!(a, 0 | 2) { return 0 } let was = ALL.with(h, |t| std::mem::replace(if a == 0 { &mut t.images } else { &mut t.marks }, b as usize)).unwrap_or(0); measure(h); settle(h); was as isize }
        0x110a => ALL.with(h, |t| { let k = b as usize; let rows = || t.rows(); let near = |by: isize| { let r = rows(); r.iter().position(|x| x.0 == k).and_then(|i| i.checked_add_signed(by)).and_then(|i| r.get(i)).map_or(0, |x| x.0) }; (match a { 0 => t.root.first().copied().unwrap_or(0), 1 => t.beside(k, 1), 2 => t.beside(k, -1), 3 => t.all.get(&k).map_or(0, |n| n.parent), 4 => t.kids(if b == -0x10000 { 0 } else { k }).first().copied().unwrap_or(0), 5 => rows().get(t.top as usize).map_or(0, |r| r.0), 6 => near(1), 7 => near(-1), 8 => t.drop, 9 => t.cur, 10 => rows().last().map_or(0, |r| r.0), _ => 0 }) as isize }).unwrap_or(0),
        0x110b => match a & 0xff { 9 => pick(h, b as usize, 0) as isize, 8 => { ALL.with(h, |t| t.drop = b as usize); paint::again(h); 1 } 5 => { ALL.with(h, |t| if let Some(i) = t.rows().iter().position(|r| r.0 == b as usize) { t.top = i as i32; }); settle(h); 1 } _ => 0 },
        0x110c | 0x113e => {
            let p = b as *mut u8;
            let (mask, k) = (*(p as *const u32), *(p.add(8) as *const usize));
            let Some(n) = ALL.with(h, |t| t.all.get(&k).cloned()).flatten() else { return 0 };
            if mask & 1 != 0 { let (to, room) = (*(p.add(24) as *const usize), *(p.add(32) as *const i32) as usize); let t = text_of(h, &n); if m == 0x113e { convert::put_most(&crate::win::w(&t), to as *mut u16, room, true); } else { convert::put_most(t.as_bytes(), to as *mut u8, room, true); } }
            let d = |o: usize, v: u32| *(p.add(o) as *mut u32) = v;
            if mask & 2 != 0 { d(36, n.image as u32); }
            if mask & 0x20 != 0 { d(40, n.chosen as u32); }
            if mask & 8 != 0 { d(16, n.state); }
            if mask & 0x40 != 0 { d(44, if n.kids.is_empty() { n.more.max(0) as u32 } else { 1 }); }
            if mask & 4 != 0 { *(p.add(48) as *mut usize) = n.data; }
            1
        }
        0x110d | 0x113f => { let k = *((b as usize + 8) as *const usize); let ok = ALL.with(h, |t| t.all.get_mut(&k).map(|n| from(n, b as _, m == 0x113f)).is_some()); paint::again(h); (ok == Some(true)) as isize }
        0x1110 => (super::size_of(h, false).h() / ALL.with(h, |t| t.row).unwrap_or(1).max(1)) as isize,
        0x1111 => { let p = b as *mut i32; let (k, on) = hit(h, *p, *p.add(1)); *(p.add(2) as *mut u32) = if on == 8 { 8 } else if on == 1 { 1 } else { on }; *(p.add(4) as *mut usize) = k; k as isize }
        0x1113 => { ALL.with(h, |t| { let k = if b == -0x10000 { 0 } else { b as usize }; let mut l = t.kids(k).to_vec(); l.sort_by_key(|k| t.all[k].text.clone().unwrap_or_default().to_lowercase()); if k == 0 { t.root = l } else if let Some(n) = t.all.get_mut(&k) { n.kids = l } }); settle(h); 1 }
        0x1114 => { see(h, b as usize); 0 }
        0x111b => { let was = ALL.with(h, |t| t.row).unwrap_or(0); if a as i32 > 0 { ALL.with(h, |t| t.row = a as i32); } else { measure(h); } settle(h); was as isize }
        0x111c => ALL.with(h, |t| t.row as isize).unwrap_or(0),
        0x111d => { let was = ALL.with(h, |t| std::mem::replace(&mut t.back, b as u32)).unwrap_or(0); paint::again(h); was as isize }
        0x111e => { let was = ALL.with(h, |t| std::mem::replace(&mut t.ink, b as u32)).unwrap_or(0); paint::again(h); was as isize }
        0x111f => ALL.with(h, |t| t.back as isize).unwrap_or(0),
        0x1120 => ALL.with(h, |t| t.ink as isize).unwrap_or(0),
        0x1127 => ALL.with(h, |t| t.all.get(&a).map_or(0, |n| n.state as isize & b)).unwrap_or(0),
        0x110f | 0x1116 | 0x1118 | 0x1119 | 0x112c | 0x112d | 0x2005 | 0x2007 => 0,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}
