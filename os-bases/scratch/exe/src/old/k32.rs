//! kernel32's functions whose structs are different in a 32 bit program, and those only 32 bit Windows has.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*};

use super::{seh, Raw};
use crate::{file, k32, run, sync, win::*};

/// Ones we have for 64 bit with other structs: each has its own version below.
pub const NOT_SAME: &[&str] = &[
    "CreateProcessA", "CreateProcessW", "GetStartupInfoA", "GetStartupInfoW", "VirtualQuery", "GetSystemInfo", "GetNativeSystemInfo", "GlobalMemoryStatusEx", "IsWow64Process", "FormatMessageA", "FormatMessageW",
    "WaitForMultipleObjects", "WaitForMultipleObjectsEx", "InitializeSListHead", "CommandLineToArgvW",
    "InitializeCriticalSection", "InitializeCriticalSectionEx", "InitializeCriticalSectionAndSpinCount", "DeleteCriticalSection", "EnterCriticalSection", "TryEnterCriticalSection", "LeaveCriticalSection", "SleepConditionVariableCS",
];
/// And ones that are only for 64 bit so far.
pub const NOT_YET: &[&str] = &[
    // (errors are another thing in 32 bit: old/seh.rs)
    "AddVectoredExceptionHandler", "RemoveVectoredExceptionHandler",
    // (the C library's own lists of times)
    "_Gettnames", "_W_Gettnames",
];

/// Functions of the parts others make (windows, registry, network) that were looked through: nothing in them is another size in a 32 bit program, or the
/// types say so. Add one here only after checking its structs; one with a struct that differs gets its own version in a file here.
// (numbers, handles, texts, and RECT and POINT, which are the same in both. Windows themselves aren't here yet: WNDCLASS, MSG, CREATESTRUCT and what
// messages carry are another size in a 32 bit program)
pub const LOOKED_THROUGH: &[&str] = &[
    "GetClientRect", "GetForegroundWindow", "GetWindowRect", "IsWindow", "MonitorFromWindow", "OffsetRect", "SetProcessDPIAware", "SetRect", "SetRectEmpty",
    "CopyRect", "InflateRect", "IntersectRect", "UnionRect", "SubtractRect", "PtInRect", "IsRectEmpty", "EqualRect", "GetDesktopWindow",
    "SetForegroundWindow", "GetActiveWindow", "SetActiveWindow", "GetFocus", "SetFocus", "GetCapture", "SetCapture", "ReleaseCapture", "IsWindowVisible",
    "IsWindowEnabled", "IsWindowUnicode", "IsIconic", "IsZoomed", "IsChild", "GetParent", "GetAncestor", "GetWindow", "GetTopWindow",
    "ClientToScreen", "ScreenToClient", "MapWindowPoints", "AdjustWindowRect", "AdjustWindowRectEx", "GetKeyState", "GetAsyncKeyState", "GetKeyboardState", "GetCursorPos",
    "SetCursorPos", "ShowCursor", "GetDC", "GetDCEx", "GetWindowDC", "ReleaseDC", "InvalidateRect", "ValidateRect", "GetSysColor",
    "GetSysColorBrush", "GetDoubleClickTime", "FindWindowA", "FindWindowW", "GetWindowThreadProcessId", "MapVirtualKeyA", "MapVirtualKeyW", "CreateCompatibleDC", "CreateCompatibleBitmap",
    "CreateBitmap", "CreateSolidBrush", "DeleteDC", "DeleteObject", "SelectObject", "GetStockObject", "BitBlt", "StretchBlt", "PatBlt",
    "FillRect", "SetBkColor", "SetTextColor", "SetBkMode", "GetPixel", "SetPixel", "SetStretchBltMode", "GetDeviceCaps", "GetMessageTime",
    "GetMessagePos", "GetQueueStatus", "PostQuitMessage",
];

pub fn raw(n: &str) -> Option<(Raw, u32)> {
    Some(match n {
        // (these swap in the program's own memory, and are asked for very often)
        "InterlockedCompareExchange64" => (|r| unsafe { let a = |n| r.arg(n) as u64; let (new, was) = (a(1) | a(2) << 32, a(3) | a(4) << 32); let v = (*(r.arg(0) as usize as *const AtomicU64)).compare_exchange(was, new, SeqCst, SeqCst).unwrap_or_else(|v| v); r.give(v) }, 20),
        _ => return None,
    })
}

/// The same 16 numbers a list has, each in 8 bytes.
unsafe fn wider(list: *const u32, n: usize) -> [usize; 16] { let mut a = [0; 16]; for (i, x) in a.iter_mut().enumerate().take(n.min(16)) { *x = *list.add(i) as usize; } a }
/// How many of its arguments a message uses: what's after them may not be there.
fn asks(t: &str) -> usize { let b = t.as_bytes(); (1..b.len()).filter(|i| b[i - 1] == b'%' && b[*i].is_ascii_digit()).map(|i| (b[i] - b'0') as usize).max().unwrap_or(0) }
unsafe fn message_args(f: u32, text: &str, args: *const u32) -> [usize; 16] { if args.is_null() || f & 0x200 != 0 { return [0; 16] } let list = if f & 0x2000 != 0 { args } else { *args as usize as *const u32 }; wider(list, if f & 0x400 != 0 { asks(text) } else { 0 }) }

/// STARTUPINFO: 68 bytes here, 104 there. Only what we use of it goes over.
unsafe fn start_info(si: *const u8) -> [u64; 13] {
    let mut s = [0u64; 13];
    let (p, four) = (&raw mut s as *mut u8, |o: usize| *(si.add(o) as *const u32));
    *(p as *mut u32) = 104;
    *(p.add(60) as *mut u32) = four(44);
    *(p.add(64) as *mut u16) = four(48) as u16;
    for i in 0..3 { *(p.add(80 + i * 8) as *mut i64) = four(56 + i * 4) as i32 as i64; }
    s
}
unsafe fn started(r: i32, to: *mut u32, p: &[usize; 3]) -> i32 { if r != 0 { *to = p[0] as u32; *to.add(1) = p[1] as u32; *to.add(2) = p[2] as u32; *to.add(3) = (p[2] >> 32) as u32; } r }

unsafe fn handles(h: *const u32, n: u32) -> Vec<Handle> { (0..n as usize).map(|i| *h.add(i) as i32 as isize as usize).collect() }

/// CRITICAL_SECTION: 24 bytes. The same as sync.rs' for 64 bit, in the places the header shows here.
#[repr(C)]
pub struct Section { debug: u32, lock: AtomicU32, times: u32, owner: AtomicU32, rest: [u32; 2] }
unsafe fn begin(s: *mut Section) { s.write(Section { debug: 0, lock: AtomicU32::new(0), times: 0, owner: AtomicU32::new(0), rest: [0; 2] }) }
unsafe fn enter(s: *mut Section, only_try: bool) -> bool {
    let s = &mut *s;
    let me = sync::me();
    if s.owner.load(Relaxed) == me { s.times += 1; return true }
    // (one that's written down ready made begins with -1, as Windows counts: that's free too)
    if s.lock.compare_exchange(0, 1, Acquire, Relaxed).is_err() && s.lock.compare_exchange(u32::MAX, 1, Acquire, Relaxed).is_err() {
        if only_try { return false }
        for _ in 0..100 { if s.lock.load(Relaxed) == 0 { break } std::hint::spin_loop(); }
        while !matches!(s.lock.swap(2, Acquire), 0 | u32::MAX) { sync::nap(&s.lock, 2, None); }
    }
    s.owner.store(me, Relaxed);
    s.times = 1;
    true
}
unsafe fn exit(s: *mut Section) {
    let s = &mut *s;
    s.times = s.times.wrapping_sub(1);
    if s.times != 0 { return }
    s.owner.store(0, Relaxed);
    if s.lock.swap(0, Release) == 2 { sync::wake(&s.lock, 1); }
}

win! {
    fn CreateProcessW(app: *const u16, line: *const u16, a: usize, b: usize, inherit: i32, flags: u32, env: *const u16, dir: *const u16, si: *const u8, out: *mut u32) -> i32 { let (s, mut p) = (start_info(si), [0usize; 3]); started(k32::CreateProcessW(app, line, a, b, inherit, flags, env, dir, s.as_ptr() as _, p.as_mut_ptr()), out, &p) }
    fn CreateProcessA(app: *const u8, line: *const u8, a: usize, b: usize, inherit: i32, flags: u32, env: *const u8, dir: *const u8, si: *const u8, out: *mut u32) -> i32 { let (s, mut p) = (start_info(si), [0usize; 3]); started(k32::CreateProcessA(app, line, a, b, inherit, flags, env, dir, s.as_ptr() as _, p.as_mut_ptr()), out, &p) }
    fn GetStartupInfoW(p: *mut u32) { std::ptr::write_bytes(p, 0, 17); *p = 68; for (i, h) in file::three().into_iter().enumerate() { *p.add(14 + i) = h as u32; } }
    fn GetStartupInfoA(p: *mut u32) { GetStartupInfoW(p) }

    fn VirtualQuery(at: usize, out: *mut u32, n: usize) -> usize {
        if n < 28 { set_error(24); return 0 }
        if at >= super::top() { set_error(err::PARAMETER); return 0 }
        let mut m = [0u64; 6];
        if k32::VirtualQuery(at, &raw mut m as *mut u8, 48) == 0 { return 0 }
        // MEMORY_BASIC_INFORMATION: where, the whole's beginning, how that was protected, how much, its state, how it's protected, what kind
        for (i, v) in [m[0], m[1], m[2], m[3].min(super::top() as u64 - m[0]), m[4], m[4] >> 32, m[5]].into_iter().enumerate() { *out.add(i) = v as u32; }
        28
    }
    fn GetSystemInfo(p: *mut u32) {
        let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(32) as u32;
        for (i, v) in [0, 4096, 0x10000, super::top() as u32 - 1, ((1u64 << n) - 1) as u32, n, 586, 0x10000, 6].into_iter().enumerate() { *p.add(i) = v; }
    }
    fn GetNativeSystemInfo(p: *mut u32) { GetSystemInfo(p); *p = 9; *p.add(6) = 8664; }
    fn IsWow64Process(h: Handle, r: *mut i32) -> i32 { *r = 1; 1 }
    fn IsWow64Process2(h: Handle, one: *mut u16, pc: *mut u16) -> i32 { *one = 0x14c; if !pc.is_null() { *pc = 0x8664; } 1 }
    fn Wow64DisableWow64FsRedirection(was: *mut u32) -> i32 { *was = 0; 1 }
    fn Wow64RevertWow64FsRedirection(was: usize) -> i32 { 1 }
    fn Wow64EnableWow64FsRedirection(on: u8) -> u8 { 1 }
    fn GetSystemWow64DirectoryW(to: *mut u16, n: u32) -> u32 { put(&w("C:\\Windows\\SysWOW64"), to, n as usize) }
    fn GetSystemWow64DirectoryA(to: *mut u8, n: u32) -> u32 { put(b"C:\\Windows\\SysWOW64", to, n as usize) }
    fn GlobalMemoryStatusEx(m: *mut u64) -> i32 {
        k32::GlobalMemoryStatusEx(m);
        // (how much of its own room is taken: what it asked for is a small part of it)
        let all = super::top() as u64;
        m.add(5).write_unaligned(all);
        m.add(6).write_unaligned(all - (all >> 4));
        1
    }
    // MEMORYSTATUS can't say more than 4 GB: it says less then, as Windows does (and 2 GB to who can only use that).
    fn GlobalMemoryStatus(m: *mut u32) {
        let mut b = [64u64, 0, 0, 0, 0, 0, 0, 0];
        GlobalMemoryStatusEx(b.as_mut_ptr());
        let most = super::top() as u64;
        *m = 32;
        *m.add(1) = (b[0] >> 32) as u32;
        for i in 1..7 { *m.add(1 + i) = b[i].min(most) as u32; }
    }

    fn FormatMessageW(f: u32, from: *const u16, id: u32, lang: u32, to: *mut u16, n: u32, args: *const u32) -> u32 {
        let a = message_args(f, &if f & 0x400 != 0 { wide(from) } else { String::new() }, args);
        let a = if args.is_null() { std::ptr::null() } else { a.as_ptr() };
        if f & 0x100 == 0 { return k32::FormatMessageW(f | 0x2000, from, id, lang, to, n, a) }
        let mut own = 0usize;
        let r = k32::FormatMessageW(f | 0x2000, from, id, lang, &raw mut own as _, n, a);
        *(to as *mut u32) = own as u32;
        r
    }
    fn FormatMessageA(f: u32, from: *const u8, id: u32, lang: u32, to: *mut u8, n: u32, args: *const u32) -> u32 {
        let a = message_args(f, &if f & 0x400 != 0 { narrow(from) } else { String::new() }, args);
        let a = if args.is_null() { std::ptr::null() } else { a.as_ptr() };
        if f & 0x100 == 0 { return k32::FormatMessageA(f | 0x2000, from, id, lang, to, n, a) }
        let mut own = 0usize;
        let r = k32::FormatMessageA(f | 0x2000, from, id, lang, &raw mut own as _, n, a);
        *(to as *mut u32) = own as u32;
        r
    }

    fn WaitForMultipleObjects(n: u32, h: *const u32, every: i32, ms: u32) -> u32 { sync::wait(&handles(h, n), every != 0, ms) }
    fn WaitForMultipleObjectsEx(n: u32, h: *const u32, every: i32, ms: u32, alert: i32) -> u32 { if alert != 0 && crate::later::called() { return 192 } sync::wait(&handles(h, n), every != 0, ms) }

    fn InitializeCriticalSection(s: *mut Section) { begin(s) }
    fn InitializeCriticalSectionEx(s: *mut Section, spin: u32, flags: u32) -> i32 { begin(s); 1 }
    fn InitializeCriticalSectionAndSpinCount(s: *mut Section, spin: u32) -> i32 { begin(s); 1 }
    fn DeleteCriticalSection(s: *mut Section) { begin(s) }
    fn EnterCriticalSection(s: *mut Section) { enter(s, false); }
    fn TryEnterCriticalSection(s: *mut Section) -> i32 { enter(s, true) as i32 }
    fn LeaveCriticalSection(s: *mut Section) { exit(s) }
    fn SleepConditionVariableCS(c: *const AtomicU32, s: *mut Section, ms: u32) -> i32 { let was = (*c).load(SeqCst); exit(s); let r = sync::until_woken(c, was, ms); enter(s, false); r }

    // SLIST_HEADER is 8 bytes here: the first one, how many, and a count that changes each time.
    fn InitializeSListHead(h: *mut u64) { *h = 0 }
    fn InterlockedIncrement(p: *const AtomicU32) -> u32 { (*p).fetch_add(1, SeqCst).wrapping_add(1) }
    fn InterlockedDecrement(p: *const AtomicU32) -> u32 { (*p).fetch_sub(1, SeqCst).wrapping_sub(1) }
    fn InterlockedExchange(p: *const AtomicU32, v: u32) -> u32 { (*p).swap(v, SeqCst) }
    fn InterlockedExchangeAdd(p: *const AtomicU32, v: u32) -> u32 { (*p).fetch_add(v, SeqCst) }
    fn InterlockedCompareExchange(p: *const AtomicU32, new: u32, was: u32) -> u32 { (*p).compare_exchange(was, new, SeqCst, SeqCst).unwrap_or_else(|v| v) }

    fn CommandLineToArgvW(line: *const u16, n: *mut i32) -> usize {
        // (one piece that holds the list and the texts: the program gives it back as one)
        let a: Vec<Vec<u16>> = run::apart(&wide(line)).iter().map(|a| { let mut v = w(a); v.push(0); v }).collect();
        *n = a.len() as i32;
        let first = (a.len() + 1) * 4;
        let p = k32::LocalAlloc(0x40, first + a.iter().map(|v| v.len() * 2).sum::<usize>());
        if p == 0 { return 0 }
        let mut at = p + first;
        for (i, v) in a.iter().enumerate() { *(p as *mut u32).add(i) = at as u32; std::ptr::copy_nonoverlapping(v.as_ptr(), at as *mut u16, v.len()); at += v.len() * 2; }
        p
    }

    fn SetUnhandledExceptionFilter(f: u32) -> u32 { seh::last_word(f) }
    fn RtlPcToFileHeader(pc: usize, base: *mut u32) -> usize { let b = crate::pe::module_at(pc).map_or(0, |m| m.0); *base = b as u32; b }

    fn WSAWaitForMultipleEvents(n: u32, h: *const u32, every: i32, ms: u32, alert: i32) -> u32 { WaitForMultipleObjectsEx(n, h, every, ms, alert) }
    fn lstrcpyA(to: *mut u8, t: *const u8) -> *mut u8 { libc::strcpy(to as _, t as _); to }
    fn lstrcatA(to: *mut u8, t: *const u8) -> *mut u8 { libc::strcat(to as _, t as _); to }
    fn lstrcmpA(a: *const u8, b: *const u8) -> i32 { narrow(a).cmp(&narrow(b)) as i32 }
    fn lstrcpynA(to: *mut u8, t: *const u8, n: i32) -> *mut u8 { if n > 0 { let k = libc::strnlen(t as _, n as usize - 1); std::ptr::copy(t, to, k); *to.add(k) = 0; } to }
    fn lstrcpynW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { if n > 0 { let mut k = 0; while k < n as usize - 1 && *t.add(k) != 0 { *to.add(k) = *t.add(k); k += 1; } *to.add(k) = 0; } to }
}
