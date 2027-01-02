//! Structs of the program's, each part by its name: where it is in a 64 and in a 32 bit program is looked up in facts.rs, so nobody counts bytes here.
use crate::{facts, old};

fn of(s: &str) -> &'static (&'static str, usize, usize, facts::Parts) { facts::STRUCTS.iter().find(|x| x.0 == s).unwrap_or_else(|| panic!("{s} isn't in facts.rs")) }
/// How long it is.
pub fn long(s: &str) -> usize { let f = of(s); if old::on() { f.2 } else { f.1 } }
fn place(s: &str, part: &str) -> usize { let p = of(s).3.iter().find(|p| p.0 == part).unwrap_or_else(|| panic!("{s} has no {part}")); if old::on() { p.2 } else { p.1 } }
/// How long an address is.
pub fn word() -> usize { if old::on() { 4 } else { 8 } }
pub unsafe fn get(at: usize) -> usize { if old::on() { (at as *const u32).read_unaligned() as usize } else { (at as *const usize).read_unaligned() } }
pub unsafe fn set(at: usize, v: usize) { if old::on() { (at as *mut u32).write_unaligned(v as u32) } else { (at as *mut usize).write_unaligned(v) } }

#[derive(Clone, Copy)]
pub struct Is(pub usize, pub &'static str);
impl Is {
    pub fn at(self, part: &str) -> usize { self.0 + place(self.1, part) }
    pub unsafe fn four(self, part: &str) -> u32 { (self.at(part) as *const u32).read_unaligned() }
    pub unsafe fn set_four(self, part: &str, v: u32) { (self.at(part) as *mut u32).write_unaligned(v) }
    pub unsafe fn two(self, part: &str) -> u16 { (self.at(part) as *const u16).read_unaligned() }
    pub unsafe fn set_two(self, part: &str, v: u16) { (self.at(part) as *mut u16).write_unaligned(v) }
    pub unsafe fn set_eight(self, part: &str, v: u64) { (self.at(part) as *mut u64).write_unaligned(v) }
    /// An address (or a handle).
    pub unsafe fn word(self, part: &str) -> usize { get(self.at(part)) }
    pub unsafe fn set_word(self, part: &str, v: usize) { set(self.at(part), v) }
    /// A length and where the bytes are, as most of these say it.
    pub unsafe fn set_blob(self, n: usize, at: usize) { self.set_four("cbData", n as u32); self.set_word("pbData", at); }
}

/// One piece of memory for a struct and all it points to, so that one `free` ends it. `n` is what it can need at most.
pub struct Piece { pub at: usize, used: usize, all: usize }
impl Piece {
    pub fn new(n: usize) -> Piece { let at = old::malloc(n); assert!(at != 0, "no memory left"); unsafe { std::ptr::write_bytes(at as *mut u8, 0, n); } Piece { at, used: 0, all: n } }
    pub fn take(&mut self, n: usize) -> usize { let at = self.at + self.used; self.used = (self.used + n).next_multiple_of(16); assert!(self.used <= self.all, "a piece of memory was thought too small"); at }
    pub fn bytes(&mut self, b: &[u8]) -> usize { let p = self.take(b.len() + 2); unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); } p }
    pub fn make(&mut self, s: &'static str) -> Is { Is(self.take(long(s)), s) }
}
pub unsafe fn free(at: usize) { libc::free(at as _) }
pub unsafe fn slice<'a>(at: usize, n: usize) -> &'a [u8] { if n == 0 || at == 0 { &[] } else { std::slice::from_raw_parts(at as *const u8, n) } }
/// A text of `n` letters, or up to its end when n is all ones.
pub unsafe fn text_w(at: usize, n: u32) -> String { if at == 0 { return String::new() } if n == u32::MAX { return crate::win::wide(at as _) } let t = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, n as usize)); t.split('\0').next().unwrap_or("").into() }
pub unsafe fn text_a(at: usize, n: u32) -> String { if at == 0 { return String::new() } if n == u32::MAX { return crate::win::narrow(at as _) } String::from_utf8_lossy(slice(at, n as usize)).split('\0').next().unwrap_or("").into() }
