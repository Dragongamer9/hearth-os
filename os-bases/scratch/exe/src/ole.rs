//! oleaut32's texts and values: what programs hand each other when they use COM's ways of writing things down.

use crate::{k32, win::*};

// A BSTR: its length in bytes is in the 4 before it, and it ends with a 0 that isn't counted.
unsafe fn text(from: *const u8, n: usize) -> usize {
    let p = k32::HeapAlloc(k32::HEAP, 0, n + 16 + 2);
    if p == 0 { return 0 }
    *((p + 12) as *mut u32) = n as u32;
    if from.is_null() { std::ptr::write_bytes((p + 16) as *mut u8, 0, n); } else { std::ptr::copy_nonoverlapping(from, (p + 16) as *mut u8, n); }
    ((p + 16 + n) as *mut u16).write_unaligned(0);
    p + 16
}
unsafe fn bytes(t: usize) -> u32 { if t == 0 { 0 } else { *((t - 4) as *const u32) } }
/// VARIANT: what it is (2 bytes), and 8 bytes further the value; with an address in it it's as long as two addresses.
fn size() -> usize { if crate::old::on() { 16 } else { 24 } }
unsafe fn value(p: *const u8) -> usize { if crate::old::on() { *(p.add(8) as *const u32) as usize } else { *(p.add(8) as *const usize) } }
/// The kinds that are a number: nothing of theirs has to be given back.
fn number(kind: u16) -> bool { kind & 0x4000 != 0 || matches!(kind, 0..=7 | 10 | 11 | 14 | 16..=23 | 64) }
const TEXT: u16 = 8;
const NOT_THIS_KIND: i32 = 0x8002_0008u32 as i32;

win! {
    fn SysAllocString(t: *const u16) -> usize { if t.is_null() { 0 } else { text(t as _, k32::lstrlenW(t) as usize * 2) } }
    fn SysAllocStringLen(t: *const u16, n: u32) -> usize { text(t as _, n as usize * 2) }
    fn SysAllocStringByteLen(t: *const u8, n: u32) -> usize { text(t, n as usize) }
    fn SysFreeString(t: usize) { if t != 0 { k32::HeapFree(k32::HEAP, 0, t - 16); } }
    fn SysStringLen(t: usize) -> u32 { bytes(t) / 2 }
    fn SysStringByteLen(t: usize) -> u32 { bytes(t) }
    fn SysReAllocString(p: *mut usize, t: *const u16) -> i32 { let n = SysAllocString(t); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn SysReAllocStringLen(p: *mut usize, t: *const u16, n: u32) -> i32 { let n = SysAllocStringLen(t, n); SysFreeString(*p); *p = n; (n != 0) as i32 }
    fn VariantInit(p: *mut u16) { *p = 0 }
    fn VariantClear(p: *mut u16) -> i32 { if *p == TEXT { SysFreeString(value(p as _)); } else if !number(*p) { return NOT_THIS_KIND } *p = 0; 0 }
    fn VariantCopy(to: *mut u16, from: *const u16) -> i32 {
        if to as usize == from as usize { return 0 }
        if *from != TEXT && !number(*from) { return NOT_THIS_KIND }
        let r = VariantClear(to);
        if r != 0 { return r }
        std::ptr::copy_nonoverlapping(from as *const u8, to as *mut u8, size());
        let t = value(from as _);
        if *from == TEXT && t != 0 { let n = text(t as _, bytes(t) as usize); if crate::old::on() { *(to.add(4) as *mut u32) = n as u32; } else { *(to.add(4) as *mut usize) = n; } }
        0
    }
}
