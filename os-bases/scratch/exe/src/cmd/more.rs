//! More small programs that come with Windows: taskkill, sort, more, attrib, choice and robocopy.
use std::{collections::HashSet, fs, io::Read, path::{Path, PathBuf}, time::{Duration, Instant}};

use super::{files, key, line, lines_of, out, pieces, screen, sum, text_of, tools::{chosen, free, nearest, Out}, wrong, yes};
use crate::{file, path, system};

// ---- taskkill
pub fn taskkill(rest: &str) -> u32 {
    let (mut pids, mut names, mut force, mut below, mut filters) = (Vec::<u32>::new(), Vec::<String>::new(), false, false, Vec::<String>::new());
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() {
        let mut value = || w.next().unwrap_or_default();
        match a.to_lowercase().as_str() {
            "/f" => force = true,
            "/t" => below = true,
            "/pid" => { let v = value(); let Ok(n) = v.parse() else { wrong(&format!("ERROR: The process \"{v}\" not found.")); return 128 }; pids.push(n); }
            "/im" => names.push(value()),
            "/fi" => filters.push(value()),
            _ => { wrong(&format!("ERROR: Invalid argument/option - '{a}'.\r\nType \"TASKKILL /?\" for usage.")); return 1 }
        }
    }
    if pids.is_empty() && names.is_empty() && filters.is_empty() { wrong("ERROR: Invalid syntax. Neither /FI nor /PID nor /IM were specified."); return 1 }
    let all = system::tasks();
    let mut those = all.clone();
    for f in &filters { if !chosen(&mut those, f) { wrong("ERROR: The search filter cannot be recognized."); return 1 } }
    let (me, mut todo, mut r) = (std::process::id(), Vec::<(String, u32)>::new(), 0);
    for p in &pids { match those.iter().find(|t| t.1 == *p) { Some(t) => todo.push((t.0.clone(), t.1)), None => { wrong(&format!("ERROR: The process \"{p}\" not found.")); r = 128; } } }
    for n in &names { let had = todo.len(); todo.extend(those.iter().filter(|t| t.1 != me && file::fits(&t.0, n)).map(|t| (t.0.clone(), t.1))); if todo.len() == had { wrong(&format!("ERROR: The process \"{n}\" not found.")); r = 128; } }
    if pids.is_empty() && names.is_empty() { todo.extend(those.iter().filter(|t| t.1 != me).map(|t| (t.0.clone(), t.1))); if todo.is_empty() { line("INFO: No tasks running with the specified criteria."); return 0 } }
    if below {
        let up = system::parents();
        let mut i = 0;
        while i < todo.len() { let p = todo[i].1; for (c, _) in up.iter().filter(|x| x.1 == p && x.0 != me) { if !todo.iter().any(|t| t.1 == *c) { todo.push((all.iter().find(|t| t.1 == *c).map_or(String::new(), |t| t.0.clone()), *c)); } } i += 1; }
        // (who was started last goes first: nobody starts another one meanwhile)
        todo.reverse();
    }
    let mut seen = HashSet::new();
    for (n, p) in todo.into_iter().filter(|t| seen.insert(t.1)) {
        // (asking a window to close from outside isn't here: Windows says the same of a program without one)
        if !force { wrong(&format!("ERROR: The process \"{n}\" with PID {p} could not be terminated.\r\nReason: This process can only be terminated forcefully (with /F option).")); r = 1; continue }
        if system::kill(p) { line(&format!("SUCCESS: The process \"{n}\" with PID {p} has been terminated.")); } else { wrong(&format!("ERROR: The process \"{n}\" with PID {p} could not be terminated.\r\nReason: Access is denied.")); r = 1; }
    }
    r
}

// ---- sort
pub fn sort(rest: &str) -> u32 {
    let (mut back, mut from, mut to, mut case, mut once, mut files) = (false, 0usize, None, false, false, Vec::new());
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() {
        let low = a.to_lowercase();
        if let Some(n) = low.strip_prefix("/+") { match n.parse::<usize>() { Ok(n) if n > 0 => from = n - 1, _ => { wrong("Invalid switch."); return 1 } } continue }
        match low.as_str() {
            "/o" | "/output" => to = w.next(),
            "/c" | "/case" | "/case_sensitive" => case = true,
            "/uni" | "/uniq" | "/unique" => once = true,
            // (how much memory it takes, where it keeps things meanwhile, and the language: ours to choose)
            "/m" | "/memory" | "/rec" | "/record_maximum" | "/t" | "/temporary" | "/l" | "/locale" => { w.next(); }
            x if x.len() > 1 && "/reverse".starts_with(x) => back = true,
            x if x.starts_with('/') => { wrong("Invalid switch."); return 1 }
            _ => files.push(a),
        }
    }
    let mut all = Vec::new();
    if files.is_empty() { let mut b = Vec::new(); let _ = std::io::stdin().read_to_end(&mut b); all = lines_of(&text_of(&b)); }
    for f in &files { match fs::read(path::real(f)) { Ok(b) => all.extend(lines_of(&text_of(&b))), Err(_) => { wrong("The system cannot find the file specified."); return 1 } } }
    let of = |l: &String| -> String { let t = match l.char_indices().nth(from) { Some((i, _)) => &l[i..], None => "" }; if case { t.into() } else { t.to_lowercase() } };
    all.sort_by_cached_key(of);
    if back { all.reverse(); }
    if once { all.dedup_by(|a, b| if case { a == b } else { a.to_lowercase() == b.to_lowercase() }); }
    let t: String = all.iter().map(|l| format!("{l}\r\n")).collect();
    // (everything was read before: it can go where it came from)
    match to { Some(f) => if let Err(e) = fs::write(path::real(&f), t) { return wrong(&files::why(&e)) }, None => { let mut o = Out::default(); o.put(t.as_bytes()); o.now(); } }
    0
}

// ---- more
pub fn more(rest: &str) -> u32 {
    let (mut skip, mut squeeze, mut tab, mut clear, mut files) = (0usize, false, 8usize, false, Vec::new());
    for a in pieces(rest) {
        let low = a.to_lowercase();
        if let Some(n) = low.strip_prefix('+').and_then(|n| n.parse::<usize>().ok()) { skip = n; } else if let Some(h) = low.strip_prefix('/') { for h in h.split('/') { match h { "e" | "p" => {} "c" => clear = true, "s" => squeeze = true, _ => match h.strip_prefix('t').and_then(|n| n.parse().ok()) { Some(n) => tab = n, None => { wrong("Invalid switch"); return 1 } } } } } else { files.push(a); }
    }
    let mut texts = Vec::new();
    if files.is_empty() { let mut b = Vec::new(); let _ = std::io::stdin().read_to_end(&mut b); texts.push((String::new(), b)); }
    for f in &files { match fs::read(path::real(f)) { Ok(b) => texts.push((f.clone(), b)), Err(_) => { wrong(&format!("Cannot access file {}", path::whole(f))); return 1 } } }
    let (shows, mut size) = (screen(1), unsafe { std::mem::zeroed::<libc::winsize>() });
    if shows { unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut size); } }
    let (rows, columns) = (size.ws_row.max(5) as usize - 1, size.ws_col.max(20) as usize);
    let (mut o, mut used) = (Out::default(), 0);
    for (name, b) in &texts {
        let all = lines_of(&text_of(b));
        let (n, mut empty) = (all.len(), false);
        for (i, l) in all.iter().enumerate().skip(skip) {
            if squeeze && l.is_empty() && empty { continue }
            empty = l.is_empty();
            let mut t = String::new();
            for c in l.chars() { if c == '\t' { for _ in 0..tab.max(1) - t.chars().count() % tab.max(1) { t.push(' '); } } else { t.push(c); } }
            let high = t.chars().count().div_ceil(columns).max(1);
            if shows && used > 0 && used + high > rows {
                o.now();
                out(&if name.is_empty() { "-- More --".to_string() } else { format!("-- More ({}%) --", i * 100 / n.max(1)) });
                // (what's shown may come in by the same way as the keys would: they're asked for where the person is)
                let k = ask_key();
                out("\r                        \r");
                match k { Some(b'q' | b'Q' | 3) | None => return 0, Some(b'\r' | b'\n') => used = rows - 1, _ => used = 0 }
                if clear && used == 0 { out("\x1b[2J\x1b[H"); }
            }
            used += high;
            o.put(format!("{t}\r\n").as_bytes());
            if o.gone { return 0 }
        }
    }
    o.now();
    0
}
/// One key from the terminal itself, whatever is read from just now.
fn ask_key() -> Option<u8> {
    use std::os::fd::AsRawFd;
    let f = fs::File::open("/dev/tty").ok()?;
    let fd = f.as_raw_fd();
    unsafe {
        let mut was: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(fd, &mut was) != 0 { return None }
        let mut t = was;
        t.c_lflag &= !(libc::ICANON | libc::ECHO);
        libc::tcsetattr(fd, libc::TCSANOW, &t);
        let mut b = [0u8; 1];
        let n = (&f).read(&mut b);
        libc::tcsetattr(fd, libc::TCSANOW, &was);
        n.is_ok_and(|n| n == 1).then_some(b[0])
    }
}

// ---- attrib
pub fn attrib(rest: &str) -> u32 {
    let (mut on, mut off, mut what, mut deep, mut folders) = (String::new(), String::new(), None::<String>, false, false);
    for a in pieces(rest) {
        let low = a.to_lowercase();
        match low.as_str() {
            "/s" => deep = true, "/d" => folders = true, "/l" => {}
            _ if low.len() == 2 && low.starts_with(['+', '-']) && "rahsionpuvxb".contains(&low[1..]) => if low.starts_with('+') { on.push_str(&low[1..]) } else { off.push_str(&low[1..]) },
            _ if low.starts_with('/') || what.is_some() => { wrong(&format!("Parameter format not correct -{}", if low.starts_with('/') { "" } else { " " })); return 1 }
            _ => what = Some(a),
        }
    }
    let what = what.unwrap_or_else(|| "*".into());
    let cut = what.rfind(['\\', '/', ':']).map_or(0, |i| i + 1);
    let (d, n) = what.split_at(cut);
    let top = path::real(if d.is_empty() { "." } else { d });
    let wild = n.contains(['*', '?']);
    let mut all: Vec<PathBuf> = Vec::new();
    for f in if deep { files::tree(&top) } else { vec![top.clone()] } { all.extend(files::all_in(&f).into_iter().filter(|e| if wild { file::fits(&e.0, n) && (folders || !e.1.is_dir()) } else { e.0.eq_ignore_ascii_case(n) }).map(|e| e.1)); }
    if all.is_empty() { wrong(&format!("File not found - {}", path::whole(&what))); return 1 }
    let mut r = 0;
    for p in all {
        let Some(a) = files::About::of(&p) else { continue };
        if on.is_empty() && off.is_empty() {
            let l = a.letters();
            let has = |c: char| if l.contains(c) { c.to_ascii_uppercase() } else { ' ' };
            line(&format!("{}  {}{}{}               {}", has('a'), has('s'), has('h'), has('r'), path::show(&p)));
            continue
        }
        // (a folder's own marking says nothing about what's in it, and taking its writing away here would)
        if p.is_dir() { continue }
        let lock = |yes: bool| { use std::os::unix::fs::PermissionsExt; let m = fs::metadata(&p)?.permissions().mode(); fs::set_permissions(&p, fs::Permissions::from_mode(if yes { m & !0o222 } else { m | 0o200 })) };
        if on.contains('r') || off.contains('r') { if let Err(e) = lock(on.contains('r')) { wrong(&format!("{} - {}", files::why(&e).trim_end_matches('.'), path::show(&p))); r = 1; } }
        // (here a file is hidden by a . before its name: that isn't changed behind a program's back)
        if on.contains(['h', 's']) && !a.letters().contains('h') || off.contains('h') && a.letters().contains('h') { wrong(&format!("{}: whether a file is hidden or the system's can't be changed here.", path::show(&p))); r = 1; }
    }
    r
}

// ---- choice
pub fn choice(rest: &str) -> u32 {
    let (mut keys, mut quiet, mut case, mut secs, mut usual, mut text) = ("YN".to_string(), false, false, None, None, String::new());
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() {
        let low = a.to_lowercase();
        // ("/c:abc" is the older way to say "/c abc")
        let (k, v) = match low.split_once(':') { Some((k, _)) => (k.to_string(), Some(a[k.len() + 1..].to_string())), None => (low, None) };
        let mut value = || v.clone().or_else(|| w.next()).unwrap_or_default();
        match k.as_str() { "/c" => keys = value(), "/n" => quiet = true, "/cs" => case = true, "/t" => secs = sum::number(&value()), "/d" => usual = value().chars().next(), "/m" => text = value(), _ => { wrong(&format!("ERROR: Invalid argument/option - '{a}'.")); return 255 } }
    }
    let same = |a: char, b: char| if case { a == b } else { a.eq_ignore_ascii_case(&b) };
    let at = |c: char| keys.chars().position(|k| same(k, c)).map(|i| i as u32 + 1);
    if keys.is_empty() || !keys.chars().all(|c| c.is_ascii_alphanumeric()) { wrong("ERROR: Invalid choice keys."); return 255 }
    if secs.is_some() != usual.is_some() || secs.is_some_and(|n| !(0..=9999).contains(&n)) || usual.is_some_and(|d| at(d).is_none()) { wrong("ERROR: Invalid syntax. /T and /D belong together, and /D has to be one of the choices."); return 255 }
    let shown = if case { keys.clone() } else { keys.to_uppercase() };
    if !text.is_empty() { out(&format!("{text}{}", if quiet { "" } else { " " })); }
    if !quiet { out(&format!("[{}]?", shown.chars().map(String::from).collect::<Vec<_>>().join(","))); }
    // (no time at all means no look at the keys either)
    if let (Some(0), Some(n)) = (secs, usual.and_then(at)) { line(&usual.map(|c| if case { c } else { c.to_ascii_uppercase() }).unwrap_or_default().to_string()); return n }
    let end = secs.map(|n| Instant::now() + Duration::from_secs(n as u64));
    loop {
        let c = if end.is_none_or(|e| waits(e)) { key() } else { usual.map(|c| c as u8) };
        let Some(c) = c else { line(""); return 255 };
        if let Some(n) = at(c as char) { line(&(if case { c as char } else { c.to_ascii_uppercase() as char }).to_string()); return n }
        if screen(1) && !matches!(c, b'\r' | b'\n') { out("\x07"); }
    }
}
/// Whether a key comes before that.
fn waits(end: Instant) -> bool {
    let raw = unsafe { let mut was: libc::termios = std::mem::zeroed(); if libc::tcgetattr(0, &mut was) == 0 { let mut t = was; t.c_lflag &= !(libc::ICANON | libc::ECHO); libc::tcsetattr(0, libc::TCSANOW, &t); Some(was) } else { None } };
    let mut came = false;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut p, 1, left.as_millis().min(60_000) as i32) } > 0 { came = true; break }
        if left.is_zero() { break }
    }
    if let Some(w) = raw { unsafe { libc::tcsetattr(0, libc::TCSANOW, &w); } }
    came
}

// ---- robocopy
#[derive(Default)]
struct Robot { masks: Vec<String>, deep: bool, empty: bool, purge: bool, take: bool, take_folders: bool, say: bool, no_files: bool, no_folders: bool, levels: Option<u32>, not_files: Vec<String>, not_folders: Vec<String>, older: bool, newer: bool, changed: bool, lonely: bool, same: bool, hidden: bool, retry: u32, pause: u64, log: Option<fs::File>, both: bool, folders: [u64; 5], files: [u64; 5], bytes: [u64; 5] }
// (what's counted: all, copied, left as they were, failed, only there)
const ALL: usize = 0;
const COPIED: usize = 1;
const LEFT: usize = 2;
const FAILED: usize = 3;
const EXTRA: usize = 4;
impl Robot {
    fn tell(&mut self, t: &str) { use std::io::Write; if let Some(f) = &mut self.log { let _ = f.write_all(format!("{t}\r\n").as_bytes()); if !self.both { return } } line(t); }
    fn fail(&mut self, what: &str, p: &Path, e: &std::io::Error) { let t = format!("{} ERROR {} (0x{:08X}) {what} {}\r\n{}", super::day(), crate::win::from_io(e), crate::win::from_io(e), path::show(p), files::why(e)); self.tell(&t); }
    fn named(&self, n: &str, p: &Path, of: &[String]) -> bool { let whole = path::show(p); of.iter().any(|m| if m.contains(['\\', '/', ':']) { path::whole(m).eq_ignore_ascii_case(&whole) } else { file::fits(n, m) }) }
    fn folder(&mut self, a: &Path, b: &Path, level: u32) {
        self.folders[ALL] += 1;
        // (what can't be read isn't empty: nothing may be taken away on the other side because of it)
        let all: Result<Vec<(String, PathBuf)>, std::io::Error> = fs::read_dir(a).and_then(|d| d.map(|e| e.map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))).collect());
        let mut all = match all { Ok(v) => v, Err(e) => { self.folders[FAILED] += 1; self.fail("Accessing Source Directory", a, &e); return } };
        all.sort_by_cached_key(|e| e.0.to_lowercase());
        let link = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink());
        let (subs, files): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| e.1.is_dir());
        let wanted: Vec<&(String, PathBuf)> = files.iter().filter(|e| self.masks.iter().any(|m| file::fits(&e.0, m))).collect();
        let fresh = !b.is_dir();
        if !self.no_folders { self.tell(&format!("{:>20}{:>8}\t{}\\", if fresh { "New Dir" } else { "" }, wanted.len(), path::show(a).trim_end_matches('\\'))); }
        if fresh && (level == 0 || self.empty || !wanted.is_empty()) && !self.say { if let Err(e) = fs::create_dir_all(b) { self.folders[FAILED] += 1; self.fail("Creating Destination Directory", b, &e); return } }
        if fresh { self.folders[COPIED] += 1; } else { self.folders[LEFT] += 1; }
        for (n, p) in wanted { self.one(n, p, &b.join(n)); }
        // (it's looked at again what's there now: names that only differ in their letters' size are the same)
        let there = if fresh { Vec::new() } else { files::all_in(b) };
        for (n, p) in there {
            let is_folder = p.is_dir() && !link(&p);
            if if is_folder { subs.iter().any(|s| s.0.eq_ignore_ascii_case(&n)) || !self.deep || self.named(&n, &p, &self.not_folders) } else { files.iter().any(|s| s.0.eq_ignore_ascii_case(&n)) || !self.masks.iter().any(|m| file::fits(&n, m)) || self.named(&n, &p, &self.not_files) } { continue }
            if is_folder { self.folders[EXTRA] += 1; } else { self.files[EXTRA] += 1; self.bytes[EXTRA] += fs::symlink_metadata(&p).map_or(0, |m| m.len()); }
            if !self.purge { continue }
            if !self.no_files { self.tell(&format!("\t*EXTRA {}\t\t{}", if is_folder { "Dir " } else { "File" }, path::show(&p))); }
            if self.say { continue }
            if let Err(e) = if is_folder { fs::remove_dir_all(&p) } else { fs::remove_file(&p) } { self.files[FAILED] += 1; self.fail("Deleting Extra", &p, &e); }
        }
        if self.deep && self.levels.is_none_or(|l| level + 1 < l) {
            for (n, p) in &subs {
                // (a link leads somewhere else, and can lead round in circles)
                if self.named(n, p, &self.not_folders) || link(p) { continue }
                self.folder(p, &b.join(n), level + 1);
            }
        }
        if self.take_folders && !self.say && level > 0 { let _ = fs::remove_dir(a); }
    }
    fn one(&mut self, n: &str, a: &Path, b: &Path) {
        use std::os::unix::fs::MetadataExt;
        let Ok(m) = fs::metadata(a) else { return };
        if self.named(n, a, &self.not_files) || self.hidden && n.starts_with('.') { return }
        self.files[ALL] += 1;
        self.bytes[ALL] += m.len();
        let old = fs::metadata(b).ok();
        // (times a second apart are the same: not every drive keeps them finer)
        let (kind, leave) = match &old {
            None => ("New File", self.lonely),
            Some(o) if o.is_dir() => { self.files[FAILED] += 1; self.fail("Copying File", b, &std::io::Error::from_raw_os_error(libc::EISDIR)); return }
            Some(o) => { let by = m.mtime() - o.mtime(); if by.abs() <= 1 { if o.len() == m.len() { ("same", !self.same) } else { ("Changed", self.changed) } } else if by > 0 { ("Newer", self.newer) } else { ("Older", self.older) } }
        };
        if leave { self.files[LEFT] += 1; self.bytes[LEFT] += m.len(); return }
        if !self.no_files { self.tell(&format!("\t    {kind:<10}\t{:>10}\t{n}", m.len())); }
        if self.say { self.files[COPIED] += 1; self.bytes[COPIED] += m.len(); return }
        let mut left = self.retry;
        loop {
            if old.as_ref().is_some_and(|o| o.permissions().readonly()) { free(b); }
            match files::one_copy(a, b, false) {
                Ok(()) => { self.files[COPIED] += 1; self.bytes[COPIED] += m.len(); if self.take { if let Err(e) = fs::remove_file(a) { self.files[FAILED] += 1; self.fail("Deleting Source File", a, &e); } } return }
                Err(e) => { self.fail("Copying File", a, &e); if left == 0 { self.files[FAILED] += 1; self.bytes[FAILED] += m.len(); return } left -= 1; self.tell(&format!("Waiting {} seconds... Retrying...", self.pause)); std::thread::sleep(Duration::from_secs(self.pause)); }
            }
        }
    }
}
pub fn robocopy(rest: &str) -> u32 {
    let (mut c, mut what, mut list, mut heads, mut sums) = (Robot { pause: 30, ..Robot::default() }, Vec::new(), 0, true, true);
    let bad = |t: &str| { wrong(&format!("ERROR : {t}")); 16 };
    for a in pieces(rest) {
        let low = a.to_lowercase();
        if !low.starts_with('/') { match list { 1 => c.not_files.push(a), 2 => c.not_folders.push(a), _ => what.push(a) } continue }
        list = 0;
        let (k, v) = low.split_once(':').unwrap_or((&low, ""));
        match k {
            "/s" => c.deep = true, "/e" => (c.deep, c.empty) = (true, true), "/mir" => (c.deep, c.empty, c.purge) = (true, true, true), "/purge" => c.purge = true,
            "/mov" => c.take = true, "/move" => (c.take, c.take_folders) = (true, true), "/l" => c.say = true, "/xf" => list = 1, "/xd" => list = 2, "/lev" => c.levels = v.parse().ok(),
            "/xo" => c.older = true, "/xn" => c.newer = true, "/xc" => c.changed = true, "/xl" => c.lonely = true, "/is" => c.same = true, "/it" | "/xx" => {}
            "/xa" if v.chars().all(|c| "rashcneto".contains(c)) => { if v.contains(['r', 'a', 's']) { return bad("/XA only knows H here.") } c.hidden |= v.contains('h'); }
            "/r" => match v.parse() { Ok(n) => c.retry = n, Err(_) => return bad(&format!("Invalid Parameter \"{a}\"")) },
            "/w" => match v.parse() { Ok(n) => c.pause = n, Err(_) => return bad(&format!("Invalid Parameter \"{a}\"")) },
            "/nfl" => c.no_files = true, "/ndl" => c.no_folders = true, "/njh" => heads = false, "/njs" => sums = false, "/tee" => c.both = true,
            "/log" | "/log+" | "/unilog" | "/unilog+" => { let p = path::real(&a[k.len() + 1..]); match fs::OpenOptions::new().create(true).write(true).append(k.ends_with('+')).truncate(!k.ends_with('+')).open(p) { Ok(f) => c.log = Some(f), Err(e) => return bad(&files::why(&e)) } }
            // (how it's shown and how it goes about it. Times and what may be written always go along; Windows' own rights there are none of)
            "/np" | "/nc" | "/ns" | "/bytes" | "/v" | "/ts" | "/fp" | "/eta" | "/x" | "/mt" | "/z" | "/b" | "/zb" | "/j" | "/reg" | "/tbd" | "/fft" | "/dst" | "/copy" | "/dcopy" | "/copyall" | "/sec" | "/secfix" | "/timfix" | "/nocopy" | "/nooffload" | "/compress" | "/256" | "/unicode" | "/xj" | "/xjd" | "/xjf" => { if k == "/nocopy" { return bad("/NOCOPY isn't here yet.") } }
            _ => return bad(&format!("Invalid Parameter #{} : \"{a}\"", what.len() + 1)),
        }
    }
    if what.len() < 2 { return bad("No Destination Directory Specified.") }
    c.masks = if what.len() > 2 { what[2..].iter().map(|m| if m == "*.*" { "*".into() } else { m.clone() }).collect() } else { vec!["*".into()] };
    let (a, b) = (path::real(&what[0]), path::real(&what[1]));
    if !a.is_dir() { wrong(&format!("{} ERROR 2 (0x00000002) Accessing Source Directory {}\\\r\nThe system cannot find the file specified.", super::day(), path::whole(&what[0]))); return 16 }
    let (ra, rb) = (fs::canonicalize(&a).unwrap_or(a.clone()), nearest(&b).unwrap_or(b.clone()));
    // (one in the other: what's taken away or copied there would be what it's copied from)
    if ra == rb || c.purge && ra.starts_with(&rb) || c.deep && rb.starts_with(&ra) { return bad("The source and the destination are in one another.") }
    if c.purge && files::guarded(&b) || c.take && files::guarded(&a) { return bad("A whole drive or your own folder isn't emptied from here.") }
    let bar = "-".repeat(78);
    if heads { let t = format!("\r\n{bar}\r\n   ROBOCOPY     ::     Robust File Copy for Windows\r\n{bar}\r\n\r\n   Source : {}\\\r\n     Dest : {}\\\r\n\r\n    Files : {}\r\n\r\n{bar}\r\n", path::show(&a).trim_end_matches('\\'), path::show(&b).trim_end_matches('\\'), c.masks.join(" ")); c.tell(&t); }
    c.folder(&a, &b, 0);
    if sums {
        let row = |n: &str, v: &[u64; 5]| format!("{n:>8} : {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}", v[ALL], v[COPIED], v[LEFT], 0, v[FAILED], v[EXTRA]);
        let t = format!("\r\n{bar}\r\n\r\n{:>20} {:>9} {:>9} {:>9} {:>9} {:>9}\r\n{}\r\n{}\r\n{}\r\n", "Total", "Copied", "Skipped", "Mismatch", "FAILED", "Extras", row("Dirs", &c.folders), row("Files", &c.files), row("Bytes", &c.bytes));
        c.tell(&t);
    }
    (c.files[COPIED] > 0) as u32 | if c.files[EXTRA] + c.folders[EXTRA] > 0 { 2 } else { 0 } | if c.files[FAILED] + c.folders[FAILED] > 0 { 8 } else { 0 }
}
