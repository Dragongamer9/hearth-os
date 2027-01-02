//! Drawing (gdi32): device contexts and what's picked into them. Pixels are in `draw.rs`, letters in `text.rs`.

pub mod draw;
pub mod kernel;
pub mod paper;
pub mod region;
pub mod text;

use std::{collections::HashMap, sync::Arc};

use crate::{user::{self, look, Lock}, win::*};
use draw::{swap, Bits, Ink, Path, Surf};
use region::{Point, Rect, Region};

#[derive(Clone, Copy, Debug)]
pub struct Pen { pub style: u32, pub width: i32, pub color: u32 }
#[derive(Clone)]
pub enum Brush { None, Solid(u32), Hatch(u32, u32), Pattern(Arc<Bits>) }
#[derive(Clone)]
pub enum Obj { Pen(Pen), Brush(Brush), Font(Arc<text::Font>), Bitmap(Arc<Bits>), Region(Region), Palette(Vec<u32>) }

/// What a program draws on, and with what.
#[derive(Clone)]
pub struct Dc {
    pub hwnd: usize, pub whole: bool, pub only: Option<Region>, bits: Arc<Bits>, bitmap: usize, pub mem: bool,
    pen: usize, brush: usize, pub font: usize, palette: usize, pub ink: u32, pub paper: u32, pub clear: bool, rop: i32, stretch: i32, fill: i32, align: u32, extra: i32, map: i32,
    worg: Point, wext: Point, vorg: Point, vext: Point, at: Point, borg: Point, clip: Option<Region>, saved: Vec<Dc>, pen_color: u32, brush_color: u32, path: Option<Path>, drawing_path: bool,
}

pub struct Gdi { all: HashMap<usize, Obj>, dcs: HashMap<usize, Dc>, next: usize, own: HashMap<usize, usize> }
static G: Lock<Option<Gdi>> = Lock::new(None);
#[track_caller]
fn g<T>(f: impl FnOnce(&mut Gdi) -> T) -> T { let mut l = G.lock(); f(l.get_or_insert_with(|| Gdi { all: HashMap::new(), dcs: HashMap::new(), next: 0x0101_0010, own: HashMap::new() })) }

// The ones that are always there: 0x0100_0000 and on, in Windows' own order; then a brush for each of the desktop's colors.
const STOCK: usize = 0x0100_0000;
const COLORS: usize = 0x0100_0100;
pub const WHITE_BRUSH: usize = STOCK;
pub const NULL_BRUSH: usize = STOCK + 5;
const WHITE_PEN: usize = STOCK + 6;
const NULL_PEN: usize = STOCK + 8;
pub const SYSTEM_FONT: usize = STOCK + 13;
pub const GUI_FONT: usize = STOCK + 17;
const NO_BITMAP: usize = STOCK + 21;
pub fn color_brush(i: usize) -> usize { COLORS + i }

fn stock(h: usize) -> Option<Obj> {
    static FONTS: std::sync::Mutex<Vec<(usize, Arc<text::Font>)>> = std::sync::Mutex::new(Vec::new());
    if (COLORS..COLORS + 64).contains(&h) { return Some(Obj::Brush(Brush::Solid(look::sys((h - COLORS) as i32)))) }
    let gray = |v: u32| Some(Obj::Brush(Brush::Solid(v * 0x10101)));
    match h.wrapping_sub(STOCK) {
        0 => gray(255), 1 => gray(192), 2 => gray(128), 3 => gray(64), 4 => gray(0), 5 => Some(Obj::Brush(Brush::None)), 18 => gray(255),
        6 => Some(Obj::Pen(Pen { style: 0, width: 0, color: 0xffffff })), 7 | 19 => Some(Obj::Pen(Pen { style: 0, width: 0, color: 0 })), 8 => Some(Obj::Pen(Pen { style: 5, width: 0, color: 0 })),
        n @ (10..=14 | 16 | 17) => {
            let mut f = FONTS.lock().unwrap();
            if let Some(x) = f.iter().find(|x| x.0 == n) { return Some(Obj::Font(x.1.clone())) }
            let even = matches!(n, 10 | 11 | 16);
            let x = Arc::new(text::Font::new(text::Asked { height: -(look::scaled(if n == 13 { 13 } else { 12 })), weight: 400, family: if even { 0x31 } else { 0x22 }, name: if even { "Courier New" } else { "Segoe UI" }.into(), ..Default::default() }, 1.0));
            f.push((n, x.clone()));
            Some(Obj::Font(x))
        }
        15 => Some(Obj::Palette(Vec::new())),
        21 => Some(Obj::Bitmap(Arc::new(Bits::new(1, 1, 1, true, Vec::new(), false)))),
        _ => None,
    }
}

pub fn obj(h: usize) -> Option<Obj> { if (STOCK..STOCK + 0x200).contains(&h) { stock(h) } else { g(|g| g.all.get(&h).cloned()) } }
pub fn give(o: Obj) -> usize { g(|g| { g.next += 16; let h = g.next; g.all.insert(h, o); h }) }
pub fn bitmap(h: usize) -> Option<Arc<Bits>> { match obj(h)? { Obj::Bitmap(b) => Some(b), _ => None } }
pub fn region_of(h: usize) -> Option<Region> { match obj(h)? { Obj::Region(r) => Some(r), _ => None } }
pub fn set_region(h: usize, r: Region) -> i32 { let k = kind(&r); g(|g| match g.all.get_mut(&h) { Some(Obj::Region(x)) => { *x = r; k } _ => 0 }) }
fn kind(r: &[Rect]) -> i32 { match r.len() { 0 => 1, 1 => 2, _ => 3 } }
pub fn font(h: usize) -> Arc<text::Font> { match obj(h) { Some(Obj::Font(f)) => f, _ => match stock(GUI_FONT) { Some(Obj::Font(f)) => f, _ => unreachable!() } } }
/// A brush as FillRect and a window's class say it: one of the desktop's colors can be its number and one more.
pub fn brush_of(h: usize) -> Brush { let h = if h > 0 && h <= 64 { COLORS + h - 1 } else { h }; match obj(h) { Some(Obj::Brush(b)) => b, _ => Brush::None } }

impl Dc {
    fn new() -> Dc {
        let (z, one) = (Point::default(), Point { x: 1, y: 1 });
        Dc { hwnd: 0, whole: false, only: None, bits: Arc::new(Bits::new(1, 1, 1, true, Vec::new(), false)), bitmap: NO_BITMAP, mem: false, pen: STOCK + 7, brush: STOCK, font: SYSTEM_FONT, palette: STOCK + 15, ink: 0, paper: 0xffffff, clear: false, rop: 13, stretch: 1, fill: 1, align: 0, extra: 0, map: 1, worg: z, wext: one, vorg: z, vext: one, at: z, borg: z, clip: None, saved: Vec::new(), pen_color: 0, brush_color: 0xffffff, path: None, drawing_path: false }
    }
    fn x(&self, x: i32) -> i32 { if self.map == 1 && self.worg.x == 0 && self.vorg.x == 0 { x } else { ((x - self.worg.x) as f64 * self.vext.x as f64 / self.wext.x as f64).round() as i32 + self.vorg.x } }
    fn y(&self, y: i32) -> i32 { if self.map == 1 && self.worg.y == 0 && self.vorg.y == 0 { y } else { ((y - self.worg.y) as f64 * self.vext.y as f64 / self.wext.y as f64).round() as i32 + self.vorg.y } }
    fn back(&self, p: Point) -> Point { Point { x: ((p.x - self.vorg.x) as f64 * self.wext.x as f64 / self.vext.x as f64).round() as i32 + self.worg.x, y: ((p.y - self.vorg.y) as f64 * self.wext.y as f64 / self.vext.y as f64).round() as i32 + self.worg.y } }
    fn p(&self, p: Point) -> (i32, i32) { (self.x(p.x), self.y(p.y)) }
    fn f(&self, p: Point) -> (f64, f64) { let p = self.p(p); (p.0 as f64, p.1 as f64) }
    fn r(&self, r: Rect) -> Rect { Rect::new(self.x(r.l), self.y(r.t), self.x(r.r), self.y(r.b)) }
    fn ky(&self) -> f64 { if self.map == 1 { 1.0 } else { (self.vext.y as f64 / self.wext.y as f64).abs() } }
    fn kx(&self) -> f64 { if self.map == 1 { 1.0 } else { (self.vext.x as f64 / self.wext.x as f64).abs() } }
    /// Where it draws now: a window can have moved or been covered since.
    pub fn surf(&self) -> Surf {
        let mut s = if self.hwnd != 0 { user::paint::aim(self.hwnd, self.whole).unwrap_or(Surf { bits: self.bits.clone(), x: 0, y: 0, clip: Vec::new(), seen: None }) } else { Surf { clip: region::of(self.bits.rect()), bits: self.bits.clone(), x: 0, y: 0, seen: None } };
        if let Some(o) = &self.only { s.clip = region::and(&s.clip, &region::moved(o, s.x, s.y)); }
        if let Some(c) = &self.clip { s.clip = region::and(&s.clip, &region::moved(c, s.x, s.y)); }
        s
    }
    /// Where the program's (0,0) is, for what's drawn in whole pixels whatever the map mode.
    pub fn shift(&self) -> Point { Point { x: self.x(0), y: self.y(0) } }
    fn size(&self) -> Rect { if self.hwnd != 0 { user::size_of(self.hwnd, self.whole) } else if self.mem { self.bits.rect() } else { let (w, h) = look::screen(); Rect::size(w, h) } }
    fn brush_ink(&self) -> Ink { if self.brush == STOCK + 18 { Ink::Solid(swap(self.brush_color)) } else { self.ink_of(&match obj(self.brush) { Some(Obj::Brush(b)) => b, _ => Brush::None }) } }
    fn ink_of(&self, b: &Brush) -> Ink { match b { Brush::None => Ink::None, Brush::Solid(c) => Ink::Solid(swap(*c)), Brush::Hatch(k, c) => Ink::Hatch(*k, swap(*c), (!self.clear).then(|| swap(self.paper)), self.borg.x, self.borg.y), Brush::Pattern(b) => Ink::Pattern(b.clone(), self.borg.x, self.borg.y) } }
    fn the_pen(&self) -> Option<Pen> { let mut p = match obj(self.pen) { Some(Obj::Pen(p)) if p.style & 15 != 5 => p, _ => return None }; if self.pen == STOCK + 19 { p.color = self.pen_color; } p.width = (p.width as f64 * self.kx()).round() as i32; Some(p) }

    fn line(&self, s: &Surf, pts: &[(i32, i32)], closed: bool) {
        let Some(p) = self.the_pen() else { return };
        let c = swap(p.color);
        if p.width > 1 {
            let h = if p.width % 2 == 1 { 0.5 } else { 0.0 };
            return s.stroke(&vec![pts.iter().map(|p| (p.0 as f64 + h, p.1 as f64 + h)).collect()], closed, p.width as f64, c, self.rop)
        }
        let dash: &[i32] = match p.style & 15 { 1 => &[18, 6], 2 => &[3, 3], 3 => &[9, 6, 3, 6], 4 => &[9, 3, 3, 3, 3, 3], 7 => &[1, 1], _ => &[] };
        let (mut at, under) = (0, (!self.clear && !dash.is_empty()).then(|| swap(self.paper)));
        for w in pts.windows(2) { s.thin(w[0], w[1], c, self.rop, dash, &mut at, under); }
        if closed && pts.len() > 2 { s.thin(pts[pts.len() - 1], pts[0], c, self.rop, dash, &mut at, under); }
    }
    /// A round shape: filled, and its line along the inside of its box.
    fn curved(&self, s: &Surf, fill: &[(f64, f64)], edge: &[(f64, f64)], closed: bool) {
        let ink = self.brush_ink();
        if !fill.is_empty() { s.shape(&vec![fill.to_vec()], true, true, &ink, self.rop); }
        if let Some(p) = self.the_pen() { s.stroke(&vec![edge.to_vec()], closed, p.width.max(1) as f64, swap(p.color), self.rop); }
    }
    fn add(&mut self, p: Vec<(f64, f64)>) { self.path.get_or_insert_with(Vec::new).push(p) }
}

#[track_caller]
pub fn with<T>(h: usize, none: T, f: impl FnOnce(&mut Dc) -> T) -> T { let mut f = Some(f); let r = g(|g| g.dcs.get_mut(&h).map(|d| (f.take().unwrap())(d))); r.unwrap_or_else(|| { set_error(err::HANDLE); none }) }
pub fn dc(h: usize) -> Option<Dc> { let d = g(|g| g.dcs.get(&h).cloned()); if d.is_none() { set_error(err::HANDLE); } d }
/// Draws on it: nothing of the program's runs meanwhile.
pub fn on(h: usize, f: impl FnOnce(&Dc, &Surf)) -> i32 { let Some(d) = dc(h) else { return 0 }; let s = d.surf(); f(&d, &s); if d.hwnd != 0 { user::desk::stirred(); } 1 }

/// A window's device context. `only`: what BeginPaint lets through.
pub fn window_dc(hwnd: usize, whole: bool, only: Option<Region>, kept: bool) -> usize {
    if kept { if let Some(h) = g(|g| g.own.get(&hwnd).copied()) { with(h, (), |d| d.only = only); return h } }
    let (ink, paper) = look::paper(hwnd);
    let h = g(|g| { g.next += 16; let h = g.next; g.dcs.insert(h, Dc { hwnd, whole, only, ink, paper, ..Dc::new() }); h });
    if kept { g(|g| g.own.insert(hwnd, h)); }
    h
}
pub fn done_with(h: usize) { g(|g| if !g.own.values().any(|x| *x == h) { g.dcs.remove(&h); }) }
pub fn window_gone(hwnd: usize) { g(|g| { g.own.remove(&hwnd); g.dcs.retain(|_, d| d.hwnd != hwnd); }) }
/// A device context on a picture, for our own use.
pub fn memory_dc(b: Arc<Bits>) -> usize { g(|g| { g.next += 16; let h = g.next; g.dcs.insert(h, Dc { mem: true, bits: b, ..Dc::new() }); h }) }

pub fn make_font(a: text::Asked) -> usize { give(Obj::Font(Arc::new(text::Font::new(a, look::scaled(100) as f32 / 100.0)))) }
pub unsafe fn asked_w(p: *const u8) -> text::Asked { let i = |n: usize| *(p as *const i32).add(n); let b = |n: usize| *p.add(20 + n); let n: Vec<u16> = (0..32).map(|i| (p.add(28) as *const u16).add(i).read_unaligned()).take_while(|c| *c != 0).collect(); text::Asked { height: i(0), width: i(1), turn: i(2), weight: i(4), italic: b(0) != 0, under: b(1) != 0, strike: b(2) != 0, charset: b(3), rest: [b(4), b(5), b(6)], family: b(7), name: String::from_utf16_lossy(&n) } }
pub unsafe fn asked_a(p: *const u8) -> text::Asked { let mut a = asked_w([std::slice::from_raw_parts(p, 28), &[0u8; 64]].concat().as_ptr()); a.name = String::from_utf8_lossy(&(0..32).map(|i| *p.add(28 + i)).take_while(|c| *c != 0).collect::<Vec<_>>()).into_owned(); a }
/// LOGFONT as bytes, both ways of writing names.
pub fn font_bytes(a: &text::Asked, wide_ones: bool) -> Vec<u8> {
    let mut v: Vec<u8> = [a.height, a.width, a.turn, a.turn, a.weight].iter().flat_map(|i| i.to_le_bytes()).collect();
    v.extend([a.italic as u8, a.under as u8, a.strike as u8, a.charset, a.rest[0], a.rest[1], a.rest[2], a.family]);
    if wide_ones { v.extend(w(&a.name).into_iter().take(31).flat_map(u16::to_le_bytes)); v.resize(92, 0); } else { v.extend(a.name.bytes().take(31)); v.resize(60, 0); }
    v
}
unsafe fn out(v: &[u8], n: i32, to: *mut u8) -> i32 { if to.is_null() { return v.len() as i32 } let n = v.len().min(n.max(0) as usize); std::ptr::copy_nonoverlapping(v.as_ptr(), to, n); n as i32 }
unsafe fn get_object(h: usize, n: i32, to: *mut u8, wide_ones: bool) -> i32 {
    let Some(o) = obj(h) else { set_error(err::HANDLE); return 0 };
    let mut v: Vec<u8> = Vec::new();
    match o {
        Obj::Pen(p) => for x in [p.style, p.width as u32, 0, p.color] { v.extend(x.to_le_bytes()); },
        Obj::Brush(b) => { let (s, c, k) = match b { Brush::None => (1, 0, 0), Brush::Solid(c) => (0, c, 0), Brush::Hatch(k, c) => (2, c, k as u64), Brush::Pattern(_) => (3, 0, 0) }; v.extend((s as u32).to_le_bytes()); v.extend(c.to_le_bytes()); v.extend(k.to_le_bytes()); }
        Obj::Font(f) => v = font_bytes(&f.asked, wide_ones),
        Obj::Bitmap(b) => {
            let s = if b.dib { draw::stride(b.w, b.bpp) } else { (b.w as usize * b.bpp as usize).div_ceil(16) * 2 };
            for x in [0, b.w, b.h, s as i32] { v.extend(x.to_le_bytes()); }
            v.extend(1u16.to_le_bytes()); v.extend(b.bpp.to_le_bytes()); v.extend([0; 4]); v.extend(if b.dib { b.base as u64 } else { 0 }.to_le_bytes());
            if b.dib && n >= 104 { v.extend(header(&b)); v.extend([0u8; 32]); }
        }
        Obj::Palette(p) => v.extend((p.len() as u16).to_le_bytes()),
        Obj::Region(_) => return 0,
    }
    out(&v, n, to)
}
fn header(b: &Bits) -> Vec<u8> { let mut v = Vec::new(); for x in [40, b.w as u32, if b.step > 0 { -b.h } else { b.h } as u32, 1 | (b.bpp as u32) << 16, if b.five_six_five { 3 } else { 0 }, (draw::stride(b.w, b.bpp) * b.h as usize) as u32, 0, 0, 0, 0] { v.extend(x.to_le_bytes()); } v }

/// A picture as it's copied: what it's like, then its pixels, the bottom row first.
pub fn packed(b: &Bits) -> Vec<u8> { let c = Bits::new(b.w, b.h, 32, false, Vec::new(), true); for y in 0..b.h { for x in 0..b.w { c.set(x, y, b.get(x, y)); } } let mut v = header(&c); v.extend_from_slice(unsafe { std::slice::from_raw_parts(c.base as *const u8, draw::stride(c.w, 32) * c.h as usize) }); v }
/// What BITMAPINFO says.
pub struct Info { pub w: i32, pub h: i32, pub down: bool, pub bpp: u16, pub colors: Vec<u32>, pub five: bool, pub packed: u32, pub len: usize, size: usize }
pub unsafe fn info(p: *const u8) -> Option<Info> {
    if p.is_null() { return None }
    let d = |o: usize| (p.add(o) as *const u32).read_unaligned();
    let s = |o: usize| (p.add(o) as *const u16).read_unaligned();
    let size = d(0) as usize;
    if size == 12 {
        let bpp = s(10);
        let n = if bpp <= 8 { 1usize << bpp } else { 0 };
        return Some(Info { w: s(4) as i32, h: s(6) as i32, down: false, bpp, colors: (0..n).map(|i| { let c = p.add(12 + i * 3); *c as u32 | (*c.add(1) as u32) << 8 | (*c.add(2) as u32) << 16 }).collect(), five: false, packed: 0, len: 12 + n * 3, size: 0 })
    }
    if !(40..=1024).contains(&size) { return None }
    let (wide, high, bpp, packed, used) = (d(4) as i32, d(8) as i32, s(14), d(16), d(32) as usize);
    if wide <= 0 || high == 0 || wide > 32767 || high.unsigned_abs() > 32767 || !matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) { return None }
    let n = if bpp <= 8 { if used == 0 { 1 << bpp } else { used.min(256) } } else { 0 };
    let masks = if packed == 3 && size == 40 { 12 } else { 0 };
    let five = bpp == 16 && packed == 3 && d(40) == 0xf800;
    Some(Info { w: wide, h: high.abs(), down: high < 0, bpp, colors: (0..n).map(|i| d(size + i * 4) & 0xffffff).collect(), five, packed, len: size + masks + n * 4 + if bpp > 8 { used.min(256) * 4 } else { 0 }, size: d(20) as usize })
}
impl Info {
    /// The picture it's about, its pixels at `p`.
    pub unsafe fn bits(&self, p: usize) -> Option<Bits> {
        if p == 0 { return None }
        if matches!(self.packed, 1 | 2) { return Some(self.unpacked(p)) }
        let mut b = Bits::theirs(p, self.w, self.h, self.bpp, self.down, self.colors.clone());
        b.five_six_five = self.five;
        Some(b)
    }
    /// Run-length packed pictures (BI_RLE8 and BI_RLE4).
    unsafe fn unpacked(&self, p: usize) -> Bits {
        let b = Bits::screen(self.w, self.h);
        let d = std::slice::from_raw_parts(p as *const u8, if self.size > 0 { self.size } else { (self.w * self.h * 2) as usize });
        let (mut i, mut x, mut y) = (0, 0, self.h - 1);
        let dot = |x: &mut i32, y: i32, c: u8| { if *x < self.w && y >= 0 { b.set(*x, y, self.colors.get(c as usize).copied().unwrap_or(0)); } *x += 1; };
        while i + 1 < d.len() {
            let (n, c) = (d[i], d[i + 1]);
            i += 2;
            if n > 0 { for k in 0..n { dot(&mut x, y, if self.packed == 1 { c } else if k % 2 == 0 { c >> 4 } else { c & 15 }); } continue }
            match c {
                0 => { x = 0; y -= 1; }
                1 => break,
                2 => { if i + 1 < d.len() { x += d[i] as i32; y -= d[i + 1] as i32; } i += 2; }
                n => { for k in 0..n as usize { let v = if self.packed == 1 { d.get(i + k).copied() } else { d.get(i + k / 2).map(|v| if k % 2 == 0 { v >> 4 } else { v & 15 }) }; dot(&mut x, y, v.unwrap_or(0)); } i += if self.packed == 1 { n as usize } else { (n as usize).div_ceil(2) }.next_multiple_of(2); }
            }
        }
        b
    }
}

pub fn select(h: usize, o: usize) -> usize {
    let Some(x) = obj(o) else { set_error(err::HANDLE); return 0 };
    with(h, 0, |d| match x {
        Obj::Pen(_) => std::mem::replace(&mut d.pen, o),
        Obj::Brush(_) => std::mem::replace(&mut d.brush, o),
        Obj::Font(_) => std::mem::replace(&mut d.font, o),
        Obj::Bitmap(b) => if d.mem { d.bits = b; d.clip = None; std::mem::replace(&mut d.bitmap, o) } else { 0 },
        Obj::Region(r) => { let k = kind(&r); d.clip = Some(r); k as usize }
        Obj::Palette(_) => 0,
    })
}

fn blit(to: usize, d: Rect, from: usize, s: Rect, rop: u32) -> i32 {
    let code = (rop >> 16) as u8;
    // (whether the picture counts: when it makes no difference, there needn't be one)
    let needs = code >> 2 & 0x33 != code & 0x33;
    let Some(t) = dc(to) else { return 0 };
    let d = t.r(d);
    if !needs { return on(to, |t, sf| sf.pattern(&d.sorted(), &t.brush_ink(), code)) }
    let Some(f) = dc(from) else { return 0 };
    let s = f.r(s);
    let (b, s) = if f.hwnd != 0 { let a = f.surf(); (a.bits, s.moved(a.x, a.y)) } else { (f.bits.clone(), s) };
    on(to, |t, sf| {
        let mono = if b.mono() && !sf.bits.mono() { Some((swap(t.ink), swap(t.paper))) } else { None };
        if sf.bits.mono() && !b.mono() {
            // (in black and white, only the color it's written on is white)
            let (m, paper) = (b.copied(), swap(f.paper));
            for y in 0..m.h { for v in m.line(y, 0, m.w) { *v = if *v & 0xffffff == paper { 0xffffff } else { 0 }; } }
            return sf.copy(d, &m, s, code, &t.brush_ink(), None, false)
        }
        sf.copy(d, &b, s, code, &t.brush_ink(), mono, t.stretch == 4)
    })
}
fn source(from: usize, s: Rect) -> Option<(Arc<Bits>, Rect)> { let f = dc(from)?; let s = f.r(s); Some(if f.hwnd != 0 { let a = f.surf(); (a.bits, s.moved(a.x, a.y)) } else { (f.bits.clone(), s) }) }

// ---- texts
fn place(d: &Dc, f: &text::Font, x: i32, y: i32, width: i32) -> (i32, i32) {
    let (x, y) = (d.x(x), d.y(y));
    (match d.align & 6 { 6 => x - width / 2, 2 => x - width, _ => x }, match d.align & 24 { 24 => y, 8 => y - f.down, _ => y + f.up })
}
/// A font for a map mode other than one to one: as big as it is there.
fn font_in(d: &Dc) -> Arc<text::Font> { let f = font(d.font); let k = d.ky(); if (k - 1.0).abs() < 1e-6 { return f } let mut a = f.asked.clone(); a.height = if a.height == 0 { -((12.0 * k) as i32) } else { (a.height as f64 * k).round() as i32 }; a.width = 0; Arc::new(text::Font::new(a, 1.0)) }
unsafe fn text_out(h: usize, x: i32, y: i32, flags: u32, r: *const Rect, t: &[u16], dx: *const i32) -> i32 {
    let Some(d) = dc(h) else { return 0 };
    if flags & 0x10 != 0 { return 1 }
    let f = font_in(&d);
    let mut all = f.laid(t, (d.extra as f64 * d.kx()) as i32);
    if !dx.is_null() { let pairs = flags & 0x2000 != 0; for (i, a) in all.iter_mut().enumerate() { a.1 = (*dx.add(if pairs { i * 2 } else { i }) as f64 * d.kx()).round() as i32; } }
    let width: i32 = all.iter().map(|a| a.1).sum();
    let (x, y) = if d.align & 1 != 0 { (d.at.x, d.at.y) } else { (x, y) };
    let (px, py) = place(&d, &f, x, y, width);
    let within = (!r.is_null()).then(|| d.r(*r));
    on(h, |d, s| {
        if flags & 2 != 0 { if let Some(r) = within { s.solid(r, swap(d.paper)); } }
        else if !d.clear && f.asked.turn == 0 { let r = Rect::new(px, py - f.up, px + width, py + f.down); s.solid(if flags & 4 != 0 { within.map_or(r, |w| r.and(&w)) } else { r }, swap(d.paper)); }
        let box_ = Rect::new(px, py - f.up, px + width, py + f.down);
        let ink = look::ink_on(s, within.filter(|_| flags & 4 != 0).map_or(box_, |w| box_.and(&w)), swap(d.ink), (flags & 2 != 0 || !d.clear && f.asked.turn == 0).then(|| swap(d.paper)));
        f.draw(s, px, py, &all, ink, within.as_ref().filter(|_| flags & 4 != 0));
    });
    if d.align & 1 != 0 { let by = (width as f64 / d.kx()) as i32; with(h, (), |d| match d.align & 6 { 0 => d.at.x += by, 2 => d.at.x -= by, _ => {} }); }
    1
}
fn extent(h: usize, t: &[u16]) -> Option<(i32, i32)> { let d = dc(h)?; let f = font_in(&d); let w: i32 = f.laid(t, (d.extra as f64 * d.kx()) as i32).iter().map(|a| a.1).sum(); Some(((w as f64 / d.kx()).round() as i32, (f.height() as f64 / d.ky()).round() as i32)) }
pub unsafe fn slice<'a, T>(p: *const T, n: i32) -> &'a [T] { if p.is_null() || n <= 0 { &[] } else { std::slice::from_raw_parts(p, n as usize) } }
/// A text of `n` bytes as wide letters (all of it, when `n` is below zero).
pub unsafe fn letters(p: *const u8, n: i32) -> Vec<u16> { if p.is_null() { Vec::new() } else if n < 0 { w(&narrow(p)) } else { String::from_utf8_lossy(slice(p, n)).encode_utf16().collect() } }
pub unsafe fn letters_w(p: *const u16, n: i32) -> Vec<u16> { if p.is_null() { Vec::new() } else if n < 0 { w(&wide(p)) } else { slice(p, n).to_vec() } }
unsafe fn metrics(h: usize, to: *mut u8, wide_ones: bool) -> i32 {
    let Some(d) = dc(h) else { return 0 };
    let f = font_in(&d);
    let k = 1.0 / d.ky();
    let s = |v: i32| (v as f64 * k).round() as i32;
    for (i, v) in [s(f.height()), s(f.up), s(f.down), s((f.height() as f32 - f.em).round().max(0.0) as i32), s(f.gap), s(f.average), s(f.widest), if f.asked.weight == 0 { 400 } else { f.asked.weight }, 0, 96, 96].into_iter().enumerate() { *(to as *mut i32).add(i) = v; }
    let rest = [f.asked.italic as u8, f.asked.under as u8, f.asked.strike as u8, !f.face.mono as u8 | 6 | if f.face.mono { 0x30 } else { 0x20 }, f.asked.charset];
    let at = if wide_ones { for (i, c) in [0x20u16, 0xfffd, 0x1f, 0x20].into_iter().enumerate() { *(to.add(44) as *mut u16).add(i) = c; } 52 } else { for (i, c) in [0x20u8, 0xff, 0x1f, 0x20].into_iter().enumerate() { *to.add(44 + i) = c; } 48 };
    std::ptr::copy_nonoverlapping(rest.as_ptr(), to.add(at), 5);
    1
}
/// The family's every font told to the program, one after another.
unsafe fn each_family(h: usize, name: &str, charset: u8, f: usize, with: isize, wide_ones: bool) -> i32 {
    let all: Vec<(String, bool)> = if name.is_empty() { text::families() } else { let x = text::Font::new(text::Asked { name: name.into(), ..Default::default() }, 1.0); vec![(name.into(), x.face.mono)] };
    let call: extern "win64" fn(*const u8, *const u8, u32, isize) -> i32 = std::mem::transmute(f);
    let mut r = 1;
    for (n, mono) in all.into_iter().filter(|f| !f.0.starts_with('.')) {
        let h2 = CreateCompatibleDC(h);
        let a = text::Asked { height: 16, weight: 400, charset: if charset == 1 { 0 } else { charset }, family: if mono { 0x31 } else { 0x22 }, name: n.clone(), ..Default::default() };
        let fh = make_font(a.clone());
        select(h2, fh);
        let mut tm = [0u8; 400];
        metrics(h2, tm.as_mut_ptr(), wide_ones);
        let mut lf = font_bytes(&a, wide_ones);
        // (after LOGFONT: its full name, its style, its script)
        if wide_ones { let mut full = w(&n); full.truncate(63); full.resize(64, 0); let mut st = w("Regular"); st.resize(32, 0); let mut sc = w("Western"); sc.resize(32, 0); lf.extend(full.iter().chain(&st).chain(&sc).flat_map(|c| c.to_le_bytes())); } else { let mut full = n.clone().into_bytes(); full.truncate(63); full.resize(64, 0); let mut st = b"Regular".to_vec(); st.resize(32, 0); let mut sc = b"Western".to_vec(); sc.resize(32, 0); lf.extend(full.iter().chain(&st).chain(&sc)); }
        r = call(lf.as_ptr(), tm.as_ptr(), 4, with);
        DeleteDC(h2);
        DeleteObject(fh);
        if r == 0 { break }
    }
    r
}
/// Writes `t` in our own parts: where it stands on is worked out from the box's middle.
pub fn write(s: &Surf, f: &text::Font, x: i32, r: &Rect, t: &[u16], ink: u32) { let y = r.t + (r.h() - f.height()) / 2 + f.up; f.draw(s, x, y, &f.laid(t, 0), ink, Some(r)) }

fn box_of(r: Rect) -> Path { vec![vec![(r.l as f64, r.t as f64), (r.r as f64, r.t as f64), (r.r as f64, r.b as f64), (r.l as f64, r.b as f64)]] }
/// A shape as a region: every pixel whose middle is in it.
fn shape_region(p: &Path, winding: bool) -> Region {
    let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in p.iter().flatten() { l = l.min(*x); t = t.min(*y); r = r.max(*x); b = b.max(*y); }
    if l >= r { return Vec::new() }
    let (x, y) = (l.floor() as i32, t.floor() as i32);
    let m = Arc::new(Bits::screen((r.ceil() as i32 - x).min(16384), (b.ceil() as i32 - y).min(16384)));
    Surf { clip: region::of(m.rect()), bits: m.clone(), x: -x, y: -y, seen: None }.shape(p, winding, false, &Ink::Solid(1), 13);
    let mut out = Vec::new();
    for row in 0..m.h { let line = m.line(row, 0, m.w); let mut i = 0; while i < line.len() { if line[i] == 0 { i += 1; continue } let from = i; while i < line.len() && line[i] != 0 { i += 1; } out.push(Rect::new(x + from as i32, y + row, x + i as i32, y + row + 1)); } }
    region::tidy(out)
}
fn round_path(r: Rect, a: i32, b: i32) -> Vec<(f64, f64)> {
    use std::f64::consts::PI;
    let (l, t, rr, bb, a, b) = (r.l as f64, r.t as f64, r.r as f64, r.b as f64, (a.abs() as f64).min(r.w() as f64), (b.abs() as f64).min(r.h() as f64));
    let mut p = draw::arc((rr - a, t, rr, t + b), 0.0, PI / 2.0);
    p.extend(draw::arc((l, t, l + a, t + b), PI / 2.0, PI));
    p.extend(draw::arc((l, bb - b, l + a, bb), PI, PI * 1.5));
    p.extend(draw::arc((rr - a, bb - b, rr, bb), PI * 1.5, PI * 2.0));
    p
}
fn angles(r: Rect, a: (i32, i32), b: (i32, i32)) -> (f64, f64) {
    let (cx, cy, w, h) = ((r.l + r.r) as f64 / 2.0, (r.t + r.b) as f64 / 2.0, r.w().max(1) as f64, r.h().max(1) as f64);
    let f = |p: (i32, i32)| ((cy - p.1 as f64) / h).atan2((p.0 as f64 - cx) / w);
    let (from, mut to) = (f(a), f(b));
    if to <= from { to += std::f64::consts::TAU; }
    (from, to)
}
fn pie(h: usize, r: Rect, a: Point, b: Point, how: u8) -> i32 {
    on(h, |d, s| {
        let r = d.r(r).sorted();
        let (from, to) = angles(r, d.p(a), d.p(b));
        let e = (r.l as f64 + 0.5, r.t as f64 + 0.5, r.r as f64 - 0.5, r.b as f64 - 0.5);
        let mut p = draw::arc(e, from, to);
        if how == 2 { p.push(((e.0 + e.2) / 2.0, (e.1 + e.3) / 2.0)); }
        d.curved(s, if how == 0 { &[] } else { &p }, &p, how != 0);
    })
}
unsafe fn polygons(h: usize, p: *const Point, n: &[i32]) -> i32 {
    let mut at = 0;
    let all: Vec<&[Point]> = n.iter().map(|n| { let s = slice(p.add(at), *n); at += *n as usize; s }).collect();
    if with(h, false, |d| { if d.drawing_path { let v: Vec<Vec<_>> = all.iter().map(|q| q.iter().map(|p| d.f(*p)).collect()).collect(); for p in v { d.add(p); } } d.drawing_path }) { return 1 }
    on(h, |d, s| {
        let path: Path = all.iter().map(|q| q.iter().map(|p| d.f(*p)).collect()).collect();
        // (Windows counts a polygon's points as the middles of pixels)
        let middles: Path = path.iter().map(|l| l.iter().map(|p| (p.0 + 0.5, p.1 + 0.5)).collect()).collect();
        s.shape(&middles, d.fill == 2, false, &d.brush_ink(), d.rop);
        for l in &path { d.line(s, &l.iter().map(|p| (p.0 as i32, p.1 as i32)).collect::<Vec<_>>(), true); }
    })
}
unsafe fn to_device(h: usize, d: Rect, s: Rect, bits: usize, i: *const u8, rop: u32) -> i32 {
    let Some(b) = info(i).and_then(|i| i.bits(bits)) else { return 0 };
    let n = s.h().abs();
    // (a picture that's kept upside down counts its rows from the bottom)
    let s = if b.step < 0 { Rect::new(s.l, b.h - s.b, s.r, b.h - s.t) } else { s };
    on(h, |t, sf| sf.copy(t.r(d), &b, s, (rop >> 16) as u8, &t.brush_ink(), None, t.stretch == 4));
    n
}
unsafe fn combine(d: &mut Dc, r: Region, how: i32) -> i32 {
    let all = d.size();
    let was = d.clip.clone().unwrap_or_else(|| region::of(all));
    let n = match how { 1 => region::and(&was, &r), 2 => region::or(&was, &r), 3 => region::xor(&was, &r), 4 => region::minus(&was, &r), _ => r };
    let k = kind(&n);
    d.clip = Some(n);
    k
}
fn caps(h: usize, i: i32) -> i32 {
    if let Some(v) = paper::caps(h, i) { return v }
    let (w, hh) = look::screen();
    let dpi = look::dpi();
    let bpp = dc(h).map_or(32, |d| if d.mem { d.bits.bpp as i32 } else { 32 });
    match i { 0 => 0x4000, 2 => 1, 4 => w * 254 / dpi / 10, 6 => hh * 254 / dpi / 10, 8 => w, 10 => hh, 12 => bpp, 14 => 1, 16 | 18 => -1, 20 => 0, 22 => 0, 24 => if bpp > 8 { -1 } else { 1 << bpp }, 26 => 0, 28 => 511, 30 => 255, 32 => 255, 34 => 0x7807, 36 => 1, 38 => 0x7e99, 40 | 42 => 36, 44 => 51, 88 | 90 => dpi, 104 => 0, 106 => 20, 108 => 24, 110 | 118 => w, 111 | 117 => hh, 116 => 60, 45 => 3, 121 => 0, _ => 0 }
}
unsafe fn gradient(h: usize, v: *const u8, nv: u32, m: *const u32, n: u32, how: u32) -> i32 {
    let vertex = |i: u32| { let p = v.add(i as usize * 16); (*(p as *const Point), [0, 1, 2].map(|k| (*(p.add(8) as *const u16).add(k) >> 8) as f64)) };
    on(h, |d, s| for i in 0..n as usize {
        if how < 2 {
            let (a, b) = (*m.add(i * 2), *m.add(i * 2 + 1));
            if a >= nv || b >= nv { continue }
            let ((p, c), (q, e)) = (vertex(a), vertex(b));
            let ((x0, y0), (x1, y1)) = (d.p(p), d.p(q));
            let r = Rect::new(x0, y0, x1, y1);
            let long = if how == 0 { r.w() } else { r.h() };
            for k in 0..long.abs() {
                let t = k as f64 / long.abs() as f64;
                let f = |i: usize| (c[i] + (e[i] - c[i]) * t) as u32;
                let col = f(0) << 16 | f(1) << 8 | f(2);
                let k = k * long.signum();
                s.solid(if how == 0 { Rect::new(x0 + k, y0, x0 + k + 1, y1).sorted() } else { Rect::new(x0, y0 + k, x1, y0 + k + 1).sorted() }, col);
            }
        } else {
            let t = [0, 1, 2].map(|k| *m.add(i * 3 + k));
            if t.iter().any(|t| *t >= nv) { continue }
            let t = t.map(|t| { let (p, c) = vertex(t); let p = d.p(p); (p.0 as f64, p.1 as f64, c) });
            let area = (t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1);
            if area == 0.0 { continue }
            let (l, r) = (t.iter().map(|p| p.0 as i32).min().unwrap_or(0), t.iter().map(|p| p.0 as i32).max().unwrap_or(0));
            let (u, b) = (t.iter().map(|p| p.1 as i32).min().unwrap_or(0), t.iter().map(|p| p.1 as i32).max().unwrap_or(0));
            for y in u..b { for x in l..r {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let k = |a: usize, b: usize| ((t[a].0 - px) * (t[b].1 - py) - (t[b].0 - px) * (t[a].1 - py)) / area;
                let (k0, k1, k2) = (k(1, 2), k(2, 0), k(0, 1));
                if k0 < 0.0 || k1 < 0.0 || k2 < 0.0 { continue }
                let f = |i: usize| (t[0].2[i] * k0 + t[1].2[i] * k1 + t[2].2[i] * k2) as u32;
                s.dot(x, y, f(0) << 16 | f(1) << 8 | f(2), 13);
            } }
        }
    })
}
/// The raised and sunken edges of old (DrawEdge), as the desktop's one thin line.
fn edge(h: usize, r: &mut Rect, e: u32, f: u32) -> i32 {
    let line = look::look().line;
    let all = *r;
    on(h, |d, s| {
        let r = d.r(all);
        let n = look::scaled(1).max(1);
        if f & 0x800 != 0 { s.solid(r, swap(look::sys(15))); }
        if e == 0 { return }
        if f & 1 != 0 { s.solid(Rect::new(r.l, r.t, r.l + n, r.b), line); }
        if f & 2 != 0 { s.solid(Rect::new(r.l, r.t, r.r, r.t + n), line); }
        if f & 4 != 0 { s.solid(Rect::new(r.r - n, r.t, r.r, r.b), line); }
        if f & 8 != 0 { s.solid(Rect::new(r.l, r.b - n, r.r, r.b), line); }
    });
    if f & 0x2000 != 0 { let n = if e & 3 != 0 && e & 12 != 0 { 2 } else { 1 }; if f & 1 != 0 { r.l += n; } if f & 2 != 0 { r.t += n; } if f & 4 != 0 { r.r -= n; } if f & 8 != 0 { r.b -= n; } }
    1
}

win! {
    fn GetStockObject(i: i32) -> usize { if stock(STOCK + i.max(0) as usize).is_some() { STOCK + i as usize } else { 0 } }
    fn DeleteObject(h: usize) -> i32 { if (STOCK..STOCK + 0x200).contains(&h) { return 1 } g(|g| g.all.remove(&h)).is_some() as i32 }
    fn SelectObject(h: usize, o: usize) -> usize { select(h, o) }
    fn GetCurrentObject(h: usize, k: u32) -> usize { with(h, 0, |d| match k { 1 => d.pen, 2 => d.brush, 5 => d.palette, 6 => d.font, 7 => if d.mem { d.bitmap } else { 0 }, _ => 0 }) }
    fn GetObjectType(h: usize) -> u32 { if let Some(m) = g(|g| g.dcs.get(&h).map(|d| d.mem)) { return if m && !paper::is(h) { 10 } else { 3 } } match obj(h) { Some(Obj::Pen(_)) => 1, Some(Obj::Brush(_)) => 2, Some(Obj::Palette(_)) => 5, Some(Obj::Font(_)) => 6, Some(Obj::Bitmap(_)) => 7, Some(Obj::Region(_)) => 8, None => 0 } }
    fn GetObjectW(h: usize, n: i32, to: *mut u8) -> i32 { get_object(h, n, to, true) }
    fn GetObjectA(h: usize, n: i32, to: *mut u8) -> i32 { get_object(h, n, to, false) }
    fn UnrealizeObject(h: usize) -> i32 { 1 }

    fn CreateCompatibleDC(h: usize) -> usize { let d = Dc { mem: true, ..Dc::new() }; g(|g| { g.next += 16; let h = g.next; g.dcs.insert(h, d); h }) }
    fn CreateDCW(a: *const u16, b: *const u16, c: usize, e: usize) -> usize { if wide(a).eq_ignore_ascii_case("display") || wide(b).to_lowercase().starts_with("\\\\.\\display") { window_dc(0, true, None, false) } else { paper::by_name(&wide(a), &wide(b), e, true, false) } }
    fn CreateDCA(a: *const u8, b: *const u8, c: usize, e: usize) -> usize { if narrow(a).eq_ignore_ascii_case("display") { window_dc(0, true, None, false) } else { paper::by_name(&narrow(a), &narrow(b), e, false, false) } }
    fn CreateICW(a: *const u16, b: *const u16, c: usize, e: usize) -> usize { CreateDCW(a, b, c, e) }
    fn CreateICA(a: *const u8, b: *const u8, c: usize, e: usize) -> usize { CreateDCA(a, b, c, e) }
    fn D3DKMTCreateDCFromMemory(p: usize) -> i32 { kernel::draw_into(p) }
    fn D3DKMTDestroyDCFromMemory(p: usize) -> i32 { kernel::done(p) }
    fn D3DKMTOpenAdapterFromLuid(p: usize) -> i32 { kernel::NO }
    fn D3DKMTOpenAdapterFromGdiDisplayName(p: usize) -> i32 { kernel::NO }
    fn D3DKMTOpenAdapterFromHdc(p: usize) -> i32 { kernel::NO }
    // (these are about an adapter, a device or something shared through one, and nobody has been given any)
    fn D3DKMTCloseAdapter(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTCreateDevice(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTDestroyDevice(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTCreateKeyedMutex2(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTOpenKeyedMutex(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTDestroyKeyedMutex(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTDestroyAllocation(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTDestroySynchronizationObject(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTEscape(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTOpenResource2(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTOpenResourceFromNtHandle(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTOpenSyncObjectFromNtHandle(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTOpenSynchronizationObject(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTQueryResourceInfo(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTQueryResourceInfoFromNtHandle(p: usize) -> i32 { kernel::NONE }
    fn D3DKMTShareObjects(n: u32, all: *const u32, how: usize, access: u32, out: usize) -> i32 { kernel::NONE }
    fn DeleteDC(h: usize) -> i32 { paper::gone(h); g(|g| g.dcs.remove(&h)).is_some() as i32 }
    fn SaveDC(h: usize) -> i32 { with(h, 0, |d| { let mut c = d.clone(); c.saved.clear(); d.saved.push(c); d.saved.len() as i32 }) }
    fn RestoreDC(h: usize, n: i32) -> i32 {
        with(h, 0, |d| {
            let len = d.saved.len() as i32;
            let n = if n < 0 { len + n } else { n - 1 };
            if n < 0 || n >= len { return 0 }
            let mut s = std::mem::take(&mut d.saved);
            s.truncate(n as usize + 1);
            let mut c = s.pop().expect("it has one");
            c.saved = s;
            *d = c;
            1
        })
    }
    fn GetDeviceCaps(h: usize, i: i32) -> i32 { caps(h, i) }
    fn WindowFromDC(h: usize) -> usize { with(h, 0, |d| d.hwnd) }
    fn GetDCOrgEx(h: usize, p: *mut Point) -> i32 { let w = with(h, 0, |d| d.hwnd); *p = if w != 0 { user::origin(w) } else { Point::default() }; 1 }
    fn GdiFlush() -> i32 { user::desk::flush(); 1 }
    fn GdiSetBatchLimit(n: u32) -> u32 { 1 }

    fn CreatePen(style: i32, width: i32, c: u32) -> usize { give(Obj::Pen(Pen { style: style as u32, width, color: c & 0xffffff })) }
    fn CreatePenIndirect(p: *const u32) -> usize { give(Obj::Pen(Pen { style: *p, width: *p.add(1) as i32, color: *p.add(3) & 0xffffff })) }
    fn ExtCreatePen(style: u32, width: u32, b: *const u32, n: u32, s: *const u32) -> usize { give(Obj::Pen(Pen { style: if *b == 1 { 5 } else { style }, width: width as i32, color: *b.add(1) & 0xffffff })) }
    fn CreateSolidBrush(c: u32) -> usize { give(Obj::Brush(Brush::Solid(c & 0xffffff))) }
    fn CreateHatchBrush(k: i32, c: u32) -> usize { give(Obj::Brush(Brush::Hatch(k as u32, c & 0xffffff))) }
    fn CreatePatternBrush(b: usize) -> usize { match bitmap(b) { Some(b) => give(Obj::Brush(Brush::Pattern(Arc::new(b.copied())))), None => 0 } }
    fn CreateDIBPatternBrushPt(p: *const u8, how: u32) -> usize { match info(p).and_then(|i| i.bits(p as usize + i.len)) { Some(b) => give(Obj::Brush(Brush::Pattern(Arc::new(b.copied())))), None => 0 } }
    fn CreateBrushIndirect(b: *const u32) -> usize { let c = *b.add(1) & 0xffffff; match *b { 0 => CreateSolidBrush(c), 1 => give(Obj::Brush(Brush::None)), 2 => CreateHatchBrush(*(b.add(2) as *const i32), c), 3 => CreatePatternBrush(*(b.add(2) as *const usize)), _ => 0 } }
    fn GetSysColorBrush(i: i32) -> usize { COLORS + (i.max(0) as usize).min(63) }
    fn SetDCPenColor(h: usize, c: u32) -> u32 { with(h, u32::MAX, |d| std::mem::replace(&mut d.pen_color, c & 0xffffff)) }
    fn SetDCBrushColor(h: usize, c: u32) -> u32 { with(h, u32::MAX, |d| std::mem::replace(&mut d.brush_color, c & 0xffffff)) }
    fn SetBrushOrgEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.borg; } d.borg = Point { x, y }; 1 }) }
    fn GetBrushOrgEx(h: usize, was: *mut Point) -> i32 { with(h, 0, |d| { *was = d.borg; 1 }) }

    fn SetTextColor(h: usize, c: u32) -> u32 { with(h, u32::MAX, |d| std::mem::replace(&mut d.ink, c & 0xffffff)) }
    fn GetTextColor(h: usize) -> u32 { with(h, u32::MAX, |d| d.ink) }
    fn SetBkColor(h: usize, c: u32) -> u32 { with(h, u32::MAX, |d| std::mem::replace(&mut d.paper, c & 0xffffff)) }
    fn GetBkColor(h: usize) -> u32 { with(h, u32::MAX, |d| d.paper) }
    fn SetBkMode(h: usize, m: i32) -> i32 { with(h, 0, |d| 2 - std::mem::replace(&mut d.clear, m == 1) as i32) }
    fn GetBkMode(h: usize) -> i32 { with(h, 0, |d| 2 - d.clear as i32) }
    fn SetROP2(h: usize, m: i32) -> i32 { with(h, 0, |d| std::mem::replace(&mut d.rop, m)) }
    fn GetROP2(h: usize) -> i32 { with(h, 0, |d| d.rop) }
    fn SetPolyFillMode(h: usize, m: i32) -> i32 { with(h, 0, |d| std::mem::replace(&mut d.fill, m)) }
    fn GetPolyFillMode(h: usize) -> i32 { with(h, 0, |d| d.fill) }
    fn SetStretchBltMode(h: usize, m: i32) -> i32 { with(h, 0, |d| std::mem::replace(&mut d.stretch, m)) }
    fn GetStretchBltMode(h: usize) -> i32 { with(h, 0, |d| d.stretch) }
    fn SetTextAlign(h: usize, a: u32) -> u32 { with(h, u32::MAX, |d| std::mem::replace(&mut d.align, a)) }
    fn GetTextAlign(h: usize) -> u32 { with(h, u32::MAX, |d| d.align) }
    fn SetTextCharacterExtra(h: usize, n: i32) -> i32 { with(h, i32::MIN, |d| std::mem::replace(&mut d.extra, n)) }
    fn GetTextCharacterExtra(h: usize) -> i32 { with(h, i32::MIN, |d| d.extra) }
    fn SetTextJustification(h: usize, a: i32, b: i32) -> i32 { 1 }
    fn SetLayout(h: usize, l: u32) -> u32 { 0 }
    fn GetLayout(h: usize) -> u32 { 0 }
    fn SetGraphicsMode(h: usize, m: i32) -> i32 { if m == 1 { 1 } else { 0 } }

    fn SetMapMode(h: usize, m: i32) -> i32 {
        let dpi = look::dpi();
        with(h, 0, |d| {
            let (a, b) = match m { 2 => (254, dpi), 3 => (2540, dpi), 4 => (100, dpi), 5 => (1000, dpi), 6 => (1440, dpi), _ => (1, 1) };
            if m != 8 || d.map == 1 { d.wext = Point { x: a, y: a }; d.vext = Point { x: b, y: if (2..=6).contains(&m) { -b } else { b } }; }
            std::mem::replace(&mut d.map, m)
        })
    }
    fn GetMapMode(h: usize) -> i32 { with(h, 0, |d| d.map) }
    fn SetWindowOrgEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.worg; } d.worg = Point { x, y }; 1 }) }
    fn GetWindowOrgEx(h: usize, was: *mut Point) -> i32 { with(h, 0, |d| { *was = d.worg; 1 }) }
    fn OffsetWindowOrgEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.worg; } d.worg.x += x; d.worg.y += y; 1 }) }
    fn SetViewportOrgEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.vorg; } d.vorg = Point { x, y }; 1 }) }
    fn GetViewportOrgEx(h: usize, was: *mut Point) -> i32 { with(h, 0, |d| { *was = d.vorg; 1 }) }
    fn OffsetViewportOrgEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.vorg; } d.vorg.x += x; d.vorg.y += y; 1 }) }
    fn SetWindowExtEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { if x == 0 || y == 0 { return 0 } with(h, 0, |d| { if !was.is_null() { *was = d.wext; } if d.map >= 7 { d.wext = Point { x, y }; } 1 }) }
    fn GetWindowExtEx(h: usize, was: *mut Point) -> i32 { with(h, 0, |d| { *was = d.wext; 1 }) }
    fn SetViewportExtEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 {
        if x == 0 || y == 0 { return 0 }
        with(h, 0, |d| {
            if !was.is_null() { *was = d.vext; }
            if d.map == 8 { d.vext = Point { x, y }; }
            // (the same in both directions: the smaller one decides)
            if d.map == 7 { let (a, b) = (x as f64 / d.wext.x as f64, y as f64 / d.wext.y as f64); let k = a.abs().min(b.abs()); d.vext = Point { x: (d.wext.x as f64 * k * a.signum()).round() as i32, y: (d.wext.y as f64 * k * b.signum()).round() as i32 }; }
            1
        })
    }
    fn GetViewportExtEx(h: usize, was: *mut Point) -> i32 { with(h, 0, |d| { *was = d.vext; 1 }) }
    fn LPtoDP(h: usize, p: *mut Point, n: i32) -> i32 { with(h, 0, |d| { for i in 0..n.max(0) as usize { let q = d.p(*p.add(i)); *p.add(i) = Point { x: q.0, y: q.1 }; } 1 }) }
    fn DPtoLP(h: usize, p: *mut Point, n: i32) -> i32 { with(h, 0, |d| { for i in 0..n.max(0) as usize { *p.add(i) = d.back(*p.add(i)); } 1 }) }

    fn MoveToEx(h: usize, x: i32, y: i32, was: *mut Point) -> i32 { with(h, 0, |d| { if !was.is_null() { *was = d.at; } d.at = Point { x, y }; if d.drawing_path { let p = d.f(d.at); d.add(vec![p]); } 1 }) }
    fn GetCurrentPositionEx(h: usize, p: *mut Point) -> i32 { with(h, 0, |d| { *p = d.at; 1 }) }
    fn LineTo(h: usize, x: i32, y: i32) -> i32 {
        let Some(d) = dc(h) else { return 0 };
        if d.drawing_path { with(h, (), |d| { let (a, p) = (d.f(d.at), d.f(Point { x, y })); let path = d.path.get_or_insert_with(Vec::new); if path.is_empty() { path.push(vec![a]); } if let Some(l) = path.last_mut() { l.push(p); } d.at = Point { x, y }; }); return 1 }
        on(h, |d, s| d.line(s, &[d.p(d.at), d.p(Point { x, y })], false));
        with(h, 0, |d| { d.at = Point { x, y }; 1 })
    }
    fn Polyline(h: usize, p: *const Point, n: i32) -> i32 { let q = slice(p, n); if with(h, false, |d| { if d.drawing_path { let v = q.iter().map(|p| d.f(*p)).collect(); d.add(v); } d.drawing_path }) { return 1 } on(h, |d, s| d.line(s, &q.iter().map(|p| d.p(*p)).collect::<Vec<_>>(), false)) }
    fn PolylineTo(h: usize, p: *const Point, n: u32) -> i32 { for i in 0..n as usize { let q = *p.add(i); LineTo(h, q.x, q.y); } 1 }
    fn PolyPolyline(h: usize, p: *const Point, n: *const u32, c: u32) -> i32 { let mut at = 0; for i in 0..c as usize { let k = *n.add(i); Polyline(h, p.add(at), k as i32); at += k as usize; } 1 }
    fn Polygon(h: usize, p: *const Point, n: i32) -> i32 { polygons(h, p, &[n]) }
    fn PolyPolygon(h: usize, p: *const Point, n: *const i32, c: i32) -> i32 { polygons(h, p, slice(n, c)) }
    fn PolyBezier(h: usize, p: *const Point, n: u32) -> i32 {
        let Some(d) = dc(h) else { return 0 };
        let q: Vec<(f64, f64)> = slice(p, n as i32).iter().map(|p| d.f(*p)).collect();
        if q.len() < 4 { return 0 }
        let mut l = vec![q[0]];
        for i in (1..q.len() - 2).step_by(3) { draw::bezier([q[i - 1], q[i], q[i + 1], q[i + 2]], &mut l); }
        if d.drawing_path { with(h, (), |d| d.add(l)); return 1 }
        on(h, |d, s| if let Some(p) = d.the_pen() { s.stroke(&vec![l.iter().map(|p| (p.0 + 0.5, p.1 + 0.5)).collect()], false, p.width.max(1) as f64, swap(p.color), d.rop); })
    }
    fn PolyBezierTo(h: usize, p: *const Point, n: u32) -> i32 { let mut v = vec![with(h, Point::default(), |d| d.at)]; v.extend_from_slice(slice(p, n as i32)); let r = PolyBezier(h, v.as_ptr(), v.len() as u32); with(h, (), |d| d.at = v[v.len() - 1]); r }
    fn Rectangle(h: usize, l: i32, t: i32, r: i32, b: i32) -> i32 {
        on(h, |d, s| {
            let r = d.r(Rect::new(l, t, r, b)).sorted();
            let pen = d.the_pen();
            if pen.is_none() { return s.fill(&Rect::new(r.l, r.t, r.r - 1, r.b - 1), &d.brush_ink(), d.rop) }
            if r.w() < 1 || r.h() < 1 { return }
            s.fill(&r.inner(1, 1), &d.brush_ink(), d.rop);
            d.line(s, &[(r.l, r.t), (r.r - 1, r.t), (r.r - 1, r.b - 1), (r.l, r.b - 1)], true);
        })
    }
    fn RoundRect(h: usize, l: i32, t: i32, r: i32, b: i32, w: i32, e: i32) -> i32 { on(h, |d, s| { let r = d.r(Rect::new(l, t, r, b)).sorted(); let p: Vec<_> = round_path(Rect::new(r.l, r.t, r.r - 1, r.b - 1), (w as f64 * d.kx()) as i32, (e as f64 * d.ky()) as i32).into_iter().map(|p| (p.0 + 0.5, p.1 + 0.5)).collect(); d.curved(s, &p, &p, true); }) }
    fn Ellipse(h: usize, l: i32, t: i32, r: i32, b: i32) -> i32 { on(h, |d, s| { let r = d.r(Rect::new(l, t, r, b)).sorted(); if r.empty() { return } let p = draw::arc((r.l as f64 + 0.5, r.t as f64 + 0.5, r.r as f64 - 0.5, r.b as f64 - 0.5), 0.0, std::f64::consts::TAU); d.curved(s, &p, &p, true); }) }
    fn Arc(h: usize, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 { pie(h, Rect::new(l, t, r, b), Point { x: x0, y: y0 }, Point { x: x1, y: y1 }, 0) }
    fn Chord(h: usize, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 { pie(h, Rect::new(l, t, r, b), Point { x: x0, y: y0 }, Point { x: x1, y: y1 }, 1) }
    fn Pie(h: usize, l: i32, t: i32, r: i32, b: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 { pie(h, Rect::new(l, t, r, b), Point { x: x0, y: y0 }, Point { x: x1, y: y1 }, 2) }
    fn SetPixel(h: usize, x: i32, y: i32, c: u32) -> u32 { on(h, |d, s| { let p = d.p(Point { x, y }); s.dot(p.0, p.1, swap(c & 0xffffff), 13); }); c & 0xffffff }
    fn SetPixelV(h: usize, x: i32, y: i32, c: u32) -> i32 { SetPixel(h, x, y, c); 1 }
    fn GetPixel(h: usize, x: i32, y: i32) -> u32 { let Some(d) = dc(h) else { return u32::MAX }; let p = d.p(Point { x, y }); d.surf().look(p.0, p.1).map_or(u32::MAX, swap) }
    fn ExtFloodFill(h: usize, x: i32, y: i32, c: u32, how: u32) -> i32 { let mut r = false; on(h, |d, s| { let p = d.p(Point { x, y }); r = s.flood(p.0, p.1, swap(c & 0xffffff), &d.brush_ink(), how == 0); }); r as i32 }
    fn FloodFill(h: usize, x: i32, y: i32, c: u32) -> i32 { ExtFloodFill(h, x, y, c, 0) }
    fn BeginPath(h: usize) -> i32 { with(h, 0, |d| { d.path = Some(Vec::new()); d.drawing_path = true; 1 }) }
    fn EndPath(h: usize) -> i32 { with(h, 0, |d| std::mem::replace(&mut d.drawing_path, false) as i32) }
    fn AbortPath(h: usize) -> i32 { with(h, 0, |d| { d.path = None; d.drawing_path = false; 1 }) }
    fn CloseFigure(h: usize) -> i32 { with(h, 0, |d| { if let Some(l) = d.path.as_mut().and_then(|p| p.last_mut()) { if let Some(f) = l.first().copied() { l.push(f); } } 1 }) }
    fn FillPath(h: usize) -> i32 { let p = with(h, None, |d| d.path.take()); let Some(p) = p else { return 0 }; on(h, |d, s| s.shape(&p, d.fill == 2, true, &d.brush_ink(), d.rop)) }
    fn StrokePath(h: usize) -> i32 { let p = with(h, None, |d| d.path.take()); let Some(p) = p else { return 0 }; on(h, |d, s| if let Some(n) = d.the_pen() { s.stroke(&p, false, n.width.max(1) as f64, swap(n.color), d.rop); }) }
    fn StrokeAndFillPath(h: usize) -> i32 { let p = with(h, None, |d| d.path.clone()); FillPath(h); with(h, (), |d| d.path = p); StrokePath(h) }
    fn SelectClipPath(h: usize, how: i32) -> i32 { let p = with(h, None, |d| d.path.take().map(|p| (p, d.fill == 2))); let Some((p, wind)) = p else { return 0 }; let r = shape_region(&p, wind); with(h, 0, |d| combine(d, r, how)) }

    fn FillRect(h: usize, r: *const Rect, b: usize) -> i32 { let b = brush_of(b); on(h, |d, s| s.fill(&d.r(*r), &d.ink_of(&b), 13)) }
    fn FrameRect(h: usize, r: *const Rect, b: usize) -> i32 { let b = brush_of(b); on(h, |d, s| { let (r, k) = (d.r(*r), d.ink_of(&b)); for p in [Rect::new(r.l, r.t, r.r, r.t + 1), Rect::new(r.l, r.b - 1, r.r, r.b), Rect::new(r.l, r.t, r.l + 1, r.b), Rect::new(r.r - 1, r.t, r.r, r.b)] { s.fill(&p, &k, 13); } }) }
    fn InvertRect(h: usize, r: *const Rect) -> i32 { on(h, |d, s| s.pattern(&d.r(*r), &Ink::None, 0x55)) }
    fn DrawFocusRect(h: usize, r: *const Rect) -> i32 { on(h, |d, s| { let r = d.r(*r); for (i, p) in [Rect::new(r.l, r.t, r.r, r.t + 1), Rect::new(r.l, r.b - 1, r.r, r.b), Rect::new(r.l, r.t + 1, r.l + 1, r.b - 1), Rect::new(r.r - 1, r.t + 1, r.r, r.b - 1)].into_iter().enumerate() { for k in (0..if i < 2 { p.w() } else { p.h() }).step_by(2) { let (x, y) = if i < 2 { (p.l + k, p.t) } else { (p.l, p.t + k) }; s.dot(x, y, 0xffffff, 7); } } }) }
    fn DrawEdge(h: usize, r: *mut Rect, e: u32, f: u32) -> i32 { edge(h, &mut *r, e, f) }
    fn PatBlt(h: usize, x: i32, y: i32, w: i32, e: i32, rop: u32) -> i32 { blit(h, Rect::new(x, y, x + w, y + e), 0, Rect::default(), rop) }
    fn BitBlt(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, rop: u32) -> i32 { blit(h, Rect::new(x, y, x + w, y + e), from, Rect::new(sx, sy, sx + w, sy + e), rop & 0xff_ffff) }
    fn StretchBlt(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, sw: i32, sh: i32, rop: u32) -> i32 { blit(h, Rect::new(x, y, x + w, y + e), from, Rect::new(sx, sy, sx + sw, sy + sh), rop & 0xff_ffff) }
    fn MaskBlt(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, mask: usize, mx: i32, my: i32, rop: u32) -> i32 {
        let Some(m) = bitmap(mask) else { return BitBlt(h, x, y, w, e, from, sx, sy, rop) };
        for j in 0..e { let mut i = 0; while i < w { let on = |i: i32| mx + i < m.w && my + j < m.h && m.get(mx + i, my + j) & 0xffffff != 0; let (o, a) = (on(i), i); while i < w && on(i) == o { i += 1; } BitBlt(h, x + a, y + j, i - a, 1, from, sx + a, sy + j, if o { rop & 0xff_ffff } else { rop >> 8 & 0xff_0000 }); } }
        1
    }
    fn GdiAlphaBlend(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, sw: i32, sh: i32, f: u32) -> i32 { let Some((b, s)) = source(from, Rect::new(sx, sy, sx + sw, sy + sh)) else { return 0 }; on(h, |d, t| t.blend(d.r(Rect::new(x, y, x + w, y + e)), &b, s, f >> 16 & 255, f >> 24 & 1 != 0)) }
    fn AlphaBlend(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, sw: i32, sh: i32, f: u32) -> i32 { GdiAlphaBlend(h, x, y, w, e, from, sx, sy, sw, sh, f) }
    fn GdiTransparentBlt(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, sw: i32, sh: i32, c: u32) -> i32 { let Some((b, s)) = source(from, Rect::new(sx, sy, sx + sw, sy + sh)) else { return 0 }; on(h, |d, t| t.all_but(d.r(Rect::new(x, y, x + w, y + e)), &b, s, swap(c & 0xffffff))) }
    fn TransparentBlt(h: usize, x: i32, y: i32, w: i32, e: i32, from: usize, sx: i32, sy: i32, sw: i32, sh: i32, c: u32) -> i32 { GdiTransparentBlt(h, x, y, w, e, from, sx, sy, sw, sh, c) }
    fn GdiGradientFill(h: usize, v: *const u8, nv: u32, m: *const u32, n: u32, how: u32) -> i32 { gradient(h, v, nv, m, n, how) }
    fn GradientFill(h: usize, v: *const u8, nv: u32, m: *const u32, n: u32, how: u32) -> i32 { gradient(h, v, nv, m, n, how) }

    fn CreateCompatibleBitmap(h: usize, w: i32, e: i32) -> usize { if w < 0 || e < 0 { return 0 } let mono = dc(h).is_some_and(|d| d.mem && d.bits.mono()); give(Obj::Bitmap(Arc::new(if mono { Bits::new(w, e, 1, true, Vec::new(), false) } else { Bits::screen(w, e) }))) }
    fn CreateBitmap(w: i32, h: i32, planes: u32, bpp: u32, p: *const u8) -> usize {
        let bpp = match planes * bpp { 0 | 1 => 1, n @ (4 | 8 | 16 | 24) => n as u16, _ => 32 };
        let b = Bits::new(w, h, bpp, true, Vec::new(), false);
        // (its rows are whole words here, not whole four bytes)
        if !p.is_null() { let n = (b.w as usize * bpp as usize).div_ceil(16) * 2; for y in 0..b.h { std::ptr::copy_nonoverlapping(p.add(y as usize * n), b.row(y), n); } }
        give(Obj::Bitmap(Arc::new(b)))
    }
    fn CreateBitmapIndirect(b: *const u8) -> usize { let i = b as *const i32; CreateBitmap(*i.add(1), *i.add(2), *(b.add(16) as *const u16) as u32, *(b.add(18) as *const u16) as u32, *(b.add(24) as *const usize) as _) }
    fn CreateDiscardableBitmap(h: usize, w: i32, e: i32) -> usize { CreateCompatibleBitmap(h, w, e) }
    fn CreateDIBSection(h: usize, i: *const u8, how: u32, bits: *mut usize, map: usize, at: u32) -> usize {
        let Some(i) = info(i) else { set_error(err::PARAMETER); return 0 };
        let mut b = Bits::shared(i.w, i.h, i.bpp, i.down, i.colors);
        b.five_six_five = i.five;
        if !bits.is_null() { *bits = b.base; }
        give(Obj::Bitmap(Arc::new(b)))
    }
    fn CreateDIBitmap(h: usize, head: *const u8, f: u32, bits: usize, i: *const u8, how: u32) -> usize {
        let Some(d) = info(head) else { return 0 };
        let b = Arc::new(Bits::screen(d.w, d.h));
        if f & 4 != 0 { if let Some(s) = info(i).and_then(|i| i.bits(bits)) { Surf { clip: region::of(b.rect()), bits: b.clone(), x: 0, y: 0, seen: None }.copy(b.rect(), &s, s.rect(), 0xcc, &Ink::None, None, false); } }
        give(Obj::Bitmap(b))
    }
    fn GetDIBits(h: usize, b: usize, from: u32, n: u32, to: *mut u8, i: *mut u8, how: u32) -> i32 {
        let Some(b) = bitmap(b) else { return 0 };
        if *(i.add(14) as *const u16) == 0 { let v = header(&b); std::ptr::copy_nonoverlapping(v.as_ptr().add(4), i.add(4), 36); *(i.add(8) as *mut i32) = b.h; return b.h }
        let Some(f) = info(i) else { return 0 };
        *(i.add(20) as *mut u32) = (draw::stride(f.w, f.bpp) * f.h as usize) as u32;
        if f.bpp <= 8 { let c = if b.bpp == f.bpp { b.colors.lock().unwrap().clone() } else { standard_colors(f.bpp) }; for (k, c) in c.iter().enumerate().take(1 << f.bpp) { *(i.add(*(i as *const u32) as usize) as *mut u32).add(k) = *c; } }
        if to.is_null() { return b.h }
        let Some(f) = info(i) else { return 0 };
        // (only some of its rows: counted from the bottom, unless it's said to go down)
        let n = (n as i32).min(f.h - from as i32).max(0);
        let t = Bits::theirs(to as usize, f.w, n.max(1), f.bpp, f.down, f.colors.clone());
        for y in 0..n { let sy = if f.down { from as i32 + y } else { b.h - from as i32 - n + y }; for x in 0..f.w.min(b.w) { if sy >= 0 && sy < b.h { t.set(x, y, b.get(x, sy)); } } }
        n
    }
    fn SetDIBits(h: usize, b: usize, from: u32, n: u32, bits: usize, i: *const u8, how: u32) -> i32 {
        let (Some(b), Some(mut f)) = (bitmap(b), info(i)) else { return 0 };
        let all = f.h;
        f.h = (n as i32).min(all).max(1);
        let Some(s) = f.bits(bits) else { return 0 };
        for y in 0..s.h { let ty = if f.down { from as i32 + y } else { b.h - from as i32 - s.h + y }; for x in 0..s.w.min(b.w) { if ty >= 0 && ty < b.h { b.set(x, ty, s.get(x, y)); } } }
        s.h
    }
    fn SetDIBitsToDevice(h: usize, x: i32, y: i32, w: u32, e: u32, sx: i32, sy: i32, from: u32, n: u32, bits: usize, i: *const u8, how: u32) -> i32 { to_device(h, Rect::new(x, y, x + w as i32, y + e as i32), Rect::new(sx, sy, sx + w as i32, sy + e as i32), bits, i, 0xcc0020) }
    fn StretchDIBits(h: usize, x: i32, y: i32, w: i32, e: i32, sx: i32, sy: i32, sw: i32, sh: i32, bits: usize, i: *const u8, how: u32, rop: u32) -> i32 { to_device(h, Rect::new(x, y, x + w, y + e), Rect::new(sx, sy, sx + sw, sy + sh), bits, i, rop) }
    fn SetDIBColorTable(h: usize, from: u32, n: u32, c: *const u32) -> u32 { let Some(d) = dc(h) else { return 0 }; let mut t = d.bits.colors.lock().unwrap(); let mut k = 0; for i in 0..n as usize { if let Some(x) = t.get_mut(from as usize + i) { *x = *c.add(i) & 0xffffff; k += 1; } } k }
    fn GetDIBColorTable(h: usize, from: u32, n: u32, c: *mut u32) -> u32 { let Some(d) = dc(h) else { return 0 }; let t = d.bits.colors.lock().unwrap(); let mut k = 0; for i in 0..n as usize { if let Some(x) = t.get(from as usize + i) { *c.add(i) = *x; k += 1; } } k }
    fn GetBitmapBits(h: usize, n: i32, to: *mut u8) -> i32 { let Some(b) = bitmap(h) else { return 0 }; let s = (b.w as usize * b.bpp as usize).div_ceil(16) * 2; let mut k = 0; for y in 0..b.h { let m = s.min(n as usize - k); std::ptr::copy_nonoverlapping(b.row(y), to.add(k), m); k += m; if k >= n as usize { break } } k as i32 }
    fn SetBitmapBits(h: usize, n: u32, from: *const u8) -> i32 { let Some(b) = bitmap(h) else { return 0 }; let s = (b.w as usize * b.bpp as usize).div_ceil(16) * 2; let mut k = 0; for y in 0..b.h { let m = s.min(n as usize - k); std::ptr::copy_nonoverlapping(from.add(k), b.row(y), m); k += m; if k >= n as usize { break } } k as i32 }
    fn GetBitmapDimensionEx(h: usize, p: *mut Point) -> i32 { *p = Point::default(); 1 }

    fn CreateFontIndirectW(p: *const u8) -> usize { make_font(asked_w(p)) }
    fn CreateFontIndirectA(p: *const u8) -> usize { make_font(asked_a(p)) }
    fn CreateFontIndirectExW(p: *const u8) -> usize { make_font(asked_w(p)) }
    fn CreateFontW(height: i32, width: i32, turn: i32, o: i32, weight: i32, italic: u32, under: u32, strike: u32, charset: u32, a: u32, b: u32, c: u32, family: u32, name: *const u16) -> usize { make_font(text::Asked { height, width, turn, weight, italic: italic != 0, under: under != 0, strike: strike != 0, charset: charset as u8, rest: [a as u8, b as u8, c as u8], family: family as u8, name: wide(name) }) }
    fn CreateFontA(height: i32, width: i32, turn: i32, o: i32, weight: i32, italic: u32, under: u32, strike: u32, charset: u32, a: u32, b: u32, c: u32, family: u32, name: *const u8) -> usize { make_font(text::Asked { height, width, turn, weight, italic: italic != 0, under: under != 0, strike: strike != 0, charset: charset as u8, rest: [a as u8, b as u8, c as u8], family: family as u8, name: narrow(name) }) }
    fn GetTextMetricsW(h: usize, to: *mut u8) -> i32 { metrics(h, to, true) }
    fn GetTextMetricsA(h: usize, to: *mut u8) -> i32 { metrics(h, to, false) }
    fn GetTextFaceW(h: usize, n: i32, to: *mut u16) -> i32 { let Some(d) = dc(h) else { return 0 }; let t = w(&face_said(&font(d.font))); if to.is_null() { return t.len() as i32 + 1 } let k = t.len().min((n.max(1) - 1) as usize); put(&t[..k], to, n as usize) as i32 + 1 }
    fn GetTextFaceA(h: usize, n: i32, to: *mut u8) -> i32 { let Some(d) = dc(h) else { return 0 }; let t = face_said(&font(d.font)).into_bytes(); if to.is_null() { return t.len() as i32 + 1 } let k = t.len().min((n.max(1) - 1) as usize); put(&t[..k], to, n as usize) as i32 + 1 }
    fn GetTextCharset(h: usize) -> i32 { 0 }
    fn GetTextCharsetInfo(h: usize, p: usize, f: u32) -> i32 { 0 }
    fn TranslateCharsetInfo(from: usize, to: *mut u32, how: u32) -> i32 { *to = if how == 1 { from as u32 } else { 0 }; *to.add(1) = 65001; for i in 2..8 { *to.add(i) = 0; } 1 }
    fn GetFontData(h: usize, t: u32, at: u32, to: usize, n: u32) -> u32 { u32::MAX }
    fn GetTextExtentPoint32W(h: usize, t: *const u16, n: i32, p: *mut Point) -> i32 { match extent(h, &letters_w(t, n)) { Some((x, y)) => { *p = Point { x, y }; 1 } None => 0 } }
    fn GetTextExtentPoint32A(h: usize, t: *const u8, n: i32, p: *mut Point) -> i32 { match extent(h, &letters(t, n)) { Some((x, y)) => { *p = Point { x, y }; 1 } None => 0 } }
    fn GetTextExtentPointW(h: usize, t: *const u16, n: i32, p: *mut Point) -> i32 { GetTextExtentPoint32W(h, t, n, p) }
    fn GetTextExtentPointA(h: usize, t: *const u8, n: i32, p: *mut Point) -> i32 { GetTextExtentPoint32A(h, t, n, p) }
    fn GetTextExtentExPointW(h: usize, t: *const u16, n: i32, most: i32, fit: *mut i32, each: *mut i32, p: *mut Point) -> i32 {
        let Some(d) = dc(h) else { return 0 };
        let f = font_in(&d);
        let (mut x, mut k) = (0, 0);
        for (i, (_, a)) in f.laid(slice(t, n), d.extra).iter().enumerate() { x += a; if fit.is_null() || x <= most { k = i as i32 + 1; if !each.is_null() { *each.add(i) = x; } } }
        if !fit.is_null() { *fit = k; }
        if !p.is_null() { *p = Point { x, y: f.height() }; }
        1
    }
    fn GetTextExtentExPointA(h: usize, t: *const u8, n: i32, most: i32, fit: *mut i32, each: *mut i32, p: *mut Point) -> i32 {
        let Some(d) = dc(h) else { return 0 };
        let f = font_in(&d);
        let s = String::from_utf8_lossy(slice(t, n)).into_owned();
        let (mut x, mut k, mut at) = (0, 0, 0);
        for c in s.chars() { x += f.advance(c) + d.extra; for _ in 0..c.len_utf8() { if at < n { if !each.is_null() && (fit.is_null() || x <= most) { *each.add(at as usize) = x; } at += 1; } } if fit.is_null() || x <= most { k = at; } }
        if !fit.is_null() { *fit = k; }
        if !p.is_null() { *p = Point { x, y: f.height() }; }
        1
    }
    fn GetCharWidth32W(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { let Some(d) = dc(h) else { return 0 }; let f = font_in(&d); for c in a..=b { *to.add((c - a) as usize) = f.advance(char::from_u32(c).unwrap_or(' ')); } 1 }
    fn GetCharWidth32A(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { GetCharWidth32W(h, a, b, to) }
    fn GetCharWidthW(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { GetCharWidth32W(h, a, b, to) }
    fn GetCharWidthA(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { GetCharWidth32W(h, a, b, to) }
    fn GetCharABCWidthsW(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { let Some(d) = dc(h) else { return 0 }; let f = font_in(&d); for c in a..=b { let p = to.add((c - a) as usize * 3); *p = 0; *p.add(1) = f.advance(char::from_u32(c).unwrap_or(' ')); *p.add(2) = 0; } 1 }
    fn GetCharABCWidthsA(h: usize, a: u32, b: u32, to: *mut i32) -> i32 { GetCharABCWidthsW(h, a, b, to) }
    fn GetCharABCWidthsFloatA(h: usize, a: u32, b: u32, to: *mut f32) -> i32 { let Some(d) = dc(h) else { return 0 }; let f = font_in(&d); for c in a..=b { let p = to.add((c - a) as usize * 3); *p = 0.0; *p.add(1) = f.advance(char::from_u32(c).unwrap_or(' ')) as f32; *p.add(2) = 0.0; } 1 }
    fn GetGlyphIndicesW(h: usize, t: *const u16, n: i32, to: *mut u16, f: u32) -> u32 { for i in 0..n.max(0) as usize { *to.add(i) = *t.add(i); } n as u32 }
    fn GetOutlineTextMetricsW(h: usize, n: u32, to: *mut u8) -> u32 { 0 }
    fn GetOutlineTextMetricsA(h: usize, n: u32, to: *mut u8) -> u32 { 0 }
    fn UpdateColors(h: usize) -> i32 { 1 }
    // GCP_RESULTS: the letters 8, their order 16, how far each moves 24, where each begins 32, kinds 40, glyphs 48, how many 56, how many fit 60.
    fn GetCharacterPlacementW(h: usize, t: *const u16, n: i32, most: i32, r: *mut u8, f: u32) -> u32 {
        let Some(d) = dc(h) else { return 0 };
        let all = font_in(&d).laid(slice(t, n), d.extra);
        let (q, room) = (|o: usize| *(r.add(o) as *const usize), *(r.add(56) as *const u32) as usize);
        let (mut x, mut k) = (0, 0);
        for (i, (_, a)) in all.iter().enumerate().take(room) {
            if f & 0x10_0000 != 0 && x + a > most { break }
            if q(8) != 0 { *(q(8) as *mut u16).add(i) = *t.add(i); }
            if q(16) != 0 { *(q(16) as *mut u32).add(i) = i as u32; }
            if q(24) != 0 { *(q(24) as *mut i32).add(i) = *a; }
            if q(32) != 0 { *(q(32) as *mut i32).add(i) = x; }
            if q(48) != 0 { *(q(48) as *mut u16).add(i) = *t.add(i); }
            x += a;
            k = i + 1;
        }
        *(r.add(56) as *mut u32) = k as u32;
        *(r.add(60) as *mut i32) = k as i32;
        (font_in(&d).height() as u32) << 16 | x as u32 & 0xffff
    }
    fn GetFontLanguageInfo(h: usize) -> u32 { 0 }
    fn TextOutW(h: usize, x: i32, y: i32, t: *const u16, n: i32) -> i32 { text_out(h, x, y, 0, std::ptr::null(), slice(t, n), std::ptr::null()) }
    fn TextOutA(h: usize, x: i32, y: i32, t: *const u8, n: i32) -> i32 { text_out(h, x, y, 0, std::ptr::null(), &letters(t, n.max(0)), std::ptr::null()) }
    fn ExtTextOutW(h: usize, x: i32, y: i32, f: u32, r: *const Rect, t: *const u16, n: u32, dx: *const i32) -> i32 { text_out(h, x, y, f, r, slice(t, n as i32), dx) }
    fn ExtTextOutA(h: usize, x: i32, y: i32, f: u32, r: *const Rect, t: *const u8, n: u32, dx: *const i32) -> i32 { let v = letters(t, n as i32); text_out(h, x, y, f, r, &v, if v.len() == n as usize { dx } else { std::ptr::null() }) }
    fn PolyTextOutW(h: usize, p: *const u8, n: i32) -> i32 { for i in 0..n.max(0) as usize { let p = p.add(i * 56); ExtTextOutW(h, *(p as *const i32), *(p as *const i32).add(1), *(p as *const u32).add(6), p.add(28) as _, *(p.add(16) as *const usize) as _, *(p as *const u32).add(2), *(p.add(48) as *const usize) as _); } 1 }
    fn EnumFontFamiliesExW(h: usize, lf: *const u8, f: Back, with: isize, flags: u32) -> i32 { let a = asked_w(lf); each_family(h, &a.name, a.charset, f, with, true) }
    fn EnumFontFamiliesExA(h: usize, lf: *const u8, f: Back, with: isize, flags: u32) -> i32 { let a = asked_a(lf); each_family(h, &a.name, a.charset, f, with, false) }
    fn EnumFontFamiliesW(h: usize, n: *const u16, f: Back, with: isize) -> i32 { each_family(h, &wide(n), 0, f, with, true) }
    fn EnumFontFamiliesA(h: usize, n: *const u8, f: Back, with: isize) -> i32 { each_family(h, &narrow(n), 0, f, with, false) }
    fn EnumFontsW(h: usize, n: *const u16, f: Back, with: isize) -> i32 { each_family(h, &wide(n), 0, f, with, true) }
    fn EnumFontsA(h: usize, n: *const u8, f: Back, with: isize) -> i32 { each_family(h, &narrow(n), 0, f, with, false) }

    fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> usize { give(Obj::Region(region::of(Rect::new(l, t, r, b).sorted()))) }
    fn CreateRectRgnIndirect(r: *const Rect) -> usize { give(Obj::Region(region::of((*r).sorted()))) }
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> usize { give(Obj::Region(shape_region(&vec![round_path(Rect::new(l, t, r, b), w, h)], true))) }
    fn CreateEllipticRgn(l: i32, t: i32, r: i32, b: i32) -> usize { give(Obj::Region(shape_region(&vec![draw::arc((l as f64, t as f64, r as f64, b as f64), 0.0, std::f64::consts::TAU)], true))) }
    fn CreateEllipticRgnIndirect(r: *const Rect) -> usize { let r = *r; CreateEllipticRgn(r.l, r.t, r.r, r.b) }
    fn CreatePolygonRgn(p: *const Point, n: i32, how: i32) -> usize { give(Obj::Region(shape_region(&vec![slice(p, n).iter().map(|p| (p.x as f64, p.y as f64)).collect()], how == 2))) }
    fn CreatePolyPolygonRgn(p: *const Point, n: *const i32, c: i32, how: i32) -> usize { let mut at = 0; let v = slice(n, c).iter().map(|n| { let s = slice(p.add(at), *n); at += *n as usize; s.iter().map(|p| (p.x as f64, p.y as f64)).collect() }).collect(); give(Obj::Region(shape_region(&v, how == 2))) }
    fn SetRectRgn(h: usize, l: i32, t: i32, r: i32, b: i32) -> i32 { (set_region(h, region::of(Rect::new(l, t, r, b).sorted())) != 0) as i32 }
    fn CombineRgn(to: usize, a: usize, b: usize, how: i32) -> i32 {
        let Some(x) = region_of(a) else { return 0 };
        let r = if how == 5 { x } else { let Some(y) = region_of(b) else { return 0 }; match how { 1 => region::tidy(region::and(&x, &y)), 2 => region::or(&x, &y), 3 => region::xor(&x, &y), _ => region::tidy(region::minus(&x, &y)) } };
        set_region(to, r)
    }
    fn OffsetRgn(h: usize, x: i32, y: i32) -> i32 { match region_of(h) { Some(r) => set_region(h, region::moved(&r, x, y)), None => 0 } }
    fn GetRgnBox(h: usize, r: *mut Rect) -> i32 { match region_of(h) { Some(x) => { *r = region::around(&x); kind(&x) } None => 0 } }
    fn PtInRegion(h: usize, x: i32, y: i32) -> i32 { region_of(h).is_some_and(|r| r.iter().any(|r| r.has(x, y))) as i32 }
    fn RectInRegion(h: usize, r: *const Rect) -> i32 { let q = (*r).sorted(); region_of(h).is_some_and(|x| x.iter().any(|a| !a.and(&q).empty())) as i32 }
    fn EqualRgn(a: usize, b: usize) -> i32 { match (region_of(a), region_of(b)) { (Some(a), Some(b)) => region::same(&a, &b) as i32, _ => 0 } }
    fn GetRegionData(h: usize, n: u32, to: *mut u32) -> u32 { let Some(r) = region_of(h) else { return 0 }; let need = 32 + r.len() as u32 * 16; if to.is_null() || n < need { return need } *to = 32; *to.add(1) = 1; *to.add(2) = r.len() as u32; *to.add(3) = r.len() as u32 * 16; *(to.add(4) as *mut Rect) = region::around(&r); for (i, x) in r.iter().enumerate() { *(to.add(8) as *mut Rect).add(i) = *x; } need }
    fn ExtCreateRegion(x: usize, n: u32, d: *const u32) -> usize { let c = *d.add(2); let r = slice(d.add(8) as *const Rect, c as i32).iter().fold(Vec::new(), |o, r| region::or(&o, &[*r])); give(Obj::Region(r)) }
    fn FillRgn(h: usize, r: usize, b: usize) -> i32 { let (Some(r), b) = (region_of(r), brush_of(b)) else { return 0 }; on(h, |d, s| for r in &r { s.fill(&d.r(*r), &d.ink_of(&b), 13); }) }
    fn PaintRgn(h: usize, r: usize) -> i32 { let Some(r) = region_of(r) else { return 0 }; on(h, |d, s| for r in &r { s.fill(&d.r(*r), &d.brush_ink(), d.rop); }) }
    fn InvertRgn(h: usize, r: usize) -> i32 { let Some(r) = region_of(r) else { return 0 }; on(h, |d, s| for r in &r { s.pattern(&d.r(*r), &Ink::None, 0x55); }) }
    fn FrameRgn(h: usize, r: usize, b: usize, w: i32, e: i32) -> i32 { let (Some(r), b) = (region_of(r), brush_of(b)) else { return 0 }; let mut inner = r.clone(); for (x, y) in [(w, 0), (-w, 0), (0, e), (0, -e)] { inner = region::and(&inner, &region::moved(&r, x, y)); } on(h, |d, s| for r in region::minus(&r, &inner) { s.fill(&d.r(r), &d.ink_of(&b), 13); }) }
    fn SelectClipRgn(h: usize, r: usize) -> i32 { if r == 0 { return with(h, 0, |d| { d.clip = None; 2 }) } let Some(r) = region_of(r) else { return 0 }; with(h, 0, |d| { let k = kind(&r); d.clip = Some(r); k }) }
    fn ExtSelectClipRgn(h: usize, r: usize, how: i32) -> i32 { if r == 0 { return if how == 5 { SelectClipRgn(h, 0) } else { 0 } } let Some(r) = region_of(r) else { return 0 }; let Some(mut d) = dc(h) else { return 0 }; let k = combine(&mut d, r, how); with(h, k, |x| { x.clip = d.clip; k }) }
    fn IntersectClipRect(h: usize, l: i32, t: i32, r: i32, b: i32) -> i32 { let Some(mut d) = dc(h) else { return 0 }; let q = d.r(Rect::new(l, t, r, b)).sorted(); let k = combine(&mut d, region::of(q), 1); with(h, k, |x| { x.clip = d.clip; k }) }
    fn ExcludeClipRect(h: usize, l: i32, t: i32, r: i32, b: i32) -> i32 { let Some(mut d) = dc(h) else { return 0 }; let q = d.r(Rect::new(l, t, r, b)).sorted(); let k = combine(&mut d, region::of(q), 4); with(h, k, |x| { x.clip = d.clip; k }) }
    fn OffsetClipRgn(h: usize, x: i32, y: i32) -> i32 { with(h, 0, |d| { if let Some(c) = &mut d.clip { *c = region::moved(c, x, y); kind(c) } else { 2 } }) }
    fn GetClipBox(h: usize, r: *mut Rect) -> i32 {
        let Some(d) = dc(h) else { return 0 };
        if d.hwnd == 0 && !d.mem { *r = d.size(); return 2 }
        let s = d.surf();
        let a = region::around(&s.clip).moved(-s.x, -s.y);
        let (p, q) = (d.back(Point { x: a.l, y: a.t }), d.back(Point { x: a.r, y: a.b }));
        *r = if s.clip.is_empty() { Rect::default() } else { Rect::new(p.x, p.y, q.x, q.y) };
        kind(&s.clip)
    }
    fn GetClipRgn(h: usize, r: usize) -> i32 { let Some(d) = dc(h) else { return -1 }; match d.clip { Some(c) => { set_region(r, c); 1 } None => 0 } }
    fn GetRandomRgn(h: usize, r: usize, k: i32) -> i32 { GetClipRgn(h, r) }
    fn PtVisible(h: usize, x: i32, y: i32) -> i32 { let Some(d) = dc(h) else { return 0 }; let (p, s) = (d.p(Point { x, y }), d.surf()); s.clip.iter().any(|r| r.has(p.0 + s.x, p.1 + s.y)) as i32 }
    fn RectVisible(h: usize, r: *const Rect) -> i32 { let Some(d) = dc(h) else { return 0 }; if d.hwnd == 0 && !d.mem { return 1 } let (q, s) = (d.r(*r).sorted(), d.surf()); let q = q.moved(s.x, s.y); s.clip.iter().any(|r| !r.and(&q).empty()) as i32 }

    fn CreatePalette(p: *const u16) -> usize { let n = *p.add(1) as usize; give(Obj::Palette((0..n).map(|i| (p.add(2) as *const u32).add(i).read_unaligned() & 0xffffff).collect())) }
    fn CreateHalftonePalette(h: usize) -> usize { give(Obj::Palette(standard_colors(8).into_iter().map(swap).collect())) }
    fn SelectPalette(h: usize, p: usize, back: i32) -> usize { with(h, 0, |d| std::mem::replace(&mut d.palette, p)) }
    fn RealizePalette(h: usize) -> u32 { 0 }
    fn ResizePalette(p: usize, n: u32) -> i32 { g(|g| match g.all.get_mut(&p) { Some(Obj::Palette(v)) => { v.resize(n as usize, 0); 1 } _ => 0 }) }
    fn SetPaletteEntries(p: usize, from: u32, n: u32, c: *const u32) -> u32 { g(|g| match g.all.get_mut(&p) { Some(Obj::Palette(v)) => { for i in 0..n as usize { if let Some(x) = v.get_mut(from as usize + i) { *x = *c.add(i) & 0xffffff; } } n } _ => 0 }) }
    fn GetPaletteEntries(p: usize, from: u32, n: u32, c: *mut u32) -> u32 { let Some(Obj::Palette(v)) = obj(p) else { return 0 }; if c.is_null() { return v.len() as u32 } for i in 0..n as usize { *c.add(i) = v.get(from as usize + i).copied().unwrap_or(0); } n }
    fn GetSystemPaletteEntries(h: usize, from: u32, n: u32, c: usize) -> u32 { 0 }
    fn GetNearestPaletteIndex(p: usize, c: u32) -> u32 { let Some(Obj::Palette(v)) = obj(p) else { return u32::MAX }; let d = |a: u32, s: u32| { let d = (a >> s & 255) as i32 - (c >> s & 255) as i32; d * d }; v.iter().enumerate().min_by_key(|(_, x)| d(**x, 0) + d(**x, 8) + d(**x, 16)).map_or(0, |x| x.0 as u32) }
    fn GetNearestColor(h: usize, c: u32) -> u32 { if c >> 24 == 1 { return with(h, 0, |d| d.palette).checked_sub(0).and_then(|p| match obj(p) { Some(Obj::Palette(v)) => v.get((c & 0xffff) as usize).copied(), _ => None }).unwrap_or(0) } c & 0xffffff }
}

fn standard_colors(bpp: u16) -> Vec<u32> { Bits::new(1, 1, bpp, true, Vec::new(), true).colors.lock().unwrap().clone() }
/// What a font says it's called: what was asked for, so a program that looks for its own choice finds it.
fn face_said(f: &text::Font) -> String { if f.asked.name.is_empty() { "Segoe UI".into() } else { f.asked.name.clone() } }
pub fn frame_path(r: Rect) -> Path { box_of(r) }
#[allow(dead_code)]
const UNUSED: (usize, usize, usize) = (WHITE_PEN, NULL_PEN, NULL_BRUSH);
