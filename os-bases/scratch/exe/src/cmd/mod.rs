//! The command prompt: what runs .bat and .cmd files and `cmd /c …` lines, which installers, build tools and the C library's `system` ask for.
//! It's our own, inside the runner. In the program's space stands a small file where Windows has cmd.exe; starting that one, or a .bat, comes here.
//! Written from Microsoft's pages on each command (learn.microsoft.com, "Windows commands") and what .bat files are known to count on.
//!
//! `read.rs` takes the text apart, `sum.rs` is `set /a`, `files.rs` the commands for files and folders, and here is the rest. `search.rs` and `tools.rs` are
//! programs of their own beside it (findstr, xcopy, reg…), that stand in System32 the same way.

mod files;
mod more;
mod read;
mod search;
mod sum;
mod tools;

use std::{collections::HashMap, path::{Path, PathBuf}, rc::Rc};

use crate::{k32, path, run};
use read::{gap, Cmd, Is, Kind, To, Turn};

pub const PLACE: &str = "C:\\Windows\\System32\\cmd.exe";
const STANDS: &str = "Windows has a small program here. Brackhorn has its own, built into what runs Windows programs, and starts that one instead.\r\n";
const SAYS: &str = "Windows keeps its command prompt here. Brackhorn has its own, built into what runs Windows programs, and starts that one instead.\r\n";

/// So that a program that looks whether there is one finds it. (one that somebody put there themselves stays)
pub fn put_in(space: &Path) { let d = space.join("C/Windows/System32"); for (n, t) in std::iter::once(("cmd", SAYS)).chain(tools::ALL.iter().map(|n| (*n, STANDS))) { let p = d.join(format!("{n}.exe")); if !p.exists() { let _ = std::fs::write(p, t); } } let p = space.join("C/Windows/SysWOW64/msiexec.exe"); if !p.exists() { let _ = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, STANDS)); } }
fn is_batch(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd")) }
/// Which of ours a file stands for, by what's in it: one of the same name that somebody else made is theirs.
fn stands_for(p: &Path) -> Option<&'static str> {
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { return None }
    let n = p.file_stem()?.to_string_lossy().to_lowercase();
    let (n, t) = if n == "cmd" { ("cmd", SAYS) } else { (*tools::ALL.iter().find(|x| **x == n)?, STANDS) };
    (std::fs::metadata(p).ok()?.len() == t.len() as u64 && std::fs::read(p).ok()? == t.as_bytes()).then_some(n)
}
fn is_it(p: &Path) -> bool { stands_for(p).is_some() }
pub fn is_ours(p: &Path) -> bool { is_batch(p) || is_it(p) || crate::msi::is_package(p) }
/// A .bat isn't started by itself: it's the command prompt with a line that names it.
pub fn line_for(file: &Path, line: &str) -> Option<(PathBuf, String)> {
    // (an installer without a program in it is opened with Windows' own)
    if crate::msi::is_package(file) { return Some((path::real(crate::msi::PLACE), format!("{} /i \"{}\"{}", crate::msi::PLACE, path::show(file), first(line).1))) }
    is_batch(file).then(|| (path::real(PLACE), format!("{PLACE} /s /c \"\"{}\"{}\"", path::show(file), first(line).1)))
}
/// A line's first word, without its quotes, and all that comes after it.
fn first(line: &str) -> (String, &str) {
    let l = line.trim_start();
    let end = match l.strip_prefix('"') { Some(r) => r.find('"').map_or(l.len(), |i| i + 2), None => l.find([' ', '\t']).unwrap_or(l.len()) };
    (l[..end].replace('"', ""), &l[end..])
}

/// Why it doesn't simply go on with the next command.
enum Out { Goto(String), Leave(Option<u32>), End(u32) }
type R = Result<u32, Out>;
/// One .bat that runs, or one part of it that was called.
struct Frame { text: Rc<Vec<String>>, at: usize, args: Vec<String>, rest: String, file: String, kept: usize }
/// What setlocal keeps, for endlocal.
struct Kept { vars: Vec<(String, String)>, late: bool, folder: Option<PathBuf> }
struct Shell { frames: Vec<Frame>, fors: Vec<(char, String)>, level: u32, late: bool, echo: bool, kept: Vec<Kept>, pushed: Vec<String>, drives: HashMap<char, String>, asks: bool, line: String }

fn write(fd: i32, mut b: &[u8]) { while !b.is_empty() { let n = unsafe { libc::write(fd, b.as_ptr() as _, b.len()) }; if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue } if n <= 0 { return } b = &b[n as usize..]; } }
fn out(t: &str) { write(1, t.as_bytes()); }
fn line(t: &str) { write(1, format!("{t}\r\n").as_bytes()); }
fn wrong(t: &str) -> u32 { write(2, format!("{t}\r\n").as_bytes()); 1 }
fn screen(fd: i32) -> bool { unsafe { libc::isatty(fd) == 1 } }
/// One line, and not a letter more: what's after it is for the next one who reads.
fn asked() -> Option<String> {
    let mut v = Vec::new();
    loop {
        let mut b = 0u8;
        let n = unsafe { libc::read(0, &raw mut b as _, 1) };
        if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted { continue }
        if n <= 0 { if v.is_empty() { return None } break }
        if b == b'\n' { break }
        v.push(b);
    }
    if v.last() == Some(&b'\r') { v.pop(); }
    Some(text_of(&v))
}
fn yes(what: &str) -> bool { loop { out(&format!("{what} (Y/N)? ")); match asked().map(|a| a.trim().to_lowercase()).as_deref() { Some("y" | "yes") => return true, None | Some("n" | "no") => return false, _ => {} } } }
/// UTF-8 as everything here; old files in the Western letters and those in UTF-16 are known by what's in them.
fn text_of(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) { return String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
    let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b);
    match std::str::from_utf8(b) { Ok(t) => t.into(), Err(_) => String::from_utf16_lossy(&k32::to_wide(1252, b)) }
}
fn lines_of(t: &str) -> Vec<String> { let mut v: Vec<String> = t.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(); if v.last().is_some_and(String::is_empty) { v.pop(); } v }
fn bare(t: &str) -> String { t.replace('"', "") }
/// Words with their quotes on.
fn words(t: &str) -> Vec<String> {
    let (mut v, mut w, mut quoted) = (Vec::new(), String::new(), false);
    for c in t.chars() { if c == '"' { quoted = !quoted; } if !quoted && gap(c) { if !w.is_empty() { v.push(std::mem::take(&mut w)); } } else { w.push(c); } }
    if !w.is_empty() { v.push(w); }
    v
}
/// The words of a line by the rules most programs go by.
fn pieces(t: &str) -> Vec<String> { run::apart(&format!("x {t}")).split_off(1) }
/// The /x ones in small letters, and the others without their quotes.
fn args(t: &str) -> (Vec<String>, Vec<String>) {
    let (mut how, mut what) = (Vec::new(), Vec::new());
    for w in words(t) { if w.starts_with('/') { how.extend(w[1..].split('/').map(str::to_lowercase)); } else { what.push(bare(&w)); } }
    (how, what)
}
fn now() -> (libc::tm, u32) { unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_REALTIME, &mut t); let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&t.tv_sec, &mut m); (m, t.tv_nsec as u32 / 10_000_000) } }
fn day() -> String { let m = now().0; format!("{} {:02}/{:02}/{}", ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][m.tm_wday as usize % 7], m.tm_mon + 1, m.tm_mday, m.tm_year + 1900) }
fn clock() -> String { let (m, c) = now(); format!("{:2}:{:02}:{:02}.{c:02}", m.tm_hour, m.tm_min, m.tm_sec) }
/// "02:05 PM", as folders show it.
fn short_clock(m: &libc::tm) -> String { format!("{:02}:{:02} {}", (m.tm_hour + 11) % 12 + 1, m.tm_min, if m.tm_hour < 12 { "AM" } else { "PM" }) }

const OURS: &[&str] = &["echo", "set", "goto", "call", "exit", "shift", "setlocal", "endlocal", "cd", "chdir", "pushd", "popd", "copy", "move", "del", "erase", "ren", "rename", "md", "mkdir", "rd", "rmdir", "type", "dir", "cls", "ver", "title", "pause", "path", "prompt", "rem", "date", "time", "start", "break", "color", "mklink", "chcp"];
/// Programs that come with Windows and that .bat files count on: said by name, so that it's clear what's missing.
const WINDOWS_OWN: &[&str] = &["assoc", "attrib", "certutil", "choice", "cscript", "expand", "fc", "ftype", "icacls", "ipconfig", "more", "net", "netsh", "ping", "powershell", "regedit", "regsvr32", "robocopy", "rundll32", "sc", "schtasks", "sort", "takeown", "taskkill", "tree", "verify", "vol", "whoami", "wmic", "wscript", "msiexec"];

/// Takes over from the runner: never comes back.
pub fn start(file: &Path, args: &[String]) -> ! {
    // (started by its own path, it's in the space that it stands in)
    if std::env::var_os("BRACKHORN_SPACE").is_none() { if let (true, Some(s)) = (is_it(file), file.ancestors().nth(4)) { std::env::set_var("BRACKHORN_SPACE", s); } }
    path::set_up(file);
    run::with_code();
    let all = match std::env::var(run::LINE) { Ok(l) if !l.is_empty() => l, _ => { let mut a = args.to_vec(); a[0] = path::show(file); run::line(&a) } };
    std::env::remove_var(run::LINE);
    let all = line_for(file, &all).map_or(all, |l| l.1);
    // (one part of a file can call itself again and again: that takes room)
    let which = if crate::msi::is_package(file) { Some("msiexec") } else { stands_for(file).filter(|n| *n != "cmd") };
    if which == Some("msiexec") { crate::msi::about(); }
    let t = std::thread::Builder::new().stack_size(256 << 20).spawn(move || { unsafe { run::at_home(); } let code = match which { Some(n) => tools::run(n, first(&all).1), None => Shell::new(&all).begin() }; run::tell_code(code); unsafe { libc::_exit(run::for_linux(code)) } });
    if let Ok(t) = t { let _ = t.join(); }
    unsafe { libc::_exit(1) }
}

impl Shell {
    fn new(line: &str) -> Shell { Shell { frames: Vec::new(), fors: Vec::new(), level: 0, late: false, echo: true, kept: Vec::new(), pushed: Vec::new(), drives: HashMap::new(), asks: false, line: line.into() } }

    fn begin(&mut self) -> u32 {
        let all = self.line.clone();
        let mut rest = first(&all).1;
        let (mut all_quotes, mut stay) = (false, None);
        loop {
            rest = rest.trim_start();
            let Some(r) = rest.strip_prefix('/') else { break };
            let Some(c) = r.chars().next() else { break };
            rest = &r[c.len_utf8()..];
            match c.to_ascii_lowercase() {
                'c' | 'r' => { stay = Some(false); break }
                'k' => { stay = Some(true); break }
                's' => all_quotes = true,
                'q' => self.echo = false,
                'v' | 'e' | 'f' | 't' => { let n = rest.find([' ', '\t', '/']).unwrap_or(rest.len()); if c.eq_ignore_ascii_case(&'v') { self.late = !rest[..n].eq_ignore_ascii_case(":off"); } rest = &rest[n..]; }
                _ => {}
            }
        }
        if let Some(stay) = stay {
            let t = self.without_quotes(rest.trim_start(), all_quotes);
            let r = self.typed(t.split(['\r', '\n']).next().unwrap_or(""));
            match r { Err(Out::End(c)) => return c, Ok(_) | Err(_) if !stay => return self.level, _ => {} }
        } else { line("Microsoft Windows [Version 10.0.22631]"); }
        self.asks = true;
        loop {
            out(&format!("\r\n{}", self.prompt()));
            let Some(l) = asked() else { return self.level };
            if !screen(0) { line(&l); }
            if let Err(Out::End(c)) = self.typed(&l) { return c }
        }
    }
    /// By the rules on Microsoft's page of cmd: one pair of quotes round a program's name stays, else the first and the last one go.
    fn without_quotes(&self, t: &str, all: bool) -> String {
        let t = t.trim_end();
        if !t.starts_with('"') { return t.into() }
        if !all && t.matches('"').count() == 2 && !t.contains(|c: char| "&<>()@^|".contains(c)) { let w = first(t).0; if w.contains(' ') && self.program(&w).is_some() { return t.into() } }
        let Some(last) = t.rfind('"').filter(|l| *l > 0) else { return t[1..].into() };
        format!("{}{}", &t[1..last], &t[last + 1..])
    }
    /// A line that isn't in a file.
    fn typed(&mut self, t: &str) -> R {
        let t = self.filled(t, false);
        let asks = self.asks;
        let c = read::command(&t, &mut || { if !asks { return None } out("More? "); asked() }).map_err(|e| { self.level = wrong(&e); Out::Leave(None) })?;
        self.run(&c)
    }

    // ---- the names in a text
    fn var(&self, n: &str) -> Option<String> {
        k32::env_get(n).or_else(|| Some(match n.to_uppercase().as_str() {
            "CD" => path::here(), "DATE" => day(), "TIME" => clock(), "ERRORLEVEL" => (self.level as i32).to_string(), "CMDEXTVERSION" => "2".into(), "CMDCMDLINE" => self.line.clone(),
            "RANDOM" => { let mut b = [0u8; 2]; unsafe { libc::getrandom(b.as_mut_ptr() as _, 2, 0); } (u16::from_le_bytes(b) & 0x7fff).to_string() }
            _ => return None,
        }))
    }
    /// "name", "name:what=with" or "name:~from,how many".
    fn part(&self, said: &str) -> Option<String> {
        let (n, how) = match said.find(':').filter(|i| *i > 0) { Some(i) => (&said[..i], Some(&said[i + 1..])), None => (said, None) };
        let v = self.var(n)?;
        let Some(how) = how else { return Some(v) };
        if let Some(h) = how.strip_prefix('~') {
            let c: Vec<char> = v.chars().collect();
            let mut n = h.splitn(2, ',').map(|n| sum::number(n.trim()).unwrap_or(0) as i64);
            let at = |n: i64| if n < 0 { c.len() as i64 + n } else { n }.clamp(0, c.len() as i64);
            let from = at(n.next().unwrap_or(0));
            let to = match n.next() { Some(n) if n < 0 => at(n), Some(n) => at(from + n), None => c.len() as i64 };
            return Some(c[from as usize..to.max(from) as usize].iter().collect())
        }
        let Some((what, with)) = how.split_once('=') else { return Some(v) };
        // (a * before it takes everything up to there along)
        let (all_before, what) = match what.strip_prefix('*') { Some(w) if !w.is_empty() => (true, w), _ => (false, what) };
        if what.is_empty() { return Some(v) }
        let (low, what) = (v.to_ascii_lowercase(), what.to_ascii_lowercase());
        if all_before { return Some(low.find(&what).map_or(v.clone(), |i| format!("{with}{}", &v[i + what.len()..]))) }
        let (mut o, mut i) = (String::new(), 0);
        while let Some(j) = low[i..].find(&what) { o.push_str(&v[i..i + j]); o.push_str(with); i += j + what.len(); }
        Some(o + &v[i..])
    }
    /// Every %…% filled in. In a file one that isn't there is nothing; in a typed line it stays as it is.
    fn filled(&self, t: &str, in_file: bool) -> String {
        let c: Vec<char> = t.chars().collect();
        let (mut o, mut i) = (String::new(), 0);
        while i < c.len() {
            if c[i] != '%' { o.push(c[i]); i += 1; continue }
            i += 1;
            if in_file {
                match c.get(i) {
                    Some('%') => { o.push('%'); i += 1; continue }
                    Some('*') => { o.push_str(&self.frames.last().map_or(String::new(), |f| f.rest.clone())); i += 1; continue }
                    Some(d) if d.is_ascii_digit() => { o.push_str(&self.arg(*d as usize - 48)); i += 1; continue }
                    Some('~') => if let Some((how, n)) = (i + 1..c.len()).find(|j| c[*j].is_ascii_digit() || !(c[*j].is_ascii_alphabetic() || "$:_".contains(c[*j]))).filter(|j| c[*j].is_ascii_digit()).map(|j| (c[i + 1..j].iter().collect::<String>(), j)) {
                        let a = c[n] as usize - 48;
                        // (the file's own name can have been said without its .bat or from another folder)
                        let v = if a == 0 && !how.is_empty() { self.frames.last().map_or(String::new(), |f| f.file.clone()) } else { self.arg(a) };
                        o.push_str(&self.told(&v, &how));
                        i = n + 1;
                        continue
                    },
                    _ => {}
                }
            }
            match c[i..].iter().position(|x| *x == '%') {
                Some(n) => match self.part(&c[i..i + n].iter().collect::<String>()) { Some(v) => { o.push_str(&v); i += n + 1; } None if in_file => i += n + 1, None => o.push('%') },
                None => if !in_file { o.push('%') },
            }
        }
        o
    }
    fn arg(&self, n: usize) -> String { self.frames.last().and_then(|f| f.args.get(n).cloned()).unwrap_or_default() }
    /// What %~dpnx1 and the like make of a name.
    fn told(&self, v: &str, how: &str) -> String {
        let v = bare(v);
        let (mut how, mut v) = (how.to_lowercase(), v);
        if let Some((n, rest)) = how.strip_prefix('$').and_then(|h| h.split_once(':')).map(|(n, r)| (n.to_string(), r.to_string())) {
            v = k32::env_get(&n).unwrap_or_default().split(';').map(|d| format!("{}\\{v}", bare(d).trim_end_matches('\\'))).find(|p| path::real(p).exists()).unwrap_or_default();
            how = if rest.is_empty() { "f".into() } else { rest };
        }
        if how.is_empty() || v.is_empty() { return v }
        let mut whole = path::whole(&v);
        if v.ends_with(['\\', '/']) && !whole.ends_with('\\') { whole.push('\\'); }
        let has = |c: char| how.contains(c);
        let mut all = Vec::new();
        if how.contains(['a', 't', 'z']) { if let Some(f) = files::About::of(&path::real(&v)) { if has('a') { all.push(f.letters()); } if has('t') { all.push(f.when()); } if has('z') { all.push(f.size.to_string()); } } }
        let cut = whole.rfind('\\').map_or(0, |i| i + 1);
        let (stem, ext) = match whole[cut..].rfind('.') { Some(i) => whole[cut..].split_at(i), None => (&whole[cut..], "") };
        let mut p = String::new();
        if has('f') || (has('s') && !how.contains(['d', 'p', 'n', 'x'])) { p = whole.clone(); } else { for (c, t) in [('d', &whole[..2]), ('p', &whole[2..cut]), ('n', stem), ('x', ext)] { if has(c) { p.push_str(t); } } }
        if !p.is_empty() { all.push(p); }
        all.join(" ")
    }
    /// A command's own text when its turn comes: %a of `for`, and !names! when they're asked for.
    fn last_filled(&self, t: &str) -> String {
        let mut o = String::new();
        if self.fors.is_empty() || !t.contains('%') { o.push_str(t); } else {
            let c: Vec<char> = t.chars().collect();
            let of = |x: char| self.fors.iter().rev().find(|f| f.0 == x).map(|f| &f.1);
            let mut i = 0;
            while i < c.len() {
                if c[i] == '%' {
                    if let Some(v) = c.get(i + 1).and_then(|x| of(*x)) { o.push_str(v); i += 2; continue }
                    if c.get(i + 1) == Some(&'~') {
                        // (the letters for how and the name can be the same ones: as many as leave a name)
                        let end = (i + 2..c.len()).find(|j| !(c[*j].is_ascii_alphabetic() || "$:_".contains(c[*j]))).map_or(c.len(), |j| j + 1);
                        let known = |h: &[char]| h.first() == Some(&'$') || h.iter().all(|x| "fdpnxsatz".contains(x.to_ascii_lowercase()));
                        if let Some(j) = (i + 2..end).rev().find(|j| of(c[*j]).is_some() && known(&c[i + 2..*j])) { o.push_str(&self.told(of(c[j]).unwrap(), &c[i + 2..j].iter().collect::<String>())); i = j + 1; continue }
                    }
                }
                o.push(c[i]);
                i += 1;
            }
        }
        if !self.late || !o.contains('!') { return o }
        let c: Vec<char> = o.chars().collect();
        let (mut o, mut i) = (String::new(), 0);
        while i < c.len() {
            match c[i] {
                '^' => { i += 1; if let Some(x) = c.get(i) { o.push(*x); } i += 1; }
                '!' => match c[i + 1..].iter().position(|x| *x == '!') { Some(n) => { o.push_str(&self.part(&c[i + 1..i + 1 + n].iter().collect::<String>()).unwrap_or_default()); i += n + 2; } None => i += 1 },
                x => { o.push(x); i += 1; }
            }
        }
        o
    }
    fn prompt(&self) -> String {
        let p = k32::env_get("PROMPT").unwrap_or_else(|| "$P$G".into());
        let (mut o, mut c) = (String::new(), p.chars());
        while let Some(x) = c.next() {
            if x != '$' { o.push(x); continue }
            match c.next().map(|c| c.to_ascii_uppercase()) { Some('P') => o.push_str(&path::here()), Some('G') => o.push('>'), Some('L') => o.push('<'), Some('N') => o.push_str(&path::here()[..1]), Some('D') => o.push_str(&day()), Some('T') => o.push_str(&clock()), Some('V') => o.push_str("10.0.22631"), Some('_') => o.push_str("\r\n"), Some('S') => o.push(' '), Some('B') => o.push('|'), Some('Q') => o.push('='), Some('A') => o.push('&'), Some('C') => o.push('('), Some('F') => o.push(')'), Some('E') => o.push('\u{1b}'), Some('H') => o.push('\u{8}'), Some('$') => o.push('$'), _ => {} }
        }
        o
    }

    // ---- .bat files
    /// Runs one to its end, and gives what it ended with.
    fn batch(&mut self, f: Frame) -> R {
        if self.frames.len() > 1500 { return Err(Out::End(wrong("This file calls itself without an end."))) }
        let (fors, depth) = (std::mem::take(&mut self.fors), self.frames.len());
        self.frames.push(f);
        let r = loop {
            let Some(t) = self.next_line() else { break Ok(()) };
            // (told apart first: the lines it still needs come from the same file)
            let c = match read::command(&t, &mut || self.next_line()) { Ok(c) => c, Err(e) => { wrong(&e); self.level = 255; break Err(Out::End(255)) } };
            if self.echo && !matches!(c, Cmd::Quiet(_) | Cmd::Nothing) { out(&format!("\r\n{}{}\r\n", self.prompt(), read::shown(&c))); }
            match self.run(&c) {
                Ok(_) => {}
                Err(Out::Leave(c)) => { if let Some(c) = c { self.level = c; } break Ok(()) }
                Err(Out::End(c)) => break Err(Out::End(c)),
                Err(Out::Goto(l)) => if !self.go_to(&l) { self.level = wrong(&format!("The system cannot find the batch label specified - {l}")); break Ok(()) },
            }
            self.fors.clear();
        };
        let kept = self.frames[depth].kept;
        while self.kept.len() > kept { self.give_back(); }
        self.frames.truncate(depth);
        self.fors = fors;
        r.map(|_| self.level)
    }
    fn next_line(&mut self) -> Option<String> { let f = self.frames.last_mut()?; let l = f.text.get(f.at)?.clone(); f.at += 1; Some(if l.trim_start().starts_with(':') { l } else { self.filled(&l, true) }) }
    fn go_to(&mut self, l: &str) -> bool {
        let Some(f) = self.frames.last_mut() else { return false };
        let is = |t: &String| t.trim_start_matches(gap).strip_prefix(':').is_some_and(|t| t.trim_start().split(|c: char| gap(c) || ":+&<>|^".contains(c)).next().is_some_and(|n| n.eq_ignore_ascii_case(l)));
        // (from here on first, then from the beginning: the same name can be there twice)
        match f.text.iter().skip(f.at).position(is).map(|i| i + f.at).or_else(|| f.text.iter().position(is)) { Some(i) => { f.at = i + 1; true } None => false }
    }
    fn open(&self, p: &Path, said: &str, rest: &str) -> Result<Frame, u32> {
        let b = std::fs::read(p).map_err(|e| wrong(&files::why(&e)))?;
        Ok(Frame { text: Rc::new(lines_of(&text_of(&b))), at: 0, args: std::iter::once(said.to_string()).chain(words(rest)).collect(), rest: rest.trim_start_matches(gap).trim_end().into(), file: path::show(p), kept: self.kept.len() })
    }
    fn give_back(&mut self) { if let Some(k) = self.kept.pop() { k32::env_all_is(k.vars); self.late = k.late; if let Some(f) = k.folder { let _ = std::env::set_current_dir(f); } } }

    // ---- running what was read
    fn run(&mut self, c: &Cmd) -> R {
        match c {
            Cmd::Nothing => Ok(0),
            Cmd::Simple(t) => { let t = self.last_filled(t); self.one(&t, false) }
            Cmd::Quiet(c) => self.run(c),
            Cmd::Block(v) => { let mut r = 0; for c in v { r = self.run(c)?; } Ok(r) }
            Cmd::Then(a, b) => { self.run(a)?; self.run(b) }
            Cmd::And(a, b) => match self.run(a)? { 0 => self.run(b), r => Ok(r) },
            Cmd::Or(a, b) => match self.run(a)? { 0 => Ok(0), _ => self.run(b) },
            Cmd::Pipe(a, b) => self.pipe(a, b),
            Cmd::Turned(c, t) => self.turned(c, t),
            Cmd::If { not, any_case, is, yes, no } => match (self.holds(is, *any_case) != *not, no) { (true, _) => self.run(yes), (false, Some(n)) => self.run(n), _ => Ok(0) },
            Cmd::For { kind, name, of, each } => self.each(kind, *name, of, each),
        }
    }
    fn holds(&self, is: &Is, any_case: bool) -> bool {
        match is {
            Is::Level(n) => self.level as i32 >= sum::number(self.last_filled(n).trim()).unwrap_or(0),
            Is::Version(n) => 2 >= sum::number(self.last_filled(n).trim()).unwrap_or(0),
            Is::Defined(n) => self.var(&bare(&self.last_filled(n))).is_some(),
            Is::Exist(n) => files::there(&bare(&self.last_filled(n))),
            Is::Same(a, how, b) => {
                let (mut a, mut b) = (self.last_filled(a), self.last_filled(b));
                if any_case { a = a.to_lowercase(); b = b.to_lowercase(); }
                let o = match (sum::number(&a), sum::number(&b)) { (Some(a), Some(b)) if how != "==" => a.cmp(&b), _ => a.cmp(&b) };
                match how.as_str() { "==" | "equ" => o.is_eq(), "neq" => o.is_ne(), "lss" => o.is_lt(), "leq" => o.is_le(), "gtr" => o.is_gt(), _ => o.is_ge() }
            }
        }
    }
    /// With its files instead of the screen, and everything as it was afterwards.
    fn turned(&mut self, c: &Cmd, turns: &[Turn]) -> R {
        let mut was = Vec::new();
        let mut bad = None;
        for t in turns {
            let new = match &t.to {
                To::Same(n) => unsafe { libc::fcntl(*n, libc::F_DUPFD_CLOEXEC, 50) },
                To::File(f) => {
                    let f = bare(&self.last_filled(f));
                    let p = path::real(&f);
                    let n = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).unwrap_or_default();
                    let n = unsafe { libc::open(n.as_ptr(), libc::O_CLOEXEC | if t.read { libc::O_RDONLY } else if t.add { libc::O_WRONLY | libc::O_CREAT | libc::O_APPEND } else { libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC }, 0o666) };
                    if n >= 0 && n < 50 { let m = unsafe { libc::fcntl(n, libc::F_DUPFD_CLOEXEC, 50) }; unsafe { libc::close(n); } m } else { n }
                }
            };
            if new < 0 { let e = std::io::Error::last_os_error(); bad = Some(if t.read || e.raw_os_error() != Some(libc::ENOENT) { files::why(&e) } else { "The system cannot find the path specified.".into() }); break }
            unsafe { was.push((t.fd, libc::fcntl(t.fd, libc::F_DUPFD_CLOEXEC, 50))); libc::dup2(new, t.fd); libc::close(new); }
        }
        let r = if bad.is_none() { self.run(c) } else { Ok(1) };
        for (fd, old) in was.into_iter().rev() { unsafe { if old >= 0 { libc::dup2(old, fd); libc::close(old); } else { libc::close(fd); } } }
        if let Some(b) = bad { self.level = wrong(&b); }
        r
    }
    /// Another one of us, from here on: what it changes is its own. (`f` runs in it, and it ends)
    fn beside(&mut self, mut f: impl FnMut(&mut Shell) -> R) -> i32 {
        let p = unsafe { libc::fork() };
        if p == 0 { run::without_code(); self.asks = false; let c = match f(self) { Ok(c) | Err(Out::End(c) | Out::Leave(Some(c))) => c, Err(_) => self.level }; unsafe { libc::_exit(run::for_linux(c)) } }
        p
    }
    fn ended(p: i32) -> u32 { let mut s = 0; if p <= 0 { return 1 } while unsafe { libc::waitpid(p, &mut s, 0) } < 0 { if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { return 1 } } if libc::WIFEXITED(s) { libc::WEXITSTATUS(s) as u32 } else { 1 } }
    fn pipe(&mut self, a: &Cmd, b: &Cmd) -> R {
        let mut p = [0i32; 2];
        if unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) } != 0 { return Ok(wrong("The process tried to write to a nonexistent pipe.")) }
        let one = self.beside(|s| { unsafe { libc::dup2(p[1], 1); libc::close(p[0]); libc::close(p[1]); } s.run(a) });
        let two = self.beside(|s| { unsafe { libc::dup2(p[0], 0); libc::close(p[0]); libc::close(p[1]); } s.run(b) });
        unsafe { libc::close(p[0]); libc::close(p[1]); }
        self.level = Self::ended(two);
        Self::ended(one);
        Ok(self.level)
    }

    // ---- for
    fn each(&mut self, kind: &Kind, name: char, of: &str, each: &Cmd) -> R {
        let of = self.last_filled(of);
        let all: Vec<Vec<String>> = match kind {
            Kind::Count => {
                let n: Vec<i64> = words(&of).iter().map(|w| sum::number(w).unwrap_or(0) as i64).collect();
                let (mut at, by, to) = (*n.first().unwrap_or(&0), *n.get(1).unwrap_or(&0), *n.get(2).unwrap_or(&0));
                let mut r = 0;
                // (one that never comes there goes on for ever, as on Windows)
                while if by < 0 { at >= to } else { at <= to } { r = self.turn(name, vec![at.to_string()], each)?; at += by; }
                return Ok(r)
            }
            Kind::Words | Kind::Folders => words(&of).iter().flat_map(|w| files::named(w, *kind == Kind::Folders, "")).map(|n| vec![n]).collect(),
            Kind::Tree(t) => {
                let t = bare(&self.last_filled(t));
                let top = path::whole(if t.is_empty() { "." } else { &t });
                files::tree(&path::real(&top)).iter().flat_map(|d| { let d = path::show(d); words(&of).iter().flat_map(|w| files::named(w, false, &d)).collect::<Vec<_>>() }).map(|n| vec![n]).collect()
            }
            Kind::Lines(how) => { let how = Lines::of(&bare(&self.last_filled(how))); let Some(l) = self.lines(&of, how.back) else { self.level = 1; return Ok(1) }; l.iter().skip(how.skip).filter_map(|l| how.cut(l)).collect() }
        };
        let mut r = 0;
        for v in all { r = self.turn(name, v, each)?; }
        Ok(r)
    }
    fn turn(&mut self, name: char, v: Vec<String>, each: &Cmd) -> R {
        let had = self.fors.len();
        for (i, v) in v.into_iter().enumerate() { if let Some(c) = char::from_u32(name as u32 + i as u32) { self.fors.push((c, v)); } }
        if self.echo && !matches!(each, Cmd::Quiet(_)) { out(&format!("\r\n{}{}\r\n", self.prompt(), self.last_filled(&read::shown(each)))); }
        let r = self.run(each);
        self.fors.truncate(had);
        r
    }
    /// What `for /f` goes through: what a command says, a text, or files.
    fn lines(&mut self, of: &str, back: bool) -> Option<Vec<String>> {
        let t = of.trim();
        let within = |q: char| (t.len() > 1 && t.starts_with(q) && t.ends_with(q)).then(|| t[1..t.len() - 1].to_string());
        if let Some(c) = within(if back { '`' } else { '\'' }) {
            let mut p = [0i32; 2];
            if unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC) } != 0 { return None }
            let who = self.beside(|s| { unsafe { libc::dup2(p[1], 1); libc::close(p[0]); libc::close(p[1]); } s.echo = false; let c = s.without_quotes(c.trim(), false); let c = read::command(&c, &mut || None).map_err(|e| Out::End(wrong(&e)))?; s.run(&c) });
            unsafe { libc::close(p[1]); }
            let mut b = Vec::new();
            let mut f = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(p[0]) };
            let _ = std::io::Read::read_to_end(&mut f, &mut b);
            Self::ended(who);
            return Some(lines_of(&text_of(&b)))
        }
        if let Some(s) = within(if back { '\'' } else { '"' }) { return Some(vec![s]) }
        let mut all = Vec::new();
        for f in words(t) { let f = bare(&f); match std::fs::read(path::real(&f)) { Ok(b) => all.extend(lines_of(&text_of(&b))), Err(_) => { wrong(&format!("The system cannot find the file {f}.")); return None } } }
        Some(all)
    }

    // ---- one command
    /// The name of one of our own at the beginning, and what's after it: "echo.", "cd..", "dir/b" and "md\x" are such, too.
    fn own<'a>(&self, t: &'a str) -> Option<(&'static str, &'a str)> {
        let n = t.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(t.len());
        let name = OURS.iter().find(|o| o.eq_ignore_ascii_case(&t[..n]))?;
        let rest = &t[n..];
        let mut c = rest.chars();
        let yes = match c.next() { None => true, Some('.') => *name == "echo" && self.program(&first(t).0).is_none() || matches!(c.next(), None | Some('.' | '\\' | ' ' | '/')), Some(':' | '(' | '[' | ']' | '+') => *name == "echo", Some(c) => gap(c) || "/\\\"<>".contains(c) };
        yes.then_some((*name, rest))
    }
    /// Where a program is, by the name that was said: here first, then along PATH, with each ending of PATHEXT.
    fn program(&self, n: &str) -> Option<PathBuf> {
        if n.is_empty() || n.contains(['*', '?']) { return None }
        let ends: Vec<String> = k32::env_get("PATHEXT").unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".into()).split(';').filter(|e| !e.is_empty()).map(String::from).collect();
        let whole = n.rfind('.').is_some_and(|i| !n[i..].contains(['\\', '/']));
        let path = k32::env_get("PATH").unwrap_or_default();
        let places: Vec<String> = if n.contains(['\\', '/', ':']) { vec![n.into()] } else { std::iter::once(n.to_string()).chain(path.split(';').filter(|d| !d.trim().is_empty()).map(|d| format!("{}\\{n}", bare(d).trim_end_matches('\\')))).collect() };
        places.iter().find_map(|p| whole.then(|| path::real(p)).filter(|f| f.is_file()).or_else(|| ends.iter().map(|e| path::real(&format!("{p}{e}"))).find(|f| f.is_file())))
    }
    fn one(&mut self, t: &str, called: bool) -> R {
        let t = t.trim_start_matches(gap);
        if t.trim().is_empty() { return Ok(0) }
        if let Some((name, rest)) = self.own(t) {
            let r = self.built_in(name, rest)?;
            // (these say that all went well; the others leave what was there)
            if r != 0 { self.level = r; } else if matches!(name, "cd" | "chdir" | "copy" | "move" | "del" | "erase" | "ren" | "rename" | "md" | "mkdir" | "type" | "dir" | "ver" | "pushd" | "date" | "time" | "setlocal" | "mklink" | "chcp" | "color") { self.level = 0; }
            return Ok(r)
        }
        // (a program's name ends where a gap is, outside quotes)
        let mut quoted = false;
        let n = t.find(|c: char| { if c == '"' { quoted = !quoted; } !quoted && gap(c) }).unwrap_or(t.len());
        let (said, rest) = (&t[..n], &t[n..]);
        let name = bare(said);
        if name.len() == 2 && name.ends_with(':') && rest.trim().is_empty() {
            let d = name.chars().next().unwrap().to_ascii_uppercase();
            let to = self.drives.get(&d).cloned().unwrap_or_else(|| format!("{d}:\\"));
            self.drives.insert(path::here().chars().next().unwrap_or('C'), path::here());
            return Ok(if std::env::set_current_dir(path::real(&to)).is_ok() { 0 } else { self.level = wrong("The system cannot find the drive specified."); 1 })
        }
        let Some(p) = self.program(&name) else {
            let low = name.to_lowercase();
            if WINDOWS_OWN.contains(&low.trim_end_matches(".exe")) { wrong(&format!("'{name}' comes with Windows, and Brackhorn doesn't have its own yet.")); } else { wrong(&format!("'{said}' is not recognized as an internal or external command,\r\noperable program or batch file.")); }
            self.level = if self.frames.is_empty() { 1 } else { 9009 };
            return Ok(self.level)
        };
        if is_batch(&p) {
            let f = match self.open(&p, said, rest) { Ok(f) => f, Err(e) => { self.level = e; return Ok(e) } };
            let r = self.batch(f)?;
            // (without `call` the one that started it doesn't go on)
            return if called || self.frames.is_empty() { Ok(r) } else { Err(Out::Leave(None)) }
        }
        let wait = !(self.asks && self.frames.is_empty() && has_windows(&p));
        self.level = self.start(&p, t, None, wait, false);
        Ok(self.level)
    }
    fn start(&self, p: &Path, line: &str, folder: Option<&str>, wait: bool, alone: bool) -> u32 {
        let (mut c, code) = match k32::command(p, line, &k32::env_all()) { Ok(c) => c, Err(e) => return wrong(&files::why(&e)) };
        if let Some(f) = folder { c.current_dir(path::real(f)); }
        if alone { c.stdin(std::process::Stdio::null()); }
        match c.spawn() {
            Ok(mut c) => if !wait { 0 } else { match c.wait() { Ok(s) => run::code_of(code.as_ref(), s.code()), Err(_) => 1 } },
            Err(e) => wrong(&files::why(&e)),
        }
    }

    fn built_in(&mut self, name: &str, rest: &str) -> R {
        let t = rest.trim_start_matches(gap);
        Ok(match name {
            "rem" | "break" | "color" => 0,
            "echo" => {
                // (what comes right after the word goes: a blank, or the . of "echo.")
                let mut c = rest.chars();
                let blank = c.next().is_none_or(gap);
                let v = c.as_str();
                match v.trim().to_lowercase().as_str() { "" if blank => line(if self.echo { "ECHO is on." } else { "ECHO is off." }), "on" if blank => self.echo = true, "off" if blank => self.echo = false, _ => line(v) }
                0
            }
            "set" => self.set(t),
            "goto" => { let l = t.split(|c: char| gap(c)).next().unwrap_or("").to_string(); if l.eq_ignore_ascii_case(":eof") { return Err(Out::Leave(None)) } return if self.frames.is_empty() { Ok(0) } else { Err(Out::Goto(l.trim_start_matches(':').split(':').next().unwrap_or("").into())) } }
            "call" => return self.call(t),
            "exit" => {
                let b = t.get(..2).is_some_and(|b| b.eq_ignore_ascii_case("/b"));
                let n = sum::number(if b { &t[2..] } else { t }.trim()).map(|n| n as u32);
                return Err(if b && !self.frames.is_empty() { Out::Leave(n) } else { Out::End(n.unwrap_or(self.level)) })
            }
            "shift" => { let n = t.strip_prefix('/').and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0); if let Some(f) = self.frames.last_mut() { if n < f.args.len() { f.args.remove(n); } } 0 }
            "setlocal" => {
                if self.frames.is_empty() { return Ok(0) }
                self.kept.push(Kept { vars: k32::env_all(), late: self.late, folder: std::env::current_dir().ok() });
                for w in words(t) { match w.to_lowercase().as_str() { "enabledelayedexpansion" => self.late = true, "disabledelayedexpansion" => self.late = false, "enableextensions" | "disableextensions" => {} _ => return Ok(1) } }
                0
            }
            "endlocal" => { if self.frames.last().is_some_and(|f| self.kept.len() > f.kept) { self.give_back(); } 0 }
            "cd" | "chdir" => self.cd(t),
            "pushd" => { if t.is_empty() { for p in self.pushed.iter().rev() { line(p); } return Ok(0) } let was = path::here(); let r = self.cd(&format!("/d {t}")); if r == 0 { self.pushed.push(was); } r }
            "popd" => match self.pushed.pop() { Some(p) => self.cd(&format!("/d {p}")), None => 1 },
            "cls" => { out(if screen(1) { "\x1b[2J\x1b[3J\x1b[H" } else { "\u{c}" }); 0 }
            "ver" => { line("\r\nMicrosoft Windows [Version 10.0.22631]"); 0 }
            "title" => { if screen(1) { out(&format!("\x1b]0;{t}\x07")); } 0 }
            "pause" => { out("Press any key to continue . . . "); key(); line(""); 0 }
            "path" => { if t.is_empty() { line(&format!("PATH={}", k32::env_get("PATH").unwrap_or_default())); } else { k32::env_set("Path", Some(t).filter(|t| *t != ";").map(String::from)); } 0 }
            "prompt" => { k32::env_set("PROMPT", Some(t).filter(|t| !t.is_empty()).map(String::from)); 0 }
            "date" | "time" => {
                let v = if name == "date" { day() } else if t.eq_ignore_ascii_case("/t") { short_clock(&now().0) } else { clock() };
                if t.eq_ignore_ascii_case("/t") { line(&v); return Ok(0) }
                line(&format!("The current {name} is: {v}"));
                // (the clock is the whole PC's: it's set in Brackhorn's own Settings)
                if t.is_empty() { 0 } else { wrong("A required privilege is not held by the client.") }
            }
            "chcp" => match t.trim() { "" => { line("Active code page: 65001"); 0 } "65001" => { line("Active code page: 65001"); 0 } _ => wrong("Invalid code page") },
            "start" => self.begin_other(t),
            _ => files::run(name, t, self.asks && self.frames.is_empty()),
        })
    }

    fn set(&mut self, t: &str) -> u32 {
        let low = t.get(..2).unwrap_or("").to_lowercase();
        if low == "/a" {
            let mut new = Vec::new();
            // (a later part can use what an earlier one made)
            let had = std::cell::RefCell::new(HashMap::<String, String>::new());
            let r = sum::done(&t[2..], &|n| had.borrow().get(&n.to_uppercase()).cloned().or_else(|| self.var(n)), &mut |n, v| { had.borrow_mut().insert(n.to_uppercase(), v.to_string()); new.push((n.to_string(), v)); });
            return match r { Ok(v) => { for (n, v) in new { k32::env_set(&n, Some(v.to_string())); } if self.frames.is_empty() { out(&v.to_string()); } 0 } Err((c, e)) => { wrong(e); c } }
        }
        let ask = low == "/p";
        let t = if ask { t[2..].trim_start() } else { t };
        // (within quotes it's up to the last one: what's behind it doesn't count)
        let t = match t.strip_prefix('"') { Some(q) => q.rfind('"').map_or(q, |i| &q[..i]), None => t };
        match t.char_indices().skip(!ask as usize).find(|x| x.1 == '=').map(|(i, _)| (&t[..i], &t[i + 1..])) {
            Some((n, v)) if ask => { out(v.trim_matches('"')); match asked().filter(|a| !a.is_empty()) { Some(a) => { if !n.is_empty() { k32::env_set(n, Some(a)); } 0 } None => 1 } }
            Some((n, "")) => { k32::env_set(n, None); 0 }
            Some((n, v)) => { k32::env_set(n, Some(v.into())); 0 }
            None if t.starts_with('=') || ask => wrong("The syntax of the command is incorrect."),
            None => {
                let want = t.trim_end().to_lowercase();
                let mut all: Vec<_> = k32::env_all().into_iter().filter(|(n, _)| n.to_lowercase().starts_with(&want)).collect();
                all.sort_by_key(|x| x.0.to_lowercase());
                if all.is_empty() { return wrong(&format!("Environment variable {} not defined", t.trim_end())) }
                for (n, v) in all { line(&format!("{n}={v}")); }
                0
            }
        }
    }
    fn cd(&mut self, t: &str) -> u32 {
        let (over, t) = match t.get(..2) { Some(d) if d.eq_ignore_ascii_case("/d") => (true, t[2..].trim_start()), _ => (false, t) };
        let to = bare(t.trim_end());
        if to.is_empty() { line(&path::here()); return 0 }
        let here = path::here();
        let whole = path::whole(&to);
        if to.len() == 2 && to.ends_with(':') && !over { line(&if here[..1].eq_ignore_ascii_case(&whole[..1]) { here } else { self.drives.get(&whole.chars().next().unwrap()).cloned().unwrap_or(whole) }); return 0 }
        let p = path::real(&whole);
        if !p.is_dir() { return wrong("The system cannot find the path specified.") }
        if !here[..1].eq_ignore_ascii_case(&whole[..1]) { if !over { self.drives.insert(whole.chars().next().unwrap(), whole); return 0 } self.drives.insert(here.chars().next().unwrap(), here); }
        match std::env::set_current_dir(p) { Ok(()) => 0, Err(e) => wrong(&files::why(&e)) }
    }
    fn call(&mut self, t: &str) -> R {
        // (filled in once more: that's what "call set x=%%y%%" is for)
        let t = self.filled(t, !self.frames.is_empty());
        let t = t.trim_start_matches(gap);
        if !t.starts_with(':') { return self.one(t, true) }
        let n = t.find(gap).unwrap_or(t.len());
        let (label, rest) = (&t[..n], &t[n..]);
        let Some(f) = self.frames.last() else { self.level = wrong("Invalid attempt to call batch label outside of batch script."); return Ok(1) };
        if label.eq_ignore_ascii_case(":eof") { return Ok(0) }
        let new = Frame { text: f.text.clone(), at: f.at, args: std::iter::once(label.to_string()).chain(words(rest)).collect(), rest: rest.trim_start_matches(gap).trim_end().into(), file: f.file.clone(), kept: self.kept.len() };
        self.frames.push(new);
        let there = self.go_to(&label[1..]);
        let Some(new) = self.frames.pop().filter(|_| there) else { self.level = wrong(&format!("The system cannot find the batch label specified - {}", &label[1..])); return Ok(1) };
        self.batch(new)
    }
    /// `start`: another program that goes on by itself.
    fn begin_other(&mut self, t: &str) -> u32 {
        let (mut rest, mut named, mut folder, mut wait, mut here) = (t, false, None, false, false);
        loop {
            rest = rest.trim_start_matches(gap);
            if rest.starts_with('"') && !named { named = true; rest = first(rest).1; continue }
            if !rest.starts_with('/') { break }
            let end = rest[1..].find(|c: char| gap(c) || c == '/' || c == '"').map_or(rest.len(), |i| i + 1);
            let how = rest[1..end].to_lowercase();
            rest = &rest[end..];
            match how.as_str() {
                "wait" | "w" => wait = true,
                "b" => here = true,
                "d" | "node" | "affinity" => { let (v, r) = first(rest); rest = r; if how == "d" { folder = Some(v); } }
                // (how its window begins and how much of the processor it gets: the desktop's to say)
                "min" | "max" | "i" | "low" | "normal" | "high" | "realtime" | "abovenormal" | "belownormal" | "shared" | "separate" => {}
                _ if how.starts_with('d') => folder = Some(how[1..].into()),
                _ => return wrong(&format!("Invalid switch - \"/{how}\".")),
            }
        }
        let rest = rest.trim_end();
        if rest.is_empty() { return wrong("Another command prompt in a window of its own can't be opened from here yet.") }
        if folder.as_ref().is_some_and(|f| !path::real(f).is_dir()) { return wrong("The system cannot find the path specified.") }
        let (name, _) = first(rest);
        let (p, l) = if self.own(rest).is_some() { (path::real(PLACE), format!("{PLACE} /s /c \"{rest}\"")) } else {
            match self.program(&name) {
                Some(p) if p.extension().is_some_and(|e| ["exe", "com", "bat", "cmd"].iter().any(|x| e.eq_ignore_ascii_case(x))) => (p, rest.to_string()),
                // (a page, a folder or a document: the desktop knows what opens it)
                _ => return match unsafe { crate::shell::open(&name, "", "", None) } { n if n > 32 => 0, 2 => { wrong(&format!("The system cannot find the file {name}.")); 9059 } _ => wrong(&format!("Nothing here opens {name}.")) },
            }
        };
        self.start(&p, &l, folder.as_deref(), wait, !here && !wait)
    }
}

/// Whether it's a program with windows: the command prompt doesn't wait for those while somebody types.
fn has_windows(p: &Path) -> bool { use std::os::unix::fs::FileExt; let Ok(f) = std::fs::File::open(p) else { return false }; let (mut a, mut b) = ([0u8; 4], [0u8; 2]); f.read_exact_at(&mut a, 0x3c).is_ok() && f.read_exact_at(&mut b, u32::from_le_bytes(a) as u64 + 0x5c).is_ok() && b == [2, 0] }
/// Any key: also one that isn't Enter. None: there's nobody to press one.
fn key() -> Option<u8> { unsafe { let mut was: libc::termios = std::mem::zeroed(); let there = libc::tcgetattr(0, &mut was) == 0; if there { let mut t = was; t.c_lflag &= !(libc::ICANON | libc::ECHO); libc::tcsetattr(0, libc::TCSANOW, &t); } let mut b = 0u8; let n = libc::read(0, &raw mut b as _, 1); if there { libc::tcsetattr(0, libc::TCSANOW, &was); } (n == 1).then_some(b) } }

/// How `for /f` takes a line apart.
struct Lines { end: Option<char>, skip: usize, cuts: Vec<char>, want: Vec<usize>, and_rest: bool, back: bool }
impl Lines {
    fn of(t: &str) -> Lines {
        let mut l = Lines { end: Some(';'), skip: 0, cuts: vec![' ', '\t'], want: vec![1], and_rest: false, back: false };
        let mut t = t.trim_start();
        while !t.is_empty() {
            let low = t.to_lowercase();
            if low.starts_with("usebackq") { l.back = true; t = &t[8..]; }
            else if low.starts_with("eol=") { l.end = t[4..].chars().next(); t = &t[4 + l.end.map_or(0, char::len_utf8)..]; }
            else if low.starts_with("delims=") {
                // (a blank counts as one only at the very end)
                let r = &t[7..];
                let n = match r.find(' ') { Some(i) if r[i..].trim().is_empty() => r.len(), Some(i) => i, None => r.len() };
                l.cuts = r[..n].chars().collect();
                t = &r[n..];
            } else {
                let n = t.find(' ').unwrap_or(t.len());
                if let Some(v) = low[..n].strip_prefix("skip=") { l.skip = sum::number(v).unwrap_or(0).max(0) as usize; }
                if let Some(v) = low[..n].strip_prefix("tokens=") {
                    l.want.clear();
                    for p in v.split(',') {
                        let p = match p.strip_suffix('*') { Some(p) => { l.and_rest = true; p } None => p };
                        let (a, b) = p.split_once('-').unwrap_or((p, p));
                        if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) { l.want.extend(a.max(1)..=b.min(40)); }
                    }
                    l.want.sort();
                    l.want.dedup();
                }
                t = &t[n..];
            }
            t = t.trim_start();
        }
        l
    }
    fn cut(&self, line: &str) -> Option<Vec<String>> {
        if line.is_empty() || self.end.is_some_and(|e| line.starts_with(e)) { return None }
        let mut parts: Vec<(usize, usize)> = Vec::new();
        let mut from = None;
        for (i, c) in line.char_indices() { match (self.cuts.contains(&c), from) { (true, Some(f)) => { parts.push((f, i)); from = None; } (false, None) => from = Some(i), _ => {} } }
        if let Some(f) = from { parts.push((f, line.len())); }
        let least = self.want.first().copied().unwrap_or(1);
        if parts.len() < least { return None }
        let mut v: Vec<String> = self.want.iter().map(|n| parts.get(n - 1).map_or(String::new(), |p| line[p.0..p.1].into())).collect();
        if self.and_rest { v.push(parts.get(self.want.last().copied().unwrap_or(0)).map_or(String::new(), |p| line[p.0..].into())); }
        Some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_cut_as_asked() {
        let of = |how: &str, l: &str| Lines::of(how).cut(l).map(|v| v.join("|"));
        assert_eq!(of("", "  one two"), Some("one".into()));
        assert_eq!(of("tokens=1,2* delims=,", "a,,b,c,d"), Some("a|b|c,d".into()));
        assert_eq!(of("tokens=*", "  a b  "), Some("a b  ".into()));
        assert_eq!(of("delims=", " a b"), Some(" a b".into()));
        assert_eq!(of("tokens=2-3 delims=: ", "x: y:z"), Some("y|z".into()));
        assert_eq!(of("tokens=2", "only"), None);
        assert_eq!(of("tokens=1,3", "a b"), Some("a|".into()));
        assert!(of("", "; said").is_none() && of("eol=#", "; said").is_some() && Lines::of("usebackq skip=2").skip == 2);
    }

    #[test]
    fn words_and_first_ones() {
        assert_eq!(words("a,\"b c\" d=e"), ["a", "\"b c\"", "d", "e"]);
        assert_eq!(args("/S/q \"a b\" /Y c"), (vec!["s".into(), "q".into(), "y".into()], vec!["a b".into(), "c".into()]));
        assert_eq!(first("  \"a b\" c"), ("a b".into(), " c"));
    }
}
