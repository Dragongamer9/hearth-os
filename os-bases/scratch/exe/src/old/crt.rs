//! The C library for 32 bit programs: functions with any number of arguments (4 bytes each here), times of 4 bytes, and what old compilers ask for.

use std::{arch::asm, sync::{Mutex, OnceLock}};

use super::{full, seh, Full, Raw, Regs};
use crate::{crt::{self, a16, a8, into16, into8, lists, say, std_stream}, fmt::format, path, win::*};

/// C++'s new and delete, and other names for the same.
pub fn also(n: &str) -> &str {
    match n {
        "??2@YAPAXI@Z" | "??_U@YAPAXI@Z" | "??2@YAPAXIABUnothrow_t@std@@@Z" | "??_U@YAPAXIABUnothrow_t@std@@@Z" => "malloc",
        "??3@YAXPAX@Z" | "??_V@YAXPAX@Z" | "??3@YAXPAXI@Z" | "??_V@YAXPAXI@Z" => "free",
        "?terminate@@YAXXZ" => "terminate",
        "_localtime32" => "localtime", "_gmtime32" => "gmtime", "_mktime32" => "mktime", "_ctime32" => "ctime", "_difftime32" => "difftime", "_time32" => "time",
        "_findfirst32" => "_findfirst", "_findnext32" => "_findnext", "_wfindfirst32" => "_wfindfirst", "_wfindnext32" => "_wfindnext", "_ftime32" => "_ftime", "_utime32" => "_utime", "_wutime32" => "_wutime",
        "_stat32" => "_stat", "_wstat32" => "_wstat", "_fstat32" => "_fstat",
        "_ftol2" | "_ftol2_sse" => "_ftol",
        n => n,
    }
}

/// What programs read straight from the library.
pub const DATA: &[&str] = &["_iob", "_fmode", "_commode", "_acmdln", "_wcmdln", "__initenv", "__winitenv", "_adjust_fdiv", "_environ", "_wenviron", "__argc", "__argv", "__wargv", "__mb_cur_max", "_pctype", "_osver", "_winver", "_winmajor", "_winminor", "_HUGE", "_timezone", "_daylight", "_tzname"];
pub fn data(n: &str) -> Option<usize> {
    let n = also(n);
    if let "_environ" | "_wenviron" | "_iob" | "_fmode" | "_commode" | "_acmdln" | "_wcmdln" | "__initenv" | "__winitenv" = n { return crt::other(n) }
    if let "_timezone" | "_daylight" | "_tzname" = n { return crate::crt_more::find(n) }
    let v: u64 = match n {
        "__argc" => lists().argc as u64, "__argv" => lists().argv as u64, "__wargv" => lists().wargv as u64,
        "__mb_cur_max" => 1, "_pctype" => unsafe { let s = crt::sig("__pctype_func")?; let f: extern "win64" fn() -> usize = std::mem::transmute(s.at); f() as u64 },
        "_osver" => 22631, "_winver" => 0xa00, "_winmajor" => 10, "_HUGE" => f64::INFINITY.to_bits(), "_adjust_fdiv" | "_winminor" => 0,
        _ => return None,
    };
    Some(Box::leak(Box::new(v)) as *mut u64 as usize)
}

/// Texts of Linux' own library are wherever it is: a program gets its own copy, the same one each time.
pub const TEXTS: &[&str] = &["setlocale", "strerror"];
pub unsafe fn low_text(p: usize) -> u32 {
    static KEPT: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());
    let t = narrow(p as _);
    let mut k = KEPT.lock().unwrap();
    if let Some(x) = k.iter().find(|x| x.0 == t) { return x.1 }
    let a = keep_a(&t) as usize as u32;
    k.push((t, a));
    a
}

/// The list after the n-th argument, as `format` takes it.
unsafe fn rest(r: &Regs, n: usize) -> *const u64 { r.args().add(n) as _ }
unsafe fn a(r: &Regs, n: usize) -> u64 { r.arg(n) as u64 }

pub fn raw(n: &str) -> Option<(Raw, u32)> {
    let f: Raw = match n {
        "printf" => |r| unsafe { r.eax = say(std_stream(1), format(&a8(a(r, 0)), rest(r, 1), false)) as u32 },
        "fprintf" => |r| unsafe { r.eax = say(a(r, 0) as usize, format(&a8(a(r, 1)), rest(r, 2), false)) as u32 },
        "sprintf" => |r| unsafe { r.eax = into8(a(r, 0), usize::MAX >> 1, &format(&a8(a(r, 1)), rest(r, 2), false), false) as u32 },
        "sprintf_s" => |r| unsafe { r.eax = into8(a(r, 0), a(r, 1) as usize, &format(&a8(a(r, 2)), rest(r, 3), false), false) as u32 },
        "_snprintf" => |r| unsafe { r.eax = into8(a(r, 0), a(r, 1) as usize, &format(&a8(a(r, 2)), rest(r, 3), false), true) as u32 },
        "_snprintf_s" => |r| unsafe { r.eax = into8(a(r, 0), a(r, 1) as usize, &format(&a8(a(r, 3)), rest(r, 4), false), false) as u32 },
        "_snwprintf_s" => |r| unsafe { r.eax = into16(a(r, 0), (a(r, 1) as usize).min((a(r, 2) as u32).saturating_add(1) as usize), &format(&a16(a(r, 3)), rest(r, 4), true), false) as u32 },
        "_scprintf" => |r| unsafe { r.eax = format(&a8(a(r, 0)), rest(r, 1), false).len() as u32 },
        "wprintf" => |r| unsafe { r.eax = say(std_stream(1), format(&a16(a(r, 0)), rest(r, 1), true)) as u32 },
        "fwprintf" => |r| unsafe { r.eax = say(a(r, 0) as usize, format(&a16(a(r, 1)), rest(r, 2), true)) as u32 },
        "swprintf" => |r| unsafe { r.eax = into16(a(r, 0), usize::MAX >> 2, &format(&a16(a(r, 1)), rest(r, 2), true), true) as u32 },
        "swprintf_s" => |r| unsafe { r.eax = into16(a(r, 0), a(r, 1) as usize, &format(&a16(a(r, 2)), rest(r, 3), true), false) as u32 },
        "_snwprintf" => |r| unsafe { r.eax = into16(a(r, 0), a(r, 1) as usize, &format(&a16(a(r, 2)), rest(r, 3), true), true) as u32 },
        "sscanf" => |r| unsafe { r.eax = crt::scan(&narrow(a(r, 0) as _), &narrow(a(r, 1) as _), rest(r, 2)) as u32 },
        "scanf" => |r| unsafe { r.eax = crt::scan_line(std_stream(0), &narrow(a(r, 0) as _), rest(r, 1)) as u32 },
        "fscanf" => |r| unsafe { r.eax = crt::scan_line(a(r, 0) as usize, &narrow(a(r, 1) as _), rest(r, 2)) as u32 },
        "_spawnl" | "_spawnlp" => |r| unsafe { r.eax = crate::fds::listed(r.arg(0) as i32, r.arg(1) as usize, rest(r, 2) as usize, true) as u32 },
        "_execl" | "_execlp" => |r| unsafe { r.eax = crate::fds::listed(2, r.arg(0) as usize, rest(r, 1) as usize, true) as u32 },
        "_setjmp" | "_setjmp3" | "setjmp" => |r| unsafe { remember(r) },
        "longjmp" => |r| unsafe { go_back(r) },
        "_except_handler3" => seh::handler3,
        "_except_handler4_common" => seh::handler4,
        "_ftol" => |r| unsafe {
            let mut v = 0i64;
            asm!("fisttp qword ptr [{}]", in(reg) &mut v, out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _, out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _, options(nostack));
            r.give(v as u64)
        },
        // (old compilers pass these their numbers in the math part itself)
        "_CIpow" => |r| unsafe { let y = take(); let x = take(); r.give_f(x.powf(y)) },
        "_CIfmod" => |r| unsafe { let y = take(); let x = take(); r.give_f(x % y) },
        "_CIatan2" => |r| unsafe { let x = take(); let y = take(); r.give_f(y.atan2(x)) },
        "_CIsqrt" => |r| unsafe { let x = take(); r.give_f(x.sqrt()) },
        "_CIsin" => |r| unsafe { let x = take(); r.give_f(x.sin()) },
        "_CIcos" => |r| unsafe { let x = take(); r.give_f(x.cos()) },
        "_CItan" => |r| unsafe { let x = take(); r.give_f(x.tan()) },
        "_CIexp" => |r| unsafe { let x = take(); r.give_f(x.exp()) },
        "_CIlog" => |r| unsafe { let x = take(); r.give_f(x.ln()) },
        "_CIlog10" => |r| unsafe { let x = take(); r.give_f(x.log10()) },
        "_CIacos" => |r| unsafe { let x = take(); r.give_f(x.acos()) },
        "_CIasin" => |r| unsafe { let x = take(); r.give_f(x.asin()) },
        "_CIatan" => |r| unsafe { let x = take(); r.give_f(x.atan()) },
        _ => return None,
    };
    Some((f, 0))
}
/// The number in the math part's first place, taken away there. (nothing of ours uses that part, so it's still as the program left it)
#[inline(never)]
unsafe fn take() -> f64 { let mut v = 0f64; asm!("fstp qword ptr [{}]", in(reg) &mut v, options(nostack)); v }

// _JUMP_BUFFER: ebp, ebx, edi, esi, esp, eip, the first error handler, how deep in it, "VC20", a function that puts things away, and six words for it
unsafe fn remember(r: &mut Regs) {
    let b = r.arg(0) as usize as *mut u32;
    for (i, v) in [r.ebp, r.ebx, r.edi, r.esi, r.sp(), r.ret, seh::first()].into_iter().enumerate() { *b.add(i) = v; }
    r.eax = 0;
}
unsafe fn go_back(r: &mut Regs) -> ! {
    let (b, v) = (r.arg(0) as usize as *const u32, r.arg(1));
    let at = |n: usize| *b.add(n);
    // (the functions in between get to put their things away first)
    if seh::first() != at(6) { seh::unwind_to(at(6), std::ptr::null_mut(), r); }
    full(&Full { ebp: at(0), ebx: at(1), edi: at(2), esi: at(3), esp: at(4), eip: at(5), edx: 0, ecx: 0, eax: v.max(1), flags: 0x202, fx: 0 })
}

/// struct _stat: times of 4 bytes, and a size of 4 or (the one with i64) 8.
unsafe fn stat(p: &std::path::Path, to: *mut u8, big: bool) -> i32 {
    use std::os::unix::fs::MetadataExt;
    let m = match std::fs::metadata(p) { Ok(m) => m, Err(e) => { crt::set_errno(e.raw_os_error().unwrap_or(0)); return -1 } };
    std::ptr::write_bytes(to, 0, if big { 48 } else { 36 });
    *(to.add(6) as *mut u16) = if m.is_dir() { 0x4000 } else if m.mode() & libc::S_IFMT == libc::S_IFCHR { 0x2000 } else { 0x8000 } | (m.mode() & 0o700) as u16;
    *(to.add(8) as *mut u16) = 1;
    let t = if big { (to.add(24) as *mut u64).write_unaligned(m.len()); 32 } else { *(to.add(20) as *mut u32) = m.len() as u32; 24 };
    for (i, v) in [m.atime(), m.mtime(), m.ctime()].into_iter().enumerate() { *(to.add(t + i * 4) as *mut i32) = v as i32; }
    0
}
/// struct _finddata32_t from the one with long times: what it is, three times, how big, and the name.
unsafe fn found(d: &[u8; 560], to: *mut u8, wide_name: bool) {
    let at = |i: usize| (d.as_ptr().add(i) as *const u32).read_unaligned();
    for (i, v) in [at(0), at(8), at(16), at(24), at(32)].into_iter().enumerate() { *(to as *mut u32).add(i) = v; }
    std::ptr::copy_nonoverlapping(d.as_ptr().add(40), to.add(20), if wide_name { 520 } else { 260 });
}
unsafe fn find_first(name: String, to: *mut u8, wide_name: bool) -> isize { let mut d = [0u8; 560]; let h = crate::games::first(name, d.as_mut_ptr(), wide_name); if h != -1 { found(&d, to, wide_name); } h }
unsafe fn find_next(h: isize, to: *mut u8, wide_name: bool) -> i32 { let mut d = [0u8; 560]; let r = crate::games::next(h, d.as_mut_ptr(), wide_name); if r == 0 { found(&d, to, wide_name); } r }
/// The same with times of 8 bytes.
unsafe fn touch(name: usize, n: usize, t: *const [i32; 2]) -> i32 { let long = if t.is_null() { [0; 2] } else { [(*t)[0] as i64, (*t)[1] as i64] }; let s = crate::crt_more::sig(if name == 1 { "_utime64" } else { "_wutime64" }).map_or(0, |s| s.at); let f: extern "win64" fn(usize, *const [i64; 2]) -> i32 = std::mem::transmute(s); f(n, if t.is_null() { std::ptr::null() } else { &long }) }
fn by_fd(n: i32) -> std::path::PathBuf { crate::fds::raw(n).unwrap_or_default() }

win! {
    // (a 32 bit program's time_t is 4 bytes, unless it asks for the one with 64 in its name)
    fn time(p: *mut i32) -> i32 { let t = libc::time(std::ptr::null_mut()) as i32; if !p.is_null() { *p = t; } t }
    fn localtime(t: *const i32) -> *mut u8 { crt::tm(*t as i64, true, crt::my_tm()); crt::my_tm() }
    fn gmtime(t: *const i32) -> *mut u8 { crt::tm(*t as i64, false, crt::my_tm()); crt::my_tm() }
    fn _localtime32_s(to: *mut u8, t: *const i32) -> i32 { crt::tm(*t as i64, true, to); 0 }
    fn _gmtime32_s(to: *mut u8, t: *const i32) -> i32 { crt::tm(*t as i64, false, to); 0 }
    fn mktime(p: *mut u8) -> i32 { let mut m = crt::from_tm(p); let t = libc::mktime(&mut m); std::ptr::copy_nonoverlapping(&m as *const _ as *const u8, p, 36); i32::try_from(t).unwrap_or(-1) }
    fn ctime(t: *const i32) -> usize { let m = crt::from_tm(localtime(t)); let b = libc::malloc(32); libc::asctime_r(&m, b as _) as usize }
    fn difftime(a: i32, b: i32) -> f64 { a as f64 - b as f64 }
    fn _stat(n: *const u8, to: *mut u8) -> i32 { stat(&path::real(&narrow(n)), to, false) }
    fn _wstat(n: *const u16, to: *mut u8) -> i32 { stat(&path::real(&wide(n)), to, false) }
    fn _fstat(n: i32, to: *mut u8) -> i32 { stat(&by_fd(n), to, false) }
    fn _stati64(n: *const u8, to: *mut u8) -> i32 { stat(&path::real(&narrow(n)), to, true) }
    fn _wstati64(n: *const u16, to: *mut u8) -> i32 { stat(&path::real(&wide(n)), to, true) }
    fn _fstati64(n: i32, to: *mut u8) -> i32 { stat(&by_fd(n), to, true) }

    fn _findfirst(n: *const u8, to: *mut u8) -> isize { find_first(narrow(n), to, false) }
    fn _findnext(h: isize, to: *mut u8) -> i32 { find_next(h, to, false) }
    fn _wfindfirst(n: *const u16, to: *mut u8) -> isize { find_first(wide(n), to, true) }
    fn _wfindnext(h: isize, to: *mut u8) -> i32 { find_next(h, to, true) }
    fn _utime(n: usize, t: *const [i32; 2]) -> i32 { touch(1, n, t) }
    fn _wutime(n: usize, t: *const [i32; 2]) -> i32 { touch(2, n, t) }
    // struct __timeb32: seconds, thousandths, minutes west of Greenwich, and summer
    fn _ftime(p: *mut i32) { let mut b = [0i64; 2]; let s = crate::crt_more::sig("_ftime64_s").map_or(0, |s| s.at); let f: extern "win64" fn(*mut i64) -> i32 = std::mem::transmute(s); f(b.as_mut_ptr()); *p = b[0] as i32; std::ptr::copy_nonoverlapping(b.as_ptr().add(1) as *const u8, p.add(1) as *mut u8, 6); }

    fn _initterm(a: *const u32, b: *const u32) { let mut p = a; while p < b { if *p != 0 { super::call(*p, [0; 4]); } p = p.add(1); } }
    fn _initterm_e(a: *const u32, b: *const u32) -> i32 { let mut p = a; while p < b { if *p != 0 { let r = super::call(*p, [0; 4]); if r != 0 { return r as i32 } } p = p.add(1); } 0 }
    fn __dllonexit(f: Back, a: usize, b: usize) -> usize { let s = crt::sig("atexit").map_or(0, |s| s.at); let g: extern "win64" fn(Back) -> i32 = std::mem::transmute(s); g(f); f }
    fn __p___initenv() -> usize { crt::other("__initenv").unwrap_or(0) }
    fn __p__iob() -> usize { crt::other("_iob").unwrap_or(0) }
    fn __p___mb_cur_max() -> usize { static P: OnceLock<usize> = OnceLock::new(); *P.get_or_init(|| data("__mb_cur_max").unwrap_or(0)) }
    fn __p___winitenv() -> usize { crt::other("__winitenv").unwrap_or(0) }
    fn _XcptFilter(code: u32, p: usize) -> i32 { 0 }

    // FILE: the next letter, and how many are left. Old programs take letters there themselves and ask when it says none are left: with ours that's each time.
    fn _filbuf(f: *mut u32) -> i32 { *f.add(1) = 0; let s = crt::sig("fgetc").map_or(0, |s| s.at); let g: extern "win64" fn(usize) -> i32 = std::mem::transmute(s); g(f as usize) }
    fn _flsbuf(c: i32, f: *mut u32) -> i32 { *f.add(1) = 0; let s = crt::sig("fputc").map_or(0, |s| s.at); let g: extern "win64" fn(i32, usize) -> i32 = std::mem::transmute(s); g(c, f as usize) }

    // struct lconv: ten texts, eight small numbers, and eight wide texts.
    fn localeconv() -> usize {
        static P: OnceLock<usize> = OnceLock::new();
        *P.get_or_init(|| unsafe {
            let l = &*libc::localeconv();
            let t = |p: *const libc::c_char| low_text(p as usize);
            let mut v = vec![t(l.decimal_point), t(l.thousands_sep), t(l.grouping), t(l.int_curr_symbol), t(l.currency_symbol), t(l.mon_decimal_point), t(l.mon_thousands_sep), t(l.mon_grouping), t(l.positive_sign), t(l.negative_sign), 0x7f7f_7f7f, 0x7f7f_7f7f];
            let wide = |s: &str| keep_w(s) as usize as u32;
            v.extend([wide("."), wide(""), wide(""), wide(""), wide(""), wide(""), wide(""), wide("")]);
            Box::leak(v.into_boxed_slice()).as_ptr() as usize
        })
    }
}
