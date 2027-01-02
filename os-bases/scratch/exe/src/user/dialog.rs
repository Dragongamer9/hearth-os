//! Dialogs: read out of a program or made in memory, the keys that go through them, and the boxes that only say something.

use super::{convert, desk, exists, input, look, msg::{self, Msg}, n::*, paint, res, us, w, Create, Kept, Named};
use crate::{gdi::{self, region::Rect, text::{Asked, Font}}, win::*};

#[path = "ask.rs"]
pub mod ask;
#[path = "props.rs"]
pub mod props;
#[path = "page.rs"]
pub mod page;

/// `end`: what it ended with. `units`: how big a dialog unit is, four of one across and eight of the other down.
struct Dlg { wide: bool, font: usize, own: bool, end: Option<isize>, default: u32, units: (i32, i32) }
static ALL: Kept<Dlg> = Kept::new();

/// What a dialog keeps in its window's own room: what a message gives, its procedure, and something of the program's.
const RESULT: usize = 0; const PROC: usize = 8;
fn room(h: usize, at: usize) -> usize { w(h, |w| w.extra.get(at..at + 8).map_or(0, |b| usize::from_le_bytes(b.try_into().unwrap_or_default()))).unwrap_or(0) }
fn set_room(h: usize, at: usize, v: usize) { w(h, |w| if let Some(b) = w.extra.get_mut(at..at + 8) { b.copy_from_slice(&v.to_le_bytes()); }); }

/// Whether a window is a dialog, which keeps the above.
pub fn is(h: usize) -> bool { ALL.has(h) }

// ---- templates
struct Part { help: u32, ex: u32, style: u32, x: i32, y: i32, w: i32, h: i32, id: u32, class: Named, text: Named, more: Vec<u8> }
struct Template { all: Part, menu: Named, font: Option<(i32, i32, bool, String)>, parts: Vec<Part> }
struct Read { at: usize, from: usize }
impl Read {
    unsafe fn two(&mut self) -> u16 { let v = (self.at as *const u16).read_unaligned(); self.at += 2; v }
    unsafe fn four(&mut self) -> u32 { let v = (self.at as *const u32).read_unaligned(); self.at += 4; v }
    unsafe fn short(&mut self) -> i32 { self.two() as i16 as i32 }
    unsafe fn text(&mut self) -> String { let t = wide_at(self.at); self.at += (t.len() + 1) * 2; String::from_utf16_lossy(&t) }
    /// A name or a number.
    unsafe fn name(&mut self) -> Named { match (self.at as *const u16).read_unaligned() { 0 => { self.at += 2; Named::None } 0xffff => { self.at += 2; Named::Id(self.two()) } _ => Named::Text(self.text()) } }
    fn four_on(&mut self) { self.at = self.from + (self.at - self.from).next_multiple_of(4); }
}
unsafe fn wide_at(p: usize) -> Vec<u16> { let mut v = Vec::new(); loop { let c = ((p + v.len() * 2) as *const u16).read_unaligned(); if c == 0 { return v } v.push(c); } }
unsafe fn template(p: usize) -> Template {
    let mut r = Read { at: p, from: p };
    let new = r.two() == 1 && r.two() == 0xffff;
    if !new { r.at = p; }
    let head = |r: &mut Read, item: bool| {
        let (help, ex, style) = if new { (r.four(), r.four(), r.four()) } else { let s = r.four(); (0, r.four(), s) };
        let n = if item { 0 } else { r.two() };
        (Part { help, ex, style, x: r.short(), y: r.short(), w: r.short(), h: r.short(), id: 0, class: Named::None, text: Named::None, more: Vec::new() }, n)
    };
    let (mut all, n) = head(&mut r, false);
    let menu = r.name();
    all.class = r.name();
    all.text = Named::Text(r.text());
    let font = (all.style & 0x40 != 0).then(|| { let size = r.short(); let (weight, italic) = if new { let w = r.short(); (w, r.two() & 255 != 0) } else { (400, false) }; (size, weight, italic, r.text()) });
    let mut parts = Vec::new();
    for _ in 0..n {
        r.four_on();
        let (mut i, _) = head(&mut r, true);
        i.id = if new { r.four() } else { r.two() as u32 };
        i.class = match r.name() { Named::Id(n @ 0x80..=0x85) => Named::Text(["Button", "Edit", "Static", "ListBox", "ScrollBar", "ComboBox"][n as usize - 0x80].into()), c => c };
        i.text = r.name();
        let k = r.two() as usize;
        // (in the old kind its own length is counted too)
        if k > 0 { let k = if new { k } else { k.saturating_sub(2) }; i.more = std::slice::from_raw_parts(r.at as *const u8, k).to_vec(); r.at += k; }
        parts.push(i);
    }
    Template { all, menu, font, parts }
}
/// How big a dialog unit is with a font: its letters' average, and its height.
fn units(f: &Font) -> (i32, i32) { let t: Vec<u16> = ('A'..='Z').chain('a'..='z').map(|c| c as u16).collect(); ((f.width(&t) / 26 + 1) / 2, f.height()) }
fn across(v: i32, u: (i32, i32)) -> i32 { (v * u.0 + 2).div_euclid(4) }
fn down(v: i32, u: (i32, i32)) -> i32 { (v * u.1 + 4).div_euclid(8) }

/// Makes a dialog with everything in it. Its procedure has been asked about the first focus already.
unsafe fn make(inst: usize, t: Template, parent: usize, proc: usize, with: isize, wide: bool) -> usize {
    let s = t.all.style;
    let font = match &t.font { Some((size, weight, italic, name)) => gdi::make_font(Asked { height: -((if *size == 0x7fff || *size <= 0 { 9 } else { *size }) * look::dpi() + 36).div_euclid(72), weight: *weight, italic: *italic, charset: 1, name: name.clone(), ..Asked::default() }), None => 0 };
    let u = units(&gdi::font(if font != 0 { font } else { gdi::GUI_FONT }));
    let child = s & (WS_CHILD | WS_POPUP) == WS_CHILD;
    let (cw, ch) = (across(t.all.w, u), down(t.all.h, u));
    let menu = if t.menu != Named::None && !child { super::menu::load(inst, &t.menu) } else { 0 };
    // (an old border of a dialog's own is none here: the desktop draws it)
    let ex = t.all.ex & !(if child { 0 } else { WS_EX_CLIENTEDGE | WS_EX_STATICEDGE }) | if s & 0x400 != 0 { WS_EX_CONTROLPARENT } else { 0 };
    let style = s & !WS_VISIBLE;
    let f = super::frame(if child || style & (WS_CHILD | WS_POPUP) != 0 { style } else { style | WS_CAPTION }, ex, menu != 0);
    let (fw, fh) = (cw + f.l + f.r, ch + f.t + f.b);
    let (mut x, mut y) = (across(t.all.x, u), down(t.all.y, u));
    let top = if parent == 0 || parent == super::DESKTOP { 0 } else { parent };
    if !child {
        let o = if top != 0 { super::rect_of(super::top_of(top)) } else { look::work() };
        if s & 0x800 != 0 || s & 0x8000 != 0 || top == 0 { (x, y) = (o.l + (o.w() - fw) / 2, o.t + (o.h() - fh) / 2); } else if s & 1 == 0 { let c = super::origin(top); (x, y) = (x + c.x - f.l, y + c.y - f.t); }
    }
    let class = if t.all.class == Named::None { Named::Text("#32770".into()) } else { t.all.class };
    let text = match &t.all.text { Named::Text(t) => crate::win::w(t), _ => Vec::new() };
    let h = super::create(Create { ex, class, text, style, x, y, w: fw, h: fh, parent: top, menu, inst, with: 0 });
    if h == 0 { if font != 0 { gdi::DeleteObject(font); } return 0 }
    ALL.put(h, Dlg { wide, font, own: true, end: None, default: 1, units: u });
    w(h, |w| w.help = t.all.help);
    set_room(h, PROC, proc);
    for p in t.parts {
        let (px, py) = (across(p.x, u), down(p.y, u));
        // (a list that drops down says how far it drops, and that in units too)
        let text = match &p.text { Named::Text(t) => crate::win::w(t), Named::Id(n) => vec![0xffff, *n], Named::None => Vec::new() };
        let more = if p.more.is_empty() { 0 } else { p.more.as_ptr() as usize };
        let k = super::create(Create { ex: p.ex | WS_EX_NOPARENTNOTIFY, class: p.class, text, style: p.style | WS_CHILD, x: px, y: py, w: across(p.w, u), h: down(p.h, u), parent: h, menu: p.id as usize, inst, with: more });
        if !exists(h) { return 0 }
        if k == 0 { if s & 0x10 == 0 { super::destroy(h, true); return 0 } continue }
        w(k, |w| w.help = p.help);
        if font != 0 { msg::send(k, WM_SETFONT, font, 0); }
        if msg::send(k, WM_GETDLGCODE, 0, 0) as u32 & DLGC_DEFPUSHBUTTON != 0 { ALL.with(h, |d| d.default = p.id); }
    }
    if font != 0 { msg::send(h, WM_SETFONT, font, 0); }
    let first = next_tab(h, 0, false);
    if msg::send(h, WM_INITDIALOG, first, with) != 0 && exists(h) && first != 0 && ALL.with(h, |d| d.end.is_none()) == Some(true) && !child { pick_up(h, next_tab(h, 0, false)); let f = us(|u| u.focus); w(h, |w| w.last_focus = f); }
    if !exists(h) { return 0 }
    if s & WS_VISIBLE != 0 && ALL.with(h, |d| d.end.is_none()) == Some(true) { super::show(h, 5); }
    h
}
/// Gives a control the keys, and what it is then: an edit box has all of its text selected, a button is the one Enter presses.
unsafe fn pick_up(d: usize, c: usize) {
    if c == 0 { return }
    input::focus(c);
    let code = msg::send(c, WM_GETDLGCODE, 0, 0) as u32;
    if code & DLGC_HASSETSEL != 0 { msg::send(c, 0xb1, 0, -1); }
    mark_default(d, c, code);
}
/// Which button looks like the one Enter presses: the one that has the keys, or else the dialog's own.
unsafe fn mark_default(d: usize, c: usize, code: u32) {
    let id = ALL.with(d, |x| x.default).unwrap_or(0);
    let own = GetDlgItem(d, id as i32);
    let on = if code & (DLGC_UNDEFPUSHBUTTON | DLGC_DEFPUSHBUTTON) != 0 { c } else { own };
    for b in controls(d) { let k = msg::send(b, WM_GETDLGCODE, 0, 0) as u32; if b == on && k & DLGC_UNDEFPUSHBUTTON != 0 { msg::send(b, 0xf4, 1, 1); } else if b != on && k & DLGC_DEFPUSHBUTTON != 0 { msg::send(b, 0xf4, 0, 1); } }
}

/// Everything in a dialog that can have the keys, in order; of what's only there to hold others, those.
fn controls(d: usize) -> Vec<usize> {
    fn go(u: &super::User, h: usize, out: &mut Vec<usize>) { for k in &u.wins[&h].kids { let w = &u.wins[k]; if w.style & WS_VISIBLE == 0 || w.style & WS_DISABLED != 0 { continue } if w.ex & WS_EX_CONTROLPARENT != 0 { go(u, *k, out); } else { out.push(*k); } } }
    us(|u| { let mut v = Vec::new(); if u.wins.contains_key(&d) { go(u, d, &mut v); } v })
}
fn next_tab(d: usize, from: usize, back: bool) -> usize {
    let mut v = controls(d);
    if back { v.reverse(); }
    let at = v.iter().position(|h| *h == from || us(|u| { let mut x = from; while let Some(w) = u.wins.get(&x) { if x == *h { return true } if !w.child() { return false } x = w.parent; } false }));
    let tab = |h: &usize| w(*h, |w| w.style & WS_TABSTOP != 0).unwrap_or(false);
    let n = v.len();
    match at { Some(i) => (1..n).map(|k| v[(i + k) % n]).find(tab), None => v.iter().copied().find(tab) }.unwrap_or(if from == 0 { v.first().copied().unwrap_or(0) } else { from })
}
/// The ones a control is grouped with, itself too.
pub fn group(h: usize) -> Vec<usize> {
    us(|u| {
        let Some(p) = u.wins.get(&h).and_then(|w| u.wins.get(&w.parent)) else { return vec![h] };
        let Some(i) = p.kids.iter().position(|k| *k == h) else { return vec![h] };
        let begins = |k: &usize| u.wins[k].style & WS_GROUP != 0;
        let a = (0..=i).rev().find(|i| begins(&p.kids[*i])).unwrap_or(0);
        let b = (i + 1..p.kids.len()).find(|i| begins(&p.kids[*i])).unwrap_or(p.kids.len());
        p.kids[a..b].to_vec()
    })
}
fn next_in_group(h: usize, back: bool) -> usize {
    let g: Vec<usize> = group(h).into_iter().filter(|k| *k == h || w(*k, |w| w.style & (WS_VISIBLE | WS_DISABLED) == WS_VISIBLE && !w.class.name.eq_ignore_ascii_case("static")).unwrap_or(false)).collect();
    let i = g.iter().position(|k| *k == h).unwrap_or(0);
    g[if back { i + g.len() - 1 } else { i + 1 } % g.len()]
}
unsafe fn click(b: usize) { msg::send(b, 0xf5, 0, 0); }
/// Alt and a letter: to what has a line under that letter, or what comes after such a label.
unsafe fn by_letter(d: usize, c: char, from: usize) -> bool {
    let low = c.to_lowercase().to_string();
    let mut list: Vec<usize> = Vec::new();
    fn go(u: &super::User, h: usize, out: &mut Vec<usize>) { if let Some(w) = u.wins.get(&h) { for k in &w.kids { if u.wins[k].style & WS_VISIBLE != 0 { out.push(*k); go(u, *k, out); } } } }
    us(|u| go(u, d, &mut list));
    let i = list.iter().position(|h| *h == from).map_or(0, |i| i + 1);
    let n = list.len().max(1);
    list.rotate_left(i % n);
    for h in list {
        let code = msg::send(h, WM_GETDLGCODE, 0, 0) as u32;
        let (label, style) = (super::class_is(h, "Static") || code & DLGC_STATIC != 0, w(h, |w| w.style).unwrap_or(0));
        if !label && code & (DLGC_BUTTON | DLGC_UNDEFPUSHBUTTON | DLGC_DEFPUSHBUTTON | DLGC_RADIOBUTTON) == 0 || style & 0x80 != 0 && label || style & WS_DISABLED != 0 { continue }
        let (t, k) = paint::amp(&paint::said(h));
        if k.and_then(|k| t.chars().nth(k)).map(|c| c.to_lowercase().to_string()) != Some(low.clone()) { continue }
        if label {
            // (the label itself can't have the keys: the next one that can)
            let sib = w(w(h, |w| w.parent).unwrap_or(0), |w| w.kids.clone()).unwrap_or_default();
            let at = sib.iter().position(|k| *k == h).unwrap_or(0);
            let Some(n) = sib[at + 1..].iter().copied().find(|k| w(*k, |w| w.style & (WS_VISIBLE | WS_DISABLED) == WS_VISIBLE).unwrap_or(false) && !super::class_is(*k, "Static")) else { return true };
            pick_up(d, if w(n, |w| w.ex & WS_EX_CONTROLPARENT != 0).unwrap_or(false) { next_tab(n, 0, false) } else { n });
        } else { input::focus(h); mark_default(d, h, code); click(h); }
        return true
    }
    false
}

/// What a dialog does with a message before its controls get it. True when it's done with.
pub unsafe fn is_for(d: usize, m: &Msg) -> bool {
    if !exists(d) || m.h == 0 { return false }
    if m.h != d && !us(|u| { let mut x = m.h; while let Some(w) = u.wins.get(&x) { if x == d { return true } if !w.child() { return false } x = w.parent; } false }) { return false }
    if msg::hook_filter(0, m) { return true }
    // (a page in another dialog: Enter, Escape and Tab are the whole one's)
    let mut d = d;
    while let Some(p) = w(d, |w| (w.child() && (w.ex & WS_EX_CONTROLPARENT != 0 || w.style & 0x400 != 0)).then_some(w.parent)).flatten().filter(|p| is(*p)) { d = p; }
    let code = |m: &Msg| msg::send(m.h, WM_GETDLGCODE, m.a, m as *const Msg as isize) as u32;
    match m.m {
        WM_KEYDOWN => {
            let k = m.a as u32;
            let c = code(m);
            if c & DLGC_WANTALLKEYS == 0 {
                match k {
                    VK_TAB if c & DLGC_WANTTAB == 0 && !input::held(VK_CONTROL) => { input::show_cues(true); let n = next_tab(d, us(|u| u.focus), input::held(VK_SHIFT)); pick_up(d, n); return true }
                    VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if c & DLGC_WANTARROWS == 0 => {
                        let f = us(|u| u.focus);
                        if f == 0 || f == d { return true }
                        input::show_cues(true);
                        let n = next_in_group(f, matches!(k, VK_LEFT | VK_UP));
                        if n != f { let c = msg::send(n, WM_GETDLGCODE, 0, 0) as u32; input::focus(n); mark_default(d, n, c); if c & DLGC_RADIOBUTTON != 0 && w(n, |w| w.style & 15 == 9).unwrap_or(false) { click(n); } }
                        return true
                    }
                    VK_RETURN => {
                        let f = us(|u| u.focus);
                        let own = if f != 0 && msg::send(f, WM_GETDLGCODE, 0, 0) as u32 & DLGC_DEFPUSHBUTTON != 0 { f } else { let r = msg::send(d, 0x400, 0, 0) as u32; GetDlgItem(d, if r >> 16 == 0x534b { r as i32 & 0xffff } else { 1 }) };
                        if own != 0 { if w(own, |w| w.style & WS_DISABLED == 0).unwrap_or(false) { let id = w(own, |w| w.id).unwrap_or(1); msg::send(d, WM_COMMAND, id & 0xffff, own as isize); } } else { msg::send(d, WM_COMMAND, 1, 0); }
                        return true
                    }
                    VK_ESCAPE => { let b = GetDlgItem(d, 2); if b == 0 || w(b, |w| w.style & WS_DISABLED == 0).unwrap_or(false) { msg::send(d, WM_COMMAND, 2, b as isize); } return true }
                    _ => {}
                }
            }
        }
        WM_CHAR => {
            let c = code(m);
            if c & (DLGC_WANTCHARS | DLGC_WANTALLKEYS) == 0 { if let Some(ch) = char::from_u32(m.a as u32).filter(|c| !c.is_control() && *c != ' ') { by_letter(d, ch, m.h); return true } if m.a != 32 { return true } }
            else if c & DLGC_WANTALLKEYS == 0 && (m.a == 9 && c & DLGC_WANTTAB == 0 || m.a == 13 || m.a == 27) { return true }
        }
        WM_SYSCHAR => if let Some(ch) = char::from_u32(m.a as u32).filter(|c| !c.is_control() && *c != ' ') { if by_letter(d, ch, m.h) { return true } },
        _ => {}
    }
    msg::translate(m);
    msg::dispatch(m, true);
    true
}

/// Runs a dialog until it's ended; who it belongs to waits.
unsafe fn wait_for(h: usize, parent: usize, was_on: bool) -> isize {
    if !exists(h) { return -1 }
    if !seen_or_ended(h) { super::show(h, 5); }
    let going = msg::until(|m| is_for(h, m), &|| !exists(h) || ALL.with(h, |d| d.end.is_some()) != Some(false));
    let r = ALL.with(h, |d| d.end).flatten().unwrap_or(if going { -1 } else { 0 });
    // (the other one first, or the desktop would pick any window)
    if was_on && exists(parent) { input::EnableWindow(parent, 1); }
    if exists(h) { super::destroy(h, true); }
    if exists(parent) && us(|u| u.active) == 0 { input::activate(parent, false); }
    r
}
fn seen_or_ended(h: usize) -> bool { w(h, |w| w.is(WS_VISIBLE)).unwrap_or(true) || ALL.with(h, |d| d.end.is_some()).unwrap_or(true) }
unsafe fn modal(inst: usize, t: Option<Template>, parent: usize, proc: usize, with: isize, wide: bool) -> isize {
    let Some(t) = t else { set_error(1814); return -1 };
    let parent = if parent == 0 || parent == super::DESKTOP { 0 } else { super::top_of(parent) };
    let on = parent != 0 && w(parent, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    if on { input::ReleaseCapture(); input::EnableWindow(parent, 0); }
    let h = make(inst, t, parent, proc, with, wide);
    if h == 0 { if on { input::EnableWindow(parent, 1); } return -1 }
    wait_for(h, parent, on)
}
unsafe fn found(m: usize, n: &Named) -> Option<Template> { res::find_res(m, &Named::Id(res::DIALOG), n).map(|b| template(b.as_ptr() as usize)) }

/// A dialog's own procedure, asked first. Some messages' answers are given back as they are, others through a word in its window.
unsafe fn ask(h: usize, m: u32, a: usize, b: isize) -> Option<isize> {
    let (p, wide) = (room(h, PROC), ALL.with(h, |d| d.wide).unwrap_or(true));
    if p == 0 { return None }
    set_room(h, RESULT, 0);
    let r = convert::call(p, wide, true, h, m, a, b);
    if matches!(m, WM_CTLCOLORMSGBOX..=WM_CTLCOLORSTATIC | WM_COMPAREITEM | WM_VKEYTOITEM | WM_CHARTOITEM | WM_INITDIALOG) { return (r as i32 != 0 || m == WM_INITDIALOG).then_some(r) }
    (r as i32 != 0).then(|| room(h, RESULT) as isize)
}

/// Any text at all in a box of ours: a question, or something that went wrong. Gives the number of the button.
pub unsafe fn say(parent: usize, text: &str, title: &str, f: u32) -> i32 {
    let names: &[(&str, i32)] = match f & 15 { 1 => &[("OK", 1), ("Cancel", 2)], 2 => &[("&Abort", 3), ("&Retry", 4), ("&Ignore", 5)], 3 => &[("&Yes", 6), ("&No", 7), ("Cancel", 2)], 4 => &[("&Yes", 6), ("&No", 7)], 5 => &[("&Retry", 4), ("Cancel", 2)], 6 => &[("Cancel", 2), ("&Try again", 10), ("&Continue", 11)], _ => &[("OK", 1)] };
    if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("it says: {}", text.replace(['\r', '\n'], " ")); }
    let first = ((f >> 8 & 15) as usize).min(names.len() - 1);
    // (without a desktop it's said where there's something to read it)
    if !desk::there() { eprintln!("{}{}{text}", title, if title.is_empty() { "" } else { ": " }); return names[first].1 }
    let s = look::scaled;
    let font = gdi::font(gdi::SYSTEM_FONT);
    let icon = match f & 0xf0 { 0x10 => 32513u16, 0x20 => 32514, 0x30 => 32515, 0x40 => 32516, _ => 0 };
    let left = s(24) + if icon != 0 { s(32) + s(16) } else { 0 };
    let most = (look::screen().0 - left - s(60)).min(s(440));
    let lines = paint::lines(&font, text, most, true);
    let wide = lines.iter().map(|l| font.width(&crate::win::w(l))).max().unwrap_or(0);
    let tall = lines.len() as i32 * font.height();
    let widths: Vec<i32> = names.iter().map(|n| (font.width(&crate::win::w(&paint::amp(n.0).0)) + s(36)).max(s(80))).collect();
    let buttons = widths.iter().sum::<i32>() + s(10) * (names.len() as i32 - 1);
    let head = font.width(&crate::win::w(title)) + s(150);
    let cw = (left + wide + s(24)).max(buttons + s(48)).max(head.min(s(520))).max(s(300));
    let body = tall.max(if icon != 0 { s(32) } else { 0 });
    let ch = s(22) + body + s(24) + s(32) + s(20);
    let parent = if parent == 0 || !exists(parent) { us(|u| if u.active != 0 && u.wins[&u.active].thread == super::me() { u.active } else { 0 }) } else { super::top_of(parent) };
    let on = parent != 0 && w(parent, |w| w.style & WS_DISABLED == 0).unwrap_or(false);
    if on { input::ReleaseCapture(); input::EnableWindow(parent, 0); }
    let o = if parent != 0 { super::rect_of(parent) } else { look::work() };
    let fr = super::frame(WS_POPUP | WS_CAPTION, 0, false);
    let title = if title.is_empty() { "Error" } else { title };
    let (fw, fh) = (cw + fr.l + fr.r, ch + fr.t + fr.b);
    let h = super::create(Create { ex: 0, class: Named::Text("#32770".into()), text: crate::win::w(title), style: WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, x: o.l + (o.w() - fw) / 2, y: o.t + (o.h() - fh) / 2, w: fw, h: fh, parent, menu: 0, inst: 0, with: 0 });
    if h == 0 { return 0 }
    ALL.put(h, Dlg { wide: true, font: 0, own: false, end: None, default: names[first].1 as u32, units: units(&look::ui_font()) });
    set_room(h, PROC, answer as *const () as usize);
    // (without a Cancel there's nothing that closing it would mean, except for a lone OK)
    if !names.iter().any(|n| n.1 == 2) && names.len() > 1 { set_room(h, 16, 1); }
    let kid = |class: &str, text: &str, style: u32, r: Rect, id: usize| unsafe { super::create(Create { ex: WS_EX_NOPARENTNOTIFY, class: Named::Text(class.into()), text: crate::win::w(text), style: style | WS_CHILD | WS_VISIBLE, x: r.l, y: r.t, w: r.w(), h: r.h(), parent: h, menu: id, inst: 0, with: 0 }) };
    if icon != 0 { let i = kid("Static", "", 3, Rect::new(s(24), s(22), s(56), s(54)), 20); msg::send(i, 0x170, res::LoadIconW(0, icon as usize as _), 0); }
    let y = s(22) + (body - tall) / 2;
    // (drawn with the same breaks it was measured with)
    let t = kid("Static", &lines.join("\n"), 0x80 | 0xb, Rect::new(left, y, left + wide + s(4), y + tall), 0xffff);
    w(t, |w| w.style = w.style & !0x1f);
    msg::send(t, WM_SETFONT, gdi::SYSTEM_FONT, 0);
    let mut x = cw - s(24) - buttons;
    let mut on_first = 0;
    for (i, (n, wd)) in names.iter().zip(&widths).enumerate() {
        let b = kid("Button", n.0, WS_TABSTOP | if i == first { 1 } else { 0 } | if i == 0 { WS_GROUP } else { 0 }, Rect::new(x, ch - s(52), x + wd, ch - s(20)), n.1 as usize);
        msg::send(b, WM_SETFONT, gdi::SYSTEM_FONT, 0);
        if i == first { on_first = b; }
        x += wd + s(10);
    }
    w(h, |w| w.last_focus = on_first);
    super::show(h, 5);
    input::focus(on_first);
    wait_for(h, parent, on) as i32
}
unsafe extern "win64" fn answer(h: usize, m: u32, a: usize, _b: isize) -> isize {
    match m {
        WM_COMMAND if a >> 16 == 0 => { let id = a & 0xffff; if GetDlgItem(h, id as i32) != 0 { EndDialog(h, id as isize); } else if id == 2 && room(h, 16) == 0 { EndDialog(h, 1); } 1 }
        // (Ctrl C copies what it says, as people expect of it)
        WM_COPY => { let t = format!("{}\r\n\r\n{}", paint::said(h), paint::said(GetDlgItem(h, 0xffff)).replace('\n', "\r\n")); super::clip::put_text(h, &crate::win::w(&t)); 1 }
        _ => 0,
    }
}
unsafe fn box_at(p: *const u8, wide_ones: bool) -> i32 {
    // MSGBOXPARAMS: owner 8, module 16, text 24, title 32, what kind 40
    let q = |o: usize| *(p.add(o) as *const usize);
    let t = |v: usize| if v != 0 && v < 65536 { res::string(q(16), v as u32).map(String::from_utf16_lossy).unwrap_or_default() } else if wide_ones { wide(v as _) } else { narrow(v as _) };
    say(q(8), &t(q(24)), &t(q(32)), *(p.add(40) as *const u32))
}
unsafe fn number(h: usize, signed: bool, good: *mut i32) -> u32 {
    let t = paint::said(h);
    let t = t.trim();
    let v = t.parse::<i64>().ok().filter(|v| if signed { i32::try_from(*v).is_ok() } else { u32::try_from(*v).is_ok() });
    if !good.is_null() { *good = v.is_some() as i32; }
    v.unwrap_or(0) as u32
}

win! {
    fn CreateDialogParamW(m: usize, n: *const u16, p: usize, f: Back, with: isize) -> usize { match found(m, &Named::w(n)) { Some(t) => make(m, t, p, f, with, true), None => { set_error(1814); 0 } } }
    fn CreateDialogParamA(m: usize, n: *const u8, p: usize, f: Back, with: isize) -> usize { match found(m, &Named::a(n)) { Some(t) => make(m, t, p, f, with, false), None => { set_error(1814); 0 } } }
    fn CreateDialogIndirectParamW(m: usize, t: usize, p: usize, f: Back, with: isize) -> usize { make(m, template(t), p, f, with, true) }
    fn CreateDialogIndirectParamA(m: usize, t: usize, p: usize, f: Back, with: isize) -> usize { make(m, template(t), p, f, with, false) }
    fn DialogBoxParamW(m: usize, n: *const u16, p: usize, f: Back, with: isize) -> isize { modal(m, found(m, &Named::w(n)), p, f, with, true) }
    fn DialogBoxParamA(m: usize, n: *const u8, p: usize, f: Back, with: isize) -> isize { modal(m, found(m, &Named::a(n)), p, f, with, false) }
    fn DialogBoxIndirectParamW(m: usize, t: usize, p: usize, f: Back, with: isize) -> isize { modal(m, Some(template(t)), p, f, with, true) }
    fn DialogBoxIndirectParamA(m: usize, t: usize, p: usize, f: Back, with: isize) -> isize { modal(m, Some(template(t)), p, f, with, false) }
    fn EndDialog(h: usize, r: isize) -> i32 { let ok = ALL.with(h, |d| d.end = Some(r)).is_some(); msg::post(h, WM_NULL, 0, 0); ok as i32 }
    fn IsDialogMessageW(d: usize, m: *const Msg) -> i32 { is_for(d, &*m) as i32 }
    fn IsDialogMessageA(d: usize, m: *const Msg) -> i32 { is_for(d, &*m) as i32 }
    fn GetDlgItem(d: usize, id: i32) -> usize { us(|u| { let w = u.wins.get(&d)?; w.kids.iter().copied().find(|k| u.wins[k].id as i32 == id) }).unwrap_or(0) }
    fn GetDlgCtrlID(h: usize) -> i32 { w(h, |w| if w.child() { w.id as i32 } else { 0 }).unwrap_or(0) }
    fn GetNextDlgTabItem(d: usize, c: usize, back: i32) -> usize { next_tab(d, c, back != 0) }
    fn GetNextDlgGroupItem(d: usize, c: usize, back: i32) -> usize { if c == 0 { return next_tab(d, 0, false) } next_in_group(c, back != 0) }
    fn GetDialogBaseUnits() -> i32 { let u = units(&gdi::font(gdi::SYSTEM_FONT)); u.1 << 16 | u.0 }
    fn MapDialogRect(d: usize, r: *mut Rect) -> i32 { let Some(u) = ALL.with(d, |d| d.units) else { return 0 }; let q = *r; *r = Rect::new(across(q.l, u), down(q.t, u), across(q.r, u), down(q.b, u)); 1 }
    fn SetDlgItemTextW(d: usize, id: i32, t: *const u16) -> i32 { convert::SetWindowTextW(GetDlgItem(d, id), t) }
    fn SetDlgItemTextA(d: usize, id: i32, t: *const u8) -> i32 { convert::SetWindowTextA(GetDlgItem(d, id), t) }
    fn GetDlgItemTextW(d: usize, id: i32, to: *mut u16, n: i32) -> u32 { convert::GetWindowTextW(GetDlgItem(d, id), to, n) as u32 }
    fn GetDlgItemTextA(d: usize, id: i32, to: *mut u8, n: i32) -> u32 { convert::GetWindowTextA(GetDlgItem(d, id), to, n) as u32 }
    fn SetDlgItemInt(d: usize, id: i32, v: u32, signed: i32) -> i32 { paint::say(GetDlgItem(d, id), &if signed != 0 { (v as i32).to_string() } else { v.to_string() }); 1 }
    fn GetDlgItemInt(d: usize, id: i32, good: *mut i32, signed: i32) -> u32 { number(GetDlgItem(d, id), signed != 0, good) }
    fn CheckDlgButton(d: usize, id: i32, v: u32) -> i32 { msg::send(GetDlgItem(d, id), 0xf1, v as usize, 0); 1 }
    fn IsDlgButtonChecked(d: usize, id: i32) -> u32 { msg::send(GetDlgItem(d, id), 0xf0, 0, 0) as u32 }
    fn CheckRadioButton(d: usize, a: i32, b: i32, on: i32) -> i32 { for i in a..=b { msg::send(GetDlgItem(d, i), 0xf1, (i == on) as usize, 0); } 1 }

    fn MessageBoxW(h: usize, t: *const u16, c: *const u16, f: u32) -> i32 { say(h, &wide(t), &wide(c), f) }
    fn MessageBoxA(h: usize, t: *const u8, c: *const u8, f: u32) -> i32 { say(h, &narrow(t), &narrow(c), f) }
    fn MessageBoxExW(h: usize, t: *const u16, c: *const u16, f: u32, l: u16) -> i32 { say(h, &wide(t), &wide(c), f) }
    fn MessageBoxExA(h: usize, t: *const u8, c: *const u8, f: u32, l: u16) -> i32 { say(h, &narrow(t), &narrow(c), f) }
    fn MessageBoxIndirectW(p: *const u8) -> i32 { box_at(p, true) }
    fn MessageBoxIndirectA(p: *const u8) -> i32 { box_at(p, false) }

    fn DefDlgProcW(h: usize, m: u32, a: usize, b: isize) -> isize {
        if m == WM_NCDESTROY { ask(h, m, a, b); props::gone(h); if let Some(d) = ALL.take(h) { if d.own && d.font != 0 { gdi::DeleteObject(d.font); } } return 0 }
        if let Some(r) = ask(h, m, a, b) { return r }
        if !exists(h) { return 0 }
        match m {
            WM_INITDIALOG => 0,
            WM_ERASEBKGND => { let br = msg::send(h, WM_CTLCOLORDLG, a, h as isize) as usize; let mut r = Rect::default(); gdi::GetClipBox(a, &mut r); gdi::FillRect(a, &r, if br != 0 { br } else { gdi::color_brush(15) }); 1 }
            WM_CLOSE => { let c = GetDlgItem(h, 2); if c == 0 || w(c, |w| w.style & WS_DISABLED == 0).unwrap_or(false) { msg::post(h, WM_COMMAND, 2, c as isize); } 0 }
            WM_SETFONT => { ALL.with(h, |d| if !d.own { d.font = a; }); 0 }
            WM_GETFONT => ALL.with(h, |d| d.font as isize).unwrap_or(0),
            WM_ACTIVATE => {
                if a & 0xffff != 0 { let f = w(h, |w| w.last_focus).unwrap_or(0); let f = if f != 0 && f != h && exists(f) { f } else { next_tab(h, 0, false) }; input::focus(if f != 0 { f } else { h }); }
                0
            }
            WM_SETFOCUS => { let f = w(h, |w| w.last_focus).unwrap_or(0); let f = if f != 0 && f != h && exists(f) { f } else { next_tab(h, 0, false) }; if f != 0 && f != h { input::focus(f); } 0 }
            WM_NEXTDLGCTL => { let n = if b & 0xffff != 0 { a } else { next_tab(h, us(|u| u.focus), a != 0) }; pick_up(h, n); 0 }
            0x400 => ALL.with(h, |d| (d.default | 0x534b_0000) as isize).unwrap_or(0),
            0x401 => { ALL.with(h, |d| d.default = a as u32 & 0xffff); let f = us(|u| u.focus); let c = if f != 0 { msg::send(f, WM_GETDLGCODE, 0, 0) as u32 } else { 0 }; mark_default(h, f, c); 1 }
            _ => msg::DefWindowProcW(h, m, a, b),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_kinds_of_templates_are_read() {
        let mut b: Vec<u16> = vec![0x40, 0x80c8, 0, 0, 1, 0, 0, 200, 100, 0, 0];
        b.extend("Hi\0".encode_utf16());
        b.push(9);
        b.extend("Segoe UI\0".encode_utf16());
        while b.len() % 2 == 1 { b.push(0); }
        b.extend([1, 0x5001, 0, 0, 10, 20, 50, 14, 7, 0xffff, 0x80]);
        b.extend("&OK\0".encode_utf16());
        b.push(0);
        let b: Vec<u32> = b.chunks(2).map(|c| c[0] as u32 | (*c.get(1).unwrap_or(&0) as u32) << 16).collect();
        let t = unsafe { template(b.as_ptr() as usize) };
        assert_eq!((t.all.w, t.all.h, t.parts.len(), t.font.unwrap()), (200, 100, 1, (9, 400, false, "Segoe UI".into())));
        let p = &t.parts[0];
        assert_eq!((p.x, p.y, p.w, p.h, p.id, &p.class, &p.text), (10, 20, 50, 14, 7, &Named::Text("Button".into()), &Named::Text("&OK".into())));
        assert_eq!((across(4, (7, 15)), down(8, (7, 15))), (7, 15));
    }
}
