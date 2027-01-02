//! The rest of kernel32: other programs, drives, timers, work that's given away, links.

use std::{collections::VecDeque, os::unix::fs::{MetadataExt, PermissionsExt}, path::PathBuf, sync::{atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst}, Arc, Condvar, Mutex}, time::{Duration, Instant, SystemTime}};

use crate::{facts, file, k32::{self, other, Other, Thing}, path, run, sync, unwind, win::*};

// ---- other programs: only Windows ones that run the way this one does, so none can look at or stop anything else of yours
struct Someone(u32);
impl Other for Someone { fn ready(&self, _: bool) -> bool { !alive(self.0) } fn again(&self) -> Option<Duration> { Some(Duration::from_millis(10)) } }
fn alive(pid: u32) -> bool { std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.rsplit(") ").next().unwrap_or("Z").starts_with(['Z', 'X'])) }
fn ours(pid: u32) -> bool { pid == std::process::id() || matches!((std::fs::read_link(format!("/proc/{pid}/exe")), std::env::current_exe()), (Ok(a), Ok(b)) if a == b) }
pub fn ourselves() -> Arc<Thing> { Arc::new(Thing::Other(Box::new(Someone(std::process::id())))) }
pub fn id_of(h: Handle) -> u32 { other(h, |s: &Someone| s.0).unwrap_or(0) }
pub fn ended_with(h: Handle) -> u32 { if id_of(h) != 0 && alive(id_of(h)) { 259 } else { 0 } }
pub fn stop(h: Handle) -> i32 { match id_of(h) { 0 => 0, p if p == std::process::id() => run::end(1), p => if ours(p) { unsafe { (libc::kill(p as i32, libc::SIGKILL) == 0) as i32 } } else { set_error(err::DENIED); 0 } } }

/// When one began and how long it has worked, in the system and by itself: in tenths of a microsecond.
pub fn times(pid: u32) -> Option<[u64; 3]> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let f: Vec<&str> = stat.rsplit(") ").next()?.split(' ').collect();
    let n = |i: usize| f.get(i)?.parse::<u64>().ok();
    let one = 10_000_000 / unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    Some([started() + n(19)? * one, n(12)? * one, n(11)? * one])
}
/// When the PC was started, as Linux says it once and for all: worked out of the clock each time, one and the same program would have begun a little earlier
/// or later whenever it's asked, and that's what others know it by.
fn started() -> u64 {
    static S: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        let t = std::fs::read_to_string("/proc/stat").unwrap_or_default();
        let s = t.lines().find_map(|l| l.strip_prefix("btime ")?.trim().parse::<u64>().ok());
        k32::filetime(s.map_or_else(|| SystemTime::now() - std::time::Duration::from_millis(unsafe { k32::GetTickCount64() }), |s| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s)))
    })
}
struct Shot { pid: u32, from: u32, threads: u32, name: String }
struct Shots(Mutex<(Vec<Shot>, usize)>);
impl Other for Shots {}
/// Who started a Windows program from outside (the desktop, a terminal). Programs look for who started them, and take one that isn't there for one that's gone.
fn outside(pid: u32) -> bool { !ours(pid) && everybody().iter().any(|s| s.pid == pid) }
fn everybody() -> Vec<Shot> {
    let mut all: Vec<Shot> = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        if !ours(pid) || !alive(pid) { return None }
        let stat = std::fs::read_to_string(e.path().join("stat")).ok()?;
        let f: Vec<&str> = stat.rsplit(") ").next()?.split(' ').collect();
        let line = std::fs::read(e.path().join("cmdline")).ok()?;
        let name = String::from_utf8_lossy(line.split(|b| *b == 0).nth(1)?).rsplit(['/', '\\']).next()?.to_string();
        Some(Shot { pid, from: f.get(1)?.parse().ok()?, threads: f.get(17)?.parse().unwrap_or(1), name })
    }).collect();
    // (what it's called on Linux says nothing to them: it's what Windows has in that place)
    let mut more: Vec<u32> = all.iter().map(|s| s.from).filter(|f| *f > 1 && !all.iter().any(|s| s.pid == *f)).collect();
    more.sort();
    more.dedup();
    let name = if unsafe { libc::isatty(0) } == 1 { "cmd.exe" } else { "explorer.exe" };
    all.extend(more.into_iter().filter(|p| alive(*p)).map(|pid| Shot { pid, from: 0, threads: 1, name: name.into() }));
    all.sort_by_key(|s| s.pid);
    all
}
/// What runs, for tasklist: its name, its number and how much memory it has, in KB.
pub fn tasks() -> Vec<(String, u32, u64)> { everybody().into_iter().map(|s| { let kb = std::fs::read_to_string(format!("/proc/{}/status", s.pid)).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("VmRSS:")?.trim().split(' ').next()?.parse().ok())).unwrap_or(0); (s.name, s.pid, kb) }).collect() }
/// Each one and who started it.
pub fn parents() -> Vec<(u32, u32)> { everybody().into_iter().map(|s| (s.pid, s.from)).collect() }
/// Ends one of ours at once. Who started us from outside isn't ours to end.
pub fn kill(pid: u32) -> bool { ours(pid) && unsafe { libc::kill(pid as i32, libc::SIGKILL) == 0 } }
// PROCESSENTRY32: size 0, use 4, id 8, heap 16, module 24, threads 28, from 32, priority 36, flags 40, name 44 (from the heap on 8 less in 32 bit)
unsafe fn shot(h: Handle, to: *mut u8, begin: bool, wide_ones: bool) -> i32 {
    let r = other(h, |s: &Shots| {
        let mut s = s.0.lock().unwrap();
        if begin { s.1 = 0; }
        let Some(x) = s.0.get(s.1) else { return false };
        let less = if crate::old::on() { 8 } else { 0 };
        std::ptr::write_bytes(to.add(4), 0, 40 - less);
        *(to.add(8) as *mut u32) = x.pid;
        let to = to.sub(less);
        for (o, v) in [(28, x.threads), (32, x.from), (36, 8)] { *(to.add(o) as *mut u32) = v; }
        if wide_ones { put(&w(&x.name), to.add(44) as *mut u16, 260); } else { put(x.name.as_bytes(), to.add(44), 260); }
        s.1 += 1;
        true
    });
    match r { Some(true) => 1, Some(false) => { set_error(err::NO_MORE); 0 } None => 0 }
}

// ---- several programs as one (a job): who's in it, and that they end together when that's asked for
struct Team { all: Mutex<Vec<Arc<Thing>>>, together: std::sync::atomic::AtomicBool }
impl Other for Team { fn ready(&self, _: bool) -> bool { false } }
impl Team { fn new() -> Thing { Thing::Other(Box::new(Team { all: Mutex::new(Vec::new()), together: false.into() })) } fn stop(&self) { for t in self.all.lock().unwrap().iter() { if let Thing::Program(p) = &**t { p.stop(); } } } }
impl Drop for Team { fn drop(&mut self) { if self.together.load(SeqCst) { self.stop(); } } }

// ---- timers
struct Timer { at: Mutex<Option<Instant>>, every: AtomicU32, by_hand: bool }
impl Other for Timer {
    fn ready(&self, take: bool) -> bool {
        let mut a = self.at.lock().unwrap();
        let yes = a.is_some_and(|a| Instant::now() >= a);
        let every = self.every.load(SeqCst);
        if yes && take { if every > 0 { *a = a.map(|a| a + Duration::from_millis(every as u64)); } else if !self.by_hand { *a = None; } }
        yes
    }
    fn again(&self) -> Option<Duration> { Some(self.at.lock().unwrap().map_or(Duration::from_secs(1), |a| a.saturating_duration_since(Instant::now()).max(Duration::from_micros(50)))) }
}
/// How long until a time that's said the Windows way: less than 0 from now on, else since 1601.
pub fn until(t: i64) -> Duration { if t <= 0 { Duration::from_nanos(t.unsigned_abs().saturating_mul(100)) } else { k32::from_filetime(t as u64).duration_since(SystemTime::now()).unwrap_or_default() } }
fn timer(by_hand: bool, name: String) -> Handle { k32::named(name, || Thing::Other(Box::new(Timer { at: Mutex::new(None), every: AtomicU32::new(0), by_hand }))) }

// ---- work that's given away: as many threads as there's work that waits, and they go when there's none
struct Pool { work: VecDeque<Box<dyn FnOnce() + Send>>, idle: usize, all: usize }
static POOL: (Mutex<Pool>, Condvar) = (Mutex::new(Pool { work: VecDeque::new(), idle: 0, all: 0 }), Condvar::new());
unsafe extern "win64" fn worker(_: usize) -> u32 {
    let mut p = POOL.0.lock().unwrap();
    loop {
        if let Some(w) = p.work.pop_front() { drop(p); w(); p = POOL.0.lock().unwrap(); continue }
        p.idle += 1;
        let (q, r) = POOL.1.wait_timeout(p, Duration::from_secs(10)).unwrap();
        p = q;
        p.idle -= 1;
        if r.timed_out() && p.work.is_empty() { p.all -= 1; return 0 }
    }
}
fn give_away(w: Box<dyn FnOnce() + Send>) {
    let mut p = POOL.0.lock().unwrap();
    p.work.push_back(w);
    if p.idle < p.work.len() && p.all < 500 { p.all += 1; drop(p); let _ = run::thread(worker as *const () as usize, 0, 1 << 20, |_| {}, |_| {}); } else { POOL.1.notify_one(); }
}
/// PTP_WORK, PTP_TIMER and PTP_WAIT are all this.
struct Job { f: usize, with: usize, going: Mutex<usize>, bell: Condvar, turn: AtomicUsize, off: AtomicU32 }
type Call = extern "win64" fn(usize, usize, usize, usize);
impl Job {
    fn new(f: usize, with: usize) -> usize { Arc::into_raw(Arc::new(Job { f, with, going: Mutex::new(0), bell: Condvar::new(), turn: AtomicUsize::new(0), off: AtomicU32::new(0) })) as usize }
    unsafe fn of(p: usize) -> Arc<Job> { Arc::increment_strong_count(p as *const Job); Arc::from_raw(p as *const Job) }
    fn run(self: &Arc<Self>, said: usize) {
        *self.going.lock().unwrap() += 1;
        let me = self.clone();
        give_away(Box::new(move || {
            if me.off.load(SeqCst) == 0 { let mut after = [0usize; 2]; let f: Call = unsafe { std::mem::transmute(me.f) }; f(&mut after as *mut _ as usize, me.with, Arc::as_ptr(&me) as usize, said); if after[0] != 0 { sync::set(after[0]); } }
            *me.going.lock().unwrap() -= 1;
            me.bell.notify_all();
        }));
    }
    fn wait(&self, off: bool) { if off { self.off.store(1, SeqCst); } let mut g = self.going.lock().unwrap(); while *g > 0 { g = crate::halt::rests(|| self.bell.wait(g).unwrap()); } self.off.store(0, SeqCst); }
}

// ---- drives
/// The volume's name for a drive is its letter: nothing else stands for it here.
fn volume(l: char) -> String { format!("\\\\?\\Volume{{62726163-6b68-6f72-6e00-0000000000{:02x}}}\\", l as u32) }
fn letters() -> Vec<char> { let l = path::places().letters(); (b'A'..=b'Z').filter(|c| l >> (c - b'A') & 1 != 0).map(char::from).collect() }
fn letter_of(v: &str) -> Option<char> { letters().into_iter().find(|l| volume(*l).trim_end_matches('\\').eq_ignore_ascii_case(v.trim_end_matches('\\'))) }
struct Volumes(Mutex<usize>);
impl Other for Volumes {}
fn serial(p: &std::path::Path) -> u32 { std::fs::metadata(p).map_or(0, |m| m.dev() as u32 ^ 0x4252_4143) }
fn link(new: &str, old: &str) -> i32 { let p = path::real(new); file::done(&p, std::fs::hard_link(path::real(old), &p)) }
fn soft_link(new: &str, old: &str) -> u8 {
    let p = path::real(new);
    // (one that says where it leads from where it is stays that way)
    let to = if old.contains(':') || old.starts_with(['\\', '/']) { path::real(old) } else { PathBuf::from(old.replace('\\', "/")) };
    file::done(&p, std::os::unix::fs::symlink(to, &p)) as u8
}

/// TIME_ZONE_INFORMATION: when summer time begins and ends is found by looking through the year.
pub unsafe fn zone(year: Option<i32>, z: *mut u8) -> u32 {
    std::ptr::write_bytes(z, 0, 172);
    let at = |t: i64| { let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut m); m };
    let now = libc::time(std::ptr::null_mut());
    let mut first: libc::tm = std::mem::zeroed();
    first.tm_year = year.map_or(at(now).tm_year, |y| y - 1900);
    first.tm_mday = 1;
    let begin = libc::timegm(&mut first);
    let (mut usual, mut summer, mut names) = (at(begin).tm_gmtoff, None, [String::new(), String::new()]);
    let mut t = begin;
    while t < begin + 366 * 86400 {
        let (a, b) = (at(t), at(t + 86400));
        names[(a.tm_isdst > 0) as usize] = std::ffi::CStr::from_ptr(a.tm_zone).to_string_lossy().into_owned();
        if a.tm_isdst > 0 { summer = Some(a.tm_gmtoff); } else { usual = a.tm_gmtoff; }
        if (a.tm_isdst > 0) != (b.tm_isdst > 0) {
            let (mut lo, mut hi) = (t, t + 86400);
            while hi - lo > 1 { let m = (lo + hi) / 2; if (at(m).tm_isdst > 0) == (a.tm_isdst > 0) { lo = m } else { hi = m } }
            // (said in the clock's time from before the change, as the nth weekday of a month: 5 is the last)
            let d = at(lo);
            let mut full = d;
            full.tm_sec += 1;
            let whole = libc::timegm(&mut full);
            let mut c: libc::tm = std::mem::zeroed();
            libc::gmtime_r(&whole, &mut c);
            let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][c.tm_mon as usize];
            let nth = if c.tm_mday + 7 > days { 5 } else { (c.tm_mday - 1) / 7 + 1 };
            let to = z.add(if b.tm_isdst > 0 { 152 } else { 68 }) as *mut u16;
            for (i, v) in [0, c.tm_mon as u16 + 1, c.tm_wday as u16, nth as u16, c.tm_hour as u16, c.tm_min as u16, 0, 0].into_iter().enumerate() { to.add(i).write_unaligned(v); }
        }
        t += 86400;
    }
    (z as *mut i32).write_unaligned(-(usual / 60) as i32);
    (z.add(168) as *mut i32).write_unaligned(-(summer.map_or(0, |s| s - usual) / 60) as i32);
    put(&w(&names[0]), z.add(4) as *mut u16, 32);
    put(&w(if summer.is_some() { &names[1] } else { &names[0] }), z.add(88) as *mut u16, 32);
    if summer.is_none() { 0 } else if at(now).tm_isdst > 0 { 2 } else { 1 }
}

/// A date or a time the way a pattern says: yyyy, MMMM, dddd, hh, tt and the like, what's between ' as it is.
fn pattern(how: &str, p: &k32::Parts) -> String {
    use crate::crt_more::{DAYS, MONTHS};
    let c: Vec<char> = how.chars().collect();
    let (mut o, mut i) = (String::new(), 0);
    while i < c.len() {
        if c[i] == '\'' { i += 1; while i < c.len() && !(c[i] == '\'' && c.get(i + 1) != Some(&'\'')) { if c[i] == '\'' { i += 1; } o.push(c[i]); i += 1; } i += 1; continue }
        let n = c[i..].iter().take_while(|x| **x == c[i]).count();
        let two = |v: u16| if n > 1 { format!("{v:02}") } else { v.to_string() };
        let (day, month) = (DAYS[p[2] as usize % 7], MONTHS[(p[1] as usize + 11) % 12]);
        o += &match (c[i], n) { ('y', 1 | 2) => two(p[0] % 100), ('y', _) => format!("{:04}", p[0]), ('M', 1 | 2) => two(p[1]), ('M', 3) => month[..3].into(), ('M', _) => month.into(), ('d', 1 | 2) => two(p[3]), ('d', 3) => day[..3].into(), ('d', _) => day.into(), ('h', _) => two((p[4] + 11) % 12 + 1), ('H', _) => two(p[4]), ('m', _) => two(p[5]), ('s', _) => two(p[6]), ('t', n) => (if p[4] < 12 { "AM" } else { "PM" })[..n.min(2)].into(), (x, n) => x.to_string().repeat(n) };
        i += n;
    }
    o
}
unsafe fn said(how: &str, t: *const k32::Parts, to: *mut u16, n: i32) -> i32 { let p = if t.is_null() { let mut p: k32::Parts = [0; 8]; k32::GetLocalTime(&mut p); p } else { t.read_unaligned() }; let v = w(&pattern(how, &p)); if n == 0 { return v.len() as i32 + 1 } if v.len() >= n as usize { set_error(err::ROOM); return 0 } put(&v, to, n as usize) as i32 + 1 }

win! {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle { if !alive(pid) { set_error(err::PARAMETER); return 0 } if !ours(pid) && !(access & !0x10_1000 == 0 && outside(pid)) { set_error(err::DENIED); return 0 } k32::add(Thing::Other(Box::new(Someone(pid)))) }
    fn CreateToolhelp32Snapshot(what: u32, pid: u32) -> Handle { if what & 2 == 0 && what & 0x18 != 0 && (pid == 0 || pid == std::process::id()) { return crate::modern::inside() } if what & 2 == 0 { set_error(facts::ERROR_NOT_SUPPORTED); return BAD } k32::add(Thing::Other(Box::new(Shots(Mutex::new((everybody(), 0)))))) }
    fn Process32First(h: Handle, to: *mut u8) -> i32 { shot(h, to, true, false) }
    fn Process32Next(h: Handle, to: *mut u8) -> i32 { shot(h, to, false, false) }
    fn Process32FirstW(h: Handle, to: *mut u8) -> i32 { shot(h, to, true, true) }
    fn Process32NextW(h: Handle, to: *mut u8) -> i32 { shot(h, to, false, true) }
    fn ReadProcessMemory(h: Handle, from: usize, to: usize, n: usize, got: *mut usize) -> i32 {
        let pid = if h == BAD { std::process::id() } else { match k32::GetProcessId(h) { 0 => return 0, p => p } };
        let (a, b) = (libc::iovec { iov_base: to as _, iov_len: n }, libc::iovec { iov_base: from as _, iov_len: n });
        let k = libc::process_vm_readv(pid as i32, &a, 1, &b, 1, 0);
        if !got.is_null() { *got = k.max(0) as usize; }
        if k == n as isize { 1 } else { set_error(facts::ERROR_PARTIAL_COPY); 0 }
    }
    fn QueryFullProcessImageNameW(h: Handle, f: u32, to: *mut u16, n: *mut u32) -> i32 {
        let pid = if h == BAD { std::process::id() } else { k32::GetProcessId(h) };
        let line = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let name = if pid == std::process::id() { run::about().file.clone() } else { PathBuf::from(String::from_utf8_lossy(line.split(|b| *b == 0).nth(1).unwrap_or_default()).into_owned()) };
        let v = w(&path::show(&name));
        if v.len() >= *n as usize { set_error(err::ROOM); return 0 }
        *n = put(&v, to, *n as usize);
        1
    }

    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32 {
        let t = std::fs::read_to_string("/proc/stat").unwrap_or_default();
        let v: Vec<u64> = t.lines().next().unwrap_or("").split_whitespace().skip(1).filter_map(|n| n.parse().ok()).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0) * 100_000;
        for (p, x) in [(idle, g(3) + g(4)), (kernel, g(2) + g(3) + g(4) + g(5) + g(6)), (user, g(0) + g(1))] { if !p.is_null() { p.write_unaligned(x); } }
        1
    }
    fn GetTimeZoneInformationForYear(year: u16, dynamic: usize, z: *mut u8) -> i32 { zone(Some(year as i32), z); 1 }
    // (DYNAMIC_TIME_ZONE_INFORMATION is the same with a name for the registry behind it)
    fn GetDynamicTimeZoneInformation(z: *mut u8) -> u32 { std::ptr::write_bytes(z.add(172), 0, 260); zone(None, z) }
    fn SetSystemTime(t: usize) -> i32 { set_error(facts::ERROR_PRIVILEGE_NOT_HELD); 0 }
    fn LocalFileTimeToFileTime(a: *const u64, b: *mut u64) -> i32 { let t = a.read_unaligned(); let mut g = 0u64; k32::FileTimeToLocalFileTime(a, &mut g); let by = g.wrapping_sub(t); let u = t.wrapping_sub(by); let mut g = 0u64; k32::FileTimeToLocalFileTime(&u, &mut g); b.write_unaligned(u.wrapping_add(t.wrapping_sub(g))); 1 }
    fn TzSpecificLocalTimeToSystemTime(z: usize, a: *const k32::Parts, b: *mut k32::Parts) -> i32 { let (mut f, mut u) = (0u64, 0u64); k32::SystemTimeToFileTime(a, &mut f); LocalFileTimeToFileTime(&f, &mut u); k32::FileTimeToSystemTime(&u, b) }

    fn CreateWaitableTimerExW(sec: usize, name: *const u16, flags: u32, access: u32) -> Handle { timer(flags & 1 != 0, wide(name)) }
    fn CreateWaitableTimerW(sec: usize, by_hand: i32, name: *const u16) -> Handle { timer(by_hand != 0, wide(name)) }
    fn CreateWaitableTimerA(sec: usize, by_hand: i32, name: *const u8) -> Handle { timer(by_hand != 0, narrow(name)) }
    fn SetProcessPriorityBoost(h: Handle, off: i32) -> i32 { 1 }
    // (waiting for oneself is how programs made with Go sleep for less than a millisecond)
    fn NtWaitForSingleObject(h: Handle, alert: u8, at: *const i64) -> i32 {
        if alert != 0 && crate::later::called() { return 0xc0 }
        let left = (!at.is_null()).then(|| until(at.read_unaligned()));
        if let (true, Some(t)) = (h == usize::MAX, left) { if t.is_zero() { std::thread::yield_now(); } else { crate::halt::rests(|| std::thread::sleep(t)); } return 0x102 }
        match crate::sync::wait(&[h], false, left.map_or(u32::MAX, |t| t.as_nanos().div_ceil(1_000_000).min(u32::MAX as u128 - 1) as u32)) { u32::MAX => 0xc000_0008u32 as i32, n => n as i32 }
    }
    fn SetWaitableTimer(h: Handle, at: *const i64, every: i32, f: usize, with: usize, wake: i32) -> i32 { if f != 0 { set_error(facts::ERROR_NOT_SUPPORTED); return 0 } other(h, |t: &Timer| { *t.at.lock().unwrap() = Some(Instant::now() + until(at.read_unaligned())); t.every.store(every.max(0) as u32, SeqCst); sync::ring(); }).is_some() as i32 }
    fn SetWaitableTimerEx(h: Handle, at: *const i64, every: i32, f: usize, with: usize, why: usize, late: u32) -> i32 { SetWaitableTimer(h, at, every, f, with, 0) }
    fn CancelWaitableTimer(h: Handle) -> i32 { other(h, |t: &Timer| *t.at.lock().unwrap() = None).is_some() as i32 }

    fn CreateThreadpoolWork(f: Back, with: usize, e: usize) -> usize { Job::new(f, with) }
    fn SubmitThreadpoolWork(p: usize) { Job::of(p).run(0) }
    fn WaitForThreadpoolWorkCallbacks(p: usize, off: i32) { Job::of(p).wait(off != 0) }
    fn CloseThreadpoolWork(p: usize) { drop(Arc::from_raw(p as *const Job)) }
    fn TrySubmitThreadpoolCallback(f: Back, with: usize, e: usize) -> i32 { give_away(Box::new(move || { let mut after = [0usize; 2]; let f: extern "win64" fn(usize, usize) = std::mem::transmute(f); f(&mut after as *mut _ as usize, with); if after[0] != 0 { sync::set(after[0]); } })); 1 }
    fn SetEventWhenCallbackReturns(i: usize, h: Handle) { *(i as *mut usize) = h }
    fn FreeLibraryWhenCallbackReturns(i: usize, m: usize) {}
    fn CreateThreadpoolTimer(f: Back, with: usize, e: usize) -> usize { Job::new(f, with) }
    fn SetThreadpoolTimer(p: usize, at: *const i64, every: u32, late: u32) {
        let j = Job::of(p);
        let turn = j.turn.fetch_add(1, SeqCst) + 1;
        if at.is_null() { return }
        let mut next = Instant::now() + until(at.read_unaligned());
        // (one thread of ours waits; a new time makes the old one end)
        std::thread::spawn(move || loop {
            while Instant::now() < next { if j.turn.load(SeqCst) != turn { return } std::thread::sleep(next.saturating_duration_since(Instant::now()).min(Duration::from_millis(50))); }
            if j.turn.load(SeqCst) != turn { return }
            j.run(0);
            if every == 0 { return }
            next += Duration::from_millis(every as u64);
        });
    }
    fn WaitForThreadpoolTimerCallbacks(p: usize, off: i32) { Job::of(p).wait(off != 0) }
    fn CloseThreadpoolTimer(p: usize) { let j = Arc::from_raw(p as *const Job); j.turn.fetch_add(1, SeqCst); }
    fn CreateThreadpoolWait(f: Back, with: usize, e: usize) -> usize { Job::new(f, with) }
    fn SetThreadpoolWait(p: usize, h: Handle, at: *const i64) {
        let j = Job::of(p);
        let turn = j.turn.fetch_add(1, SeqCst) + 1;
        if h == 0 { return }
        let end = (!at.is_null()).then(|| Instant::now() + until(at.read_unaligned()));
        give_away(Box::new(move || loop {
            if j.turn.load(SeqCst) != turn { return }
            let r = sync::wait(&[h], false, 50);
            if r == 0 || end.is_some_and(|e| Instant::now() >= e) { j.run(r as usize); return }
        }));
    }
    fn WaitForThreadpoolWaitCallbacks(p: usize, off: i32) { Job::of(p).wait(off != 0) }
    fn CloseThreadpoolWait(p: usize) { let j = Arc::from_raw(p as *const Job); j.turn.fetch_add(1, SeqCst); }

    fn GetCurrentProcessorNumber() -> u32 { libc::sched_getcpu().max(0) as u32 }
    fn FlushProcessWriteBuffers() { libc::syscall(libc::SYS_membarrier, 1, 0); std::sync::atomic::fence(SeqCst) }
    fn CreateJobObjectW(sec: usize, name: *const u16) -> Handle { k32::named(wide(name), Team::new) }
    fn CreateJobObjectA(sec: usize, name: *const u8) -> Handle { k32::named(narrow(name), Team::new) }
    // (what such a program starts itself isn't in it, and this program can't be put in one)
    fn AssignProcessToJobObject(h: Handle, program: Handle) -> i32 { let Some(t) = k32::get(program).filter(|t| matches!(**t, Thing::Program(_))) else { set_error(if program == BAD { err::DENIED } else { err::HANDLE }); return 0 }; other(h, |j: &Team| j.all.lock().unwrap().push(t)).is_some() as i32 }
    fn TerminateJobObject(h: Handle, code: u32) -> i32 { other(h, Team::stop).is_some() as i32 }
    // Of its limits only "they all end when it's closed" is one we have.
    fn SetInformationJobObject(h: Handle, kind: u32, from: *const u32, n: u32) -> i32 { if !matches!(kind, 2 | 9) { set_error(facts::ERROR_NOT_SUPPORTED); return 0 } let limits = *from.add(4); if limits & !0x2c00 != 0 { set_error(facts::ERROR_NOT_SUPPORTED); return 0 } other(h, |j: &Team| j.together.store(limits & 0x2000 != 0, SeqCst)).is_some() as i32 }
    fn QueryInformationJobObject(h: Handle, kind: u32, to: *mut u64, n: u32, got: *mut u32) -> i32 {
        if kind != 1 || n < 48 { set_error(if kind == 1 { 24 } else { 50 }); return 0 }
        let Some((used, all, on)) = other(h, |j: &Team| { let a = j.all.lock().unwrap(); a.iter().fold(([0u64; 2], a.len(), 0), |mut s, t| { if let Thing::Program(p) = &**t { let u = p.used(); s.0[0] += u[0]; s.0[1] += u[1]; s.2 += !p.ended() as usize; } s }) }) else { return 0 };
        for (i, v) in [used[1], used[0], used[1], used[0], (all as u64) << 32, on as u64].into_iter().enumerate() { to.add(i).write_unaligned(v); }
        if !got.is_null() { *got = 48; }
        1
    }
    fn IsProcessInJob(h: Handle, job: Handle, yes: *mut i32) -> i32 { *yes = 0; 1 }
    fn GetLargePageMinimum() -> usize { 0 }
    fn InitializeProcThreadAttributeList(l: usize, n: u32, f: u32, size: *mut usize) -> i32 { let need = 48 + n as usize * 24; let had = *size; *size = need; if l == 0 || had < need { set_error(err::ROOM); return 0 } std::ptr::write_bytes(l as *mut u8, 0, need); 1 }
    // (which handles the other program gets, and who started it: here it gets those that are for it anyway)
    fn UpdateProcThreadAttribute(l: usize, f: u32, what: usize, v: usize, n: usize, a: usize, b: usize) -> i32 { if matches!(what, 0x20002 | 0x20007) { 1 } else { set_error(facts::ERROR_NOT_SUPPORTED); 0 } }
    fn DeleteProcThreadAttributeList(l: usize) {}
    fn AddVectoredExceptionHandler(first: u32, f: Back) -> usize { unwind::first_word(f, first != 0) }
    fn RemoveVectoredExceptionHandler(f: usize) -> u32 { unwind::no_first_word(f) as u32 }
    fn IsBadStringPtrA(p: usize, n: usize) -> i32 { IsBadReadPtr(p, 1) }
    fn IsBadStringPtrW(p: usize, n: usize) -> i32 { IsBadReadPtr(p, 2) }
    // (each page is written with what it has already)
    fn IsBadWritePtr(p: usize, n: usize) -> i32 { let ok = |a: usize| { let mut b = [0u8; 1]; let (x, y) = (libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: 1 }, libc::iovec { iov_base: a as _, iov_len: 1 }); libc::process_vm_readv(libc::getpid(), &x, 1, &y, 1, 0) == 1 && libc::process_vm_writev(libc::getpid(), &x, 1, &y, 1, 0) == 1 }; if n == 0 { return 0 } let mut a = p; while a < p + n { if !ok(a) { return 1 } a = (a & !4095) + 4096; } (!ok(p + n - 1)) as i32 }
    fn IsBadReadPtr(p: usize, n: usize) -> i32 { let b = [0u8; 1]; let ok = |a: usize| { let (x, y) = (libc::iovec { iov_base: b.as_ptr() as _, iov_len: 1 }, libc::iovec { iov_base: a as _, iov_len: 1 }); libc::process_vm_readv(libc::getpid(), &x, 1, &y, 1, 0) == 1 }; if n == 0 { return 0 } let mut a = p; while a < p + n { if !ok(a) { return 1 } a = (a & !4095) + 4096; } !ok(p + n - 1) as i32 }

    fn GetDateFormatW(l: u32, f: u32, t: *const k32::Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { let how = if how.is_null() { if f & 2 != 0 { "dddd, MMMM d, yyyy" } else { "M/d/yyyy" }.to_string() } else { wide(how) }; said(&how, t, to, n) }
    fn GetTimeFormatW(l: u32, f: u32, t: *const k32::Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { let how = if how.is_null() { if f & 2 != 0 { "h:mm tt" } else { "h:mm:ss tt" }.to_string() } else { wide(how) }; said(&how, t, to, n) }
    fn GetDateFormatEx(l: *const u16, f: u32, t: *const k32::Parts, how: *const u16, to: *mut u16, n: i32, c: usize) -> i32 { GetDateFormatW(0, f, t, how, to, n) }
    fn GetTimeFormatEx(l: *const u16, f: u32, t: *const k32::Parts, how: *const u16, to: *mut u16, n: i32) -> i32 { GetTimeFormatW(0, f, t, how, to, n) }
    fn AreFileApisANSI() -> i32 { 1 }
    fn LocaleNameToLCID(n: *const u16, f: u32) -> u32 { if n.is_null() || *n == 0 || wide(n).eq_ignore_ascii_case("en-US") { 0x409 } else { set_error(err::PARAMETER); 0 } }
    fn LCIDToLocaleName(l: u32, to: *mut u16, n: i32, f: u32) -> i32 { let v = w("en-US"); if n > 0 { put(&v, to, n as usize); } v.len() as i32 + 1 }
    fn EnumSystemLocalesW(f: extern "win64" fn(*const u16) -> i32, k: u32) -> i32 { f(w("00000409\0").as_ptr()); 1 }
    fn CompareStringA(l: u32, f: u32, a: *const u8, n: i32, b: *const u8, m: i32) -> i32 { let t = |p: *const u8, n: i32| w(&if n < 0 { narrow(p) } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned() }); let (a, b) = (t(a, n), t(b, m)); k32::CompareStringW(l, f, a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32) }
    fn VerifyVersionInfoA(p: usize, t: u32, m: u64) -> i32 { k32::VerifyVersionInfoW(p, t, m) }
    fn GetComputerNameExW(k: u32, to: *mut u16, n: *mut u32) -> i32 { let v = w(&if matches!(k, 0 | 4) { k32::env_get("COMPUTERNAME").unwrap_or_default() } else if matches!(k, 2 | 6) { String::new() } else { std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string() }); let room = *n as usize; if v.len() >= room { *n = v.len() as u32 + 1; set_error(facts::ERROR_MORE_DATA); return 0 } *n = put(&v, to, room); 1 }
    fn GetUserProfileDirectoryW(token: Handle, to: *mut u16, n: *mut u32) -> i32 { let v = w(&format!("C:\\Users\\{}", path::places().user)); let room = *n as usize; *n = v.len() as u32 + 1; if v.len() >= room || to.is_null() { set_error(err::ROOM); return 0 } put(&v, to, room); 1 }
    fn ProcessPrng(p: usize, n: usize) -> i32 { crate::more::BCryptGenRandom(0, p, n as u32, 0); 1 }

    fn CreateHardLinkA(new: *const u8, old: *const u8, s: usize) -> i32 { link(&narrow(new), &narrow(old)) }
    fn CreateSymbolicLinkW(new: *const u16, old: *const u16, f: u32) -> u8 { soft_link(&wide(new), &wide(old)) }
    fn CreateSymbolicLinkA(new: *const u8, old: *const u8, f: u32) -> u8 { soft_link(&narrow(new), &narrow(old)) }
    fn GetCompressedFileSizeW(n: *const u16, high: *mut u32) -> u32 { let p = path::real(&wide(n)); match std::fs::metadata(&p) { Ok(m) => { let s = m.blocks() * 512; if !high.is_null() { *high = (s >> 32) as u32; } set_error(0); s as u32 } Err(e) => { file::done(&p, Err(e)); u32::MAX } } }
    fn GetCompressedFileSizeA(n: *const u8, high: *mut u32) -> u32 { let mut v = w(&narrow(n)); v.push(0); GetCompressedFileSizeW(v.as_ptr(), high) }
    // (streams beside a file's own aren't a thing here: every file has just the one)
    fn FindFirstStreamW(n: *const u16, l: u32, to: *mut u8, f: u32) -> Handle { let p = path::real(&wide(n)); match std::fs::metadata(&p) { Ok(m) if m.is_file() => { *(to as *mut u64) = m.len(); put(&w("::$DATA"), to.add(8) as *mut u16, 296); k32::add(Thing::Other(Box::new(Volumes(Mutex::new(0))))) } Ok(_) => { set_error(facts::ERROR_HANDLE_EOF); BAD } Err(e) => { file::done(&p, Err(e)); BAD } } }
    fn FindNextStreamW(h: Handle, to: usize) -> i32 { set_error(facts::ERROR_HANDLE_EOF); 0 }
    fn DeviceIoControl(h: Handle, what: u32, from: usize, n: u32, to: *mut u8, room: u32, got: *mut u32, o: usize) -> i32 { file::with(h, 0, |f| match what {
        // where a link leads: REPARSE_DATA_BUFFER
        0x900a8 => {
            let Ok(t) = std::fs::read_link(&f.path) else { set_error(facts::ERROR_NOT_A_REPARSE_POINT); return 0 };
            let rel = t.is_relative();
            let shown = if rel { t.to_string_lossy().replace('/', "\\") } else { path::show(&t) };
            let (a, b) = (w(&if rel { shown.clone() } else { format!("\\??\\{shown}") }), w(&shown));
            let (al, bl) = (a.len() * 2, b.len() * 2);
            if room as usize <= 20 + al + bl { set_error(facts::ERROR_MORE_DATA); return 0 }
            *(to as *mut u32) = 0xa000_000c;
            let head = to as *mut u16;
            for (i, v) in [12 + al + bl, 0, 0, al, al, bl].into_iter().enumerate() { *head.add(2 + i) = v as u16; }
            *(to.add(16) as *mut u32) = rel as u32;
            std::ptr::copy_nonoverlapping(a.as_ptr(), to.add(20) as *mut u16, a.len());
            std::ptr::copy_nonoverlapping(b.as_ptr(), to.add(20 + al) as *mut u16, b.len());
            if !got.is_null() { *got = (20 + al + bl) as u32; }
            1
        }
        // (a file with holes is an ordinary one on Linux)
        0x900c4 => { if !got.is_null() { *got = 0; } 1 }
        _ => { set_error(facts::ERROR_INVALID_FUNCTION); 0 }
    }) }

    fn GetDiskFreeSpaceExA(n: *const u8, a: *mut u64, b: *mut u64, c: *mut u64) -> i32 { let mut v = w(&narrow(n)); v.push(0); file::GetDiskFreeSpaceExW(v.as_ptr(), a, b, c) }
    fn GetDiskFreeSpaceA(n: *const u8, a: *mut u32, b: *mut u32, c: *mut u32, d: *mut u32) -> i32 { let mut v = w(&narrow(n)); v.push(0); crate::more::GetDiskFreeSpaceW(v.as_ptr(), a, b, c, d) }
    fn GetLogicalDriveStringsA(n: u32, to: *mut u8) -> u32 { let v: Vec<u8> = letters().iter().flat_map(|l| format!("{l}:\\\0").into_bytes()).collect(); put(&v, to, n as usize) }
    fn GetVolumeInformationW(n: *const u16, name: *mut u16, room: u32, no: *mut u32, longest: *mut u32, flags: *mut u32, kind: *mut u16, room2: u32) -> i32 {
        let p = path::real(&if n.is_null() { "\\".into() } else { wide(n) });
        if !p.is_dir() { set_error(err::PATH); return 0 }
        if !name.is_null() { put(&[], name, room as usize); }
        if !no.is_null() { *no = serial(&p); }
        if !longest.is_null() { *longest = 255; }
        // (keeps how a name is written, any letters in it, links)
        if !flags.is_null() { *flags = 2 | 4 | 0x80 | 0x40_0000; }
        if !kind.is_null() { put(&w("NTFS"), kind, room2 as usize); }
        1
    }
    fn GetVolumeInformationA(n: *const u8, name: *mut u8, room: u32, no: *mut u32, longest: *mut u32, flags: *mut u32, kind: *mut u8, room2: u32) -> i32 { let mut v = w(&narrow(n)); v.push(0); let r = GetVolumeInformationW(if n.is_null() { std::ptr::null() } else { v.as_ptr() }, std::ptr::null_mut(), 0, no, longest, flags, std::ptr::null_mut(), 0); if r != 0 { if !name.is_null() { put(&[], name, room as usize); } if !kind.is_null() { put(b"NTFS", kind, room2 as usize); } } r }
    fn GetVolumePathNameW(n: *const u16, to: *mut u16, room: u32) -> i32 { let v = path::whole(&wide(n)); if room < 4 { set_error(err::ROOM); return 0 } put(&w(&v[..3]), to, room as usize); 1 }
    fn GetVolumeNameForVolumeMountPointW(n: *const u16, to: *mut u16, room: u32) -> i32 { let v = path::whole(&wide(n)); let l = v.chars().next().unwrap_or('C'); if v.len() > 3 || !letters().contains(&l) { set_error(err::NOT_FOUND); return 0 } (put(&w(&volume(l)), to, room as usize) < room) as i32 }
    fn GetVolumeNameForVolumeMountPointA(n: *const u8, to: *mut u8, room: u32) -> i32 { let v = path::whole(&narrow(n)); let l = v.chars().next().unwrap_or('C'); if v.len() > 3 || !letters().contains(&l) { set_error(err::NOT_FOUND); return 0 } (put(volume(l).as_bytes(), to, room as usize) < room) as i32 }
    fn GetVolumePathNamesForVolumeNameW(n: *const u16, to: *mut u16, room: u32, need: *mut u32) -> i32 { let Some(l) = letter_of(&wide(n)) else { set_error(err::NOT_FOUND); return 0 }; if !need.is_null() { *need = 5; } if room < 5 { set_error(facts::ERROR_MORE_DATA); return 0 } put(&w(&format!("{l}:\\\0")), to, room as usize); 1 }
    fn GetVolumePathNamesForVolumeNameA(n: *const u8, to: *mut u8, room: u32, need: *mut u32) -> i32 { let Some(l) = letter_of(&narrow(n)) else { set_error(err::NOT_FOUND); return 0 }; if !need.is_null() { *need = 5; } if room < 5 { set_error(facts::ERROR_MORE_DATA); return 0 } put(format!("{l}:\\\0").as_bytes(), to, room as usize); 1 }
    fn FindFirstVolumeW(to: *mut u16, n: u32) -> Handle { put(&w(&volume(letters()[0])), to, n as usize); k32::add(Thing::Other(Box::new(Volumes(Mutex::new(1))))) }
    fn FindFirstVolumeA(to: *mut u8, n: u32) -> Handle { put(volume(letters()[0]).as_bytes(), to, n as usize); k32::add(Thing::Other(Box::new(Volumes(Mutex::new(1))))) }
    fn FindNextVolumeW(h: Handle, to: *mut u16, n: u32) -> i32 { match other(h, |v: &Volumes| { let mut i = v.0.lock().unwrap(); *i += 1; letters().get(*i - 1).copied() }) { Some(Some(l)) => { put(&w(&volume(l)), to, n as usize); 1 } Some(None) => { set_error(err::NO_MORE); 0 } None => 0 } }
    fn FindNextVolumeA(h: Handle, to: *mut u8, n: u32) -> i32 { match other(h, |v: &Volumes| { let mut i = v.0.lock().unwrap(); *i += 1; letters().get(*i - 1).copied() }) { Some(Some(l)) => { put(volume(l).as_bytes(), to, n as usize); 1 } Some(None) => { set_error(err::NO_MORE); 0 } None => 0 } }
    fn FindVolumeClose(h: Handle) -> i32 { k32::CloseHandle(h) }
}
/// What the program's own permissions say about a file, for who asks for them in Windows' words.
pub fn mode(p: &std::path::Path) -> Option<(u32, bool, bool)> { let m = std::fs::metadata(p).ok()?; let me = unsafe { libc::getuid() }; Some((m.permissions().mode(), m.uid() == me || me == 0, m.is_dir())) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_always_begun_at_the_same_time() {
        let a = times(std::process::id()).unwrap()[0];
        for _ in 0..5 { std::thread::sleep(std::time::Duration::from_millis(3)); assert_eq!(times(std::process::id()).unwrap()[0], a); }
        assert!(a <= k32::filetime(SystemTime::now()) && times(unsafe { libc::getppid() } as u32).unwrap()[0] <= a);
    }

    #[test]
    fn a_date_the_way_a_pattern_says() { let p = [2027, 1, 6, 2, 0, 5, 9, 0]; for (h, t) in [("dddd, MMMM d, yyyy", "Saturday, January 2, 2027"), ("M/dd/yy ddd", "1/02/27 Sat"), ("h:mm:ss tt", "12:05:09 AM"), ("HH'h 'm't''s'", "00h 5t's")] { assert_eq!(super::pattern(h, &p), t); } }
}
