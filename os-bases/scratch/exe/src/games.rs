//! What Direct3D's finished .dlls (DXVK, vkd3d-proton) and other C++ programs ask for besides drawing: small things of kernel32, advapi32 and the C library.

use std::sync::atomic::{AtomicU64, Ordering::*};

use crate::{k32, path, sync, win::*};

extern "C" { static timezone: libc::c_long; static daylight: i32; static tzname: [*mut u8; 2]; }

/// What was there of a letter that isn't whole yet: how many bytes, and which (an mbstate_t has room for 8).
unsafe fn letter(to: *mut u16, t: *const u8, n: usize, kept: *mut [u8; 8]) -> usize {
    static mut OWN: [u8; 8] = [0; 8];
    let kept = if kept.is_null() { &raw mut OWN } else { kept };
    if t.is_null() { *kept = [0; 8]; return 0 }
    let had: [u8; 8] = *kept;
    let mut b = had[1..1 + (had[0] as usize).min(3)].to_vec();
    for i in 0..n {
        b.push(*t.add(i));
        match std::str::from_utf8(&b) {
            Ok(s) => {
                *kept = [0; 8];
                let c = s.chars().next().unwrap_or('\0') as u32;
                if c > 0xffff { return wrong() }
                if !to.is_null() { *to = c as u16; }
                return if c == 0 { 0 } else { i + 1 };
            }
            Err(e) if e.error_len().is_some() || b.len() > 3 => { *kept = [0; 8]; return wrong() }
            Err(_) => {}
        }
    }
    (*kept)[0] = b.len() as u8;
    (&mut (*kept))[1..1 + b.len()].copy_from_slice(&b);
    usize::MAX - 1
}
/// EILSEQ, as Windows counts it.
unsafe fn wrong() -> usize { if let Some(f) = crate::crt::find("_errno") { let f: extern "win64" fn() -> *mut i32 = std::mem::transmute(f); *f() = 42; } usize::MAX }

static FILES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
fn files() -> *mut sync::Section { FILES.as_ptr() as _ }

/// The C library's: their caller takes what it gave off the stack. (a 32 bit program's other functions do that themselves)
pub const CALLER_CLEANS: &[&str] = &["mbrtowc", "mbrlen", "wcrtomb", "iswctype", "strxfrm", "wcsxfrm", "wcscoll", "wcsftime", "__timezone", "__daylight", "__tzname", "_lock_file", "_unlock_file", "_crt_at_quick_exit", "fmaxf", "fminf", "lroundf"];

/// The C library's numbers of the time zone, where a 32 bit program reaches them too: seconds, whether there's a summer time, and two names.
fn zone() -> usize {
    static Z: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *Z.get_or_init(|| unsafe {
        libc::tzset();
        let p = crate::com::Low::room(32);
        (*(p.at() as *mut i32), *((p.at() + 4) as *mut i32)) = (timezone as i32, daylight);
        for i in 0..2 { let t = narrow(tzname[i]); let l = crate::com::Low::room(t.len() + 1); put(t.as_bytes(), l.at() as *mut u8, t.len() + 1); crate::com::set_word(p.at() + 8 + i * crate::com::long(), l.at()); std::mem::forget(l); }
        let at = p.at();
        std::mem::forget(p);
        at
    })
}

win! {
    fn mbrtowc(to: *mut u16, t: *const u8, n: usize, kept: *mut [u8; 8]) -> usize { letter(to, t, n, kept) }
    fn mbrlen(t: *const u8, n: usize, kept: *mut [u8; 8]) -> usize { letter(std::ptr::null_mut(), t, n, kept) }
    fn wcrtomb(to: *mut u8, c: u16, kept: *mut [u8; 8]) -> usize {
        if to.is_null() { return 1 }
        let Some(c) = char::from_u32(c as u32) else { return wrong() };
        let mut b = [0; 4];
        let s = c.encode_utf8(&mut b);
        std::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len());
        s.len()
    }
    fn iswctype(c: u16, kind: u16) -> i32 { let mut k = 0u16; k32::GetStringTypeW(1, &c, 1, &mut k); (k & kind) as i32 }
    fn strxfrm(to: *mut u8, t: *const u8, n: usize) -> usize { let l = libc::strlen(t as _); if l < n { std::ptr::copy_nonoverlapping(t, to, l + 1); } l }
    fn wcsxfrm(to: *mut u16, t: *const u16, n: usize) -> usize { let mut l = 0; while *t.add(l) != 0 { l += 1; } if l < n { std::ptr::copy_nonoverlapping(t, to, l + 1); } l }
    fn wcscoll(a: *const u16, b: *const u16) -> i32 { let mut i = 0; loop { let (x, y) = (*a.add(i), *b.add(i)); if x != y || x == 0 { return (x as i32 - y as i32).signum() } i += 1; } }
    fn wcsftime(to: *mut u16, n: usize, how: *const u16, t: *const u8) -> usize {
        let mut m: libc::tm = std::mem::zeroed();
        std::ptr::copy_nonoverlapping(t, &mut m as *mut _ as *mut u8, 36);
        let Ok(how) = std::ffi::CString::new(wide(how)) else { return 0 };
        let mut b = vec![0u8; n * 4 + 1];
        let l = libc::strftime(b.as_mut_ptr() as _, b.len(), how.as_ptr(), &m);
        let v = w(&String::from_utf8_lossy(&b[..l]));
        if v.len() + 1 > n { return 0 }
        put(&v, to, n) as usize
    }
    fn __timezone() -> usize { zone() }
    fn __daylight() -> usize { zone() + 4 }
    fn __tzname() -> usize { zone() + 8 }
    fn _lock_file(f: usize) { sync::EnterCriticalSection(files()) }
    fn _unlock_file(f: usize) { sync::LeaveCriticalSection(files()) }
    fn _crt_at_quick_exit(f: usize) -> i32 { -1 }
    fn fmaxf(x: f32, y: f32) -> f32 { x.max(y) }
    fn lroundf(x: f32) -> i32 { x.round() as i32 }
    fn fminf(x: f32, y: f32) -> f32 { x.min(y) }
    fn ReplaceFileA(old: *const u8, new: *const u8, kept: *const u8, how: u32, a: usize, b: usize) -> i32 {
        let (old, new) = (path::real(&narrow(old)), path::real(&narrow(new)));
        if !old.is_file() { set_error(err::NOT_FOUND); return 0 }
        if !kept.is_null() { let k = path::real(&narrow(kept)); let _ = std::fs::remove_file(&k); if let Err(e) = std::fs::hard_link(&old, &k) { set_error(from_io(&e)); return 0 } }
        ok(std::fs::rename(new, old))
    }
    fn FreeLibraryAndExitThread(h: usize, code: u32) { crate::run::leave(code) }
    // As long as there's no registry, nothing is in it, which is what these say. `registry.rs` is asked first: once it has them, take these out.
    fn RegOpenKeyA(k: Handle, name: *const u8, out: *mut Handle) -> u32 { err::NOT_FOUND }
    fn RegOpenKeyExA(k: Handle, name: *const u8, o: u32, access: u32, out: *mut Handle) -> u32 { err::NOT_FOUND }
    fn RegQueryValueExA(k: Handle, name: *const u8, r: usize, kind: *mut u32, to: *mut u8, n: *mut u32) -> u32 { err::HANDLE }
    fn RegQueryValueExW(k: Handle, name: *const u16, r: usize, kind: *mut u32, to: *mut u8, n: *mut u32) -> u32 { err::HANDLE }
    fn RegCloseKey(k: Handle) -> u32 { err::HANDLE }
    fn AllocateLocallyUniqueId(to: *mut u32) -> i32 { static N: AtomicU64 = AtomicU64::new(1000); let n = N.fetch_add(1, SeqCst); *to = n as u32; *to.add(1) = (n >> 32) as u32; 1 }
    // (when a program ends here its .dlls are left as they are, so none of them is ever asked anything during it)
    fn RtlDllShutdownInProgress() -> u8 { 0 }
    // Waiting for less than a thousandth of a second, for an even number of pictures: Linux wakes up within about 50 millionths, so that's what it says.
    fn NtDelayExecution(alert: u8, t: *const i64) -> i32 { let t = *t; let left = if t < 0 { t.unsigned_abs() } else { (t as u64).saturating_sub(k32::filetime(std::time::SystemTime::now())) }; if left == 0 { std::thread::yield_now(); } else { std::thread::sleep(std::time::Duration::from_nanos(left.saturating_mul(100))); } 0 }
    fn NtQueryTimerResolution(slow: *mut u32, fast: *mut u32, now: *mut u32) -> i32 { (*slow, *fast, *now) = (500, 500, 500); 0 }
    fn NtSetTimerResolution(want: u32, set: u8, now: *mut u32) -> i32 { *now = 500; 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_can_come_in_pieces() {
        unsafe {
            let (mut c, mut k) = (0u16, [0u8; 8]);
            assert_eq!(mbrtowc(&mut c, "é".as_ptr(), 2, &mut k), 2);
            assert_eq!(c, 'é' as u16);
            let e = "€".as_bytes();
            assert_eq!(mbrtowc(&mut c, e.as_ptr(), 1, &mut k), usize::MAX - 1);
            assert_eq!(mbrtowc(&mut c, e.as_ptr().add(1), 2, &mut k), 2);
            assert_eq!(c, '€' as u16);
            assert_eq!(mbrtowc(&mut c, b"\0".as_ptr(), 1, &mut k), 0);
        }
    }
}
