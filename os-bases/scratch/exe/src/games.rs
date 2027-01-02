//! What Direct3D's finished .dlls (DXVK, vkd3d-proton) and other C++ programs ask for besides drawing: small things of kernel32, advapi32 and the C library.

use std::sync::atomic::{AtomicU64, Ordering::*};

use crate::{k32, path, win::*};

extern "C" { static timezone: libc::c_long; static daylight: i32; static tzname: [*mut u8; 2]; }

/// The C library's: their caller takes what it gave off the stack. (a 32 bit program's other functions do that themselves)
pub const CALLER_CLEANS: &[&str] = &["__timezone", "__daylight", "__tzname", "fmaxf", "fminf", "lroundf"];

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
    fn __timezone() -> usize { zone() }
    fn __daylight() -> usize { zone() + 4 }
    fn __tzname() -> usize { zone() + 8 }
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
    fn AllocateLocallyUniqueId(to: *mut u32) -> i32 { static N: AtomicU64 = AtomicU64::new(1000); let n = N.fetch_add(1, SeqCst); *to = n as u32; *to.add(1) = (n >> 32) as u32; 1 }
    // (when a program ends here its .dlls are left as they are, so none of them is ever asked anything during it)
    fn RtlDllShutdownInProgress() -> u8 { 0 }
    // Waiting for less than a thousandth of a second, for an even number of pictures: Linux wakes up within about 50 millionths, so that's what it says.
    fn NtDelayExecution(alert: u8, t: *const i64) -> i32 { let t = *t; let left = if t < 0 { t.unsigned_abs() } else { (t as u64).saturating_sub(k32::filetime(std::time::SystemTime::now())) }; if left == 0 { std::thread::yield_now(); } else { std::thread::sleep(std::time::Duration::from_nanos(left.saturating_mul(100))); } 0 }
    fn NtQueryTimerResolution(slow: *mut u32, fast: *mut u32, now: *mut u32) -> i32 { (*slow, *fast, *now) = (500, 500, 500); 0 }
    fn NtSetTimerResolution(want: u32, set: u8, now: *mut u32) -> i32 { *now = 500; 0 }
}
