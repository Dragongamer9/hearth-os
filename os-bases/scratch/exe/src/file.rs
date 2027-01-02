//! Files and folders.

use std::{fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, os::{fd::{AsRawFd, FromRawFd, RawFd}, unix::fs::{FileExt, MetadataExt, PermissionsExt}}, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

use crate::{k32::{self, filetime, from_filetime, Thing}, path, win::*};

pub struct Open { pub file: File, pub path: PathBuf, append: bool, gone_after: bool }
impl Open { pub fn screen(&self) -> bool { unsafe { libc::isatty(self.file.as_raw_fd()) == 1 } } }
impl Drop for Open { fn drop(&mut self) { if self.gone_after { let _ = fs::remove_file(&self.path); } } }
pub struct Find { all: Vec<(String, PathBuf)>, at: usize }
pub struct Map { file: Option<File>, size: u64, prot: u32 }

pub fn standard() -> [Open; 3] { [0, 1, 2].map(|n| Open { file: unsafe { File::from_raw_fd(libc::fcntl(n, libc::F_DUPFD_CLOEXEC, 10).max(0)) }, path: PathBuf::new(), append: false, gone_after: false }) }

/// The open file, for as long as it's looked at.
fn with<T>(h: Handle, otherwise: T, f: impl FnOnce(&Open) -> T) -> T { match k32::get(h).as_deref() { Some(Thing::File(o)) => f(o), _ => { set_error(err::HANDLE); otherwise } } }

/// Something in another folder that isn't there is a different answer from a file that isn't.
fn why(p: &Path, e: &std::io::Error) -> u32 { if e.raw_os_error() == Some(libc::ENOENT) && !p.parent().is_some_and(Path::is_dir) { err::PATH } else { from_io(e) } }
fn done(p: &Path, r: std::io::Result<()>) -> i32 { match r { Ok(()) => 1, Err(e) => { set_error(why(p, &e)); 0 } } }

fn open(name: &str, access: u32, how: u32, flags: u32) -> Handle {
    let p = path::real(name);
    let (r, w) = (access & 0x8000_0000 != 0 || access & 0x1 != 0 || access & 0x1000_0000 != 0, access & 0x4000_0000 != 0 || access & 0x2 != 0 || access & 0x1000_0000 != 0);
    let append = access & 0x4 != 0 && !w;
    let mut o = OpenOptions::new();
    o.read(r || !(w || append)).write(w || append || (how == 2 || how == 5));
    match how { 1 => { o.create_new(true).write(true); } 2 => { o.create(true).truncate(true); } 3 => {} 4 => { o.create(true).write(true); } 5 => { o.truncate(true); } _ => { set_error(err::PARAMETER); return BAD } }
    let was = p.exists();
    if p.is_dir() {
        // (a folder is only opened by who says that it knows)
        if flags & 0x0200_0000 == 0 { set_error(err::DENIED); return BAD }
        o = OpenOptions::new();
        o.read(true);
    }
    match o.open(&p) {
        Ok(file) => { set_error(if was && (how == 2 || how == 4) { err::ALREADY } else { 0 }); k32::add(Thing::File(Open { file, path: p, append, gone_after: flags & 0x0400_0000 != 0 })) }
        Err(e) => { set_error(why(&p, &e)); BAD }
    }
}

fn attributes(p: &Path, m: &fs::Metadata) -> u32 {
    let mut a = if m.is_dir() { 0x10 } else { 0x20 };
    if m.permissions().mode() & 0o222 == 0 { a |= 1; }
    if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { a |= 2; }
    if fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()) { a |= 0x400; }
    a
}
fn look(p: &Path) -> Option<(fs::Metadata, u32)> { match fs::metadata(p).or_else(|_| fs::symlink_metadata(p)) { Ok(m) => { let a = attributes(p, &m); Some((m, a)) } Err(e) => { set_error(why(p, &e)); None } } }
fn times(m: &fs::Metadata) -> [u64; 3] { let t = |t: std::io::Result<SystemTime>| t.map_or(0, filetime); [m.created().or_else(|_| m.modified()).map_or(0, filetime), t(m.accessed()), t(m.modified())] }

/// Windows' * and ?: "*.*" is everything, also what has no dot.
pub fn fits(name: &str, pattern: &str) -> bool {
    fn go(n: &[char], p: &[char]) -> bool { match p.first() { None => n.is_empty(), Some('*') => (0..=n.len()).any(|i| go(&n[i..], &p[1..])), Some('?') => !n.is_empty() && go(&n[1..], &p[1..]), Some(c) => n.first() == Some(c) && go(&n[1..], &p[1..]) } }
    if pattern == "*.*" { return true }
    let (n, p): (Vec<char>, Vec<char>) = (name.to_lowercase().chars().collect(), pattern.to_lowercase().chars().collect());
    go(&n, &p)
}

/// What's found, into WIN32_FIND_DATA: the same for both kinds of letters up to the name.
unsafe fn found(to: *mut u8, name: &str, p: &Path, wide_ones: bool) {
    std::ptr::write_bytes(to, 0, if wide_ones { 592 } else { 320 });
    if let Some((m, a)) = look(p) {
        *(to as *mut u32) = a;
        for (i, t) in times(&m).into_iter().enumerate() { (to.add(4 + i * 8) as *mut u64).write_unaligned(t); }
        let n = if m.is_dir() { 0 } else { m.len() };
        *(to.add(28) as *mut u32) = (n >> 32) as u32;
        *(to.add(32) as *mut u32) = n as u32;
    }
    if wide_ones { put(&w(name), to.add(44) as *mut u16, 260); } else { put(name.as_bytes(), to.add(44), 260); }
}
unsafe fn find_first(pattern: &str, to: *mut u8, wide_ones: bool) -> Handle {
    let whole = path::whole(pattern);
    let (folder, last) = whole.rsplit_once('\\').unwrap_or((&whole, ""));
    let folder = if folder.len() == 2 { format!("{folder}\\") } else { folder.to_string() };
    let dir = path::places().real(&folder);
    let mut all: Vec<(String, PathBuf)> = match fs::read_dir(&dir) { Ok(d) => d.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).filter(|e| fits(&e.0, last)).collect(), Err(e) => { set_error(if e.raw_os_error() == Some(libc::ENOENT) { err::PATH } else { from_io(&e) }); return BAD } };
    all.sort();
    if last.contains(['*', '?']) && folder.len() > 3 { for (i, n) in [".", ".."].into_iter().enumerate().filter(|(_, n)| fits(n, last)) { all.insert(i, (n.into(), dir.join(n))); } }
    if all.is_empty() { set_error(err::NOT_FOUND); return BAD }
    found(to, &all[0].0, &all[0].1, wide_ones);
    k32::add(Thing::Find(Mutex::new(Find { all, at: 1 })))
}
unsafe fn find_next(h: Handle, to: *mut u8, wide_ones: bool) -> i32 {
    let t = k32::get(h);
    let Some(Thing::Find(f)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
    let mut f = f.lock().unwrap();
    let Some((n, p)) = f.all.get(f.at).cloned() else { set_error(err::NO_MORE); return 0 };
    f.at += 1;
    found(to, &n, &p, wide_ones);
    1
}

fn rename(a: &str, b: &str, over: bool) -> i32 {
    let (a, b) = (path::real(a), path::real(b));
    if b.exists() && !over && a != b { set_error(err::ALREADY); return 0 }
    match fs::rename(&a, &b) {
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) && a.is_file() => done(&b, fs::copy(&a, &b).and_then(|_| fs::remove_file(&a))),
        r => done(&a, r),
    }
}
fn copy(a: &str, b: &str, not_over: bool) -> i32 { let (a, b) = (path::real(a), path::real(b)); if not_over && b.exists() { set_error(err::EXISTS); return 0 } done(&a, fs::copy(&a, &b).map(|_| ())) }
fn make(n: &str) -> i32 { let p = path::real(n); match fs::create_dir(&p) { Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => { set_error(err::ALREADY); 0 } r => done(&p, r) } }
fn remove(n: &str) -> i32 { let p = path::real(n); if p.is_dir() { set_error(err::DENIED); return 0 } if look(&p).is_some_and(|l| l.1 & 1 != 0) { set_error(err::DENIED); return 0 } done(&p, fs::remove_file(&p)) }
fn remove_folder(n: &str) -> i32 { let p = path::real(n); if p.is_file() { set_error(err::DIRECTORY); return 0 } done(&p, fs::remove_dir(&p)) }
fn attrs(n: &str) -> u32 { look(&path::real(n)).map_or(u32::MAX, |l| l.1) }
fn set_attrs(n: &str, a: u32) -> i32 { let p = path::real(n); let Some((m, _)) = look(&p) else { return 0 }; let mut q = m.permissions(); let mode = q.mode(); q.set_mode(if a & 1 != 0 { mode & !0o222 } else { mode | 0o200 }); done(&p, if m.is_dir() { Ok(()) } else { fs::set_permissions(&p, q) }) }
unsafe fn attrs_ex(p: &Path, to: *mut u8) -> i32 { let Some((m, a)) = look(p) else { return 0 }; *(to as *mut u32) = a; for (i, t) in times(&m).into_iter().enumerate() { (to.add(4 + i * 8) as *mut u64).write_unaligned(t); } let n = if m.is_dir() { 0 } else { m.len() }; *(to.add(28) as *mut u32) = (n >> 32) as u32; *(to.add(32) as *mut u32) = n as u32; 1 }
fn go_to(n: &str) -> i32 { let p = path::real(n); done(&p, std::env::set_current_dir(&p)) }
fn temp() -> String { format!("{}\\", k32::env_get("TMP").unwrap_or_else(|| "C:\\Windows\\Temp".into())) }
fn temp_name(dir: &str, pre: &str, unique: u32) -> Option<(String, u32)> {
    let dir = dir.trim_end_matches('\\');
    let pre: String = pre.chars().take(3).collect();
    if unique != 0 { return Some((format!("{dir}\\{pre}{:x}.tmp", unique & 0xffff), unique)) }
    let from = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
    (0..65535u32).map(|i| (from + i) % 0xffff + 1).find_map(|n| { let name = format!("{dir}\\{pre}{n:x}.tmp"); let p = path::real(&name); match OpenOptions::new().write(true).create_new(true).open(&p) { Ok(_) => Some(Some((name, n))), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None, Err(e) => { set_error(why(&p, &e)); Some(None) } } })?
}
unsafe fn full<T: Copy + Default>(all: Vec<T>, to: *mut T, n: u32, part: *mut *mut T, last: usize) -> u32 { let r = put(&all, to, n as usize); if !part.is_null() && r as usize == all.len() { *part = if last >= all.len() { std::ptr::null_mut() } else { to.add(last) }; } r }
/// Where a read or a write with an OVERLAPPED begins.
unsafe fn at(o: *mut usize) -> Option<u64> { (!o.is_null()).then(|| *(o.add(2) as *const u64)) }
unsafe fn did(o: *mut usize, n: usize) { if !o.is_null() { *o = 0; *o.add(1) = n; let e = *o.add(3) & !1; if e != 0 { crate::sync::SetEvent(e); } } }
unsafe fn seek(h: Handle, by: i64, from: u32) -> Option<u64> {
    with(h, None, |o| match (&o.file).seek(match from { 0 => SeekFrom::Start(by as u64), 1 => SeekFrom::Current(by), _ => SeekFrom::End(by) }) { Ok(n) => Some(n), Err(e) => { set_error(if e.raw_os_error() == Some(libc::EINVAL) { 131 } else { from_io(&e) }); None } })
}
pub fn space(n: &str) -> Option<(u64, u64)> { unsafe {
    let p = std::ffi::CString::new(path::real(if n.is_empty() { "." } else { n }).as_os_str().as_encoded_bytes()).ok()?;
    let mut s: libc::statvfs = std::mem::zeroed();
    if libc::statvfs(p.as_ptr(), &mut s) != 0 { set_error(err::PATH); return None }
    Some((s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
} }

win! {
    fn CreateFileW(n: *const u16, access: u32, share: u32, sec: usize, how: u32, flags: u32, like: Handle) -> Handle { open(&wide(n), access, how, flags) }
    fn CreateFileA(n: *const u8, access: u32, share: u32, sec: usize, how: u32, flags: u32, like: Handle) -> Handle { open(&narrow(n), access, how, flags) }
    fn ReadFile(h: Handle, to: *mut u8, n: u32, got: *mut u32, o: *mut usize) -> i32 {
        let b = std::slice::from_raw_parts_mut(to, n as usize);
        with(h, 0, |f| match match at(o) { Some(p) => f.file.read_at(b, p), None => (&f.file).read(b) } {
            Ok(k) => { if !got.is_null() { *got = k as u32; } did(o, k); if k == 0 && n > 0 && !o.is_null() { set_error(38); return 0 } 1 }
            Err(e) => { if !got.is_null() { *got = 0; } set_error(from_io(&e)); 0 }
        })
    }
    fn WriteFile(h: Handle, from: *const u8, n: u32, put: *mut u32, o: *mut usize) -> i32 {
        let b = std::slice::from_raw_parts(from, n as usize);
        with(h, 0, |f| {
            if f.append { let _ = (&f.file).seek(SeekFrom::End(0)); }
            match match at(o).filter(|_| !f.append) { Some(p) => f.file.write_all_at(b, p), None => (&f.file).write_all(b) } { Ok(()) => { if !put.is_null() { *put = n; } did(o, n as usize); 1 } Err(e) => { if !put.is_null() { *put = 0; } set_error(from_io(&e)); 0 } }
        })
    }
    fn FlushFileBuffers(h: Handle) -> i32 { with(h, 0, |f| { let _ = f.file.sync_all(); 1 }) }
    fn GetOverlappedResult(h: Handle, o: *mut usize, n: *mut u32, w: i32) -> i32 { *n = *o.add(1) as u32; 1 }
    fn SetFilePointerEx(h: Handle, by: i64, new: *mut i64, from: u32) -> i32 { match seek(h, by, from) { Some(n) => { if !new.is_null() { *new = n as i64; } 1 } None => 0 } }
    fn SetFilePointer(h: Handle, by: i32, high: *mut i32, from: u32) -> u32 {
        let by = if high.is_null() { by as i64 } else { (*high as i64) << 32 | by as u32 as i64 };
        match seek(h, by, from) { Some(n) => { set_error(0); if !high.is_null() { *high = (n >> 32) as i32; } n as u32 } None => u32::MAX }
    }
    fn GetFileSizeEx(h: Handle, n: *mut i64) -> i32 { with(h, 0, |f| match f.file.metadata() { Ok(m) => { *n = m.len() as i64; 1 } Err(e) => { set_error(from_io(&e)); 0 } }) }
    fn GetFileSize(h: Handle, high: *mut u32) -> u32 { let mut n = 0; if GetFileSizeEx(h, &mut n) == 0 { return u32::MAX } set_error(0); if !high.is_null() { *high = (n >> 32) as u32; } n as u32 }
    fn SetEndOfFile(h: Handle) -> i32 { with(h, 0, |f| ok((&f.file).stream_position().and_then(|n| f.file.set_len(n)))) }
    fn GetFileType(h: Handle) -> u32 { with(h, 0, |f| { let m = f.file.metadata().map_or(0, |m| m.mode() & libc::S_IFMT); if m == libc::S_IFCHR { 2 } else if m == libc::S_IFIFO || m == libc::S_IFSOCK { 3 } else { 1 } }) }
    fn GetStdHandle(n: u32) -> Handle { match n as i32 { -10 => 4, -11 => 8, -12 => 12, _ => { set_error(err::HANDLE); BAD } } }
    fn SetStdHandle(n: u32, h: Handle) -> i32 { 1 }
    fn DeleteFileW(n: *const u16) -> i32 { remove(&wide(n)) }
    fn DeleteFileA(n: *const u8) -> i32 { remove(&narrow(n)) }
    fn MoveFileW(a: *const u16, b: *const u16) -> i32 { rename(&wide(a), &wide(b), false) }
    fn MoveFileA(a: *const u8, b: *const u8) -> i32 { rename(&narrow(a), &narrow(b), false) }
    fn MoveFileExW(a: *const u16, b: *const u16, f: u32) -> i32 { rename(&wide(a), &wide(b), f & 1 != 0) }
    fn MoveFileExA(a: *const u8, b: *const u8, f: u32) -> i32 { rename(&narrow(a), &narrow(b), f & 1 != 0) }
    fn CopyFileW(a: *const u16, b: *const u16, not_over: i32) -> i32 { copy(&wide(a), &wide(b), not_over != 0) }
    fn CopyFileA(a: *const u8, b: *const u8, not_over: i32) -> i32 { copy(&narrow(a), &narrow(b), not_over != 0) }
    fn CreateDirectoryW(n: *const u16, s: usize) -> i32 { make(&wide(n)) }
    fn CreateDirectoryA(n: *const u8, s: usize) -> i32 { make(&narrow(n)) }
    fn RemoveDirectoryW(n: *const u16) -> i32 { remove_folder(&wide(n)) }
    fn RemoveDirectoryA(n: *const u8) -> i32 { remove_folder(&narrow(n)) }
    fn GetFileAttributesW(n: *const u16) -> u32 { attrs(&wide(n)) }
    fn GetFileAttributesA(n: *const u8) -> u32 { attrs(&narrow(n)) }
    fn GetFileAttributesExW(n: *const u16, k: u32, to: *mut u8) -> i32 { attrs_ex(&path::real(&wide(n)), to) }
    fn GetFileAttributesExA(n: *const u8, k: u32, to: *mut u8) -> i32 { attrs_ex(&path::real(&narrow(n)), to) }
    fn SetFileAttributesW(n: *const u16, a: u32) -> i32 { set_attrs(&wide(n), a) }
    fn SetFileAttributesA(n: *const u8, a: u32) -> i32 { set_attrs(&narrow(n), a) }
    fn FindFirstFileW(n: *const u16, to: *mut u8) -> Handle { find_first(&wide(n), to, true) }
    fn FindFirstFileA(n: *const u8, to: *mut u8) -> Handle { find_first(&narrow(n), to, false) }
    fn FindFirstFileExW(n: *const u16, l: u32, to: *mut u8, s: u32, x: usize, f: u32) -> Handle { find_first(&wide(n), to, true) }
    fn FindFirstFileExA(n: *const u8, l: u32, to: *mut u8, s: u32, x: usize, f: u32) -> Handle { find_first(&narrow(n), to, false) }
    fn FindNextFileW(h: Handle, to: *mut u8) -> i32 { find_next(h, to, true) }
    fn FindNextFileA(h: Handle, to: *mut u8) -> i32 { find_next(h, to, false) }
    fn FindClose(h: Handle) -> i32 { k32::CloseHandle(h) }
    fn GetFullPathNameW(n: *const u16, room: u32, to: *mut u16, part: *mut *mut u16) -> u32 { let t = path::whole(&wide(n)); let last = w(&t[..t.rfind('\\').map_or(0, |i| i + 1)]).len(); full(w(&t), to, room, part, last) }
    fn GetFullPathNameA(n: *const u8, room: u32, to: *mut u8, part: *mut *mut u8) -> u32 { let t = path::whole(&narrow(n)); let last = t.rfind('\\').map_or(0, |i| i + 1); full(t.into_bytes(), to, room, part, last) }
    fn GetLongPathNameW(n: *const u16, to: *mut u16, room: u32) -> u32 { put(&w(&wide(n)), to, room as usize) }
    fn GetShortPathNameW(n: *const u16, to: *mut u16, room: u32) -> u32 { put(&w(&wide(n)), to, room as usize) }
    fn GetFinalPathNameByHandleW(h: Handle, to: *mut u16, room: u32, f: u32) -> u32 { with(h, 0, |o| put(&w(&format!("\\\\?\\{}", path::show(&fs::canonicalize(&o.path).unwrap_or(o.path.clone())))), to, room as usize)) }
    fn GetCurrentDirectoryW(room: u32, to: *mut u16) -> u32 { put(&w(&path::here()), to, room as usize) }
    fn GetCurrentDirectoryA(room: u32, to: *mut u8) -> u32 { put(path::here().as_bytes(), to, room as usize) }
    fn SetCurrentDirectoryW(n: *const u16) -> i32 { go_to(&wide(n)) }
    fn SetCurrentDirectoryA(n: *const u8) -> i32 { go_to(&narrow(n)) }
    fn GetTempPathW(room: u32, to: *mut u16) -> u32 { put(&w(&temp()), to, room as usize) }
    fn GetTempPathA(room: u32, to: *mut u8) -> u32 { put(temp().as_bytes(), to, room as usize) }
    fn GetTempFileNameW(d: *const u16, p: *const u16, u: u32, to: *mut u16) -> u32 { match temp_name(&wide(d), &wide(p), u) { Some((n, u)) => { put(&w(&n), to, 260); u } None => 0 } }
    fn GetTempFileNameA(d: *const u8, p: *const u8, u: u32, to: *mut u8) -> u32 { match temp_name(&narrow(d), &narrow(p), u) { Some((n, u)) => { put(n.as_bytes(), to, 260); u } None => 0 } }
    fn GetFileInformationByHandle(h: Handle, to: *mut u32) -> i32 { with(h, 0, |f| match f.file.metadata() {
        Ok(m) => { *to = attributes(&f.path, &m); for (i, t) in times(&m).into_iter().enumerate() { (to.add(1 + i * 2) as *mut u64).write_unaligned(t); } let (d, n, i) = (m.dev(), m.len(), m.ino()); for (k, v) in [d as u32, (n >> 32) as u32, n as u32, m.nlink() as u32, (i >> 32) as u32, i as u32].into_iter().enumerate() { *to.add(7 + k) = v; } 1 }
        Err(e) => { set_error(from_io(&e)); 0 }
    }) }
    fn GetFileTime(h: Handle, a: *mut u64, b: *mut u64, c: *mut u64) -> i32 { with(h, 0, |f| match f.file.metadata() { Ok(m) => { for (p, t) in [a, b, c].into_iter().zip(times(&m)) { if !p.is_null() { p.write_unaligned(t); } } 1 } Err(e) => { set_error(from_io(&e)); 0 } }) }
    fn SetFileTime(h: Handle, a: *const u64, b: *const u64, c: *const u64) -> i32 { with(h, 0, |f| { let mut t = fs::FileTimes::new(); if !b.is_null() { t = t.set_accessed(from_filetime(b.read_unaligned())); } if !c.is_null() { t = t.set_modified(from_filetime(c.read_unaligned())); } ok(f.file.set_times(t)) }) }
    fn CompareFileTime(a: *const u64, b: *const u64) -> i32 { a.read_unaligned().cmp(&b.read_unaligned()) as i32 }
    fn LockFile(h: Handle, a: u32, b: u32, c: u32, d: u32) -> i32 { 1 }
    fn UnlockFile(h: Handle, a: u32, b: u32, c: u32, d: u32) -> i32 { 1 }
    fn LockFileEx(h: Handle, f: u32, r: u32, a: u32, b: u32, o: usize) -> i32 { 1 }
    fn UnlockFileEx(h: Handle, r: u32, a: u32, b: u32, o: usize) -> i32 { 1 }
    fn GetLogicalDrives() -> u32 { path::places().letters() }
    fn GetDriveTypeW(n: *const u16) -> u32 { if path::real(&if n.is_null() { "\\".into() } else { wide(n) }).is_dir() { 3 } else { 1 } }
    fn GetDriveTypeA(n: *const u8) -> u32 { if path::real(&if n.is_null() { "\\".into() } else { narrow(n) }).is_dir() { 3 } else { 1 } }
    fn GetDiskFreeSpaceExW(n: *const u16, a: *mut u64, b: *mut u64, c: *mut u64) -> i32 { match space(&wide(n)) { Some((free, all)) => { for (p, v) in [(a, free), (b, all), (c, free)] { if !p.is_null() { *p = v; } } 1 } None => 0 } }
    fn CreatePipe(r: *mut Handle, wr: *mut Handle, s: usize, n: u32) -> i32 {
        let mut p: [RawFd; 2] = [0; 2];
        if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) != 0 { set_error(err::MEMORY); return 0 }
        let one = |fd| k32::add(Thing::File(Open { file: File::from_raw_fd(fd), path: PathBuf::new(), append: false, gone_after: false }));
        *r = one(p[0]);
        *wr = one(p[1]);
        1
    }
    fn PeekNamedPipe(h: Handle, to: *mut u8, n: u32, got: *mut u32, there: *mut u32, left: *mut u32) -> i32 { with(h, 0, |f| {
        let mut k: i32 = 0;
        if libc::ioctl(f.file.as_raw_fd(), libc::FIONREAD, &mut k) != 0 { set_error(err::HANDLE); return 0 }
        let mut p = libc::pollfd { fd: f.file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        libc::poll(&mut p, 1, 0);
        if k == 0 && p.revents & libc::POLLHUP != 0 { set_error(err::PIPE); return 0 }
        if !there.is_null() { *there = k as u32; }
        if !got.is_null() { *got = 0; }
        1
    }) }
    fn CreateFileMappingW(h: Handle, s: usize, p: u32, high: u32, low: u32, name: *const u16) -> Handle {
        let size = (high as u64) << 32 | low as u64;
        if h == BAD { return k32::named(wide(name), || { let fd = libc::memfd_create(c"shared".as_ptr(), libc::MFD_CLOEXEC); let f = File::from_raw_fd(fd); let _ = f.set_len(size); Thing::Map(Map { file: Some(f), size, prot: p }) }) }
        let Some(f) = with(h, None, |o| o.file.try_clone().ok()) else { return 0 };
        let has = f.metadata().map_or(0, |m| m.len());
        if size > has && p & 0x04 != 0 { let _ = f.set_len(size); }
        let size = if size == 0 { has } else { size };
        if size == 0 { set_error(1006); return 0 }
        k32::named(wide(name), || Thing::Map(Map { file: Some(f), size, prot: p }))
    }
    fn CreateFileMappingA(h: Handle, s: usize, p: u32, high: u32, low: u32, name: *const u8) -> Handle { let mut n = w(&narrow(name)); n.push(0); CreateFileMappingW(h, s, p, high, low, n.as_ptr()) }
    fn MapViewOfFile(h: Handle, access: u32, high: u32, low: u32, n: usize) -> usize {
        let t = k32::get(h);
        let Some(Thing::Map(m)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
        let from = (high as u64) << 32 | low as u64;
        let n = if n == 0 { m.size.saturating_sub(from) as usize } else { n };
        let (own, writes) = (access & 1 != 0 && access & 2 == 0 && access & 4 == 0, access & 2 != 0 || access & 1 != 0);
        let pr = libc::PROT_READ | if writes && (own || m.prot & 0x04 != 0) { libc::PROT_WRITE } else { 0 } | if access & 0x20 != 0 { libc::PROT_EXEC } else { 0 };
        let p = libc::mmap(std::ptr::null_mut(), n, pr, if own { libc::MAP_PRIVATE } else { libc::MAP_SHARED }, m.file.as_ref().map_or(-1, |f| f.as_raw_fd()), from as i64);
        if p == libc::MAP_FAILED { set_error(err::DENIED); return 0 }
        VIEWS.lock().unwrap().push((p as usize, n));
        p as usize
    }
    fn UnmapViewOfFile(p: usize) -> i32 { let mut v = VIEWS.lock().unwrap(); match v.iter().position(|x| x.0 == p) { Some(i) => { let (a, n) = v.swap_remove(i); libc::munmap(a as _, n); 1 } None => { set_error(487); 0 } } }
    fn FlushViewOfFile(p: usize, n: usize) -> i32 { let len = VIEWS.lock().unwrap().iter().find(|x| x.0 == p).map_or(n, |x| x.1); libc::msync(p as _, len, libc::MS_SYNC); 1 }
}
static VIEWS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_and_question_marks() {
        for (n, p, yes) in [("a.txt", "*.txt", true), ("A.TXT", "a.*", true), ("a", "*.*", true), ("a", "*.txt", false), ("ab", "?b", true), ("b", "?b", false), ("", "*", true), ("a.b.c", "*.c", true)] { assert_eq!(fits(n, p), yes, "{n} {p}"); }
    }
}
