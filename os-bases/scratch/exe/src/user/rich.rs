//! The box for texts where each letter can look its own way: riched20.dll's and msftedit.dll's. It's the one of edit.rs with looks on top; here are those, its
//! own messages, and reading RTF. (Not here: pictures and other objects, paragraphs of their own kind, a line's own height, links, EN_SELCHANGE, writing RTF.
//! A message that isn't here is named when BRACKHORN_EXE_LOG is set.)
//! Ends of lines are one letter inside, as it counts them; a program gets a CR for each, or CR and LF with the whole text.

use std::sync::Arc;

use super::{clip, edit::{self, Edit, ALL, KEEPS, LOCKED}, look, msg, n::*, paint, w, Cs};
use crate::{gdi::{draw::{swap, Surf}, region::{Point, Rect}, text::{Asked, Font}}, k32::{to_bytes, to_wide}, win::*};

const NL: u16 = 10; const CR: u16 = 13;
const UTF8: u32 = 65001; const WIDE: u32 = 1200;

// ---- looks
/// How a letter looks. `size`: in twentieths of a point; 0 and no name: as the box's own font. `ink`: nobody said one.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Look { pub name: String, pub size: i32, pub bold: bool, pub lean: bool, pub under: bool, pub strike: bool, pub ink: Option<u32> }
/// The looks there are (the first is the box's own) and which one each letter has. `next`: what's typed at that place gets this one. `sure`: how far the lines
/// of before still hold: a log that grows isn't broken into lines from its start each time.
pub struct Looks { kinds: Vec<(Look, Arc<Font>)>, each: Vec<u16>, next: Option<(usize, u16)>, paper: Option<u32>, pub tells: u32, pub wraps: bool, sure: usize, width: Option<Option<i32>> }

fn made(l: &Look, own: &Font) -> Arc<Font> {
    let a = &own.asked;
    let height = if l.size > 0 { -(l.size * look::scaled(96) / 1440).max(1) } else { a.height };
    let (name, family) = if l.name.is_empty() { (a.name.clone(), a.family) } else { (l.name.clone(), 0) };
    Arc::new(Font::new(Asked { height, width: 0, turn: 0, weight: if l.bold { 700 } else { 400 }, italic: l.lean, under: l.under, strike: l.strike, charset: a.charset, rest: [0; 3], family, name }, look::scaled(100) as f32 / 100.0))
}
fn bright(c: u32) -> i32 { (((c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114) / 1000) as i32 }

impl Looks {
    fn new(own: Arc<Font>, letters: usize) -> Looks { Looks { kinds: vec![(Look::default(), own)], each: vec![0; letters], next: None, paper: None, tells: 0, wraps: true, sure: 0, width: None } }
    /// Another font for the whole box: also for what only differs from it in something.
    fn font(&mut self, own: Arc<Font>) {
        let a = &own.asked;
        self.kinds[0].0 = Look { bold: a.weight >= 600, lean: a.italic, under: a.under, strike: a.strike, ink: self.kinds[0].0.ink, ..Look::default() };
        for k in &mut self.kinds[1..] { k.1 = made(&k.0, &own); }
        self.kinds[0].1 = own;
        self.sure = 0;
    }
    fn number(&mut self, l: Look) -> u16 {
        if let Some(i) = self.kinds.iter().position(|k| k.0 == l) { return i as u16 }
        if self.kinds.len() > 60_000 { return 0 }
        let f = made(&l, &self.kinds[0].1);
        self.kinds.push((l, f));
        self.kinds.len() as u16 - 1
    }
    /// What's typed at `a` would look like this.
    fn here(&self, a: usize) -> u16 { match self.next { Some((at, k)) if at == a => k, _ => if a > 0 { self.each.get(a - 1) } else { self.each.first() }.copied().unwrap_or(0) } }
    /// From `a` to `b` there are `n` others now.
    pub fn changed(&mut self, a: usize, b: usize, n: usize) {
        let k = if b > a && self.next.is_none_or(|x| x.0 != a) { self.each[a] } else { self.here(a) };
        self.each.splice(a..b, std::iter::repeat_n(k, n));
        self.next = None;
        self.sure = self.sure.min(a);
    }
    /// The lines that are still right, and where to go on from.
    pub fn still(&mut self, t: &[u16], mut lines: Vec<(usize, usize)>, width: Option<i32>) -> (Vec<(usize, usize)>, usize) {
        if self.width != Some(width) { self.width = Some(width); self.sure = 0; }
        let a = t[..self.sure.min(t.len())].iter().rposition(|c| *c == NL).map_or(0, |i| i + 1);
        self.sure = t.len();
        lines.truncate(lines.partition_point(|l| l.0 < a));
        (lines, a)
    }
    /// How far the highest letter goes up, and how high a line is for all of them.
    pub fn high(&self) -> (i32, i32) { let m = |f: fn(&Font) -> i32| self.kinds.iter().map(|k| f(&k.1)).max().unwrap_or(1); let up = m(|f| f.up); (up, up + m(|f| f.down)) }
    /// What's there, in pieces that look the same: from, to, and how.
    fn pieces(&self, a: usize, n: usize) -> Vec<(usize, usize, usize)> {
        let (mut out, mut i) = (Vec::new(), 0);
        while i < n { let k = self.each[a + i]; let end = (i..n).find(|j| self.each[a + j] != k).unwrap_or(n); out.push((i, end, k as usize)); i = end; }
        out
    }
    pub fn steps(&self, t: &[u16], a: usize, tab: i32) -> Vec<i32> {
        let (mut x, mut out) = (0, Vec::with_capacity(t.len()));
        for (i, j, k) in self.pieces(a, t.len()) { for (c, n) in self.kinds[k].1.laid(&t[i..j], 0) { let n = if c == '\t' { (x / tab + 1) * tab - x } else { n }; x += n; out.push(n); } }
        out
    }
    /// Its paper, and the ink of who didn't say one.
    pub fn colors(&self, l: &look::Look) -> (u32, u32) { match self.paper { Some(p) => (p, if bright(p) > 128 { 0 } else { 0xffffff }), None => (l.field, l.text) } }
    pub fn draw(&self, s: &Surf, mut x: i32, y: i32, row: &[(char, i32)], a: usize, ink: u32, one: bool, within: &Rect) {
        let under = bright(look::look().field);
        for (i, j, k) in self.pieces(a, row.len()) {
            let (l, f) = &self.kinds[k];
            // (who says a color but no paper thinks of white paper: on a dark desktop black would be gone)
            let own = l.ink.filter(|c| !one && (self.paper.is_some() || (bright(*c) - under).abs() > 60));
            f.draw(s, x, y, &row[i..j], own.unwrap_or(ink), Some(within));
            x += row[i..j].iter().map(|r| r.1).sum::<i32>();
        }
    }
}

// ---- ends of lines
/// As they're kept: one letter each.
pub fn ends(t: &[u16]) -> Vec<u16> { let mut v = Vec::with_capacity(t.len()); for (i, c) in t.iter().enumerate() { match *c { CR if t.get(i + 1) == Some(&NL) => {} CR => v.push(NL), c => v.push(c) } } v }
/// As files and the clipboard have them.
pub fn two(t: &[u16]) -> Vec<u16> { t.iter().flat_map(|c| if *c == NL { vec![CR, NL] } else { vec![*c] }).collect() }
fn one(t: &[u16]) -> Vec<u16> { t.iter().map(|c| if *c == NL { CR } else { *c }).collect() }

// ---- RTF, as Microsoft's "Rich Text Format (RTF) Specification" has it
type Pieces = Vec<(Look, Vec<u16>)>;
#[derive(Clone)]
struct Group { look: Look, skip: bool, what: What, after: usize }
#[derive(Clone, Copy, PartialEq)]
enum What { Text, Fonts, Colors }

/// Letters 0x80 to 0x9f of Windows' Western set; the others are as in Unicode.
fn western(b: u8) -> u16 {
    const HIGH: [u16; 32] = [0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178];
    if (0x80..0xa0).contains(&b) { HIGH[b as usize - 0x80] } else { b as u16 }
}

pub fn rtf(b: &[u8]) -> Pieces {
    let mut out: Pieces = Vec::new();
    let (mut fonts, mut colors, mut first): (Vec<(i32, String)>, Vec<Option<u32>>, i32) = (Vec::new(), Vec::new(), 0);
    let (mut font, mut name, mut color, mut said) = (0, Vec::<u16>::new(), 0u32, false);
    let mut all: Vec<Group> = Vec::new();
    let mut g = Group { look: Look { size: 240, ..Look::default() }, skip: false, what: What::Text, after: 1 };
    // (letters that stand in for the one before, for who can't show that)
    let mut pass = 0;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        i += 1;
        let mut letter = None;
        match c {
            b'{' => { all.push(g.clone()); pass = 0; }
            b'}' => { match all.pop() { Some(x) => g = x, None => break } pass = 0; if all.is_empty() { break } }
            b'\r' | b'\n' => {}
            b'\\' => {
                let Some(&c) = b.get(i) else { break };
                if !c.is_ascii_alphabetic() {
                    i += 1;
                    match c {
                        b'\'' => { let h = b.get(i..i + 2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()); i += 2; letter = h.map(western); }
                        b'*' => g.skip = true,
                        b'~' => letter = Some(0xa0),
                        b'_' => letter = Some(0x2011),
                        b'\r' | b'\n' => letter = Some(NL),
                        b'{' | b'}' | b'\\' => letter = Some(c as u16),
                        _ => {}
                    }
                } else {
                    let from = i;
                    while i < b.len() && b[i].is_ascii_alphabetic() { i += 1; }
                    let word = &b[from..i];
                    let from = i;
                    if b.get(i) == Some(&b'-') { i += 1; }
                    while i < b.len() && b[i].is_ascii_digit() { i += 1; }
                    let n: Option<i32> = std::str::from_utf8(&b[from..i]).ok().and_then(|t| t.parse().ok());
                    if b.get(i) == Some(&b' ') { i += 1; }
                    let on = n != Some(0);
                    match word {
                        b"fonttbl" => g.what = What::Fonts,
                        b"colortbl" => g.what = What::Colors,
                        b"stylesheet" | b"info" | b"pict" | b"header" | b"headerl" | b"headerr" | b"headerf" | b"footer" | b"footerl" | b"footerr" | b"footerf" | b"footnote" | b"object" | b"generator" => g.skip = true,
                        b"bin" => i += n.unwrap_or(0).max(0) as usize,
                        b"deff" => first = n.unwrap_or(0),
                        b"f" if g.what == What::Fonts => { font = n.unwrap_or(0); name.clear(); }
                        b"f" => g.look.name = fonts.iter().find(|f| Some(f.0) == n).map(|f| f.1.clone()).unwrap_or_default(),
                        b"red" => { color = color & 0xffff | (n.unwrap_or(0) as u32 & 255) << 16; said = true; }
                        b"green" => { color = color & 0xff00ff | (n.unwrap_or(0) as u32 & 255) << 8; said = true; }
                        b"blue" => { color = color & 0xffff00 | n.unwrap_or(0) as u32 & 255; said = true; }
                        b"cf" => g.look.ink = colors.get(n.unwrap_or(0) as usize).copied().flatten(),
                        b"fs" => g.look.size = n.unwrap_or(24).clamp(2, 3200) * 10,
                        b"b" => g.look.bold = on,
                        b"i" => g.look.lean = on,
                        b"ul" => g.look.under = on,
                        b"ulnone" => g.look.under = false,
                        b"strike" => g.look.strike = on,
                        b"plain" => g.look = Look { size: 240, name: fonts.iter().find(|f| f.0 == first).map(|f| f.1.clone()).unwrap_or_default(), ..Look::default() },
                        b"uc" => g.after = n.unwrap_or(1).max(0) as usize,
                        b"u" => { letter = Some(n.unwrap_or(0xfffd) as u16); }
                        b"par" | b"line" | b"row" | b"sect" | b"page" => letter = Some(NL),
                        b"tab" | b"cell" => letter = Some(9),
                        b"emdash" => letter = Some(0x2014),
                        b"endash" => letter = Some(0x2013),
                        b"bullet" => letter = Some(0x2022),
                        b"lquote" => letter = Some(0x2018),
                        b"rquote" => letter = Some(0x2019),
                        b"ldblquote" => letter = Some(0x201c),
                        b"rdblquote" => letter = Some(0x201d),
                        _ => {}
                    }
                    if word == b"u" { put(&mut out, &g, letter.take()); pass = g.after; }
                }
            }
            b';' if g.what == What::Fonts && !g.skip => fonts.push((font, String::from_utf16_lossy(&std::mem::take(&mut name)).trim().into())),
            b';' if g.what == What::Colors && !g.skip => { colors.push(said.then_some(color)); (color, said) = (0, false); }
            _ => letter = Some(western(c)),
        }
        if letter.is_some() && pass > 0 { pass -= 1; continue }
        if g.what == What::Fonts { if !g.skip { name.extend(letter); } } else { put(&mut out, &g, letter); }
    }
    out
}
fn put(out: &mut Pieces, g: &Group, c: Option<u16>) {
    let Some(c) = c.filter(|_| !g.skip && g.what == What::Text) else { return };
    match out.last_mut() { Some(p) if p.0 == g.look => p.1.push(c), _ => out.push((g.look.clone(), vec![c])) }
}
fn is_rtf(b: &[u8]) -> bool { b.starts_with(b"{\\rtf") || b.starts_with(b"{\\urtf") }

/// In place of a part of the text: RTF if it's that, or a plain text.
unsafe fn set(h: usize, whole: bool, b: &[u8], page: u32) -> usize {
    let n = ALL.with(h, |e| {
        let (a, z) = if whole { (0, e.text.len()) } else { e.selected() };
        let n = if is_rtf(b) {
            let all = rtf(b);
            let t: Vec<u16> = all.iter().flat_map(|p| p.1.iter().copied()).collect();
            e.change(a, z, &t, !whole);
            if let Some(k) = &mut e.looks { let mut at = a; for (l, t) in all { let i = k.number(l); k.each[at..at + t.len()].fill(i); at += t.len(); } k.sure = k.sure.min(a); }
            t.len()
        } else {
            let t = if page == WIDE { b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect() } else { to_wide(page, b) };
            let t = ends(&t);
            if whole { if let Some(k) = &mut e.looks { k.next = Some((0, 0)); } }
            e.change(a, z, &t, !whole);
            t.len()
        };
        if whole { (e.from, e.to, e.top, e.left) = (0, 0, 0, 0); }
        n
    }).unwrap_or(0);
    edit::settle(h, !whole);
    n
}

// ---- CHARFORMAT: the one with two-byte letters or not and the one with more at its end are told apart by how long they say they are
const BOLD: u32 = 1; const LEAN: u32 = 2; const UNDER: u32 = 4; const STRIKE: u32 = 8;
const SIZE: u32 = 0x8000_0000; const COLOR: u32 = 0x4000_0000; const FACE: u32 = 0x2000_0000; const WEIGHT: u32 = 0x40_0000;
const AUTO: u32 = 0x4000_0000;
unsafe fn apply(l: &Look, p: *const u32) -> Look {
    let (n, mask, how) = (*p, *p.add(1), *p.add(2));
    let (wide, mut l) = (n == 92 || n == 116, l.clone());
    for (bit, x) in [(BOLD, &mut l.bold), (LEAN, &mut l.lean), (UNDER, &mut l.under), (STRIKE, &mut l.strike)] { if mask & bit != 0 { *x = how & bit != 0; } }
    if mask & WEIGHT != 0 && (n == 116 || n == 84) { l.bold = *((p as usize + if wide { 92 } else { 60 }) as *const u16) >= 600; }
    if mask & SIZE != 0 { l.size = (*p.add(3) as i32).clamp(0, 32000); }
    if mask & COLOR != 0 { l.ink = (how & AUTO == 0).then_some(swap(*p.add(5) & 0xff_ffff)); }
    if mask & FACE != 0 { let at = p as usize + 26; l.name = if wide { String::from_utf16_lossy(&(0..32).map(|i| *(at as *const u16).add(i)).take_while(|c| *c != 0).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&(0..32).map(|i| *(at as *const u8).add(i)).take_while(|c| *c != 0).collect::<Vec<_>>()).into_owned() }; }
    l
}
/// Writes it down; what isn't the same in all of `all` isn't in the mask.
unsafe fn tell(all: &[(Look, Arc<Font>)], ink: u32, p: *mut u32) -> u32 {
    let n = *p;
    if all.is_empty() || ![60, 84, 92, 116].contains(&n) { return 0 }
    let (l, f) = &all[0];
    let wide = n == 92 || n == 116;
    std::ptr::write_bytes((p as *mut u8).add(4), 0, n as usize - 4);
    let (mut how, mut mask) = (0, 0);
    let each: [(u32, fn(&Look) -> bool); 4] = [(BOLD, |l| l.bold), (LEAN, |l| l.lean), (UNDER, |l| l.under), (STRIKE, |l| l.strike)];
    for (bit, x) in each { if x(l) { how |= bit; } if all.iter().all(|o| x(&o.0) == x(l)) { mask |= bit; } }
    if l.ink.is_none() { how |= AUTO; }
    if all.iter().all(|o| o.0.ink == l.ink) { mask |= COLOR; }
    if all.iter().all(|o| o.1.em == f.em) { mask |= SIZE; }
    if all.iter().all(|o| o.1.asked.name == f.asked.name) { mask |= FACE; }
    *p.add(1) = mask;
    *p.add(2) = how;
    *p.add(3) = if l.size > 0 { l.size } else { (f.em * 1440.0 / look::scaled(96) as f32).round() as i32 } as u32;
    *p.add(5) = swap(l.ink.unwrap_or(ink));
    let at = p as usize + 26;
    for (i, c) in f.asked.name.encode_utf16().take(31).enumerate() { if wide { *(at as *mut u16).add(i) = c; } else { *(at as *mut u8).add(i) = if c < 128 { c as u8 } else { b'?' }; } }
    if n == 116 || n == 84 { *((p as usize + if wide { 92 } else { 60 }) as *mut u16) = if l.bold { 700 } else { 400 }; }
    mask
}

// ---- the messages
/// An address in a struct of the program's: after it comes more, closely packed.
unsafe fn address(p: usize) -> usize { if crate::old::on() { *(p as *const u32) as usize } else { (p as *const usize).read_unaligned() } }
/// A text for the program with its end, in its letters. How many there are of them, without the end.
unsafe fn give(t: &[u16], to: usize, room: usize, page: u32) -> isize {
    if to == 0 || room == 0 { return 0 }
    if page == WIDE { let n = t.len().min(room - 1); std::ptr::copy_nonoverlapping(t.as_ptr(), to as *mut u16, n); *(to as *mut u16).add(n) = 0; return n as isize }
    let b = to_bytes(page, t);
    let mut n = b.len().min(room - 1);
    // (no half letters)
    while n < b.len() && n > 0 && page != 1252 && b[n] & 0xc0 == 0x80 { n -= 1; }
    std::ptr::copy_nonoverlapping(b.as_ptr(), to as *mut u8, n);
    *(to as *mut u8).add(n) = 0;
    n as isize
}
/// EDITSTREAM: who it comes from or goes to, called with pieces till there's no more.
unsafe fn stream(at: usize, buf: *mut u8, n: u32) -> u32 {
    let (mut done, old) = (0u32, crate::old::on());
    let who = address(at);
    let said = if old { crate::old::call(*((at + 8) as *const u32), [who as u32, buf as usize as u32, n, &raw mut done as usize as u32]) }
        else { let f: extern "win64" fn(usize, *mut u8, i32, *mut u32) -> u32 = std::mem::transmute(address(at + 12)); f(who, buf, n as i32, &mut done) };
    *((at + if old { 4 } else { 8 }) as *mut u32) = said;
    if said != 0 { 0 } else { done.min(n) }
}
unsafe fn find(h: usize, how: usize, p: usize, wide: bool) -> Option<(usize, usize)> {
    let (a, b, t) = (*(p as *const i32), *(p as *const i32).add(1), address(p + 8));
    let t: Vec<u16> = if wide { w16(&wide_text(t)) } else { w16(&narrow(t as *const u8)) };
    let (t, low) = (ends(&t), |c: u16| if how & 4 != 0 { c } else { char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |c| if (c as u32) < 65536 { c as u16 } else { 0 }) });
    ALL.with(h, |e| {
        let n = e.text.len();
        let (a, b) = (a.max(0) as usize, if b < 0 { n } else { (b as usize).min(n) });
        let letter = |i: usize| e.text.get(i).is_some_and(|c| char::from_u32(*c as u32).is_some_and(char::is_alphanumeric));
        let here = |i: &usize| i + t.len() <= n && t.iter().zip(&e.text[*i..]).all(|(x, y)| low(*x) == low(*y)) && (how & 2 == 0 || !(*i > 0 && letter(i - 1)) && !letter(i + t.len()));
        if t.is_empty() { return None }
        // (down the text, or up from its first place to its second)
        let at = if how & 1 != 0 { (a..=b.saturating_sub(t.len())).find(here) } else { (b.min(a)..=a.max(b).min(n).saturating_sub(t.len())).rev().find(here) };
        at.map(|i| (i, i + t.len()))
    }).flatten()
}
fn w16(t: &str) -> Vec<u16> { crate::win::w(t) }
/// (many have a `wide` of their own here)
unsafe fn wide_text(p: usize) -> String { crate::win::wide(p as *const u16) }

pub unsafe extern "win64" fn wide_one(h: usize, m: u32, a: usize, b: isize) -> isize { rich(h, m, a, b, true) }
/// The same for programs that write one byte for a letter: what it gives in its own messages is so too.
pub unsafe extern "win64" fn narrow_one(h: usize, m: u32, a: usize, b: isize) -> isize { rich(h, m, a, b, false) }
unsafe fn rich(h: usize, m: u32, a: usize, b: isize, wide: bool) -> isize {
    let page = if wide { WIDE } else { UTF8 };
    if m == WM_NCCREATE {
        let t = (*(b as *const Cs)).text;
        edit::edit(h, m, a, b);
        ALL.with(h, |e| { e.text.clear(); e.looks = Some(Box::new(Looks::new(e.font(), 0))); });
        if !t.is_null() { let t = w16(&crate::win::wide(t)); let b: Vec<u8> = if t.first() == Some(&(b'{' as u16)) { to_bytes(UTF8, &t) } else { Vec::new() }; if is_rtf(&b) { set(h, true, &b, UTF8); } else { ALL.with(h, |e| e.change(0, 0, &t, false)); } }
        return 1
    }
    if !ALL.has(h) { return edit::edit(h, m, a, b) }
    let p = b as usize;
    match m {
        WM_SETFONT => { ALL.with(h, |e| { e.font = a; let f = e.font(); if let Some(k) = &mut e.looks { k.font(f); } }); edit::edit(h, m, a, b) }
        WM_SETTEXT => {
            let t = if b == 0 { Vec::new() } else { w16(&crate::win::wide(b as _)) };
            let x = to_bytes(UTF8, &t);
            set(h, true, &x, UTF8);
            ALL.with(h, |e| { e.undo.clear(); e.redo.clear(); });
            edit::edit(h, 0xb9, 0, 0);
            1
        }
        WM_GETTEXT => give(&ALL.with(h, |e| two(&e.text)).unwrap_or_default(), p, a, WIDE),
        WM_GETTEXTLENGTH => ALL.with(h, |e| (e.text.len() + e.text.iter().filter(|c| **c == NL).count()) as isize).unwrap_or(0),
        // (where it stops for tabs: lines are all others then)
        0xcb => { ALL.with(h, |e| if let Some(k) = &mut e.looks { k.sure = 0; }); edit::edit(h, m, a, b) }
        0xd6 if a > 65535 => { let v = edit::edit(h, m, p, 0); *(a as *mut Point) = super::unpack(v); 0 }
        0xd7 if p > 65535 => { let q = &*(p as *const Point); edit::point(h, super::pack(q.x, q.y)) as isize }
        0x432 => (edit::style(h) & LOCKED == 0 && clip::has_text()) as isize,
        0x434 => { let (x, y) = ALL.with(h, |e| e.selected()).unwrap_or_default(); *(p as *mut [i32; 2]) = [x as i32, y as i32]; 0 }
        0x435 => { edit::edit(h, 0xc5, p, 0) }
        0x436 => ALL.with(h, |e| { let i = if b as i32 == -1 { e.selected().0 } else { p }; e.line_of(i) as isize }).unwrap_or(0),
        0x437 => { let r = *(p as *const [i32; 2]); edit::edit(h, 0xb1, r[0] as usize, r[1] as isize); ALL.with(h, |e| e.to as isize).unwrap_or(0) }
        0x438 | 0x47b => find(h, a, p, wide || m == 0x47b).map_or(-1, |f| f.0 as isize),
        0x44f | 0x47c => { let f = find(h, a, p, wide || m == 0x47c); *((p + if crate::old::on() { 12 } else { 16 }) as *mut [i32; 2]) = f.map_or([-1, -1], |f| [f.0 as i32, f.1 as i32]); f.map_or(-1, |f| f.0 as isize) }
        0x43a => {
            let all = ALL.with(h, |e| { let (x, y) = e.selected(); let k = e.looks.as_ref()?; let mut n: Vec<u16> = if a == 0 { vec![0] } else if x == y { vec![k.here(x)] } else { k.each[x..y].to_vec() }; n.dedup(); Some(n.iter().map(|i| k.kinds[*i as usize].clone()).collect::<Vec<_>>()) }).flatten().unwrap_or_default();
            tell(&all, look::look().text, p as *mut u32) as isize
        }
        0x444 => {
            if ![60, 84, 92, 116].contains(&*(p as *const u32)) { return 0 }
            ALL.with(h, |e| {
                let (x, y) = e.selected();
                let n = e.text.len();
                let Some(k) = &mut e.looks else { return };
                // SCF_SELECTION, SCF_ALL, or (0) for who has none of its own
                if a & 1 != 0 && x == y { let l = apply(&k.kinds[k.here(x) as usize].0, p as _); let i = k.number(l); k.next = Some((x, i)); return }
                let part = if a & 1 != 0 { x..y } else if a & 4 != 0 { 0..n } else { 0..0 };
                k.sure = k.sure.min(part.start);
                let mut from = part.start;
                while from < part.end {
                    let was = k.each[from];
                    let end = (from..part.end).find(|i| k.each[*i] != was).unwrap_or(part.end);
                    let l = apply(&k.kinds[was as usize].0, p as _);
                    let i = k.number(l);
                    k.each[from..end].fill(i);
                    from = end;
                }
                if a & 1 == 0 { let l = apply(&k.kinds[0].0, p as _); let f = made(&l, &k.kinds[0].1); k.kinds[0] = (l, f); k.sure = 0; }
            });
            edit::settle(h, false);
            1
        }
        0x43b => ALL.with(h, |e| e.looks.as_ref().map_or(0, |k| k.tells as isize)).unwrap_or(0),
        0x445 => ALL.with(h, |e| e.looks.as_mut().map_or(0, |k| std::mem::replace(&mut k.tells, p as u32) as isize)).unwrap_or(0),
        0x43e => { let t = ALL.with(h, |e| { let (x, y) = e.selected(); one(&e.text[x..y]) }).unwrap_or_default(); give(&t, p, if wide { t.len() } else { to_bytes(page, &t).len() } + 1, page) }
        0x43f => { w(h, |w| if a != 0 { w.style &= !KEEPS } else { w.style |= KEEPS }); paint::again(h); 0 }
        0x442 => ALL.with(h, |e| { let (x, y) = e.selected(); if x == y { 0 } else if y - x == 1 { 1 } else { 5 } }).unwrap_or(0),
        0x443 => { let was = ALL.with(h, |e| e.looks.as_mut().map(|k| std::mem::replace(&mut k.paper, (a == 0).then_some(swap(p as u32 & 0xff_ffff))))).flatten().flatten(); paint::again(h); swap(was.unwrap_or(look::look().field)) as isize }
        0x448 => { if a == 0 { ALL.with(h, |e| if let Some(k) = &mut e.looks { k.wraps = b == 0; }); edit::settle(h, false); } 1 }
        0x449 => {
            let mut all = Vec::new();
            let mut buf = [0u8; 4096];
            loop { let n = stream(p, buf.as_mut_ptr(), 4096); if n == 0 { break } all.extend(&buf[..n as usize]); }
            set(h, a & 0x8000 == 0, &all, if a & 0x10 != 0 { WIDE } else { 1252 }) as isize
        }
        // (only as plain text)
        0x44a if a & 1 != 0 => {
            let t = ALL.with(h, |e| { let (x, y) = if a & 0x8000 != 0 { e.selected() } else { (0, e.text.len()) }; two(&e.text[x..y]) }).unwrap_or_default();
            let mut v = if a & 0x10 != 0 { t.iter().flat_map(|c| c.to_le_bytes()).collect() } else { to_bytes(1252, &t) };
            let (mut at, all) = (0, v.len());
            while at < all { let n = stream(p, v[at..].as_mut_ptr(), (all - at).min(4096) as u32) as usize; if n == 0 { break } at += n; }
            at as isize
        }
        0x44b => {
            let (x, y, to) = (*(p as *const i32), *(p as *const i32).add(1), address(p + 8));
            let t = ALL.with(h, |e| { let n = e.text.len(); let x = (x.max(0) as usize).min(n); one(&e.text[x..if y < 0 { n } else { (y as usize).clamp(x, n) }]) }).unwrap_or_default();
            give(&t, to, if y < 0 { t.len() * if wide { 1 } else { 3 } } else { (y - x.max(0)).max(0) as usize } + 1, page)
        }
        0x44d => {
            const BOTH: u32 = LOCKED | KEEPS;
            let s = edit::style(h);
            let n = match a { 1 => p as u32, 2 => s | p as u32, 3 => s & p as u32, 4 => s ^ p as u32, _ => s } & BOTH;
            w(h, |w| w.style = w.style & !BOTH | n);
            paint::again(h);
            n as isize
        }
        0x44e => (edit::style(h) & (LOCKED | KEEPS | 0xc0)) as isize,
        0x452 => a as isize,
        0x454 => { let r = edit::style(h) & LOCKED == 0 && ALL.with(h, |e| e.back(true)) == Some(true); if r { edit::settle(h, true); } r as isize }
        0x455 => ALL.with(h, |e| !e.redo.is_empty() as isize).unwrap_or(0),
        0x458 => 0,
        0x45e => {
            let f = a as *const u32;
            let (room, how, page) = (*f as usize, *f.add(1), match *f.add(2) { 0 => UTF8, c => c });
            let t = ALL.with(h, |e| { let (x, y) = if how & 2 != 0 { e.selected() } else { (0, e.text.len()) }; let t = &e.text[x..y]; if how & 1 != 0 { two(t) } else { one(t) } }).unwrap_or_default();
            give(&t, p, if page == WIDE { room / 2 } else { room }, page)
        }
        0x45f => {
            let f = a as *const u32;
            let (how, page) = (*f, match *f.add(1) { 0 => UTF8, c => c });
            let t = ALL.with(h, |e| if how & 1 != 0 { two(&e.text) } else { one(&e.text) }).unwrap_or_default();
            if how & 16 != 0 { if page == WIDE { t.len() as isize * 2 } else { to_bytes(page, &t).len() as isize } } else { t.len() as isize }
        }
        0x461 => {
            let (how, page) = (*(a as *const u32), match *(a as *const u32).add(1) { 0 => UTF8, c => c });
            let t: Vec<u8> = if p == 0 { Vec::new() } else if page == WIDE { let t = w16(&wide_text(p)); let x = to_bytes(UTF8, &t); if is_rtf(&x) { x } else { t.iter().flat_map(|c| c.to_le_bytes()).collect() } } else { std::ffi::CStr::from_ptr(p as _).to_bytes().to_vec() };
            let n = set(h, how & 2 == 0, &t, page);
            if how & 1 == 0 { ALL.with(h, |e| { e.undo.clear(); e.redo.clear(); }); }
            if how & 2 != 0 { n as isize } else { 1 }
        }
        0x4dd => { ALL.with(h, |e| *(p as *mut Point) = Point { x: e.left, y: e.top as i32 * e.high }); 1 }
        0x4de => { let q = *(p as *const Point); ALL.with(h, |e| { e.left = q.x.max(0); e.top = (q.y.max(0) / e.high.max(1)) as usize; }); edit::settle(h, false); 1 }
        0x433..=0x5ff => { if std::env::var_os("BRACKHORN_EXE_LOG").is_some() { eprintln!("a box of riched20's was told {m:#x}, which isn't here yet"); } msg::DefWindowProcW(h, m, a, b) }
        _ => edit::edit(h, m, a, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(p: &Pieces) -> String { p.iter().map(|p| String::from_utf16_lossy(&p.1)).collect() }

    #[test]
    fn rtf_as_an_installer_has_it() {
        let p = rtf(br"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fswiss\fcharset0 Arial;}{\f1 Courier New;}}{\colortbl ;\red255\green0\blue0;}{\*\generator Us;}{\info{\title no}}\viewkind4\uc1\pard\f0\fs20 Plain \b bold\b0\par
\cf1\f1 r\'e9d\cf0  \u8364?\{x\} {\i zz}out\par}");
        assert_eq!(text(&p), "Plain bold\nr\u{e9}d \u{20ac}{x} zzout\n");
        let of = |t: &str| &p.iter().find(|p| String::from_utf16_lossy(&p.1).contains(t)).unwrap().0;
        assert_eq!((of("Plain").name.as_str(), of("Plain").size, of("Plain").bold, of("bold").bold), ("Arial", 200, false, true));
        assert_eq!((of("r\u{e9}d").ink, of("r\u{e9}d").name.as_str(), of("zz").lean, of("out").lean, of("out").ink), (Some(0xff0000), "Courier New", true, false, None));
        assert_eq!(text(&rtf(br"{\rtf1 broken \'e")), "broken ");
        assert_eq!(text(&rtf(br"{\rtf1\u-10179?\u-8704?\uc0\u233 a}")), "\u{1f600}\u{e9}a");
    }

    #[test]
    fn letters_keep_their_looks() {
        let own = Arc::new(Font::new(Asked { height: -12, width: 0, turn: 0, weight: 400, italic: false, under: false, strike: false, charset: 0, rest: [0; 3], family: 0, name: String::new() }, 1.0));
        let mut k = Looks::new(own, 3);
        let red = k.number(Look { ink: Some(0xff0000), ..Look::default() });
        k.next = Some((3, red));
        k.changed(3, 3, 2);
        k.changed(5, 5, 1);
        assert_eq!(k.each, [0, 0, 0, red, red, red]);
        k.changed(1, 4, 1);
        assert_eq!(k.each, [0, 0, red, red]);
        let t = ends(&w16("one\r\ntwo\rx"));
        assert_eq!((t.len(), two(&t).len()), (9, 11));
        k.each = vec![0; 9];
        let (l, a) = k.still(&t, Vec::new(), None);
        assert!(l.is_empty() && a == 0);
        k.sure = 6;
        let (l, a) = k.still(&t, vec![(0, 3), (4, 7), (8, 9)], None);
        assert_eq!((l, a), (vec![(0, 3)], 4));
    }
}
