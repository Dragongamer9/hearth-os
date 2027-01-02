//! What a program that only prints text asks for from the .dlls for windows and objects. It's looked for last: once the parts for those have one of
//! these themselves, theirs is the one that's used.

use crate::{path, win::*};

unsafe fn upper(p: *mut u16, n: usize, up: bool) { let v = w(&{ let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); if up { t.to_uppercase() } else { t.to_lowercase() } }); if v.len() == n { std::ptr::copy_nonoverlapping(v.as_ptr(), p, n); } else { for i in 0..n { let c = *p.add(i); *p.add(i) = if up { crate::crt::towupper(c) } else { crate::crt::towlower(c) }; } } }
const ONE: usize = 65536;
/// The folders a program asks for by number (CSIDL) or by name (FOLDERID).
pub fn folder(number: u32, id: u32) -> Option<String> {
    let me = format!("C:\\Users\\{}", path::places().user);
    Some(match (number, id) {
        (0x28, _) | (_, 0x5e6c_858f) => me,
        // (the Start menu: yours and everybody's)
        (0x0b, _) | (_, 0x625b_53c3) => me + "\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu",
        (0x02, _) | (_, 0xa77f_5d77) => me + "\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs",
        (0x16, _) | (_, 0xa411_5719) => "C:\\ProgramData\\Microsoft\\Windows\\Start Menu".into(),
        (0x17, _) | (_, 0x0139_d44e) => "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs".into(),
        (0x19, _) | (_, 0xc4aa_340d) => "C:\\Users\\Public\\Desktop".into(),
        // (a 32 bit program's Program Files is the other one)
        (0x26, _) | (_, 0x905e_63b6) if crate::old::on() => "C:\\Program Files (x86)".into(),
        (0x2b, _) => if crate::old::on() { "C:\\Program Files (x86)\\Common Files" } else { "C:\\Program Files\\Common Files" }.into(),
        (0x1a, _) | (_, 0x3eb6_85db) => me + "\\AppData\\Roaming",
        (0x1c, _) | (_, 0xf1b3_2785) => me + "\\AppData\\Local",
        (_, 0xa520_a1a4) => me + "\\AppData\\LocalLow",
        (0x23, _) | (_, 0x62ab_5d82) => "C:\\ProgramData".into(),
        (0x00 | 0x10, _) | (_, 0xb4bf_cc3a) => me + "\\Desktop",
        (0x05, _) | (_, 0xfdd3_9ad0) => me + "\\Documents",
        (_, 0x374d_e290) => me + "\\Downloads",
        (0x27, _) | (_, 0x33e2_8130) => me + "\\Pictures",
        (0x0d, _) | (_, 0x4bd8_d571) => me + "\\Music",
        (0x0e, _) | (_, 0x1898_9b1d) => me + "\\Videos",
        (0x24, _) | (_, 0xf38b_f404) => "C:\\Windows".into(),
        (0x25, _) | (_, 0x1ac1_4e77) => "C:\\Windows\\System32".into(),
        (0x26, _) | (_, 0x905e_63b6 | 0x6d80_9377) => "C:\\Program Files".into(),
        (0x2a, _) | (_, 0x7c5a_40ef) => "C:\\Program Files (x86)".into(),
        (0x14, _) | (_, 0xfd22_8cb7) => "C:\\Windows\\Fonts".into(),
        _ => return None,
    })
}

win! {
    fn CharUpperBuffW(p: *mut u16, n: u32) -> u32 { upper(p, n as usize, true); n }
    fn CharLowerBuffW(p: *mut u16, n: u32) -> u32 { upper(p, n as usize, false); n }
    fn CharUpperA(p: *mut u8) -> *mut u8 { if (p as usize) < ONE { return (p as usize as u8).to_ascii_uppercase() as usize as _ } crate::crt::_strupr(p) }
    fn CharLowerA(p: *mut u8) -> *mut u8 { if (p as usize) < ONE { return (p as usize as u8).to_ascii_lowercase() as usize as _ } crate::crt::_strlwr(p) }
    fn CharNextW(p: *const u16) -> *const u16 { if *p == 0 { p } else { p.add(1) } }
    fn CharPrevW(a: *const u16, p: *const u16) -> *const u16 { if p > a { p.sub(1) } else { a } }
    // (every text that isn't wide is UTF-8 here, where a letter's first byte never looks like its others)
    fn CharNextA(p: *const u8) -> *const u8 { if *p == 0 { return p } let mut q = p.add(1); while *q & 0xc0 == 0x80 { q = q.add(1); } q }
    fn CharPrevA(a: *const u8, p: *const u8) -> *const u8 { let mut q = p; while q > a { q = q.sub(1); if *q & 0xc0 != 0x80 { break } } q }
    fn CharNextExA(page: u16, p: *const u8, f: u32) -> *const u8 { CharNextA(p) }
    fn CharPrevExA(page: u16, a: *const u8, p: *const u8, f: u32) -> *const u8 { CharPrevA(a, p) }
    fn CharToOemA(a: *const u8, b: *mut u8) -> i32 { libc::strcpy(b as _, a as _); 1 }
    fn OemToCharA(a: *const u8, b: *mut u8) -> i32 { libc::strcpy(b as _, a as _); 1 }
    fn IsCharAlphaNumericW(c: u16) -> i32 { crate::crt::iswalnum(c) }
    fn IsCharAlphaW(c: u16) -> i32 { crate::crt::iswalpha(c) }

    fn SHGetKnownFolderPath(id: *const u32, f: u32, token: Handle, to: *mut *mut u16) -> i32 { match folder(u32::MAX, *id) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); let v = w(&t); let p = crate::com::CoTaskMemAlloc(v.len() * 2 + 2) as *mut u16; put(&v, p, v.len() + 1); *to = p; 0 } None => { *to = std::ptr::null_mut(); 0x8007_0002u32 as i32 } } }
    fn SHGetFolderPathW(h: Handle, n: u32, token: Handle, f: u32, to: *mut u16) -> i32 { match folder(n & 0xff, 0) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); put(&w(&t), to, 260); 0 } None => 0x8007_0057u32 as i32 } }
    fn SHGetFolderPathA(h: Handle, n: u32, token: Handle, f: u32, to: *mut u8) -> i32 { match folder(n & 0xff, 0) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); put(t.as_bytes(), to, 260); 0 } None => 0x8007_0057u32 as i32 } }
    fn SHGetSpecialFolderPathW(h: Handle, to: *mut u16, n: u32, make: i32) -> i32 { (SHGetFolderPathW(h, n, 0, 0, to) == 0) as i32 }
    fn SHGetSpecialFolderPathA(h: Handle, to: *mut u8, n: u32, make: i32) -> i32 { (SHGetFolderPathA(h, n, 0, 0, to) == 0) as i32 }
    fn PathIsRelativeA(p: *const u8) -> i32 { let t = narrow(p); !(t.starts_with(['\\', '/']) || t.as_bytes().get(1) == Some(&b':')) as i32 }
    fn PathIsRelativeW(p: *const u16) -> i32 { let t = wide(p); !(t.starts_with(['\\', '/']) || t.as_bytes().get(1) == Some(&b':')) as i32 }
    fn PathFileExistsW(p: *const u16) -> i32 { path::real(&wide(p)).exists() as i32 }
    fn PathFileExistsA(p: *const u8) -> i32 { path::real(&narrow(p)).exists() as i32 }
}
