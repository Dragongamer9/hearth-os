//! Files and folders.

use std::{fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, os::{fd::{AsRawFd, FromRawFd, RawFd}, unix::fs::{FileExt, MetadataExt, PermissionsExt}}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, time::SystemTime};

use crate::{facts, k32::{self, filetime, from_filetime, Thing}, later::{self, Over}, path, win::*};

pub struct Open {
    pub file: File, pub path: PathBuf, append: bool, gone_after: AtomicBool,
    /// Opened as the link itself, not as what it leads to.
    pub link: bool,
    pub conin: bool,
    /// Its reads and writes may go on after they were asked for.
    pub later: bool,
    /// Where it's said that they're done.
    pub port: Mutex<Option<(Arc<later::Port>, usize)>>,
    pub pipe: Option<later::Pipe>,
    /// It's one end of a pipe with a name; and whether that one keeps each message apart.
    pub named: bool,
    pub words: Option<later::Words>,
    pub looks: Mutex<Option<Arc<later::Looks>>>,
}
impl Open { pub fn of(file: File, path: PathBuf) -> Open { Open { file, path, append: false, gone_after: AtomicBool::new(false), link: false, conin: false, later: false, port: Mutex::new(None), pipe: None, named: false, words: None, looks: Mutex::new(None) } }
    pub fn but(mut self, f: impl FnOnce(&mut Open)) -> Open { f(&mut self); self }
}
impl Open { pub fn screen(&self) -> bool { unsafe { libc::isatty(self.file.as_raw_fd()) == 1 } } }
impl Open { /// CONIN$ was asked for, not CONOUT$.
    pub fn is_conin(&self) -> bool { self.conin } }
impl Drop for Open { fn drop(&mut self) { if self.gone_after.load(SeqCst) { let _ = if self.path.is_dir() && !self.path.is_symlink() { fs::remove_dir(&self.path) } else { fs::remove_file(&self.path) }; } } }
pub struct Find { all: Vec<(String, PathBuf)>, at: usize }
pub struct Map { file: Option<File>, size: u64, prot: u32 }

pub fn standard() -> [Open; 3] { [0, 1, 2].map(|n| Open::of(unsafe { File::from_raw_fd(libc::fcntl(n, libc::F_DUPFD_CLOEXEC, 10).max(0)) }, PathBuf::new())) }

/// What GetStdHandle says: the first three, until the program changes one.
static THREE: [AtomicUsize; 3] = [AtomicUsize::new(4), AtomicUsize::new(8), AtomicUsize::new(12)];
pub fn three() -> [Handle; 3] { [0, 1, 2].map(|i| THREE[i].load(SeqCst)) }
pub fn set_three(i: usize, h: Handle) { THREE[i].store(h, SeqCst); }

/// Files, pipes and shared memory that a program lets the next one have: said as "handle:file:kind:size:how" in its surroundings.
pub const LEFT: &str = "BRACKHORN_LEFT";
pub fn leave(all: &[Handle], c: &mut std::process::Command, kept: &mut Vec<File>) {
    use std::os::unix::process::CommandExt;
    let (mut said, mut fds) = (Vec::new(), Vec::new());
    for h in all {
        let (f, kind, size, prot) = match k32::get(*h).as_deref() { Some(Thing::File(o)) => { let (kind, size, how) = match &o.words { Some(w) => { let (left, by) = w.state(); ('w', left, by) } None => (if o.named { 'n' } else { 'f' }, 0, 0) }; (o.file.try_clone().ok(), kind, size, how) } Some(Thing::Map(m)) => (m.file.as_ref().and_then(|f| f.try_clone().ok()), 'm', m.size, m.prot), _ => (None, ' ', 0, 0) };
        let Some(f) = f else { continue };
        said.push(format!("{h}:{}:{kind}:{size}:{prot}", f.as_raw_fd()));
        fds.push(f.as_raw_fd());
        kept.push(f);
    }
    if said.is_empty() { return }
    c.env(LEFT, said.join(","));
    unsafe { c.pre_exec(move || { for f in &fds { libc::fcntl(*f, libc::F_SETFD, 0); } Ok(()) }); }
}
pub fn left_to_us() -> Vec<(Handle, Thing)> {
    let said = std::env::var(LEFT).unwrap_or_default();
    said.split(',').filter_map(|l| {
        let p: Vec<&str> = l.split(':').collect();
        let (h, fd): (usize, RawFd) = (p.first()?.parse().ok()?, p.get(1)?.parse().ok()?);
        if h < 16 || h % 4 != 0 || h > 1 << 20 || unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } != 0 { return None }
        let file = unsafe { File::from_raw_fd(fd) };
        Some((h, if p.get(2) == Some(&"m") { Thing::Map(Map { file: Some(file), size: p.get(3)?.parse().ok()?, prot: p.get(4)?.parse().ok()? }) } else { let kind = p.get(2).copied().unwrap_or("f"); let words = if kind == "w" { Some(later::Words::with(p.get(3)?.parse().ok()?, p.get(4)?.parse().ok()?)) } else { None }; Thing::File(Open::of(file, PathBuf::new()).but(|o| { o.named = kind != "f"; o.words = words; })) }))
    }).collect()
}

/// The open file, for as long as it's looked at.
pub fn with<T>(h: Handle, otherwise: T, f: impl FnOnce(&Open) -> T) -> T { match k32::get(h).as_deref() { Some(Thing::File(o)) => f(o), _ => { set_error(err::HANDLE); otherwise } } }

/// Something in another folder that isn't there is a different answer from a file that isn't.
fn why(p: &Path, e: &std::io::Error) -> u32 { if e.raw_os_error() == Some(libc::ENOENT) && !p.parent().is_some_and(Path::is_dir) { err::PATH } else { from_io(e) } }
pub fn done(p: &Path, r: std::io::Result<()>) -> i32 { match r { Ok(()) => 1, Err(e) => { set_error(why(p, &e)); 0 } } }

pub fn open(name: &str, access: u32, how: u32, flags: u32) -> Handle {
    if let Some(n) = later::pipe_name(name) { return later::open_pipe(&n, flags) }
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
    let link = flags & 0x20_0000 != 0 && p.is_symlink();
    if link { o = OpenOptions::new(); o.read(true); std::os::unix::fs::OpenOptionsExt::custom_flags(&mut o, libc::O_PATH | libc::O_NOFOLLOW); }
    match o.open(&p) {
        Ok(file) => { set_error(if was && (how == 2 || how == 4) { err::ALREADY } else { 0 }); { let conin = name.to_uppercase().ends_with("CONIN$"); k32::add(Thing::File(Open::of(file, p).but(|o| { o.append = append; o.gone_after = AtomicBool::new(flags & 0x0400_0000 != 0); o.link = link; o.conin = conin; o.later = flags & 0x4000_0000 != 0; }))) } }
        Err(e) => { set_error(why(&p, &e)); BAD }
    }
}

pub fn attributes(p: &Path, m: &fs::Metadata) -> u32 {
    let mut a = if m.is_dir() { 0x10 } else { 0x20 };
    if m.permissions().mode() & 0o222 == 0 { a |= 1; }
    if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { a |= 2; }
    if fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()) { a |= 0x400; }
    a
}
fn look(p: &Path) -> Option<(fs::Metadata, u32)> { match fs::metadata(p).or_else(|_| fs::symlink_metadata(p)) { Ok(m) => { let a = attributes(p, &m); Some((m, a)) } Err(e) => { set_error(why(p, &e)); None } } }
pub fn times(m: &fs::Metadata) -> [u64; 3] { let t = |t: std::io::Result<SystemTime>| t.map_or(0, filetime); [m.created().or_else(|_| m.modified()).map_or(0, filetime), t(m.accessed()), t(m.modified())] }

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
        if a & 0x400 != 0 { *(to.add(36) as *mut u32) = 0xa000_000c; }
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
/// Where a file is that's only said by its name: in the folders that were said, or where programs look.
fn search(dirs: &str, n: &str, end: &str) -> Option<String> {
    let n = if end.is_empty() || n.rsplit(['\\', '/']).next().unwrap_or("").contains('.') { n.to_string() } else { format!("{n}{end}") };
    let there = |t: String| path::real(&t).is_file().then_some(t);
    if n.contains(['\\', '/', ':']) { return there(path::whole(&n)) }
    let own = k32::module_path(0);
    let dirs = if dirs.is_empty() { format!("{};.;C:\\Windows\\System32;C:\\Windows;{}", own.rsplit_once('\\').map_or("", |o| o.0), k32::env_get("PATH").unwrap_or_default()) } else { dirs.into() };
    dirs.split(';').map(|d| d.trim().trim_matches('"')).filter(|d| !d.is_empty()).find_map(|d| there(path::whole(&format!("{}\\{n}", d.trim_end_matches('\\')))))
}
/// Where a read or a write with an OVERLAPPED begins.
unsafe fn at(o: *mut Over) -> Option<u64> { (!o.is_null()).then(|| later::from(o)) }
unsafe fn did(f: &Open, o: *mut Over, n: usize) { if !o.is_null() { later::done(o, Ok(n), f.port.lock().unwrap().clone()); } }
unsafe fn seek(h: Handle, by: i64, from: u32) -> Option<u64> {
    with(h, None, |o| match (&o.file).seek(match from { 0 => SeekFrom::Start(by as u64), 1 => SeekFrom::Current(by), _ => SeekFrom::End(by) }) { Ok(n) => Some(n), Err(e) => { set_error(if e.raw_os_error() == Some(libc::EINVAL) { 131 } else { from_io(&e) }); None } })
}
pub fn space(n: &str) -> Option<(u64, u64)> { unsafe {
    let p = std::ffi::CString::new(path::real(if n.is_empty() { "." } else { n }).as_os_str().as_encoded_bytes()).ok()?;
    let mut s: libc::statvfs = std::mem::zeroed();
    if libc::statvfs(p.as_ptr(), &mut s) != 0 { set_error(err::PATH); return None }
    Some((s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
} }

fn is_pipe(f: &Open) -> bool { f.pipe.is_some() || f.named || f.file.metadata().is_ok_and(|m| m.mode() & libc::S_IFMT == libc::S_IFIFO) }
/// What ReadFile and the library's reading come to: how much, or what went wrong.
pub unsafe fn read(h: Handle, to: *mut u8, n: usize, o: *mut Over) -> Result<usize, u32> {
    let t = k32::get(h);
    let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) };
    later::connected(f, false)?;
    if f.screen() { crate::console::by_lines(); }
    let pipe = is_pipe(f);
    if let Some(w) = &f.words {
        let b = std::slice::from_raw_parts_mut(if to.is_null() { std::ptr::NonNull::dangling().as_ptr() } else { to }, if to.is_null() { 0 } else { n });
        if !f.later || o.is_null() { let k = w.read(&f.file, b, None)?; did(f, o, k); return Ok(k) }
        // (what was read of a longer one is said along with that there's more)
        later::expect(o, n);
        let (t, to, n) = (t.clone(), b.as_mut_ptr() as usize, b.len());
        return later::begin(f, o, move |stop| { let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) }; later::connected(f, true)?; let Some(w) = &f.words else { return Err(err::HANDLE) }; w.read(&f.file, std::slice::from_raw_parts_mut(to as *mut u8, n), Some(stop)) })
    }
    if pipe && f.later && !o.is_null() { let (t, to) = (t.clone(), to as usize); return later::begin(f, o, move |stop| { let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) }; later::connected(f, true)?; later::until(&f.file, libc::POLLIN, stop)?; some(&f.file, to, n, None, true) }) }
    let k = some(&f.file, to as usize, n, at(o).filter(|_| f.file.metadata().is_ok_and(|m| m.is_file())), pipe)?;
    if k == 0 && n > 0 && !o.is_null() && !pipe { return Err(facts::ERROR_HANDLE_EOF) }
    did(f, o, k);
    Ok(k)
}
unsafe fn some(mut f: &File, to: usize, n: usize, at: Option<u64>, pipe: bool) -> Result<usize, u32> {
    let b = std::slice::from_raw_parts_mut(to as *mut u8, n);
    loop { match match at { Some(p) => f.read_at(b, p), None => f.read(b) } { Ok(0) if pipe && n > 0 => return Err(err::PIPE), Ok(k) => return Ok(k), Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {} Err(e) => return Err(if e.raw_os_error() == Some(libc::EAGAIN) { 232 } else { from_io(&e) }) } }
}
pub unsafe fn write(h: Handle, from: *const u8, n: usize, o: *mut Over) -> Result<usize, u32> {
    let t = k32::get(h);
    let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) };
    later::connected(f, false)?;
    let pipe = is_pipe(f);
    if let Some(w) = &f.words {
        let b = if from.is_null() { &[][..] } else { std::slice::from_raw_parts(from, n) };
        if !f.later || o.is_null() { w.write(&f.file, b)?; did(f, o, n); return Ok(n) }
        let (t, from, n) = (t.clone(), b.as_ptr() as usize, b.len());
        return later::begin(f, o, move |_| { let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) }; let Some(w) = &f.words else { return Err(err::HANDLE) }; w.write(&f.file, std::slice::from_raw_parts(from as *const u8, n)).map(|_| n) })
    }
    if pipe && f.later && !o.is_null() { let (t, from) = (t.clone(), from as usize); return later::begin(f, o, move |_| { let Some(Thing::File(f)) = t.as_deref() else { return Err(err::HANDLE) }; (&f.file).write_all(std::slice::from_raw_parts(from as *const u8, n)).map(|_| n).map_err(|e| from_io(&e)) }) }
    let b = std::slice::from_raw_parts(from, n);
    if f.append { let _ = (&f.file).seek(SeekFrom::End(0)); }
    match at(o).filter(|_| !f.append && f.file.metadata().is_ok_and(|m| m.is_file())) { Some(p) => f.file.write_all_at(b, p), None => (&f.file).write_all(b) }.map_err(|e| from_io(&e))?;
    did(f, o, n);
    Ok(n)
}

win! {
    fn CreateFileW(n: *const u16, access: u32, share: u32, sec: usize, how: u32, flags: u32, like: Handle) -> Handle { k32::with_sec(open(&wide(n), access, how, flags), sec) }
    fn CreateFileA(n: *const u8, access: u32, share: u32, sec: usize, how: u32, flags: u32, like: Handle) -> Handle { k32::with_sec(open(&narrow(n), access, how, flags), sec) }
    fn ReadFile(h: Handle, to: *mut u8, n: u32, got: *mut u32, o: *mut Over) -> i32 {
        if !got.is_null() { *got = 0; }
        match read(h, to, n as usize, o) { Ok(k) => { if !got.is_null() { *got = k as u32; } 1 } Err(e) => { if e == facts::ERROR_MORE_DATA && !got.is_null() { *got = n; } set_error(e); 0 } }
    }
    fn WriteFile(h: Handle, from: *const u8, n: u32, put: *mut u32, o: *mut Over) -> i32 {
        if !put.is_null() { *put = 0; }
        match write(h, from, n as usize, o) { Ok(k) => { if !put.is_null() { *put = k as u32; } 1 } Err(e) => { set_error(e); 0 } }
    }
    fn FlushFileBuffers(h: Handle) -> i32 { with(h, 0, |f| { let _ = f.file.sync_all(); 1 }) }
    fn SetFilePointerEx(h: Handle, by: i64, new: *mut i64, from: u32) -> i32 { match seek(h, by, from) { Some(n) => { if !new.is_null() { *new = n as i64; } 1 } None => 0 } }
    fn SetFilePointer(h: Handle, by: i32, high: *mut i32, from: u32) -> u32 {
        let by = if high.is_null() { by as i64 } else { (*high as i64) << 32 | by as u32 as i64 };
        match seek(h, by, from) { Some(n) => { set_error(0); if !high.is_null() { *high = (n >> 32) as i32; } n as u32 } None => u32::MAX }
    }
    fn GetFileSizeEx(h: Handle, n: *mut i64) -> i32 { with(h, 0, |f| match f.file.metadata() { Ok(m) => { *n = m.len() as i64; 1 } Err(e) => { set_error(from_io(&e)); 0 } }) }
    fn GetFileSize(h: Handle, high: *mut u32) -> u32 { let mut n = 0; if GetFileSizeEx(h, &mut n) == 0 { return u32::MAX } set_error(0); if !high.is_null() { *high = (n >> 32) as u32; } n as u32 }
    fn SetEndOfFile(h: Handle) -> i32 { with(h, 0, |f| ok((&f.file).stream_position().and_then(|n| f.file.set_len(n)))) }
    fn GetFileType(h: Handle) -> u32 { with(h, 0, |f| { let m = f.file.metadata().map_or(0, |m| m.mode() & libc::S_IFMT); if m == libc::S_IFCHR { 2 } else if m == libc::S_IFIFO || m == libc::S_IFSOCK { 3 } else { 1 } }) }
    fn GetStdHandle(n: u32) -> Handle { match n as i32 { i @ -12..=-10 => three()[(-10 - i) as usize], _ => { set_error(err::HANDLE); BAD } } }
    fn SetStdHandle(n: u32, h: Handle) -> i32 { match n as i32 { i @ -12..=-10 => { set_three((-10 - i) as usize, h); 1 } _ => { set_error(err::HANDLE); 0 } } }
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
    fn SearchPathW(dirs: *const u16, n: *const u16, end: *const u16, room: u32, to: *mut u16, part: *mut *mut u16) -> u32 { let Some(t) = search(&wide(dirs), &wide(n), &wide(end)) else { set_error(err::NOT_FOUND); return 0 }; let last = w(&t[..t.rfind('\\').map_or(0, |i| i + 1)]).len(); full(w(&t), to, room, part, last) }
    fn SearchPathA(dirs: *const u8, n: *const u8, end: *const u8, room: u32, to: *mut u8, part: *mut *mut u8) -> u32 { let Some(t) = search(&narrow(dirs), &narrow(n), &narrow(end)) else { set_error(err::NOT_FOUND); return 0 }; let last = t.rfind('\\').map_or(0, |i| i + 1); full(t.into_bytes(), to, room, part, last) }
    fn GetLongPathNameW(n: *const u16, to: *mut u16, room: u32) -> u32 { put(&w(&wide(n)), to, room as usize) }
    fn GetShortPathNameA(n: *const u8, to: *mut u8, room: u32) -> u32 { put(narrow(n).as_bytes(), to, room as usize) }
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
        Ok(m) => { *to = if f.link { attributes(&f.path, &m) } else { attributes(&f.path, &m) & !0x400 }; for (i, t) in times(&m).into_iter().enumerate() { (to.add(1 + i * 2) as *mut u64).write_unaligned(t); } let (d, n, i) = (m.dev(), m.len(), m.ino()); for (k, v) in [d as u32, (n >> 32) as u32, n as u32, m.nlink() as u32, (i >> 32) as u32, i as u32].into_iter().enumerate() { *to.add(7 + k) = v; } 1 }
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
        let one = |fd| k32::add(Thing::File(Open::of(File::from_raw_fd(fd), PathBuf::new())));
        *r = k32::with_sec(one(p[0]), s);
        *wr = k32::with_sec(one(p[1]), s);
        1
    }
    fn PeekNamedPipe(h: Handle, to: *mut u8, n: u32, got: *mut u32, there: *mut u32, left: *mut u32) -> i32 { with(h, 0, |f| {
        if let Err(e) = later::connected(f, false) { set_error(e); return 0 }
        if let Some(w) = &f.words { let b = if to.is_null() { &mut [][..] } else { std::slice::from_raw_parts_mut(to, n as usize) }; return match w.peek(&f.file, b) { Ok(v) => { for (p, v) in [(got, v[0]), (there, v[1]), (left, v[2])] { if !p.is_null() { *p = v as u32; } } 1 } Err(e) => { set_error(e); 0 } } }
        let mut k: i32 = 0;
        let fd = f.file.as_raw_fd();
        if libc::ioctl(fd, libc::FIONREAD, &mut k) != 0 { set_error(err::HANDLE); return 0 }
        let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        libc::poll(&mut p, 1, 0);
        if k == 0 && p.revents & libc::POLLHUP != 0 { set_error(err::PIPE); return 0 }
        let mut had = 0;
        if !to.is_null() && n > 0 && k > 0 {
            // (a pipe has no way to look without taking: what's in it is copied to another one first)
            had = libc::recv(fd, to as _, n as usize, libc::MSG_PEEK | libc::MSG_DONTWAIT);
            let mut two = [0; 2];
            if had < 0 && libc::pipe2(two.as_mut_ptr(), libc::O_CLOEXEC) == 0 { had = libc::tee(fd, two[1], (n as usize).min(65536), libc::SPLICE_F_NONBLOCK); if had > 0 { had = libc::read(two[0], to as _, had as usize); } libc::close(two[0]); libc::close(two[1]); }
        }
        if !there.is_null() { *there = k as u32; }
        if !got.is_null() { *got = had.max(0) as u32; }
        if !left.is_null() { *left = 0; }
        1
    }) }
    // What's said about an open file: its times, its size, its name, whether it's a link.
    fn GetFileInformationByHandleEx(h: Handle, kind: u32, to: *mut u8, n: u32) -> i32 { with(h, 0, |f| {
        let m = match f.file.metadata() { Ok(m) => m, Err(e) => { set_error(from_io(&e)); return 0 } };
        let a = attributes(&f.path, &m) & if f.link { u32::MAX } else { !0x400 };
        let mut b: Vec<u8> = Vec::new();
        match kind {
            facts::FileBasicInfo => { let [c, r, w] = times(&m); for t in [c, r, w, w] { b.extend(t.to_le_bytes()); } b.extend(a.to_le_bytes()); b.extend([0; 4]); }
            facts::FileStandardInfo => { b.extend((m.blocks() * 512).to_le_bytes()); b.extend(m.len().to_le_bytes()); b.extend((m.nlink() as u32).to_le_bytes()); b.extend([f.gone_after.load(SeqCst) as u8, m.is_dir() as u8, 0, 0]); }
            facts::FileNameInfo => { let t: Vec<u8> = w(&path::show(&f.path)[2..]).iter().flat_map(|c| c.to_le_bytes()).collect(); b.extend((t.len() as u32).to_le_bytes()); b.extend(t); }
            facts::FileAttributeTagInfo => { b.extend(a.to_le_bytes()); b.extend(if a & 0x400 != 0 { 0xa000_000cu32 } else { 0 }.to_le_bytes()); }
            facts::FileIdInfo => { b.extend(m.dev().to_le_bytes()); b.extend(m.ino().to_le_bytes()); b.extend([0; 8]); }
            _ => { set_error(err::PARAMETER); return 0 }
        }
        if b.len() > n as usize { set_error(if kind == facts::FileNameInfo { 234 } else { 24 }); if kind == facts::FileNameInfo { std::ptr::copy_nonoverlapping(b.as_ptr(), to, n as usize); } return 0 }
        std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len());
        1
    }) }
    fn SetFileInformationByHandle(h: Handle, kind: u32, from: *const u8, n: u32) -> i32 { with(h, 0, |f| {
        let eight = |o: usize| (from.add(o) as *const u64).read_unaligned();
        match kind {
            facts::FileBasicInfo => { let (r, w, a) = (eight(8), eight(16), *(from.add(32) as *const u32)); let mut t = fs::FileTimes::new(); if r != 0 && r != u64::MAX { t = t.set_accessed(from_filetime(r)); } if w != 0 && w != u64::MAX { t = t.set_modified(from_filetime(w)); } if a != 0 { set_attrs(&path::show(&f.path), a); } ok(f.file.set_times(t)) }
            facts::FileRenameInfo | facts::FileRenameInfoEx => { // (a folder's handle is before it, as long as an address)
                let at = if crate::old::on() { 8 } else { 16 }; let len = *(from.add(at) as *const u32) as usize / 2; let name = String::from_utf16_lossy(std::slice::from_raw_parts(from.add(at + 4) as *const u16, len)); rename(&path::show(&f.path), &name, *from & 1 != 0) }
            facts::FileDispositionInfo | facts::FileDispositionInfoEx => {
                let yes = if kind == facts::FileDispositionInfo { *from != 0 } else { *(from as *const u32) & 1 != 0 };
                if yes && f.path.is_dir() && !f.link && fs::read_dir(&f.path).is_ok_and(|mut d| d.next().is_some()) { set_error(err::NOT_EMPTY); return 0 }
                // (asked for in the newer way the name is gone at once, not when everybody has closed it)
                if kind == facts::FileDispositionInfoEx && yes && *(from as *const u32) & 2 != 0 { return done(&f.path, if f.path.is_dir() && !f.link { fs::remove_dir(&f.path) } else { fs::remove_file(&f.path) }) }
                f.gone_after.store(yes, SeqCst);
                1
            }
            5 => 1,
            facts::FileEndOfFileInfo => ok(f.file.set_len(eight(0))),
            _ => { set_error(err::PARAMETER); 0 }
        }
    }) }
    fn CreateFileMappingW(h: Handle, s: usize, p: u32, high: u32, low: u32, name: *const u16) -> Handle {
        let size = (high as u64) << 32 | low as u64;
        if h == BAD { return k32::with_sec(k32::named(wide(name), || { let fd = libc::memfd_create(c"shared".as_ptr(), libc::MFD_CLOEXEC); let f = File::from_raw_fd(fd); let _ = f.set_len(size); Thing::Map(Map { file: Some(f), size, prot: p }) }), s) }
        let Some(f) = with(h, None, |o| o.file.try_clone().ok()) else { return 0 };
        let has = f.metadata().map_or(0, |m| m.len());
        if size > has && p & 0x04 != 0 { let _ = f.set_len(size); }
        let size = if size == 0 { has } else { size };
        if size == 0 { set_error(facts::ERROR_FILE_INVALID); return 0 }
        k32::with_sec(k32::named(wide(name), || Thing::Map(Map { file: Some(f), size, prot: p })), s)
    }
    fn CreateFileMappingA(h: Handle, s: usize, p: u32, high: u32, low: u32, name: *const u8) -> Handle { let mut n = w(&narrow(name)); n.push(0); CreateFileMappingW(h, s, p, high, low, n.as_ptr()) }
    fn MapViewOfFile(h: Handle, access: u32, high: u32, low: u32, n: usize) -> usize { MapViewOfFileEx(h, access, high, low, n, 0) }
    fn MapViewOfFileEx(h: Handle, access: u32, high: u32, low: u32, n: usize, place: usize) -> usize {
        let t = k32::get(h);
        let Some(Thing::Map(m)) = t.as_deref() else { set_error(err::HANDLE); return 0 };
        let from = (high as u64) << 32 | low as u64;
        let n = if n == 0 { m.size.saturating_sub(from) as usize } else { n };
        let (own, writes) = (access & 1 != 0 && access & 2 == 0 && access & 4 == 0, access & 2 != 0 || access & 1 != 0);
        let pr = libc::PROT_READ | if writes && (own || m.prot & 0x04 != 0) { libc::PROT_WRITE } else { 0 } | if access & 0x20 != 0 { libc::PROT_EXEC } else { 0 };
        let p = libc::mmap(place as _, n, pr, if own { libc::MAP_PRIVATE } else { libc::MAP_SHARED } | if place != 0 { libc::MAP_FIXED_NOREPLACE } else { 0 }, m.file.as_ref().map_or(-1, |f| f.as_raw_fd()), from as i64);
        if p == libc::MAP_FAILED { set_error(err::DENIED); return 0 }
        VIEWS.lock().unwrap().push((p as usize, n));
        p as usize
    }
    fn UnmapViewOfFile(p: usize) -> i32 { let mut v = VIEWS.lock().unwrap(); match v.iter().position(|x| x.0 == p) { Some(i) => { let (a, n) = v.swap_remove(i); libc::munmap(a as _, n); 1 } None => { set_error(facts::ERROR_INVALID_ADDRESS); 0 } } }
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
