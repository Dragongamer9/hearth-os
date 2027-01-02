//! kernel32: the program itself, its memory, threads, times and texts. Files are in `file.rs`, waiting in `sync.rs`.

use std::{collections::HashMap, sync::{atomic::{AtomicU32, AtomicUsize, Ordering::*}, Arc, Mutex}, time::{Duration, SystemTime, UNIX_EPOCH}};

use crate::{facts, path, pe::{self, Asked}, run, win::*};

pub const HEAP: usize = 0x10_0000;

pub struct Thread { pub ended: Mutex<Option<u32>>, pub id: AtomicU32, pub halt: crate::halt::Halt }
pub struct Program { child: Mutex<std::process::Child>, code: Mutex<Option<u32>>, whole: Option<std::fs::File>, id: u32, began: SystemTime, used: Mutex<[u64; 2]>, paused: Mutex<bool> }
impl Program {
    /// (asked of Linux ourselves, because it says how long it worked only once: here)
    pub fn ended(&self) -> bool {
        let mut c = self.code.lock().unwrap();
        if c.is_some() { return true }
        let (mut s, mut r) = (0, unsafe { std::mem::zeroed::<libc::rusage>() });
        if unsafe { libc::wait4(self.id as i32, &mut s, libc::WNOHANG, &mut r) } <= 0 { return false }
        *self.used.lock().unwrap() = [r.ru_stime, r.ru_utime].map(tenths);
        *c = Some(if libc::WIFSIGNALED(s) { 0xC000_0000 | libc::WTERMSIG(s) as u32 } else { run::code_of(self.whole.as_ref(), Some(libc::WEXITSTATUS(s))) });
        true
    }
    /// Goes on, when it was told to wait. Gives how often it had been told.
    pub fn go_on(&self) -> u32 { let was = std::mem::replace(&mut *self.paused.lock().unwrap(), false); if was && !self.ended() { unsafe { libc::kill(self.id as i32, libc::SIGCONT); } } was as u32 }
    /// Stands until it's told to go on.
    pub fn hold(&self) -> u32 { if self.ended() { set_error(err::DENIED); return u32::MAX } let was = std::mem::replace(&mut *self.paused.lock().unwrap(), true); if !was { unsafe { libc::kill(self.id as i32, libc::SIGSTOP); } } was as u32 }
    pub fn stop(&self) { if !self.ended() { let _ = self.child.lock().unwrap().kill(); } }
    /// How long it worked, in the system and by itself, in tenths of a microsecond.
    pub fn used(&self) -> [u64; 2] { self.ended(); *self.used.lock().unwrap() }
}
fn tenths(v: libc::timeval) -> u64 { (v.tv_sec * 10_000_000 + v.tv_usec * 10) as u64 }

pub enum Thing {
    File(crate::file::Open),
    Find(Mutex<crate::file::Find>),
    Map(crate::file::Map),
    Event { by_hand: bool, on: Mutex<bool> },
    Lock(Mutex<(u32, u32)>),
    Count(Mutex<(i32, i32)>),
    Thread(Arc<Thread>),
    Program(Program),
    Other(Box<dyn Other>),
}
/// What only one part knows more about: a timer, a queue, a list of programs.
pub trait Other: std::any::Any + Send + Sync {
    fn ready(&self, _take: bool) -> bool { true }
    /// When nobody rings for it: how soon it's worth looking again.
    fn again(&self) -> Option<Duration> { None }
}
/// The one behind a handle, when it's of that kind.
pub fn other<T: Other, R>(h: Handle, f: impl FnOnce(&T) -> R) -> Option<R> {
    let t = get(h);
    if let Some(Thing::Other(o)) = t.as_deref() { if let Some(x) = (&**o as &dyn std::any::Any).downcast_ref::<T>() { return Some(f(x)) } }
    set_error(err::HANDLE);
    None
}

static THINGS: Mutex<Vec<Option<Arc<Thing>>>> = Mutex::new(Vec::new());
static NAMED: Mutex<Vec<(String, std::sync::Weak<Thing>)>> = Mutex::new(Vec::new());

/// The first three are what it was started with; after them what the program that started it lets it have, under the same numbers.
fn first(all: &mut Vec<Option<Arc<Thing>>>) {
    if !all.is_empty() { return }
    all.extend(crate::file::standard().map(|f| Some(Arc::new(Thing::File(f)))));
    for (h, t) in crate::file::left_to_us() { let i = h / 4 - 1; if i >= all.len() { all.resize(i + 1, None); } all[i] = Some(Arc::new(t)); LEFT.lock().unwrap().push(h); }
}
/// The ones a program that's started from here gets too.
static LEFT: Mutex<Vec<Handle>> = Mutex::new(Vec::new());
pub fn is_left(h: Handle) -> bool { LEFT.lock().unwrap().contains(&h) }
pub fn leave_to(h: Handle, yes: bool) { let mut l = LEFT.lock().unwrap(); l.retain(|x| *x != h); if yes { l.push(h); } }
/// SECURITY_ATTRIBUTES says whether it's for those too.
pub unsafe fn with_sec(h: Handle, sec: usize) -> Handle { if sec != 0 && h != 0 && h != BAD && *((sec + if crate::old::on() { 8 } else { 16 }) as *const i32) != 0 { leave_to(h, true); } h }

pub fn give(t: Arc<Thing>) -> Handle {
    let mut all = THINGS.lock().unwrap();
    first(&mut all);
    let i = all.iter().skip(3).position(Option::is_none).map_or(all.len(), |i| i + 3);
    if i == all.len() { all.push(Some(t)); } else { all[i] = Some(t); }
    (i + 1) * 4
}
pub fn add(t: Thing) -> Handle { give(Arc::new(t)) }
pub fn get(h: Handle) -> Option<Arc<Thing>> {
    let mut all = THINGS.lock().unwrap();
    first(&mut all);
    if h == 0 || h % 4 != 0 { return None }
    all.get(h / 4 - 1)?.clone()
}
pub fn close(h: Handle) -> bool {
    leave_to(h, false);
    let gone = THINGS.lock().unwrap().get_mut((h / 4).wrapping_sub(1)).filter(|_| h % 4 == 0).and_then(Option::take);
    gone.is_some()
}
/// One with a name is the same one for everybody in this program who knows the name.
pub fn named(name: String, make: impl FnOnce() -> Thing) -> Handle {
    set_error(0);
    if name.is_empty() { return add(make()) }
    let mut n = NAMED.lock().unwrap();
    n.retain(|x| x.1.strong_count() > 0);
    if let Some(t) = n.iter().find(|x| x.0 == name).and_then(|x| x.1.upgrade()) { set_error(err::ALREADY); return give(t) }
    let t = Arc::new(make());
    n.push((name, Arc::downgrade(&t)));
    give(t)
}

/// The one of that name that's there already.
pub fn known(name: &str) -> Handle { let t = NAMED.lock().unwrap().iter().find(|x| x.0 == name).and_then(|x| x.1.upgrade()); match t { Some(t) => give(t), None => { set_error(err::NOT_FOUND); 0 } } }

// ---- memory
fn prot(p: u32) -> i32 {
    match p & 0xff { 0x02 => libc::PROT_READ, 0x04 | 0x08 => libc::PROT_READ | libc::PROT_WRITE, 0x10 | 0x20 => libc::PROT_READ | libc::PROT_EXEC, 0x40 | 0x80 => libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC, _ => libc::PROT_NONE }
}
/// What Linux has at an address: from, to, how it's protected.
fn region(at: usize) -> Option<(usize, usize, u32)> {
    for l in std::fs::read_to_string("/proc/self/maps").ok()?.lines() {
        let (r, rest) = l.split_once(' ')?;
        let (a, b) = r.split_once('-')?;
        let (a, b) = (usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?);
        if at < a { return Some((0, a, 0)) }
        if at < b { return Some((a, b, match &rest[..3] { "r--" => 0x02, "rw-" => 0x04, "r-x" | "--x" => 0x20, "rwx" => 0x40, _ => 0x01 })) }
    }
    None
}
static ROOMS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

unsafe fn alloc(at: usize, size: usize, how: u32, p: u32) -> usize {
    const SIXTY: usize = 65536;
    if size == 0 { set_error(err::PARAMETER); return 0 }
    let inside = ROOMS.lock().unwrap().iter().any(|r| at >= r.0 && at < r.0 + r.1);
    if at != 0 && inside {
        let (a, b) = (at & !4095, (at + size).next_multiple_of(4096));
        if how & 0x1000 != 0 && libc::mprotect(a as _, b - a, prot(p)) != 0 { set_error(err::MEMORY); return 0 }
        return a;
    }
    let all = size.next_multiple_of(4096);
    let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
    let pr = if how & 0x1000 != 0 { prot(p) } else { libc::PROT_NONE };
    let got = if at != 0 {
        let a = at & !(SIXTY - 1);
        let g = libc::mmap(a as _, all + at - a, pr, flags | libc::MAP_FIXED_NOREPLACE, -1, 0);
        if g != libc::MAP_FAILED && g as usize != a { libc::munmap(g, all + at - a); libc::MAP_FAILED } else { g }
    } else {
        // (Windows gives places that are a whole number of 64 KB: some programs count on it)
        let g = libc::mmap(std::ptr::null_mut(), all + SIXTY, pr, flags, -1, 0);
        if g == libc::MAP_FAILED { g } else {
            let a = (g as usize).next_multiple_of(SIXTY);
            if a > g as usize { libc::munmap(g, a - g as usize); }
            let over = g as usize + SIXTY - a;
            if over > 0 { libc::munmap((a + all) as _, over); }
            a as _
        }
    };
    if got == libc::MAP_FAILED { set_error(err::MEMORY); return 0 }
    ROOMS.lock().unwrap().push((got as usize, all));
    got as usize
}

/// A piece of the heap: 16 bytes before it say how long it is.
unsafe fn heap(size: usize, zero: bool) -> usize {
    let Some(all) = size.checked_add(16) else { return 0 };
    let mut p = if zero { libc::calloc(1, all) } else { libc::malloc(all) } as *mut usize;
    if crate::old::on() && p as usize >> 32 != 0 { p = crate::old::malloc(all) as _; if zero && !p.is_null() { std::ptr::write_bytes(p as *mut u8, 0, all); } }
    if p.is_null() { set_error(err::MEMORY); return 0 }
    *p = size;
    p as usize + 16
}
unsafe fn heap_len(p: usize) -> usize { *((p - 16) as *const usize) }
unsafe fn heap_more(p: usize, size: usize, zero: bool) -> usize {
    let Some(all) = size.checked_add(16) else { return 0 };
    let was = heap_len(p);
    let n = libc::realloc((p - 16) as _, all) as *mut usize;
    if n.is_null() { set_error(err::MEMORY); return 0 }
    *n = size;
    if zero && size > was { std::ptr::write_bytes((n as *mut u8).add(16 + was), 0, size - was); }
    n as usize + 16
}

// ---- time
pub const TO_1970: u64 = 116_444_736_000_000_000;
/// Tenths of a microsecond since 1601.
pub fn filetime(t: SystemTime) -> u64 { t.duration_since(UNIX_EPOCH).map_or(0, |d| TO_1970 + d.as_nanos() as u64 / 100) }
pub fn from_filetime(t: u64) -> SystemTime { UNIX_EPOCH + Duration::from_nanos(t.saturating_sub(TO_1970).saturating_mul(100)) }
pub type Parts = [u16; 8];      // SYSTEMTIME: year, month, weekday, day, hour, minute, second, ms
fn parts(tm: &libc::tm, ms: u32) -> Parts { [tm.tm_year as u16 + 1900, tm.tm_mon as u16 + 1, tm.tm_wday as u16, tm.tm_mday as u16, tm.tm_hour as u16, tm.tm_min as u16, tm.tm_sec as u16, ms as u16] }
unsafe fn split(local: bool, ft: u64) -> Parts {
    let t = (ft / 10_000_000) as i64 - 11_644_473_600;
    let mut tm: libc::tm = std::mem::zeroed();
    if local { libc::localtime_r(&t, &mut tm); } else { libc::gmtime_r(&t, &mut tm); }
    parts(&tm, (ft / 10_000 % 1000) as u32)
}
unsafe fn joined(p: &Parts) -> u64 {
    let mut tm: libc::tm = std::mem::zeroed();
    (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec) = (p[0] as i32 - 1900, p[1] as i32 - 1, p[3] as i32, p[4] as i32, p[5] as i32, p[6] as i32);
    ((libc::timegm(&mut tm) + 11_644_473_600) as u64) * 10_000_000 + p[7] as u64 * 10_000
}
fn since_start(clock: i32) -> Duration { unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(clock, &mut t); Duration::new(t.tv_sec as u64, t.tv_nsec as u32) } }

// ---- this program's own
/// What it finds in its environment: Windows' own names first, and yours that mean the same there.
pub fn env() -> Vec<(String, String)> {
    if let Ok(t) = std::env::var(run::ENV) {
        let mut e: Vec<(String, String)> = t.split('\x1e').filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        // (a 32 bit one is told other names for the same places: for the next one they're as they were)
        let was = |e: &[(String, String)], n: &str| e.iter().find(|x| x.0.eq_ignore_ascii_case(n)).map(|x| x.1.clone());
        if let Some(a) = was(&e, "PROCESSOR_ARCHITEW6432") {
            for (n, v) in [("PROCESSOR_ARCHITECTURE", Some(a)), ("ProgramFiles", was(&e, "ProgramW6432")), ("CommonProgramFiles", was(&e, "CommonProgramW6432"))] { if let (Some(x), Some(v)) = (e.iter_mut().find(|x| x.0.eq_ignore_ascii_case(n)), v) { x.1 = v; } }
            e.retain(|x| !["PROCESSOR_ARCHITEW6432", "ProgramW6432", "CommonProgramW6432"].iter().any(|n| x.0.eq_ignore_ascii_case(n)));
        }
        return e
    }
    let p = path::places();
    let me = format!("C:\\Users\\{}", p.user);
    let pc = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_uppercase();
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get()).to_string();
    let mut e: Vec<(String, String)> = [("ALLUSERSPROFILE", "C:\\ProgramData".to_string()), ("APPDATA", format!("{me}\\AppData\\Roaming")), ("CommonProgramFiles", "C:\\Program Files\\Common Files".into()), ("COMPUTERNAME", pc), ("ComSpec", "C:\\Windows\\System32\\cmd.exe".into()), ("HOMEDRIVE", "C:".into()), ("HOMEPATH", me[2..].into()), ("LOCALAPPDATA", format!("{me}\\AppData\\Local")), ("NUMBER_OF_PROCESSORS", cpus), ("OS", "Windows_NT".into()), ("Path", "C:\\Windows\\System32;C:\\Windows".into()), ("PATHEXT", ".COM;.EXE;.BAT;.CMD".into()), ("PROCESSOR_ARCHITECTURE", "AMD64".into()), ("ProgramData", "C:\\ProgramData".into()), ("ProgramFiles", "C:\\Program Files".into()), ("ProgramFiles(x86)", "C:\\Program Files (x86)".into()), ("PUBLIC", "C:\\Users\\Public".into()), ("SystemDrive", "C:".into()), ("SystemRoot", "C:\\Windows".into()), ("TEMP", format!("{me}\\AppData\\Local\\Temp")), ("TMP", format!("{me}\\AppData\\Local\\Temp")), ("USERNAME", p.user.clone()), ("USERPROFILE", me.clone()), ("windir", "C:\\Windows".into())].map(|(a, b)| (a.to_string(), b)).into();
    for (k, v) in std::env::vars_os() {
        let (k, v) = (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned());
        // (a Linux path means nothing to it)
        if !e.iter().any(|x| x.0.eq_ignore_ascii_case(&k)) && !v.starts_with('/') && !k.starts_with("XDG_") && !k.starts_with("BRACKHORN_") && !matches!(k.as_str(), "HOME" | "PWD" | "OLDPWD" | "SHELL" | "_") { e.push((k, v)); }
    }
    e
}
static ENV: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);
pub fn env_all() -> Vec<(String, String)> { ENV.lock().unwrap().get_or_insert_with(env).clone() }
pub fn env_all_is(e: Vec<(String, String)>) { *ENV.lock().unwrap() = Some(e); }
pub fn env_get(k: &str) -> Option<String> { env_all().into_iter().find(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1) }
pub fn env_set(k: &str, v: Option<String>) {
    let mut e = ENV.lock().unwrap();
    let e = e.get_or_insert_with(env);
    let at = e.iter().position(|x| x.0.eq_ignore_ascii_case(k));
    match (at, v) { (Some(i), Some(v)) => e[i].1 = v, (Some(i), None) => { e.remove(i); } (None, Some(v)) => e.push((k.into(), v)), _ => {} }
}
pub fn expanded(t: &str) -> String {
    let (mut out, mut rest) = (String::new(), t);
    while let Some(i) = rest.find('%') {
        let Some(j) = rest[i + 1..].find('%') else { break };
        let name = &rest[i + 1..i + 1 + j];
        match env_get(name) { Some(v) => { out.push_str(&rest[..i]); out.push_str(&v); rest = &rest[i + j + 2..]; } None => { out.push_str(&rest[..i + 1 + j]); rest = &rest[i + 1 + j..]; } }
    }
    out + rest
}

static TLS: Mutex<Vec<bool>> = Mutex::new(Vec::new());
static LATE: Mutex<Vec<Option<usize>>> = Mutex::new(Vec::new());
thread_local! { static MORE: std::cell::RefCell<HashMap<u32, usize>> = std::cell::RefCell::new(HashMap::new()); static FLS: std::cell::RefCell<HashMap<u32, usize>> = std::cell::RefCell::new(HashMap::new()); }
unsafe fn slot() -> *mut usize { (run::teb() + 0x1480) as *mut usize }

fn module(name: &str) -> usize {
    if name.is_empty() { return pe::MODULES.lock().unwrap().iter().find(|m| !m.dll).map_or(0, |m| m.base) }
    pe::handle(name).unwrap_or_else(|| { set_error(err::NO_MODULE); 0 })
}
unsafe fn open_module(name: &str) -> usize {
    if let Some(b) = pe::handle(name) { return b }
    let with = if name.rsplit(['\\', '/']).next().is_some_and(|n| n.contains('.')) { name.to_string() } else { format!("{name}.dll") };
    let by = run::about().file.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let places = if with.contains(['\\', '/', ':']) { vec![path::real(&with)] } else { vec![by.join(&with), path::real(&format!("C:\\Windows\\System32\\{with}")), path::real(&with)] };
    for p in places {
        if p.is_file() { return match run::later(&p) { Ok(b) => b, Err(e) => { run::not_found(&format!("{with}: {e}")); 0 } } }
    }
    if let Some(p) = pe::beside(&by, &with) { return match run::later(&p) { Ok(b) => b, Err(e) => { run::not_found(&format!("{with}: {e}")); 0 } } }
    run::not_found(&format!("{with} isn't here"));
    0
}
pub fn module_path(h: usize) -> String {
    let h = if h == 0 { module("") } else { h };
    let m = pe::MODULES.lock().unwrap().iter().find(|m| m.base == h).map(|m| m.path.clone());
    m.map_or_else(|| "C:\\Windows\\System32\\kernel32.dll".into(), |p| path::show(&p))
}
unsafe fn function(h: usize, name: *const u8) -> usize {
    let a = if (name as usize) < 65536 { Asked::Number(name as u16) } else { Asked::Name(narrow(name)) };
    pe::address(if h == 0 { module("") } else { h }, &a).filter(|a| *a != 0).unwrap_or_else(|| { set_error(err::NO_PROC); 0 })
}

/// What starts another program the way this one runs, in the same space, and where its end is told (`run::code_of`).
pub fn command(file: &std::path::Path, line: &str, env: &[(String, String)]) -> std::io::Result<(std::process::Command, Option<std::fs::File>)> {
    let (file, line) = crate::cmd::line_for(file, line).unwrap_or_else(|| (file.into(), line.into()));
    let mut c = std::process::Command::new(std::env::current_exe()?);
    c.arg(&file).args(run::apart(&line).iter().skip(1)).env(run::LINE, &line).env_remove(crate::file::LEFT).env_remove(crate::fds::FDS);
    if crate::access::next_chief() { c.env(crate::access::CHIEF, "1"); }
    if let Ok(s) = std::env::var("BRACKHORN_SPACE") { c.env("BRACKHORN_SPACE", s); } else { c.env("BRACKHORN_SPACE", path::real("C:\\").parent().unwrap_or(std::path::Path::new("/"))); }
    let good = |k: &str, v: &str| !k.is_empty() && !k.contains(['=', '\0']) && !v.contains('\0');
    // (Linux' own PATH stays what it is. Linux takes no more than 128 KB for one of these, which is four times what Windows takes for all)
    for (k, v) in env { if good(k, v) && !k.eq_ignore_ascii_case("path") { c.env(k, v); } }
    let all = env.iter().filter(|(k, v)| good(k, v)).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\x1e");
    if all.len() < 120_000 { c.env(run::ENV, all); } else { c.env_remove(run::ENV); }
    let code = run::ask_code(&mut c);
    Ok((c, code))
}
/// Another program: a Windows one the way this one runs, in the same space.
unsafe fn start_program(app: String, line: String, folder: String, env: Option<Vec<(String, String)>>, std: Option<[Handle; 3]>, inherit: bool, paused: bool, out: *mut usize) -> i32 {
    let args = run::apart(&line);
    let program = if app.is_empty() { args.first().cloned().unwrap_or_default() } else { app };
    let mut file = path::real(&program);
    for ext in ["exe", "EXE"] { if !file.is_file() { let f = path::real(&format!("{program}.{ext}")); if f.is_file() { file = f; } else if !program.contains(['\\', '/']) { let f = run::about().file.with_file_name(format!("{}.exe", program.trim_end_matches(".exe"))); if f.is_file() { file = f; } } } }
    // (then where Windows keeps its own, and along PATH)
    if !file.is_file() && !program.contains(['\\', '/', ':']) {
        let n = if program.contains('.') { program.clone() } else { format!("{program}.exe") };
        if let Some(f) = ["C:\\Windows\\System32", "C:\\Windows"].map(String::from).into_iter().chain(env_get("PATH").unwrap_or_default().split(';').filter(|d| !d.trim().is_empty()).map(|d| d.replace('"', ""))).map(|d| path::real(&format!("{}\\{n}", d.trim_end_matches('\\')))).find(|f| f.is_file()) { file = f; }
    }
    if !file.is_file() { set_error(err::NOT_FOUND); return 0 }
    let Ok((mut c, whole)) = command(&file, if line.is_empty() { &program } else { &line }, &env.unwrap_or_else(env_all)) else { set_error(err::NOT_FOUND); return 0 };
    if let Some(f) = crate::fds::for_next() { c.env(crate::fds::FDS, f); }
    if !folder.is_empty() { c.current_dir(path::real(&folder)); }
    let h = std.unwrap_or_else(crate::file::three);
    let io = |h: Handle| match get(h).as_deref() { Some(Thing::File(f)) => f.file.try_clone().map(std::process::Stdio::from).unwrap_or_else(|_| std::process::Stdio::null()), _ => std::process::Stdio::null() };
    c.stdin(io(h[0])).stdout(io(h[1])).stderr(io(h[2]));
    let mut kept = Vec::new();
    let left = LEFT.lock().unwrap().clone();
    if inherit { crate::file::leave(&left, &mut c, &mut kept); }
    match c.spawn() {
        Ok(child) => {
            let id = child.id();
            // (one that's to wait until it's told to go on: it hasn't come to the program's own code yet)
            if paused { libc::kill(id as i32, libc::SIGSTOP); }
            let p = Arc::new(Thing::Program(Program { child: Mutex::new(child), code: Mutex::new(None), whole, id, began: SystemTime::now(), used: Mutex::new([0; 2]), paused: Mutex::new(paused) }));
            *out = give(p.clone());
            *out.add(1) = give(p);
            *(out.add(2) as *mut u32) = id;
            *(out.add(2) as *mut u32).add(1) = id;
            1
        }
        Err(e) => { set_error(from_io(&e)); 0 }
    }
}
unsafe fn env_block<T: Copy + Into<u32>>(p: *const T) -> Option<Vec<(String, String)>> {
    if p.is_null() { return None }
    let (mut out, mut i) = (Vec::new(), 0);
    loop {
        let mut u = Vec::new();
        while (*p.add(i)).into() != 0 { u.push((*p.add(i)).into()); i += 1; }
        if u.is_empty() { return Some(out) }
        let t = if size_of::<T>() == 2 { String::from_utf16_lossy(&u.iter().map(|c| *c as u16).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&u.iter().map(|c| *c as u8).collect::<Vec<_>>()).into_owned() };
        if let Some((k, v)) = t[1.min(t.len())..].split_once('=') { out.push((format!("{}{k}", &t[..1]), v.into())); }
        i += 1;
    }
}
/// The three files a program is started with, when it's started with its own.
unsafe fn std_of(si: *const u8) -> Option<[Handle; 3]> { (*(si.add(60) as *const u32) & 0x100 != 0).then(|| [*(si.add(80) as *const usize), *(si.add(88) as *const usize), *(si.add(96) as *const usize)]) }

/// How long a text is when it's said with -1, its end included.
unsafe fn len_of<T: Copy + PartialEq + Default>(p: *const T, n: i32) -> usize { if n >= 0 { return n as usize } let mut i = 0; while *p.add(i) != T::default() { i += 1; } i + 1 }
/// A text in another way of writing it: UTF-8 is what we have for every "ANSI" one, apart from the old Western one.
pub fn to_wide(page: u32, b: &[u8]) -> Vec<u16> { if page == 1252 || page == 28591 { b.iter().map(|c| *c as u16).collect() } else { String::from_utf8_lossy(b).encode_utf16().collect() } }
pub fn to_bytes(page: u32, t: &[u16]) -> Vec<u8> { if page == 1252 || page == 28591 { t.iter().map(|c| if *c < 256 { *c as u8 } else { b'?' }).collect() } else { String::from_utf16_lossy(t).into_bytes() } }
fn order(a: &str, b: &str, no_case: bool) -> i32 { let (a, b) = if no_case { (a.to_lowercase(), b.to_lowercase()) } else { (a.into(), b.into()) }; 2 + a.cmp(&b) as i32 }
fn mapped(how: u32, t: &[u16]) -> Vec<u16> {
    let s = String::from_utf16_lossy(t);
    if how & 0x100 != 0 { w(&s.to_lowercase()) } else if how & 0x200 != 0 { w(&s.to_uppercase()) } else { t.to_vec() }
}
fn kinds(c: u16) -> u16 {
    let Some(ch) = char::from_u32(c as u32) else { return 0 };
    let mut k = 0;
    if ch.is_uppercase() { k |= 1 } if ch.is_lowercase() { k |= 2 } if ch.is_ascii_digit() { k |= 4 } if ch.is_whitespace() { k |= 8 } if ch.is_ascii_punctuation() { k |= 0x10 } if ch.is_control() { k |= 0x20 } if ch == ' ' || ch == '\t' { k |= 0x40 } if ch.is_ascii_hexdigit() { k |= 0x80 } if ch.is_alphabetic() { k |= 0x100 }
    k
}
/// What went wrong, in words.
pub fn words(e: u32) -> String {
    if let Some(t) = crate::secure::words(e) { return t.into() }
    match e { 0 => "The operation completed successfully.", 2 => "The system cannot find the file specified.", 3 => "The system cannot find the path specified.", 5 => "Access is denied.", 6 => "The handle is invalid.", 8 => "Not enough memory resources are available to process this command.", 32 => "The process cannot access the file because it is being used by another process.", 80 => "The file exists.", 87 => "The parameter is incorrect.", 109 => "The pipe has been ended.", 112 => "There is not enough space on the disk.", 126 => "The specified module could not be found.", 127 => "The specified procedure could not be found.", 38 => "Reached the end of the file.", 50 => "The request is not supported.", 145 => "The directory is not empty.", 183 => "Cannot create a file when that file already exists.", 267 => "The directory name is invalid.", _ => return format!("Error {e}.") }.into()
}
unsafe fn message(flags: u32, from: *const u16, id: u32, args: *const usize) -> Option<String> {
    let t = if flags & 0x400 != 0 { wide(from) } else if flags & 0x1000 != 0 || flags & 0x800 != 0 && crate::secure::words(id).is_some() { words(id) + "\r\n" } else { set_error(facts::ERROR_MR_MID_NOT_FOUND); return None };
    if flags & 0x200 != 0 || args.is_null() { return Some(t) }
    let (mut out, mut c) = (String::new(), t.chars().peekable());
    while let Some(x) = c.next() {
        if x != '%' { out.push(x); continue }
        match c.next() {
            Some('n') => out.push_str("\r\n"),
            Some('0') => break,
            Some(d @ '1'..='9') => {
                let a = if flags & 0x2000 != 0 { *args.add(d as usize - '1' as usize) } else { *(*(args as *const *const usize)).add(d as usize - '1' as usize) };
                let how = if c.peek() == Some(&'!') { c.next(); let h: String = c.by_ref().take_while(|c| *c != '!').collect(); h } else { "s".into() };
                out.push_str(&String::from_utf8_lossy(&crate::fmt::format(&w(&format!("%{how}")), &[a as u64] as *const u64, true)));
            }
            Some(o) => out.push(o),
            None => {}
        }
    }
    Some(out)
}

win! {
    fn GetLastError() -> u32 { last_error() }
    fn SetLastError(e: u32) { set_error(e) }
    fn CloseHandle(h: Handle) -> i32 { if h >= BAD - 5 || close(h) { 1 } else { set_error(err::HANDLE); 0 } }
    fn DuplicateHandle(from: Handle, h: Handle, to: Handle, out: *mut Handle, access: u32, inherit: i32, how: u32) -> i32 {
        let t = match get(h) { Some(t) => t, None if h == BAD => crate::system::ourselves(), None if h == BAD - 1 => Arc::new(Thing::Thread(crate::halt::mine())), None if h >= BAD - 5 => { *out = h; return 1 } None => { set_error(err::HANDLE); return 0 } };
        if how & 1 != 0 { close(h); }
        if !out.is_null() { *out = give(t); leave_to(*out, inherit != 0); }
        1
    }
    fn GetHandleInformation(h: Handle, f: *mut u32) -> i32 { *f = LEFT.lock().unwrap().contains(&h) as u32; get(h).is_some() as i32 }
    fn SetHandleInformation(h: Handle, mask: u32, f: u32) -> i32 { if get(h).is_none() { set_error(err::HANDLE); return 0 } if mask & 1 != 0 { leave_to(h, f & 1 != 0); } 1 }

    fn ExitProcess(code: u32) { run::end(code) }
    fn TerminateProcess(h: Handle, code: u32) -> i32 { match get(h).as_deref() { Some(Thing::Program(p)) => { p.stop(); 1 } Some(_) => crate::system::stop(h), None if h == BAD => run::end(code), None => { set_error(err::HANDLE); 0 } } }
    fn GetExitCodeProcess(h: Handle, c: *mut u32) -> i32 { *c = match get(h).as_deref() { Some(Thing::Program(p)) => if p.ended() { p.code.lock().unwrap().unwrap_or(0) } else { 259 }, Some(_) => crate::system::ended_with(h), _ => 259 }; 1 }
    fn GetCurrentProcess() -> Handle { BAD }
    fn GetCurrentProcessId() -> u32 { std::process::id() }
    fn GetProcessId(h: Handle) -> u32 { match get(h).as_deref() { Some(Thing::Program(p)) => p.id, Some(_) => crate::system::id_of(h), _ => std::process::id() } }
    fn GetCurrentThread() -> Handle { BAD - 1 }
    fn GetCurrentThreadId() -> u32 { run::teb_u32(0x48, None) }
    fn GetThreadId(h: Handle) -> u32 { match get(h).as_deref() { Some(Thing::Thread(t)) => t.id.load(SeqCst), _ => run::teb_u32(0x48, None) } }
    fn IsDebuggerPresent() -> i32 { 0 }
    fn IsProcessorFeaturePresent(n: u32) -> i32 { matches!(n, 3 | 6 | 8 | 10 | 12 | 13 | 14 | 17) as i32 }
    fn UnhandledExceptionFilter(p: usize) -> i32 { 1 }
    fn SetErrorMode(m: u32) -> u32 { static M: AtomicU32 = AtomicU32::new(0); M.swap(m, SeqCst) }
    fn GetErrorMode() -> u32 { 0 }
    fn DebugBreak() { run::end(0x8000_0003) }
    fn OutputDebugStringA(t: *const u8) {}
    fn OutputDebugStringW(t: *const u16) {}
    fn CreateProcessW(app: *const u16, line: *const u16, a: usize, b: usize, inherit: i32, flags: u32, env: *const u16, dir: *const u16, si: *const u8, out: *mut usize) -> i32 { start_program(wide(app), wide(line), wide(dir), if flags & 0x400 != 0 { env_block(env) } else { env_block(env as *const u8) }, std_of(si), inherit != 0, flags & 4 != 0, out) }
    fn CreateProcessA(app: *const u8, line: *const u8, a: usize, b: usize, inherit: i32, flags: u32, env: *const u8, dir: *const u8, si: *const u8, out: *mut usize) -> i32 { start_program(narrow(app), narrow(line), narrow(dir), env_block(env), std_of(si), inherit != 0, flags & 4 != 0, out) }

    fn CreateThread(sec: usize, stack: usize, f: Back, with: usize, flags: u32, id: *mut u32) -> Handle {
        let t = Arc::new(Thread { ended: Mutex::new(None), id: AtomicU32::new(0), halt: crate::halt::Halt::new(flags & 4 != 0) });
        let (a, b) = (t.clone(), t.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let r = run::thread(f, with, stack, move |id| {
            a.id.store(id, SeqCst);
            let _ = tx.send(());
            crate::halt::begins(&a);
        }, move |code| { crate::halt::ends(); *b.ended.lock().unwrap() = Some(code); crate::sync::ring(); });
        if let Err(e) = r { set_error(from_io(&e)); return 0 }
        let _ = rx.recv();
        if !id.is_null() { *id = t.id.load(SeqCst); }
        add(Thing::Thread(t))
    }
    fn ResumeThread(h: Handle) -> u32 { match get(h).as_deref() { Some(Thing::Thread(t)) => crate::halt::resume(t), Some(Thing::Program(p)) => p.go_on(), _ => { set_error(err::HANDLE); u32::MAX } } }
    fn NtResumeProcess(h: Handle) -> u32 { match get(h).as_deref() { Some(Thing::Program(p)) => { p.go_on(); 0 } _ => 0xc000_0008 } }
    fn ExitThread(code: u32) { run::leave(code) }
    fn GetExitCodeThread(h: Handle, c: *mut u32) -> i32 { *c = match get(h).as_deref() { Some(Thing::Thread(t)) => t.ended.lock().unwrap().unwrap_or(259), _ => 259 }; 1 }
    fn SetThreadPriority(h: Handle, p: i32) -> i32 { 1 }
    fn GetThreadPriority(h: Handle) -> i32 { 0 }
    fn SetThreadDescription(h: Handle, t: *const u16) -> i32 { 0 }
    fn SetPriorityClass(h: Handle, c: u32) -> i32 { 1 }
    fn SetThreadStackGuarantee(n: *mut u32) -> i32 { 1 }
    fn SwitchToThread() -> i32 { std::thread::yield_now(); 1 }
    fn Sleep(ms: u32) { if ms == 0 { std::thread::yield_now() } else if ms == u32::MAX { crate::halt::rests(|| loop { std::thread::park() }) } else { std::thread::sleep(Duration::from_millis(ms as u64)) } }
    fn SleepEx(ms: u32, alert: i32) -> u32 { if alert != 0 && crate::later::called() { return 192 } Sleep(ms); 0 }

    fn TlsAlloc() -> u32 { let mut t = TLS.lock().unwrap(); let i = t.iter().position(|x| !x).unwrap_or(t.len()); if i == t.len() { t.push(true); } else { t[i] = true; } drop(t); TlsSetValue(i as u32, 0); i as u32 }
    fn TlsFree(n: u32) -> i32 { match TLS.lock().unwrap().get_mut(n as usize) { Some(x) => { *x = false; 1 } None => { set_error(err::PARAMETER); 0 } } }
    fn TlsGetValue(n: u32) -> usize { set_error(0); if n < 64 { *slot().add(n as usize) } else { MORE.with(|m| m.borrow().get(&n).copied().unwrap_or(0)) } }
    fn TlsSetValue(n: u32, v: usize) -> i32 { if n < 64 { *slot().add(n as usize) = v; } else { MORE.with(|m| m.borrow_mut().insert(n, v)); } 1 }
    fn FlsAlloc(f: usize) -> u32 { let mut t = LATE.lock().unwrap(); t.push(Some(f)); t.len() as u32 - 1 }
    fn FlsFree(n: u32) -> i32 { 1 }
    fn FlsGetValue(n: u32) -> usize { set_error(0); FLS.with(|m| m.borrow().get(&n).copied().unwrap_or(0)) }
    fn FlsSetValue(n: u32, v: usize) -> i32 { FLS.with(|m| m.borrow_mut().insert(n, v)); 1 }

    fn VirtualAlloc(at: usize, size: usize, how: u32, p: u32) -> usize { alloc(at, size, how, p) }
    fn VirtualFree(at: usize, size: usize, how: u32) -> i32 {
        let mut r = ROOMS.lock().unwrap();
        if how & 0x8000 != 0 { let Some(i) = r.iter().position(|x| x.0 == at) else { set_error(err::PARAMETER); return 0 }; let (a, n) = r.swap_remove(i); libc::munmap(a as _, n); return 1 }
        let (a, n) = match r.iter().find(|x| x.0 == at) { Some(x) if size == 0 => *x, _ => (at & !4095, (at % 4096 + size).next_multiple_of(4096)) };
        libc::mmap(a as _, n, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0);
        1
    }
    fn VirtualProtect(at: usize, size: usize, p: u32, was: *mut u32) -> i32 {
        if let (Some(r), false) = (region(at), was.is_null()) { *was = r.2.max(1); }
        let a = at & !4095;
        if libc::mprotect(a as _, (at + size).next_multiple_of(4096) - a, prot(p)) == 0 { 1 } else { set_error(facts::ERROR_INVALID_ADDRESS); 0 }
    }
    fn VirtualQuery(at: usize, out: *mut u8, n: usize) -> usize {
        if n < 48 { set_error(facts::ERROR_BAD_LENGTH); return 0 }
        let Some((a, b, p)) = region(at) else { set_error(err::PARAMETER); return 0 };
        let whole = pe::module_at(at).map(|m| m.0).or_else(|| ROOMS.lock().unwrap().iter().find(|r| at >= r.0 && at < r.0 + r.1).map(|r| r.0));
        let (a, free) = if p == 0 { (at & !4095, true) } else { (a, false) };
        std::ptr::write_bytes(out, 0, 48);
        *(out as *mut usize) = a;
        *(out.add(8) as *mut usize) = if free { 0 } else { whole.unwrap_or(a) };
        *(out.add(16) as *mut u32) = if free { 0 } else { 4 };
        *(out.add(24) as *mut usize) = b - a;
        *(out.add(32) as *mut u32) = if free { 0x10000 } else { 0x1000 };
        *(out.add(36) as *mut u32) = p.max(1);
        *(out.add(40) as *mut u32) = if free { 0 } else if pe::module_at(at).is_some() { 0x100_0000 } else { 0x2_0000 };
        48
    }
    fn FlushInstructionCache(h: Handle, a: usize, n: usize) -> i32 { 1 }
    fn GetProcessHeap() -> Handle { HEAP }
    fn HeapCreate(f: u32, a: usize, b: usize) -> Handle { HEAP }
    fn HeapDestroy(h: Handle) -> i32 { 1 }
    fn HeapAlloc(h: Handle, f: u32, n: usize) -> usize { heap(n, f & 8 != 0) }
    fn HeapReAlloc(h: Handle, f: u32, p: usize, n: usize) -> usize { if f & 0x10 != 0 { return if n <= heap_len(p) { p } else { 0 } } heap_more(p, n, f & 8 != 0) }
    fn HeapFree(h: Handle, f: u32, p: usize) -> i32 { if p != 0 { libc::free((p - 16) as _); } 1 }
    fn HeapSize(h: Handle, f: u32, p: usize) -> usize { heap_len(p) }
    fn HeapValidate(h: Handle, f: u32, p: usize) -> i32 { 1 }
    fn HeapCompact(h: Handle, f: u32) -> usize { 1 << 20 }
    fn HeapSetInformation(h: Handle, c: u32, p: usize, n: usize) -> i32 { 1 }
    fn GlobalAlloc(f: u32, n: usize) -> usize { heap(n, f & 0x40 != 0) }
    fn GlobalReAlloc(p: usize, n: usize, f: u32) -> usize { heap_more(p, n, f & 0x40 != 0) }
    fn GlobalFree(p: usize) -> usize { if p != 0 { libc::free((p - 16) as _); } 0 }
    fn GlobalLock(p: usize) -> usize { p }
    fn GlobalUnlock(p: usize) -> i32 { set_error(0); 0 }
    fn GlobalSize(p: usize) -> usize { heap_len(p) }
    fn LocalAlloc(f: u32, n: usize) -> usize { heap(n, f & 0x40 != 0) }
    fn LocalReAlloc(p: usize, n: usize, f: u32) -> usize { heap_more(p, n, f & 0x40 != 0) }
    fn LocalFree(p: usize) -> usize { if p != 0 { libc::free((p - 16) as _); } 0 }
    fn GlobalMemoryStatusEx(m: *mut u64) -> i32 {
        let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let k = |n: &str| t.lines().find_map(|l| l.strip_prefix(n)?.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
        let (all, free, swap, swap_free) = (k("MemTotal:"), k("MemAvailable:"), k("SwapTotal:"), k("SwapFree:"));
        *(m as *mut u32).add(1) = (100 - free * 100 / all.max(1)) as u32;
        for (i, v) in [all, free, all + swap, free + swap_free, 1 << 47, 1 << 46, 0].into_iter().enumerate() { *m.add(1 + i) = v; }
        1
    }

    fn GetSystemTimeAsFileTime(t: *mut u64) { t.write_unaligned(filetime(SystemTime::now())) }
    fn GetSystemTimePreciseAsFileTime(t: *mut u64) { t.write_unaligned(filetime(SystemTime::now())) }
    fn GetSystemTime(p: *mut Parts) { *p = split(false, filetime(SystemTime::now())) }
    fn GetLocalTime(p: *mut Parts) { *p = split(true, filetime(SystemTime::now())) }
    fn FileTimeToSystemTime(t: *const u64, p: *mut Parts) -> i32 { *p = split(false, t.read_unaligned()); 1 }
    fn SystemTimeToFileTime(p: *const Parts, t: *mut u64) -> i32 { t.write_unaligned(joined(&*p)); 1 }
    fn FileTimeToLocalFileTime(a: *const u64, b: *mut u64) -> i32 { b.write_unaligned(joined(&split(true, a.read_unaligned()))); 1 }
    fn SystemTimeToTzSpecificLocalTime(z: usize, a: *const Parts, b: *mut Parts) -> i32 { *b = split(true, joined(&*a)); 1 }
    fn GetTimeZoneInformation(z: *mut u8) -> u32 { crate::system::zone(None, z) }
    fn QueryPerformanceCounter(c: *mut i64) -> i32 { *c = since_start(libc::CLOCK_MONOTONIC).as_nanos() as i64 / 100; 1 }
    fn QueryPerformanceFrequency(c: *mut i64) -> i32 { *c = 10_000_000; 1 }
    fn GetTickCount() -> u32 { since_start(libc::CLOCK_BOOTTIME).as_millis() as u32 }
    fn GetTickCount64() -> u64 { since_start(libc::CLOCK_BOOTTIME).as_millis() as u64 }
    fn GetProcessTimes(h: Handle, a: *mut u64, b: *mut u64, k: *mut u64, u: *mut u64) -> i32 {
        if let Some(Thing::Program(p)) = get(h).as_deref() { let w = p.used(); (*a, *b, *k, *u) = (filetime(p.began), if p.ended() { filetime(SystemTime::now()) } else { 0 }, w[0], w[1]); return 1 }
        if h != BAD { let Some([from, sys, own]) = crate::system::times(crate::system::id_of(h)) else { set_error(err::HANDLE); return 0 }; (*a, *b, *k, *u) = (from, 0, sys, own); return 1 }
        let Some([from, sys, own]) = crate::system::times(std::process::id()) else { set_error(err::HANDLE); return 0 };
        (*a, *b, *k, *u) = (from, 0, sys, own);
        1
    }
    // Linux counts per thread in clock ticks, which is as fine as Windows' own count. A thread that's over has no count left here, and we say so.
    fn GetThreadTimes(h: Handle, made: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32 {
        let id = match get(h).as_deref() { Some(Thing::Thread(t)) => t.id.load(SeqCst), _ if h == GetCurrentThread() => GetCurrentThreadId(), _ => 0 };
        let line = std::fs::read_to_string(format!("/proc/self/task/{id}/stat")).unwrap_or_default();
        // (the thread's name comes second, in brackets, and may hold anything: what's counted starts after the last one)
        let all: Vec<u64> = line.rsplit(')').next().unwrap_or("").split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
        if all.len() < 20 { set_error(err::HANDLE); return 0; }
        let t = |ticks: u64| ticks * 10_000_000 / libc::sysconf(libc::_SC_CLK_TCK) as u64;
        let age = (since_start(libc::CLOCK_BOOTTIME).as_nanos() as u64 / 100).saturating_sub(t(all[19]));
        (*made, *ended, *kernel, *user) = (filetime(SystemTime::now()) - age, 0, t(all[12]), t(all[11]));
        1
    }

    fn GetCommandLineW() -> *const u16 { static P: AtomicUsize = AtomicUsize::new(0); if P.load(SeqCst) == 0 { P.store(keep_w(&run::about().line) as usize, SeqCst); } P.load(SeqCst) as _ }
    fn GetCommandLineA() -> *const u8 { static P: AtomicUsize = AtomicUsize::new(0); if P.load(SeqCst) == 0 { P.store(keep_a(&run::about().line) as usize, SeqCst); } P.load(SeqCst) as _ }
    fn GetStartupInfoW(p: *mut u8) { std::ptr::write_bytes(p, 0, 104); *(p as *mut u32) = 104; for (i, h) in crate::file::three().into_iter().enumerate() { *(p.add(80 + i * 8) as *mut usize) = h; } }
    fn GetStartupInfoA(p: *mut u8) { GetStartupInfoW(p) }
    fn GetEnvironmentVariableW(k: *const u16, to: *mut u16, n: u32) -> u32 { match env_get(&wide(k)) { Some(v) => { set_error(0); put(&w(&v), to, n as usize) } None => { set_error(err::NO_ENV); 0 } } }
    fn GetEnvironmentVariableA(k: *const u8, to: *mut u8, n: u32) -> u32 { match env_get(&narrow(k)) { Some(v) => { set_error(0); put(v.as_bytes(), to, n as usize) } None => { set_error(err::NO_ENV); 0 } } }
    fn SetEnvironmentVariableW(k: *const u16, v: *const u16) -> i32 { env_set(&wide(k), (!v.is_null()).then(|| wide(v))); 1 }
    fn SetEnvironmentVariableA(k: *const u8, v: *const u8) -> i32 { env_set(&narrow(k), (!v.is_null()).then(|| narrow(v))); 1 }
    fn GetEnvironmentStringsW() -> *mut u16 { let mut all: Vec<u16> = env_all().iter().flat_map(|(k, v)| w(&format!("{k}={v}\0"))).collect(); all.push(0); Box::leak(all.into_boxed_slice()).as_mut_ptr() }
    fn FreeEnvironmentStringsW(p: usize) -> i32 { 1 }
    fn ExpandEnvironmentStringsW(t: *const u16, to: *mut u16, n: u32) -> u32 { let v = w(&expanded(&wide(t))); put(&v, to, n as usize); v.len() as u32 + 1 }
    fn ExpandEnvironmentStringsA(t: *const u8, to: *mut u8, n: u32) -> u32 { let v = expanded(&narrow(t)); put(v.as_bytes(), to, n as usize); v.len() as u32 + 1 }

    fn GetModuleHandleW(n: *const u16) -> usize { module(&wide(n)) }
    fn GetModuleHandleA(n: *const u8) -> usize { module(&narrow(n)) }
    fn GetModuleHandleExW(f: u32, n: *const u16, out: *mut usize) -> i32 { let m = if f & 4 != 0 { pe::module_at(n as usize).map_or(0, |m| m.0) } else { module(&wide(n)) }; *out = m; (m != 0) as i32 }
    fn GetModuleHandleExA(f: u32, n: *const u8, out: *mut usize) -> i32 { let m = if f & 4 != 0 { pe::module_at(n as usize).map_or(0, |m| m.0) } else { module(&narrow(n)) }; *out = m; (m != 0) as i32 }
    fn GetModuleFileNameW(h: usize, to: *mut u16, n: u32) -> u32 { let v = w(&module_path(h)); let r = put(&v, to, n as usize); if r as usize > v.len() { set_error(err::ROOM); return n } set_error(0); r }
    fn GetModuleFileNameA(h: usize, to: *mut u8, n: u32) -> u32 { let v = module_path(h); let r = put(v.as_bytes(), to, n as usize); if r as usize > v.len() { set_error(err::ROOM); return n } set_error(0); r }
    fn LoadLibraryW(n: *const u16) -> usize { open_module(&wide(n)) }
    fn LoadLibraryA(n: *const u8) -> usize { open_module(&narrow(n)) }
    fn LoadLibraryExW(n: *const u16, h: usize, f: u32) -> usize { open_module(&wide(n)) }
    fn LoadLibraryExA(n: *const u8, h: usize, f: u32) -> usize { open_module(&narrow(n)) }
    fn FreeLibrary(h: usize) -> i32 { 1 }
    fn DisableThreadLibraryCalls(h: usize) -> i32 { 1 }
    fn GetProcAddress(h: usize, n: *const u8) -> usize { function(h, n) }
    fn SetDefaultDllDirectories(f: u32) -> i32 { 1 }
    fn EncodePointer(p: usize) -> usize { p }
    fn DecodePointer(p: usize) -> usize { p }

    fn GetVersion() -> u32 { 22631 << 16 | 10 }
    fn GetVersionExW(p: *mut u32) -> i32 { *p.add(1) = 10; *p.add(2) = 0; *p.add(3) = 22631; *p.add(4) = 2; *(p.add(5) as *mut u16) = 0; 1 }
    fn GetVersionExA(p: *mut u32) -> i32 { *p.add(1) = 10; *p.add(2) = 0; *p.add(3) = 22631; *p.add(4) = 2; *(p.add(5) as *mut u8) = 0; 1 }
    fn RtlGetVersion(p: *mut u32) -> i32 { GetVersionExW(p); 0 }
    // (what programs made with Go ask for; the number of the build says in its highest bits that it's a finished one)
    fn RtlGetNtVersionNumbers(a: *mut u32, b: *mut u32, build: *mut u32) { for (p, v) in [(a, 10), (b, 0), (build, 0xf000_0000 | 22631)] { if !p.is_null() { p.write_unaligned(v); } } }
    fn RtlGetCurrentPeb() -> usize { if crate::old::on() { crate::old::peb() } else { run::peb() } }
    fn VerifyVersionInfoW(p: usize, t: u32, m: u64) -> i32 { 1 }
    fn VerSetConditionMask(m: u64, t: u32, c: u8) -> u64 { m | 1 << t.min(63) }
    fn GetSystemInfo(p: *mut u8) {
        std::ptr::write_bytes(p, 0, 48);
        let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(64);
        *(p as *mut u16) = 9;
        *(p.add(4) as *mut u32) = 4096;
        *(p.add(8) as *mut usize) = 0x10000;
        *(p.add(16) as *mut usize) = 0x7fff_fffe_ffff;
        *(p.add(24) as *mut usize) = if n == 64 { usize::MAX } else { (1 << n) - 1 };
        *(p.add(32) as *mut u32) = n as u32;
        *(p.add(36) as *mut u32) = 8664;
        *(p.add(40) as *mut u32) = 0x10000;
    }
    fn GetNativeSystemInfo(p: *mut u8) { GetSystemInfo(p) }
    fn IsWow64Process(h: Handle, r: *mut i32) -> i32 { *r = 0; 1 }
    fn GetActiveProcessorCount(g: u16) -> u32 { std::thread::available_parallelism().map_or(1, |n| n.get() as u32) }
    fn GetProcessAffinityMask(h: Handle, a: *mut usize, b: *mut usize) -> i32 { let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(63); *a = (1 << n) - 1; *b = *a; 1 }
    fn GetComputerNameA(to: *mut u8, n: *mut u32) -> i32 { let v = env_get("COMPUTERNAME").unwrap_or_default(); let r = put(v.as_bytes(), to, *n as usize); *n = r; (r as usize == v.len()) as i32 }
    fn GetComputerNameW(to: *mut u16, n: *mut u32) -> i32 { let v = w(&env_get("COMPUTERNAME").unwrap_or_default()); let r = put(&v, to, *n as usize); *n = r; (r as usize == v.len()) as i32 }
    fn GetSystemDirectoryW(to: *mut u16, n: u32) -> u32 { put(&w("C:\\Windows\\System32"), to, n as usize) }
    fn GetSystemDirectoryA(to: *mut u8, n: u32) -> u32 { put(b"C:\\Windows\\System32", to, n as usize) }
    fn GetWindowsDirectoryW(to: *mut u16, n: u32) -> u32 { put(&w("C:\\Windows"), to, n as usize) }
    fn GetWindowsDirectoryA(to: *mut u8, n: u32) -> u32 { put(b"C:\\Windows", to, n as usize) }

    fn GetACP() -> u32 { 65001 }
    fn GetOEMCP() -> u32 { 65001 }
    fn GetCPInfo(page: u32, p: *mut u8) -> i32 { std::ptr::write_bytes(p, 0, 20); *(p as *mut u32) = if page == 1252 { 1 } else { 4 }; *p.add(4) = b'?'; 1 }
    fn IsValidCodePage(p: u32) -> i32 { matches!(p, 0 | 1 | 437 | 1252 | 28591 | 65001) as i32 }
    fn IsDBCSLeadByteEx(p: u32, b: u8) -> i32 { 0 }
    fn IsDBCSLeadByte(b: u8) -> i32 { 0 }
    fn MultiByteToWideChar(page: u32, f: u32, from: *const u8, n: i32, to: *mut u16, room: i32) -> i32 {
        if from.is_null() || n == 0 { set_error(err::PARAMETER); return 0 }
        let b = std::slice::from_raw_parts(from, len_of(from, n));
        if f & 8 != 0 && page != 1252 && std::str::from_utf8(b).is_err() { set_error(facts::ERROR_NO_UNICODE_TRANSLATION); return 0 }
        let v = to_wide(page, b);
        if room == 0 { return v.len() as i32 }
        if v.len() > room as usize { set_error(err::ROOM); return 0 }
        std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len());
        v.len() as i32
    }
    fn WideCharToMultiByte(page: u32, f: u32, from: *const u16, n: i32, to: *mut u8, room: i32, other: *const u8, used: *mut i32) -> i32 {
        if from.is_null() || n == 0 { set_error(err::PARAMETER); return 0 }
        if !used.is_null() { *used = 0; }
        let v = to_bytes(page, std::slice::from_raw_parts(from, len_of(from, n)));
        if room == 0 { return v.len() as i32 }
        if v.len() > room as usize { set_error(err::ROOM); return 0 }
        std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len());
        v.len() as i32
    }
    fn CompareStringW(l: u32, f: u32, a: *const u16, n: i32, b: *const u16, m: i32) -> i32 {
        let s = |p: *const u16, n: i32| if n < 0 { wide(p) } else { String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize)) };
        order(&s(a, n), &s(b, m), f & 1 != 0)
    }
    fn CompareStringEx(l: *const u16, f: u32, a: *const u16, n: i32, b: *const u16, m: i32, x: usize, y: usize, z: usize) -> i32 { CompareStringW(0, f, a, n, b, m) }
    fn CompareStringOrdinal(a: *const u16, n: i32, b: *const u16, m: i32, no_case: i32) -> i32 { CompareStringW(0, no_case as u32, a, n, b, m) }
    fn LCMapStringW(l: u32, f: u32, a: *const u16, n: i32, to: *mut u16, room: i32) -> i32 {
        let v = mapped(f, std::slice::from_raw_parts(a, len_of(a, n)));
        if room == 0 { return v.len() as i32 }
        if v.len() > room as usize { set_error(err::ROOM); return 0 }
        std::ptr::copy_nonoverlapping(v.as_ptr(), to, v.len());
        v.len() as i32
    }
    fn LCMapStringEx(l: *const u16, f: u32, a: *const u16, n: i32, to: *mut u16, room: i32, x: usize, y: usize, z: usize) -> i32 { LCMapStringW(0, f, a, n, to, room) }
    fn GetStringTypeW(k: u32, a: *const u16, n: i32, to: *mut u16) -> i32 { for i in 0..len_of(a, n) { *to.add(i) = if k == 1 { kinds(*a.add(i)) } else { 0 }; } 1 }
    fn GetUserDefaultLCID() -> u32 { 0x409 }
    fn SetHandleCount(n: u32) -> u32 { n }
    fn GetSystemDefaultLCID() -> u32 { 0x409 }
    fn GetUserDefaultLangID() -> u16 { 0x409 }
    fn GetUserDefaultUILanguage() -> u16 { 0x409 }
    fn GetSystemDefaultLangID() -> u16 { 0x409 }
    fn GetUserDefaultLocaleName(to: *mut u16, n: i32) -> i32 { put(&w("en-US"), to, n as usize) as i32 + 1 }
    fn IsValidLocale(l: u32, f: u32) -> i32 { 1 }
    fn IsValidLocaleName(l: *const u16) -> i32 { 1 }
    fn GetLocaleInfoW(l: u32, k: u32, to: *mut u16, n: i32) -> i32 { let v = match k & 0xffff { 0x0e => ".", 0x0f => ",", 0x1004 | 0x0b => "65001", 0x59 => "en", 0x5a => "US", 0x5c => "en-US", 0x1001 => "English", 0x1002 => "United States", _ => { set_error(err::PARAMETER); return 0 } }; let v = w(v); if n > 0 { put(&v, to, n as usize); } v.len() as i32 + 1 }
    fn GetLocaleInfoEx(l: *const u16, k: u32, to: *mut u16, n: i32) -> i32 { GetLocaleInfoW(0, k, to, n) }
    fn FormatMessageW(f: u32, from: *const u16, id: u32, lang: u32, to: *mut u16, n: u32, args: *const usize) -> u32 {
        let Some(t) = message(f, from, id, args) else { return 0 };
        let v = w(&t);
        if f & 0x100 != 0 { let p = heap((v.len() + 1) * 2, true); *(to as *mut usize) = p; return put(&v, p as *mut u16, v.len() + 1) }
        if v.len() + 1 > n as usize { set_error(err::ROOM); return 0 }
        put(&v, to, n as usize)
    }
    fn FormatMessageA(f: u32, from: *const u8, id: u32, lang: u32, to: *mut u8, n: u32, args: *const usize) -> u32 {
        let own = if f & 0x400 != 0 { let mut v = w(&narrow(from)); v.push(0); v } else { vec![0] };
        let Some(t) = message(f, own.as_ptr(), id, args) else { return 0 };
        if f & 0x100 != 0 { let p = heap(t.len() + 1, true); *(to as *mut usize) = p; return put(t.as_bytes(), p as *mut u8, t.len() + 1) }
        if t.len() + 1 > n as usize { set_error(err::ROOM); return 0 }
        put(t.as_bytes(), to, n as usize)
    }
    fn lstrlenW(t: *const u16) -> i32 { if t.is_null() { 0 } else { len_of(t, -1) as i32 - 1 } }
    fn lstrlenA(t: *const u8) -> i32 { if t.is_null() { 0 } else { len_of(t, -1) as i32 - 1 } }
    fn lstrcmpiW(a: *const u16, b: *const u16) -> i32 { order(&wide(a), &wide(b), true) - 2 }
    fn lstrcmpW(a: *const u16, b: *const u16) -> i32 { order(&wide(a), &wide(b), false) - 2 }
    fn lstrcmpiA(a: *const u8, b: *const u8) -> i32 { order(&narrow(a), &narrow(b), true) - 2 }
    fn lstrcpyW(to: *mut u16, t: *const u16) -> *mut u16 { std::ptr::copy(t, to, len_of(t, -1)); to }
    fn lstrcatW(to: *mut u16, t: *const u16) -> *mut u16 { std::ptr::copy(t, to.add(len_of(to, -1) - 1), len_of(t, -1)); to }
    fn MulDiv(a: i32, b: i32, c: i32) -> i32 { if c == 0 { return -1 } let p = a as i64 * b as i64; let h = c as i64 / 2; ((if (p < 0) == (c < 0) { p + h } else { p - h }) / c as i64) as i32 }
    fn Beep(a: u32, b: u32) -> i32 { 1 }
}
