//! Output files, followed as they grow: the services' (/run/log/*.log, for the keeper) and, while somebody is signed in, those of their own
//! services, their session and Mantel. A person's files are read by a program of theirs (hearth-session), never by one of the system's, and
//! handed in like everything else. Nothing runs while nothing is written.
//!
//! A program that can't hand a line in by itself (Mantel and the sign-in page: QML) says it in its output as
//!   HEARTH-LOG {"w": "what happened", "e": "how it ended", "l": "warn", "d": 120}
//! and it's a line like any other of Hearth's.

use crate::keep::Voices;
use crate::line::{level_of, Event, Level};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// What comes before a line of Hearth's own in a program's output.
const MARK: &str = "HEARTH-LOG ";

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn services(name: &str) -> Option<&str> {
    name.strip_suffix(".log").filter(|n| !NOT.contains(n))
}

/// Their own services' output. (What their service manager says is handed in by itself: session.log, servers.log.)
fn theirs(name: &str) -> Option<&str> {
    name.strip_suffix(".log").filter(|n| !["session", "servers"].contains(n))
}

fn desktops(name: &str) -> Option<&str> {
    name.strip_suffix(".log")
}

/// Steam's, wherever it is: only its record of games' programs (the rest of it is much, and Send logs brings it).
fn steams(name: &str) -> Option<&str> {
    (name == "gameprocess_log.txt").then_some("games")
}

fn mantels(name: &str) -> Option<&str> {
    (name == "nimbus-shell.log").then_some("mantel")
}

/// Output files that come here another way already.
const NOT: [&str; 3] = ["syslog", "hearth-init", "heartbeat"];
/// Read at once from one file; further behind than that, the older part is left out and counted.
const BEHIND: u64 = 1 << 20;

/// The services' own output, as it grows.
pub struct Files {
    dir: PathBuf,
    /// Which part a file's lines belong to; none: it isn't read.
    part: fn(&str) -> Option<&str>,
    /// Whose they are.
    uid: u32,
    pub(crate) at: BTreeMap<String, u64>,
    half: BTreeMap<String, String>,
    first: bool,
    /// Steam's record is made into games starting and ending.
    games: Option<Games>,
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
        Files { dir: dir.into(), part: services, uid: 0, first: at.is_empty(), at, half: BTreeMap::new(), games: None }
    }

    /// Somebody's own: from here on, since what's in them already was said at an earlier sign-in.
    fn from_now(dir: PathBuf, uid: u32, part: fn(&str) -> Option<&str>) -> Files {
        let at = names(&dir).into_iter().filter(|n| part(n).is_some()).filter_map(|n| Some((n.clone(), std::fs::metadata(dir.join(&n)).ok()?.len()))).collect();
        Files { dir, part, uid, first: false, at, half: BTreeMap::new(), games: None }
    }

    /// What a file got since the last time.
    pub fn more(&mut self, name: &str) -> Vec<Event> {
        let Some(part) = (self.part)(name) else { return Vec::new() };
        let mut out = Vec::new();
        // (a pipe with that name mustn't hold this up)
        let Ok(mut f) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(self.dir.join(name)) else { return out };
        let Ok(len) = f.metadata().map(|m| m.len()) else { return out };
        let from = self.at.entry(name.to_string()).or_insert(0);
        if len < *from {
            *from = 0; // (put aside by the service manager, and gone on empty)
        }
        if len == *from {
            return out;
        }
        if len - *from > BEHIND {
            out.push(Event { pid: 0, uid: self.uid, ..Event::new(part, Level::Warn, &format!("({} KB of its output left out: it said too much at once)", (len - *from - BEHIND) >> 10)) });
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
            if let Some(g) = &mut self.games {
                out.extend(g.hear(&l).map(|e| Event { pid: 0, uid: self.uid, ..e }));
                continue;
            }
            out.push(self.said(part, &l));
        }
        out
    }

    fn said(&self, part: &str, l: &str) -> Event {
        if let Some(e) = l.split_once(MARK).and_then(|(_, j)| Event::said_in_its_output(part, j)) {
            return Event { uid: self.uid, ..e };
        }
        let mut e = Event { pid: 0, uid: self.uid, other: true, ..Event::new(part, level_of(l), without_name(without_time(l))) };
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
        let v = names(&self.dir).iter().flat_map(|n| self.more(n)).collect();
        self.first = false;
        v
    }
}

/// Steam's record of the programs of each game, which says how they ended:
///   [2026-12-30 01:02:03] AppID 570 adding PID 4242 as a tracked process "…"
///   [2026-12-30 01:42:03] AppID 570 no longer tracking PID 4242, exit code 0
/// A game is many programs: its first is the game starting, its last the game ending.
#[derive(Default)]
struct Games(BTreeMap<u64, (std::collections::BTreeSet<u64>, std::time::Instant, i64)>);

impl Games {
    fn hear(&mut self, l: &str) -> Option<Event> {
        let w: Vec<&str> = l.split_once("AppID ")?.1.split_whitespace().collect();
        let app: u64 = w.first()?.parse().ok()?;
        let after = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).and_then(|n| n.trim_matches(|c: char| c != '-' && !c.is_ascii_digit()).parse::<i64>().ok());
        let pid = after("PID")? as u64;
        if w.get(1) == Some(&"adding") {
            if let Some(g) = self.0.get_mut(&app) {
                g.0.insert(pid);
                return None;
            }
            self.0.insert(app, ([pid].into(), std::time::Instant::now(), 0));
            return Some(Event::new("games", Level::Info, &format!("Steam game {app} starts")));
        }
        if !l.contains("no longer tracking") {
            return None;
        }
        let g = self.0.get_mut(&app)?;
        g.0.remove(&pid);
        // (one that broke among those that ended well is what's looked for)
        if let Some(c) = after("code").filter(|c| *c != 0) {
            g.2 = c;
        }
        if !g.0.is_empty() {
            return None;
        }
        let (_, since, code) = self.0.remove(&app)?;
        let e = Event::new("games", if code == 0 { Level::Info } else { Level::Warn }, &format!("Steam game {app} ends"));
        Some(e.ended(&format!("exit code {code}")).took(since.elapsed().as_millis() as u64))
    }
}

/// Without the name of the program, which the line has already ("[hearth-login] …").
fn without_name(l: &str) -> &str {
    l.strip_prefix("[hearth-").and_then(|r| r.split_once("] ")).filter(|(n, w)| !n.contains(' ') && !w.is_empty()).map_or(l, |x| x.1)
}

/// Without the time a program puts before its own words ("2026-12-30T00:38:38.784619Z  WARN …"): the line has one, and the same words said
/// again are known again.
fn without_time(l: &str) -> &str {
    let b = l.as_bytes();
    // (the window manager's: since its own start; and milliseconds since 1970)
    let own = |n: usize, f: &dyn Fn(usize, u8) -> bool| (b.len() > n + 1 && b[n] == b' ' && b[..n].iter().enumerate().all(|(i, c)| f(i, *c))).then(|| l[n + 1..].trim_start());
    if let Some(words) = own(12, &|i, c| if i == 2 || i == 5 { c == b':' } else if i == 8 { c == b'.' } else { c.is_ascii_digit() }).or_else(|| own(13, &|_, c| c.is_ascii_digit())) {
        return words;
    }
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

/// Who gets the lines.
pub trait Taker {
    /// Whether anybody still wants them.
    fn take(&mut self, e: Event) -> bool;
    /// All that was there has been read.
    fn read(&mut self, _: &[Files]) {}
    /// Something is still to be said once it's quiet: how long that takes, and saying it.
    fn waits(&self) -> Option<Duration> {
        None
    }
    fn quiet(&mut self) {}
}

pub struct Following<T: Taker> {
    pub files: Vec<Files>,
    pub to: T,
}

impl<T: Taker> Following<T> {
    fn all(&mut self) -> bool {
        let good = self.files.iter_mut().flat_map(Files::all).all(|e| self.to.take(e));
        self.to.read(&self.files);
        good
    }
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads what's there, then what comes, until nobody wants it.
pub fn follow<T: Taker>(f: &Mutex<Following<T>>) -> Result<(), std::io::Error> {
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut at: BTreeMap<i32, usize> = BTreeMap::new();
    // (a folder that isn't there yet, as Steam's before Steam was ever started: looked for again when something else comes)
    let look = |at: &mut BTreeMap<i32, usize>, files: &[Files]| {
        let mut new = Vec::new();
        for (i, d) in files.iter().enumerate().filter(|(i, _)| !at.values().any(|x| x == i)).collect::<Vec<_>>() {
            let c = std::ffi::CString::new(d.dir.as_os_str().as_bytes()).unwrap_or_default();
            let w = unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_MODIFY | libc::IN_CREATE | libc::IN_MOVED_TO) };
            if w >= 0 {
                at.insert(w, i);
                new.push(i);
            }
        }
        new
    };
    look(&mut at, &held(f).files);
    if at.is_empty() {
        let e = std::io::Error::last_os_error();
        unsafe { libc::close(fd) };
        return Err(e);
    }
    let mut b = [0u64; 512];
    let mut on = held(f).all();
    while on {
        let waits = held(f).to.waits();
        if let Some(t) = waits {
            let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut p, 1, t.as_millis() as i32) } == 0 {
                held(f).to.quiet();
            }
        }
        let n = unsafe { libc::read(fd, b.as_mut_ptr() as *mut libc::c_void, std::mem::size_of_val(&b)) };
        if n <= 0 {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let bytes = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) };
        let mut new = std::collections::BTreeSet::new();
        let (mut i, mut over) = (0, false);
        while i + 16 <= bytes.len() {
            let four = |a: usize| u32::from_ne_bytes([bytes[a], bytes[a + 1], bytes[a + 2], bytes[a + 3]]);
            over |= four(i + 4) & libc::IN_Q_OVERFLOW != 0;
            let len = four(i + 12) as usize;
            let name = bytes.get(i + 16..i + 16 + len).unwrap_or(&[]);
            if let Some(d) = at.get(&(four(i) as i32)) {
                new.insert((*d, String::from_utf8_lossy(name.split(|c| *c == 0).next().unwrap_or(&[])).into_owned()));
            }
            i += 16 + len;
        }
        {
            let mut f = held(f);
            let f = &mut *f;
            if at.len() < f.files.len() {
                for i in look(&mut at, &f.files) {
                    new.extend(names(&f.files[i].dir).into_iter().map(|n| (i, n)));
                }
            }
            on = if over { f.all() } else { new.iter().flat_map(|(d, n)| f.files[*d].more(n)).collect::<Vec<_>>().into_iter().all(|e| f.to.take(e)) };
            f.to.read(&f.files);
        }
        // What says a lot is read a few times a second, not at every word.
        std::thread::sleep(Duration::from_millis(100));
    }
    unsafe { libc::close(fd) };
    Ok(())
}

/// A person's: what's said too often is held back here already.
struct Theirs {
    voices: Voices,
    hand_in: fn(Event),
}

impl Taker for Theirs {
    fn take(&mut self, e: Event) -> bool {
        self.voices.hear(e).into_iter().for_each(self.hand_in);
        true
    }
    fn waits(&self) -> Option<Duration> {
        self.voices.owes().then_some(Duration::from_secs(5))
    }
    fn quiet(&mut self) {
        self.voices.owed().into_iter().for_each(self.hand_in);
    }
}

/// Hands in what somebody's own programs say while they're signed in.
pub struct Person(Arc<Mutex<Following<Theirs>>>);

/// `uid`'s, whose programs write in these folders; from now on. As them.
pub fn person(home: &Path, runtime: &Path, uid: u32) -> Person {
    let (services, desktop) = (home.join(".local/state/hearth/log"), home.join(".local/share/nimbus"));
    for d in [&services, &desktop] {
        let _ = std::fs::create_dir_all(d);
    }
    let mut files = vec![Files::from_now(services, uid, theirs), Files::from_now(desktop, uid, desktops), Files::from_now(runtime.into(), uid, mantels)];
    for d in [".local/share/Steam/logs", ".steam/debian-installation/logs", ".var/app/com.valvesoftware.Steam/.local/share/Steam/logs"] {
        // (two names for one folder are one)
        let d = std::fs::canonicalize(home.join(d)).unwrap_or_else(|_| home.join(d));
        if !files.iter().any(|f| f.dir == d) {
            files.push(Files { games: Some(Games::default()), ..Files::from_now(d, uid, steams) });
        }
    }
    let p = Person(Arc::new(Mutex::new(Following { files, to: Theirs { voices: Voices::default(), hand_in: crate::event } })));
    let f = p.0.clone();
    crate::keep::thread("their-words", move || {
        if let Err(e) = follow(&f) {
            crate::say("session", Level::Warn, &format!("what this person's programs say can't be followed: {e}"));
        }
    });
    p
}

impl Person {
    /// Their last words, before the program that follows them ends.
    pub fn last(&self) {
        let mut f = held(&self.0);
        f.all();
        f.to.quiet();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-log-follow-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn add(p: &Path, t: &str) {
        std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap().write_all(t.as_bytes()).unwrap();
    }

    #[test]
    fn what_a_program_that_cant_hand_in_says_is_a_line_of_hearths() {
        let d = place("mark");
        let mut f = Files::from_now(d.clone(), 1000, mantels);
        add(&d.join("nimbus-shell.log"), "  INFO qml: HEARTH-LOG {\"w\":\"a notice: Saved\"}\n\x1b[33m  WARN\x1b[0m qml: HEARTH-LOG {\"w\":\"bluetooth is turned on\",\"e\":\"it didn't work\",\"l\":\"error\",\"d\":120}\n  INFO qml: HEARTH-LOG {broken\n  INFO: just words\n");
        add(&d.join("other.log"), "not Mantel's\n");
        let v = f.all();
        assert_eq!(v.len(), 4);
        assert_eq!((v[0].part.as_str(), v[0].what.as_str(), v[0].uid, v[0].pid, v[0].level, v[0].other), ("mantel", "a notice: Saved", 1000, 0, Level::Info, false));
        assert_eq!((v[1].ended.as_str(), v[1].level, v[1].took), ("it didn't work", Level::Error, Some(120)));
        assert!(v[2].other && v[2].what.contains("{broken") && v[3].other);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_programs_own_time_is_left_out() {
        assert_eq!(without_time("2026-12-30T00:38:38.784619Z  WARN ntpd: x"), "WARN ntpd: x");
        assert_eq!(without_time("2026/12/29 17:38:35 [ERROR] - y"), "[ERROR] - y");
        assert_eq!(without_time("2026-12-29 17:38:35"), "2026-12-29 17:38:35");
        assert_eq!(without_time("00:07:01.603 [ERROR] [x.c:1] y"), "[ERROR] [x.c:1] y");
        assert_eq!(without_time("1798598510983 [rust] z"), "[rust] z");
        assert_eq!(without_time("179859851098 is a number"), "179859851098 is a number");
        for l in ["2026-12-29 is a day", "é026-12-29T", "plain"] {
            assert_eq!(without_time(l), l);
        }
        assert_eq!(without_name("[hearth-login] signed in"), "signed in");
        assert_eq!(without_name("[hearth-x y] z"), "[hearth-x y] z");
    }

    #[test]
    fn a_game_starts_and_ends_with_how_and_where_steam_came_later() {
        static GOT: Mutex<Vec<Event>> = Mutex::new(Vec::new());
        let d = place("steam");
        let logs = d.join("Steam/logs");
        std::fs::create_dir_all(d.join("a")).unwrap();
        let files = vec![Files::from_now(d.join("a"), 1000, theirs), Files { games: Some(Games::default()), ..Files::from_now(logs.clone(), 1000, steams) }];
        let f = Arc::new(Mutex::new(Following { files, to: Theirs { voices: Voices::default(), hand_in: |e| GOT.lock().unwrap().push(e) } }));
        std::thread::spawn({
            let f = f.clone();
            move || follow(&f)
        });
        std::thread::sleep(Duration::from_millis(300));
        // Steam is put on the PC and a game started, after they signed in
        std::fs::create_dir_all(&logs).unwrap();
        let g = logs.join("gameprocess_log.txt");
        add(&g, "[2026-12-30 01:02:03] AppID 570 adding PID 42 as a tracked process \"/home/chris/x/dota.sh\"\n[2026-12-30 01:02:03] AppID 570 adding PID 43 as a tracked process \"\"\n");
        add(&logs.join("console-linux.txt"), "much else\n");
        add(&d.join("a/x.log"), "something\n");
        std::thread::sleep(Duration::from_millis(500));
        add(&g, "[2026-12-30 01:42:03] AppID 570 no longer tracking PID 43, exit code 139\n[2026-12-30 01:42:03] AppID 570 no longer tracking PID 42, exit code 0\n");
        let begun = std::time::Instant::now();
        while GOT.lock().unwrap().len() < 3 && begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let got: Vec<(String, String, Level)> = GOT.lock().unwrap().iter().filter(|e| e.part == "games").map(|e| (e.what.clone(), e.ended.clone(), e.level)).collect();
        assert_eq!(got, [("Steam game 570 starts".to_string(), String::new(), Level::Info), ("Steam game 570 ends".to_string(), "exit code 139".to_string(), Level::Warn)]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_persons_files_from_now_on_and_their_last_words() {
        static GOT: Mutex<Vec<Event>> = Mutex::new(Vec::new());
        let d = place("person");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        add(&a.join("sound.log"), "from the sign-in before\n");
        let files = vec![Files::from_now(a.clone(), 1000, theirs), Files::from_now(b.clone(), 1000, desktops)];
        let p = Person(Arc::new(Mutex::new(Following { files, to: Theirs { voices: Voices::default(), hand_in: |e| GOT.lock().unwrap().push(e) } })));
        let f = p.0.clone();
        std::thread::spawn(move || follow(&f));
        std::thread::sleep(Duration::from_millis(300));
        add(&a.join("sound.log"), "[hearth-sound] a new one\n");
        add(&a.join("session.log"), "handed in by itself\n");
        add(&b.join("firebox.log"), "error: no output\n");
        let begun = std::time::Instant::now();
        while GOT.lock().unwrap().len() < 2 && begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        // put aside and gone on empty
        std::fs::write(b.join("firebox.log"), "x\n").unwrap();
        add(&a.join("sound.log"), "the last");
        add(&a.join("sound.log"), " word\n");
        p.last();
        let got: Vec<(String, String)> = GOT.lock().unwrap().iter().map(|e| (e.part.clone(), e.what.clone())).collect();
        let mut sorted = got.clone();
        sorted.sort();
        assert_eq!(sorted, [("firebox", "error: no output"), ("firebox", "x"), ("sound", "a new one"), ("sound", "the last word")].map(|(a, b)| (a.to_string(), b.to_string())), "{got:?}");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
