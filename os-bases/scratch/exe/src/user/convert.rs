//! Messages with texts in them, between programs that write one byte for a letter and those that write two.

use super::{dialog, n::*, w, Cs};
use crate::win::*;

pub unsafe fn run(p: usize, h: usize, m: u32, a: usize, b: isize) -> isize { if crate::old::is_back(p) { return crate::old::user::told(p, h, m, a, b, &[]) } let f: extern "win64" fn(usize, u32, usize, isize) -> isize = std::mem::transmute(p); f(h, m, a, b) }

/// What a program gets for a window procedure that's written for the other kind of letters: a number that CallWindowProc knows.
/// (a small one: no function is there, also not in a 32 bit program)
pub const STAND: usize = 0x8000;
static STANDS: std::sync::Mutex<Vec<(usize, bool)>> = std::sync::Mutex::new(Vec::new());
pub fn stand_in(p: usize, wide: bool) -> usize { let mut s = STANDS.lock().unwrap(); let i = s.iter().position(|x| *x == (p, wide)).unwrap_or_else(|| { s.push((p, wide)); s.len() - 1 }); STAND + i }
pub fn real(p: usize, wide: bool) -> (usize, bool) { if (STAND..65536).contains(&p) { STANDS.lock().unwrap().get(p - STAND).copied().unwrap_or((0, wide)) } else { (p, wide) } }

/// Whether a list keeps texts, or only numbers its owner draws.
pub fn texts(h: usize, combo: bool) -> bool { w(h, |w| if combo { w.style & 0x30 == 0 || w.style & 0x200 != 0 } else { w.style & 0x30 == 0 || w.style & 0x40 != 0 }).unwrap_or(true) }
/// What kind of text a message carries: 1 in `b`; 2 a place in `b` for one, `a` long; 3 a place without a length; 4 the length is in its first two bytes.
fn kind(h: usize, m: u32) -> u32 {
    match m {
        WM_SETTEXT | WM_SETTINGCHANGE => 1,
        WM_GETTEXT => 2,
        0xc2 => 1,                                                           // EM_REPLACESEL
        0xc4 => 4,                                                           // EM_GETLINE
        0x180 | 0x181 | 0x18c | 0x18d | 0x18f | 0x1a2 if texts(h, false) => 1, // LB_ADDSTRING, INSERT, SELECT, DIR, FIND, FINDEXACT
        0x189 if texts(h, false) => 3,                                       // LB_GETTEXT
        0x143 | 0x145 | 0x14a | 0x14c | 0x14d | 0x158 if texts(h, true) => 1, // CB_
        0x148 if texts(h, true) => 3,
        _ => 0,
    }
}

/// Calls a window procedure: `wide` is how it writes, `from` how what it's told is written.
pub unsafe fn call(p: usize, wide: bool, from: bool, h: usize, m: u32, a: usize, b: isize) -> isize {
    let (p, wide) = real(p, wide);
    if p == 0 { return 0 }
    if wide == from { return run(p, h, m, a, b) }
    if m == WM_NCCREATE || m == WM_CREATE {
        let c = &*(b as *const Cs);
        let (t, n): (Vec<u8>, Vec<u8>);
        let (mut t16, mut n16) = (Vec::new(), Vec::new());
        let mut d = Cs { text: c.text, class: c.class, ..*c };
        // (a class can be a number)
        let number = (c.class as usize) < 65536;
        if from { t = with_end(wide_of(c.text)); n = if number { Vec::new() } else { with_end(wide_of(c.class)) }; if !c.text.is_null() { d.text = t.as_ptr() as _; } if !number { d.class = n.as_ptr() as _; } }
        else { t16 = w0(&narrow(c.text as _)); if !c.text.is_null() { d.text = t16.as_ptr(); } if !number { n16 = w0(&narrow(c.class as _)); d.class = n16.as_ptr(); } }
        let r = run(p, h, m, a, &d as *const Cs as isize);
        drop((t16, n16));
        return r
    }
    if m == WM_GETTEXTLENGTH {
        // (how long it is the other way: only known by looking)
        let n = run(p, h, m, a, b).max(0) as usize;
        if n == 0 { return 0 }
        if wide { let mut v = vec![0u16; n + 1]; let k = run(p, h, WM_GETTEXT, n + 1, v.as_mut_ptr() as isize).max(0) as usize; return String::from_utf16_lossy(&v[..k.min(n)]).len() as isize }
        let mut v = vec![0u8; n + 1];
        let k = run(p, h, WM_GETTEXT, n + 1, v.as_mut_ptr() as isize).max(0) as usize;
        return String::from_utf8_lossy(&v[..k.min(n)]).encode_utf16().count() as isize
    }
    if m == 0x18a || m == 0x149 {
        if !texts(h, m == 0x149) { return run(p, h, m, a, b) }
        let n = run(p, h, m, a, b);
        if n <= 0 || !wide { return n }
        let mut v = vec![0u16; n as usize + 2];
        let k = run(p, h, m - 1, a, v.as_mut_ptr() as isize).max(0) as usize;
        return String::from_utf16_lossy(&v[..k.min(n as usize)]).len() as isize
    }
    match kind(h, m) {
        0 => run(p, h, m, a, b),
        _ if b == 0 || (b as usize) < 65536 => run(p, h, m, a, b),
        1 => if from { let t = with_end(wide_of(b as _)); run(p, h, m, a, t.as_ptr() as isize) } else { let t = w0(&narrow(b as _)); run(p, h, m, a, t.as_ptr() as isize) },
        k => {
            let room = match k { 2 => a, 4 => *(b as *const u16) as usize, _ => 32768 };
            if room == 0 { return 0 }
            if from {
                // (it writes bytes, and two-byte letters are wanted)
                let mut v = vec![0u8; room * 3 + 2];
                if k == 4 { *(v.as_mut_ptr() as *mut u16) = (room * 3).min(65535) as u16; }
                let n = run(p, h, m, if k == 2 { room * 3 } else { a }, v.as_mut_ptr() as isize);
                if n < 0 { return n }
                let t: Vec<u16> = String::from_utf8_lossy(&v[..(n as usize).min(v.len())]).encode_utf16().collect();
                return put_most(&t, b as *mut u16, if k == 3 { usize::MAX } else { room }, k != 4)
            }
            let mut v = vec![0u16; room + 2];
            if k == 4 { v[0] = room.min(65535) as u16; }
            let n = run(p, h, m, if k == 2 { room } else { a }, v.as_mut_ptr() as isize);
            if n < 0 { return n }
            let t = String::from_utf16_lossy(&v[..(n as usize).min(v.len())]).into_bytes();
            put_most(&t, b as *mut u8, if k == 3 { usize::MAX } else { room }, k != 4)
        }
    }
}
/// As much of it as there's room for.
pub unsafe fn put_most<T: Copy + Default>(t: &[T], to: *mut T, room: usize, end: bool) -> isize { if room == 0 || to.is_null() { return 0 } let n = t.len().min(if end { room - 1 } else { room }); std::ptr::copy_nonoverlapping(t.as_ptr(), to, n); if end || n < room { *to.add(n) = T::default(); } n as isize }
pub fn with_end(mut v: Vec<u8>) -> Vec<u8> { v.push(0); v }
pub fn w0(t: &str) -> Vec<u16> { let mut v = crate::win::w(t); v.push(0); v }
unsafe fn wide_of(p: *const u16) -> Vec<u8> { wide(p).into_bytes() }

win! {
    fn CallWindowProcW(p: Back, h: usize, m: u32, a: usize, b: isize) -> isize { let (p, k) = real(p, true); call(p, k, true, h, m, a, b) }
    fn CallWindowProcA(p: Back, h: usize, m: u32, a: usize, b: isize) -> isize { let (p, k) = real(p, false); call(p, k, false, h, m, a, b) }
    fn DefWindowProcA(h: usize, m: u32, a: usize, b: isize) -> isize { call(super::msg::DefWindowProcW as *const () as usize, true, false, h, m, a, b) }
    fn DefDlgProcA(h: usize, m: u32, a: usize, b: isize) -> isize { call(dialog::DefDlgProcW as *const () as usize, true, false, h, m, a, b) }
    fn SendDlgItemMessageW(d: usize, id: i32, m: u32, a: usize, b: isize) -> isize { super::msg::SendMessageW(dialog::GetDlgItem(d, id), m, a, b) }
    fn SendDlgItemMessageA(d: usize, id: i32, m: u32, a: usize, b: isize) -> isize { super::msg::SendMessageA(dialog::GetDlgItem(d, id), m, a, b) }
    fn GetWindowTextW(h: usize, to: *mut u16, n: i32) -> i32 { if n <= 0 || to.is_null() { return 0 } *to = 0; super::msg::SendMessageW(h, WM_GETTEXT, n as usize, to as isize) as i32 }
    fn GetWindowTextA(h: usize, to: *mut u8, n: i32) -> i32 { if n <= 0 || to.is_null() { return 0 } *to = 0; super::msg::SendMessageA(h, WM_GETTEXT, n as usize, to as isize) as i32 }
    fn GetWindowTextLengthW(h: usize) -> i32 { super::msg::SendMessageW(h, WM_GETTEXTLENGTH, 0, 0) as i32 }
    fn GetWindowTextLengthA(h: usize) -> i32 { super::msg::SendMessageA(h, WM_GETTEXTLENGTH, 0, 0) as i32 }
    fn SetWindowTextW(h: usize, t: *const u16) -> i32 { super::msg::SendMessageW(h, WM_SETTEXT, 0, t as isize); super::exists(h) as i32 }
    fn SetWindowTextA(h: usize, t: *const u8) -> i32 { super::msg::SendMessageA(h, WM_SETTEXT, 0, t as isize); super::exists(h) as i32 }
}
