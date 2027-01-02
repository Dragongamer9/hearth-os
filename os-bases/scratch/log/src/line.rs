//! One line of the log, for eyes and for programs:
//!
//!   2026-12-29 17:40:03.123 -0600 | 12.345 | ERROR | brackhorn-sys[150] | block a USB device | wrong: the PC didn't do it | 120 ms
//!
//! when, seconds since the start, how serious, which part (and its process; /1000: the account, when it isn't root), what, how it ended, how
//! long it took. The last two are empty when there's nothing to say.

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warn,
    Error,
    Crash,
}

impl Level {
    pub fn word(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "ERROR",
            Level::Crash => "CRASH",
        }
    }
    pub fn read(w: &str) -> Option<Level> {
        match w.trim().to_ascii_lowercase().as_str() {
            "info" => Some(Level::Info),
            "warn" | "warning" => Some(Level::Warn),
            "error" => Some(Level::Error),
            "crash" => Some(Level::Crash),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Since 1970, and since the start, in ms.
    pub at: u64,
    pub up: u64,
    pub level: Level,
    pub part: String,
    pub pid: u32,
    pub uid: u32,
    pub what: String,
    pub ended: String,
    pub took: Option<u64>,
    /// In another program's own words (its output, the system's log), not handed in by one of Hearth's.
    pub other: bool,
}

/// The longest a line's words may be.
pub const LONG: usize = 2000;

fn short(t: &str, most: usize) -> &str {
    if t.len() <= most {
        return t;
    }
    let mut n = most;
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    &t[..n]
}

/// Words that can't break the line's form.
fn plain(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in short(t, LONG).trim().chars() {
        match c {
            '\n' => s.push_str(" ⏎ "),
            '|' => s.push('¦'),
            c if c.is_control() => s.push(' '),
            c => s.push(c),
        }
    }
    s
}

#[allow(deprecated)]
fn local(ms: u64) -> String {
    let mut day = [0u8; 40];
    let mut zone = [0u8; 16];
    let (n, z) = unsafe {
        let t = (ms / 1000) as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        (
            libc::strftime(day.as_mut_ptr() as *mut libc::c_char, 40, c"%Y-%m-%d %H:%M:%S".as_ptr(), &tm),
            libc::strftime(zone.as_mut_ptr() as *mut libc::c_char, 16, c"%z".as_ptr(), &tm),
        )
    };
    format!("{}.{:03} {}", String::from_utf8_lossy(&day[..n]), ms % 1000, String::from_utf8_lossy(&zone[..z]))
}

impl Event {
    pub fn new(part: &str, level: Level, what: &str) -> Event {
        let (at, up) = crate::now();
        Event { at, up, level, part: part.into(), pid: std::process::id(), uid: unsafe { libc::getuid() }, what: what.into(), ended: String::new(), took: None, other: false }
    }
    pub fn ended(mut self, how: &str) -> Event {
        self.ended = how.into();
        self
    }
    pub fn took(mut self, ms: u64) -> Event {
        self.took = Some(ms);
        self
    }

    /// As it's handed to the keeper.
    pub fn wire(&self) -> String {
        json!({"t": self.at, "b": self.up, "l": self.level.word(), "p": short(&self.part, 60), "n": self.pid, "u": self.uid,
               "w": short(&self.what, LONG), "e": short(&self.ended, LONG), "d": self.took, "o": self.other})
        .to_string()
    }

    pub fn from_wire(text: &str) -> Option<Event> {
        let v: Value = serde_json::from_str(text).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (at, up) = crate::now();
        let e = Event {
            at: v["t"].as_u64().unwrap_or(at),
            up: v["b"].as_u64().unwrap_or(up),
            level: Level::read(&s("l")).unwrap_or(Level::Info),
            part: s("p"),
            pid: v["n"].as_u64().unwrap_or(0) as u32,
            uid: v["u"].as_u64().unwrap_or(0) as u32,
            what: s("w"),
            ended: s("e"),
            took: v["d"].as_u64(),
            other: v["o"].as_bool().unwrap_or(false),
        };
        (!e.part.is_empty() && !(e.what.is_empty() && e.ended.is_empty())).then_some(e)
    }

    /// What one of Hearth's own programs says in its output, because it can't hand it in (follow.rs: HEARTH-LOG).
    pub fn said_in_its_output(part: &str, text: &str) -> Option<Event> {
        let v: Value = serde_json::from_str(text.trim()).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("");
        let e = Event { pid: 0, took: v["d"].as_u64(), ..Event::new(part, Level::read(s("l")).unwrap_or(Level::Info), s("w")).ended(s("e")) };
        (!e.what.is_empty()).then_some(e)
    }

    /// The line in the log, cleaned.
    pub fn line(&self) -> String {
        let who = match (self.pid, self.uid) {
            (0, 0) => String::new(),
            (0, u) => format!("[/{u}]"),
            (p, 0) => format!("[{p}]"),
            (p, u) => format!("[{p}/{u}]"),
        };
        let words = |t: &str| plain(&crate::clean(short(t, 2 * LONG)));
        format!(
            "{} | {}.{:03} | {} | {}{who} | {} | {} | {}",
            local(self.at),
            self.up / 1000,
            self.up % 1000,
            self.level.word(),
            plain(short(&crate::names::new(&self.part), 60)),
            words(&self.what),
            words(&self.ended),
            self.took.map(|d| format!("{d} ms")).unwrap_or_default()
        )
    }
}

/// What a line of the log says, read back.
#[derive(Clone, Debug, PartialEq)]
pub struct Line<'a> {
    pub when: &'a str,
    /// Since the start, in ms.
    pub up: u64,
    pub level: Level,
    /// Without its process, and by its new name in an older line too.
    pub part: std::borrow::Cow<'a, str>,
    pub pid: u32,
    /// Whose it was (0: the system's).
    pub uid: u32,
    pub what: &'a str,
    pub ended: &'a str,
    /// "120 ms", or nothing.
    pub took: &'a str,
}

impl Line<'_> {
    /// What happened, how it ended and how long it took, in one.
    pub fn words(&self) -> String {
        let mut t = self.what.to_string();
        if !self.ended.is_empty() {
            t += &format!(" — {}", self.ended);
        }
        if !self.took.is_empty() {
            t += &format!(" ({})", self.took);
        }
        t
    }
}

pub fn read(line: &str) -> Option<Line<'_>> {
    let w: Vec<&str> = line.split(" | ").collect();
    if w.len() < 6 {
        return None;
    }
    let (s, ms) = w[1].split_once('.')?;
    let inside = w[3].split_once('[').map_or("", |x| x.1.trim_end().trim_end_matches(']'));
    let (p, u) = inside.split_once('/').unwrap_or((inside, "0"));
    let who = (p.parse().unwrap_or(0), u.parse().unwrap_or(0));
    Some(Line {
        when: w[0],
        up: s.trim().parse::<u64>().ok()? * 1000 + ms.trim().parse::<u64>().ok()?,
        level: Level::read(w[2])?,
        part: crate::names::new(w[3].split('[').next().unwrap_or("").trim()),
        pid: who.0,
        uid: who.1,
        what: w[4].trim(),
        ended: w[5].trim().trim_end_matches(" |"),
        took: w.get(6).map_or("", |t| t.trim()),
    })
}

/// How serious something is that another program (or the kernel) said in its own words.
pub fn level_of(text: &str) -> Level {
    let t = text.to_ascii_lowercase();
    let has = |l: &[&str]| l.iter().any(|w| t.contains(w));
    if has(&["kernel panic", "out of memory", "i/o error", "blocked for more than", "soft lockup", "gpu hang", "nvrm: xid", "bug: ", "oops:", "ext4-fs error"]) {
        return Level::Error;
    }
    // (Mantel looks for each of its settings files, and most people have few of them)
    if has(&["no error", "0 error", "without error", "failed: file does not exist"]) {
        return Level::Info;
    }
    if has(&["error", "failed", "failure", "couldn't", "could not", "cannot ", "can't ", "denied", "traceback", "panicked", "fatal", "segfault", "timed out", "didn't"]) {
        return Level::Warn;
    }
    Level::Info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_written_and_read_back() {
        let mut e = Event::new("hearth-sys", Level::Error, "block a\nUSB device | now").ended("wrong: the PC didn't do it").took(120);
        (e.at, e.up, e.pid, e.uid) = (1_798_000_000_123, 12_345, 150, 0);
        let l = e.line();
        assert!(l.contains(".123 ") && l.contains(" | 12.345 | ERROR | brackhorn-sys[150] | block a ⏎ USB device ¦ now | wrong: the PC didn't do it | 120 ms"), "{l}");
        let r = read(&l).unwrap();
        assert_eq!((r.up, r.level, &*r.part, r.what, r.ended), (12_345, Level::Error, "brackhorn-sys", "block a ⏎ USB device ¦ now", "wrong: the PC didn't do it"));
        assert_eq!(Event::from_wire(&e.wire()).unwrap(), e);
        e.uid = 1000;
        let l = e.line();
        assert!(l.contains("brackhorn-sys[150/1000]"));
        let r = read(&l).unwrap();
        assert_eq!((r.pid, r.uid, r.took), (150, 1000, "120 ms"));
        assert_eq!(r.words(), "block a ⏎ USB device ¦ now — wrong: the PC didn't do it (120 ms)");
        e.pid = 0;
        assert_eq!((read(&e.line()).unwrap().pid, read(&e.line()).unwrap().uid), (0, 1000));
        // nothing to say about how it ended or how long: still a line that can be read
        let l = Event::new("init", Level::Info, "up").line();
        assert_eq!(read(&l).unwrap().ended, "", "{l}");
        for bad in ["", "words", "a | b | c | d | e | f | g"] {
            assert!(read(bad).is_none());
        }
        assert!(Event::from_wire("{}").is_none() && Event::from_wire("[1").is_none());
    }

    #[test]
    fn very_long_words_are_cut_between_letters() {
        let l = Event::new("x", Level::Info, &"é".repeat(5000)).line();
        assert!(l.len() < LONG + 200, "{}", l.len());
    }

    #[test]
    fn what_others_say_is_weighed() {
        assert_eq!(level_of("nvme0n1: I/O error, dev nvme0n1"), Level::Error);
        assert_eq!(level_of("connection failed"), Level::Warn);
        assert_eq!(level_of("finished with 0 errors"), Level::Info);
        assert_eq!(level_of("listening"), Level::Info);
    }
}
