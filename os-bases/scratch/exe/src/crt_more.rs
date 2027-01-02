//! More of the C library: what real programs ask for beyond the usual.

use std::sync::{atomic::AtomicU64, OnceLock};

use crate::{crt::{self, errno_at, kept, set_errno, Args, Text}, fmt, k32, path, sync, win::*};

/// How numbers and money are written (struct lconv): the C way. The newer library has wide ones behind the others.
pub fn numbers() -> usize {
    static P: OnceLock<usize> = OnceLock::new();
    *P.get_or_init(|| {
        let (dot, none, wdot, wnone) = (keep_a(".") as usize, keep_a("") as usize, keep_w(".") as usize, keep_w("") as usize);
        let mut v = vec![dot, none, none, none, none, none, none, none, none, none, 0x7f7f_7f7f_7f7f_7f7f];
        v.extend([wdot, wnone, wnone, wnone, wnone, wnone, wnone, wnone]);
        Box::leak(v.into_boxed_slice()).as_ptr() as usize
    })
}
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
/// ":Sun:Sunday:Mon:Monday…", as the C++ library wants them, in memory that it gives back itself.
fn names(all: &[&str]) -> String { all.iter().map(|n| format!(":{}:{n}", &n[..3])).collect() }
unsafe fn given_w(t: &str) -> *mut u16 { let v = w(t); let p = libc::malloc(v.len() * 2 + 2) as *mut u16; put(&v, p, v.len() + 1); p }
unsafe fn given_a(t: &str) -> *mut u8 { let p = libc::malloc(t.len() + 1) as *mut u8; put(t.as_bytes(), p, t.len() + 1); p }
/// __lc_time_data: the names of days and months, each as its own text, then the ways to write a date (and all of it wide, behind that).
fn times() -> usize {
    static P: OnceLock<usize> = OnceLock::new();
    *P.get_or_init(|| {
        let t: Vec<String> = DAYS.iter().map(|d| d[..3].into()).chain(DAYS.iter().map(|d| d.to_string())).chain(MONTHS.iter().map(|d| d[..3].into())).chain(MONTHS.iter().map(|d| d.to_string())).chain(["AM", "PM", "MM/dd/yy", "dddd, MMMM dd, yyyy", "HH:mm:ss"].map(String::from)).collect();
        let mut v: Vec<usize> = t.iter().map(|t| keep_a(t) as usize).collect();
        v.extend([0x409, 1]);
        v.extend(t.iter().map(|t| keep_w(t) as usize));
        v.push(keep_w("en-US") as usize);
        Box::leak(v.into_boxed_slice()).as_ptr() as usize
    })
}
/// Linux's own way of writing a date, apart from what Windows writes with '#'.
unsafe fn date(to: *mut u8, n: usize, f: &str, tm: *const u8) -> usize { let m = crt::from_tm(tm); let c = std::ffi::CString::new(f.replace("%#", "%-")).unwrap_or_default(); let r = libc::strftime(to as _, n, c.as_ptr(), &m); if r == 0 && n > 0 { *to = 0; } r }
unsafe fn date_w(to: *mut u16, n: usize, f: &str, tm: *const u8) -> usize { let mut b = vec![0u8; n * 4 + 4]; let k = date(b.as_mut_ptr(), b.len(), f, tm); let v = w(&String::from_utf8_lossy(&b[..k])); if v.len() >= n { if n > 0 { *to = 0; } return 0 } put(&v, to, n) as usize }
/// One letter of a text in UTF-8: how long it is, and which.
unsafe fn whole(p: *const u8, n: usize) -> Result<(usize, char), bool> { let b = std::slice::from_raw_parts(p, n.min(4)); for k in 1..=b.len() { match std::str::from_utf8(&b[..k]) { Ok(t) => return Ok((k, t.chars().next().unwrap_or('\0'))), Err(e) if e.error_len().is_some() => return Err(true), Err(_) => {} } } Err(false) }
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
unsafe fn wrong() -> usize { *errno_at() = 42; usize::MAX }

/// Who has said that a file is its own for a while (one for all of them).
static FILES: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
fn files() -> *mut sync::Section { FILES.as_ptr() as _ }

fn digits(mut v: u64, b: u32, minus: bool) -> String { let mut s = Vec::new(); loop { s.push(char::from_digit((v % b as u64) as u32, b).unwrap_or('0')); v /= b as u64; if v == 0 { break } } if minus { s.push('-'); } s.iter().rev().collect() }
unsafe fn number(v: i64, unsigned: bool, to: *mut u8, room: usize, b: i32) -> i32 { let b = b.clamp(2, 36) as u32; let t = if !unsigned && v < 0 && b == 10 { digits(v.unsigned_abs(), b, true) } else { digits(v as u64, b, false) }; if t.len() >= room { if room > 0 { *to = 0; } return 34 } put(t.as_bytes(), to, room); 0 }
unsafe fn number_w(v: i64, unsigned: bool, to: *mut u16, room: usize, b: i32) -> i32 { let mut t = [0u8; 72]; let r = number(v, unsigned, t.as_mut_ptr(), 72, b); if r != 0 { return r } let v: Vec<u16> = t.iter().take_while(|c| **c != 0).map(|c| *c as u16).collect(); if v.len() >= room { return 34 } put(&v, to, room); 0 }
fn zone() -> [usize; 4] {
    // how far from Greenwich, whether there's summer time, and its two names
    static P: OnceLock<[usize; 4]> = OnceLock::new();
    *P.get_or_init(|| { let mut z = [0u8; 172]; unsafe { crate::system::zone(None, z.as_mut_ptr()); } let n = |o: usize| i32::from_le_bytes(z[o..o + 4].try_into().unwrap()); let t = |o: usize| unsafe { keep_a(&wide(z.as_ptr().add(o) as _)) as usize }; let keep = |v: i32| Box::leak(Box::new([v, 0])).as_ptr() as usize; [keep(n(0) * 60), keep((n(168) != 0) as i32), if crate::old::on() { Box::leak(Box::new([t(4) as u32, t(88) as u32])).as_ptr() as usize } else { Box::leak(Box::new([t(4), t(88)])).as_ptr() as usize }, keep(n(168) * 60)] })
}
mod m { extern "C" { pub fn j0(x: f64) -> f64; pub fn j1(x: f64) -> f64; pub fn jn(n: i32, x: f64) -> f64; pub fn y0(x: f64) -> f64; pub fn y1(x: f64) -> f64; pub fn yn(n: i32, x: f64) -> f64; pub fn acosh(x: f64) -> f64; pub fn asinh(x: f64) -> f64; pub fn atanh(x: f64) -> f64; pub fn erf(x: f64) -> f64; pub fn erfc(x: f64) -> f64; pub fn exp2(x: f64) -> f64; pub fn fdim(x: f64, y: f64) -> f64; pub fn fma(x: f64, y: f64, z: f64) -> f64; pub fn logb(x: f64) -> f64; pub fn nearbyint(x: f64) -> f64; pub fn nextafter(x: f64, y: f64) -> f64; pub fn remainder(x: f64, y: f64) -> f64; pub fn tgamma(x: f64) -> f64; pub fn lgamma(x: f64) -> f64; pub fn log2f(x: f32) -> f32; pub fn log10f(x: f32) -> f32; pub fn hypotf(x: f32, y: f32) -> f32; pub fn asinf(x: f32) -> f32; pub fn acosf(x: f32) -> f32; pub fn atanf(x: f32) -> f32; pub fn truncf(x: f32) -> f32; pub fn ilogb(x: f64) -> i32; } }

pub fn find(n: &str) -> Option<usize> {
    match n {
        "_timezone" => Some(zone()[0]),
        "_daylight" => Some(zone()[1]),
        "_tzname" => Some(zone()[2]),
        _ => rest::find(n),
    }
}
pub fn sig(n: &str) -> Option<Sig> { rest::sig(n) }
mod rest {
    use super::*;
    win! {
        fn __timezone() -> usize { zone()[0] }
        fn __daylight() -> usize { zone()[1] }
        fn __tzname() -> usize { zone()[2] }
        fn __dstbias() -> usize { zone()[3] }
        fn _get_timezone(p: *mut i32) -> i32 { *p = *(zone()[0] as *const i32); 0 }
        fn _get_daylight(p: *mut i32) -> i32 { *p = *(zone()[1] as *const i32); 0 }
        fn _mkgmtime64(p: *const u8) -> i64 { let mut m = crt::from_tm(p); libc::timegm(&mut m) }
        fn _Getdays() -> *mut u8 { given_a(&names(&DAYS)) }
        fn _Getmonths() -> *mut u8 { given_a(&names(&MONTHS)) }
        fn _W_Getdays() -> *mut u16 { given_w(&names(&DAYS)) }
        fn _W_Getmonths() -> *mut u16 { given_w(&names(&MONTHS)) }
        fn _Gettnames() -> *mut u8 { let n = 45 * 8 + 300 * 8; let p = libc::calloc(1, n) as *mut u8; std::ptr::copy_nonoverlapping(times() as *const u8, p, (43 + 2 + 43 + 1) * 8); p }
        fn _W_Gettnames() -> *mut u8 { _Gettnames() }
        fn _Strftime(to: *mut u8, n: usize, f: *const u8, tm: *const u8, names: usize) -> usize { date(to, n, &narrow(f), tm) }
        fn _Wcsftime(to: *mut u16, n: usize, f: *const u16, tm: *const u8, names: usize) -> usize { date_w(to, n, &wide(f), tm) }
        fn wcsftime(to: *mut u16, n: usize, f: *const u16, tm: *const u8) -> usize { date_w(to, n, &wide(f), tm) }
        fn ___lc_collate_cp_func() -> u32 { 65001 }
        fn ___lc_locale_name_func() -> usize { static P: OnceLock<usize> = OnceLock::new(); *P.get_or_init(|| Box::leak(vec![0usize; 8].into_boxed_slice()).as_ptr() as usize) }
        fn _lock_locales() {}
        fn _unlock_locales() {}
        fn _get_current_locale() -> usize { 1 }
        fn _create_locale(k: i32, n: *const u8) -> usize { if matches!(narrow(n).as_str(), "C" | "" | "POSIX") { 1 } else { 0 } }
        fn _free_locale(l: usize) {}

        fn _fpclass(x: f64) -> i32 { let n = x.is_sign_negative(); match x.classify() { std::num::FpCategory::Nan => 2, std::num::FpCategory::Infinite => if n { 4 } else { 0x200 }, std::num::FpCategory::Zero => if n { 0x20 } else { 0x40 }, std::num::FpCategory::Subnormal => if n { 0x10 } else { 0x80 }, _ => if n { 8 } else { 0x100 } } }
        fn _fdclass(x: f32) -> i32 { match x.classify() { std::num::FpCategory::Nan => 2, std::num::FpCategory::Infinite => 1, std::num::FpCategory::Zero => 0, std::num::FpCategory::Subnormal => -2, _ => -1 } }
        fn _dsign(x: f64) -> i32 { if x.is_sign_negative() { 0x8000 } else { 0 } }
        fn _fdsign(x: f32) -> i32 { if x.is_sign_negative() { 0x8000 } else { 0 } }
        fn _dtest(x: *const f64) -> i32 { crt::_dclass(*x) }
        fn _hypotf(x: f32, y: f32) -> f32 { m::hypotf(x, y) }
        fn log2f(x: f32) -> f32 { m::log2f(x) }
        fn log10f(x: f32) -> f32 { m::log10f(x) }
        fn asinf(x: f32) -> f32 { m::asinf(x) }
        fn acosf(x: f32) -> f32 { m::acosf(x) }
        fn atanf(x: f32) -> f32 { m::atanf(x) }
        fn truncf(x: f32) -> f32 { m::truncf(x) }
        fn ldexpf(x: f32, n: i32) -> f32 { (x as f64 * 2f64.powi(n)) as f32 }
        fn scalbn(x: f64, n: i32) -> f64 { libc_scale(x, n) }
        fn scalbln(x: f64, n: i32) -> f64 { libc_scale(x, n) }
        fn _scalb(x: f64, n: i32) -> f64 { libc_scale(x, n) }
        fn ilogb(x: f64) -> i32 { m::ilogb(x) }
        fn logb(x: f64) -> f64 { m::logb(x) }
        fn _logb(x: f64) -> f64 { m::logb(x) }
        fn _nextafter(x: f64, y: f64) -> f64 { m::nextafter(x, y) }
        fn nextafter(x: f64, y: f64) -> f64 { m::nextafter(x, y) }
        fn nearbyint(x: f64) -> f64 { m::nearbyint(x) }
        fn remainder(x: f64, y: f64) -> f64 { m::remainder(x, y) }
        fn fdim(x: f64, y: f64) -> f64 { m::fdim(x, y) }
        fn fma(x: f64, y: f64, z: f64) -> f64 { m::fma(x, y, z) }
        fn exp2(x: f64) -> f64 { m::exp2(x) }
        fn erf(x: f64) -> f64 { m::erf(x) }
        fn erfc(x: f64) -> f64 { m::erfc(x) }
        fn tgamma(x: f64) -> f64 { m::tgamma(x) }
        fn lgamma(x: f64) -> f64 { m::lgamma(x) }
        fn acosh(x: f64) -> f64 { m::acosh(x) }
        fn asinh(x: f64) -> f64 { m::asinh(x) }
        fn atanh(x: f64) -> f64 { m::atanh(x) }
        fn _j0(x: f64) -> f64 { m::j0(x) }
        fn _j1(x: f64) -> f64 { m::j1(x) }
        fn _jn(n: i32, x: f64) -> f64 { m::jn(n, x) }
        fn _y0(x: f64) -> f64 { m::y0(x) }
        fn _y1(x: f64) -> f64 { m::y1(x) }
        fn _yn(n: i32, x: f64) -> f64 { m::yn(n, x) }
        fn llabs(x: i64) -> i64 { x.wrapping_abs() }
        fn _abs64(x: i64) -> i64 { x.wrapping_abs() }
        fn lrint(x: f64) -> i32 { m::nearbyint(x) as i32 }
        fn llrint(x: f64) -> i64 { m::nearbyint(x) as i64 }
        fn _byteswap_ulong(x: u32) -> u32 { x.swap_bytes() }
        fn _byteswap_ushort(x: u16) -> u16 { x.swap_bytes() }
        fn _byteswap_uint64(x: u64) -> u64 { x.swap_bytes() }
        fn _rotl(x: u32, n: i32) -> u32 { x.rotate_left(n as u32 & 31) }
        fn _rotr(x: u32, n: i32) -> u32 { x.rotate_right(n as u32 & 31) }

        fn _ultoa(v: u32, to: *mut u8, b: i32) -> *mut u8 { number(v as i64, true, to, 40, b); to }
        fn _ltoa(v: i32, to: *mut u8, b: i32) -> *mut u8 { number(if b == 10 { v as i64 } else { v as u32 as i64 }, b != 10, to, 40, b); to }
        fn _i64toa(v: i64, to: *mut u8, b: i32) -> *mut u8 { number(v, b != 10, to, 72, b); to }
        fn _ui64toa(v: i64, to: *mut u8, b: i32) -> *mut u8 { number(v, true, to, 72, b); to }
        fn _itoa_s(v: i32, to: *mut u8, n: usize, b: i32) -> i32 { number(if b == 10 { v as i64 } else { v as u32 as i64 }, b != 10, to, n, b) }
        fn _ltoa_s(v: i32, to: *mut u8, n: usize, b: i32) -> i32 { _itoa_s(v, to, n, b) }
        fn _ultoa_s(v: u32, to: *mut u8, n: usize, b: i32) -> i32 { number(v as i64, true, to, n, b) }
        fn _i64toa_s(v: i64, to: *mut u8, n: usize, b: i32) -> i32 { number(v, b != 10, to, n, b) }
        fn _ui64toa_s(v: i64, to: *mut u8, n: usize, b: i32) -> i32 { number(v, true, to, n, b) }
        fn _itow(v: i32, to: *mut u16, b: i32) -> *mut u16 { number_w(if b == 10 { v as i64 } else { v as u32 as i64 }, b != 10, to, 40, b); to }
        fn _itow_s(v: i32, to: *mut u16, n: usize, b: i32) -> i32 { number_w(if b == 10 { v as i64 } else { v as u32 as i64 }, b != 10, to, n, b) }
        fn _ultow(v: u32, to: *mut u16, b: i32) -> *mut u16 { number_w(v as i64, true, to, 40, b); to }
        fn _i64tow(v: i64, to: *mut u16, b: i32) -> *mut u16 { number_w(v, b != 10, to, 72, b); to }
        fn _ui64tow(v: i64, to: *mut u16, b: i32) -> *mut u16 { number_w(v, true, to, 72, b); to }
        fn strtof(a: usize, e: usize) -> f32 { libc::strtof(a as _, e as _) }
        fn wcstod(a: *const u16, e: *mut *const u16) -> f64 { let t = std::ffi::CString::new(wide(a).replace('\0', "")).unwrap_or_default(); let mut q = std::ptr::null_mut(); let v = libc::strtod(t.as_ptr(), &mut q); if !e.is_null() { *e = a.add(q as usize - t.as_ptr() as usize); } v }
        fn _wtof(a: *const u16) -> f64 { wcstod(a, std::ptr::null_mut()) }
        fn _wtoi64(a: *const u16) -> i64 { crt::wide_number(a, std::ptr::null_mut(), 10, true) as i64 }
        fn wcstoll(a: *const u16, e: *mut *const u16, b: i32) -> i64 { crt::wide_number(a, e, b, true) as i64 }
        fn wcstoull(a: *const u16, e: *mut *const u16, b: i32) -> u64 { crt::wide_number(a, e, b, false) as u64 }
        fn _wcstoi64(a: *const u16, e: *mut *const u16, b: i32) -> i64 { crt::wide_number(a, e, b, true) as i64 }
        fn _wcstoui64(a: *const u16, e: *mut *const u16, b: i32) -> u64 { crt::wide_number(a, e, b, false) as u64 }

        fn mbrtowc(to: *mut u16, t: *const u8, n: usize, kept: *mut [u8; 8]) -> usize { letter(to, t, n, kept) }
        fn mbtowc(to: *mut u16, from: *const u8, n: usize) -> i32 { if from.is_null() { return 0 } let mut k = [0; 8]; match letter(to, from, n, &mut k) { v if v > n => -1, v => v as i32 } }
        fn mbrlen(from: *const u8, n: usize, state: *mut [u8; 8]) -> usize { mbrtowc(std::ptr::null_mut(), from, n, state) }
        fn mblen(from: *const u8, n: usize) -> i32 { mbtowc(std::ptr::null_mut(), from, n) }
        fn wcrtomb(to: *mut u8, c: u16, state: *mut [u8; 8]) -> usize { if to.is_null() { return 1 } match char::from_u32(c as u32) { Some(c) => { let mut b = [0; 4]; let t = c.encode_utf8(&mut b); std::ptr::copy_nonoverlapping(t.as_ptr(), to, t.len()); t.len() } None => { *errno_at() = 42; usize::MAX } } }
        fn wctomb(to: *mut u8, c: u16) -> i32 { if to.is_null() { 0 } else { wcrtomb(to, c, std::ptr::null_mut()) as i32 } }
        fn wctomb_s(n: *mut i32, to: *mut u8, room: usize, c: u16) -> i32 { let mut b = [0u8; 8]; let k = wcrtomb(b.as_mut_ptr(), c, std::ptr::null_mut()); if k == usize::MAX { return 42 } if k > room { return 34 } std::ptr::copy_nonoverlapping(b.as_ptr(), to, k); if !n.is_null() { *n = k as i32; } 0 }
        fn mbstowcs_s(n: *mut usize, to: *mut u16, room: usize, from: *const u8, most: usize) -> i32 { let v = w(&narrow(from)); let v = &v[..v.len().min(most)]; if !n.is_null() { *n = v.len() + 1; } if to.is_null() { return 0 } if v.len() >= room { *to = 0; return 34 } put(v, to, room); 0 }
        fn wcstombs_s(n: *mut usize, to: *mut u8, room: usize, from: *const u16, most: usize) -> i32 { let v = wide(from).into_bytes(); let v = &v[..v.len().min(most)]; if !n.is_null() { *n = v.len() + 1; } if to.is_null() { return 0 } if v.len() >= room { *to = 0; return 34 } put(v, to, room); 0 }
        fn btowc(c: i32) -> u16 { if (0..128).contains(&c) { c as u16 } else { 0xffff } }
        fn wctob(c: u16) -> i32 { if c < 128 { c as i32 } else { -1 } }
        fn _ismbblead(c: u32) -> i32 { 0 }
        fn _ismbstrlead(a: usize, b: usize) -> i32 { 0 }
        fn _mbschr(a: usize, c: u32) -> usize { libc::strchr(a as _, c as i32) as usize }
        fn _mbsrchr(a: usize, c: u32) -> usize { libc::strrchr(a as _, c as i32) as usize }
        fn _mbsicmp(a: *const u8, b: *const u8) -> i32 { crt::_stricmp(a, b) }
        fn _mbslen(a: *const u8) -> usize { narrow(a).chars().count() }
        fn isblank(c: i32) -> i32 { (c == 32 || c == 9) as i32 }
        fn iswupper(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_uppercase) as i32 }
        fn iswlower(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_lowercase) as i32 }
        fn iswpunct(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_ascii_punctuation() || (!c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())) as i32 }
        fn iswxdigit(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_ascii_hexdigit()) as i32 }
        fn iswcntrl(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(char::is_control) as i32 }
        fn iswctype(c: u16, k: u16) -> i32 { let mut t = 0; k32::GetStringTypeW(1, &c, 1, &mut t); (t & k) as i32 }
        fn wcsspn(a: *const u16, b: *const u16) -> usize { let (a, b) = (crt::a16(a as u64), crt::a16(b as u64)); a.iter().take_while(|c| b.contains(c)).count() }
        fn wcscspn(a: *const u16, b: *const u16) -> usize { let (a, b) = (crt::a16(a as u64), crt::a16(b as u64)); a.iter().take_while(|c| !b.contains(c)).count() }
        fn wcspbrk(a: *const u16, b: *const u16) -> *const u16 { let n = wcscspn(a, b); if *a.add(n) == 0 { std::ptr::null() } else { a.add(n) } }
        fn wcstok_s(a: *mut u16, b: *const u16, at: *mut *mut u16) -> *mut u16 { let p = if a.is_null() { *at } else { a }; if p.is_null() { return p } let p = p.add(wcsspn(p, b)); if *p == 0 { *at = std::ptr::null_mut(); return std::ptr::null_mut() } let e = p.add(wcscspn(p, b)); *at = if *e == 0 { std::ptr::null_mut() } else { *e = 0; e.add(1) }; p }
        fn wcsncat(a: *mut u16, b: *const u16, n: usize) -> *mut u16 { let v = crt::a16(b as u64); let k = v.len().min(n); let e = a.add(crt::a16(a as u64).len()); std::ptr::copy_nonoverlapping(v.as_ptr(), e, k); *e.add(k) = 0; a }
        fn wcsncpy_s(a: *mut u16, room: usize, b: *const u16, n: usize) -> i32 { let v = crt::a16(b as u64); let k = v.len().min(n); if k >= room { if n == usize::MAX { put(&v[..room - 1], a, room); return 80 } *a = 0; return 34 } put(&v[..k], a, room); 0 }
        fn strncpy_s(a: *mut u8, room: usize, b: *const u8, n: usize) -> i32 { let v = std::ffi::CStr::from_ptr(b as _).to_bytes(); let k = v.len().min(n); if k >= room { if n == usize::MAX { put(&v[..room - 1], a, room); return 80 } *a = 0; return 34 } put(&v[..k], a, room); 0 }
        fn wcscoll(a: *const u16, b: *const u16) -> i32 { crt::wcscmp(a, b) }
        fn _wcsicoll(a: *const u16, b: *const u16) -> i32 { crt::_wcsicmp(a, b) }
        fn _stricoll(a: *const u8, b: *const u8) -> i32 { crt::_stricmp(a, b) }
        fn strxfrm(to: *mut u8, from: *const u8, n: usize) -> usize { let b = std::ffi::CStr::from_ptr(from as _).to_bytes(); if n > b.len() { put(b, to, n); } b.len() }
        fn wcsxfrm(to: *mut u16, from: *const u16, n: usize) -> usize { let b = crt::a16(from as u64); if n > b.len() { put(&b, to, n); } b.len() }
        fn _wcslwr(a: *mut u16) -> *mut u16 { let mut p = a; while *p != 0 { *p = crt::towlower(*p); p = p.add(1); } a }
        fn _wcsupr(a: *mut u16) -> *mut u16 { let mut p = a; while *p != 0 { *p = crt::towupper(*p); p = p.add(1); } a }
        fn _wcslwr_s(a: *mut u16, n: usize) -> i32 { _wcslwr(a); 0 }
        fn _strrev(a: *mut u8) -> *mut u8 { std::slice::from_raw_parts_mut(a, libc::strlen(a as _)).reverse(); a }
        fn wmemcpy(a: *mut u16, b: *const u16, n: usize) -> *mut u16 { std::ptr::copy(b, a, n); a }
        fn wmemset(a: *mut u16, c: u16, n: usize) -> *mut u16 { for i in 0..n { *a.add(i) = c; } a }
        fn strerror_s(to: *mut u8, n: usize, e: i32) -> i32 { let t = narrow(libc::strerror(e) as _); put(&t.as_bytes()[..t.len().min(n.saturating_sub(1))], to, n); 0 }

        fn _fullpath(to: *mut u8, n: *const u8, room: usize) -> *mut u8 { let t = path::whole(&if n.is_null() || *n == 0 { ".".into() } else { narrow(n) }); if to.is_null() { return given_a(&t) } if t.len() >= room { set_errno(34); return std::ptr::null_mut() } put(t.as_bytes(), to, room); to }
        fn _wfullpath(to: *mut u16, n: *const u16, room: usize) -> *mut u16 { let t = path::whole(&if n.is_null() || *n == 0 { ".".into() } else { wide(n) }); if to.is_null() { return given_w(&t) } let v = w(&t); if v.len() >= room { set_errno(34); return std::ptr::null_mut() } put(&v, to, room); to }
        fn _mktemp(t: *mut u8) -> *mut u8 { let s = narrow(t); let Some(b) = s.strip_suffix("XXXXXX") else { set_errno(libc::EINVAL); return std::ptr::null_mut() }; for l in b'a'..=b'z' { let n = format!("{b}{}{:05}", l as char, std::process::id() % 100_000); if !path::real(&n).exists() { put(n.as_bytes(), t, n.len() + 1); return t } } set_errno(libc::EEXIST); std::ptr::null_mut() }
        fn _mktemp_s(t: *mut u8, n: usize) -> i32 { if _mktemp(t).is_null() { *errno_at() } else { 0 } }
        fn _wgetcwd(p: *mut u16, n: i32) -> *mut u16 { let v = path::here(); if p.is_null() { return given_w(&v) } let v = w(&v); if v.len() >= n as usize { set_errno(34); return std::ptr::null_mut() } put(&v, p, n as usize); p }
        fn _wchdir(n: *const u16) -> i32 { kept(std::env::set_current_dir(path::real(&wide(n)))) }
        fn _wrmdir(n: *const u16) -> i32 { kept(std::fs::remove_dir(path::real(&wide(n)))) }
        fn _wunlink(n: *const u16) -> i32 { kept(std::fs::remove_file(path::real(&wide(n)))) }
        fn _wrename(a: *const u16, b: *const u16) -> i32 { let (a, b) = (path::real(&wide(a)), path::real(&wide(b))); if b.exists() { set_errno(libc::EEXIST); return -1 } kept(std::fs::rename(a, b)) }
        fn _getdrive() -> i32 { (path::here().as_bytes()[0] - b'A') as i32 + 1 }
        fn _wfsopen(n: *const u16, m: *const u16, share: i32) -> usize { crt::_wfopen(n, m) }
        fn _fsopen(n: *const u8, m: *const u8, share: i32) -> usize { crt::fopen(n, m) }
        fn freopen(n: *const u8, m: *const u8, f: usize) -> usize { crt::again(f, &narrow(n), &narrow(m)) }
        fn freopen_s(to: *mut usize, n: *const u8, m: *const u8, f: usize) -> i32 { *to = crt::again(f, &narrow(n), &narrow(m)); if *to == 0 { *errno_at() } else { 0 } }
        fn _wfreopen(n: *const u16, m: *const u16, f: usize) -> usize { crt::again(f, &wide(n), &wide(m)) }
        fn _lock_file(f: usize) { sync::EnterCriticalSection(files()) }
        fn _unlock_file(f: usize) { sync::LeaveCriticalSection(files()) }
        fn fgetwc(f: usize) -> u16 {
            let mut b = Vec::new();
            loop { let c = crt::fgetc(f); if c < 0 { return 0xffff } b.push(c as u8); match whole(b.as_ptr(), b.len()) { Ok((_, c)) => { let mut t = [0; 2]; return c.encode_utf16(&mut t)[0] } Err(true) => return b[0] as u16, Err(false) => {} } }
        }
        fn getwc(f: usize) -> u16 { fgetwc(f) }
        fn getwchar() -> u16 { fgetwc(crt::__acrt_iob_func(0)) }
        fn ungetwc(c: u16, f: usize) -> u16 { if c == 0xffff { return c } for b in String::from_utf16_lossy(&[c]).into_bytes().into_iter().rev() { crt::ungetc(b as i32, f); } c }
        fn fgetws(to: *mut u16, n: i32, f: usize) -> *mut u16 { let mut k = 0; while k + 1 < n as usize { let c = fgetwc(f); if c == 0xffff { break } *to.add(k) = c; k += 1; if c == 10 { break } } if k == 0 { return std::ptr::null_mut() } *to.add(k) = 0; to }
        fn putwc(c: u16, f: usize) -> i32 { crt::fputwc(c, f) }
        fn _fputc_nolock(c: i32, f: usize) -> i32 { crt::fputc(c, f) }
        fn _fgetc_nolock(f: usize) -> i32 { crt::fgetc(f) }
        fn _fwrite_nolock(p: *const u8, a: usize, b: usize, f: usize) -> usize { crt::fwrite(p, a, b, f) }
        fn _fread_nolock(p: *mut u8, a: usize, b: usize, f: usize) -> usize { crt::fread(p, a, b, f) }
        fn _fflush_nolock(f: usize) -> i32 { crt::fflush(f) }
        fn _fclose_nolock(f: usize) -> i32 { crt::fclose(f) }
        fn _flushall() -> i32 { crt::flush_all(); 3 }
        fn _vscwprintf(f: Text, a: Args) -> i32 { String::from_utf8_lossy(&fmt::format(&crt::a16(f), a, true)).encode_utf16().count() as i32 }
        fn vsprintf_s(to: Text, n: usize, f: Text, a: Args) -> i32 { crt::into8(to, n, &fmt::format(&crt::a8(f), a, false), false) }
        fn vswprintf_s(to: Text, n: usize, f: Text, a: Args) -> i32 { crt::into16(to, n, &fmt::format(&crt::a16(f), a, true), false) }
        fn vwprintf(f: Text, a: Args) -> i32 { crt::vfwprintf(crt::__acrt_iob_func(1), f, a) }

        fn terminate() { crt::abort() }
        fn _invalid_parameter_noinfo() {}
        fn _invalid_parameter_noinfo_noreturn() { crt::abort() }
        fn _invalid_parameter(a: usize, b: usize, c: usize, d: u32, e: usize) {}
        fn _seh_filter_exe(code: u32, p: *const [usize; 2]) -> i32 { k32::UnhandledExceptionFilter(p as usize); 0 }
        fn _seh_filter_dll(code: u32, p: *const [usize; 2]) -> i32 { 0 }
        fn _XcptFilter(code: u32, p: usize) -> i32 { 0 }
        fn __dllonexit(f: Back, a: usize, b: usize) -> usize { crt::_onexit(f) }
        fn _crt_at_quick_exit(f: Back) -> i32 { -1 }
        fn _set_abort_behavior(a: u32, b: u32) -> u32 { 3 }
        fn _set_error_mode(m: i32) -> i32 { 0 }
        fn _set_thread_local_invalid_parameter_handler(f: usize) -> usize { 0 }
        fn _get_invalid_parameter_handler() -> usize { 0 }
        fn _query_new_handler() -> usize { 0 }
        fn _set_new_handler(f: usize) -> usize { 0 }
        fn _query_new_mode() -> i32 { 0 }
        fn _is_c_termination_complete() -> i32 { 0 }
        fn _query_app_type() -> i32 { 1 }
        fn _get_wide_winmain_command_line() -> usize { k32::GetCommandLineW() as usize }
        fn _get_pgmptr(p: *mut *const u8) -> i32 { *p = first(crt::lists().argv) as _; 0 }
        fn _get_wpgmptr(p: *mut *const u16) -> i32 { *p = first(crt::lists().wargv) as _; 0 }
        fn _wdupenv_s(to: *mut *mut u16, n: *mut usize, k: *const u16) -> i32 { let v = k32::env_get(&wide(k)); *to = v.as_ref().map_or(std::ptr::null_mut(), |v| given_w(v)); if !n.is_null() { *n = v.map_or(0, |v| w(&v).len() + 1); } 0 }
        fn _dupenv_s(to: *mut *mut u8, n: *mut usize, k: *const u8) -> i32 { let v = k32::env_get(&narrow(k)); *to = v.as_ref().map_or(std::ptr::null_mut(), |v| given_a(v)); if !n.is_null() { *n = v.map_or(0, |v| v.len() + 1); } 0 }
        fn getenv_s(n: *mut usize, to: *mut u8, room: usize, k: *const u8) -> i32 { let v = k32::env_get(&narrow(k)); *n = v.as_ref().map_or(0, |v| v.len() + 1); let Some(v) = v else { if room > 0 { *to = 0; } return 0 }; if room == 0 { return 0 } if v.len() >= room { *to = 0; return 34 } put(v.as_bytes(), to, room); 0 }
        fn _wputenv_s(k: *const u16, v: *const u16) -> i32 { let v = wide(v); crt::put_env(&wide(k), (!v.is_empty()).then_some(v)); 0 }
        fn _wputenv(t: *const u16) -> i32 { let t = wide(t); match t.split_once('=') { Some((k, v)) => { crt::put_env(k, (!v.is_empty()).then(|| v.to_string())); 0 } None => -1 } }
        fn _sleep(ms: u32) { k32::Sleep(ms) }
        fn _control87(a: u32, b: u32) -> u32 { 0x9001f }
        fn _statusfp() -> u32 { 0 }
        fn fegetround() -> i32 { 0 }
        fn fesetround(m: i32) -> i32 { (m != 0) as i32 }
        fn _ftime64(p: *mut i64) { _ftime64_s(p); }
        fn _ftime64_s(p: *mut i64) -> i32 { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default(); *p = d.as_secs() as i64; let q = p.add(1) as *mut i16; *q = d.subsec_millis() as i16; *q.add(1) = (*(zone()[0] as *const i32) / 60) as i16; *q.add(2) = 0; 0 }
        fn _timespec64_get(p: *mut i64, k: i32) -> i32 { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default(); *p = d.as_secs() as i64; *(p.add(1) as *mut i32) = d.subsec_nanos() as i32; k }
        fn _utime64(n: *const u8, t: *const [i64; 2]) -> i32 { when(&path::real(&narrow(n)), t) }
        fn _wutime64(n: *const u16, t: *const [i64; 2]) -> i32 { when(&path::real(&wide(n)), t) }
        fn bsearch_s(k: usize, p: usize, n: usize, size: usize, f: extern "win64" fn(usize, usize, usize) -> i32, with: usize) -> usize { let (mut a, mut b) = (0, n); while a < b { let m = (a + b) / 2; let q = p + m * size; match f(with, k, q) { 0 => return q, c if c < 0 => b = m, _ => a = m + 1 } } 0 }
        fn qsort_s(p: *mut u8, n: usize, size: usize, f: extern "win64" fn(usize, usize, usize) -> i32, with: usize) { if size > 0 { crt::heap_sort(p, n, size, |a, b| f(with, a as usize, b as usize) < 0) } }
    }
}
unsafe fn first(list: usize) -> usize { if crate::old::on() { *(list as *const u32) as usize } else { *(list as *const usize) } }
unsafe fn libc_scale(x: f64, n: i32) -> f64 { if n.abs() > 1000 { x * 2f64.powi(n / 2) * 2f64.powi(n - n / 2) } else { x * 2f64.powi(n) } }
unsafe fn when(p: &std::path::Path, t: *const [i64; 2]) -> i32 {
    let at = |s: i64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s.max(0) as u64);
    let (a, m) = if t.is_null() { (std::time::SystemTime::now(), std::time::SystemTime::now()) } else { (at((*t)[0]), at((*t)[1])) };
    kept(std::fs::File::open(p).and_then(|f| f.set_times(std::fs::FileTimes::new().set_accessed(a).set_modified(m))))
}

#[cfg(test)]
mod tests {
    use super::{rest::*, *};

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
