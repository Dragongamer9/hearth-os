//! The box to type in: one line or many, with selecting, copying, and taking back.

use super::{button::{notify, painted}, clip, convert, input, look, menu, msg, n::*, paint, rich, scroll, us, w, Bar, Kept};
use crate::{gdi::{self, region::Rect, text::Font}, win::*};

#[derive(Clone)]
pub(super) struct Change { at: usize, old: Vec<u16>, new: Vec<u16> }
#[derive(Default)]
/// `looks`: how each letter looks, where that can differ (rich.rs).
pub(super) struct Edit { pub looks: Option<Box<rich::Looks>>, pub text: Vec<u16>, pub from: usize, pub to: usize, pub font: usize, pub top: usize, pub left: i32, pub undo: Vec<Change>, pub redo: Vec<Change>, changed: bool, pub most: usize, dot: u32, margins: (i32, i32), pub lines: Vec<(usize, usize)>, want: Option<i32>, drag: bool, hint: String, tab: i32, pub high: i32 }
pub(super) static ALL: Kept<Edit> = Kept::new();
pub(super) const MANY: u32 = 4; const SECRET: u32 = 0x20; const SIDEWAYS: u32 = 0x80; pub(super) const KEEPS: u32 = 0x100; pub(super) const LOCKED: u32 = 0x800;
const NL: u16 = 10; const CR: u16 = 13;

impl Edit {
    pub fn font(&self) -> std::sync::Arc<Font> { if self.font == 0 { look::ui_font() } else { gdi::font(self.font) } }
    pub fn selected(&self) -> (usize, usize) { (self.from.min(self.to), self.from.max(self.to)) }
    /// What's shown of a part: dots for a secret.
    fn shown(&self, a: usize, b: usize) -> Vec<u16> { let t = &self.text[a..b]; match char::from_u32(self.dot).filter(|c| *c != '\0') { Some(c) => vec![c as u32 as u16; t.len()], None => t.to_vec() } }
    /// Each letter's own width in a line, with tabs as far as they go.
    fn steps(&self, f: &Font, a: usize, b: usize) -> Vec<i32> {
        let mut x = 0;
        let tab = if self.tab > 0 { self.tab } else { f.average * 8 }.max(1);
        if let Some(k) = &self.looks { return k.steps(&self.text[a..b], a, tab) }
        f.laid(&self.shown(a, b), 0).into_iter().map(|(c, n)| { let n = if c == '\t' { (x / tab + 1) * tab - x } else { n }; x += n; n }).collect()
    }
    /// Breaks the text into lines; `width`: where long ones are broken too.
    fn lay(&mut self, width: Option<i32>) {
        let f = self.font();
        self.high = self.looks.as_ref().map_or(f.height(), |k| k.high().1).max(1);
        let (mut out, mut a) = match &mut self.looks { Some(k) => k.still(&self.text, std::mem::take(&mut self.lines), width), None => (Vec::new(), 0) };
        loop {
            let end = self.text[a..].iter().position(|c| *c == NL).map(|i| a + i);
            let stop = end.unwrap_or(self.text.len());
            let bare = if end.is_some() && stop > a && self.text[stop - 1] == CR { stop - 1 } else { stop };
            match width {
                Some(w) if w > 0 => {
                    let st = self.steps(&f, a, bare);
                    let (mut from, mut x, mut space) = (0, 0, None);
                    for i in 0..st.len() {
                        x += st[i];
                        if x > w && i > from && self.text[a + i] != 32 { let cut = space.filter(|s| *s > from).unwrap_or(i); out.push((a + from, a + cut)); from = cut; x = st[from..=i].iter().sum(); space = None; }
                        if self.text[a + i] == 32 || self.text[a + i] == 9 { space = Some(i + 1); }
                    }
                    out.push((a + from, bare));
                }
                _ => out.push((a, bare)),
            }
            match end { Some(e) => a = e + 1, None => break }
        }
        self.lines = out;
    }
    pub fn line_of(&self, i: usize) -> usize { self.lines.iter().rposition(|l| l.0 <= i).unwrap_or(0) }
    fn next(&self, i: usize) -> usize { let t = &self.text; if i >= t.len() { return t.len() } if t[i] == CR && t.get(i + 1) == Some(&NL) || (0xd800..0xdc00).contains(&t[i]) && i + 1 < t.len() { i + 2 } else { i + 1 } }
    fn prev(&self, i: usize) -> usize { if i == 0 { return 0 } let t = &self.text; if i >= 2 && (t[i - 1] == NL && t[i - 2] == CR || (0xdc00..0xe000).contains(&t[i - 1])) { i - 2 } else { i - 1 } }
    fn kind(c: u16) -> u8 { match char::from_u32(c as u32) { Some(c) if c.is_whitespace() => 0, Some(c) if c.is_alphanumeric() || c == '_' => 1, None => 1, _ => 2 } }
    fn word(&self, i: usize, on: bool) -> usize {
        let (t, mut i) = (&self.text, i);
        if on { if i < t.len() { let k = Self::kind(t[i]); while i < t.len() && Self::kind(t[i]) == k { i += 1; } while i < t.len() && Self::kind(t[i]) == 0 { i += 1; } } }
        else { while i > 0 && Self::kind(t[i - 1]) == 0 { i -= 1; } if i > 0 { let k = Self::kind(t[i - 1]); while i > 0 && Self::kind(t[i - 1]) == k { i -= 1; } } }
        i
    }
    fn x_of(&self, f: &Font, i: usize) -> i32 { let l = self.lines[self.line_of(i)]; self.steps(f, l.0, i.clamp(l.0, l.1.max(l.0))).iter().sum() }
    fn at_x(&self, f: &Font, line: usize, x: i32) -> usize { let l = self.lines[line.min(self.lines.len() - 1)]; let mut at = 0; for (i, n) in self.steps(f, l.0, l.1).into_iter().enumerate() { if n > 0 && x < at + (n + 1) / 2 { return l.0 + i } at += n; } l.1 }
    /// Puts something in place of a part. What was there can be had back.
    pub fn change(&mut self, a: usize, b: usize, new: &[u16], keep: bool) {
        let lines = self.looks.as_mut().map(|k| { let n = rich::ends(new); k.changed(a, b, n.len()); n });
        let new = lines.as_deref().unwrap_or(new);
        let old: Vec<u16> = self.text.splice(a..b, new.iter().copied()).collect();
        if keep {
            self.redo.clear();
            // (letters typed one after another are taken back together)
            let join = new.len() == 1 && old.is_empty() && new[0] != 32 && self.undo.last().is_some_and(|u| u.old.is_empty() && u.at + u.new.len() == a && !u.new.is_empty() && u.new.len() < 40);
            if join { if let Some(u) = self.undo.last_mut() { u.new.extend(new); } } else if !(old.is_empty() && new.is_empty()) { self.undo.push(Change { at: a, old, new: new.to_vec() }); }
            if self.undo.len() > 500 { self.undo.remove(0); }
        } else { self.undo.clear(); self.redo.clear(); }
        self.from = a + new.len();
        self.to = self.from;
        self.changed |= keep;
        self.want = None;
    }
    pub fn back(&mut self, redo: bool) -> bool {
        let Some(c) = (if redo { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let (gone, put) = if redo { (&c.old, &c.new) } else { (&c.new, &c.old) };
        self.text.splice(c.at..c.at + gone.len(), put.iter().copied());
        if let Some(k) = &mut self.looks { k.changed(c.at, c.at + gone.len(), put.len()); }
        (self.from, self.to) = (c.at, c.at + put.len());
        if redo { self.undo.push(c); } else { self.redo.push(c); }
        self.changed = true;
        true
    }
}

/// The part of the box texts are in.
fn area(h: usize) -> Rect { let r = super::size_of(h, false); let pad = look::scaled(6); let m = ALL.with(h, |e| e.margins).unwrap_or_default(); let framed = w(h, |w| w.ex & WS_EX_CLIENTEDGE != 0 || w.style & WS_BORDER != 0).unwrap_or(false); let p = if framed { pad } else { look::scaled(1) }; Rect::new(r.l + p + m.0, r.t, (r.r - p - m.1).max(r.l + p + m.0), r.b) }
pub(super) fn style(h: usize) -> u32 { w(h, |w| w.style).unwrap_or(0) }
fn wraps(s: u32) -> bool { s & MANY != 0 && s & (SIDEWAYS | WS_HSCROLL) == 0 }
/// How far down its first line is: one line alone is in the middle.
fn first(h: usize, s: u32, high: i32) -> i32 { if s & MANY != 0 { look::scaled(2) } else { ((super::size_of(h, false).h() - high) / 2).max(0) } }

/// After anything changed: lines, scroll bars, the caret, and what's seen.
pub(super) unsafe fn settle(h: usize, follow: bool) {
    let (s, r) = (style(h), area(h));
    let Some((lines, high, wide)) = ALL.with(h, |e| {
        let wraps = e.looks.as_ref().map_or(wraps(s), |k| k.wraps && s & MANY != 0);
        e.lay(wraps.then_some(r.w()));
        let f = e.font();
        let wide = if s & WS_HSCROLL != 0 && s & MANY != 0 { e.lines.iter().map(|l| e.steps(&f, l.0, l.1).iter().sum::<i32>()).max().unwrap_or(0) + f.average } else { 0 };
        (e.lines.len(), e.high, wide)
    }) else { return };
    let fit = ((r.h() - look::scaled(2)) / high).max(1) as usize;
    if follow {
        ALL.with(h, |e| {
            let f = e.font();
            let line = e.line_of(e.to);
            if s & MANY != 0 { if line < e.top { e.top = line; } else if line >= e.top + fit { e.top = line + 1 - fit; } }
            let x = e.x_of(&f, e.to);
            let most: i32 = { let l = e.lines[line]; e.steps(&f, l.0, l.1).iter().sum() };
            if !e.looks.as_ref().map_or(wraps(s), |k| k.wraps && s & MANY != 0) { if x - e.left > r.w() - look::scaled(1) { e.left = x - r.w() + look::scaled(1) + if s & MANY != 0 { r.w() / 4 } else { 0 }; } else if x < e.left { e.left = (x - r.w() / 4).max(0); } if s & MANY == 0 { e.left = e.left.min((most + look::scaled(1) - r.w()).max(0)); } } else { e.left = 0; }
        });
    }
    ALL.with(h, |e| e.top = e.top.min(lines.saturating_sub(1)));
    let (top, left) = ALL.with(h, |e| (e.top, e.left)).unwrap_or_default();
    if s & WS_VSCROLL != 0 { scroll::set(h, 1, 15, Bar { min: 0, max: lines as i32 - 1, page: fit as i32, pos: top as i32, ..Bar::default() }, true); }
    if s & WS_HSCROLL != 0 && s & MANY != 0 { scroll::set(h, 0, 15, Bar { min: 0, max: wide, page: r.w(), pos: left, ..Bar::default() }, true); }
    caret(h);
    paint::again(h);
}
fn side(s: u32, room: i32, wide: i32) -> i32 { match s & 3 { 1 => ((room - wide) / 2).max(0), 2 => (room - wide).max(0), _ => 0 } }
unsafe fn caret(h: usize) {
    if us(|u| u.focus) != h { return }
    let (s, r) = (style(h), area(h));
    if let Some((x, y)) = ALL.with(h, |e| { let f = e.font(); let line = e.line_of(e.to); let l = e.lines[line]; let all: i32 = e.steps(&f, l.0, l.1).iter().sum(); (r.l + side(s, r.w(), all) + e.x_of(&f, e.to) - e.left, first(h, s, e.high) + (line as i32 - e.top as i32) * e.high) }) { paint::SetCaretPos(x.min(r.r), y); }
}
unsafe fn told(h: usize) { let both = ALL.with(h, |e| e.looks.as_ref().map_or(true, |k| k.tells & 1 != 0)).unwrap_or(false); notify(h, 0x400); if both && super::exists(h) { notify(h, 0x300); } }
/// Types, pastes or takes out: as somebody using it does.
pub(super) unsafe fn put(h: usize, new: &[u16], user: bool) -> bool {
    let s = style(h);
    if user && s & LOCKED != 0 { return false }
    let mut new = new.to_vec();
    if s & MANY == 0 { if let Some(i) = new.iter().position(|c| *c == CR || *c == NL) { new.truncate(i); } }
    if s & 8 != 0 { new = crate::win::w(&String::from_utf16_lossy(&new).to_uppercase()); }
    if s & 0x10 != 0 { new = crate::win::w(&String::from_utf16_lossy(&new).to_lowercase()); }
    if user && s & 0x2000 != 0 && new.iter().any(|c| !(48..58).contains(c)) { return false }
    let mut full = false;
    ALL.with(h, |e| { let (a, b) = e.selected(); let room = e.most.saturating_sub(e.text.len() - (b - a)); if new.len() > room { new.truncate(room); full = true; } e.change(a, b, &new, true); });
    if full { notify(h, 0x501); }
    settle(h, true);
    told(h);
    true
}
unsafe fn copy(h: usize) -> bool { if style(h) & SECRET != 0 { return false } let t = ALL.with(h, |e| { let (a, b) = e.selected(); let t = &e.text[a..b]; if e.looks.is_some() { rich::two(t) } else { t.to_vec() } }).unwrap_or_default(); if t.is_empty() { return false } clip::put_text(h, &t); true }
unsafe fn paste(h: usize) { if let Some(t) = clip::text() { let t: Vec<u16> = crate::win::w(&t.replace("\r\n", "\n").replace('\n', "\r\n")); put(h, &t, true); } }
pub(super) fn point(h: usize, b: isize) -> usize { let (s, r, p) = (style(h), area(h), super::unpack(b)); ALL.with(h, |e| { let f = e.font(); let line = ((p.y - first(h, s, e.high)).div_euclid(e.high) + e.top as i32).clamp(0, e.lines.len() as i32 - 1) as usize; let l = e.lines[line]; let all: i32 = e.steps(&f, l.0, l.1).iter().sum(); e.at_x(&f, line, p.x - r.l - side(s, r.w(), all) + e.left) }).unwrap_or(0) }
fn go(e: &mut Edit, to: usize, keep: bool) { e.to = to; if !keep { e.from = to; } }

unsafe fn draw(h: usize) {
    let (s, r, focus, l) = (style(h), area(h), us(|u| u.focus) == h, look::look());
    let font = ALL.with(h, |e| e.font).unwrap_or(0);
    let m = if s & (WS_DISABLED | LOCKED) != 0 { WM_CTLCOLORSTATIC } else { WM_CTLCOLOREDIT };
    painted(h, font, m, true, |_, sf, all, ink| {
        let y0 = { let z = ALL.with(h, |e| e.high).unwrap_or(1); first(h, s, z) };
        ALL.with(h, |e| {
            let f = e.font();
            let ink = if s & WS_DISABLED != 0 { l.dim } else { ink };
            let within = Rect::new(r.l, all.t, r.r, all.b);
            let (ink, up) = match &e.looks { Some(k) => { let (paper, ink) = k.colors(&l); sf.solid(all, paper); (if s & WS_DISABLED != 0 { l.dim } else { ink }, k.high().0) } None => (ink, f.up) };
            let write = |x: i32, y: i32, row: &[(char, i32)], from: usize, ink: u32, sel: bool, within: &Rect| match &e.looks { Some(k) => k.draw(sf, x, y, row, from, ink, sel, within), None => f.draw(sf, x, y, row, ink, Some(within)) };
            if e.text.is_empty() && !e.hint.is_empty() && !focus { f.draw(sf, r.l, y0 + f.up, &f.laid(&crate::win::w(&e.hint), 0), l.dim, Some(&within)); }
            let (a, b) = if focus || s & KEEPS != 0 { e.selected() } else { (0, 0) };
            for (i, li) in e.lines.iter().enumerate().skip(e.top) {
                let y = y0 + (i - e.top) as i32 * e.high;
                if y >= all.b { break }
                let t = e.shown(li.0, li.1);
                let steps = e.steps(&f, li.0, li.1);
                let x = r.l + side(s, r.w(), steps.iter().sum()) - e.left;
                let row: Vec<(char, i32)> = f.laid(&t, 0).into_iter().zip(&steps).map(|(c, n)| (if c.0 == '\t' { ' ' } else { c.0 }, *n)).collect();
                write(x, y + up, &row, li.0, ink, false, &within);
                let (sa, sb) = (a.clamp(li.0, li.1), b.clamp(li.0, li.1));
                // (a line that's selected to its end shows that it is)
                let more = a <= li.1 && b > li.1 && a < b && b >= e.lines.get(i + 1).map_or(usize::MAX, |n| n.0) && li.1 < e.text.len() && matches!(e.text[li.1], CR | NL);
                if sa < sb || more {
                    let xa = x + steps[..sa - li.0].iter().sum::<i32>();
                    let xb = x + steps[..sb - li.0].iter().sum::<i32>() + if more { f.average } else { 0 };
                    let sel = Rect::new(xa, y, xb, y + e.high).and(&within);
                    sf.solid(sel, l.select);
                    write(x, y + up, &row, li.0, l.on_select, true, &sel);
                }
            }
        });
    })
}

unsafe fn keys(h: usize, k: u32) -> bool {
    let (s, ctrl, shift) = (style(h), input::held(VK_CONTROL), input::held(VK_SHIFT));
    let many = s & MANY != 0;
    let page = (area(h).h() / ALL.with(h, |e| e.high).unwrap_or(1)).max(1) as usize;
    let up_down = |e: &mut Edit, by: isize| { let f = e.font(); let line = e.line_of(e.to); let x = e.want.unwrap_or_else(|| e.x_of(&f, e.to)); let n = (line as isize + by).clamp(0, e.lines.len() as isize - 1) as usize; let to = e.at_x(&f, n, x); go(e, to, shift); e.want = Some(x); };
    let moved = ALL.with(h, |e| {
        let (a, b) = e.selected();
        match k {
            VK_LEFT => { let t = if ctrl { e.word(e.to, false) } else if a != b && !shift { a } else { e.prev(e.to) }; go(e, t, shift); }
            VK_RIGHT => { let t = if ctrl { e.word(e.to, true) } else if a != b && !shift { b } else { e.next(e.to) }; go(e, t, shift); }
            VK_UP if many => { up_down(e, -1); return true }
            VK_DOWN if many => { up_down(e, 1); return true }
            VK_UP => { let t = e.prev(e.to); go(e, t, shift); }
            VK_DOWN => { let t = e.next(e.to); go(e, t, shift); }
            VK_PRIOR if many => { up_down(e, -(page as isize)); e.top = e.top.saturating_sub(page); return true }
            VK_NEXT if many => { up_down(e, page as isize); return true }
            VK_HOME => { let t = if ctrl { 0 } else { e.lines[e.line_of(e.to)].0 }; go(e, t, shift); }
            VK_END => { let t = if ctrl { e.text.len() } else { e.lines[e.line_of(e.to)].1 }; go(e, t, shift); }
            _ => return false,
        }
        e.want = None;
        true
    }).unwrap_or(false);
    if moved { settle(h, true); return true }
    match k {
        VK_DELETE if shift => { if copy(h) { put(h, &[], true); } }
        VK_INSERT if shift => paste(h),
        VK_INSERT if ctrl => { copy(h); }
        VK_DELETE => { if s & LOCKED == 0 { ALL.with(h, |e| if e.from == e.to { e.from = if ctrl { e.word(e.to, true) } else { e.next(e.to) }; }); put(h, &[], true); } }
        _ => return false,
    }
    true
}

unsafe fn menu_at(h: usize, b: isize) {
    let (s, sel, some, undo) = (style(h), ALL.with(h, |e| e.from != e.to).unwrap_or(false), ALL.with(h, |e| !e.text.is_empty()).unwrap_or(false), ALL.with(h, |e| !e.undo.is_empty()).unwrap_or(false));
    let free = s & LOCKED == 0;
    let secret = s & SECRET != 0;
    let p = if b == -1 { let o = super::origin(h); crate::gdi::region::Point { x: o.x + look::scaled(8), y: o.y + look::scaled(20) } } else { super::unpack(b) };
    let m = menu::simple(&[("Undo\tCtrl Z", 1, undo && free), ("", 0, true), ("Cut\tCtrl X", 2, sel && free && !secret), ("Copy\tCtrl C", 3, sel && !secret), ("Paste\tCtrl V", 4, free && clip::has_text()), ("Delete\tDel", 5, sel && free), ("", 0, true), ("Select all\tCtrl A", 6, some)]);
    let c = menu::track(m, 0x100, p, h, None);
    menu::destroy(m);
    if !super::exists(h) { return }
    match c { 1 => { msg::send(h, 0xc7, 0, 0); } 2 => { msg::send(h, WM_CUT, 0, 0); } 3 => { msg::send(h, WM_COPY, 0, 0); } 4 => { msg::send(h, WM_PASTE, 0, 0); } 5 => { msg::send(h, WM_CLEAR, 0, 0); } 6 => { msg::send(h, 0xb1, 0, -1); } _ => {} }
}

pub unsafe extern "win64" fn edit(h: usize, m: u32, a: usize, b: isize) -> isize {
    let s = style(h);
    match m {
        WM_NCCREATE => {
            let c = &*(b as *const super::Cs);
            let text = if c.text.is_null() { Vec::new() } else { crate::win::w(&wide(c.text)) };
            let mut e = Edit { text, most: 0x7fff_fffe, dot: if c.style & SECRET != 0 { 0x2022 } else { 0 }, high: 1, ..Edit::default() };
            e.lay(None);
            ALL.put(h, e);
            return 1
        }
        WM_NCDESTROY => { ALL.take(h); return 0 }
        _ => {}
    }
    if !ALL.has(h) { return msg::DefWindowProcW(h, m, a, b) }
    match m {
        WM_CREATE => { settle(h, false); 0 }
        WM_SIZE => { settle(h, false); 0 }
        WM_ERASEBKGND => 1,
        WM_PAINT => { draw(h); 0 }
        WM_SETFONT => { ALL.with(h, |e| e.font = a); settle(h, false); if us(|u| u.focus) == h { let z = ALL.with(h, |e| e.high).unwrap_or(10); paint::CreateCaret(h, 0, look::scaled(1), z); caret(h); paint::ShowCaret(h); } 0 }
        WM_GETFONT => ALL.with(h, |e| e.font as isize).unwrap_or(0),
        WM_SETTEXT => {
            let t = if b == 0 { Vec::new() } else { crate::win::w(&wide(b as _)) };
            ALL.with(h, |e| { let n = e.text.len(); e.change(0, n, &t, false); (e.from, e.to, e.top, e.left, e.changed) = (0, 0, 0, 0, false); });
            settle(h, false);
            if s & MANY == 0 { told(h); }
            1
        }
        WM_GETTEXT => { let t = ALL.with(h, |e| e.text.clone()).unwrap_or_default(); convert::put_most(&t, b as *mut u16, a, true) }
        WM_GETTEXTLENGTH => ALL.with(h, |e| e.text.len() as isize).unwrap_or(0),
        WM_ENABLE => { paint::spoil(h, None, true); w(h, |w| w.frame = true); 0 }
        WM_GETDLGCODE => (DLGC_HASSETSEL | DLGC_WANTCHARS | DLGC_WANTARROWS | if s & MANY != 0 { DLGC_WANTALLKEYS } else { 0 }) as isize,
        WM_SETFOCUS => { let z = ALL.with(h, |e| e.high).unwrap_or(10); paint::CreateCaret(h, 0, look::scaled(1), z); caret(h); paint::ShowCaret(h); w(h, |w| w.frame = true); paint::again(h); notify(h, 0x100); 0 }
        WM_KILLFOCUS => { paint::DestroyCaret(); w(h, |w| w.frame = true); paint::again(h); notify(h, 0x200); 0 }
        WM_LBUTTONDOWN => { input::focus(h); input::SetCapture(h); let i = point(h, b); ALL.with(h, |e| { go(e, i, a & 4 != 0); e.drag = true; e.want = None; }); settle(h, true); 0 }
        WM_LBUTTONDBLCLK => { let i = point(h, b); ALL.with(h, |e| { let mut x = i; while x > 0 && Edit::kind(e.text[x - 1]) == 1 { x -= 1; } let mut y = i; while y < e.text.len() && Edit::kind(e.text[y]) == 1 { y += 1; } (e.from, e.to) = (x, y); }); settle(h, true); 0 }
        WM_MOUSEMOVE => { if ALL.with(h, |e| e.drag) == Some(true) { let i = point(h, b); if ALL.with(h, |e| std::mem::replace(&mut e.to, i) != i) == Some(true) { settle(h, true); } } 0 }
        WM_LBUTTONUP => { if ALL.with(h, |e| std::mem::take(&mut e.drag)) == Some(true) { input::ReleaseCapture(); } 0 }
        WM_CAPTURECHANGED => { ALL.with(h, |e| e.drag = false); 0 }
        WM_RBUTTONDOWN => { input::focus(h); 0 }
        WM_CONTEXTMENU => { menu_at(h, b); 0 }
        WM_MOUSEWHEEL if s & MANY != 0 => { let by = -((a as u32 >> 16) as i16 as i32) * 3 / 120; msg::send(h, 0xb6, 0, by as isize); 0 }
        // (a field's own keys: the list is moved through with them)
        WM_KEYDOWN | WM_SYSKEYDOWN if matches!(a as u32, VK_UP | VK_DOWN | VK_F4 | VK_RETURN | VK_ESCAPE | VK_PRIOR | VK_NEXT) && super::class_is(w(h, |w| w.parent).unwrap_or(0), "ComboBox") => msg::send(w(h, |w| w.parent).unwrap_or(0), m, a, b),
        WM_KEYDOWN => { keys(h, a as u32); 0 }
        WM_CHAR => {
            let c = a as u16;
            match c {
                1 => { msg::send(h, 0xb1, 0, -1); }
                3 => { copy(h); }
                22 => paste(h),
                24 => { if copy(h) { put(h, &[], true); } }
                26 => { msg::send(h, 0xc7, 0, 0); }
                25 => { if s & LOCKED == 0 && ALL.with(h, |e| e.back(true)) == Some(true) { settle(h, true); told(h); } }
                8 | 127 => { if s & LOCKED == 0 { ALL.with(h, |e| if e.from == e.to { e.from = if c == 127 { e.word(e.to, false) } else { e.prev(e.to) }; }); put(h, &[], true); } }
                13 | 10 => { if s & MANY != 0 { put(h, &[CR, NL], true); } }
                9 => { if s & MANY != 0 { put(h, &[9], true); } }
                0..=31 => {}
                _ => { put(h, &[c], true); }
            }
            0
        }
        WM_COPY => { copy(h); 0 }
        WM_CUT => { if s & LOCKED == 0 && copy(h) { put(h, &[], true); } 0 }
        WM_PASTE => { paste(h); 0 }
        WM_CLEAR => { put(h, &[], true); 0 }
        WM_UNDO | 0xc7 => { let r = s & LOCKED == 0 && ALL.with(h, |e| e.back(false)) == Some(true); if r { settle(h, true); told(h); } r as isize }
        WM_VSCROLL | WM_HSCROLL => {
            let v = m == WM_VSCROLL;
            let (code, r) = (a & 0xffff, area(h));
            let track = w(h, |w| w.bars[v as usize].track).unwrap_or(0);
            ALL.with(h, |e| {
                let (page, line, most) = if v { ((r.h() / e.high).max(1), 1, e.lines.len() as i32 - 1) } else { (r.w(), e.font().average * 3, i32::MAX) };
                let at = if v { e.top as i32 } else { e.left };
                let to = match code { 0 => at - line, 1 => at + line, 2 => at - page, 3 => at + page, 4 | 5 => track, 6 => 0, 7 => most.min(1 << 20), _ => at }.clamp(0, most);
                if v { e.top = to.min((e.lines.len() as i32 - page).max(0)) as usize } else { e.left = to };
            });
            settle(h, false);
            0
        }
        0xb0 => { let (x, y) = ALL.with(h, |e| e.selected()).unwrap_or_default(); if a != 0 { *(a as *mut u32) = x as u32; } if b != 0 { *(b as *mut u32) = y as u32; } if y > 65535 { -1 } else { super::pack(x as i32, y as i32) as u32 as isize } }
        0xb1 => { ALL.with(h, |e| { let n = e.text.len(); let (x, y) = (a as i32, b as i32); if x == -1 { e.from = e.to; } else { let y = if y < 0 { n } else { (y as usize).min(n) }; e.from = (x.max(0) as usize).min(n); e.to = y; } }); settle(h, s & MANY == 0); 0 }
        0xb2 => { *(b as *mut Rect) = area(h); 0 }
        0xb3 | 0xb4 => 0,
        0xb5 => { edit(h, WM_VSCROLL, a, 0); 1 }
        0xb6 => { if s & MANY == 0 { return 0 } let fit = (area(h).h() / ALL.with(h, |e| e.high).unwrap_or(1)).max(1); ALL.with(h, |e| { e.top = (e.top as i32 + b as i32).clamp(0, (e.lines.len() as i32 - fit).max(0)) as usize; }); settle(h, false); 1 }
        0xb7 => { settle(h, true); 0 }
        0xb8 => ALL.with(h, |e| e.changed as isize).unwrap_or(0),
        0xb9 => { ALL.with(h, |e| e.changed = a != 0); 0 }
        0xba => ALL.with(h, |e| e.lines.len() as isize).unwrap_or(1),
        0xbb => ALL.with(h, |e| { let i = if a as i32 == -1 { e.line_of(e.to) } else { a }; e.lines.get(i).map_or(-1, |l| l.0 as isize) }).unwrap_or(-1),
        0xc1 => ALL.with(h, |e| { if a as i32 == -1 { let (x, y) = e.selected(); let (p, q) = (e.lines[e.line_of(x)], e.lines[e.line_of(y)]); return (x - p.0 + q.1 - y) as isize } let l = e.lines[e.line_of(a)]; (l.1 - l.0) as isize }).unwrap_or(0),
        0xc2 => { let t = crate::win::w(&wide(b as _)); let keep = a != 0; put(h, &t, false); if !keep { ALL.with(h, |e| e.undo.clear()); } 0 }
        0xc4 => { let room = *(b as *const u16) as usize; let t = ALL.with(h, |e| e.lines.get(a).map(|l| e.text[l.0..l.1].to_vec())).flatten().unwrap_or_default(); convert::put_most(&t, b as *mut u16, room, false) }
        0xc5 => { ALL.with(h, |e| e.most = if a == 0 { 0x7fff_fffe } else { a }); 0 }
        0xc6 => ALL.with(h, |e| !e.undo.is_empty() as isize).unwrap_or(0),
        0xc9 => ALL.with(h, |e| e.line_of(if a as i32 == -1 { e.selected().0 } else { a }) as isize).unwrap_or(0),
        0xcb => { let t = if a >= 1 { *(b as *const i32) } else { 0 }; ALL.with(h, |e| e.tab = e.font().average * t / 4); settle(h, false); 1 }
        0xcc => { ALL.with(h, |e| e.dot = if a == 0x2a { 0x2022 } else { a as u32 }); w(h, |w| if a != 0 { w.style |= SECRET } else { w.style &= !SECRET }); settle(h, false); 0 }
        0xcd => { ALL.with(h, |e| { e.undo.clear(); e.redo.clear(); }); 0 }
        0xce => ALL.with(h, |e| if s & MANY != 0 { e.top as isize } else { 0 }).unwrap_or(0),
        0xcf => { w(h, |w| { if a != 0 { w.style |= LOCKED } else { w.style &= !LOCKED } w.frame = true; }); paint::again(h); 1 }
        0xd2 => ALL.with(h, |e| if e.dot == 0x2022 { 0x2a } else { e.dot as isize }).unwrap_or(0),
        0xd3 => { ALL.with(h, |e| { if a & 1 != 0 { e.margins.0 = if b as u32 & 0xffff == 0xffff { 0 } else { (b & 0xffff) as i32 }; } if a & 2 != 0 { e.margins.1 = if b as u32 >> 16 == 0xffff { 0 } else { (b as u32 >> 16) as i32 }; } }); settle(h, false); 0 }
        0xd4 => ALL.with(h, |e| super::pack(e.margins.0, e.margins.1)).unwrap_or(0),
        0xd5 => ALL.with(h, |e| e.most as isize).unwrap_or(0),
        0xd6 => { let r = area(h); ALL.with(h, |e| { if a > e.text.len() { return -1 } let f = e.font(); let line = e.line_of(a); super::pack(r.l + e.x_of(&f, a) - e.left, first(h, s, e.high) + (line as i32 - e.top as i32) * e.high) }).unwrap_or(-1) }
        0xd7 => { let i = point(h, b); let l = ALL.with(h, |e| e.line_of(i)).unwrap_or(0); super::pack(i as i32, l as i32) as u32 as isize }
        0x1501 => { let t = wide(b as _); ALL.with(h, |e| e.hint = t); paint::again(h); 1 }
        0x1502 => 0,
        _ => msg::DefWindowProcW(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(t: &str) -> Edit { let mut e = Edit { text: crate::win::w(t), ..Edit::default() }; e.lines = vec![(0, e.text.len())]; e }

    #[test]
    fn typing_is_taken_back_and_done_again() {
        let mut x = e("");
        for c in "ab".encode_utf16() { let n = x.to; x.change(n, n, &[c], true); }
        x.change(0, 1, &[], true);
        assert!(x.back(false) && x.text == crate::win::w("ab"));
        assert!(x.back(false) && x.text.is_empty() && !x.back(false));
        assert!(x.back(true) && x.back(true) && x.text == crate::win::w("b") && !x.back(true));
    }

    #[test]
    fn words_and_whole_letters() {
        let x = e("one  two.x 𝄞\r\nz");
        assert_eq!((x.word(0, true), x.word(5, true), x.word(8, false), x.word(5, false)), (5, 8, 5, 0));
        assert_eq!((x.next(11), x.next(13), x.prev(13), x.prev(15)), (13, 15, 11, 13));
    }
}
