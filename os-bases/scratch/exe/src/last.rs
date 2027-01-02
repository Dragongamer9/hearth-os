//! What a program that only prints text asks for from the .dlls for windows and objects. It's looked for last: once the parts for those have one of
//! these themselves, theirs is the one that's used. And functions that are asked for by their number.

use crate::{k32, path, win::*};

/// The functions of these .dlls that are known by a number, as their import libraries list them.
pub fn numbered(dll: &str, n: u16) -> Option<&'static str> {
    let all: &[(u16, &str)] = match dll {
        "ws2_32" | "wsock32" => &[(1, "accept"), (2, "bind"), (3, "closesocket"), (4, "connect"), (5, "getpeername"), (6, "getsockname"), (7, "getsockopt"), (8, "htonl"), (9, "htons"), (10, "ioctlsocket"), (11, "inet_addr"), (12, "inet_ntoa"), (13, "listen"), (14, "ntohl"), (15, "ntohs"), (16, "recv"), (17, "recvfrom"), (18, "select"), (19, "send"), (20, "sendto"), (21, "setsockopt"), (22, "shutdown"), (23, "socket"), (51, "gethostbyaddr"), (52, "gethostbyname"), (53, "getprotobyname"), (55, "getservbyname"), (56, "getservbyport"), (57, "gethostname"), (111, "WSAGetLastError"), (112, "WSASetLastError"), (115, "WSAStartup"), (116, "WSACleanup"), (151, "__WSAFDIsSet")],
        "oleaut32" => &[(2, "SysAllocString"), (3, "SysReAllocString"), (4, "SysAllocStringLen"), (5, "SysReAllocStringLen"), (6, "SysFreeString"), (7, "SysStringLen"), (8, "VariantInit"), (9, "VariantClear"), (10, "VariantCopy"), (149, "SysStringByteLen"), (150, "SysAllocStringByteLen")],
        _ => &[],
    };
    all.iter().find(|a| a.0 == n).map(|a| a.1)
}

/// A BSTR: how many bytes it has is in the four before it.
unsafe fn text(from: *const u8, bytes: usize) -> usize {
    let p = libc::malloc(bytes + 12) as usize;
    if p == 0 { return 0 }
    *((p + 4) as *mut u32) = bytes as u32;
    if from.is_null() { std::ptr::write_bytes((p + 8) as *mut u8, 0, bytes); } else { std::ptr::copy_nonoverlapping(from, (p + 8) as *mut u8, bytes); }
    std::ptr::write_bytes((p + 8 + bytes) as *mut u8, 0, 4);
    p + 8
}
unsafe fn upper(p: *mut u16, n: usize, up: bool) { let v = w(&{ let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); if up { t.to_uppercase() } else { t.to_lowercase() } }); if v.len() == n { std::ptr::copy_nonoverlapping(v.as_ptr(), p, n); } else { for i in 0..n { let c = *p.add(i); *p.add(i) = if up { crate::crt::towupper(c) } else { crate::crt::towlower(c) }; } } }
const ONE: usize = 65536;
/// The folders a program asks for by number (CSIDL) or by name (FOLDERID).
pub fn folder(number: u32, id: u32) -> Option<String> {
    let me = format!("C:\\Users\\{}", path::places().user);
    Some(match (number, id) {
        (0x28, _) | (_, 0x5e6c_858f) => me,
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
    fn CharUpperW(p: *mut u16) -> *mut u16 { if (p as usize) < ONE { return crate::crt::towupper(p as usize as u16) as usize as _ } upper(p, k32::lstrlenW(p) as usize, true); p }
    fn CharLowerW(p: *mut u16) -> *mut u16 { if (p as usize) < ONE { return crate::crt::towlower(p as usize as u16) as usize as _ } upper(p, k32::lstrlenW(p) as usize, false); p }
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

    fn CoTaskMemAlloc(n: usize) -> usize { libc::malloc(n.max(1)) as usize }
    fn CoTaskMemRealloc(p: usize, n: usize) -> usize { libc::realloc(p as _, n.max(1)) as usize }
    fn CoTaskMemFree(p: usize) { libc::free(p as _) }
    fn SysAllocString(p: *const u16) -> usize { if p.is_null() { 0 } else { text(p as _, k32::lstrlenW(p) as usize * 2) } }
    fn SysAllocStringLen(p: *const u16, n: u32) -> usize { text(p as _, n as usize * 2) }
    fn SysAllocStringByteLen(p: *const u8, n: u32) -> usize { text(p, n as usize) }
    fn SysReAllocString(at: *mut usize, p: *const u16) -> i32 { let new = SysAllocString(p); SysFreeString(*at); *at = new; 1 }
    fn SysReAllocStringLen(at: *mut usize, p: *const u16, n: u32) -> i32 { let new = SysAllocStringLen(p, n); SysFreeString(*at); *at = new; 1 }
    fn SysFreeString(p: usize) { if p != 0 { libc::free((p - 8) as _) } }
    fn SysStringByteLen(p: usize) -> u32 { if p == 0 { 0 } else { *((p - 4) as *const u32) } }
    fn SysStringLen(p: usize) -> u32 { SysStringByteLen(p) / 2 }
    // (VARIANT: what it is in the first two bytes, and what it has at 8. An object is counted by itself: one more, one less)
    fn VariantInit(v: *mut [u64; 3]) { *v = [0; 3] }
    fn VariantClear(v: *mut [u64; 3]) -> i32 { match (*v)[0] as u16 { 8 => SysFreeString((*v)[1] as usize), 9 | 13 if (*v)[1] != 0 => { let t = *((*v)[1] as *const *const usize); let f: extern "win64" fn(u64) -> u32 = std::mem::transmute(*t.add(2)); f((*v)[1]); } k if k & 0x6000 == 0x2000 => return 0x8002_0008u32 as i32, _ => {} } *v = [0; 3]; 0 }
    fn VariantCopy(to: *mut [u64; 3], from: *const [u64; 3]) -> i32 {
        if to as usize == from as usize { return 0 }
        let r = VariantClear(to);
        if r != 0 { return r }
        let mut v = *from;
        match v[0] as u16 { 8 => v[1] = SysAllocStringByteLen(v[1] as _, SysStringByteLen(v[1] as usize)) as u64, 9 | 13 if v[1] != 0 => { let t = *(v[1] as *const *const usize); let f: extern "win64" fn(u64) -> u32 = std::mem::transmute(*t.add(1)); f(v[1]); } k if k & 0x6000 == 0x2000 => return 0x8002_0008u32 as i32, _ => {} }
        *to = v;
        0
    }

    fn SHGetKnownFolderPath(id: *const u32, f: u32, token: Handle, to: *mut *mut u16) -> i32 { match folder(u32::MAX, *id) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); let v = w(&t); let p = CoTaskMemAlloc(v.len() * 2 + 2) as *mut u16; put(&v, p, v.len() + 1); *to = p; 0 } None => { *to = std::ptr::null_mut(); 0x8007_0002u32 as i32 } } }
    fn SHGetFolderPathW(h: Handle, n: u32, token: Handle, f: u32, to: *mut u16) -> i32 { match folder(n & 0xff, 0) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); put(&w(&t), to, 260); 0 } None => 0x8007_0057u32 as i32 } }
    fn SHGetFolderPathA(h: Handle, n: u32, token: Handle, f: u32, to: *mut u8) -> i32 { match folder(n & 0xff, 0) { Some(t) => { let _ = std::fs::create_dir_all(path::real(&t)); put(t.as_bytes(), to, 260); 0 } None => 0x8007_0057u32 as i32 } }
    fn PathIsRelativeA(p: *const u8) -> i32 { let t = narrow(p); !(t.starts_with(['\\', '/']) || t.as_bytes().get(1) == Some(&b':')) as i32 }
    fn PathIsRelativeW(p: *const u16) -> i32 { let t = wide(p); !(t.starts_with(['\\', '/']) || t.as_bytes().get(1) == Some(&b':')) as i32 }
    fn PathFileExistsW(p: *const u16) -> i32 { path::real(&wide(p)).exists() as i32 }
    fn PathFileExistsA(p: *const u8) -> i32 { path::real(&narrow(p)).exists() as i32 }
}
