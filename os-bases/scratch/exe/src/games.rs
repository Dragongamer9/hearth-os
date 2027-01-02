//! What Direct3D's finished .dlls (DXVK, vkd3d-proton) and other C++ programs ask for besides drawing: small things of kernel32, advapi32 and the C library.

use std::sync::atomic::{AtomicU64, Ordering::*};

use crate::{file, k32, path, win::*};

/// The C library's: their caller takes what it gave off the stack. (a 32 bit program's other functions do that themselves)
pub const CALLER_CLEANS: &[&str] = &["fmaxf", "fminf", "lroundf", "_isctype", "_memccpy", "_findfirst64", "_findnext64", "_wfindfirst64", "_wfindnext64", "_findclose"];

/// What FindFirstFile says of a file, as the C library has it (_finddata64_t, _wfinddata64_t): its kind, when it was made, read and written, how big, its name.
unsafe fn found(d: &[u32; 148], to: *mut u8, wide_name: bool) {
    let time = |i: usize| { let t = d[i] as u64 | (d[i + 1] as u64) << 32; if t == 0 { -1 } else { (t as i64 - k32::TO_1970 as i64) / 10_000_000 } };
    // (0x80, an ordinary file, is 0 here)
    *(to as *mut u32) = d[0] & 0x37;
    for (i, v) in [time(1), time(3), time(5), (d[7] as i64) << 32 | d[8] as i64].into_iter().enumerate() { (to.add(8 + i * 8) as *mut i64).write_unaligned(v); }
    let name = wide((d.as_ptr() as *const u8).add(44) as *const u16);
    if wide_name { put(&w(&name), to.add(40) as *mut u16, 260); } else { put(name.as_bytes(), to.add(40), 260); }
}
pub unsafe fn first(name: String, to: *mut u8, wide_name: bool) -> isize {
    let (mut d, n) = ([0u32; 148], name.encode_utf16().chain([0]).collect::<Vec<u16>>());
    let h = file::FindFirstFileW(n.as_ptr(), d.as_mut_ptr() as _);
    if h == BAD { missing_file(); return -1 }
    found(&d, to, wide_name);
    h as isize
}
pub unsafe fn next(h: isize, to: *mut u8, wide_name: bool) -> i32 { let mut d = [0u32; 148]; if file::FindNextFileW(h as Handle, d.as_mut_ptr() as _) == 0 { missing_file(); return -1 } found(&d, to, wide_name); 0 }
/// ENOENT, where the C library says what went wrong.
unsafe fn missing_file() { if let Some(f) = crate::crt::find("_errno") { let f: extern "win64" fn() -> *mut i32 = std::mem::transmute(f); *f() = 2; } }

win! {
    fn _findfirst64(name: *const u8, to: *mut u8) -> isize { first(narrow(name), to, false) }
    fn _findnext64(h: isize, to: *mut u8) -> i32 { next(h, to, false) }
    fn _wfindfirst64(name: *const u16, to: *mut u8) -> isize { first(wide(name), to, true) }
    fn _wfindnext64(h: isize, to: *mut u8) -> i32 { next(h, to, true) }
    fn _findclose(h: isize) -> i32 { if file::FindClose(h as Handle) != 0 { 0 } else { -1 } }
    fn _isctype(c: i32, kind: i32) -> i32 { if !(0..256).contains(&c) { return 0 } let (c, mut k) = (c as u16, 0u16); k32::GetStringTypeW(1, &c, 1, &mut k); k as i32 & kind }
    fn _memccpy(to: usize, from: usize, c: i32, n: usize) -> usize { libc::memccpy(to as _, from as _, c, n) as usize }
    fn GetThreadLocale() -> u32 { k32::GetUserDefaultLCID() }
    fn SetThreadErrorMode(how: u32, was: *mut u32) -> i32 { if !was.is_null() { *was = 0; } 1 }
    fn GetPriorityClass(h: Handle) -> u32 { 0x20 }
    // (one processor group and one node of memory, as on every ordinary PC)
    fn GetNumaHighestNodeNumber(n: *mut u32) -> i32 { *n = 0; 1 }
    fn GetNumaProcessorNode(p: u8, n: *mut u8) -> i32 { *n = 0; 1 }
    fn GetCurrentProcessorNumberEx(p: *mut u16) { *p = 0; *p.add(1) = libc::sched_getcpu().max(0) as u16; }
    fn GetThreadGroupAffinity(h: Handle, p: *mut usize) -> i32 { (*p, *p.add(1)) = ((1usize << std::thread::available_parallelism().map_or(1, |n| n.get()).min(63)) - 1, 0); 1 }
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
