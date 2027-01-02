//! The numbers the C library gives files (0, 1, 2, …): a list of its own, each standing for a handle. And starting programs with them.

use std::sync::Mutex;

use crate::{crt::{self, set_errno}, file, k32::{self, Thing}, path, run, win::*};

struct Fd { h: Handle, text: bool }
static ALL: Mutex<Vec<Option<Fd>>> = Mutex::new(Vec::new());
fn all<T>(f: impl FnOnce(&mut Vec<Option<Fd>>) -> T) -> T { let mut a = ALL.lock().unwrap(); if a.is_empty() { a.extend([4, 8, 12].map(|h| Some(Fd { h, text: true }))); given(&mut a); } f(&mut a) }

/// A program that's started by the library's own functions has the same numbers for the same files: said as "number:handle:text" in its surroundings.
pub const FDS: &str = "BRACKHORN_FDS";
thread_local! { static SPAWNS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// What's said to the next one, when it's the library that starts it.
pub fn for_next() -> Option<String> { SPAWNS.with(|s| s.get()).then(|| all(|a| a.iter().enumerate().skip(3).filter_map(|(i, f)| f.as_ref().filter(|f| k32::is_left(f.h)).map(|f| format!("{i}:{}:{}", f.h, f.text as u8))).collect::<Vec<_>>().join(","))) }
fn given(a: &mut Vec<Option<Fd>>) {
    for l in std::env::var(FDS).unwrap_or_default().split(',') {
        let n: Vec<usize> = l.split(':').filter_map(|n| n.parse().ok()).collect();
        let [i, h, text] = n[..] else { continue };
        if !(3..8192).contains(&i) || k32::get(h).is_none() { continue }
        while a.len() <= i { a.push(None); }
        a[i] = Some(Fd { h, text: text != 0 });
    }
}

pub fn handle(n: i32) -> Option<Handle> { all(|a| a.get(n as usize)?.as_ref().map(|f| f.h)) }
fn is_text(n: i32) -> bool { n > 2 && all(|a| a.get(n as usize).and_then(Option::as_ref).is_some_and(|f| f.text)) }
pub fn add(h: Handle, text: bool) -> i32 { all(|a| { let f = Some(Fd { h, text }); match a.iter().position(Option::is_none) { Some(i) => { a[i] = f; i as i32 } None => { a.push(f); a.len() as i32 - 1 } } }) }
pub fn screen(n: i32) -> bool { handle(n).and_then(k32::get).is_some_and(|t| matches!(&*t, Thing::File(f) if f.screen())) }
fn number(e: u32) -> i32 { match e { err::NOT_FOUND | err::PATH => libc::ENOENT, err::DENIED | err::SHARING => libc::EACCES, err::HANDLE => libc::EBADF, err::PIPE => libc::EPIPE, err::FULL => libc::ENOSPC, err::EXISTS | err::ALREADY => libc::EEXIST, err::MEMORY => libc::ENOMEM, 232 => libc::EAGAIN, _ => libc::EINVAL } }
fn wrong<T>(e: u32) -> Result<T, i32> { set_errno(number(e)); Err(number(e)) }

/// Some of it, as it is. The end of a pipe is an end like any other.
pub fn take(n: i32, b: &mut [u8]) -> Result<usize, i32> { let Some(h) = handle(n) else { return wrong(err::HANDLE) }; match unsafe { file::read(h, b.as_mut_ptr(), b.len(), std::ptr::null_mut()) } { Ok(k) => Ok(k), Err(err::PIPE) => Ok(0), Err(crate::facts::ERROR_MORE_DATA) => Ok(b.len()), Err(e) => wrong(e) } }
pub fn put(n: i32, b: &[u8]) -> Result<usize, i32> { let Some(h) = handle(n) else { return wrong(err::HANDLE) }; unsafe { file::write(h, b.as_ptr(), b.len(), std::ptr::null_mut()) }.or_else(wrong) }
pub fn seek(n: i32, by: i64, from: i32) -> Result<i64, i32> { let Some(h) = handle(n) else { return wrong(err::HANDLE) }; let mut to = 0; if unsafe { file::SetFilePointerEx(h, by, &mut to, from as u32) } != 0 { Ok(to) } else { set_errno(libc::ESPIPE); Err(libc::ESPIPE) } }
pub fn close(n: i32) -> i32 { let Some(f) = all(|a| a.get_mut(n as usize).and_then(Option::take)) else { set_errno(libc::EBADF); return -1 }; if (0..3).contains(&n) && file::three()[n as usize] == f.h { file::set_three(n as usize, 0); } k32::close(f.h); 0 }

/// _open's own way to say how: 1 writes, 2 both, 8 at the end, 0x100 makes it, 0x200 empties it, 0x400 only when it's new, 0x8000 as it is.
/// Whether the lines of a file end as texts do: as it's said (0x4000, 0x8000), or else the way the program wants it for all (_fmode).
pub fn as_text(how: i32) -> bool { match how & 0xc000 { 0x8000 => false, 0x4000 => true, _ => crt::other("_fmode").is_none_or(|p| unsafe { *(p as *const i32) } & 0x8000 == 0) } }
pub fn open(name: &str, how: i32) -> i32 {
    let (at_end, writes) = (how & 8 != 0, how & 3 != 0);
    let access = if how & 1 == 0 { 0x8000_0000 } else { 0 } | if at_end && writes { 4 } else if writes { 0x4000_0000 } else { 0 };
    let make = match how & 0x700 { m if m & 0x500 == 0x500 => 1, 0x300 => 2, 0x100 => 4, 0x200 => 5, _ => 3 };
    let h = file::open(name, access, make, if how & 0x40 != 0 { 0x0400_0000 } else { 0 });
    if h == BAD { set_errno(number(last_error())); return -1 }
    k32::leave_to(h, how & 0x80 == 0);
    add(h, as_text(how))
}
unsafe fn dup(a: i32, b: Option<i32>) -> i32 {
    let Some((h, text)) = all(|l| l.get(a as usize)?.as_ref().map(|f| (f.h, f.text))) else { set_errno(libc::EBADF); return -1 };
    if b == Some(a) { return 0 }
    let Some(t) = k32::get(h) else { set_errno(libc::EBADF); return -1 };
    let new = k32::give(t);
    k32::leave_to(new, true);
    let Some(b) = b else { return add(new, text) };
    if !(0..8192).contains(&b) { k32::close(new); set_errno(libc::EBADF); return -1 }
    if handle(b).is_some() { close(b); }
    all(|l| { while l.len() <= b as usize { l.push(None); } l[b as usize] = Some(Fd { h: new, text }); });
    // (the program's own three are what Windows says they are, too: a program that's started next gets them)
    if b < 3 { file::set_three(b as usize, new); }
    0
}
unsafe fn read(n: i32, p: *mut u8, k: usize) -> i32 {
    let b = std::slice::from_raw_parts_mut(p, k);
    let Ok(mut had) = take(n, b) else { return -1 };
    // (a text file's line ends are one character for the program)
    while is_text(n) && had > 0 {
        let mut one = [0u8];
        if b[had - 1] == b'\r' && had < k && take(n, &mut one) == Ok(1) { b[had] = one[0]; had += 1; }
        let mut to = 0;
        for i in 0..had { if b[i] == b'\r' && i + 1 < had && b[i + 1] == b'\n' { continue } b[to] = b[i]; to += 1; }
        had = to;
        break;
    }
    had as i32
}
unsafe fn write(n: i32, p: *const u8, k: usize) -> i32 {
    let b = std::slice::from_raw_parts(p, k);
    let r = if is_text(n) { let mut v = Vec::with_capacity(k + k / 16); for c in b { if *c == b'\n' { v.push(b'\r'); } v.push(*c); } put(n, &v) } else { put(n, b) };
    if r.is_ok() { k as i32 } else { -1 }
}
pub fn raw(n: i32) -> Option<std::path::PathBuf> { use std::os::fd::AsRawFd; match &*handle(n).and_then(k32::get)? { Thing::File(f) => Some(format!("/proc/self/fd/{}", f.file.as_raw_fd()).into()), _ => None } }
unsafe fn fstat(n: i32, to: *mut u8, big: bool) -> i32 { match raw(n) { Some(p) => crt::stat(&p, to, big), None => { set_errno(libc::EBADF); -1 } } }

// ---- other programs
unsafe fn list(p: usize) -> Vec<String> { let long = if crate::old::on() { 4 } else { 8 }; let at = |i: usize| { let q = p + i * long; if long == 4 { *(q as *const u32) as usize } else { *(q as *const usize) } }; if p == 0 { return Vec::new() } (0..).map(at).take_while(|t| *t != 0).map(|t| narrow(t as _)).collect() }
unsafe fn wide_list(p: usize) -> Vec<String> { let long = if crate::old::on() { 4 } else { 8 }; let at = |i: usize| { let q = p + i * long; if long == 4 { *(q as *const u32) as usize } else { *(q as *const usize) } }; if p == 0 { return Vec::new() } (0..).map(at).take_while(|a| *a != 0).map(|a| wide(a as *const u16)).collect() }
/// A program without a folder in its name is looked for along PATH.
fn along(name: &str) -> String {
    if name.contains(['\\', '/', ':']) { return name.into() }
    for d in std::iter::once(".".to_string()).chain(k32::env_get("PATH").unwrap_or_default().split(';').map(String::from)) { for e in ["", ".exe"] { let n = format!("{d}\\{name}{e}"); if path::real(&n).is_file() { return n } } }
    name.into()
}
unsafe fn spawn(mode: i32, name: &str, args: Vec<String>, env: Option<Vec<String>>) -> isize {
    crt::flush_all();
    // (the library joins them as they are: who starts a program has put the quotes)
    let mut line = args.join(" ").into_bytes();
    line.push(0);
    let mut block: Vec<u8> = env.iter().flatten().flat_map(|e| { let mut b = e.clone().into_bytes(); b.push(0); b }).collect();
    block.push(0);
    let mut app = name.as_bytes().to_vec();
    app.push(0);
    let si = [0u8; 104];
    let mut pi = [0usize; 3];
    SPAWNS.with(|s| s.set(true));
    let r = k32::CreateProcessA(app.as_ptr(), line.as_ptr(), 0, 0, 1, 0, if env.is_some() { block.as_ptr() } else { std::ptr::null() }, std::ptr::null(), si.as_ptr(), pi.as_mut_ptr());
    SPAWNS.with(|s| s.set(false));
    if r == 0 { set_errno(number(last_error())); return -1 }
    k32::close(pi[1]);
    match mode { 1 | 3 => pi[0] as isize, 4 => { k32::close(pi[0]); 0 } _ => { let mut c = 0; crate::sync::wait(&[pi[0]], false, u32::MAX); k32::GetExitCodeProcess(pi[0], &mut c); k32::close(pi[0]); if mode == 2 { run::end(c) } c as i32 as isize } }
}

/// `system`: a line for the command prompt, and what it ended with.
pub unsafe fn shell(line: &str) -> i32 { spawn(0, crate::cmd::PLACE, vec![format!("{} /c {line}", crate::cmd::PLACE)], None) as i32 }

/// Programs that are read from or written to like a file (_popen), until they're closed.
static OTHERS: Mutex<Vec<(usize, Handle)>> = Mutex::new(Vec::new());
unsafe fn popen(line: &str, mode: &str) -> usize {
    let reads = match mode.trim_start().chars().next() { Some('r') => true, Some('w') => false, _ => { set_errno(libc::EINVAL); return 0 } };
    crt::flush_all();
    let (mut r, mut wr) = (0, 0);
    if file::CreatePipe(&mut r, &mut wr, 0, 0) == 0 { set_errno(libc::EMFILE); return 0 }
    let (ours, theirs) = if reads { (r, wr) } else { (wr, r) };
    let mut std = file::three();
    std[reads as usize] = theirs;
    // (STARTUPINFO as our own 64 bit one has it: with its own three files)
    let mut si = [0u64; 13];
    (&raw mut si as *mut u8).add(60).cast::<u32>().write_unaligned(0x100);
    for (i, h) in std.iter().enumerate() { si[10 + i] = *h as u64; }
    let ended = |t: &str| -> Vec<u16> { w(t).into_iter().chain([0]).collect() };
    let (app, line) = (ended(crate::cmd::PLACE), ended(&format!("{} /c {line}", crate::cmd::PLACE)));
    let mut pi = [0usize; 3];
    let ok = k32::CreateProcessW(app.as_ptr(), line.as_ptr(), 0, 0, 0, 0, std::ptr::null(), std::ptr::null(), si.as_ptr() as _, pi.as_mut_ptr());
    k32::close(theirs);
    if ok == 0 { k32::close(ours); set_errno(number(last_error())); return 0 }
    k32::close(pi[1]);
    let f = crt::of_fd(add(ours, as_text(0)), mode);
    OTHERS.lock().unwrap().push((f, pi[0]));
    f
}

pub unsafe fn listed(mode: i32, name: usize, args: usize, look: bool) -> isize { let n = narrow(name as _); spawn(mode, &if look { along(&n) } else { n }, list(args), None) }

win! {
    fn _set_fmode(m: i32) -> i32 { *(crt::other("_fmode").unwrap_or(0) as *mut i32) = m; 0 }
    fn _get_fmode(p: *mut i32) -> i32 { *p = *(crt::other("_fmode").unwrap_or(0) as *const i32); 0 }
    fn _isatty(n: i32) -> i32 { if handle(n).is_none() { set_errno(libc::EBADF); } if screen(n) { 64 } else { 0 } }
    fn _setmode(n: i32, m: i32) -> i32 { let text = m & 0x8000 == 0; let Some(was) = all(|a| a.get_mut(n as usize)?.as_mut().map(|f| std::mem::replace(&mut f.text, text))) else { set_errno(libc::EBADF); return -1 }; crt::text(n, text); if was { 0x4000 } else { 0x8000 } }
    fn _get_osfhandle(n: i32) -> isize { match handle(n) { Some(h) => h as isize, None => { set_errno(libc::EBADF); -1 } } }
    fn _open_osfhandle(h: Handle, how: i32) -> i32 { if k32::get(h).is_none() { set_errno(libc::EBADF); return -1 } add(h, how & 0x4000 != 0) }
    fn _write(n: i32, p: *const u8, k: u32) -> i32 { write(n, p, k as usize) }
    fn _read(n: i32, p: *mut u8, k: u32) -> i32 { read(n, p, k as usize) }
    fn _close(n: i32) -> i32 { close(n) }
    fn _open(n: *const u8, how: i32, mode: i32) -> i32 { open(&narrow(n), how) }
    fn _wopen(n: *const u16, how: i32, mode: i32) -> i32 { open(&wide(n), how) }
    fn _sopen(n: *const u8, how: i32, share: i32, mode: i32) -> i32 { open(&narrow(n), how) }
    fn _wsopen(n: *const u16, how: i32, share: i32, mode: i32) -> i32 { open(&wide(n), how) }
    fn _sopen_s(to: *mut i32, n: *const u8, how: i32, share: i32, mode: i32) -> i32 { *to = open(&narrow(n), how); if *to < 0 { *crt::errno_at() } else { 0 } }
    fn _wsopen_s(to: *mut i32, n: *const u16, how: i32, share: i32, mode: i32) -> i32 { *to = open(&wide(n), how); if *to < 0 { *crt::errno_at() } else { 0 } }
    fn _creat(n: *const u8, mode: i32) -> i32 { open(&narrow(n), 0x301) }
    fn _dup(n: i32) -> i32 { dup(n, None) }
    fn _dup2(a: i32, b: i32) -> i32 { dup(a, Some(b)) }
    fn _pipe(to: *mut i32, size: u32, how: i32) -> i32 { let (mut r, mut w) = (0, 0); if file::CreatePipe(&mut r, &mut w, 0, size) == 0 { set_errno(libc::EMFILE); return -1 } for h in [r, w] { k32::leave_to(h, how & 0x80 == 0); } *to = add(r, as_text(how)); *to.add(1) = add(w, as_text(how)); 0 }
    fn _lseeki64(n: i32, by: i64, from: i32) -> i64 { seek(n, by, from).unwrap_or(-1) }
    fn _lseek(n: i32, by: i32, from: i32) -> i32 { seek(n, by as i64, from).unwrap_or(-1) as i32 }
    fn _telli64(n: i32) -> i64 { seek(n, 0, 1).unwrap_or(-1) }
    fn _tell(n: i32) -> i32 { seek(n, 0, 1).unwrap_or(-1) as i32 }
    fn _filelengthi64(n: i32) -> i64 { raw(n).and_then(|p| std::fs::metadata(p).ok()).map_or(-1, |m| m.len() as i64) }
    fn _filelength(n: i32) -> i32 { _filelengthi64(n) as i32 }
    fn _eof(n: i32) -> i32 { match seek(n, 0, 1) { Ok(p) => (p >= _filelengthi64(n)) as i32, Err(_) => -1 } }
    fn _chsize_s(n: i32, size: i64) -> i32 { let Some(h) = handle(n) else { return libc::EBADF }; file::with(h, libc::EBADF, |f| match f.file.set_len(size as u64) { Ok(()) => 0, Err(e) => e.raw_os_error().unwrap_or(libc::EINVAL) }) }
    fn _chsize(n: i32, size: i32) -> i32 { match _chsize_s(n, size as i64) { 0 => 0, e => { set_errno(e); -1 } } }
    fn _commit(n: i32) -> i32 { match handle(n) { Some(h) => { file::FlushFileBuffers(h); 0 } None => { set_errno(libc::EBADF); -1 } } }
    fn _fstat64(n: i32, to: *mut u8) -> i32 { fstat(n, to, true) }
    fn _fstat64i32(n: i32, to: *mut u8) -> i32 { fstat(n, to, false) }
    fn _fstati64(n: i32, to: *mut u8) -> i32 { fstat(n, to, true) }
    fn _popen(line: *const u8, mode: *const u8) -> usize { popen(&narrow(line), &narrow(mode)) }
    fn _wpopen(line: *const u16, mode: *const u16) -> usize { popen(&wide(line), &wide(mode)) }
    fn _pclose(f: usize) -> i32 {
        let p = { let mut o = OTHERS.lock().unwrap(); o.iter().position(|x| x.0 == f).map(|i| o.swap_remove(i).1) };
        let Some(p) = p else { set_errno(libc::EBADF); return -1 };
        // (closed first: one that reads from us ends when there's no more to come)
        crt::fclose(f);
        let mut c = 0;
        crate::sync::wait(&[p], false, u32::MAX);
        k32::GetExitCodeProcess(p, &mut c);
        k32::close(p);
        c as i32
    }
    fn _fdopen(n: i32, m: *const u8) -> usize { crt::of_fd(n, &narrow(m)) }
    fn _wfdopen(n: i32, m: *const u16) -> usize { crt::of_fd(n, &wide(m)) }
    fn _filbuf(f: usize) -> i32 { crt::fgetc(f) }
    fn _flsbuf(c: i32, f: usize) -> i32 { crt::fputc(c, f) }
    fn _umask(m: i32) -> i32 { static M: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0); M.swap(m, std::sync::atomic::Ordering::SeqCst) }
    fn _chmod(n: *const u8, m: i32) -> i32 { if file::SetFileAttributesA(n, if m & 0x80 == 0 { 1 } else { 0 }) != 0 { 0 } else { set_errno(number(last_error())); -1 } }
    fn _wchmod(n: *const u16, m: i32) -> i32 { if file::SetFileAttributesW(n, if m & 0x80 == 0 { 1 } else { 0 }) != 0 { 0 } else { set_errno(number(last_error())); -1 } }

    fn _spawnve(mode: i32, n: *const u8, a: usize, e: usize) -> isize { spawn(mode, &narrow(n), list(a), (e != 0).then(|| list(e))) }
    fn _spawnv(mode: i32, n: *const u8, a: usize) -> isize { spawn(mode, &narrow(n), list(a), None) }
    fn _spawnvp(mode: i32, n: *const u8, a: usize) -> isize { spawn(mode, &along(&narrow(n)), list(a), None) }
    fn _spawnvpe(mode: i32, n: *const u8, a: usize, e: usize) -> isize { spawn(mode, &along(&narrow(n)), list(a), (e != 0).then(|| list(e))) }
    fn _wspawnve(mode: i32, n: *const u16, a: usize, e: usize) -> isize { spawn(mode, &wide(n), wide_list(a), (e != 0).then(|| wide_list(e))) }
    fn _wspawnv(mode: i32, n: *const u16, a: usize) -> isize { spawn(mode, &wide(n), wide_list(a), None) }
    fn _wspawnvp(mode: i32, n: *const u16, a: usize) -> isize { spawn(mode, &along(&wide(n)), wide_list(a), None) }
    fn _wspawnvpe(mode: i32, n: *const u16, a: usize, e: usize) -> isize { spawn(mode, &along(&wide(n)), wide_list(a), (e != 0).then(|| wide_list(e))) }
    fn _execv(n: *const u8, a: usize) -> isize { spawn(2, &narrow(n), list(a), None) }
    fn _execvp(n: *const u8, a: usize) -> isize { spawn(2, &along(&narrow(n)), list(a), None) }
    fn _cwait(to: *mut i32, h: Handle, x: i32) -> isize { if crate::sync::wait(&[h], false, u32::MAX) != 0 { set_errno(libc::ECHILD); return -1 } let mut c = 0; k32::GetExitCodeProcess(h, &mut c); if !to.is_null() { *to = c as i32; } k32::close(h); h as isize }
}
