//! Rich Edit: the box for formatted text. Here it's the box to type in with Rich Edit's own messages on top, so the words of a licence or a log are all there and
//! can be selected and copied; that a part of them was bold or red isn't shown yet. What can't be done is answered with Rich Edit's own "no".

use super::{edit::{self, edit}, msg, n::*, paint, w, Kept};
use crate::{gdi, k32, win::*};

struct Rich { asked: u32, ground: Option<u32>, seen: (usize, usize) }
static ALL: Kept<Rich> = Kept::new();
pub const NAMES: [&str; 4] = ["RichEdit20W", "RichEdit20A", "RICHEDIT50W", "RICHEDIT"];
pub fn is(name: &str) -> bool { NAMES.contains(&name) }
/// Whether its parent wants to hear when its text changes: only if it said so. (nothing for the plain box)
pub fn quiet(h: usize) -> bool { ALL.with(h, |r| r.asked & 1 == 0).unwrap_or(false) }
pub fn ground(h: usize) -> Option<u32> { ALL.with(h, |r| r.ground).flatten() }

/// The words of a text in RTF. ("Rich Text Format (RTF) Specification 1.9.1": groups in { }, words that begin with \, and everything else is text)
pub fn plain(b: &[u8]) -> String {
    // what a group hands down: whether it's left out, and how many letters stand in for one that's said by its number
    #[derive(Clone, Copy)]
    struct In { out: bool, skip: usize }
    let (mut all, mut now, mut page, mut t, mut i) = (Vec::new(), In { out: false, skip: 1 }, 1252u32, String::new(), 0);
    let (mut bytes, mut left, mut half) = (Vec::<u8>::new(), 0usize, None::<u16>);
    fn flush(b: &mut Vec<u8>, page: u32, t: &mut String) {
        if b.is_empty() { return }
        let mut to = vec![0u16; b.len() * 2];
        let n = unsafe { k32::MultiByteToWideChar(page, 0, b.as_ptr(), b.len() as i32, to.as_mut_ptr(), to.len() as i32) }.max(0) as usize;
        t.push_str(&String::from_utf16_lossy(&to[..n]));
        b.clear();
    }
    while i < b.len() {
        let c = b[i];
        i += 1;
        if c != b'\\' {
            match c {
                b'{' => { flush(&mut bytes, page, &mut t); all.push(now); left = 0; }
                b'}' => { flush(&mut bytes, page, &mut t); now = all.pop().unwrap_or(now); left = 0; if all.is_empty() { break } }
                b'\r' | b'\n' | 0 => {}
                _ if left > 0 => left -= 1,
                _ if !now.out => bytes.push(c),
                _ => {}
            }
            continue
        }
        let Some(&c) = b.get(i) else { break };
        if !c.is_ascii_alphabetic() {
            i += 1;
            if c == b'\'' {
                let v = b.get(i..i + 2).and_then(|x| std::str::from_utf8(x).ok()).and_then(|x| u8::from_str_radix(x, 16).ok());
                i += 2;
                if left > 0 { left -= 1; } else if let (Some(v), false) = (v, now.out) { bytes.push(v); }
                continue
            }
            if c == b'*' { now.out = true; continue }
            if now.out { continue }
            flush(&mut bytes, page, &mut t);
            match c { b'~' => t.push('\u{a0}'), b'_' => t.push('\u{2011}'), b'{' | b'}' | b'\\' => t.push(c as char), b'\r' | b'\n' => t.push_str("\r\n"), _ => {} }
            continue
        }
        let from = i;
        while b.get(i).is_some_and(u8::is_ascii_alphabetic) { i += 1; }
        let word = std::str::from_utf8(&b[from..i]).unwrap_or("");
        let from = i;
        if b.get(i) == Some(&b'-') { i += 1; }
        while b.get(i).is_some_and(u8::is_ascii_digit) { i += 1; }
        let n: Option<i32> = std::str::from_utf8(&b[from..i]).ok().and_then(|x| x.parse().ok());
        if b.get(i) == Some(&b' ') { i += 1; }
        match word {
            "ansicpg" => page = n.unwrap_or(1252) as u32,
            "uc" => now.skip = n.unwrap_or(1).max(0) as usize,
            "bin" => i += n.unwrap_or(0).max(0) as usize,
            "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "object" | "header" | "footer" | "headerl" | "headerr" | "headerf" | "footerl" | "footerr" | "footerf" | "footnote" => now.out = true,
            _ if now.out => {}
            "u" => {
                flush(&mut bytes, page, &mut t);
                let v = n.unwrap_or(63) as u16;
                match (half.take(), v) { (_, 0xd800..=0xdbff) => half = Some(v), (Some(a), 0xdc00..=0xdfff) => t.push_str(&String::from_utf16_lossy(&[a, v])), _ => t.push_str(&String::from_utf16_lossy(&[v])) }
                left = now.skip;
            }
            _ => if let Some(x) = match word { "par" | "line" | "row" | "sect" | "page" => Some("\r\n"), "tab" | "cell" => Some("\t"), "emdash" => Some("\u{2014}"), "endash" => Some("\u{2013}"), "lquote" => Some("\u{2018}"), "rquote" => Some("\u{2019}"), "ldblquote" => Some("\u{201c}"), "rdblquote" => Some("\u{201d}"), "bullet" => Some("\u{2022}"), _ => None } { flush(&mut bytes, page, &mut t); t.push_str(x); },
        }
    }
    flush(&mut bytes, page, &mut t);
    t
}
/// A text as RTF, without any looks.
fn rtf(t: &[u16]) -> Vec<u8> {
    let mut o = b"{\\rtf1\\ansi\\ansicpg1252\\uc1 ".to_vec();
    for c in t { match *c { 13 => {} 10 => o.extend(b"\\par\r\n"), 9 => o.extend(b"\\tab "), c @ (0x5c | 0x7b | 0x7d) => o.extend([b'\\', c as u8]), c @ 32..=126 => o.push(c as u8), c => o.extend(format!("\\u{}?", c as i16).bytes()) } }
    o.push(b'}');
    o
}
/// Lines end the way the box keeps them.
fn lines(t: &str) -> Vec<u16> { crate::win::w(&t.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n")) }
fn is_rtf(b: &[u8]) -> bool { b.starts_with(b"{\\rtf") || b.starts_with(b"{\\urtf") }
unsafe fn said(p: *const u8, two: bool) -> Vec<u16> { if p.is_null() { return Vec::new() } if two && !is_rtf(std::slice::from_raw_parts(p, libc::strnlen(p as _, 6))) { return lines(&wide(p as _)) } let b = std::slice::from_raw_parts(p, libc::strlen(p as _)); if is_rtf(b) { lines(&plain(b)) } else { lines(&narrow(p)) } }

type Stream = extern "win64" fn(usize, *mut u8, i32, *mut i32) -> u32;
/// EDITSTREAM: what its function gets 0, what went wrong 8, the function 12 (packed).
unsafe fn stream(b: isize) -> (usize, *mut u32, Option<Stream>) { let p = b as usize; let f = ((p + 12) as *const usize).read_unaligned(); ((p as *const usize).read_unaligned(), (p + 8) as *mut u32, if f == 0 { None } else { Some(std::mem::transmute::<usize, Stream>(f)) }) }

/// The places in the text a range means: to the end when it's below 0.
fn range(h: usize, a: i32, b: i32) -> (usize, usize) { let n = edit::length(h); let x = (a.max(0) as usize).min(n); (x, if b < 0 { n } else { (b as usize).clamp(x, n) }) }
/// A text with the line ends a program asked for.
fn ends(t: Vec<u16>, both: bool) -> Vec<u16> { if both { t } else { let mut o = Vec::with_capacity(t.len()); for (i, c) in t.iter().enumerate() { if *c != 10 || i == 0 || t[i - 1] != 13 { o.push(*c); } } o } }
unsafe fn fill(t: &[u16], to: usize, room: usize, two: bool) -> isize { if two { super::convert::put_most(t, to as *mut u16, room / 2, true) } else { super::convert::put_most(&k32::to_bytes(0, t), to as *mut u8, room, true) } }

pub unsafe extern "win64" fn rich(h: usize, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_NCCREATE => { ALL.put(h, Rich { asked: 0, ground: None, seen: (0, 0) }); }
        WM_NCDESTROY => { ALL.take(h); }
        WM_SETTEXT if b != 0 => {
            let t = wide(b as _);
            if is_rtf(t.as_bytes()) { let t = super::convert::w0(&String::from_utf16_lossy(&lines(&plain(t.as_bytes())))); return edit(h, m, a, t.as_ptr() as isize) }
        }
        _ => {}
    }
    let own = w(h, |w| w.class.name == NAMES[1] || w.class.name == NAMES[3]).unwrap_or(false);
    let r = match m {
        0x425 => { edit(h, 0xc5, b as usize, 0) }                        // EM_EXLIMITTEXT
        0x434 => { let (x, y) = edit::selection(h); *(b as *mut [i32; 2]) = [x as i32, y as i32]; 0 } // EM_EXGETSEL
        0x437 => { let [x, y] = *(b as *const [i32; 2]); edit(h, 0xb1, x as isize as usize, y as isize); edit::selection(h).1 as isize }
        0x436 => edit(h, 0xc9, b as usize, 0),                           // EM_EXLINEFROMCHAR
        0x43e => { let (x, y) = edit::selection(h); let t = edit::part(h, x, y); let n = t.len() * 2 + 2; if own { fill(&t, b as usize, n * 2, false) } else { fill(&t, b as usize, n, true) } } // EM_GETSELTEXT
        0x442 => { let (x, y) = edit::selection(h); if x == y { 0 } else { 1 | if y - x > 1 { 4 } else { 0 } } } // EM_SELECTIONTYPE
        0x443 => {                                                       // EM_SETBKGNDCOLOR
            let c = (a == 0).then_some(b as u32 & 0xffffff);
            let was = ALL.with(h, |r| std::mem::replace(&mut r.ground, c)).flatten();
            paint::again(h);
            was.unwrap_or_else(|| gdi::draw::swap(super::look::look().field)) as isize
        }
        0x43b => ALL.with(h, |r| r.asked).unwrap_or(0) as isize,         // EM_GETEVENTMASK
        0x445 => ALL.with(h, |r| std::mem::replace(&mut r.asked, b as u32)).unwrap_or(0) as isize,
        0x44b => {                                                       // EM_GETTEXTRANGE: from 0, to 4, where it goes 8
            let [x, y] = *(b as *const [i32; 2]);
            let to = ((b as usize + 8) as *const usize).read_unaligned();
            let (x, y) = range(h, x, y);
            let t = edit::part(h, x, y);
            if own { fill(&t, to, t.len() * 3 + 1, false) } else { fill(&t, to, t.len() * 2 + 2, true) }
        }
        0x47b | 0x47c => {                                               // EM_FINDTEXTW, EM_FINDTEXTEXW: where, what 8, and where it was found 16
            let [x, y] = *(b as *const [i32; 2]);
            let what = wide(((b as usize + 8) as *const usize).read_unaligned() as _);
            let (down, small) = (a & 1 != 0, |t: &[u16]| if a & 4 != 0 { t.to_vec() } else { t.iter().map(|c| char::from_u32(*c as u32).and_then(|c| { let mut l = c.to_lowercase(); l.next().filter(|_| l.next().is_none()) }).map_or(*c, |c| c as u32 as u16)).collect::<Vec<u16>>() });
            let n = edit::length(h);
            let (lo, hi) = if down { range(h, x, y) } else { (y.max(0) as usize, if x < 0 { n } else { (x as usize).min(n) }) };
            let (t, q) = (small(&edit::part(h, lo.min(hi), hi)), small(&crate::win::w(&what)));
            let letter = |i: usize, t: &[u16]| t.get(i).and_then(|c| char::from_u32(*c as u32)).is_some_and(char::is_alphanumeric);
            let fits = |i: &usize| !q.is_empty() && t[*i..].starts_with(&q) && (a & 2 == 0 || !(*i > 0 && letter(*i - 1, &t)) && !letter(*i + q.len(), &t));
            let at = if down { (0..t.len()).find(fits) } else { (0..t.len()).rev().find(fits) }.map(|i| i + lo.min(hi));
            if m == 0x47c { *((b as usize + 16) as *mut [i32; 2]) = at.map_or([-1, -1], |i| [i as i32, (i + q.len()) as i32]); }
            at.map_or(-1, |i| i as isize)
        }
        0x449 => {                                                       // EM_STREAMIN
            let (with, fault, Some(f)) = stream(b) else { return 0 };
            let (mut all, mut buf) = (Vec::new(), vec![0u8; 4096]);
            loop { let mut n = 0i32; let e = f(with, buf.as_mut_ptr(), buf.len() as i32, &mut n); fault.write_unaligned(e); if e != 0 || n <= 0 { break } all.extend(&buf[..(n as usize).min(buf.len())]); }
            let t = if a & 2 != 0 || is_rtf(&all) { lines(&plain(&all)) } else if a & 0x10 != 0 { lines(&String::from_utf16_lossy(&all.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())) } else { all.push(0); lines(&narrow(all.as_ptr())) };
            if a & 0x8000 == 0 { edit(h, 0xb1, 0, -1); }
            edit::place(h, &t);
            if a & 0x8000 == 0 { edit(h, 0xb1, 0, 0); edit(h, 0xcd, 0, 0); edit(h, WM_VSCROLL, 6, 0); }
            t.len() as isize
        }
        0x44a => {                                                       // EM_STREAMOUT
            let (with, fault, Some(f)) = stream(b) else { return 0 };
            let (x, y) = if a & 0x8000 != 0 { edit::selection(h) } else { (0, edit::length(h)) };
            let t = edit::part(h, x, y);
            let mut all = if a & 2 != 0 { rtf(&t) } else if a & 0x10 != 0 { t.iter().flat_map(|c| c.to_le_bytes()).collect() } else { k32::to_bytes(0, &t) };
            let mut at = 0;
            while at < all.len() { let (mut n, k) = (0i32, (all.len() - at).min(4096)); let e = f(with, all[at..].as_mut_ptr(), k as i32, &mut n); fault.write_unaligned(e); if e != 0 || n <= 0 { break } at += (n as usize).min(k); }
            at as isize
        }
        0x45e => {                                                       // EM_GETTEXTEX: room 0, how 4, code page 8
            let [room, how, page] = *(a as *const [u32; 3]);
            let (x, y) = if how & 2 != 0 { edit::selection(h) } else { (0, edit::length(h)) };
            fill(&ends(edit::part(h, x, y), how & 1 != 0), b as usize, room as usize, page == 1200)
        }
        0x45f => {                                                       // EM_GETTEXTLENGTHEX: how 0, code page 4
            let [how, page] = *(a as *const [u32; 2]);
            let t = ends(edit::part(h, 0, edit::length(h)), how & 1 != 0);
            (if page == 1200 { t.len() * if how & 16 != 0 { 2 } else { 1 } } else { k32::to_bytes(0, &t).len() }) as isize
        }
        0x461 => {                                                       // EM_SETTEXTEX: how 0, code page 4
            let [how, page] = *(a as *const [u32; 2]);
            let t = said(b as _, page == 1200);
            if how & 2 == 0 { edit(h, 0xb1, 0, -1); }
            edit::place(h, &t);
            if how & 1 == 0 { edit(h, 0xcd, 0, 0); }
            if how & 2 == 0 { 1 } else { t.len() as isize }
        }
        0x444 => {                                                       // EM_SETCHARFORMAT: what 4, how 8, how tall in twentieths of a point 12, the font's name 26
            // (all of it can look different, a part of it can't yet)
            if a & 3 != 0 && a & 4 == 0 { return 0 }
            let p = b as *const u8;
            let (mask, how, tall) = (*(p.add(4) as *const u32), *(p.add(8) as *const u32), *(p.add(12) as *const i32));
            let mut f = gdi::font(edit(h, WM_GETFONT, 0, 0) as usize).asked.clone();
            if mask & 0x8000_0000 != 0 { f.height = -super::look::scaled(tall * 96 / 1440); }
            if mask & 1 != 0 { f.weight = if how & 1 != 0 { 700 } else { 400 }; }
            if mask & 2 != 0 { f.italic = how & 2 != 0; }
            if mask & 0x2000_0000 != 0 { f.name = if own && *(p as *const u32) == 60 { narrow(p.add(26)) } else { wide(p.add(26) as _) }; }
            edit(h, WM_SETFONT, gdi::make_font(f), 0);
            1
        }
        0x43a => { let n = *(b as *const u32); std::ptr::write_bytes((b as *mut u8).add(4), 0, (n as usize).clamp(4, 200) - 4); 0 } // EM_GETCHARFORMAT: nothing that's the same is known
        0x43d | 0x447 => 0,                                             // EM_GETPARAFORMAT, EM_SETPARAFORMAT
        0x45b => 1,                                                      // EM_AUTOURLDETECT: no, links aren't found here
        0x43c | 0x446 | 0x448 => 0,                                      // EM_GETOLEINTERFACE, EM_SETOLECALLBACK, EM_SETTARGETDEVICE: none
        0x452 => if a == 0 { edit(h, 0xcd, 0, 0); 0 } else { 100 },      // EM_SETUNDOLIMIT
        0x45a => 2 | 8 | 32,                                             // EM_GETTEXTMODE
        0x4dd => { *(b as *mut [i32; 2]) = edit::scrolled(h); 1 }        // EM_GETSCROLLPOS
        0x4de => { let [x, y] = *(b as *const [i32; 2]); edit::scroll_to(h, x, y); 1 }
        WM_USER..=0x7fff => msg::DefWindowProcW(h, m, a, b),
        _ => edit(h, m, a, b),
    };
    // Another part is selected: who asked for it is told. SELCHANGE: who, its number, what 16, from 24, to 28, what kind 32.
    let new = edit::selection(h);
    if ALL.with(h, |r| std::mem::replace(&mut r.seen, new) != new && r.asked & 0x80000 != 0) == Some(true) {
        let (parent, id) = w(h, |w| (w.parent, w.id)).unwrap_or_default();
        let n: [u64; 5] = [h as u64, id as u64, 1794, new.0 as u64 | (new.1 as u64) << 32, if new.0 == new.1 { 0 } else { 1 }];
        msg::send(parent, WM_NOTIFY, id, n.as_ptr() as isize);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_out_of_rtf_and_back() {
        let t = plain(br"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0 Arial;}}{\colortbl ;\red255\green0\blue0;}{\*\generator Nobody;}\uc1\pard\b Licence\b0\par Caf\'e9 \u8364? \{it's\} a\tab b\line\u-10179?\u-8704?{\info hidden}end\par}rest");
        assert_eq!(t, "Licence\r\nCaf\u{e9} \u{20ac} {it's} a\tb\r\n\u{1f600}end\r\n");
        let w = crate::win::w("a{b}\\ \u{e9}\r\nc");
        assert_eq!(crate::win::w(&plain(&rtf(&w))), w);
    }
}
