//! Vulkan for 32 bit programs: each structure a program gives is written over into the one Linux' Vulkan knows, with everything that hangs on it, and what
//! comes back is written over the other way. One piece of code does it for all of them, by the lists in narrow.rs. What's inside the memory of pictures and
//! buffers is the same for both, and never looked at. OpenGL's few lists of addresses (opengl/narrow.rs) go the same way.

use std::mem::MaybeUninit;

use super::narrow::{CALLS, KINDS, STRUCTS};
use crate::{old, run};

/// How many of something there are: as said, or what's at that place of the structure.
#[derive(Clone, Copy)]
pub enum Many {
    N(u32),
    M(u16),
    /// (these for functions) what's given at that place, what's at the address given there, what's in the structure given there
    A(u8),
    T(u8),
    I(u8, u16),
}
/// One piece of a structure: where it is in the program's, where in Linux', and what it is.
pub enum Field {
    /// so many bytes that are the same
    K(u16, u16, u16),
    /// so many addresses or sizes, 4 bytes each here and 8 there
    W(u16, u16, u16),
    /// what hangs on it: structures that say themselves what they are
    X(u16, u16),
    /// a function of the program's
    B(u16, u16),
    /// so many structures, in place
    S(u16, u16, u16, u16),
    /// the address of structures
    P(u16, u16, u16, Many),
    /// the same, where the answer goes
    Q(u16, u16, u16, Many),
    /// the address of addresses
    L(u16, u16, Many),
    /// the address of addresses of structures
    V(u16, u16, u16, Many),
    /// one of several, by the number at that place of the program's
    U(u16, &'static [(&'static [u32], Field)]),
}
pub struct Struct { pub small: u32, pub big: u32, pub f: &'static [Field] }
#[derive(Clone, Copy)]
pub enum Takes { None, Four, Eight, Word, Call, In(u16, Many), Out(u16, Many), Words(Many), OutWords(Many) }
pub struct Call { pub name: &'static str, pub takes: &'static [Takes], pub gives: Takes, pub slots: u8 }

unsafe fn four(at: usize) -> u32 { (at as *const u32).read_unaligned() }
unsafe fn set_four(at: usize, v: u32) { (at as *mut u32).write_unaligned(v) }
unsafe fn eight(at: usize) -> u64 { (at as *const u64).read_unaligned() }
unsafe fn set_eight(at: usize, v: u64) { (at as *mut u64).write_unaligned(v) }
unsafe fn copy(from: usize, to: usize, n: usize) { std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, n) }
/// An address or a size for the program: one that's too big for it would be a wrong one.
unsafe fn reached(v: u64) -> u32 {
    if v >> 32 != 0 { eprintln!("Linux' graphics driver gave a 32 bit program an address above 4 GB ({v:#x})"); run::end(121) }
    v as u32
}

/// Room for what's written over, until the call is done: nearly always what's on the stack is enough.
struct Room { at: usize, left: usize, more: Vec<Vec<u64>> }
impl Room {
    unsafe fn take(&mut self, n: usize) -> usize {
        let n = n.next_multiple_of(8);
        if n > self.left { let v = vec![0u64; (n / 8).max(8192)]; (self.at, self.left) = (v.as_ptr() as usize, v.len() * 8); self.more.push(v); }
        let p = self.at;
        self.at += n;
        self.left -= n;
        std::ptr::write_bytes(p as *mut u8, 0, n);
        p
    }
}

fn hanging(kind: u32) -> Option<u16> { KINDS.binary_search_by_key(&kind, |k| k.0).ok().map(|i| KINDS[i].1) }
unsafe fn many(m: Many, of: usize) -> usize { match m { Many::N(n) => n as usize, Many::M(at) => four(of + at as usize) as usize, _ => 0 } }

/// The program's structure into Linux'. `all`: with what hangs on it.
unsafe fn widen(room: &mut Room, i: u16, from: usize, to: usize, all: bool) { for f in STRUCTS[i as usize].f { widen_one(room, f, from, to, all); } }
unsafe fn widen_all(room: &mut Room, i: u16, from: usize, n: usize) -> usize {
    if from == 0 || n == 0 { return 0 }
    let s = &STRUCTS[i as usize];
    let to = room.take(s.big as usize * n);
    for k in 0..n { widen(room, i, from + k * s.small as usize, to + k * s.big as usize, true); }
    to
}
unsafe fn widen_words(room: &mut Room, from: usize, n: usize) -> usize {
    if from == 0 || n == 0 { return 0 }
    let to = room.take(n * 8);
    for k in 0..n { set_eight(to + k * 8, four(from + k * 4) as u64); }
    to
}
unsafe fn widen_one(room: &mut Room, f: &Field, from: usize, to: usize, all: bool) {
    match *f {
        Field::K(a, b, n) => copy(from + a as usize, to + b as usize, n as usize),
        Field::W(a, b, n) => for k in 0..n as usize { set_eight(to + b as usize + k * 8, four(from + a as usize + k * 4) as u64); },
        Field::B(a, b) => set_eight(to + b as usize, old::back(four(from + a as usize) as usize) as u64),
        Field::S(a, b, i, n) => { let s = &STRUCTS[i as usize]; for k in 0..n as usize { widen(room, i, from + a as usize + k * s.small as usize, to + b as usize + k * s.big as usize, true); } }
        Field::P(a, b, i, m) | Field::Q(a, b, i, m) => { let p = widen_all(room, i, four(from + a as usize) as usize, many(m, from)); set_eight(to + b as usize, p as u64); }
        Field::L(a, b, m) => { let p = widen_words(room, four(from + a as usize) as usize, many(m, from)); set_eight(to + b as usize, p as u64); }
        Field::V(a, b, i, m) => {
            let (list, n) = (four(from + a as usize) as usize, many(m, from));
            if list == 0 || n == 0 { return }
            let p = room.take(n * 8);
            for k in 0..n { let one = widen_all(room, i, four(list + k * 4) as usize, 1); set_eight(p + k * 8, one as u64); }
            set_eight(to + b as usize, p as u64);
        }
        Field::U(by, ways) => { let v = four(from + by as usize); if let Some(w) = ways.iter().find(|w| w.0.contains(&v)) { widen_one(room, &w.1, from, to, true); } }
        Field::X(a, b) => if all {
            let (mut p, mut last) = (four(from + a as usize) as usize, to + b as usize);
            while p != 0 {
                // (one nobody knows is left out, as a driver does that doesn't know it)
                if let Some(i) = hanging(four(p)) { let q = room.take(STRUCTS[i as usize].big as usize); widen(room, i, p, q, false); set_eight(last, q as u64); last = q + 8; }
                p = four(p + 4) as usize;
            }
        },
    }
}

/// What Linux' Vulkan wrote, into the program's own. What the program said itself (addresses above all) stays.
unsafe fn narrow(i: u16, from: usize, to: usize, all: bool) { for f in STRUCTS[i as usize].f { narrow_one(f, from, to, all); } }
unsafe fn narrow_one(f: &Field, from: usize, to: usize, all: bool) {
    match *f {
        Field::K(a, b, n) => copy(from + b as usize, to + a as usize, n as usize),
        Field::W(a, b, n) => for k in 0..n as usize { set_four(to + a as usize + k * 4, reached(eight(from + b as usize + k * 8))); },
        Field::S(a, b, i, n) => { let s = &STRUCTS[i as usize]; for k in 0..n as usize { narrow(i, from + b as usize + k * s.big as usize, to + a as usize + k * s.small as usize, true); } }
        Field::Q(a, b, i, m) => {
            let (p, q, s) = (eight(from + b as usize) as usize, four(to + a as usize) as usize, &STRUCTS[i as usize]);
            if p != 0 && q != 0 { for k in 0..many(m, to) { narrow(i, p + k * s.big as usize, q + k * s.small as usize, true); } }
        }
        Field::U(by, ways) => { let v = four(to + by as usize); if let Some(w) = ways.iter().find(|w| w.0.contains(&v)) { narrow_one(&w.1, from, to, true); } }
        Field::X(a, b) => if all {
            let (mut p, mut q) = (eight(from + b as usize) as usize, four(to + a as usize) as usize);
            while p != 0 && q != 0 {
                if let Some(i) = hanging(four(q)) { narrow(i, p, q, false); p = eight(p + 8) as usize; }
                q = four(q + 4) as usize;
            }
        },
        Field::B(..) | Field::P(..) | Field::L(..) | Field::V(..) => {}
    }
}

/// A structure of Linux' as the program would have it, with all its parts: for when it's called back. Given back as one piece of memory.
pub unsafe fn told(i: u16, from: usize) -> crate::com::Low {
    unsafe fn size(i: u16, from: usize) -> usize {
        let s = &STRUCTS[i as usize];
        (s.small as usize).next_multiple_of(8) + s.f.iter().map(|f| match *f { Field::P(_, b, i, Many::M(m)) if eight(from + b as usize) != 0 => { let n = four(from + there(s, m)) as usize; (0..n).map(|k| size(i, eight(from + b as usize) as usize + k * STRUCTS[i as usize].big as usize)).sum() } _ => 0 }).sum::<usize>()
    }
    /// Where in Linux' one the number is that's at this place of the program's.
    fn there(s: &Struct, at: u16) -> usize { s.f.iter().find_map(|f| match *f { Field::K(a, b, n) if at >= a && at < a + n => Some((b + at - a) as usize), _ => None }).unwrap_or(0) }
    unsafe fn fill(i: u16, from: usize, to: usize, free: &mut usize) {
        let s = &STRUCTS[i as usize];
        for f in s.f {
            match *f {
                Field::P(a, b, j, Many::M(m)) if eight(from + b as usize) != 0 => {
                    let (n, one, first) = (four(from + there(s, m)) as usize, &STRUCTS[j as usize], *free);
                    *free += (n * one.small as usize).next_multiple_of(8);
                    for k in 0..n { fill(j, eight(from + b as usize) as usize + k * one.big as usize, first + k * one.small as usize, free); }
                    set_four(to + a as usize, if n == 0 { 0 } else { first as u32 });
                }
                // (texts and the like)
                Field::K(..) | Field::W(..) => narrow_one(f, from, to, false),
                _ => {}
            }
        }
    }
    let l = crate::com::Low::room(size(i, from) + 64);
    let mut free = l.at() + (STRUCTS[i as usize].small as usize).next_multiple_of(8);
    fill(i, from, l.at(), &mut free);
    l
}

/// A function as a 32 bit program gets it: what it takes, and ours that everybody else calls.
pub struct Link { call: &'static Call, to: usize }
pub fn link(list: &'static [Call], name: &str, to: usize) -> Option<(usize, u32)> {
    let c = &list[list.binary_search_by(|c| c.name.cmp(name)).ok()?];
    Some((Box::leak(Box::new(Link { call: c, to })) as *const Link as usize, c.slots as u32 * 4))
}
pub fn of_vulkan(name: &str, to: usize) -> Option<(usize, u32)> { link(CALLS, name, to) }

/// A function with nothing to write over, for the short way (old/quick.rs): which of ours, what it takes and gives.
pub unsafe fn plain(l: usize) -> Option<(usize, Vec<old::quick::Takes>, old::quick::Gives)> {
    use old::quick::{Gives, Takes as T};
    let l = &*(l as *const Link);
    // (what's 4 bytes may be a number with a point, which travels elsewhere)
    let t: Option<Vec<T>> = l.call.takes.iter().map(|t| match t { Takes::Four => Some(T::Either), Takes::Word => Some(T::Four), Takes::Eight => Some(T::Eight), _ => None }).collect();
    Some((l.to, t?, match l.call.gives { Takes::None => Gives::Nothing, Takes::Eight => Gives::Eight, Takes::Word => Gives::Address, Takes::Four => Gives::Four, _ => return None }))
}

pub unsafe fn go(r: &mut old::Regs, l: usize) {
    let l = &*(l as *const Link);
    let mut first = MaybeUninit::<[u64; 768]>::uninit();
    let mut room = Room { at: first.as_mut_ptr() as usize, left: 768 * 8, more: Vec::new() };
    let args = r.args() as usize;
    let at = |s: u8| four(args + s as usize * 4);
    let many = |m: Many| match m { Many::N(n) => n as usize, Many::A(s) => (at(s) as i32).max(0) as usize, Many::T(s) => { let p = at(s) as usize; if p == 0 { 0 } else { four(p) as usize } } Many::I(s, o) => four(at(s) as usize + o as usize) as usize, Many::M(_) => 0 };
    let (mut a, mut slot) = ([0u64; 16], 0);
    // (what comes back: to where, from where, which structure or none, how many)
    let (mut outs, mut n_outs) = ([(0usize, 0usize, None::<u16>, 0usize); 8], 0);
    for (i, t) in l.call.takes.iter().enumerate() {
        let v = at(slot);
        slot += 1;
        a[i] = match *t {
            Takes::Eight => { slot += 1; v as u64 | (at(slot - 1) as u64) << 32 }
            Takes::In(s, m) => widen_all(&mut room, s, v as usize, if v == 0 { 0 } else { many(m) }) as u64,
            Takes::Words(m) => widen_words(&mut room, v as usize, if v == 0 { 0 } else { many(m) }) as u64,
            Takes::Out(_, m) | Takes::OutWords(m) => {
                let n = if v == 0 { 0 } else { many(m) };
                let s = if let Takes::Out(s, _) = *t { Some(s) } else { None };
                let p = match s { Some(s) => widen_all(&mut room, s, v as usize, n), None => widen_words(&mut room, v as usize, n) };
                outs[n_outs] = (v as usize, p, s, n);
                n_outs += 1;
                // ("none of them" still has an address: without one it would mean "how many are there?")
                if v != 0 && p == 0 { v as u64 } else { p as u64 }
            }
            _ => v as u64,
        };
    }
    let mut x = 0;
    let v = old::ours(l.to, a.as_ptr(), &mut x);
    for &(to, from, s, n) in &outs[..n_outs] {
        if from == 0 { continue }
        match s {
            Some(s) => { let z = &STRUCTS[s as usize]; for k in 0..n { narrow(s, from + k * z.big as usize, to + k * z.small as usize, true); } }
            // (there may be rubbish in what nothing was written to: it was the program's own, and goes back as it was)
            None => for k in 0..n { set_four(to + k * 4, reached(eight(from + k * 8))); },
        }
    }
    match l.call.gives {
        Takes::None => {}
        Takes::Eight => r.give(v),
        Takes::Word => r.eax = reached(v),
        // A function, by the name it was asked for.
        Takes::Call => r.eax = if v == 0 { 0 } else { old::stub(&crate::win::narrow(a[1] as *const u8)).unwrap_or(0) as u32 },
        _ => r.eax = v as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(kind: u32) -> u16 { hanging(kind).unwrap() }
    unsafe fn room() -> Room { Room { at: 0, left: 0, more: Vec::new() } }
    /// Memory as a 32 bit program would have it. (tests aren't one, so a place below 4 GB is asked for)
    fn low() -> usize { unsafe { libc::mmap(std::ptr::null_mut(), 65536, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_32BIT, -1, 0) as usize } }

    #[test]
    fn the_lists_are_in_order_and_fit() {
        assert!(KINDS.windows(2).all(|k| k[0].0 < k[1].0));
        assert!(CALLS.windows(2).all(|c| c[0].name < c[1].name));
        fn fits(s: &Struct, f: &Field) -> bool {
            let ok = |a: u16, b: u16, n: u32, m: u32| a as u32 + n <= s.small && b as u32 + m <= s.big;
            match *f { Field::K(a, b, n) => ok(a, b, n as u32, n as u32), Field::W(a, b, n) => ok(a, b, n as u32 * 4, n as u32 * 8), Field::S(a, b, i, n) => { let z = &STRUCTS[i as usize]; ok(a, b, z.small * n as u32, z.big * n as u32) } Field::U(_, w) => w.iter().all(|w| fits(s, &w.1)), Field::X(a, b) | Field::B(a, b) | Field::P(a, b, ..) | Field::Q(a, b, ..) | Field::L(a, b, _) | Field::V(a, b, ..) => ok(a, b, 4, 8) }
        }
        for s in STRUCTS { assert!(s.f.iter().all(|f| fits(s, f))); }
        for c in CALLS { assert!(c.takes.len() <= 16 && c.takes.iter().filter(|t| matches!(t, Takes::Out(..) | Takes::OutWords(_))).count() <= 8, "{}", c.name); }
    }

    #[test]
    fn a_structure_goes_over_with_what_hangs_on_it() {
        unsafe {
            let p = low();
            // VkSubmitInfo (4) with one command buffer, and a VkTimelineSemaphoreSubmitInfo (1000207003) behind one nobody knows
            for (i, v) in [4, p as u32 + 256, 0, 0, 0, 1, p as u32 + 128, 0, 0].into_iter().enumerate() { set_four(p + i * 4, v); }
            set_four(p + 128, 0x1234_5678);
            (set_four(p + 256, 77), set_four(p + 260, p as u32 + 512));
            for (i, v) in [1_000_207_003, 0, 1, p as u32 + 640, 0, 0].into_iter().enumerate() { set_four(p + 512 + i * 4, v); }
            let mut r = room();
            let q = widen_all(&mut r, index(4), p, 1);
            assert_eq!((four(q), four(q + 40)), (4, 1));
            assert_eq!(eight(eight(q + 48) as usize), 0x1234_5678);
            let t = eight(q + 8) as usize;
            assert_eq!((four(t), eight(t + 8), four(t + 16), eight(t + 24)), (1_000_207_003, 0, 1, p as u64 + 640));
        }
    }

    #[test]
    fn an_answer_comes_back_to_where_it_was_asked_for() {
        unsafe {
            let p = low();
            // VkPhysicalDeviceProperties2 (1000059001) with VkPhysicalDeviceMaintenance3Properties (1000168000)
            (set_four(p, 1_000_059_001), set_four(p + 4, p as u32 + 4096), set_four(p + 4096, 1_000_168_000));
            let mut r = room();
            let i = index(1_000_059_001);
            let q = widen_all(&mut r, i, p, 1);
            // (vendorID is the third number of the properties; minMemoryMapAlignment, a size, is at 304 of the limits, which are at 296)
            (set_four(q + 16 + 8, 0x1002), set_eight(q + 16 + 296 + 304, 4096));
            let t = eight(q + 8) as usize;
            (set_four(t + 16, 99), set_eight(t + 24, 1 << 40));
            narrow(i, q, p, true);
            assert_eq!((four(p + 8 + 8), four(p + 4), eight(p + 4096 + 16)), (0x1002, p as u32 + 4096, 1 << 40));
            assert_eq!(four(p + 4096 + 8), 99);
            assert!((296..320).any(|o| four(p + 8 + 296 + o) == 4096));
        }
    }

    #[test]
    fn what_a_program_is_told_is_whole() {
        unsafe {
            // VkDebugUtilsMessengerCallbackDataEXT with one object (1000128000)
            let p = low();
            (set_four(p, 1_000_128_003), set_eight(p + 24, p as u64 + 1024), set_eight(p + 40, p as u64 + 1040), set_four(p + 80, 1), set_eight(p + 88, p as u64 + 2048));
            (set_four(p + 2048, 1_000_128_000), set_four(p + 2064, 6), set_eight(p + 2072, 1 << 33), set_eight(p + 2080, p as u64 + 1060));
            let l = told(super::super::narrow::SAID, p);
            let q = l.at();
            assert_eq!((four(q), four(q + 12), four(q + 20), four(q + 40)), (1_000_128_003, p as u32 + 1024, p as u32 + 1040, 1));
            // (its address is cut in a test that isn't a 32 bit program, so it's looked for where it has to be: right behind)
            let o = q + 48;
            assert_eq!((four(q + 44), four(o), four(o + 8), eight(o + 16), four(o + 24)), (o as u32, 1_000_128_000, 6, 1 << 33, p as u32 + 1060));
        }
    }
}
