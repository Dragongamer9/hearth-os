//! Pixels: bitmaps of every depth, and filling, lines and copying on them.

use std::sync::{Arc, Mutex};

use super::region::{self, Rect, Region};

/// A picture in memory. Colors are 0xAARRGGBB here, however they're kept.
pub struct Bits { pub w: i32, pub h: i32, pub bpp: u16, pub at: usize, pub step: isize, pub colors: Mutex<Vec<u32>>, pub dib: bool, pub five_six_five: bool, pub base: usize, own: Own }
enum Own { Heap(usize, std::alloc::Layout), Map(usize, usize), No }
unsafe impl Send for Bits {}
unsafe impl Sync for Bits {}
impl Drop for Bits { fn drop(&mut self) { match self.own { Own::Heap(p, l) => unsafe { std::alloc::dealloc(p as _, l) }, Own::Map(p, n) => unsafe { libc::munmap(p as _, n); }, Own::No => {} } } }

pub fn stride(w: i32, bpp: u16) -> usize { (w as usize * bpp as usize).div_ceil(32) * 4 }

impl Bits {
    /// `down`: its first row is the top one.
    pub fn new(w: i32, h: i32, bpp: u16, down: bool, colors: Vec<u32>, dib: bool) -> Bits {
        let (w, h) = (w.clamp(1, 32767), h.clamp(1, 32767));
        let s = stride(w, bpp);
        let l = std::alloc::Layout::from_size_align(s * h as usize, 64).expect("a size");
        let p = unsafe { std::alloc::alloc_zeroed(l) } as usize;
        if p == 0 { std::alloc::handle_alloc_error(l) }
        Self::over(p, (w, h), bpp, down, colors, dib, Own::Heap(p, l))
    }
    /// One in memory a program reads and writes itself (CreateDIBSection).
    pub fn shared(w: i32, h: i32, bpp: u16, down: bool, colors: Vec<u32>) -> Bits {
        let n = (stride(w, bpp) * h as usize).next_multiple_of(4096);
        let p = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
        if p == libc::MAP_FAILED { return Self::new(w, h, bpp, down, colors, true) }
        Self::over(p as usize, (w, h), bpp, down, colors, true, Own::Map(p as usize, n))
    }
    /// Somebody else's memory, for as long as they say.
    pub fn theirs(p: usize, w: i32, h: i32, bpp: u16, down: bool, colors: Vec<u32>) -> Bits { Self::over(p, (w, h), bpp, down, colors, true, Own::No) }
    fn over(p: usize, (w, h): (i32, i32), bpp: u16, down: bool, colors: Vec<u32>, dib: bool, own: Own) -> Bits {
        let s = stride(w, bpp);
        let (at, step) = if down { (p, s as isize) } else { (p + s * (h as usize - 1), -(s as isize)) };
        let colors = if colors.is_empty() && bpp <= 8 { standard(bpp) } else { colors };
        Bits { w, h, bpp, at, step, colors: Mutex::new(colors), dib, five_six_five: false, base: p, own }
    }
    pub fn screen(w: i32, h: i32) -> Bits { Self::new(w, h, 32, true, Vec::new(), false) }
    pub fn mono(&self) -> bool { self.bpp == 1 && !self.dib }

    #[inline]
    pub fn row(&self, y: i32) -> *mut u8 { (self.at as isize + self.step * y as isize) as *mut u8 }
    /// Part of a row of a picture with 32 bits for each pixel.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub fn line(&self, y: i32, a: i32, b: i32) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut((self.row(y) as *mut u32).add(a as usize), (b - a) as usize) } }
    fn index(&self, x: i32, y: i32) -> usize {
        unsafe { let r = self.row(y); match self.bpp { 1 => (*r.add(x as usize / 8) >> (7 - x % 8) & 1) as usize, 4 => (*r.add(x as usize / 2) >> if x % 2 == 0 { 4 } else { 0 } & 15) as usize, _ => *r.add(x as usize) as usize } }
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        unsafe {
            let r = self.row(y);
            match self.bpp {
                32 => *(r as *const u32).add(x as usize),
                24 => { let p = r.add(x as usize * 3); *p as u32 | (*p.add(1) as u32) << 8 | (*p.add(2) as u32) << 16 }
                16 => { let v = (r as *const u16).add(x as usize).read_unaligned() as u32; let f = |v: u32| v << 3 | v >> 2; if self.five_six_five { f(v >> 11) << 16 | ((v >> 5 & 63) << 2 | (v >> 9 & 3)) << 8 | f(v & 31) } else { f(v >> 10 & 31) << 16 | f(v >> 5 & 31) << 8 | f(v & 31) } }
                _ => self.colors.lock().unwrap().get(self.index(x, y)).copied().unwrap_or(0),
            }
        }
    }
    pub fn set(&self, x: i32, y: i32, v: u32) {
        unsafe {
            let r = self.row(y);
            match self.bpp {
                32 => *(r as *mut u32).add(x as usize) = v,
                24 => { let p = r.add(x as usize * 3); *p = v as u8; *p.add(1) = (v >> 8) as u8; *p.add(2) = (v >> 16) as u8; }
                16 => { let (a, b, c) = (v >> 19 & 31, v >> 8 & 255, v >> 3 & 31); (r as *mut u16).add(x as usize).write_unaligned(if self.five_six_five { a << 11 | (b >> 2) << 5 | c } else { a << 10 | (b >> 3) << 5 | c } as u16) }
                _ => {
                    let i = nearest(&self.colors.lock().unwrap(), v) as u8;
                    match self.bpp { 1 => { let (p, m) = (r.add(x as usize / 8), 0x80u8 >> (x % 8)); *p = if i != 0 { *p | m } else { *p & !m }; } 4 => { let p = r.add(x as usize / 2); *p = if x % 2 == 0 { *p & 15 | i << 4 } else { *p & 0xf0 | i }; } _ => *r.add(x as usize) = i }
                }
            }
        }
    }
    pub fn rect(&self) -> Rect { Rect::size(self.w, self.h) }
    /// The same picture with 32 bits for each pixel, on its own.
    pub fn copied(&self) -> Bits { let b = Bits::screen(self.w, self.h); for y in 0..self.h { if self.bpp == 32 { b.line(y, 0, self.w).copy_from_slice(self.line(y, 0, self.w)); } else { for x in 0..self.w { b.set(x, y, self.get(x, y)); } } } b }
}

fn standard(bpp: u16) -> Vec<u32> {
    const SIXTEEN: [u32; 16] = [0, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xc0c0c0, 0x808080, 0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff];
    match bpp { 1 => vec![0, 0xffffff], 4 => SIXTEEN.into(), _ => { let mut v: Vec<u32> = SIXTEEN.into(); for r in 0..6 { for g in 0..6 { for b in 0..6 { v.push((r * 51) << 16 | (g * 51) << 8 | (b * 51)); } } } v.resize(256, 0); v } }
}
fn nearest(p: &[u32], v: u32) -> usize {
    let v = v & 0xffffff;
    if let Some(i) = p.iter().position(|c| c & 0xffffff == v) { return i }
    let d = |a: u32, s: u32| { let d = (a >> s & 255) as i32 - (v >> s & 255) as i32; d * d };
    p.iter().enumerate().min_by_key(|(_, c)| d(**c, 0) + d(**c, 8) + d(**c, 16)).map_or(0, |x| x.0)
}

/// COLORREF (red first) to the way pixels are kept, and back: it's the same swap.
pub fn swap(c: u32) -> u32 { (c & 255) << 16 | c & 0xff00 | c >> 16 & 255 }

/// `a` of 255 parts of `top` over `under`.
#[inline]
pub fn mix(under: u32, top: u32, a: u32) -> u32 {
    if a >= 255 { return top }
    if a == 0 { return under }
    let f = |s: u32| { let (u, t) = (under >> s & 255, top >> s & 255); (u * (255 - a) + t * a + 127) / 255 };
    f(16) << 16 | f(8) << 8 | f(0) | under & 0xff00_0000
}

/// What a shape is filled with.
#[derive(Clone)]
pub enum Ink { None, Solid(u32), Pattern(Arc<Bits>, i32, i32), Hatch(u32, u32, Option<u32>, i32, i32) }
impl Ink {
    #[inline]
    pub fn at(&self, x: i32, y: i32) -> Option<u32> {
        match self {
            Ink::None => None,
            Ink::Solid(c) => Some(*c),
            Ink::Pattern(b, ox, oy) => Some(b.get((x - ox).rem_euclid(b.w), (y - oy).rem_euclid(b.h))),
            Ink::Hatch(kind, c, under, ox, oy) => {
                let (x, y) = ((x - ox).rem_euclid(8), (y - oy).rem_euclid(8));
                let on = match kind { 0 => y == 4, 1 => x == 4, 2 => x == y, 3 => x == 7 - y, 4 => x == 4 || y == 4, _ => x == y || x == 7 - y };
                if on { Some(*c) } else { *under }
            }
        }
    }
}

/// Where something is drawn: a picture, where (0,0) is in it, and the parts that may be touched.
#[derive(Clone)]
pub struct Surf { pub bits: Arc<Bits>, pub x: i32, pub y: i32, pub clip: Region, pub seen: Seen }
/// What was drawn on since it was last shown, for a window.
pub type Seen = Option<Arc<Mutex<Rect>>>;

/// The sixteen ways a pen's color and what's there make a new one (R2_…), and the 256 with a picture too.
fn two(rop: i32, p: u32, d: u32) -> u32 { match rop { 1 => 0, 2 => !(d | p), 3 => d & !p, 4 => !p, 5 => p & !d, 6 => !d, 7 => d ^ p, 8 => !(d & p), 9 => d & p, 10 => !(d ^ p), 11 => d, 12 => d | !p, 14 => p | !d, 15 => p | d, 16 => 0xffffff, _ => p } }
fn three(code: u8, p: u32, s: u32, d: u32) -> u32 {
    match code {
        0xcc => s, 0xf0 => p, 0x66 => s ^ d, 0x88 => s & d, 0xee => s | d, 0x5a => p ^ d, 0x55 => !d, 0x33 => !s, 0x00 => 0, 0xff => 0xffffff, 0x22 => !s & d, 0x44 => s & !d, 0xbb => !s | d, 0xc0 => p & s, 0xb8 => (s & d) | (!s & p), 0xe2 => (s & p) | (!s & d),
        _ => (0..8u8).filter(|i| code >> i & 1 != 0).fold(0, |o, i| o | (if i & 4 != 0 { p } else { !p }) & (if i & 2 != 0 { s } else { !s }) & (if i & 1 != 0 { d } else { !d })),
    }
}

pub type Path = Vec<Vec<(f64, f64)>>;

impl Surf {
    /// Each part of `r` that may be touched, in the picture's own numbers.
    fn parts(&self, r: &Rect) -> Region {
        let p = region::and_one(&self.clip, &r.moved(self.x, self.y).and(&self.bits.rect()));
        if let Some(s) = &self.seen { if !p.is_empty() { let mut s = s.lock().unwrap(); *s = s.or(&region::around(&p)); } }
        p
    }
    fn each(&self, r: &Rect, mut f: impl FnMut(i32, i32, u32) -> u32) {
        for p in self.parts(r) { for y in p.t..p.b {
            if self.bits.bpp == 32 { for (i, d) in self.bits.line(y, p.l, p.r).iter_mut().enumerate() { *d = f(p.l + i as i32 - self.x, y - self.y, *d); } }
            else { for x in p.l..p.r { let d = self.bits.get(x, y); self.bits.set(x, y, f(x - self.x, y - self.y, d)); } }
        } }
    }
    pub fn fill(&self, r: &Rect, ink: &Ink, rop: i32) {
        match ink {
            Ink::None => {}
            Ink::Solid(c) if rop == 13 && self.bits.bpp == 32 => for p in self.parts(r) { for y in p.t..p.b { self.bits.line(y, p.l, p.r).fill(*c); } },
            _ => self.each(r, |x, y, d| ink.at(x, y).map_or(d, |p| two(rop, p, d) & 0xffffff)),
        }
    }
    pub fn solid(&self, r: Rect, c: u32) { self.fill(&r, &Ink::Solid(c), 13) }
    pub fn pattern(&self, r: &Rect, ink: &Ink, code: u8) { self.each(r, |x, y, d| three(code, ink.at(x, y).unwrap_or(0), 0, d) & 0xffffff) }
    fn inside(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < self.bits.w && y < self.bits.h && self.clip.iter().any(|r| r.has(x, y)) }
    pub fn dot(&self, x: i32, y: i32, c: u32, rop: i32) {
        let (x, y) = (x + self.x, y + self.y);
        if self.inside(x, y) { if let Some(s) = &self.seen { let mut s = s.lock().unwrap(); *s = s.or(&Rect::new(x, y, x + 1, y + 1)); } let d = if rop == 13 { 0 } else { self.bits.get(x, y) }; self.bits.set(x, y, two(rop, c, d) & 0xffffff); }
    }
    pub fn look(&self, x: i32, y: i32) -> Option<u32> { let (x, y) = (x + self.x, y + self.y); self.inside(x, y).then(|| self.bits.get(x, y) & 0xffffff) }

    /// A line one pixel wide, its last one not drawn (as Windows does it). `dash`: how long it's drawn and left out in turn; `at`: where in that it is.
    #[allow(clippy::too_many_arguments)]
    pub fn thin(&self, a: (i32, i32), b: (i32, i32), c: u32, rop: i32, dash: &[i32], at: &mut i32, under: Option<u32>) {
        if dash.is_empty() && (a.0 == b.0 || a.1 == b.1) {
            let r = if a.1 == b.1 { if a.0 <= b.0 { Rect::new(a.0, a.1, b.0, a.1 + 1) } else { Rect::new(b.0 + 1, a.1, a.0 + 1, a.1 + 1) } } else if a.1 <= b.1 { Rect::new(a.0, a.1, a.0 + 1, b.1) } else { Rect::new(a.0, b.1 + 1, a.0 + 1, a.1 + 1) };
            return self.fill(&r, &Ink::Solid(c), rop)
        }
        let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
        let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
        let (mut x, mut y, mut e) = (a.0, a.1, dx + dy);
        let all: i32 = dash.iter().sum();
        // (one that goes far outside isn't followed all the way)
        let mut left = 200_000;
        while (x, y) != b && left > 0 {
            left -= 1;
            let on = all == 0 || { let (mut k, mut i) = (*at % all, 0); while k >= dash[i] { k -= dash[i]; i += 1; } i % 2 == 0 };
            if on { self.dot(x, y, c, rop); } else if let Some(u) = under { self.dot(x, y, u, rop); }
            *at += 1;
            let e2 = 2 * e;
            if e2 >= dy { e += dy; x += sx; }
            if e2 <= dx { e += dx; y += sy; }
        }
    }

    /// A shape out of lines. `smooth`: its edges are soft; otherwise a pixel is in it or not.
    pub fn shape(&self, path: &Path, winding: bool, smooth: bool, ink: &Ink, rop: i32) {
        if matches!(ink, Ink::None) { return }
        let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (x, y) in path.iter().flatten() { l = l.min(*x); t = t.min(*y); r = r.max(*x); b = b.max(*y); }
        if l > r { return }
        let seen = region::around(&self.clip).moved(-self.x, -self.y);
        let all = Rect::new(l.floor().max(-1e6) as i32, t.floor().max(-1e6) as i32, r.ceil().min(1e6) as i32 + 1, b.ceil().min(1e6) as i32 + 1).and(&seen);
        if all.empty() { return }
        let edges: Vec<(f64, f64, f64, f64, i32)> = path.iter().flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()]))).filter(|(a, b)| a.1 != b.1).map(|(a, b)| if a.1 < b.1 { (a.0, a.1, b.0, b.1, 1) } else { (b.0, b.1, a.0, a.1, -1) }).collect();
        let times = if smooth { 5 } else { 1 };
        let mut row = vec![0f32; all.w() as usize + 1];
        let mut cross: Vec<(f64, i32)> = Vec::new();
        for y in all.t..all.b {
            row.fill(0.0);
            let mut any = false;
            for k in 0..times {
                let at = y as f64 + (k as f64 + 0.5) / times as f64;
                cross.clear();
                for e in &edges { if at >= e.1 && at < e.3 { cross.push((e.0 + (at - e.1) * (e.2 - e.0) / (e.3 - e.1), e.4)); } }
                cross.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut n = 0;
                for (i, w) in cross.windows(2).enumerate() {
                    n += w[0].1;
                    if if winding { n != 0 } else { i % 2 == 0 } { any |= part_of_row(&mut row, &all, w[0].0, w[1].0, smooth, 1.0 / times as f32); }
                }
            }
            if !any { continue }
            for p in self.parts(&Rect::new(all.l, y, all.r, y + 1)) {
                for px in p.l..p.r {
                    let (x, c) = (px - self.x, row[(px - self.x - all.l) as usize]);
                    if c < 0.004 { continue }
                    let Some(i) = ink.at(x, y) else { continue };
                    let d = self.bits.get(px, p.t);
                    self.bits.set(px, p.t, if rop != 13 { two(rop, i, d) & 0xffffff } else { mix(d, i, (c * 255.0 + 0.5) as u32) });
                }
            }
        }
    }

    /// A rectangle with round corners and soft edges, and a line around it, all inside `r`: what the standard parts are made of.
    pub fn round(&self, r: Rect, radius: f32, fill: Option<u32>, line: Option<(u32, f32)>) {
        let (cx, cy, hw, hh) = ((r.l + r.r) as f32 / 2.0, (r.t + r.b) as f32 / 2.0, r.w() as f32 / 2.0, r.h() as f32 / 2.0);
        let rad = radius.min(hw).min(hh).max(0.0);
        self.each(&r, |x, y, d| {
            let (qx, qy) = ((x as f32 + 0.5 - cx).abs() - hw + rad, (y as f32 + 0.5 - cy).abs() - hh + rad);
            let far = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() } else { qx.max(qy) } - rad;
            let cover = |d: f32| ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;
            let (outer, edge) = (cover(far), line.map_or(0, |l| cover(far) - cover(far + l.1).min(cover(far))));
            let d = fill.map_or(d, |f| mix(d, f, outer));
            line.map_or(d, |l| mix(d, l.0, edge))
        })
    }

    /// Soft lines of any width through points: marks, arrows and wide pens.
    pub fn stroke(&self, path: &Path, closed: bool, width: f64, c: u32, rop: i32) { self.shape(&outline(path, closed, width, true), true, rop == 13, &Ink::Solid(c), rop) }

    /// Copies (and stretches) a picture. `mono`: what its 0 and 1 become.
    #[allow(clippy::too_many_arguments)]
    pub fn copy(&self, d: Rect, src: &Bits, s: Rect, code: u8, ink: &Ink, mono: Option<(u32, u32)>, soft: bool) {
        if d.w() == 0 || d.h() == 0 || s.w() == 0 || s.h() == 0 { return }
        let n = d.sorted();
        let apart = (src.base == self.bits.base).then(|| src.copied());
        let src = apart.as_ref().unwrap_or(src);
        let same = d.w() == s.w() && d.h() == s.h();
        if same && d.w() > 0 && d.h() > 0 && code == 0xcc && src.bpp == 32 && self.bits.bpp == 32 && mono.is_none() {
            let (ox, oy) = (s.l - d.l - self.x, s.t - d.t - self.y);
            for p in self.parts(&n) {
                let (l, r) = (p.l.max(-ox).min(p.r), p.r.min(src.w - ox).max(p.l));
                for y in p.t..p.b {
                    if y + oy < 0 || y + oy >= src.h || l >= r { self.bits.line(y, p.l, p.r).fill(0); continue }
                    self.bits.line(y, p.l, l).fill(0);
                    self.bits.line(y, l, r).copy_from_slice(src.line(y + oy, l + ox, r + ox));
                    self.bits.line(y, r, p.r).fill(0);
                }
            }
            return
        }
        let (kx, ky) = (s.w() as f64 / d.w() as f64, s.h() as f64 / d.h() as f64);
        let one = |x: i32, y: i32| if x < 0 || y < 0 || x >= src.w || y >= src.h { 0 } else { let v = src.get(x, y); match mono { Some((a, b)) => if v & 0xffffff == 0 { a } else { b }, None => v } };
        let soft = soft && !same && mono.is_none() && code == 0xcc;
        self.each(&n, |x, y, under| {
            let (fx, fy) = (s.l as f64 + (x - d.l) as f64 * kx, s.t as f64 + (y - d.t) as f64 * ky);
            let v = if soft { averaged(src, fx, fy, fx + kx, fy + ky) } else if same { one(s.l + x - d.l, s.t + y - d.t) } else { one((fx + kx / 2.0).floor() as i32, (fy + ky / 2.0).floor() as i32) };
            if code == 0xcc { v } else { three(code, ink.at(x, y).unwrap_or(0), v, under) & 0xffffff }
        });
    }
    /// A picture that's partly see-through (its colors already made weaker by it, as AlphaBlend wants it), or all of it by `much`.
    pub fn blend(&self, d: Rect, src: &Bits, s: Rect, much: u32, own: bool) {
        if d.empty() || s.w() == 0 || s.h() == 0 { return }
        let apart = (src.base == self.bits.base).then(|| src.copied());
        let src = apart.as_ref().unwrap_or(src);
        let (kx, ky) = (s.w() as f64 / d.w() as f64, s.h() as f64 / d.h() as f64);
        let same = d.w() == s.w() && d.h() == s.h();
        self.each(&d, |x, y, under| {
            let v = if same { let (x, y) = (s.l + x - d.l, s.t + y - d.t); if x < 0 || y < 0 || x >= src.w || y >= src.h { return under } src.get(x, y) } else { let (fx, fy) = (s.l as f64 + (x - d.l) as f64 * kx, s.t as f64 + (y - d.t) as f64 * ky); averaged(src, fx, fy, fx + kx, fy + ky) };
            let a = if own { v >> 24 } else { 255 } * much / 255;
            let f = |sh: u32| ((v >> sh & 255) * much / 255 + (under >> sh & 255) * (255 - a) / 255).min(255);
            f(16) << 16 | f(8) << 8 | f(0) | (a + (under >> 24) * (255 - a) / 255).min(255) << 24
        });
    }
    pub fn all_but(&self, d: Rect, src: &Bits, s: Rect, but: u32) {
        if d.empty() { return }
        let (kx, ky) = (s.w() as f64 / d.w() as f64, s.h() as f64 / d.h() as f64);
        self.each(&d, |x, y, under| { let (sx, sy) = ((s.l as f64 + ((x - d.l) as f64 + 0.5) * kx) as i32, (s.t as f64 + ((y - d.t) as f64 + 0.5) * ky) as i32); if sx < 0 || sy < 0 || sx >= src.w || sy >= src.h { return under } let v = src.get(sx, sy) & 0xffffff; if v == but { under } else { v } });
    }
    /// A mask (how much of each pixel is covered) in one color: letters.
    pub fn mask(&self, at: Rect, cover: &[u8], ink: u32, within: Option<&Rect>) {
        let r = within.map_or(at, |i| at.and(i));
        self.each(&r, |x, y, d| match cover[((y - at.t) * at.w() + x - at.l) as usize] { 0 => d, a => mix(d, ink, a as u32) });
    }
    pub fn flood(&self, x: i32, y: i32, c: u32, ink: &Ink, until: bool) -> bool {
        let stop = |v: u32| if until { v == c } else { v != c };
        if self.look(x, y).is_none_or(stop) { return false }
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![(x, y)];
        while let Some((x, y)) = todo.pop() {
            if seen.contains(&(x, y)) || self.look(x, y).is_none_or(stop) { continue }
            let (mut l, mut r) = (x, x + 1);
            while !seen.contains(&(l - 1, y)) && self.look(l - 1, y).is_some_and(|v| !stop(v)) { l -= 1; }
            while !seen.contains(&(r, y)) && self.look(r, y).is_some_and(|v| !stop(v)) { r += 1; }
            for i in l..r { seen.insert((i, y)); todo.push((i, y - 1)); todo.push((i, y + 1)); }
        }
        for (x, y) in seen { if let Some(c) = ink.at(x, y) { self.dot(x, y, c, 13); } }
        true
    }
}

fn part_of_row(row: &mut [f32], all: &Rect, a: f64, b: f64, smooth: bool, much: f32) -> bool {
    let (a, b) = (a - all.l as f64, (b - all.l as f64).min(all.w() as f64));
    if !smooth { let (i, j) = ((a - 0.5).ceil().max(0.0) as usize, (b - 0.5).ceil().max(0.0) as usize); for c in row.iter_mut().take(j).skip(i) { *c = 1.0; } return j > i }
    let a = a.max(0.0);
    if b <= a { return false }
    let (i, j) = (a as usize, b as usize);
    if i == j { row[i] += (b - a) as f32 * much; return true }
    row[i] += (i as f64 + 1.0 - a) as f32 * much;
    for c in row.iter_mut().take(j).skip(i + 1) { *c += much; }
    row[j] += (b - j as f64) as f32 * much;
    true
}

fn averaged(b: &Bits, x0: f64, y0: f64, x1: f64, y1: f64) -> u32 {
    // (made bigger, it's between four neighbors; made smaller, all that fall on one pixel count)
    let span = |a: f64, b: f64| { let (a, b) = (a.min(b), a.max(b)); if b - a < 1.0 { let m = (a + b) / 2.0; (m - 0.5, m + 0.5) } else { (a, b) } };
    let ((x0, x1), (y0, y1)) = (span(x0, x1), span(y0, y1));
    let (mut sum, mut all) = ([0.0; 4], 0.0);
    for y in y0.floor() as i32..y1.ceil() as i32 { for x in x0.floor() as i32..x1.ceil() as i32 {
        let k = (x1.min(x as f64 + 1.0) - x0.max(x as f64)) * (y1.min(y as f64 + 1.0) - y0.max(y as f64));
        if k <= 0.0 { continue }
        let v = b.get(x.clamp(0, b.w - 1), y.clamp(0, b.h - 1));
        for (i, s) in sum.iter_mut().enumerate() { *s += (v >> (i * 8) & 255) as f64 * k; }
        all += k;
    } }
    if all <= 0.0 { return 0 }
    sum.iter().enumerate().fold(0, |o, (i, s)| o | ((s / all + 0.5) as u32).min(255) << (i * 8))
}

/// The shape a wide line makes: a piece for each part, and a round one where they meet.
pub fn outline(path: &Path, closed: bool, width: f64, round_ends: bool) -> Path {
    let h = width / 2.0;
    let mut out = Path::new();
    let disc = |p: (f64, f64)| { let n = ((h * 4.0) as usize).clamp(8, 64); (0..n).map(|i| { let a = i as f64 / n as f64 * std::f64::consts::TAU; (p.0 + a.cos() * h, p.1 + a.sin() * h) }).collect::<Vec<_>>() };
    for line in path {
        let n = line.len();
        if n == 0 { continue }
        if n == 1 { out.push(disc(line[0])); continue }
        for i in 0..if closed { n } else { n - 1 } {
            let (a, b) = (line[i], line[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy);
            if len < 1e-9 { continue }
            let (nx, ny) = (-dy / len * h, dx / len * h);
            out.push(vec![(a.0 - nx, a.1 - ny), (b.0 - nx, b.1 - ny), (b.0 + nx, b.1 + ny), (a.0 + nx, a.1 + ny)]);
        }
        let joints = if closed || round_ends { 0..n } else { 1..n - 1 };
        if h > 0.6 { for p in joints { out.push(disc(line[p])); } }
    }
    out
}

/// Points along an ellipse in a box, from one angle to another (counted from the right, upward first).
pub fn arc(r: (f64, f64, f64, f64), from: f64, to: f64) -> Vec<(f64, f64)> {
    let (cx, cy, a, b) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0, (r.2 - r.0) / 2.0, (r.3 - r.1) / 2.0);
    let n = (((a.abs() + b.abs()) * (to - from).abs() / 6.0) as usize).clamp(8, 720);
    (0..=n).map(|i| { let t = from + (to - from) * i as f64 / n as f64; (cx + a * t.cos(), cy - b * t.sin()) }).collect()
}
pub fn bezier(p: [(f64, f64); 4], out: &mut Vec<(f64, f64)>) {
    let n = ((p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f64>() / 4.0) as usize).clamp(4, 400);
    for i in 1..=n { let t = i as f64 / n as f64; let u = 1.0 - t; let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]; out.push(((0..4).map(|i| k[i] * p[i].0).sum(), (0..4).map(|i| k[i] * p[i].1).sum())); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surf(w: i32, h: i32, bpp: u16) -> Surf { let b = Arc::new(Bits::new(w, h, bpp, true, Vec::new(), true)); Surf { clip: region::of(b.rect()), bits: b, x: 0, y: 0, seen: None } }

    #[test]
    fn every_depth_keeps_colors() {
        for bpp in [1, 4, 8, 16, 24, 32] {
            for down in [true, false] {
                let b = Bits::new(13, 5, bpp, down, Vec::new(), true);
                b.set(12, 4, 0xffffff);
                b.set(3, 0, 0xffffff);
                assert_eq!((b.get(12, 4) & 0xffffff, b.get(3, 0) & 0xffffff, b.get(11, 4) & 0xffffff, b.get(4, 0) & 0xffffff), (0xffffff, 0xffffff, 0, 0), "{bpp}");
            }
        }
    }

    #[test]
    fn lines_leave_out_their_last_dot_and_shapes_fill_whole_pixels() {
        let s = surf(20, 20, 32);
        s.thin((2, 3), (7, 3), 0xff, 13, &[], &mut 0, None);
        assert_eq!((1..9).filter(|x| s.bits.get(*x, 3) == 0xff).collect::<Vec<_>>(), [2, 3, 4, 5, 6]);
        s.thin((10, 10), (14, 14), 0xff, 13, &[], &mut 0, None);
        assert!(s.bits.get(13, 13) == 0xff && s.bits.get(14, 14) == 0);
        for (winding, smooth) in [(false, false), (true, false), (false, true), (true, true)] {
            let s = surf(20, 20, 32);
            s.shape(&vec![vec![(5.0, 5.0), (10.0, 5.0), (10.0, 10.0), (5.0, 10.0)]], winding, smooth, &Ink::Solid(0xabcdef), 13);
            assert_eq!((0..400).filter(|i| s.bits.get(i % 20, i / 20) == 0xabcdef).count(), 25, "{winding} {smooth}");
        }
        // a star's middle is left out one way and filled the other
        let star: Path = vec![(0..5).map(|i| { let a = i as f64 * 2.0 * std::f64::consts::TAU / 5.0; (10.0 + 9.0 * a.sin(), 10.0 - 9.0 * a.cos()) }).collect()];
        for winding in [false, true] { let s = surf(20, 20, 32); s.shape(&star, winding, false, &Ink::Solid(1), 13); assert_eq!(s.bits.get(10, 10) == 1, winding); }
    }

    #[test]
    fn copying_onto_itself_and_each_way_of_mixing() {
        let s = surf(8, 2, 32);
        for x in 0..8 { s.bits.set(x, 0, x as u32); }
        let b = s.bits.clone();
        s.copy(Rect::new(1, 0, 8, 1), &b, Rect::new(0, 0, 7, 1), 0xcc, &Ink::None, None, false);
        assert_eq!((0..8).map(|x| s.bits.get(x, 0)).collect::<Vec<_>>(), [0, 0, 1, 2, 3, 4, 5, 6]);
        for code in 0..=255u8 { assert_eq!(three(code, 0xf0, 0xcc, 0xaa) & 0xff, code as u32, "{code:x}"); }
        for (r, c) in [(1, 0x00), (2, 0x05), (3, 0x0a), (4, 0x0f), (5, 0x50), (6, 0x55), (7, 0x5a), (8, 0x5f), (9, 0xa0), (10, 0xa5), (11, 0xaa), (12, 0xaf), (13, 0xf0), (14, 0xf5), (15, 0xfa), (16, 0xff)] { assert_eq!(two(r, 0xf0, 0xaa) & 0xff, c, "{r}"); }
    }
}
