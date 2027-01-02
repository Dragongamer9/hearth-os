//! The C library most Windows programs use: msvcrt.dll, and the newer ucrt in its many small .dlls.

use std::{arch::global_asm, fs::File, os::fd::FromRawFd, sync::Mutex};

use crate::{fds, fmt, k32, path, run, win::*};

// ---- files as the library has them: FILE is 48 bytes the program only passes on
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Room([usize; 6]);
struct Stream { fd: i32, out: Vec<u8>, inp: Vec<u8>, at: usize, end: bool, bad: bool, text: bool, screen: bool, std: bool, one: bool }
static mut THREE: [Room; 3] = [Room([0; 6]); 3];
struct All(Vec<(usize, Stream)>);
static STREAMS: Mutex<Option<All>> = Mutex::new(None);

/// The three that are always open, one after the other. (a 32 bit program needs them where it can reach them, and counts 32 bytes for each)
fn three() -> usize {
    static LOW: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if crate::old::on() { *LOW.get_or_init(|| Box::leak(Box::new([0usize; 32])).as_mut_ptr() as usize) } else { &raw mut THREE as usize }
}
pub fn std_stream(n: usize) -> usize { three() + n * if crate::old::on() { 32 } else { 48 } }
fn new_stream(fd: i32, text: bool, std: bool) -> Stream { Stream { fd, out: Vec::new(), inp: Vec::new(), at: 0, end: false, bad: false, text, screen: fds::screen(fd), std, one: false } }
fn streams<T>(f: impl FnOnce(&mut Vec<(usize, Stream)>) -> T) -> T {
    let mut s = STREAMS.lock().unwrap();
    let a = s.get_or_insert_with(|| All((0..3).map(|i| (std_stream(i), new_stream(i as i32, true, true))).collect()));
    f(&mut a.0)
}
/// Some of a FILE a program looks at itself: how it is and its number. How much it can take without asking stays nothing. (each place in 64 and 32 bit)
unsafe fn shown(f: usize, s: &Stream) { let [left, how, fd] = if crate::old::on() { [4, 12, 16] } else { [8, 24, 28] }; *((f + left) as *mut i32) = 0; *((f + how) as *mut u32) = 0x80 | if s.end && s.at >= s.inp.len() { 0x10 } else { 0 } | if s.bad { 0x20 } else { 0 }; *((f + fd) as *mut i32) = s.fd; }
fn on<T>(f: usize, otherwise: T, go: impl FnOnce(&mut Stream) -> T) -> T { streams(|s| match s.iter_mut().find(|x| x.0 == f) { Some(x) => { let r = go(&mut x.1); unsafe { shown(f, &x.1); } r } None => otherwise }) }

impl Stream {
    fn flush(&mut self) -> bool { let r = self.out.is_empty() || fds::put(self.fd, &self.out).is_ok(); self.out.clear(); if !r { self.bad = true; } r }
    fn write(&mut self, b: &[u8]) -> bool {
        if self.at < self.inp.len() { let back = (self.inp.len() - self.at) as i64; let _ = fds::seek(self.fd, -back, 1); }
        self.inp.clear();
        self.at = 0;
        // (a text file on Windows ends its lines with two characters; a screen or another program here wants one)
        if self.text && !self.std { for c in b { if *c == b'\n' { self.out.push(b'\r'); } self.out.push(*c); } } else { self.out.extend_from_slice(b); }
        if self.out.len() > 16384 || self.one || (self.screen && b.contains(&b'\n')) { self.flush() } else { true }
    }
    fn fill(&mut self) -> bool {
        self.flush();
        let mut b = vec![0; 16384];
        let n = match fds::take(self.fd, &mut b) { Ok(n) => n, Err(_) => { self.bad = true; 0 } };
        b.truncate(n);
        self.inp = b;
        self.at = 0;
        if n == 0 { self.end = true; }
        n > 0
    }
    fn byte(&mut self) -> Option<u8> {
        loop {
            if self.at >= self.inp.len() && !self.fill() { return None }
            let c = self.inp[self.at];
            self.at += 1;
            if self.text && c == b'\r' { if self.at >= self.inp.len() && !self.fill() { return Some(c) } if self.inp[self.at] == b'\n' { continue } }
            return Some(c);
        }
    }
}
pub fn flush_all() { if let Ok(mut s) = STREAMS.try_lock() { if let Some(a) = s.as_mut() { for (_, x) in &mut a.0 { x.flush(); } } } }

/// Programs made with mingw lock a file themselves: behind each FILE that isn't one of the first three is a CRITICAL_SECTION (its _FILEX), empty at first.
fn add(s: Stream) -> usize { let p = Box::leak(Box::new([0usize; 16])) as *mut [usize; 16] as usize; unsafe { shown(p, &s); } streams(|a| a.push((p, s))); p }
/// ("b" and "t" say it; with neither it's how the program wants it for all)
fn lines(mode: &str) -> bool { !mode.contains('b') && (mode.contains('t') || fds::as_text(0)) }
fn open_stream(name: &str, mode: &str) -> usize {
    let more = if mode.contains('+') { 2 } else { 1 };
    let how = match mode.trim_start().chars().next() { Some('r') => more & 2, Some('w') => more | 0x300, Some('a') => more | 0x108, _ => { set_errno(libc::EINVAL); return 0 } };
    if path::real(name).is_dir() { set_errno(libc::EACCES); return 0 }
    match fds::open(name, how | if mode.contains('x') { 0x400 } else { 0 } | 0x8000) { -1 => 0, fd => add(new_stream(fd, lines(mode), false)) }
}
pub fn of_fd(fd: i32, mode: &str) -> usize { if fds::handle(fd).is_none() { set_errno(libc::EBADF); return 0 } add(new_stream(fd, lines(mode), false)) }
/// The same FILE for another file (freopen). "NUL" and the like are what programs without a window of text ask for.
pub fn again(f: usize, name: &str, mode: &str) -> usize {
    let new = open_stream(name, mode);
    if new == 0 { return 0 }
    streams(|s| {
        let Some(i) = s.iter().position(|x| x.0 == new) else { return 0 };
        let n = s.swap_remove(i).1;
        let Some(x) = s.iter_mut().find(|x| x.0 == f) else { return 0 };
        x.1.flush();
        // (it keeps its number: what a program that's started next gets is that one)
        unsafe { fds::_dup2(n.fd, x.1.fd); }
        fds::close(n.fd);
        let fd = x.1.fd;
        x.1 = Stream { fd, ..n };
        f
    })
}
/// The program says how the lines of a file end: also for the streams that use it.
pub fn text(fd: i32, yes: bool) { streams(|s| for (_, x) in s.iter_mut().filter(|x| x.1.fd == fd) { x.text = yes; }) }

fn from_errno(e: i32) -> i32 { match e { libc::ENAMETOOLONG => 38, libc::ENOTEMPTY => 41, libc::ENOSYS => 40, libc::EDEADLK => 36, e => e } }
pub fn errno_at() -> *mut i32 { thread_local! { static E: std::cell::Cell<*mut i32> = const { std::cell::Cell::new(std::ptr::null_mut()) }; } E.with(|e| { if e.get().is_null() { e.set(Box::leak(Box::new(0))); } e.get() }) }
pub fn set_errno(e: i32) { unsafe { *errno_at() = from_errno(e) } }
pub fn kept(r: std::io::Result<()>) -> i32 { match r { Ok(()) => 0, Err(e) => { set_errno(e.raw_os_error().unwrap_or(0)); -1 } } }

// ---- functions with any number of arguments: a pointer to where they are is all ours need
macro_rules! many { ($($name:literal => $f:ident),* $(,)?) => {
    $( global_asm!(concat!(".globl brackhorn_", $name, "\nbrackhorn_", $name, ":"), "mov [rsp+8], rcx", "mov [rsp+16], rdx", "mov [rsp+24], r8", "mov [rsp+32], r9", "lea rcx, [rsp+8]", "sub rsp, 40", "call {f}", "add rsp, 40", "ret", f = sym $f); )*
    fn find_many(n: &str) -> Option<usize> {
        $( if n == $name { extern "C" { #[link_name = concat!("brackhorn_", $name)] fn it(); } return Some(it as *const () as usize) } )*
        None
    }
} }
pub type Args = *const u64;
/// A text, kept as the number its address is.
pub type Text = u64;
pub unsafe fn a16(p: u64) -> Vec<u16> { let p = p as *const u16; let mut n = 0; while *p.add(n) != 0 { n += 1; } std::slice::from_raw_parts(p, n).to_vec() }
pub unsafe fn a8(p: u64) -> Vec<u16> { w(&narrow(p as _)) }
pub unsafe fn say(f: usize, b: Vec<u8>) -> i32 { let n = b.len() as i32; if on(f, false, |s| s.write(&b)) { n } else { -1 } }
/// Into a program's own room. `old`: the old way, which doesn't end a text that just fits, and says -1 for one that doesn't.
pub unsafe fn into8(to: u64, room: usize, b: &[u8], old: bool) -> i32 {
    let to = to as *mut u8;
    // (no room at all and nowhere to put it: only how long it is is asked)
    if to.is_null() && room == 0 { return b.len() as i32 }
    if b.len() < room { std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len()); *to.add(b.len()) = 0; return b.len() as i32 }
    if !to.is_null() && room > 0 { let n = if old { room } else { room - 1 }; std::ptr::copy_nonoverlapping(b.as_ptr(), to, n.min(b.len())); if !old { *to.add(room - 1) = 0; } }
    if old && b.len() == room { b.len() as i32 } else if old { -1 } else { b.len() as i32 }
}
pub unsafe fn into16(to: u64, room: usize, b: &[u8], old: bool) -> i32 {
    let (v, to) = (w(&String::from_utf8_lossy(b)), to as *mut u16);
    if to.is_null() && room == 0 { return v.len() as i32 }
    if v.len() < room { std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len()); *to.add(v.len()) = 0; return v.len() as i32 }
    if !to.is_null() && room > 0 { std::ptr::copy_nonoverlapping(v.as_ptr(), to, room - 1); *to.add(room - 1) = 0; }
    if old { -1 } else { v.len() as i32 }
}
unsafe extern "win64" fn v_printf(a: Args) -> i32 { say(std_stream(1), fmt::format(&a8(*a), a.add(1), false)) }
unsafe extern "win64" fn v_fprintf(a: Args) -> i32 { say(*a as usize, fmt::format(&a8(*a.add(1)), a.add(2), false)) }
unsafe extern "win64" fn v_sprintf(a: Args) -> i32 { into8(*a, usize::MAX >> 1, &fmt::format(&a8(*a.add(1)), a.add(2), false), false) }
unsafe extern "win64" fn v_sprintf_s(a: Args) -> i32 { into8(*a, *a.add(1) as usize, &fmt::format(&a8(*a.add(2)), a.add(3), false), false) }
unsafe extern "win64" fn v_snprintf(a: Args) -> i32 { into8(*a, *a.add(1) as usize, &fmt::format(&a8(*a.add(2)), a.add(3), false), true) }
unsafe extern "win64" fn v_snprintf_s(a: Args) -> i32 { into8(*a, *a.add(1) as usize, &fmt::format(&a8(*a.add(3)), a.add(4), false), false) }
unsafe extern "win64" fn v_scprintf(a: Args) -> i32 { fmt::format(&a8(*a), a.add(1), false).len() as i32 }
unsafe extern "win64" fn v_wprintf(a: Args) -> i32 { say(std_stream(1), fmt::format(&a16(*a), a.add(1), true)) }
unsafe extern "win64" fn v_fwprintf(a: Args) -> i32 { say(*a as usize, fmt::format(&a16(*a.add(1)), a.add(2), true)) }
unsafe extern "win64" fn v_swprintf_s(a: Args) -> i32 { into16(*a, *a.add(1) as usize, &fmt::format(&a16(*a.add(2)), a.add(3), true), false) }
unsafe extern "win64" fn v_snwprintf(a: Args) -> i32 { into16(*a, *a.add(1) as usize, &fmt::format(&a16(*a.add(2)), a.add(3), true), true) }
pub unsafe fn scan(t: &str, f: &str, a: Args) -> i32 {
    let (t, f) = (keep_c(t), keep_c(&fmt::reads(f)));
    let p = |i: usize| if crate::old::on() { *(a as *const u32).add(i) as u64 } else { *a.add(i) };
    libc::sscanf(t.as_ptr(), f.as_ptr(), p(0), p(1), p(2), p(3), p(4), p(5), p(6), p(7))
}
fn keep_c(t: &str) -> std::ffi::CString { std::ffi::CString::new(t.replace('\0', "")).unwrap_or_default() }
unsafe extern "win64" fn v_sscanf(a: Args) -> i32 { scan(&narrow(*a as _), &narrow(*a.add(1) as _), a.add(2)) }
pub unsafe fn scan_line(s: usize, f: &str, a: Args) -> i32 { let mut b = Vec::new(); on(s, (), |s| while let Some(c) = s.byte() { if c == b'\n' && !b.is_empty() { break } b.push(c); }); if b.is_empty() { return -1 } scan(&String::from_utf8_lossy(&b), f, a) }
unsafe extern "win64" fn v_scanf(a: Args) -> i32 { scan_line(three(), &narrow(*a as _), a.add(1)) }
unsafe extern "win64" fn v_fscanf(a: Args) -> i32 { scan_line(*a as usize, &narrow(*a.add(1) as _), a.add(2)) }
// (their words come one after the other, up to an empty one: _spawnl, and _execl, which starts another in this one's place)
unsafe extern "win64" fn v_spawnl(a: Args) -> i32 { fds::listed(*a as i32, *a.add(1) as usize, a.add(2) as usize, false) as i32 }
unsafe extern "win64" fn v_spawnlp(a: Args) -> i32 { fds::listed(*a as i32, *a.add(1) as usize, a.add(2) as usize, true) as i32 }
unsafe extern "win64" fn v_execl(a: Args) -> i32 { fds::listed(2, *a as usize, a.add(1) as usize, false) as i32 }
unsafe extern "win64" fn v_execlp(a: Args) -> i32 { fds::listed(2, *a as usize, a.add(1) as usize, true) as i32 }
many! { "_spawnl" => v_spawnl, "_spawnlp" => v_spawnlp, "_execl" => v_execl, "_execlp" => v_execlp, "printf" => v_printf, "fprintf" => v_fprintf, "sprintf" => v_sprintf, "sprintf_s" => v_sprintf_s, "_snprintf" => v_snprintf, "_snprintf_s" => v_snprintf_s, "_scprintf" => v_scprintf, "wprintf" => v_wprintf, "fwprintf" => v_fwprintf, "swprintf_s" => v_swprintf_s, "_snwprintf" => v_snwprintf, "sscanf" => v_sscanf, "scanf" => v_scanf, "fscanf" => v_fscanf }

// ---- going somewhere else in the program: what C's setjmp keeps, in our own order
global_asm!(
    ".globl brackhorn_setjmp", "brackhorn_setjmp:",
    "mov [rcx+8], rbx", "lea rax, [rsp+8]", "mov [rcx+16], rax", "mov [rcx+24], rbp", "mov [rcx+32], rsi", "mov [rcx+40], rdi", "mov [rcx+48], r12", "mov [rcx+56], r13", "mov [rcx+64], r14", "mov [rcx+72], r15",
    "mov rax, [rsp]", "mov [rcx+80], rax",
    "movups [rcx+96], xmm6", "movups [rcx+112], xmm7", "movups [rcx+128], xmm8", "movups [rcx+144], xmm9", "movups [rcx+160], xmm10", "movups [rcx+176], xmm11", "movups [rcx+192], xmm12", "movups [rcx+208], xmm13", "movups [rcx+224], xmm14", "movups [rcx+240], xmm15",
    "xor eax, eax", "ret",
    ".globl brackhorn_longjmp", "brackhorn_longjmp:",
    "mov rbx, [rcx+8]", "mov rbp, [rcx+24]", "mov rsi, [rcx+32]", "mov rdi, [rcx+40]", "mov r12, [rcx+48]", "mov r13, [rcx+56]", "mov r14, [rcx+64]", "mov r15, [rcx+72]",
    "movups xmm6, [rcx+96]", "movups xmm7, [rcx+112]", "movups xmm8, [rcx+128]", "movups xmm9, [rcx+144]", "movups xmm10, [rcx+160]", "movups xmm11, [rcx+176]", "movups xmm12, [rcx+192]", "movups xmm13, [rcx+208]", "movups xmm14, [rcx+224]", "movups xmm15, [rcx+240]",
    "mov eax, edx", "test eax, eax", "jne 3f", "inc eax", "3:", "mov rsp, [rcx+16]", "jmp qword ptr [rcx+80]",
);
extern "C" { fn brackhorn_setjmp(); fn brackhorn_longjmp(); }

/// What isn't a function one can look up by its own name: the above, and things programs read straight from the library.
pub fn other(n: &str) -> Option<usize> {
    static mut WORDS: [usize; 9] = [0; 9];
    static LOW: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let words = if crate::old::on() { *LOW.get_or_init(|| Box::leak(Box::new([0usize; 9])).as_mut_ptr() as usize) } else { &raw mut WORDS as usize };
    let word = |i: usize| words + i * 8;
    match n {
        "_setjmp" | "_setjmpex" | "__intrinsic_setjmp" | "__intrinsic_setjmpex" => Some(brackhorn_setjmp as *const () as usize),
        "longjmp" => Some(brackhorn_longjmp as *const () as usize),
        "_fmode" => Some(word(0)),
        "_commode" => Some(word(1)),
        "_acmdln" => { unsafe { *(word(2) as *mut usize) = if run::ABOUT.get().is_some() { k32::GetCommandLineA() as usize } else { 0 }; } Some(word(2)) }
        "_wcmdln" => { unsafe { *(word(3) as *mut usize) = if run::ABOUT.get().is_some() { k32::GetCommandLineW() as usize } else { 0 }; } Some(word(3)) }
        "__initenv" => Some(word(4)),
        "__winitenv" => Some(word(5)),
        "_iob" => { streams(|_| ()); Some(three()) }
        // (these two change when the program changes its surroundings, so they're only filled once)
        "_environ" => { unsafe { let p = word(6) as *mut usize; if *p == 0 && run::ABOUT.get().is_some() { *p = lists().env; } } Some(word(6)) }
        "_wenviron" => { unsafe { let p = word(8) as *mut usize; if *p == 0 && run::ABOUT.get().is_some() { *p = lists().wenv; } } Some(word(8)) }
        "__argv" => { unsafe { *(word(7) as *mut usize) = if run::ABOUT.get().is_some() { lists().argv } else { 0 }; } Some(word(7)) }
        _ => find_many(n),
    }
}

// ---- the program's line and surroundings, kept for as long as it runs
pub struct Kept { pub argc: i32, pub argv: usize, pub wargv: usize, pub env: usize, pub wenv: usize }
pub fn lists() -> &'static Kept {
    static K: std::sync::OnceLock<Kept> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        let list = |v: Vec<usize>| { let mut v = v; v.push(0); if crate::old::on() { return Box::leak(v.iter().map(|p| *p as u32).collect::<Vec<u32>>().into_boxed_slice()).as_mut_ptr() as usize } Box::leak(Box::new(v.into_boxed_slice())).as_mut_ptr() as usize };
        let args = run::apart(&run::about().line);
        let env: Vec<String> = k32::env_all().iter().map(|(k, v)| format!("{k}={v}")).collect();
        Kept { argc: args.len() as i32, argv: list(args.iter().map(|a| keep_a(a) as usize).collect()), wargv: list(args.iter().map(|a| keep_w(a) as usize).collect()), env: list(env.iter().map(|a| keep_a(a) as usize).collect()), wenv: list(env.iter().map(|a| keep_w(a) as usize).collect()) }
    })
}
/// What the program changes in its surroundings with the library is changed in the library's own lists too (_environ), right where they are: programs go through them.
pub fn put_env(k: &str, v: Option<String>) {
    static ROOM: Mutex<[usize; 2]> = Mutex::new([0; 2]);
    let long = if crate::old::on() { 4 } else { 8 };
    let get = |p: usize, i: usize| unsafe { if long == 4 { *(p as *const u32).add(i) as usize } else { *(p as *const usize).add(i) } };
    let set = |p: usize, i: usize, v: usize| unsafe { if long == 4 { *(p as *mut u32).add(i) = v as u32 } else { *(p as *mut usize).add(i) = v } };
    let mut room = ROOM.lock().unwrap();
    for (i, name) in ["_environ", "_wenviron"].into_iter().enumerate() {
        let Some(place) = other(name) else { continue };
        let at = unsafe { *(place as *const usize) };
        if at == 0 { continue }
        let n = (0..).take_while(|i| get(at, *i) != 0).count();
        let said = |p: usize| unsafe { if i == 0 { narrow(p as _) } else { wide(p as _) } };
        let there = (0..n).find(|i| said(get(at, *i)).split_once('=').is_some_and(|x| x.0.eq_ignore_ascii_case(k)));
        let new = v.as_ref().map(|v| { let t = format!("{k}={v}"); if i == 0 { keep_a(&t) as usize } else { keep_w(&t) as usize } });
        match (there, new) {
            (Some(j), Some(t)) => set(at, j, t),
            (Some(j), None) => for j in j..n { set(at, j, get(at, j + 1)); },
            (None, Some(t)) => {
                let mut at = at;
                if n + 2 > room[i] { let to = unsafe { libc::calloc(n * 2 + 32, long) } as usize; for j in 0..n { set(to, j, get(at, j)); } room[i] = n * 2 + 32; at = to; unsafe { *(place as *mut usize) = to; } }
                set(at, n, t);
                set(at, n + 1, 0);
            }
            (None, None) => {}
        }
    }
    k32::env_set(k, v);
}
fn place(v: usize) -> usize { Box::leak(Box::new(v)) as *mut usize as usize }

static LAST: Mutex<Vec<usize>> = Mutex::new(Vec::new());
unsafe fn at_end() { loop { let Some(f) = LAST.lock().unwrap().pop() else { break }; let f: extern "win64" fn() = std::mem::transmute(f); f(); } flush_all(); }

pub unsafe fn heap_sort(p: *mut u8, n: usize, size: usize, less: impl Fn(*const u8, *const u8) -> bool) {
    let at = |i: usize| p.add(i * size);
    let sift = |mut i: usize, n: usize| loop {
        let mut c = 2 * i + 1;
        if c >= n { break }
        if c + 1 < n && less(at(c), at(c + 1)) { c += 1; }
        if !less(at(i), at(c)) { break }
        std::ptr::swap_nonoverlapping(at(i), at(c), size);
        i = c;
    };
    for i in (0..n / 2).rev() { sift(i, n); }
    for e in (1..n).rev() { std::ptr::swap_nonoverlapping(at(0), at(e), size); sift(0, e); }
}
type Compare = extern "win64" fn(*const u8, *const u8) -> i32;

const TM: usize = 36;
pub unsafe fn tm(t: i64, local: bool, to: *mut u8) { let mut m: libc::tm = std::mem::zeroed(); if local { libc::localtime_r(&t, &mut m); } else { libc::gmtime_r(&t, &mut m); } std::ptr::copy_nonoverlapping(&m as *const _ as *const u8, to, TM); }
pub unsafe fn from_tm(p: *const u8) -> libc::tm { let mut m: libc::tm = std::mem::zeroed(); std::ptr::copy_nonoverlapping(p, &mut m as *mut _ as *mut u8, TM); m }
pub unsafe fn my_tm() -> *mut u8 { thread_local! { static T: std::cell::UnsafeCell<[u32; 10]> = const { std::cell::UnsafeCell::new([0; 10]) }; } T.with(|t| t.get() as *mut u8) }

static RANDOM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
unsafe fn pos(f: usize) -> i64 { on(f, -1, |s| { s.flush(); match fds::seek(s.fd, 0, 1) { Ok(p) => p - (s.inp.len() - s.at) as i64, Err(_) => -1 } }) }
unsafe fn seek(f: usize, by: i64, from: i32) -> i32 { on(f, -1, |s| { s.flush(); let by = if from == 1 { by - (s.inp.len() - s.at) as i64 } else { by }; s.inp.clear(); s.at = 0; s.end = false; if fds::seek(s.fd, by, from).is_ok() { 0 } else { -1 } }) }
unsafe fn lower(a: *const u8, n: usize) -> i32 { (*a.add(n)).to_ascii_lowercase() as i32 }
unsafe fn cmp8(a: *const u8, b: *const u8, n: usize) -> i32 { for i in 0..n { let d = lower(a, i) - lower(b, i); if d != 0 || *a.add(i) == 0 { return d } } 0 }
unsafe fn cmp16(a: *const u16, b: *const u16, n: usize, fold: bool) -> i32 { let l = |c: u16| if fold { char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c as i32, |c| c as i32) } else { c as i32 }; for i in 0..n { let d = l(*a.add(i)) - l(*b.add(i)); if d != 0 || *a.add(i) == 0 { return d.signum() } } 0 }
unsafe fn len16(a: *const u16) -> usize { let mut n = 0; while *a.add(n) != 0 { n += 1; } n }
pub unsafe fn wide_number(p: *const u16, end: *mut *const u16, base: i32, signed: bool) -> i128 {
    let t = keep_c(&wide(p));
    let mut e = std::ptr::null_mut();
    let v = if signed { libc::strtoll(t.as_ptr(), &mut e, base) as i128 } else { libc::strtoull(t.as_ptr(), &mut e, base) as i128 };
    if !end.is_null() { *end = p.add(e as usize - t.as_ptr() as usize); }
    v
}
unsafe fn spawned(c: &str) -> i32 { flush_all(); let t = c.trim(); if t.is_empty() { return 0 } fds::shell(c) }
fn kind(c: i32, f: fn(&u8) -> bool) -> i32 { ((0..256).contains(&c) && f(&(c as u8))) as i32 }
fn kind16(c: u16, f: fn(char) -> bool) -> i32 { char::from_u32(c as u32).is_some_and(f) as i32 }
fn long(v: i64) -> i32 { v.clamp(i32::MIN as i64, i32::MAX as i64) as i32 }
pub unsafe fn stat(n: &std::path::Path, to: *mut u8, big: bool) -> i32 {
    use std::os::unix::fs::MetadataExt;
    match std::fs::metadata(n) {
        Ok(m) => {
            // struct _stat64: dev 0, ino 4, mode 6, nlink 8, uid 10, gid 12, rdev 16, size 24, atime 32, mtime 40, ctime 48; _stat64i32 has a size of 4 bytes at 20
            std::ptr::write_bytes(to, 0, if big { 56 } else { 48 });
            *(to.add(6) as *mut u16) = if m.is_dir() { 0x4000 } else if m.mode() & libc::S_IFMT == libc::S_IFCHR { 0x2000 } else { 0x8000 } | (m.mode() & 0o700) as u16 * 0o111 / 0o111;
            *(to.add(8) as *mut u16) = 1;
            let t = if big { *(to.add(24) as *mut i64) = m.len() as i64; 32 } else { *(to.add(20) as *mut i32) = m.len() as i32; 24 };
            for (i, v) in [m.atime(), m.mtime(), m.ctime()].into_iter().enumerate() { *(to.add(t + i * 8) as *mut i64) = v; }
            0
        }
        Err(e) => { set_errno(e.raw_os_error().unwrap_or(0)); -1 }
    }
}
macro_rules! maths { ($($n:ident $f:ident),* $(,)?; $($n2:ident $f2:ident),* $(,)?) => {
    mod m { extern "C" { $( pub fn $f(x: f64) -> f64; )* $( pub fn $f2(x: f64, y: f64) -> f64; )* } }
    mod maths { win! { $( fn $n(x: f64) -> f64 { super::m::$f(x) } )* $( fn $n2(x: f64, y: f64) -> f64 { super::m::$f2(x, y) } )* } }
} }
maths! { sin sin, cos cos, tan tan, asin asin, acos acos, atan atan, sinh sinh, cosh cosh, tanh tanh, exp exp, log log, log10 log10, log2 log2, log1p log1p, expm1 expm1, sqrt sqrt, cbrt cbrt, floor floor, ceil ceil, fabs fabs, round round, trunc trunc, rint rint; pow pow, atan2 atan2, fmod fmod, hypot hypot, copysign copysign, fmax fmax, fmin fmin }
mod mf { extern "C" { pub fn sinf(x: f32) -> f32; pub fn cosf(x: f32) -> f32; pub fn tanf(x: f32) -> f32; pub fn sqrtf(x: f32) -> f32; pub fn floorf(x: f32) -> f32; pub fn ceilf(x: f32) -> f32; pub fn expf(x: f32) -> f32; pub fn logf(x: f32) -> f32; pub fn powf(x: f32, y: f32) -> f32; pub fn fmodf(x: f32, y: f32) -> f32; pub fn roundf(x: f32) -> f32; pub fn atan2f(x: f32, y: f32) -> f32; } }

pub fn find(n: &str) -> Option<usize> { main::find(n).or_else(|| maths::find(n)) }
pub fn sig(n: &str) -> Option<Sig> { main::sig(n).or_else(|| maths::sig(n)) }
pub use main::*;
mod main {
    use super::*;
    win! {
    fn __getmainargs(c: *mut i32, v: *mut usize, e: *mut usize, stars: i32, s: usize) -> i32 { let k = lists(); (*c, *v, *e) = (k.argc, k.argv, k.env); 0 }
    fn __wgetmainargs(c: *mut i32, v: *mut usize, e: *mut usize, stars: i32, s: usize) -> i32 { let k = lists(); (*c, *v, *e) = (k.argc, k.wargv, k.wenv); 0 }
    fn _configure_narrow_argv(m: i32) -> i32 { 0 }
    fn _configure_wide_argv(m: i32) -> i32 { 0 }
    fn _initialize_narrow_environment() -> i32 { 0 }
    fn _initialize_wide_environment() -> i32 { 0 }
    fn _get_initial_narrow_environment() -> usize { lists().env }
    fn _get_initial_wide_environment() -> usize { lists().wenv }
    fn __p___argc() -> usize { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| place(lists().argc as usize)) }
    fn __p___argv() -> usize { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| place(lists().argv)) }
    fn __p___wargv() -> usize { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| place(lists().wargv)) }
    fn __p__environ() -> usize { other("_environ").unwrap_or(0) }
    fn __p__wenviron() -> usize { other("_wenviron").unwrap_or(0) }
    fn __p__fmode() -> usize { other("_fmode").unwrap_or(0) }
    fn __p__commode() -> usize { other("_commode").unwrap_or(0) }
    fn __p__acmdln() -> usize { other("_acmdln").unwrap_or(0) }
    fn __p__wcmdln() -> usize { other("_wcmdln").unwrap_or(0) }
    fn _get_narrow_winmain_command_line() -> usize { k32::GetCommandLineA() as usize }
    fn __set_app_type(t: i32) {}
    fn _set_app_type(t: i32) {}
    fn _set_new_mode(m: i32) -> i32 { 0 }
    fn _set_invalid_parameter_handler(f: usize) -> usize { 0 }
    fn _configthreadlocale(m: i32) -> i32 { 1 }
    fn __setusermatherr(f: usize) {}
    fn _amsg_exit(n: i32) { run::end(255) }
    fn _initterm(a: *const usize, b: *const usize) { let mut p = a; while p < b { if *p != 0 { let f: extern "win64" fn() = std::mem::transmute(*p); f(); } p = p.add(1); } }
    fn _initterm_e(a: *const usize, b: *const usize) -> i32 { let mut p = a; while p < b { if *p != 0 { let f: extern "win64" fn() -> i32 = std::mem::transmute(*p); let r = f(); if r != 0 { return r } } p = p.add(1); } 0 }
    fn _onexit(f: Back) -> usize { LAST.lock().unwrap().push(f); f }
    fn _crt_atexit(f: Back) -> i32 { LAST.lock().unwrap().push(f); 0 }
    fn atexit(f: Back) -> i32 { LAST.lock().unwrap().push(f); 0 }
    fn _register_onexit_function(t: usize, f: Back) -> i32 { LAST.lock().unwrap().push(f); 0 }
    fn _initialize_onexit_table(t: usize) -> i32 { 0 }
    fn _execute_onexit_table(t: usize) -> i32 { at_end(); 0 }
    fn _register_thread_local_exe_atexit_callback(f: usize) {}
    fn _cexit() { at_end() }
    fn _c_exit() {}
    fn exit(c: i32) { at_end(); run::end(c as u32) }
    fn _exit(c: i32) { run::end(c as u32) }
    fn quick_exit(c: i32) { run::end(c as u32) }
    fn abort() { flush_all(); run::end(3) }
    fn _purecall() { abort() }
    fn signal(n: i32, f: usize) -> usize { 0 }
    fn raise(n: i32) -> i32 { if n == 22 { abort() } 0 }
    fn _errno() -> *mut i32 { errno_at() }
    fn __doserrno() -> *mut i32 { errno_at() }
    fn _get_errno(p: *mut i32) -> i32 { *p = *errno_at(); 0 }
    fn _set_errno(e: i32) -> i32 { *errno_at() = e; 0 }
    fn _assert(a: *const u8, f: *const u8, l: u32) { let t = format!("Assertion failed: {}, file {}, line {l}\n", narrow(a), narrow(f)); say(std_stream(2), t.into_bytes()); abort() }
    fn _wassert(a: *const u16, f: *const u16, l: u32) { let t = format!("Assertion failed: {}, file {}, line {l}\n", wide(a), wide(f)); say(std_stream(2), t.into_bytes()); abort() }
    fn _beginthreadex(s: usize, n: u32, f: Back, a: usize, fl: u32, id: *mut u32) -> usize { k32::CreateThread(s, n as usize, f, a, fl, id) }
    fn _endthreadex(c: u32) { run::leave(c) }
    fn _beginthread(f: Back, n: u32, a: usize) -> usize { k32::CreateThread(0, n as usize, f, a, 0, std::ptr::null_mut()) }
    fn _endthread() { run::leave(0) }
    fn _getpid() -> i32 { std::process::id() as i32 }
    fn _lock(n: i32) {}
    fn _unlock(n: i32) {}

    fn malloc(n: usize) -> usize { libc::malloc(n.max(1)) as usize }
    fn calloc(a: usize, b: usize) -> usize { libc::calloc(a.max(1), b.max(1)) as usize }
    fn realloc(p: usize, n: usize) -> usize { if n == 0 && p != 0 { libc::free(p as _); return 0 } libc::realloc(p as _, n.max(1)) as usize }
    fn _recalloc(p: usize, a: usize, b: usize) -> usize { let n = a * b; let was = if p == 0 { 0 } else { libc::malloc_usable_size(p as _) }; let q = libc::realloc(p as _, n.max(1)) as usize; if q != 0 && n > was { std::ptr::write_bytes((q + was) as *mut u8, 0, n - was); } q }
    fn free(p: usize) { libc::free(p as _) }
    fn _msize(p: usize) -> usize { libc::malloc_usable_size(p as _) }
    fn _aligned_malloc(n: usize, a: usize) -> usize { let mut p = std::ptr::null_mut(); if libc::posix_memalign(&mut p, a.max(8), n.max(1)) == 0 { p as usize } else { 0 } }
    fn _aligned_free(p: usize) { libc::free(p as _) }
    fn _callnewh(n: usize) -> i32 { 0 }

    fn memcpy(a: *mut u8, b: *const u8, n: usize) -> *mut u8 { std::ptr::copy(b, a, n); a }
    fn memmove(a: *mut u8, b: *const u8, n: usize) -> *mut u8 { std::ptr::copy(b, a, n); a }
    fn memcpy_s(a: *mut u8, m: usize, b: *const u8, n: usize) -> i32 { if n > m { return 34 } std::ptr::copy(b, a, n); 0 }
    fn memmove_s(a: *mut u8, m: usize, b: *const u8, n: usize) -> i32 { if n > m { return 34 } std::ptr::copy(b, a, n); 0 }
    fn memset(a: *mut u8, c: i32, n: usize) -> *mut u8 { std::ptr::write_bytes(a, c as u8, n); a }
    fn memcmp(a: usize, b: usize, n: usize) -> i32 { libc::memcmp(a as _, b as _, n) }
    fn memchr(a: usize, c: i32, n: usize) -> usize { libc::memchr(a as _, c, n) as usize }
    fn strlen(a: usize) -> usize { libc::strlen(a as _) }
    fn strnlen(a: usize, n: usize) -> usize { libc::strnlen(a as _, n) }
    fn strcmp(a: usize, b: usize) -> i32 { libc::strcmp(a as _, b as _).signum() }
    fn strncmp(a: usize, b: usize, n: usize) -> i32 { libc::strncmp(a as _, b as _, n).signum() }
    fn strcoll(a: usize, b: usize) -> i32 { libc::strcmp(a as _, b as _).signum() }
    fn _stricmp(a: *const u8, b: *const u8) -> i32 { cmp8(a, b, usize::MAX) }
    fn _strcmpi(a: *const u8, b: *const u8) -> i32 { cmp8(a, b, usize::MAX) }
    fn _strnicmp(a: *const u8, b: *const u8, n: usize) -> i32 { cmp8(a, b, n) }
    fn _memicmp(a: *const u8, b: *const u8, n: usize) -> i32 { for i in 0..n { let d = lower(a, i) - lower(b, i); if d != 0 { return d } } 0 }
    fn strcpy(a: usize, b: usize) -> usize { libc::strcpy(a as _, b as _); a }
    fn strncpy(a: usize, b: usize, n: usize) -> usize { libc::strncpy(a as _, b as _, n); a }
    fn strcat(a: usize, b: usize) -> usize { libc::strcat(a as _, b as _); a }
    fn strncat(a: usize, b: usize, n: usize) -> usize { libc::strncat(a as _, b as _, n); a }
    fn strcpy_s(a: usize, n: usize, b: usize) -> i32 { if libc::strlen(b as _) >= n { *(a as *mut u8) = 0; return 34 } libc::strcpy(a as _, b as _); 0 }
    fn strcat_s(a: usize, n: usize, b: usize) -> i32 { if libc::strlen(a as _) + libc::strlen(b as _) >= n { *(a as *mut u8) = 0; return 34 } libc::strcat(a as _, b as _); 0 }
    fn strchr(a: usize, c: i32) -> usize { libc::strchr(a as _, c) as usize }
    fn strrchr(a: usize, c: i32) -> usize { libc::strrchr(a as _, c) as usize }
    fn strstr(a: usize, b: usize) -> usize { libc::strstr(a as _, b as _) as usize }
    fn strpbrk(a: usize, b: usize) -> usize { libc::strpbrk(a as _, b as _) as usize }
    fn strspn(a: usize, b: usize) -> usize { libc::strspn(a as _, b as _) }
    fn strcspn(a: usize, b: usize) -> usize { libc::strcspn(a as _, b as _) }
    fn strtok(a: usize, b: usize) -> usize { libc::strtok(a as _, b as _) as usize }
    fn strtok_s(a: usize, b: usize, c: usize) -> usize { libc::strtok_r(a as _, b as _, c as _) as usize }
    fn _strdup(a: usize) -> usize { if a == 0 { 0 } else { libc::strdup(a as _) as usize } }
    fn strerror(e: i32) -> usize { libc::strerror(e) as usize }
    fn _strlwr(a: *mut u8) -> *mut u8 { let mut p = a; while *p != 0 { *p = (*p).to_ascii_lowercase(); p = p.add(1); } a }
    fn _strupr(a: *mut u8) -> *mut u8 { let mut p = a; while *p != 0 { *p = (*p).to_ascii_uppercase(); p = p.add(1); } a }
    fn wcslen(a: *const u16) -> usize { len16(a) }
    fn wcsnlen(a: *const u16, n: usize) -> usize { let mut i = 0; while i < n && *a.add(i) != 0 { i += 1; } i }
    fn wcscmp(a: *const u16, b: *const u16) -> i32 { cmp16(a, b, usize::MAX, false) }
    fn wcsncmp(a: *const u16, b: *const u16, n: usize) -> i32 { cmp16(a, b, n, false) }
    fn _wcsicmp(a: *const u16, b: *const u16) -> i32 { cmp16(a, b, usize::MAX, true) }
    fn _wcsnicmp(a: *const u16, b: *const u16, n: usize) -> i32 { cmp16(a, b, n, true) }
    fn wcscpy(a: *mut u16, b: *const u16) -> *mut u16 { std::ptr::copy(b, a, len16(b) + 1); a }
    fn wcsncpy(a: *mut u16, b: *const u16, n: usize) -> *mut u16 { let mut end = false; for i in 0..n { if !end { *a.add(i) = *b.add(i); end = *b.add(i) == 0; } else { *a.add(i) = 0; } } a }
    fn wcscat(a: *mut u16, b: *const u16) -> *mut u16 { std::ptr::copy(b, a.add(len16(a)), len16(b) + 1); a }
    fn wcscpy_s(a: *mut u16, n: usize, b: *const u16) -> i32 { if len16(b) >= n { *a = 0; return 34 } std::ptr::copy(b, a, len16(b) + 1); 0 }
    fn wcscat_s(a: *mut u16, n: usize, b: *const u16) -> i32 { let l = len16(a); if l + len16(b) >= n { *a = 0; return 34 } std::ptr::copy(b, a.add(l), len16(b) + 1); 0 }
    fn wcschr(a: *const u16, c: u16) -> *const u16 { let mut p = a; loop { if *p == c { return p } if *p == 0 { return std::ptr::null() } p = p.add(1); } }
    fn wcsrchr(a: *const u16, c: u16) -> *const u16 { (0..=len16(a)).rev().find(|i| *a.add(*i) == c).map_or(std::ptr::null(), |i| a.add(i)) }
    fn wcsstr(a: *const u16, b: *const u16) -> *const u16 { let (n, m) = (len16(a), len16(b)); (0..=n.saturating_sub(m)).find(|i| i + m <= n && std::slice::from_raw_parts(a.add(*i), m) == std::slice::from_raw_parts(b, m)).map_or(std::ptr::null(), |i| a.add(i)) }
    fn _wcsdup(a: *const u16) -> *mut u16 { let n = len16(a) + 1; let p = libc::malloc(n * 2) as *mut u16; std::ptr::copy_nonoverlapping(a, p, n); p }

    fn atoi(a: usize) -> i32 { libc::strtol(a as _, std::ptr::null_mut(), 10) as i32 }
    fn atol(a: usize) -> i32 { libc::strtol(a as _, std::ptr::null_mut(), 10) as i32 }
    fn _atoi64(a: usize) -> i64 { libc::strtoll(a as _, std::ptr::null_mut(), 10) }
    fn atof(a: usize) -> f64 { libc::strtod(a as _, std::ptr::null_mut()) }
    fn strtol(a: usize, e: usize, b: i32) -> i32 { long(libc::strtoll(a as _, e as _, b)) }
    fn strtoul(a: usize, e: usize, b: i32) -> u32 { libc::strtoull(a as _, e as _, b).min(u32::MAX as u64) as u32 }
    fn strtoll(a: usize, e: usize, b: i32) -> i64 { libc::strtoll(a as _, e as _, b) }
    fn strtoull(a: usize, e: usize, b: i32) -> u64 { libc::strtoull(a as _, e as _, b) }
    fn _strtoi64(a: usize, e: usize, b: i32) -> i64 { libc::strtoll(a as _, e as _, b) }
    fn _strtoui64(a: usize, e: usize, b: i32) -> u64 { libc::strtoull(a as _, e as _, b) }
    fn strtod(a: usize, e: usize) -> f64 { libc::strtod(a as _, e as _) }
    fn wcstol(a: *const u16, e: *mut *const u16, b: i32) -> i32 { long(wide_number(a, e, b, true) as i64) }
    fn wcstoul(a: *const u16, e: *mut *const u16, b: i32) -> u32 { wide_number(a, e, b, false).min(u32::MAX as i128) as u32 }
    fn _wtoi(a: *const u16) -> i32 { long(wide_number(a, std::ptr::null_mut(), 10, true) as i64) }
    fn _itoa(v: i32, to: *mut u8, b: i32) -> *mut u8 { let t = match b { 16 => format!("{v:x}"), 2 => format!("{v:b}"), 8 => format!("{v:o}"), _ => v.to_string() }; into8(to as u64, 40, t.as_bytes(), false); to }
    fn abs(v: i32) -> i32 { v.wrapping_abs() }
    fn labs(v: i32) -> i32 { v.wrapping_abs() }
    fn rand() -> i32 { let v = RANDOM.load(std::sync::atomic::Ordering::Relaxed).wrapping_mul(214013).wrapping_add(2531011); RANDOM.store(v, std::sync::atomic::Ordering::Relaxed); (v >> 16 & 0x7fff) as i32 }
    fn srand(s: u32) { RANDOM.store(s, std::sync::atomic::Ordering::Relaxed) }
    fn rand_s(p: *mut u32) -> i32 { libc::getrandom(p as _, 4, 0); 0 }
    fn qsort(p: *mut u8, n: usize, size: usize, f: Compare) { if size > 0 { heap_sort(p, n, size, |a, b| f(a, b) < 0) } }
    fn bsearch(k: *const u8, p: *const u8, n: usize, size: usize, f: Compare) -> *const u8 { let (mut a, mut b) = (0, n); while a < b { let m = (a + b) / 2; let q = p.add(m * size); match f(k, q) { 0 => return q, c if c < 0 => b = m, _ => a = m + 1 } } std::ptr::null() }

    fn isalpha(c: i32) -> i32 { kind(c, u8::is_ascii_alphabetic) }
    fn isdigit(c: i32) -> i32 { kind(c, u8::is_ascii_digit) }
    fn isalnum(c: i32) -> i32 { kind(c, u8::is_ascii_alphanumeric) }
    fn isspace(c: i32) -> i32 { (c == 32 || (9..14).contains(&c)) as i32 }
    fn isupper(c: i32) -> i32 { kind(c, u8::is_ascii_uppercase) }
    fn islower(c: i32) -> i32 { kind(c, u8::is_ascii_lowercase) }
    fn isxdigit(c: i32) -> i32 { kind(c, u8::is_ascii_hexdigit) }
    fn ispunct(c: i32) -> i32 { kind(c, u8::is_ascii_punctuation) }
    fn isprint(c: i32) -> i32 { (32..127).contains(&c) as i32 }
    fn isgraph(c: i32) -> i32 { (33..127).contains(&c) as i32 }
    fn iscntrl(c: i32) -> i32 { kind(c, u8::is_ascii_control) }
    fn tolower(c: i32) -> i32 { if (65..91).contains(&c) { c + 32 } else { c } }
    fn toupper(c: i32) -> i32 { if (97..123).contains(&c) { c - 32 } else { c } }
    fn towlower(c: u16) -> u16 { char::from_u32(c as u32).and_then(|c| c.to_lowercase().next()).map_or(c, |c| c as u16) }
    fn towupper(c: u16) -> u16 { char::from_u32(c as u32).and_then(|c| c.to_uppercase().next()).map_or(c, |c| c as u16) }
    fn iswalpha(c: u16) -> i32 { kind16(c, char::is_alphabetic) }
    fn iswspace(c: u16) -> i32 { kind16(c, char::is_whitespace) }
    fn iswdigit(c: u16) -> i32 { kind16(c, |c| c.is_ascii_digit()) }
    fn iswalnum(c: u16) -> i32 { kind16(c, char::is_alphanumeric) }
    fn iswprint(c: u16) -> i32 { kind16(c, |c| !c.is_control()) }
    fn setlocale(c: i32, n: *const u8) -> *const u8 { c"C".as_ptr() as _ }
    fn _wsetlocale(c: i32, n: *const u16) -> *const u16 { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| keep_w("C") as usize) as _ }
    fn localeconv() -> usize { crate::crt_more::numbers() }
    fn ___lc_codepage_func() -> u32 { 65001 }
    fn ___mb_cur_max_func() -> i32 { 4 }
    fn __pctype_func() -> usize { static P: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); *P.get_or_init(|| { let mut t = vec![0u16; 257]; for c in 0..128u16 { let b = c as u8; t[c as usize + 1] = (b.is_ascii_uppercase() as u16) | (b.is_ascii_lowercase() as u16) << 1 | (b.is_ascii_digit() as u16) << 2 | (b.is_ascii_whitespace() as u16) << 3 | (b.is_ascii_punctuation() as u16) << 4 | (b.is_ascii_control() as u16) << 5 | ((b == b' ') as u16) << 6 | (b.is_ascii_hexdigit() as u16) << 7 | (b.is_ascii_alphabetic() as u16) << 8; } Box::leak(t.into_boxed_slice()).as_ptr() as usize + 2 }) }
    fn mbstowcs(to: *mut u16, from: *const u8, n: usize) -> usize { let v = w(&narrow(from)); if to.is_null() { return v.len() } let m = v.len().min(n); std::ptr::copy_nonoverlapping(v.as_ptr(), to, m); if m < n { *to.add(m) = 0; } m }
    fn wcstombs(to: *mut u8, from: *const u16, n: usize) -> usize { let v = wide(from).into_bytes(); if to.is_null() { return v.len() } let m = v.len().min(n); std::ptr::copy_nonoverlapping(v.as_ptr(), to, m); if m < n { *to.add(m) = 0; } m }

    fn __iob_func() -> usize { three() }
    fn __acrt_iob_func(n: u32) -> usize { std_stream(n as usize) }
    fn fopen(n: *const u8, m: *const u8) -> usize { open_stream(&narrow(n), &narrow(m)) }
    fn _wfopen(n: *const u16, m: *const u16) -> usize { open_stream(&wide(n), &wide(m)) }
    fn fopen_s(f: *mut usize, n: *const u8, m: *const u8) -> i32 { *f = open_stream(&narrow(n), &narrow(m)); if *f == 0 { *errno_at() } else { 0 } }
    fn _wfopen_s(f: *mut usize, n: *const u16, m: *const u16) -> i32 { *f = open_stream(&wide(n), &wide(m)); if *f == 0 { *errno_at() } else { 0 } }
    fn tmpfile() -> usize { let fd = libc::memfd_create(c"tmp".as_ptr(), libc::MFD_CLOEXEC); if fd < 0 { 0 } else { add(new_stream(fds::add(k32::add(k32::Thing::File(crate::file::Open::of(File::from_raw_fd(fd), Default::default()))), false), false, false)) } }
    fn fclose(f: usize) -> i32 { streams(|s| match s.iter().position(|x| x.0 == f) { Some(i) => { let r = s[i].1.flush(); if i > 2 { let x = s.swap_remove(i); fds::close(x.1.fd); } if r { 0 } else { -1 } } None => -1 }) }
    fn fflush(f: usize) -> i32 { if f == 0 { flush_all(); return 0 } on(f, -1, |s| if s.flush() { 0 } else { -1 }) }
    fn fwrite(p: *const u8, size: usize, n: usize, f: usize) -> usize { if size * n == 0 { return 0 } let b = std::slice::from_raw_parts(p, size * n); if on(f, false, |s| s.write(b)) { n } else { 0 } }
    fn fread(p: *mut u8, size: usize, n: usize, f: usize) -> usize { if size * n == 0 { return 0 } let mut k = 0; on(f, (), |s| { if s.std { /* what was asked shows before the answer is waited for */ } while k < size * n { if !s.text && s.at < s.inp.len() { let m = (s.inp.len() - s.at).min(size * n - k); std::ptr::copy_nonoverlapping(s.inp.as_ptr().add(s.at), p.add(k), m); s.at += m; k += m; continue } match s.byte() { Some(c) => { *p.add(k) = c; k += 1; } None => break } } }); k / size }
    fn fgets(p: *mut u8, n: i32, f: usize) -> *mut u8 { if f == three() { fflush(0); } let mut k = 0; on(f, (), |s| while k + 1 < n as usize { match s.byte() { Some(c) => { *p.add(k) = c; k += 1; if c == b'\n' { break } } None => break } }); if k == 0 { return std::ptr::null_mut() } *p.add(k) = 0; p }
    fn gets_s(p: *mut u8, n: usize) -> *mut u8 { let r = fgets(p, n as i32, three()); if !r.is_null() { let l = libc::strlen(p as _); if l > 0 && *p.add(l - 1) == b'\n' { *p.add(l - 1) = 0; } } r }
    fn fgetc(f: usize) -> i32 { if f == three() { fflush(0); } on(f, -1, |s| s.byte().map_or(-1, |c| c as i32)) }
    fn getc(f: usize) -> i32 { fgetc(f) }
    fn getchar() -> i32 { fgetc(three()) }
    fn ungetc(c: i32, f: usize) -> i32 { if c < 0 { return -1 } on(f, -1, |s| { if s.at > 0 { s.at -= 1; s.inp[s.at] = c as u8; } else { s.inp.insert(0, c as u8); } s.end = false; c }) }
    fn fputc(c: i32, f: usize) -> i32 { if on(f, false, |s| s.write(&[c as u8])) { c & 255 } else { -1 } }
    fn putc(c: i32, f: usize) -> i32 { fputc(c, f) }
    fn putchar(c: i32) -> i32 { fputc(c, std_stream(1)) }
    fn fputs(t: *const u8, f: usize) -> i32 { let b = std::ffi::CStr::from_ptr(t as _).to_bytes(); if on(f, false, |s| s.write(b)) { 0 } else { -1 } }
    fn puts(t: *const u8) -> i32 { fputs(t, std_stream(1)); fputc(10, std_stream(1)) }
    fn fputws(t: *const u16, f: usize) -> i32 { let b = wide(t).into_bytes(); if on(f, false, |s| s.write(&b)) { 0 } else { -1 } }
    fn _putws(t: *const u16) -> i32 { fputws(t, std_stream(1)); fputc(10, std_stream(1)) }
    fn fputwc(c: u16, f: usize) -> i32 { let b = String::from_utf16_lossy(&[c]).into_bytes(); if on(f, false, |s| s.write(&b)) { c as i32 } else { 0xffff } }
    fn putwchar(c: u16) -> i32 { fputwc(c, std_stream(1)) }
    fn feof(f: usize) -> i32 { on(f, 0, |s| (s.end && s.at >= s.inp.len()) as i32) }
    fn ferror(f: usize) -> i32 { on(f, 0, |s| s.bad as i32) }
    fn clearerr(f: usize) { on(f, (), |s| { s.bad = false; s.end = false; }) }
    fn fseek(f: usize, by: i32, from: i32) -> i32 { seek(f, by as i64, from) }
    fn _fseeki64(f: usize, by: i64, from: i32) -> i32 { seek(f, by, from) }
    fn ftell(f: usize) -> i32 { pos(f) as i32 }
    fn _ftelli64(f: usize) -> i64 { pos(f) }
    fn fgetpos(f: usize, p: *mut i64) -> i32 { *p = pos(f); 0 }
    fn fsetpos(f: usize, p: *const i64) -> i32 { seek(f, *p, 0) }
    fn rewind(f: usize) { seek(f, 0, 0); clearerr(f) }
    fn setvbuf(f: usize, b: usize, m: i32, n: usize) -> i32 { on(f, (), |s| s.one = m == 4); 0 }
    fn setbuf(f: usize, b: usize) { on(f, (), |s| s.one = b == 0); }
    fn remove(n: *const u8) -> i32 { kept(std::fs::remove_file(path::real(&narrow(n)))) }
    fn _unlink(n: *const u8) -> i32 { kept(std::fs::remove_file(path::real(&narrow(n)))) }
    fn _wremove(n: *const u16) -> i32 { kept(std::fs::remove_file(path::real(&wide(n)))) }
    fn rename(a: *const u8, b: *const u8) -> i32 { let (a, b) = (path::real(&narrow(a)), path::real(&narrow(b))); if b.exists() { set_errno(libc::EEXIST); return -1 } kept(std::fs::rename(a, b)) }
    fn _access(n: *const u8, m: i32) -> i32 { let p = path::real(&narrow(n)); kept(std::fs::metadata(&p).and_then(|i| if m & 2 != 0 && i.permissions().readonly() { Err(std::io::Error::from_raw_os_error(libc::EACCES)) } else { Ok(()) })) }
    fn _waccess(n: *const u16, m: i32) -> i32 { kept(std::fs::metadata(path::real(&wide(n))).map(|_| ())) }
    fn _mkdir(n: *const u8) -> i32 { kept(std::fs::create_dir(path::real(&narrow(n)))) }
    fn _wmkdir(n: *const u16) -> i32 { kept(std::fs::create_dir(path::real(&wide(n)))) }
    fn _rmdir(n: *const u8) -> i32 { kept(std::fs::remove_dir(path::real(&narrow(n)))) }
    fn _chdir(n: *const u8) -> i32 { kept(std::env::set_current_dir(path::real(&narrow(n)))) }
    fn _getcwd(p: *mut u8, n: i32) -> *mut u8 { let h = path::here(); if p.is_null() { return libc::strdup(keep_c(&h).as_ptr()) as _ } if h.len() >= n as usize { set_errno(34); return std::ptr::null_mut() } put(h.as_bytes(), p, n as usize); p }
    fn _stat64(n: *const u8, to: *mut u8) -> i32 { stat(&path::real(&narrow(n)), to, true) }
    fn _stat64i32(n: *const u8, to: *mut u8) -> i32 { stat(&path::real(&narrow(n)), to, false) }
    fn _wstat64(n: *const u16, to: *mut u8) -> i32 { stat(&path::real(&wide(n)), to, true) }
    fn _wstat64i32(n: *const u16, to: *mut u8) -> i32 { stat(&path::real(&wide(n)), to, false) }
    fn _fileno(f: usize) -> i32 { on(f, -1, |s| s.fd) }
    fn perror(t: *const u8) { let e = narrow(libc::strerror(*errno_at()) as _); say(std_stream(2), format!("{}: {e}\n", narrow(t)).into_bytes()); }
    fn system(c: *const u8) -> i32 { if c.is_null() { return 1 } spawned(&narrow(c)) }
    fn _wsystem(c: *const u16) -> i32 { if c.is_null() { return 1 } spawned(&wide(c)) }

    fn vprintf(f: Text, a: Args) -> i32 { say(std_stream(1), fmt::format(&a8(f), a, false)) }
    fn vfprintf(s: usize, f: Text, a: Args) -> i32 { say(s, fmt::format(&a8(f), a, false)) }
    fn vsprintf(to: Text, f: Text, a: Args) -> i32 { into8(to, usize::MAX >> 1, &fmt::format(&a8(f), a, false), false) }
    fn _vsnprintf(to: Text, n: usize, f: Text, a: Args) -> i32 { into8(to, n, &fmt::format(&a8(f), a, false), true) }
    fn vsnprintf(to: Text, n: usize, f: Text, a: Args) -> i32 { into8(to, n, &fmt::format(&a8(f), a, false), false) }
    fn _vscprintf(f: Text, a: Args) -> i32 { fmt::format(&a8(f), a, false).len() as i32 }
    fn vfwprintf(s: usize, f: Text, a: Args) -> i32 { say(s, fmt::format(&a16(f), a, true)) }
    fn _vsnwprintf(to: Text, n: usize, f: Text, a: Args) -> i32 { into16(to, n, &fmt::format(&a16(f), a, true), true) }
    fn __stdio_common_vfprintf(o: u64, s: usize, f: Text, l: usize, a: Args) -> i32 { say(s, fmt::format(&a8(f), a, false)) }
    fn __stdio_common_vfwprintf(o: u64, s: usize, f: Text, l: usize, a: Args) -> i32 { say(s, fmt::format(&a16(f), a, true)) }
    fn __stdio_common_vsprintf(o: u64, to: Text, n: usize, f: Text, l: usize, a: Args) -> i32 { let b = fmt::format(&a8(f), a, false); let r = into8(to, n, &b, o & 1 != 0); if o & 2 == 0 && o & 1 == 0 && b.len() >= n && n != 0 { -1 } else { r } }
    fn __stdio_common_vsprintf_s(o: u64, to: Text, n: usize, f: Text, l: usize, a: Args) -> i32 { let b = fmt::format(&a8(f), a, false); if b.len() >= n { *(to as *mut u8) = 0; return -1 } into8(to, n, &b, false) }
    fn __stdio_common_vsnprintf_s(o: u64, to: Text, n: usize, most: usize, f: Text, l: usize, a: Args) -> i32 { let b = fmt::format(&a8(f), a, false); let r = into8(to, n.min(most.saturating_add(1)), &b, false); if b.len() > most || b.len() >= n { -1 } else { r } }
    fn __stdio_common_vswprintf(o: u64, to: Text, n: usize, f: Text, l: usize, a: Args) -> i32 { let b = fmt::format(&a16(f), a, true); let r = into16(to, n, &b, o & 1 != 0); if o & 2 == 0 && n != 0 && r as usize >= n { -1 } else { r } }
    fn __stdio_common_vswprintf_s(o: u64, to: Text, n: usize, f: Text, l: usize, a: Args) -> i32 { let r = into16(to, n, &fmt::format(&a16(f), a, true), false); if r as usize >= n { -1 } else { r } }
    fn __stdio_common_vsnwprintf_s(o: u64, to: Text, n: usize, most: usize, f: Text, l: usize, a: Args) -> i32 { let b = fmt::format(&a16(f), a, true); let n = n.min(most.saturating_add(1)); let r = into16(to, n, &b, false); if r as usize >= n { -1 } else { r } }
    fn __stdio_common_vsscanf(o: u64, t: *const u8, n: usize, f: *const u8, l: usize, a: Args) -> i32 { scan(&narrow(t), &narrow(f), a) }
    fn __stdio_common_vfscanf(o: u64, s: usize, f: *const u8, l: usize, a: Args) -> i32 { fflush(0); scan_line(s, &narrow(f), a) }

    fn time(p: *mut i64) -> i64 { let t = libc::time(std::ptr::null_mut()); if !p.is_null() { *p = t; } t }
    fn _time64(p: *mut i64) -> i64 { time(p) }
    fn _time32(p: *mut i32) -> i32 { let t = libc::time(std::ptr::null_mut()) as i32; if !p.is_null() { *p = t; } t }
    fn clock() -> i32 { { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t); (t.tv_sec * 1000 + t.tv_nsec / 1_000_000) as i32 } }
    fn difftime(a: i64, b: i64) -> f64 { (a - b) as f64 }
    fn _difftime64(a: i64, b: i64) -> f64 { (a - b) as f64 }
    fn localtime(t: *const i64) -> *mut u8 { tm(*t, true, my_tm()); my_tm() }
    fn _localtime64(t: *const i64) -> *mut u8 { localtime(t) }
    fn _localtime64_s(to: *mut u8, t: *const i64) -> i32 { tm(*t, true, to); 0 }
    fn gmtime(t: *const i64) -> *mut u8 { tm(*t, false, my_tm()); my_tm() }
    fn _gmtime64(t: *const i64) -> *mut u8 { gmtime(t) }
    fn _gmtime64_s(to: *mut u8, t: *const i64) -> i32 { tm(*t, false, to); 0 }
    fn mktime(p: *mut u8) -> i64 { let mut m = from_tm(p); let t = libc::mktime(&mut m); std::ptr::copy_nonoverlapping(&m as *const _ as *const u8, p, TM); t }
    fn _mktime64(p: *mut u8) -> i64 { mktime(p) }
    fn strftime(to: usize, n: usize, f: usize, p: *const u8) -> usize { let m = from_tm(p); libc::strftime(to as _, n, f as _, &m) }
    fn asctime(p: *const u8) -> usize { let m = from_tm(p); let b = libc::malloc(32); libc::asctime_r(&m, b as _) as usize }
    fn ctime(t: *const i64) -> usize { asctime(localtime(t)) }
    fn _ctime64(t: *const i64) -> usize { ctime(t) }
    fn _tzset() { }

    fn getenv(k: *const u8) -> *const u8 { static SAID: Mutex<Vec<(String, String, usize)>> = Mutex::new(Vec::new()); let k = narrow(k); let Some(v) = k32::env_get(&k) else { return std::ptr::null() }; let mut s = SAID.lock().unwrap(); if let Some(x) = s.iter().find(|x| x.0 == k && x.1 == v) { return x.2 as _ } let p = keep_a(&v); s.push((k, v, p as usize)); p }
    fn _wgetenv(k: *const u16) -> *const u16 { k32::env_get(&wide(k)).map_or(std::ptr::null(), |v| keep_w(&v) as _) }
    fn _putenv(t: *const u8) -> i32 { let t = narrow(t); match t.split_once('=') { Some((k, v)) => { put_env(k, (!v.is_empty()).then(|| v.to_string())); 0 } None => -1 } }
    fn _putenv_s(k: *const u8, v: *const u8) -> i32 { let v = narrow(v); put_env(&narrow(k), (!v.is_empty()).then_some(v)); 0 }

    fn _hypot(x: f64, y: f64) -> f64 { super::m::hypot(x, y) }
    fn _copysign(x: f64, y: f64) -> f64 { super::m::copysign(x, y) }
    fn sinf(x: f32) -> f32 { mf::sinf(x) }
    fn cosf(x: f32) -> f32 { mf::cosf(x) }
    fn tanf(x: f32) -> f32 { mf::tanf(x) }
    fn sqrtf(x: f32) -> f32 { mf::sqrtf(x) }
    fn floorf(x: f32) -> f32 { mf::floorf(x) }
    fn ceilf(x: f32) -> f32 { mf::ceilf(x) }
    fn roundf(x: f32) -> f32 { mf::roundf(x) }
    fn expf(x: f32) -> f32 { mf::expf(x) }
    fn logf(x: f32) -> f32 { mf::logf(x) }
    fn powf(x: f32, y: f32) -> f32 { mf::powf(x, y) }
    fn fmodf(x: f32, y: f32) -> f32 { mf::fmodf(x, y) }
    fn atan2f(x: f32, y: f32) -> f32 { mf::atan2f(x, y) }
    fn ldexp(x: f64, n: i32) -> f64 { x * 2f64.powi(n) }
    fn frexp(x: f64, e: *mut i32) -> f64 { if x == 0.0 || !x.is_finite() { *e = 0; return x } let b = x.to_bits(); let k = (b >> 52 & 0x7ff) as i32; if k == 0 { let r = frexp(x * 2f64.powi(64), e); *e -= 64; return r } *e = k - 1022; f64::from_bits(b & !(0x7ff << 52) | 1022 << 52) }
    fn modf(x: f64, i: *mut f64) -> f64 { *i = x.trunc(); x - x.trunc() }
    fn lround(x: f64) -> i32 { x.round() as i32 }
    fn llround(x: f64) -> i64 { x.round() as i64 }
    fn _isnan(x: f64) -> i32 { x.is_nan() as i32 }
    fn _finite(x: f64) -> i32 { x.is_finite() as i32 }
    fn _dclass(x: f64) -> i32 { match x.classify() { std::num::FpCategory::Nan => 2, std::num::FpCategory::Infinite => 1, std::num::FpCategory::Zero => 0, std::num::FpCategory::Subnormal => -2, _ => -1 } }
    fn _controlfp(a: u32, b: u32) -> u32 { 0x9001f }
    fn _controlfp_s(p: *mut u32, a: u32, b: u32) -> i32 { if !p.is_null() { *p = 0x9001f; } 0 }
    fn _fpreset() {}
    fn _clearfp() -> u32 { 0 }
    }
}
