//! What a program carries with it: pictures, texts, menus and dialogs (its resources), and icons and pointers made from them.

use std::{collections::HashMap, sync::{Arc, Mutex}};

use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

use super::{desk, look, us, w, Named};
use crate::{gdi::{self, draw::{swap, Bits, Ink, Surf}, region::{self, Rect}, Obj}, k32, path, pe, win::*};

pub const MENU: u16 = 4; pub const DIALOG: u16 = 5; pub const KEYS: u16 = 9;

unsafe fn two(p: usize) -> u16 { (p as *const u16).read_unaligned() }
unsafe fn four(p: usize) -> u32 { (p as *const u32).read_unaligned() }

fn base_of(m: usize) -> usize { let m = m & !3; if m == 0 { pe::MODULES.lock().unwrap().iter().find(|m| !m.dll).map_or(0, |m| m.base) } else { m } }
/// Program files that are only looked at.
static LOOKED_AT: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// Where a module's resources begin.
unsafe fn root(m: usize) -> Option<(usize, usize)> {
    let b = base_of(m);
    if !pe::MODULES.lock().unwrap().iter().any(|x| x.base == b) && !LOOKED_AT.lock().unwrap().contains(&b) { return None }
    let o = b + four(b + 0x3c) as usize + 24;
    // (a 32 bit program's head is 16 bytes shorter)
    let list = o + if two(o) == 0x10b { 96 } else { 112 };
    let at = four(list + 16) as usize;
    (at != 0 && four(list - 4) > 2).then_some((b, b + at))
}
/// Each entry of a list of them: its name and what it leads to.
unsafe fn entries(root: usize, at: usize) -> Vec<(Named, usize, bool)> {
    let n = two(at + 12) as usize + two(at + 14) as usize;
    (0..n.min(20000)).map(|i| {
        let (k, v) = (four(at + 16 + i * 8), four(at + 20 + i * 8));
        let name = if k >> 31 != 0 { let p = root + (k & 0x7fff_ffff) as usize; let n = two(p) as usize; Named::Text(String::from_utf16_lossy(&(0..n).map(|i| two(p + 2 + i * 2)).collect::<Vec<_>>())) } else { Named::Id(k as u16) };
        (name, root + (v & 0x7fff_ffff) as usize, v >> 31 != 0)
    }).collect()
}
fn same(a: &Named, b: &Named) -> bool { match (a, b) { (Named::Text(a), Named::Text(b)) => a.eq_ignore_ascii_case(b), (a, b) => a == b } }
/// Where the note on a resource is. Of several languages, English.
unsafe fn note(m: usize, kind: &Named, name: &Named) -> Option<usize> {
    let (_, root) = root(m)?;
    let k = entries(root, root).into_iter().find(|e| same(&e.0, kind) && e.2)?;
    let n = entries(root, k.1).into_iter().find(|e| same(&e.0, name))?;
    if !n.2 { return Some(n.1) }
    let l = entries(root, n.1);
    l.iter().find(|e| e.0 == Named::Id(0x409)).or_else(|| l.iter().find(|e| matches!(e.0, Named::Id(n) if n & 0x3ff == 9 || n == 0))).or(l.first()).map(|e| e.1)
}
/// A resource's bytes, which stay where they are.
pub fn find_res(m: usize, kind: &Named, name: &Named) -> Option<&'static [u8]> { unsafe { let n = note(m, kind, name)?; Some(std::slice::from_raw_parts((base_of(m) + four(n) as usize) as *const u8, four(n + 4) as usize)) } }
pub fn manifest() -> String { [1, 2].iter().find_map(|i| find_res(0, &Named::Id(24), &Named::Id(*i))).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default() }
pub fn string(m: usize, id: u32) -> Option<&'static [u16]> {
    let b = find_res(m, &Named::Id(6), &Named::Id((id >> 4) as u16 + 1))?;
    let mut at = 0;
    for _ in 0..id & 15 { at += 2 + u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize * 2; }
    let n = u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]) as usize;
    (n > 0 && at + 2 + n * 2 <= b.len()).then(|| unsafe { std::slice::from_raw_parts(b.as_ptr().add(at + 2) as *const u16, n) })
}

// ---- icons and pointers
/// A picture whose colors are made weaker by how see-through it is. `from`: where it was taken from, to take a better one for another size.
#[derive(Clone)]
pub struct Pic { pub bits: Arc<Bits>, pub x: i32, pub y: i32, pointer: bool, from: Option<(usize, Named)>, std: u16 }
static PICS: Mutex<Option<(usize, HashMap<usize, Pic>)>> = Mutex::new(None);
fn add(p: Pic) -> usize { let mut a = PICS.lock().unwrap(); let (n, m) = a.get_or_insert_with(|| (0x0200_0000, HashMap::new())); *n += 4; m.insert(*n, p); *n }
/// An icon out of a picture that's ready.
pub fn from_bits(b: Arc<Bits>) -> usize { add(Pic { bits: b, x: 0, y: 0, pointer: false, from: None, std: 0 }) }
/// Standard pointers and icons are known by their number.
const POINTERS: usize = 0x0103_0000;
const ICONS: usize = 0x0104_0000;
pub fn standard_cursor(n: u16) -> usize { POINTERS + n as usize }
pub fn pic(h: usize) -> Option<Pic> {
    if (ICONS..ICONS + 0x10000).contains(&h) { let n = (h - ICONS) as u16; let bits = Arc::new(drawn(n, look::scaled(32))); return Some(Pic { bits, x: 0, y: 0, pointer: false, from: None, std: n }) }
    PICS.lock().unwrap().as_ref()?.1.get(&h).cloned()
}
pub fn cursor_for(h: usize) -> desk::Cursor {
    if h == 0 { return desk::Cursor::None }
    if (POINTERS..POINTERS + 0x10000).contains(&h) {
        return desk::Cursor::Named(match h - POINTERS { 32513 => Shape::Text, 32514 => Shape::Wait, 32515 => Shape::Crosshair, 32516 => Shape::NResize, 32642 => Shape::NwseResize, 32643 => Shape::NeswResize, 32644 => Shape::EwResize, 32645 => Shape::NsResize, 32646 => Shape::AllScroll, 32648 => Shape::NotAllowed, 32649 => Shape::Pointer, 32650 => Shape::Progress, 32651 => Shape::Help, _ => Shape::Default })
    }
    match pic(h) { Some(p) => desk::Cursor::Picture(p.bits.clone(), p.x, p.y), None => desk::Cursor::Named(Shape::Default) }
}

/// The icons Windows has for everybody, in the desktop's way.
fn drawn(n: u16, size: i32) -> Bits {
    let b = Arc::new(Bits::screen(size, size));
    let s = Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None };
    let (k, l) = (size as f64 / 32.0, look::look());
    let p = |v: &[(f64, f64)]| vec![v.iter().map(|p| (p.0 * k, p.1 * k)).collect::<Vec<_>>()];
    // (drawn in one color on another, so that how much is covered can be read from it)
    let (back, mark, line) = match n { 32513 => (0xc42b1c, 0xffffff, true), 32515 => (0xf9a825, 0x1b0b02, true), 32514 | 32516 | 32518 => (l.accent, l.on_accent, true), _ => (0x4a90d9, 0xffffff, false) };
    let cover = Arc::new(Bits::screen(size, size));
    let c = Surf { bits: cover.clone(), ..s.clone() };
    let body = |s: &Surf, v: u32| if n == 32515 { s.shape(&super::super::gdi::draw::outline(&p(&[(16.0, 5.0), (28.0, 26.0), (4.0, 26.0)]), true, 4.0 * k, true), true, true, &Ink::Solid(v), 13); s.shape(&p(&[(16.0, 5.0), (28.0, 26.0), (4.0, 26.0)]), true, true, &Ink::Solid(v), 13) } else if n == 32518 { s.shape(&p(&[(16.0, 2.0), (28.0, 6.5), (28.0, 15.0), (25.5, 21.5), (21.0, 26.5), (16.0, 30.0), (11.0, 26.5), (6.5, 21.5), (4.0, 15.0), (4.0, 6.5)]), true, true, &Ink::Solid(v), 13) } else if line { s.round(Rect::size(size, size).inner((1.0 * k) as i32, (1.0 * k) as i32), 99999.0, Some(v), None) } else { s.round(Rect::size(size, size).inner((2.0 * k) as i32, (2.0 * k) as i32), 7.0 * k as f32, Some(v), None) };
    s.solid(b.rect(), back);
    body(&c, 0xff);
    match n {
        32513 => { s.stroke(&p(&[(11.0, 11.0), (21.0, 21.0)]), false, 2.6 * k, mark, 13); s.stroke(&p(&[(21.0, 11.0), (11.0, 21.0)]), false, 2.6 * k, mark, 13); }
        32515 => { s.stroke(&p(&[(16.0, 11.5), (16.0, 18.5)]), false, 2.6 * k, mark, 13); s.stroke(&p(&[(16.0, 23.0), (16.0, 23.01)]), false, 3.0 * k, mark, 13); }
        32514 => { s.stroke(&p(&[(12.0, 12.5), (12.6, 10.4), (14.2, 9.0), (16.2, 8.6), (18.4, 9.2), (19.8, 10.9), (19.9, 13.0), (18.8, 14.8), (16.9, 16.2), (16.0, 17.6), (16.0, 19.0)]), false, 2.4 * k, mark, 13); s.stroke(&p(&[(16.0, 23.4), (16.0, 23.41)]), false, 3.0 * k, mark, 13); }
        32518 => s.stroke(&p(&[(10.5, 16.0), (14.5, 20.0), (21.5, 12.0)]), false, 2.6 * k, mark, 13),
        32516 => { s.stroke(&p(&[(16.0, 14.5), (16.0, 23.0)]), false, 2.6 * k, mark, 13); s.stroke(&p(&[(16.0, 9.6), (16.0, 9.61)]), false, 3.0 * k, mark, 13); }
        _ => { s.stroke(&p(&[(8.0, 11.0), (24.0, 11.0)]), false, 2.0 * k, mark, 13); s.stroke(&vec![p(&[(9.0, 7.5), (23.0, 7.5), (23.0, 24.0), (9.0, 24.0)]).remove(0)], true, 1.6 * k, mark, 13); }
    }
    let o = Bits::screen(size, size);
    for y in 0..size { for x in 0..size { let a = cover.get(x, y) & 0xff; let v = b.get(x, y); let f = |s: u32| (v >> s & 255) * a / 255; o.set(x, y, a << 24 | f(16) << 16 | f(8) << 8 | f(0)); } }
    o
}

/// One picture of an icon: a PNG, or a bitmap with a mask below it.
pub fn picture(d: &[u8]) -> Option<Bits> {
    if d.starts_with(b"\x89PNG") {
        let mut dec = png::Decoder::new(d);
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
        let mut r = dec.read_info().ok()?;
        let mut v = vec![0; r.output_buffer_size()];
        let i = r.next_frame(&mut v).ok()?;
        let n = i.color_type.samples();
        let b = Bits::screen(i.width as i32, i.height as i32);
        for y in 0..i.height as usize { for x in 0..i.width as usize { let p = &v[y * i.line_size + x * n..]; let (r, g, bl, a) = match n { 1 => (p[0], p[0], p[0], 255), 2 => (p[0], p[0], p[0], p[1]), 3 => (p[0], p[1], p[2], 255), _ => (p[0], p[1], p[2], p[3]) }; let f = |c: u8| c as u32 * a as u32 / 255; b.set(x as i32, y as i32, (a as u32) << 24 | f(r) << 16 | f(g) << 8 | f(bl)); } }
        return Some(b)
    }
    if d.len() < 40 { return None }
    unsafe {
        let i = gdi::info(d.as_ptr())?;
        let h = i.h / 2;
        let row = gdi::draw::stride(i.w, i.bpp);
        if h == 0 || d.len() < i.len + row * h as usize { return None }
        let color = Bits::theirs(d.as_ptr() as usize + i.len, i.w, h, i.bpp, false, i.colors.clone());
        let at = i.len + row * h as usize;
        let mask = (d.len() >= at + gdi::draw::stride(i.w, 1) * h as usize).then(|| Bits::theirs(d.as_ptr() as usize + at, i.w, h, 1, false, Vec::new()));
        Some(joined(&color, mask.as_ref(), i.bpp == 32))
    }
}
/// Colors and a mask made one see-through picture.
fn joined(color: &Bits, mask: Option<&Bits>, maybe_own: bool) -> Bits {
    let b = Bits::screen(color.w, color.h);
    let own = maybe_own && color.bpp == 32 && (0..color.h).any(|y| (0..color.w).any(|x| color.get(x, y) >> 24 != 0));
    for y in 0..color.h { for x in 0..color.w {
        let v = color.get(x, y);
        let a = if own { v >> 24 } else if mask.is_some_and(|m| x < m.w && y < m.h && m.get(x, y) & 0xffffff != 0) { 0 } else { 255 };
        let f = |s: u32| (v >> s & 255) * a / 255;
        b.set(x, y, a << 24 | f(16) << 16 | f(8) << 8 | f(0));
    } }
    b
}
/// Which of several sizes is best for one that's wanted: the same, or the next bigger, with the most colors.
fn best(all: &[(i32, u32, u32)], want: i32) -> Option<u32> { all.iter().max_by_key(|a| (if a.0 >= want { 100_000 - a.0 } else { a.0 }, a.1)).map(|a| a.2) }
fn from_group(m: usize, name: &Named, size: i32, pointer: bool) -> Option<Pic> {
    let g = find_res(m, &Named::Id(if pointer { 12 } else { 14 }), name)?;
    let s = |o: usize| g.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let all: Vec<(i32, u32, u32)> = (0..s(4) as usize).map(|i| { let o = 6 + i * 14; (if pointer { s(o) as i32 } else { match g.get(o) { Some(0) | None => 256, Some(n) => *n as i32 } }, s(o + 6) as u32, s(o + 12) as u32) }).collect();
    let id = best(&all, size)?;
    let d = find_res(m, &Named::Id(if pointer { 1 } else { 3 }), &Named::Id(id as u16))?;
    let (x, y, d) = if pointer { (i16::from_le_bytes([*d.first()?, *d.get(1)?]) as i32, i16::from_le_bytes([*d.get(2)?, *d.get(3)?]) as i32, &d[4..]) } else { (0, 0, d) };
    Some(Pic { bits: Arc::new(picture(d)?), x, y, pointer, from: Some((m, name.clone())), std: 0 })
}
fn from_file(f: &str, size: i32, pointer: bool) -> Option<Pic> {
    let d = std::fs::read(path::real(f)).ok()?;
    let s = |o: usize| d.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as u32);
    let all: Vec<(i32, u32, u32)> = (0..s(4) as usize).map(|i| { let o = 6 + i * 16; (match d.get(o) { Some(0) | None => 256, Some(n) => *n as i32 }, s(o + 6), o as u32) }).collect();
    let o = best(&all, size)? as usize;
    let (n, at) = ((s(o + 8) | s(o + 10) << 16) as usize, (s(o + 12) | s(o + 14) << 16) as usize);
    Some(Pic { bits: Arc::new(picture(d.get(at..at.checked_add(n)?)?)?), x: if pointer { s(o + 4) as i32 } else { 0 }, y: if pointer { s(o + 6) as i32 } else { 0 }, pointer, from: None, std: 0 })
}
fn resized(p: &Pic, cx: i32, cy: i32) -> Pic {
    if p.bits.w == cx && p.bits.h == cy { return p.clone() }
    let b = Arc::new(Bits::screen(cx, cy));
    Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None }.copy(b.rect(), &p.bits, p.bits.rect(), 0xcc, &Ink::None, None, true);
    Pic { bits: b, x: p.x * cx / p.bits.w, y: p.y * cy / p.bits.h, ..p.clone() }
}
/// An icon as good as it can be at a size.
pub fn at_size(h: usize, n: i32) -> Option<Pic> {
    let p = pic(h)?;
    if p.std != 0 { return Some(Pic { bits: Arc::new(drawn(p.std, n)), ..p }) }
    if let (Some((m, name)), true) = (&p.from, p.bits.w != n) { if let Some(q) = from_group(*m, name, n, p.pointer) { return Some(resized(&q, n, n)) } }
    Some(resized(&p, n, n))
}
pub fn draw_icon(s: &Surf, h: usize, r: Rect) { if let Some(p) = at_size(h, r.w().max(1)) { s.blend(r, &p.bits, p.bits.rect(), 255, true); } }

fn load_pic(m: usize, name: Named, mut cx: i32, mut cy: i32, pointer: bool, flags: u32, file: bool) -> usize {
    let usual = look::scaled(32);
    if m == 0 && !file { if let Named::Id(n @ 32512..=32700) = name { return if pointer { POINTERS } else { ICONS } + n as usize } }
    if cx == 0 && flags & 0x40 != 0 { cx = usual; cy = usual; }
    let want = if cx == 0 { if pointer { 32 } else { usual } } else { cx };
    let p = if file { match &name { Named::Text(t) => from_file(t, want, pointer), _ => None } } else { from_group(m, &name, want, pointer) };
    let Some(mut p) = p else { set_error(1814); return 0 };
    if cx != 0 && (cx, cy) != (p.bits.w, p.bits.h) { p = resized(&p, cx, if cy == 0 { cx } else { cy }); } else if cx == 0 && !pointer && !file && p.bits.w != usual { p = resized(&p, usual, usual); }
    add(p)
}
/// The checks Windows had as one picture (OBM_CHECKBOXES): four beside each other, boxes, rings, and boxes half full. Programs measure it to know how big one is.
fn checks() -> usize {
    let z = look::scaled(13);
    let b = Arc::new(Bits::screen(z * 4, z * 3));
    let s = Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None };
    s.solid(b.rect(), look::look().page);
    for i in 0..4 { let c = |row: i32| Rect::new(i * z, row * z, (i + 1) * z, (row + 1) * z).inner(1, 1); let (on, off) = (i & 1 != 0, i > 1); super::button::tick(&s, c(0), on as u32, off); super::button::ring(&s, c(1), on, off); super::button::tick(&s, c(2), on as u32 * 2, off); }
    gdi::give(Obj::Bitmap(b))
}
fn load_bitmap(m: usize, name: &Named, cx: i32, cy: i32, flags: u32, file: bool) -> usize {
    if m == 0 && !file && *name == Named::Id(32759) { return checks() }
    let whole;
    let d: &[u8] = if file { let Named::Text(t) = name else { return 0 }; let Ok(v) = std::fs::read(path::real(t)) else { set_error(err::NOT_FOUND); return 0 }; if v.get(..2) != Some(b"BM") || v.len() < 54 { return 0 } whole = v; &whole } else { let Some(d) = find_res(m, &Named::Id(2), name) else { set_error(1814); return 0 }; d };
    unsafe {
        let head = if file { 14 } else { 0 };
        let Some(i) = gdi::info(d.as_ptr().add(head)) else { return 0 };
        let at = if file { four(d.as_ptr() as usize + 10) as usize } else { i.len };
        let Some(b) = i.bits(d.as_ptr() as usize + at) else { return 0 };
        let (w, h) = (if cx == 0 { b.w } else { cx }, if cy == 0 { b.h } else { cy });
        let bw = b.bpp == 1 && { let c = b.colors.lock().unwrap(); c.first() == Some(&0) && c.get(1) == Some(&0xffffff) };
        let n = Arc::new(if flags & 0x2000 != 0 { Bits::shared(w, h, if b.bpp <= 8 { b.bpp } else { b.bpp.max(24) }, false, b.colors.lock().unwrap().clone()) } else if bw { Bits::new(w, h, 1, true, Vec::new(), false) } else { Bits::screen(w, h) });
        Surf { clip: region::of(n.rect()), bits: n.clone(), x: 0, y: 0, seen: None }.copy(n.rect(), &b, b.rect(), 0xcc, &Ink::None, None, (w, h) != (b.w, b.h));
        // (grays that stand for the colors of Windows, or the first one for none)
        if flags & 0x1000 != 0 { for y in 0..n.h { for x in 0..n.w { let v = match n.get(x, y) & 0xffffff { 0x808080 => swap(look::sys(16)), 0xc0c0c0 => swap(look::sys(15)), 0xdfdfdf => swap(look::sys(22)), _ => continue }; n.set(x, y, v); } } }
        if flags & 0x20 != 0 { let c = n.get(0, 0); for y in 0..n.h { for x in 0..n.w { if n.get(x, y) == c { n.set(x, y, swap(look::sys(5))); } } } }
        gdi::give(Obj::Bitmap(n))
    }
}
fn load_image(m: usize, name: Named, kind: u32, cx: i32, cy: i32, f: u32) -> usize { let file = f & 0x10 != 0; match kind { 0 => load_bitmap(m, &name, cx, cy, f, file), _ => load_pic(m, name, cx, cy, kind == 2, f, file) } }

/// The icon a window goes by: its own, its class's, or the program's first.
pub fn icon_of(h: usize, small: bool) -> usize {
    let i = w(h, |w| if small { [w.icon[0], w.class.small, w.icon[1], w.class.icon] } else { [w.icon[1], w.class.icon, w.icon[0], w.class.small] }).unwrap_or_default().into_iter().find(|i| *i != 0).unwrap_or(0);
    if i != 0 { i } else { program_icon().map_or(0, |n| load_pic(0, n, 0, 0, false, 0, false)) }
}
fn program_icon() -> Option<Named> { unsafe { let (_, r) = root(0)?; let k = entries(r, r).into_iter().find(|e| e.0 == Named::Id(14))?; entries(r, k.1).into_iter().next().map(|e| e.0) } }

/// What a program says it is (its version's FileDescription, which Windows' own bar shows too), or else its file's name.
pub fn called() -> String {
    let f = &crate::run::about().file;
    let said = unsafe {
        version(&f.to_string_lossy()).and_then(|v| {
            let all = asked(v.as_ptr(), "VarFileInfo\\Translation").filter(|a| a.1 >= 4).map(|a| format!("{:04x}{:04x}", two(a.0), two(a.0 + 2)));
            all.into_iter().chain(["040904b0".into(), "040904e4".into(), "000004b0".into()]).find_map(|l: String| asked(v.as_ptr(), &format!("StringFileInfo\\{l}\\FileDescription")).map(|a| wide(a.0 as _)))
        })
    };
    let clean = |t: String| t.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string();
    said.map(clean).filter(|t| !t.is_empty() && t.chars().count() <= 60).unwrap_or_else(|| f.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}
/// The desktop finds a program's icon and name by its id. For one that isn't installed they're put down here, once, before its first window is there and
/// without putting it in Start: the icon among the person's own ones by that id, and an entry that says what it's called.
pub fn icon_changed(h: usize) {
    if !desk::there() || !desk::OWN_ID.load(std::sync::atomic::Ordering::SeqCst) { return }
    static DONE: Mutex<usize> = Mutex::new(0);
    let i = icon_of(h, false);
    if i == 0 || !us(|u| u.wins.get(&h).is_some_and(|w| w.top.is_some() && w.owner == 0)) || std::mem::replace(&mut *DONE.lock().unwrap(), i) != 0 { return }
    let home = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    let id = desk::app_id();
    let mut any = false;
    // (at last, for one that has none of the usual sizes: what it has, made that big)
    for (n, made) in [(256, false), (128, false), (64, false), (48, false), (32, false), (16, false), (48, true)] {
        let to = home.join(format!("icons/hicolor/{n}x{n}/apps/{id}.png"));
        if to.exists() || made && any { any = true; continue }
        let Some(p) = pic(i).and_then(|p| match &p.from { Some((m, name)) => from_group(*m, name, n, false), None => Some(p.clone()) }) else { continue };
        // (only the sizes it really has: the desktop makes the others out of those)
        let p = if made { resized(&p, n, n) } else { p };
        if p.bits.w != n || p.bits.h != n { continue }
        let _ = std::fs::create_dir_all(to.parent().unwrap());
        // (never half of one: it may be looked at right now)
        let part = to.with_extension(format!("part{}", std::process::id()));
        if !written(&p.bits, &part) || std::fs::rename(&part, &to).is_err() { let _ = std::fs::remove_file(&part); } else { any = true; }
    }
    let entry = home.join(format!("applications/{id}.desktop"));
    if entry.exists() { return }
    let _ = std::fs::create_dir_all(entry.parent().unwrap());
    let _ = std::fs::write(entry, format!("[Desktop Entry]\nType=Application\nName={}\nExec=brackhorn-exe \"{}\"\nIcon={id}\nNoDisplay=true\n", called().replace('\\', "/"), crate::run::about().file.display().to_string().replace(['"', '\\', '$', '`', '%'], "")));
}
/// An icon as D-Bus wants it: in each size it has, how wide, how high, and its dots, see-through first and not made weaker by it.
pub fn dots(i: usize) -> Vec<(i32, i32, Vec<u8>)> {
    let Some(p) = pic(i) else { return Vec::new() };
    let mut all: Vec<Arc<Bits>> = match &p.from { Some((m, name)) => [16, 32, 48, 64].iter().filter_map(|n| from_group(*m, name, *n, false)).map(|p| p.bits).collect(), None => vec![p.bits.clone()] };
    if all.is_empty() { all.push(p.bits.clone()); }
    all.sort_by_key(|b| b.w);
    all.dedup_by_key(|b| b.w);
    all.iter().map(|b| { let mut v = Vec::with_capacity((b.w * b.h * 4) as usize); for y in 0..b.h { for x in 0..b.w { let p = b.get(x, y); let a = p >> 24; let f = |s: u32| if a == 0 { 0 } else { ((p >> s & 255) * 255 / a).min(255) as u8 }; v.extend([a as u8, f(16), f(8), f(0)]); } } (b.w, b.h, v) }).collect()
}
fn written(b: &Bits, to: &std::path::Path) -> bool {
    let Ok(f) = std::fs::File::create(to) else { return false };
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), b.w as u32, b.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut v = Vec::with_capacity((b.w * b.h * 4) as usize);
    for y in 0..b.h { for x in 0..b.w { let p = b.get(x, y); let a = p >> 24; let f = |s: u32| if a == 0 { 0 } else { ((p >> s & 255) * 255 / a).min(255) as u8 }; v.extend([f(16), f(8), f(0), a as u8]); } }
    e.write_header().and_then(|mut w| w.write_image_data(&v)).is_ok()
}

/// Looks at a program file that isn't running: its memory is only there for as long as that takes.
fn looking<T>(from: &std::path::Path, f: impl FnOnce(usize) -> Option<T>) -> Option<T> {
    let v = pe::looked_at(from)?;
    let m = v.as_ptr() as usize;
    LOOKED_AT.lock().unwrap().push(m);
    let r = f(m);
    LOOKED_AT.lock().unwrap().retain(|x| *x != m);
    r
}
fn groups(m: usize) -> Vec<Named> { unsafe { let Some((_, r)) = root(m) else { return Vec::new() }; let Some(k) = entries(r, r).into_iter().find(|e| e.0 == Named::Id(14)) else { return Vec::new() }; entries(r, k.1).into_iter().map(|e| e.0).collect() } }
fn is_ico(f: &std::path::Path) -> bool { f.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico")) }
/// How many icons a file has.
pub fn pictures_in(f: &std::path::Path) -> usize { if is_ico(f) { f.is_file() as usize } else { looking(f, |m| Some(groups(m).len())).unwrap_or(0) } }
/// One of them at a size: the n-th, or below 0 the one with that number.
pub fn picture_of(f: &std::path::Path, n: i32, size: i32) -> Option<Arc<Bits>> {
    let p = if is_ico(f) { from_file(&path::show(f), size, false) } else { looking(f, |m| { let name = if n < 0 { Named::Id(-n as u16) } else { groups(m).into_iter().nth(n as usize)? }; from_group(m, &name, size, false) }) }?;
    Some(resized(&p, size, size).bits)
}

unsafe fn note_data(n: usize) -> Option<(usize, usize)> { let b = pe::module_at(n)?.0; Some((b + four(n) as usize, four(n + 4) as usize)) }
unsafe fn make_icon(d: &[u8], icon: bool, cx: i32, cy: i32) -> usize {
    let (x, y, d) = if icon || d.len() < 4 { (0, 0, d) } else { (i16::from_le_bytes([d[0], d[1]]) as i32, i16::from_le_bytes([d[2], d[3]]) as i32, &d[4..]) };
    let Some(b) = picture(d) else { return 0 };
    let p = Pic { bits: Arc::new(b), x, y, pointer: !icon, from: None, std: 0 };
    add(if cx > 0 && cy > 0 { resized(&p, cx, cy) } else { p })
}
unsafe fn each_name(m: usize, kind: Named, f: usize, with: isize, wide_ones: bool) -> i32 {
    let Some((_, r)) = root(m) else { return 0 };
    let Some(k) = entries(r, r).into_iter().find(|e| same(&e.0, &kind)) else { return 0 };
    let call: extern "win64" fn(usize, usize, usize, isize) -> i32 = std::mem::transmute(f);
    let p = |n: &Named| match n { Named::Id(i) => *i as usize, Named::Text(t) => if wide_ones { keep_w(t) as usize } else { keep_a(t) as usize }, Named::None => 0 };
    for e in entries(r, k.1) { if call(m, p(&kind), p(&e.0), with) == 0 { return 0 } }
    1
}

win! {
    fn FindResourceW(m: usize, name: *const u16, kind: *const u16) -> usize { note(m, &Named::w(kind), &Named::w(name)).unwrap_or_else(|| { set_error(1814); 0 }) }
    fn FindResourceA(m: usize, name: *const u8, kind: *const u8) -> usize { note(m, &Named::a(kind), &Named::a(name)).unwrap_or_else(|| { set_error(1814); 0 }) }
    fn FindResourceExW(m: usize, kind: *const u16, name: *const u16, lang: u16) -> usize { FindResourceW(m, name, kind) }
    fn FindResourceExA(m: usize, kind: *const u8, name: *const u8, lang: u16) -> usize { FindResourceA(m, name, kind) }
    fn LoadResource(m: usize, n: usize) -> usize { if n == 0 { return 0 } note_data(n).map_or(0, |d| d.0) }
    fn LockResource(p: usize) -> usize { p }
    fn FreeResource(p: usize) -> i32 { 0 }
    fn SizeofResource(m: usize, n: usize) -> u32 { if n == 0 { return 0 } note_data(n).map_or(0, |d| d.1 as u32) }
    fn EnumResourceNamesW(m: usize, k: *const u16, f: Back, with: isize) -> i32 { each_name(m, Named::w(k), f, with, true) }
    fn EnumResourceNamesA(m: usize, k: *const u8, f: Back, with: isize) -> i32 { each_name(m, Named::a(k), f, with, false) }
    fn LoadStringW(m: usize, id: u32, to: *mut u16, n: i32) -> i32 { let Some(t) = string(m, id) else { if n > 0 { *to = 0; } return 0 }; if n == 0 { *(to as *mut usize) = t.as_ptr() as usize; return t.len() as i32 } super::convert::put_most(t, to, n as usize, true) as i32 }
    fn LoadStringA(m: usize, id: u32, to: *mut u8, n: i32) -> i32 { if n <= 0 { return 0 } *to = 0; let Some(t) = string(m, id) else { return 0 }; super::convert::put_most(String::from_utf16_lossy(t).as_bytes(), to, n as usize, true) as i32 }
    fn LoadIconW(m: usize, n: *const u16) -> usize { load_pic(m, Named::w(n), 0, 0, false, 0, false) }
    fn LoadIconA(m: usize, n: *const u8) -> usize { load_pic(m, Named::a(n), 0, 0, false, 0, false) }
    fn LoadCursorW(m: usize, n: *const u16) -> usize { load_pic(m, Named::w(n), 0, 0, true, 0, false) }
    fn LoadCursorA(m: usize, n: *const u8) -> usize { load_pic(m, Named::a(n), 0, 0, true, 0, false) }
    fn LoadCursorFromFileW(n: *const u16) -> usize { load_pic(0, Named::w(n), 0, 0, true, 0, true) }
    fn LoadBitmapW(m: usize, n: *const u16) -> usize { load_bitmap(m, &Named::w(n), 0, 0, 0, false) }
    fn LoadBitmapA(m: usize, n: *const u8) -> usize { load_bitmap(m, &Named::a(n), 0, 0, 0, false) }
    fn LoadImageW(m: usize, n: *const u16, k: u32, cx: i32, cy: i32, f: u32) -> usize { load_image(m, Named::w(n), k, cx, cy, f) }
    fn LoadImageA(m: usize, n: *const u8, k: u32, cx: i32, cy: i32, f: u32) -> usize { load_image(m, Named::a(n), k, cx, cy, f) }
    fn LoadIconMetric(m: usize, n: *const u16, k: i32, to: *mut usize) -> i32 { let z = look::scaled(if k == 0 { 16 } else { 32 }); *to = load_pic(m, Named::w(n), z, z, false, 0, false); if *to != 0 { 0 } else { 0x8007_0716u32 as i32 } }
    fn LoadIconWithScaleDown(m: usize, n: *const u16, cx: i32, cy: i32, to: *mut usize) -> i32 { *to = load_pic(m, Named::w(n), cx, cy, false, 0, false); if *to != 0 { 0 } else { 0x8007_0716u32 as i32 } }
    fn CopyImage(h: usize, k: u32, cx: i32, cy: i32, f: u32) -> usize {
        if k == 0 { let Some(b) = gdi::bitmap(h) else { return 0 }; let (w, e) = (if cx == 0 { b.w } else { cx }, if cy == 0 { b.h } else { cy }); let n = Arc::new(if f & 0x2000 != 0 { Bits::shared(w, e, b.bpp, false, b.colors.lock().unwrap().clone()) } else { Bits::screen(w, e) }); Surf { clip: region::of(n.rect()), bits: n.clone(), x: 0, y: 0, seen: None }.copy(n.rect(), &b, b.rect(), 0xcc, &Ink::None, None, true); return gdi::give(Obj::Bitmap(n)) }
        match if cx == 0 { pic(h) } else { at_size(h, cx) } { Some(p) => add(p), None => if h >= POINTERS && h < ICONS { h } else { 0 } }
    }
    fn CopyIcon(h: usize) -> usize { match pic(h) { Some(p) => add(p), None => h } }
    fn DestroyIcon(h: usize) -> i32 { if let Some(a) = PICS.lock().unwrap().as_mut() { a.1.remove(&h); } 1 }
    fn DestroyCursor(h: usize) -> i32 { DestroyIcon(h) }
    fn CreateIconIndirect(p: *const u8) -> usize {
        let i = p as *const i32;
        let (icon, x, y, mask, color) = (*i != 0, *i.add(1), *i.add(2), gdi::bitmap(*(p.add(16) as *const usize)), gdi::bitmap(*(p.add(24) as *const usize)));
        let bits = match (color, mask) { (Some(c), m) => joined(&c, m.as_deref(), true), (None, Some(m)) => {
            // (black and white: what's left alone is above, what's colored is below)
            let b = Bits::screen(m.w, m.h / 2);
            for y in 0..b.h { for x in 0..b.w { let (a, c) = (m.get(x, y) & 0xffffff != 0, m.get(x, y + b.h) & 0xffffff != 0); b.set(x, y, match (a, c) { (true, false) => 0, (true, true) => 0xff00_0000, (false, false) => 0xff00_0000, (false, true) => 0xffff_ffff }); } }
            b
        } _ => return 0 };
        add(Pic { bits: Arc::new(bits), x: if icon { 0 } else { x }, y: if icon { 0 } else { y }, pointer: !icon, from: None, std: 0 })
    }
    fn GetIconInfo(h: usize, p: *mut u8) -> i32 {
        let Some(c) = pic(h) else { return 0 };
        let i = p as *mut i32;
        (*i, *i.add(1), *i.add(2)) = (!c.pointer as i32, if c.pointer { c.x } else { c.bits.w / 2 }, if c.pointer { c.y } else { c.bits.h / 2 });
        let (m, b) = (Bits::new(c.bits.w, c.bits.h, 1, true, Vec::new(), false), Bits::screen(c.bits.w, c.bits.h));
        for y in 0..b.h { for x in 0..b.w { let v = c.bits.get(x, y); let a = v >> 24; m.set(x, y, if a < 128 { 0xffffff } else { 0 }); let f = |s: u32| if a == 0 { 0 } else { ((v >> s & 255) * 255 / a).min(255) }; b.set(x, y, a << 24 | f(16) << 16 | f(8) << 8 | f(0)); } }
        *(p.add(16) as *mut usize) = gdi::give(Obj::Bitmap(Arc::new(m)));
        *(p.add(24) as *mut usize) = gdi::give(Obj::Bitmap(Arc::new(b)));
        1
    }
    fn CreateIconFromResourceEx(d: *const u8, n: u32, icon: i32, v: u32, cx: i32, cy: i32, f: u32) -> usize { make_icon(std::slice::from_raw_parts(d, n as usize), icon != 0, cx, cy) }
    fn CreateIconFromResource(d: *const u8, n: u32, icon: i32, v: u32) -> usize { make_icon(std::slice::from_raw_parts(d, n as usize), icon != 0, 0, 0) }
    fn LookupIconIdFromDirectoryEx(d: *const u8, icon: i32, cx: i32, cy: i32, f: u32) -> i32 { let s = |o: usize| two(d as usize + o); let all: Vec<(i32, u32, u32)> = (0..s(4) as usize).map(|i| { let o = 6 + i * 14; (if *d.add(o) == 0 { 256 } else { *d.add(o) as i32 }, s(o + 6) as u32, s(o + 12) as u32) }).collect(); best(&all, if cx == 0 { 32 } else { cx }).unwrap_or(0) as i32 }
    fn CreateIcon(m: usize, w: i32, h: i32, planes: u8, bpp: u8, and: *const u8, xor: *const u8) -> usize { let (a, x) = (gdi::CreateBitmap(w, h, 1, 1, and), gdi::CreateBitmap(w, h, planes as u32, bpp as u32, xor)); let (Some(m), Some(c)) = (gdi::bitmap(a), gdi::bitmap(x)) else { return 0 }; gdi::DeleteObject(a); gdi::DeleteObject(x); add(Pic { bits: Arc::new(joined(&c, Some(&m), true)), x: 0, y: 0, pointer: false, from: None, std: 0 }) }
    fn CreateCursor(m: usize, x: i32, y: i32, w: i32, h: i32, and: *const u8, xor: *const u8) -> usize { let i = CreateIcon(m, w, h, 1, 1, and, xor); if let Some(p) = PICS.lock().unwrap().as_mut().and_then(|a| a.1.get_mut(&i)) { (p.x, p.y, p.pointer) = (x, y, true); } i }
    fn DrawIconEx(d: usize, x: i32, y: i32, h: usize, cx: i32, cy: i32, step: u32, brush: usize, f: u32) -> i32 {
        let Some(p) = pic(h) else { return 0 };
        let usual = look::scaled(32);
        let cx = if cx != 0 { cx } else if f & 8 != 0 { usual } else { p.bits.w };
        let cy = if cy != 0 { cy } else if f & 8 != 0 { usual } else { p.bits.h };
        if brush != 0 { gdi::FillRect(d, &Rect::new(x, y, x + cx, y + cy), brush); }
        let p = if cx == cy { at_size(h, cx).unwrap_or(p) } else { p };
        gdi::on(d, |c, s| s.blend(Rect::new(x, y, x + cx, y + cy).moved(c.shift().x, c.shift().y), &p.bits, p.bits.rect(), 255, true))
    }
    fn DrawIcon(d: usize, x: i32, y: i32, h: usize) -> i32 { let z = look::scaled(32); DrawIconEx(d, x, y, h, z, z, 0, 0, 3) }
    fn GetFileVersionInfoSizeW(f: *const u16, z: *mut u32) -> u32 { if !z.is_null() { *z = 0; } version(&wide(f)).map_or(0, |v| v.len() as u32) }
    fn GetFileVersionInfoSizeA(f: *const u8, z: *mut u32) -> u32 { if !z.is_null() { *z = 0; } version(&narrow(f)).map_or(0, |v| v.len() as u32) }
    fn GetFileVersionInfoW(f: *const u16, h: u32, n: u32, to: *mut u8) -> i32 { let Some(v) = version(&wide(f)) else { return 0 }; std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len().min(n as usize)); 1 }
    fn GetFileVersionInfoA(f: *const u8, h: u32, n: u32, to: *mut u8) -> i32 { let Some(v) = version(&narrow(f)) else { return 0 }; std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len().min(n as usize)); 1 }
    fn VerQueryValueW(b: *const u8, q: *const u16, to: *mut usize, n: *mut u32) -> i32 { match asked(b, &wide(q)) { Some((p, k, _)) => { *to = p; if !n.is_null() { *n = k; } 1 } None => 0 } }
    fn VerQueryValueA(b: *const u8, q: *const u8, to: *mut usize, n: *mut u32) -> i32 { match asked(b, &narrow(q)) { Some((p, k, t)) => { *to = if t { keep_a(&wide(p as _)) as usize } else { p }; if !n.is_null() { *n = k; } 1 } None => 0 } }
}
/// The version a file says it has: one in memory, or any other on the disk.
pub fn version(f: &str) -> Option<Vec<u8>> {
    let p = path::real(f);
    let n = p.file_name()?.to_string_lossy().to_lowercase();
    let of = |m: usize| find_res(m, &Named::Id(16), &Named::Id(1)).map(<[u8]>::to_vec);
    let here = pe::MODULES.lock().unwrap().iter().find(|m| m.path == p || !p.is_file() && m.name.to_lowercase() == n).map(|m| m.base);
    match here { Some(b) => of(b), None => looking(&p, of) }
}
/// VS_VERSIONINFO is blocks in blocks: how long, how long its value is, whether that's a text, its name, its value, and more of them.
unsafe fn asked(b: *const u8, q: &str) -> Option<(usize, u32, bool)> {
    let mut at = b as usize;
    for part in q.split('\\').filter(|p| !p.is_empty()) {
        let (all, key) = (two(at) as usize, wide((at + 6) as _));
        let mut k = (at + 6 + (key.encode_utf16().count() + 1) * 2).next_multiple_of(4) + if at == b as usize || two(at + 4) == 0 { two(at + 2) as usize } else { two(at + 2) as usize * 2 };
        k = k.next_multiple_of(4);
        let end = at + all;
        loop { if k + 6 >= end { return None } if wide((k + 6) as _).eq_ignore_ascii_case(part) { break } let n = two(k) as usize; if n == 0 { return None } k = (k + n).next_multiple_of(4); }
        at = k;
    }
    let key = wide((at + 6) as _);
    Some(((at + 6 + (key.encode_utf16().count() + 1) * 2).next_multiple_of(4), two(at + 2) as u32, two(at + 4) == 1))
}
pub fn heap_copy(b: &[u8]) -> usize { unsafe { let p = k32::GlobalAlloc(0, b.len()); std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); p } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_read_with_their_masks() {
        // 2 x 2, 24 bits: one pixel is see-through
        let mut d = Vec::new();
        for x in [40u32, 2, 4, 1 | 24 << 16, 0, 0, 0, 0, 0, 0] { d.extend(x.to_le_bytes()); }
        d.extend([1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12, 0, 0]);
        d.extend([0x80, 0, 0, 0, 0, 0, 0, 0]);
        let p = picture(&d).unwrap();
        assert_eq!((p.w, p.h, p.get(0, 0), p.get(0, 1), p.get(1, 1)), (2, 2, 0xff090807, 0, 0xff060504));
        assert_eq!(best(&[(16, 32, 1), (48, 8, 2), (48, 32, 3), (256, 32, 4)], 32), Some(3));
        assert_eq!(best(&[(16, 32, 1), (24, 32, 2)], 32), Some(2));
    }
}
