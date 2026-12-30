//! Who writes the log (`hearth-log keep`, the first service). It takes lines from three places, each with a thread of its own that never
//! waits for the drive: what Hearth's programs hand in (RUN/in), what other programs tell the system's log (/dev/log), and what the
//! services' own output files (/run/log/*.log) grow by. One writer cleans them and puts them in the log.
//!
//!   BASE/00012-003.log       start 12, its third piece. Finished pieces are packed (.gz).
//!   BASE/boot                which start of the PC the newest one is
//!
//! All pieces together stay under a size (the oldest go first); on a drive that's nearly full they stay smaller, and on one that can't be written the
//! newest lines wait in memory (RUN/held) until it can. An error is put on the drive at once, everything else within five
//! seconds. With nothing to write nothing runs: no timer, no write.

use crate::line::{level_of, Event, Level};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// All of the log's pieces together, on a drive with room.
pub const MOST: u64 = 64 << 20;
/// The services' own output files of the last starts (/data/system/log/0 to 4), beside it.
pub const MOST_RAW: u64 = 64 << 20;
const PIECE: u64 = 4 << 20;
/// Less free room than this and nothing more is written.
const ROOM: u64 = 24 << 20;
const SOON: Duration = Duration::from_secs(5);

// ------------------------------------------------------------------ pieces on the drive

fn number(name: &str) -> Option<(u32, u32)> {
    let (a, b) = name.split_once('.')?.0.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// The pieces of a folder, oldest first.
pub fn pieces(dir: &Path) -> Vec<(u32, u32, PathBuf)> {
    let mut v: Vec<(u32, u32, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let (a, b) = number(&n)?;
            (n.ends_with(".log") || n.ends_with(".log.gz")).then(|| (a, b, e.path()))
        })
        .collect();
    v.sort();
    v
}

fn free(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

/// Packs a finished piece: whole and on the drive before the other goes.
fn pack(p: &Path) -> std::io::Result<()> {
    let to = PathBuf::from(format!("{}.gz", p.display()));
    let tmp = PathBuf::from(format!("{}.new", p.display()));
    let mode = std::fs::metadata(p)?;
    let out = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o640).open(&tmp)?;
    let mut z = flate2::write::GzEncoder::new(out, flate2::Compression::new(6));
    std::io::copy(&mut std::fs::File::open(p)?, &mut z)?;
    let out = z.finish()?;
    let _ = std::os::unix::fs::fchown(&out, None, Some(std::os::unix::fs::MetadataExt::gid(&mode)));
    out.sync_all()?;
    std::fs::rename(&tmp, &to)?;
    std::fs::remove_file(p)
}

/// Finished pieces packed, off to the side (it takes a moment and nobody waits for it).
fn pack_later(dir: &Path, now: (u32, u32)) {
    let dir = dir.to_path_buf();
    let _ = std::thread::Builder::new().name("pack".into()).stack_size(2 << 20).spawn(move || {
        unsafe { libc::setpriority(libc::PRIO_PROCESS as _, libc::syscall(libc::SYS_gettid) as libc::id_t, 19) };
        for (a, b, p) in pieces(&dir) {
            // (only what's older than the one being written when this began: by now a newer one may be)
            if p.extension().is_some_and(|x| x == "log") && (a, b) < now {
                let _ = pack(&p);
            }
        }
    });
}

/// The oldest pieces go until all of them are under `most`; the one being written stays.
pub fn trim(dir: &Path, most: u64) {
    let all = pieces(dir);
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let mut sum: u64 = all.iter().map(|x| size(&x.2)).sum();
    for (_, _, p) in all.iter().take(all.len().saturating_sub(1)) {
        if sum <= most {
            break;
        }
        sum -= size(p);
        let _ = std::fs::remove_file(p);
    }
}

/// The output files of earlier starts beside it (base/1 to 4): the oldest start's go first. This start's are the service manager's to hold back.
pub fn trim_raw(logs: &Path, most: u64) {
    let files = |n: usize| -> Vec<(u64, PathBuf)> { std::fs::read_dir(logs.join(n.to_string())).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok().filter(|m| m.is_file())?.len(), e.path()))).collect() };
    let mut sum: u64 = (0..10).flat_map(files).map(|x| x.0).sum();
    for n in (1..10).rev() {
        let mut f = files(n);
        // (put aside ones first, then the biggest)
        f.sort_by_key(|(l, p)| (p.extension().is_some_and(|x| x == "log"), std::cmp::Reverse(*l)));
        for (l, p) in f {
            // (what says how that start ended is small and stays)
            if sum <= most || l < 4096 {
                continue;
            }
            if std::fs::remove_file(&p).is_ok() {
                sum -= l;
            }
        }
    }
}

struct Pieces {
    dir: PathBuf,
    group: Option<u32>,
    most: u64,
    piece: u64,
    start: u32,
    now: Option<(std::fs::File, PathBuf, u64)>,
}

impl Pieces {
    fn new(dir: &Path, group: Option<u32>, most: u64, piece: u64) -> Pieces {
        Pieces { dir: dir.into(), group, most, piece, start: 0, now: None }
    }

    /// Which start this is: the same as the newest there when the PC wasn't started since.
    fn begin(&mut self, boot: &str) -> std::io::Result<bool> {
        std::fs::create_dir_all(&self.dir)?;
        let _ = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o750));
        let _ = std::os::unix::fs::chown(&self.dir, None, self.group);
        let last = pieces(&self.dir).last().map_or(0, |x| x.0);
        let same = last > 0 && std::fs::read_to_string(self.dir.join("boot")).is_ok_and(|t| t.trim() == boot);
        self.start = if same { last } else { last + 1 };
        if !same {
            std::fs::write(self.dir.join("boot"), format!("{boot}\n"))?;
        }
        Ok(!same)
    }

    fn write(&mut self, line: &str) -> std::io::Result<()> {
        if self.now.as_ref().is_some_and(|x| x.2 >= self.piece) {
            self.now = None;
        }
        if self.now.is_none() {
            let room = free(&self.dir).unwrap_or(u64::MAX);
            if room < ROOM.min(self.most * 4) {
                return Err(std::io::Error::from_raw_os_error(libc::ENOSPC));
            }
            trim(&self.dir, self.most.min(room / 8));
            let have = pieces(&self.dir).into_iter().filter(|x| x.0 == self.start).next_back();
            // (the last one is gone on with when it isn't full or packed: the keeper was started again)
            let p = match have {
                Some((_, _, p)) if p.extension().is_some_and(|x| x == "log") && std::fs::metadata(&p).is_ok_and(|m| m.len() < self.piece) => p,
                Some((_, n, _)) => self.dir.join(format!("{:05}-{:03}.log", self.start, n + 1)),
                None => self.dir.join(format!("{:05}-001.log", self.start)),
            };
            let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o640).open(&p)?;
            let _ = std::os::unix::fs::fchown(&f, None, self.group);
            let mut n = f.metadata()?.len();
            // A power cut can leave half a line: the next one starts on its own.
            if n > 0 && std::fs::File::open(&p).and_then(|mut r| { let mut b = [0u8; 1]; r.seek(SeekFrom::End(-1))?; r.read_exact(&mut b)?; Ok(b[0] != b'\n') }).unwrap_or(false) {
                f.write_all(b"\n")?;
                n += 1;
            }
            self.now = Some((f, p.clone(), n));
            pack_later(&self.dir, p.file_name().and_then(|n| number(&n.to_string_lossy())).unwrap_or((0, 0)));
        }
        let (f, _, n) = self.now.as_mut().unwrap();
        let r = f.write_all(format!("{line}\n").as_bytes());
        *n += line.len() as u64 + 1;
        if r.is_err() {
            self.now = None;
        }
        r
    }

    fn sync(&mut self) {
        if let Some((f, _, _)) = &self.now {
            let _ = f.sync_data();
        }
    }
}

// ------------------------------------------------------------------ holding back what shouts

/// How many lines a part may say at once, and how many a second after that.
const AT_ONCE: f64 = 300.0;
const A_SECOND: f64 = 10.0;

/// What another program says over and over is counted, and the count written this often at most: one that can't reach the internet says the
/// same few lines every few seconds for as long as it can't.
const AGAIN: Duration = Duration::from_secs(600);

struct Voice {
    left: f64,
    /// Errors have a measure of their own: a part that shouts can't drown them.
    bad: f64,
    at: Instant,
    kept_back: u64,
    /// Its last few different lines.
    said: std::collections::VecDeque<(String, String)>,
    again: u64,
    since: Option<Instant>,
    /// What was said again was another program's: its count can wait.
    other: bool,
}

#[derive(Default)]
pub struct Voices(HashMap<String, Voice>);

impl Voices {
    /// What's written for this one: itself, with what was left out before it; or nothing.
    pub fn hear(&mut self, e: Event) -> Vec<Event> {
        self.hear_at(e, Instant::now())
    }

    fn hear_at(&mut self, e: Event, now: Instant) -> Vec<Event> {
        if self.0.len() > 400 {
            self.0.retain(|_, v| v.kept_back + v.again > 0 || now.duration_since(v.at) < Duration::from_secs(60));
        }
        let v = self.0.entry(e.part.clone()).or_insert_with(|| Voice { left: AT_ONCE, bad: AT_ONCE / 3.0, at: now, kept_back: 0, said: Default::default(), again: 0, since: None, other: false });
        let gap = now.duration_since(v.at);
        v.at = now;
        v.left = (v.left + gap.as_secs_f64() * A_SECOND).min(AT_ONCE);
        v.bad = (v.bad + gap.as_secs_f64() * A_SECOND / 3.0).min(AT_ONCE / 3.0);
        // The same again. One of Hearth's own is only left out in the same moment (a slider being moved): what somebody did twice is two lines.
        let words = (e.what.clone(), e.ended.clone());
        let again = if e.other { v.said.contains(&words) } else { v.said.back() == Some(&words) && gap < Duration::from_secs(2) };
        if again {
            v.again += 1;
            v.other = e.other;
            let since = *v.since.get_or_insert(now);
            return if now.duration_since(since) >= AGAIN { v.owed(&e) } else { Vec::new() };
        }
        let purse = if e.level >= Level::Error { &mut v.bad } else { &mut v.left };
        if *purse < 1.0 {
            v.kept_back += 1;
            return Vec::new();
        }
        *purse -= 1.0;
        let mut out = v.owed(&e);
        if v.said.len() == 8 {
            v.said.pop_front();
        }
        v.said.push_back(words);
        out.push(e);
        out
    }

    /// Counts that nobody has heard of yet, when it has been quiet for a while.
    pub fn owed(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        for (part, v) in self.0.iter_mut().filter(|(_, v)| v.owes()) {
            out.extend(v.owed(&Event { pid: 0, uid: 0, ..Event::new(part, Level::Info, "") }));
        }
        out
    }

    pub fn owes(&self) -> bool {
        self.0.values().any(Voice::owes)
    }
}

impl Voice {
    fn owes(&self) -> bool {
        self.kept_back > 0 || (self.again > 0 && !self.other)
    }

    fn owed(&mut self, like: &Event) -> Vec<Event> {
        let mut out = Vec::new();
        let mut one = |what: String, level| out.push(Event { level, what, ended: String::new(), took: None, ..like.clone() });
        if self.again > 0 {
            one(format!("({} more line{}, the same as before)", self.again, if self.again == 1 { "" } else { "s" }), Level::Info);
        }
        if self.kept_back > 0 {
            one(format!("({} lines left out: it said too much at once)", self.kept_back), Level::Warn);
        }
        (self.again, self.kept_back, self.since) = (0, 0, None);
        out
    }
}

// ------------------------------------------------------------------ where lines come from

/// Lines on their way to the writer. Full: the rest is counted, nobody waits.
#[derive(Clone)]
struct Way {
    to: SyncSender<Event>,
    lost: Arc<AtomicU64>,
}

impl Way {
    fn give(&self, e: Event) -> bool {
        match self.to.try_send(e) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.lost.fetch_add(1, Ordering::Relaxed);
                true
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }
}

/// A datagram and who really sent it (process, account).
fn hear(s: &UnixDatagram, b: &mut [u8]) -> std::io::Result<(usize, u32, u32)> {
    unsafe {
        let mut io = libc::iovec { iov_base: b.as_mut_ptr() as *mut libc::c_void, iov_len: b.len() };
        let mut more = [0u64; 16];
        let mut m: libc::msghdr = std::mem::zeroed();
        m.msg_iov = &mut io;
        m.msg_iovlen = 1;
        m.msg_control = more.as_mut_ptr() as *mut libc::c_void;
        m.msg_controllen = std::mem::size_of_val(&more) as _;
        let n = libc::recvmsg(s.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC);
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let c = libc::CMSG_FIRSTHDR(&m);
        let mut who = (0, 0);
        if !c.is_null() && (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_CREDENTIALS {
            let u = std::ptr::read_unaligned(libc::CMSG_DATA(c) as *const libc::ucred);
            who = (u.pid as u32, u.uid);
        }
        Ok((n as usize, who.0, who.1))
    }
}

fn door(p: &Path) -> std::io::Result<UnixDatagram> {
    let _ = std::fs::remove_file(p);
    let s = UnixDatagram::bind(p)?;
    let on: libc::c_int = 1;
    unsafe { libc::setsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PASSCRED, &on as *const _ as *const libc::c_void, std::mem::size_of_val(&on) as _) };
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o666))?;
    Ok(s)
}

/// "<86>Dec 23 06:48:00 sudo[12]: words": its weight, who, its process and its words, without its own time.
pub fn told(m: &str) -> (Level, String, u32, String) {
    let (n, rest) = m.strip_prefix('<').and_then(|r| r.split_once('>')).map_or((6, m), |(n, r)| (n.parse::<u32>().unwrap_or(6) & 7, r));
    let rest = rest.trim_end_matches(['\n', '\0']);
    let b = rest.as_bytes();
    let rest = if b.len() > 16 && b[..16].is_ascii() && b[3] == b' ' && b[6] == b' ' && b[9] == b':' && b[12] == b':' && b[15] == b' ' { &rest[16..] } else { rest };
    let (who, words) = rest.split_once(": ").filter(|(w, _)| !w.contains(' ') && !w.is_empty() && w.len() < 60).unwrap_or(("syslog", rest));
    let (name, pid) = who.split_once('[').map_or((who, 0), |(n, p)| (n, p.trim_end_matches(']').parse().unwrap_or(0)));
    let level = match n {
        0..=3 => Level::Error,
        4 => Level::Warn,
        _ => level_of(words),
    };
    (level, name.to_string(), pid, words.to_string())
}

#[allow(deprecated)]
fn as_before(t: u64) -> String {
    let mut b = [0u8; 32];
    let n = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(t as libc::time_t), &mut tm);
        libc::strftime(b.as_mut_ptr() as *mut libc::c_char, 32, c"%Y-%m-%d %H:%M:%S".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&b[..n]).into_owned()
}

/// Output files that come here another way already.
const NOT: [&str; 3] = ["syslog", "hearth-init", "heartbeat"];
/// Read at once from one file; further behind than that, the older part is left out and counted.
const BEHIND: u64 = 1 << 20;

/// The services' own output, as it grows.
pub struct Files {
    dir: PathBuf,
    at: BTreeMap<String, u64>,
    half: BTreeMap<String, String>,
    first: bool,
}

/// "[    5.140900] NET: Registered": the kernel's own time, in ms since the start.
fn kernels(l: &str) -> Option<(u64, &str)> {
    let (t, words) = l.strip_prefix('[')?.split_once("] ")?;
    let (s, us) = t.trim().split_once('.')?;
    Some((s.parse::<u64>().ok()? * 1000 + us.parse::<u64>().ok()? / 1000, words))
}

impl Files {
    /// `at`: how far each was read before the keeper was started again.
    pub fn new(dir: &Path, at: BTreeMap<String, u64>) -> Files {
        Files { dir: dir.into(), first: at.is_empty(), at, half: BTreeMap::new() }
    }

    /// What a file got since the last time.
    pub fn more(&mut self, name: &str) -> Vec<Event> {
        let Some(part) = name.strip_suffix(".log").filter(|n| !NOT.contains(n)) else { return Vec::new() };
        let mut out = Vec::new();
        let Ok(mut f) = std::fs::File::open(self.dir.join(name)) else { return out };
        let Ok(len) = f.metadata().map(|m| m.len()) else { return out };
        let from = self.at.entry(name.to_string()).or_insert(0);
        if len < *from {
            *from = 0; // (put aside by the service manager, and gone on empty)
        }
        if len == *from {
            return out;
        }
        if len - *from > BEHIND {
            out.push(Event { pid: 0, ..Event::new(part, Level::Warn, &format!("({} KB of its output left out: it said too much at once)", (len - *from - BEHIND) >> 10)) });
            *from = len - BEHIND;
            self.half.remove(name);
        }
        let mut b = Vec::new();
        if f.seek(SeekFrom::Start(*from)).is_err() || f.take(len - *from).read_to_end(&mut b).is_err() {
            return out;
        }
        *from += b.len() as u64;
        let text = self.half.remove(name).unwrap_or_default() + &String::from_utf8_lossy(&b);
        let (whole, rest) = text.rsplit_once('\n').map_or(("", text.as_str()), |x| x);
        if !rest.is_empty() {
            // (a line nobody finishes isn't waited for for ever)
            let n = rest.len();
            if n > 8192 { out.push(self.said(part, rest)) } else { self.half.insert(name.to_string(), rest.to_string()); }
        }
        for l in whole.lines().map(colourless).filter(|l| !l.trim().is_empty()) {
            out.push(self.said(part, &l));
        }
        out
    }

    fn said(&self, part: &str, l: &str) -> Event {
        let mut e = Event { pid: 0, uid: 0, other: true, ..Event::new(part, level_of(l), without_time(l)) };
        if let Some((up, words)) = (part == "kernel").then(|| kernels(l)).flatten() {
            e.what = words.into();
            // The kernel's clock stands still while the PC sleeps: only what it said before anybody was here goes by it.
            if self.first && up < e.up {
                (e.at, e.up) = (e.at - (e.up - up), up);
            }
        }
        e
    }

    pub fn all(&mut self) -> Vec<Event> {
        let mut names: Vec<String> = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        let v = names.iter().flat_map(|n| self.more(n)).collect();
        self.first = false;
        v
    }
}

/// Without the time a program puts before its own words ("2026-12-30T00:38:38.784619Z  WARN …"): the line has one, and the same words said
/// again are known again.
fn without_time(l: &str) -> &str {
    let b = l.as_bytes();
    let form = |f: &str, at: usize| b.len() >= at + f.len() && f.bytes().zip(&b[at..]).all(|(f, c)| if f == b'0' { c.is_ascii_digit() } else { f == *c });
    if !(form("0000-00-00", 0) || form("0000/00/00", 0)) || !(form("T00:00:00", 10) || form(" 00:00:00", 10)) {
        return l;
    }
    let rest = &l[19..];
    let end = rest.find(|c: char| !(c.is_ascii_digit() || ".,Z+:".contains(c))).unwrap_or(rest.len());
    let words = rest[end..].trim_start();
    if words.is_empty() { l } else { words }
}

/// Without a terminal's colours.
fn colourless(l: &str) -> String {
    let mut out = String::with_capacity(l.len());
    let mut c = l.trim_end_matches('\r').chars().peekable();
    while let Some(x) = c.next() {
        if x == '\x1b' && c.peek() == Some(&'[') {
            c.next();
            while c.next_if(|y| !y.is_ascii_alphabetic()).is_some() {}
            c.next();
        } else {
            out.push(x);
        }
    }
    out
}

// (the cleaner's rules need more than a small stack while they are read)
fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).stack_size(1 << 20).spawn(f) {
        println!("{name}: {e}");
    }
}

// ------------------------------------------------------------------ the keeper

pub struct Place {
    pub base: PathBuf,
    pub run: PathBuf,
    /// The services' output (/run/log), and the system's log (/dev/log). None: not looked at (tests).
    pub files: Option<PathBuf>,
    pub syslog: Option<PathBuf>,
    pub group: Option<u32>,
    pub most: u64,
    pub piece: u64,
}

impl Place {
    pub fn real(group: Option<u32>) -> Place {
        Place { base: crate::BASE.into(), run: crate::RUN.into(), files: Some("/run/log".into()), syslog: Some("/dev/log".into()), group, most: MOST, piece: PIECE }
    }
}

struct Writer {
    disk: Pieces,
    held: Pieces,
    holding: bool,
    try_again: Instant,
    /// A start of the PC the log hasn't seen before.
    fresh: bool,
    boot: String,
    run: PathBuf,
}

impl Writer {
    fn new(p: &Place) -> Writer {
        let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().to_string();
        let mut w = Writer { disk: Pieces::new(&p.base, p.group, p.most, p.piece), held: Pieces::new(&p.run.join("held"), p.group, 1 << 20, 256 << 10), holding: false, try_again: Instant::now(), fresh: true, boot, run: p.run.clone() };
        let _ = w.held.begin(&w.boot.clone());
        match w.disk.begin(&w.boot.clone()) {
            Ok(fresh) => w.fresh = fresh,
            Err(e) => w.hold(&e.to_string()),
        }
        w
    }

    fn hold(&mut self, why: &str) {
        if !self.holding {
            println!("the log can't be written to the drive ({why}): its newest lines are kept in memory until it can");
            let _ = self.held.write(&Event::new("log", Level::Error, "the log can't be written to the drive: kept in memory").ended(why).line());
        }
        self.holding = true;
        self.try_again = Instant::now() + Duration::from_secs(60);
    }

    fn put(&mut self, line: &str) {
        if self.holding && Instant::now() >= self.try_again {
            self.holding = false;
            if let Err(e) = self.back() {
                self.holding = true;
                self.hold(&e.to_string());
            }
        }
        if !self.holding {
            match self.disk.write(line) {
                Ok(()) => return,
                Err(e) => self.hold(&e.to_string()),
            }
        }
        let _ = self.held.write(line);
    }

    /// The drive can be written again: what waited goes there first.
    fn back(&mut self) -> std::io::Result<()> {
        if self.disk.start == 0 {
            self.disk.begin(&self.boot.clone())?;
        }
        for (_, _, p) in pieces(&self.run.join("held")) {
            for l in crate::read::text(&p).lines() {
                self.disk.write(l)?;
            }
            let _ = std::fs::remove_file(&p);
        }
        self.held.now = None;
        self.disk.write(&Event::new("log", Level::Info, "the log is on the drive again").line())
    }
}

/// Lines that waited while nobody kept the log.
fn waited(run: &Path) -> Vec<Event> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(run.join("waiting")).into_iter().flatten().flatten() {
        let (p, mut t) = (e.path(), Vec::new());
        if p.extension().is_none_or(|x| x != "jsonl") {
            continue;
        }
        // (taken away first: what's written from now on is a new file's)
        let mine = p.with_extension("taken");
        use std::os::unix::fs::MetadataExt;
        let owner = std::fs::symlink_metadata(&p).map_or(0, |m| m.uid());
        if std::fs::rename(&p, &mine).is_err() {
            continue;
        }
        if let Ok(f) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&mine) {
            let _ = f.take(4 << 20).read_to_end(&mut t);
        }
        let _ = std::fs::remove_file(&mine);
        v.extend(String::from_utf8_lossy(&t).lines().filter_map(Event::from_wire).map(|e| Event { uid: owner, ..e }));
    }
    v.sort_by_key(|e| e.up);
    v
}

fn places(run: &Path) {
    let _ = std::fs::create_dir_all(run.join("waiting"));
    let _ = std::fs::set_permissions(run, std::fs::Permissions::from_mode(0o755));
    // Everybody may put a file there, and nobody take another's away.
    let _ = std::fs::set_permissions(run.join("waiting"), std::fs::Permissions::from_mode(0o1777));
}

/// hearth-init, before anything else: where lines wait until the keeper is there.
pub fn prepare() {
    places(Path::new(crate::RUN));
}

fn read_at(run: &Path) -> BTreeMap<String, u64> {
    std::fs::read_to_string(run.join("read")).unwrap_or_default().lines().filter_map(|l| l.rsplit_once(' ').and_then(|(n, a)| Some((n.to_string(), a.parse().ok()?)))).collect()
}

struct Keeper {
    w: Writer,
    voices: Voices,
    lost: Arc<AtomicU64>,
    /// When what's written has to be on the drive.
    sync: Option<Instant>,
    synced: Option<Instant>,
}

impl Keeper {
    fn write(&mut self, e: Event) {
        let bad = e.level >= Level::Error;
        let out = self.voices.hear(e);
        // (nothing written and nothing owed: nothing is due, so a line that comes over and over costs the drive nothing)
        if out.is_empty() && !self.voices.owes() {
            return;
        }
        for e in out {
            self.w.put(&e.line());
        }
        if bad && self.synced.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.w.disk.sync();
            self.synced = Some(Instant::now());
        }
        self.sync.get_or_insert(Instant::now() + SOON);
    }

    /// A quiet moment, or five seconds of a busy one: what was counted is said, and all of it goes on the drive. Nothing is due after that.
    fn settle(&mut self) {
        for e in self.voices.owed() {
            self.w.put(&e.line());
        }
        let n = self.lost.swap(0, Ordering::Relaxed);
        if n > 0 {
            self.w.put(&Event::new("log", Level::Warn, &format!("({n} lines left out: more came at once than could be written)")).line());
        }
        self.w.disk.sync();
        self.sync = None;
    }
}

/// Keeps the log until `stop` says so (never, for the real one). `first`: its first lines; whether this is a new start of the PC.
pub fn keep(p: Place, first: &dyn Fn(bool) -> Vec<Event>, stop: &dyn Fn() -> bool) -> Result<(), String> {
    places(&p.run);
    let (to, from): (SyncSender<Event>, Receiver<Event>) = sync_channel(2048);
    let way = Way { to, lost: Arc::new(AtomicU64::new(0)) };
    let mut k = Keeper { w: Writer::new(&p), voices: Voices::default(), lost: way.lost.clone(), sync: None, synced: None };
    for e in first(k.w.fresh) {
        k.write(e);
    }
    let s = door(&p.run.join("in")).map_err(|e| format!("nobody can hand lines in: {e}"))?;
    let by = way.clone();
    thread("in", move || {
        let mut b = vec![0u8; 32 << 10];
        loop {
            let Ok((n, pid, uid)) = hear(&s, &mut b) else { std::thread::sleep(Duration::from_millis(200)); continue };
            if let Some(mut e) = std::str::from_utf8(&b[..n]).ok().and_then(Event::from_wire) {
                // (who says it is the kernel's word)
                (e.pid, e.uid) = (pid, uid);
                if !by.give(e) {
                    return;
                }
            }
        }
    });
    if let Some(d) = p.syslog.clone() {
        match door(&d) {
            Err(e) => println!("couldn't open {}: {e}", d.display()),
            Ok(s) => {
                let by = way.clone();
                thread("syslog", move || {
                    let mut b = vec![0u8; 16 << 10];
                    loop {
                        let Ok((n, pid, uid)) = hear(&s, &mut b) else { std::thread::sleep(Duration::from_millis(200)); continue };
                        let t = String::from_utf8_lossy(&b[..n]).replace('\n', " ");
                        let (level, who, own, words) = told(&t);
                        let e = Event { pid: if own > 0 { own } else { pid }, uid, other: true, ..Event::new(&who, level, &words) };
                        // (its own output is syslog.log, which journalctl -t reads: the same line as ever, cleaned)
                        println!("{} {who}{}: {}", as_before(e.at / 1000), if own > 0 { format!("[{own}]") } else { String::new() }, crate::clean(&words));
                        let _ = std::io::stdout().flush();
                        // (what changed on the shares, file by file: people's own, and the ransomware guard's to count there)
                        if who == "smbd_audit" {
                            continue;
                        }
                        if !by.give(e) {
                            return;
                        }
                    }
                });
            }
        }
    }
    if let Some(d) = p.files.clone() {
        let (by, run) = (way.clone(), p.run.clone());
        thread("files", move || follow(&d, &run, &by));
    }
    drop(way);
    let mut clock: Option<i64> = None;
    let mut look: Option<Instant> = None;
    loop {
        // What waited comes before what's handed in from now on.
        if look.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            look = Some(Instant::now());
            for e in waited(&p.run) {
                k.write(e);
            }
        }
        let got = match k.sync {
            Some(t) if t <= Instant::now() => Err(RecvTimeoutError::Timeout),
            Some(t) => from.recv_timeout(t.saturating_duration_since(Instant::now())),
            None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match got {
            Ok(e) => {
                // The clock put right (from the internet, or by hand) is a line: times before and after don't go together.
                let now = e.at as i64 - e.up as i64;
                if let Some(by) = clock.map(|c| now - c).filter(|by| by.abs() > 2000) {
                    let words = format!("the clock was put {} by {:.1} s", if by > 0 { "forward" } else { "back" }, by.abs() as f64 / 1000.0);
                    k.write(Event { at: e.at, up: e.up, pid: 0, ..Event::new("log", Level::Info, &words) });
                }
                clock = Some(now);
                k.write(e);
            }
            Err(RecvTimeoutError::Timeout) => {
                k.settle();
                if stop() {
                    return Ok(());
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Err("nobody hands lines in any more".into()),
        }
    }
}

fn follow(dir: &Path, run: &Path, by: &Way) {
    use std::os::unix::ffi::OsStrExt;
    let mut files = Files::new(dir, read_at(run));
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).unwrap_or_default();
    if fd < 0 || unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_MODIFY | libc::IN_CREATE | libc::IN_MOVED_TO) } < 0 {
        println!("the services' own words can't be followed: {}", std::io::Error::last_os_error());
        return;
    }
    let mut n = 0u32;
    for e in files.all() {
        // (a whole start's worth at once: the writer is given time)
        n += 1;
        if n % 1000 == 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !by.give(e) {
            return;
        }
    }
    let mut b = [0u64; 512];
    loop {
        let n = unsafe { libc::read(fd, b.as_mut_ptr() as *mut libc::c_void, std::mem::size_of_val(&b)) };
        if n <= 0 {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) };
        let mut names = std::collections::BTreeSet::new();
        let (mut i, mut over) = (0, false);
        while i + 16 <= bytes.len() {
            let four = |a: usize| u32::from_ne_bytes([bytes[a], bytes[a + 1], bytes[a + 2], bytes[a + 3]]);
            over |= four(i + 4) & libc::IN_Q_OVERFLOW != 0;
            let len = four(i + 12) as usize;
            let name = bytes.get(i + 16..i + 16 + len).unwrap_or(&[]);
            names.insert(String::from_utf8_lossy(name.split(|c| *c == 0).next().unwrap_or(&[])).into_owned());
            i += 16 + len;
        }
        let got = if over { files.all() } else { names.iter().flat_map(|n| files.more(n)).collect() };
        for e in got {
            if !by.give(e) {
                return;
            }
        }
        // (in memory: a keeper that's started again goes on from here)
        let _ = std::fs::write(run.join("read"), files.at.iter().map(|(n, a)| format!("{n} {a}\n")).collect::<String>());
        // A service that says a lot is read a few times a second, not at every word.
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// hearth-init, when everything else has ended and before the drives are closed: the last lines, which no keeper is there for.
pub fn last_words(base: &Path, run: &Path) {
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().to_string();
    let mut d = Pieces::new(base, None, MOST, PIECE);
    if !base.is_dir() || d.begin(&boot).is_err() {
        return;
    }
    for e in waited(run) {
        if d.write(&e.line()).is_err() {
            break;
        }
    }
    d.sync();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::send::event_to;

    fn place(tag: &str) -> (PathBuf, Place) {
        let d = std::env::temp_dir().join(format!("hearth-log-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("files")).unwrap();
        let p = Place { base: d.join("base"), run: d.join("run"), files: Some(d.join("files")), syslog: Some(d.join("syslog")), group: None, most: MOST, piece: PIECE };
        (d, p)
    }

    fn all(base: &Path) -> String {
        crate::read::newest(base, usize::MAX).into_iter().map(|x| x.1).collect()
    }

    fn until(what: &str, base: &Path) -> String {
        for _ in 0..200 {
            let t = all(base);
            if t.contains(what) {
                return t;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("{what:?} never came: {}", all(base));
    }

    #[test]
    fn everything_comes_into_one_log_cleaned_and_in_order() {
        let (d, p) = place("one");
        let (base, run, files, sys) = (p.base.clone(), p.run.clone(), d.join("files"), d.join("syslog"));
        // before the keeper is there: a program's lines wait, a service has said something
        places(&run);
        event_to(&run, &Event::new("init", Level::Info, "said early"));
        std::fs::write(files.join("wifi.log"), "\x1b[31mtrying\x1b[0m psk=hunter22\nhalf").unwrap();
        std::fs::write(files.join("kernel.log"), "[    0.500000] Linux\n").unwrap();
        std::thread::spawn(move || keep(p, &|_| vec![Event::new("log", Level::Info, "a new start")], &|| false));
        let t = until("trying", &base);
        assert!(t.contains(" | info | wifi | trying psk=[removed] |") && !t.contains("hunter22") && !t.contains("half"), "{t}");
        assert!(t.contains(" | 0.500 | info | kernel | Linux |"), "{t}");
        assert!(t.find("a new start").unwrap() < until("said early", &base).find("said early").unwrap());
        // handed in, told to the system's log, and written by a service
        event_to(&run, &Event::new("hearth-sys", Level::Error, "a drive").ended("wrong: no answer").took(12));
        until(&format!(" | ERROR | hearth-sys[{}", std::process::id()), &base);
        UnixDatagram::unbound().unwrap().send_to(b"<83>Dec 23 06:48:00 sudo[12]: no such person", &sys).unwrap();
        until(" | ERROR | sudo[12", &base);
        let mut f = std::fs::OpenOptions::new().append(true).open(files.join("wifi.log")).unwrap();
        f.write_all(b" and whole\n").unwrap();
        until("half and whole", &base);
        // put aside and gone on with: nothing twice, nothing lost
        f.set_len(0).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        f.write_all(b"after it\n").unwrap();
        let t = until("after it", &base);
        assert_eq!(t.matches("half and whole").count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn who_shouts_is_held_back_and_counted() {
        let mut v = Voices::default();
        let now = Instant::now();
        let mut out: Vec<Event> = (0..5000).flat_map(|n| v.hear_at(Event::new("loud", Level::Info, &format!("line {n}")), now)).collect();
        assert_eq!(out.len(), AT_ONCE as usize);
        // its errors still get through, and so does everybody else
        out = v.hear_at(Event::new("loud", Level::Error, "broke"), now);
        assert_eq!(out.len(), 2);
        assert!(out[0].what.contains("4700 lines left out") && out[1].what == "broke");
        assert_eq!(v.hear_at(Event::new("quiet", Level::Info, "hello"), now).len(), 1);
        // the same over and over is one line and a count
        for _ in 0..9 {
            assert!(v.hear_at(Event::new("quiet", Level::Info, "hello"), now).is_empty());
        }
        assert!(v.owes());
        assert!(v.owed().iter().any(|e| e.part == "quiet" && e.what == "(9 more lines, the same as before)"));
        assert!(!v.owes());
        // what somebody did again a little later is a line again
        let sec = Duration::from_secs(1);
        assert_eq!(v.hear_at(Event::new("quiet", Level::Info, "hello"), now + 5 * sec).len(), 1);
        // another program's few lines, over and over: once, and a count every ten minutes, with nothing due in between
        let mut n = 0;
        for i in 0..1200 {
            let e = Event { other: true, ..Event::new("offline", Level::Warn, ["no a", "no b", "no c"][i % 3]) };
            n += v.hear_at(e, now + sec * i as u32).len();
            assert!(!v.owes());
        }
        assert!((4..=5).contains(&n), "{n}");
    }

    #[test]
    fn it_never_grows_past_its_size_and_the_newest_stays() {
        let (d, _) = place("size");
        let mut p = Pieces::new(&d.join("base"), None, 200_000, 20_000);
        assert!(p.begin("boot-1").unwrap());
        // (not to be packed: random words don't get smaller)
        let mut x = 1u64;
        for n in 0..5000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            p.write(&format!("{n} {x:x}{:x}{:x}", x.rotate_left(13), x.rotate_left(29))).unwrap();
        }
        std::thread::sleep(Duration::from_millis(500));
        let sum: u64 = pieces(&d.join("base")).iter().map(|x| std::fs::metadata(&x.2).unwrap().len()).sum();
        assert!(sum <= 200_000 + 20_100, "{sum}");
        assert!(all(&d.join("base")).contains("4999 "));
        // the same start of the PC goes on with it, another one begins its own
        assert!(!p.begin("boot-1").unwrap());
        assert_eq!(p.start, 1);
        assert!(p.begin("boot-2").unwrap());
        assert_eq!(p.start, 2);
        // the output of old starts beside it: the oldest go, how a start ended stays
        for n in 0..5 {
            std::fs::create_dir_all(d.join(n.to_string())).unwrap();
            std::fs::write(d.join(n.to_string()).join("a.log"), vec![b'x'; 100_000]).unwrap();
            std::fs::write(d.join(n.to_string()).join("ended"), "clean 5").unwrap();
        }
        trim_raw(&d, 250_000);
        let there: Vec<bool> = (0..5).map(|n| d.join(n.to_string()).join("a.log").exists()).collect();
        assert_eq!(there, [true, true, false, false, false]);
        assert!((0..5).all(|n| d.join(n.to_string()).join("ended").exists()));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn half_a_line_after_a_power_cut_harms_nothing() {
        let (d, p) = place("cut");
        std::fs::create_dir_all(&p.base).unwrap();
        std::fs::write(p.base.join("00001-001.log"), "a whole line\nhalf of o").unwrap();
        std::fs::write(p.base.join("boot"), "b\n").unwrap();
        let mut q = Pieces::new(&p.base, None, MOST, PIECE);
        assert!(!q.begin("b").unwrap());
        q.write("the next").unwrap();
        assert_eq!(std::fs::read_to_string(p.base.join("00001-001.log")).unwrap(), "a whole line\nhalf of o\nthe next\n");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_drive_that_cant_be_written_breaks_nothing() {
        let (d, p) = place("full");
        places(&p.run);
        // a file stands where the folder should be: nothing can be written there
        std::fs::write(&p.base, "").unwrap();
        let mut w = Writer::new(&p);
        w.put("one");
        w.put("two");
        let held = all(&p.run.join("held"));
        assert!(held.contains("kept in memory") && held.contains("one\ntwo\n"), "{held}");
        // and when it can be again, what waited comes first
        std::fs::remove_file(&p.base).unwrap();
        w.try_again = Instant::now();
        w.put("three");
        let t = all(&p.base);
        assert!(t.find("one").unwrap() < t.find("two").unwrap() && t.find("two").unwrap() < t.find("three").unwrap() && t.contains("on the drive again"), "{t}");
        assert!(all(&p.run.join("held")).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn what_was_said_while_turning_off_is_there_too() {
        let (d, p) = place("last");
        places(&p.run);
        std::fs::create_dir_all(&p.base).unwrap();
        event_to(&p.run, &Event::new("init", Level::Info, "turning off"));
        last_words(&p.base, &p.run);
        assert!(all(&p.base).contains("turning off"));
        assert!(waited(&p.run).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_programs_own_time_is_left_out() {
        assert_eq!(without_time("2026-12-30T00:38:38.784619Z  WARN ntpd: x"), "WARN ntpd: x");
        assert_eq!(without_time("2026/12/29 17:38:35 [ERROR] - y"), "[ERROR] - y");
        assert_eq!(without_time("2026-12-29 17:38:35"), "2026-12-29 17:38:35");
        for l in ["2026-12-29 is a day", "é026-12-29T", "plain"] {
            assert_eq!(without_time(l), l);
        }
    }

    #[test]
    fn the_systems_log_is_understood() {
        assert_eq!(told("<86>Dec 23 06:48:00 sudo[12]: hello\n"), (Level::Info, "sudo".into(), 12, "hello".into()));
        assert_eq!(told("<11>smbd: it broke"), (Level::Error, "smbd".into(), 0, "it broke".into()));
        assert_eq!(told("words with: a colon").1, "syslog");
    }
}
