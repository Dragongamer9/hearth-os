//! Small programs that come with Windows beside its command prompt, and that .bat files and installers count on: where, xcopy, timeout, reg and tasklist.
//! Each is a file in System32 that stands for it, as cmd.exe is. (findstr and find are in search.rs, taskkill, sort and the others in more.rs)
use std::{collections::HashSet, path::{Path, PathBuf}, time::{Duration, Instant}};

use super::{files, line, pieces, screen, sum, wrong, yes};
use crate::{k32, path, registry, system};

pub const ALL: &[&str] = &["findstr", "find", "where", "xcopy", "timeout", "reg", "tasklist", "msiexec", "taskkill", "sort", "more", "attrib", "choice", "robocopy"];
pub fn run(name: &str, rest: &str) -> u32 { match name { "findstr" => super::search::findstr(rest), "find" => super::search::find(rest), "where" => where_(rest), "xcopy" => xcopy(rest), "timeout" => timeout(rest), "reg" => reg(rest), "tasklist" => tasklist(rest), "msiexec" => crate::msi::exec(rest), "taskkill" => super::more::taskkill(rest), "sort" => super::more::sort(rest), "more" => super::more::more(rest), "attrib" => super::more::attrib(rest), "choice" => super::more::choice(rest), "robocopy" => super::more::robocopy(rest), _ => 1 } }

/// What's said, in larger pieces: a program that says a thousand lines isn't a thousand trips.
#[derive(Default)]
pub struct Out { b: Vec<u8>, pub gone: bool }
impl Out {
    pub fn put(&mut self, t: &[u8]) { self.b.extend(t); if self.b.len() > 65536 { self.now(); } }
    /// (whoever listened may have heard enough: then there's nobody to go on for)
    pub fn now(&mut self) { let all = std::mem::take(&mut self.b); let mut b = &all[..]; while !b.is_empty() && !self.gone { let n = unsafe { libc::write(1, b.as_ptr() as _, b.len()) }; if n > 0 { b = &b[n as usize..]; } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { self.gone = true; } } }
}

// ---- where
fn where_(rest: &str) -> u32 {
    let (mut quiet, mut quotes, mut times, mut under, mut what) = (false, false, false, None, Vec::new());
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() {
        match a.to_lowercase().as_str() { "/q" => quiet = true, "/f" => quotes = true, "/t" => times = true, "/r" => { let Some(d) = w.next() else { wrong("ERROR: Invalid syntax. Value expected for '/R'."); return 2 }; under = Some(d); } x if x.starts_with('/') => { wrong(&format!("ERROR: Invalid argument or option - '{a}'.")); return 2 } _ => what.push(a) }
    }
    if what.is_empty() { wrong("ERROR: The syntax of the command is incorrect."); return 2 }
    let ends: Vec<String> = k32::env_get("PATHEXT").unwrap_or_default().split(';').filter(|e| !e.is_empty()).map(str::to_lowercase).collect();
    let (mut any, mut all_found) = (false, true);
    for p in &what {
        // ("$NAME:what" and "folder;folder:what" say where to look)
        let cut = p.rfind(':').filter(|i| *i > 1 || p.starts_with('$'));
        let (place, name) = match cut { Some(i) => (Some(&p[..i]), &p[i + 1..]), None => (None, p.as_str()) };
        let folders: Vec<PathBuf> = if let Some(u) = &under {
            let d = path::real(u);
            if !d.is_dir() { wrong("ERROR: The system cannot find the file specified."); return 2 }
            files::tree(&d)
        } else {
            let list = match place { Some(v) if v.starts_with('$') => k32::env_get(&v[1..]).unwrap_or_default(), Some(v) => v.into(), None => format!(".;{}", k32::env_get("PATH").unwrap_or_default()) };
            list.split(';').map(|d| d.replace('"', "")).filter(|d| !d.trim().is_empty()).map(|d| path::real(&d)).collect()
        };
        let (mut seen, mut had) = (HashSet::new(), false);
        for d in folders {
            if !seen.insert(d.clone()) { continue }
            for (n, f) in files::all_in(&d) {
                let low = n.to_lowercase();
                if f.is_dir() || !(crate::file::fits(&n, name) || ends.iter().any(|e| low.strip_suffix(e.as_str()).is_some_and(|s| crate::file::fits(s, name)))) { continue }
                had = true;
                if quiet { continue }
                let t = path::show(&f);
                let t = if quotes { format!("\"{t}\"") } else { t };
                line(&if times { let a = files::About::of(&f); format!("{:>10}   {}  {t}", a.as_ref().map_or(0, |a| a.size), a.map_or(String::new(), |a| a.when())) } else { t });
            }
        }
        any |= had;
        all_found &= had;
    }
    if !any && !quiet { wrong("INFO: Could not find files for the given pattern(s)."); }
    !(any && all_found) as u32
}

// ---- xcopy
#[derive(Default)]
struct Copy { deep: bool, empty: bool, over: Option<bool>, folder: bool, quiet: bool, whole: bool, only_say: bool, hidden: bool, read_only: bool, keep: bool, go_on: bool, newer: bool, since: Option<i64>, no_files: bool, there: bool, each: bool, not: Vec<String>, done: u64, stop: bool, failed: bool, seen: HashSet<PathBuf> }
fn xcopy(rest: &str) -> u32 {
    let (mut c, mut what) = (Copy::default(), Vec::new());
    // (switches can stand right behind each other, and a name can have a / in it only between "s)
    for a in pieces(rest) {
        if !a.starts_with('/') { what.push(a); continue }
        let low = a.to_lowercase();
        if let Some(l) = low.strip_prefix("/exclude:") { for f in l.split('+') { match std::fs::read(path::real(f)) { Ok(b) => c.not.extend(super::lines_of(&super::text_of(&b)).into_iter().filter(|l| !l.trim().is_empty()).map(|l| l.to_lowercase())), Err(_) => { wrong(&format!("Can't read file: {f}\r\n\r\n0 File(s) copied")); return 4 } } } continue }
        for h in low.split('/').filter(|h| !h.is_empty()) {
            match h {
                "s" => c.deep = true, "e" => (c.deep, c.empty) = (true, true), "y" => c.over = Some(true), "-y" => c.over = Some(false), "i" => c.folder = true, "q" => c.quiet = true, "f" => c.whole = true, "l" => c.only_say = true,
                "h" => c.hidden = true, "r" => c.read_only = true, "k" => c.keep = true, "c" => c.go_on = true, "t" => (c.no_files, c.deep) = (true, true), "u" => c.there = true, "p" => c.each = true, "d" => c.newer = true,
                // (checked and written through in any case, and no rights of Windows' own to take along)
                "v" | "j" | "z" | "b" | "g" | "x" | "o" | "n" | "compress" | "sparse" => {}
                _ if h.starts_with("d:") => { let n: Vec<i32> = h[2..].split('-').filter_map(|n| n.parse().ok()).collect(); let [m, d, y] = n[..] else { wrong("Invalid date"); return 4 }; let mut t: libc::tm = unsafe { std::mem::zeroed() }; (t.tm_mon, t.tm_mday, t.tm_year, t.tm_isdst) = (m - 1, d, if y < 80 { y + 100 } else if y < 1000 { y } else { y - 1900 }, -1); c.since = Some(unsafe { libc::mktime(&mut t) }); }
                _ => { wrong(&format!("Invalid switch - /{h}")); return 4 }
            }
        }
    }
    let (from, to) = match &what[..] { [a] => (a.clone(), ".".to_string()), [a, b] => (a.clone(), b.clone()), [] => { wrong("Invalid number of parameters"); return 4 } _ => { wrong("Invalid number of parameters"); return 4 } };
    let src = path::real(&from);
    let (top, mask) = if !from.contains(['*', '?']) && src.is_dir() { (from.trim_end_matches(['\\', '/']).to_string(), "*".to_string()) } else { let cut = from.rfind(['\\', '/', ':']).map_or(0, |i| i + 1); (from[..cut].to_string(), from[cut..].to_string()) };
    let top_real = path::real(if top.is_empty() { "." } else { &top });
    let none = |n: &str| { wrong(&format!("File not found - {n}")); line("0 File(s) copied"); 4 };
    if !top_real.is_dir() || mask.is_empty() { return none(&mask) }
    let many = mask.contains(['*', '?']);
    if !many && !c.deep && !top_real.join(&mask).exists() && files::all_in(&top_real).iter().all(|e| !e.0.eq_ignore_ascii_case(&mask)) { return none(&mask) }
    // where it goes: a folder that's there or is said to be one, or else one file with another name
    let goal = path::real(&to);
    let folder = goal.is_dir() || to.ends_with(['\\', '/']) || c.folder && (many || c.deep) || {
        if goal.exists() { false } else {
            loop {
                super::out(&format!("Does {to} specify a file name\r\nor directory name on the target\r\n(F = file, D = directory)? "));
                match super::asked().map(|a| a.trim().to_lowercase()).as_deref() { Some(a) if a.starts_with('d') => break true, Some(a) if a.starts_with('f') => break false, None => { line(""); return 4 } _ => {} }
            }
        }
    };
    let inside = std::fs::canonicalize(&top_real).ok().zip(nearest(&goal)).is_some_and(|(a, b)| b.starts_with(a));
    if c.deep && folder && inside { wrong("Cannot perform a cyclic copy"); line("0 File(s) copied"); return 4 }
    let shown = if top.is_empty() { String::new() } else if top.ends_with(['\\', '/', ':']) { top.clone() } else { format!("{top}\\") };
    c.folder(&top_real, &shown, &mask, &goal, folder);
    line(&format!("{} File(s){}", c.done, if c.only_say { "" } else { " copied" }));
    if c.failed && !c.go_on { 5 } else if c.done == 0 && !c.no_files { if c.failed { 5 } else { 0 } } else { 0 }
}
/// The part of it that's there already, as it really is.
pub fn nearest(p: &Path) -> Option<PathBuf> { p.ancestors().find_map(|a| std::fs::canonicalize(a).ok().map(|r| p.strip_prefix(a).map_or(r.clone(), |rest| r.join(rest)))) }
impl Copy {
    fn folder(&mut self, from: &Path, shown: &str, mask: &str, to: &Path, folder: bool) {
        // (a link can lead back to where we came from: each folder only once)
        if !std::fs::canonicalize(from).is_ok_and(|p| self.seen.insert(p)) { return }
        let all = files::all_in(from);
        if self.empty || self.no_files { if folder && !self.only_say && std::fs::create_dir_all(to).is_err() { self.fail(shown, "Unable to create directory"); return } }
        if !self.no_files {
            for (n, p) in all.iter().filter(|e| !e.1.is_dir() && crate::file::fits(&e.0, mask)) {
                if self.stop { return }
                if n.starts_with('.') && !self.hidden { continue }
                let goal = if folder { to.join(n) } else { to.to_path_buf() };
                self.one(p, &format!("{shown}{n}"), &goal);
            }
        }
        let hidden = self.hidden;
        if self.deep { for (n, p) in all.iter().filter(|e| e.1.is_dir() && (hidden || !e.0.starts_with('.'))) { if self.stop { return } let said = format!("{shown}{n}\\"); if self.left_out(p, true) { continue } self.folder(p, &said, mask, &to.join(n), true); } }
    }
    fn left_out(&self, p: &Path, folder: bool) -> bool { let t = path::show(p).to_lowercase() + if folder { "\\" } else { "" }; self.not.iter().any(|n| t.contains(n)) }
    fn fail(&mut self, said: &str, why: &str) { wrong(&format!("{said}\r\n{why}")); self.failed = true; self.stop = !self.go_on; }
    fn one(&mut self, p: &Path, said: &str, goal: &Path) {
        if self.left_out(p, false) { return }
        let time = |p: &Path| std::fs::metadata(p).ok().map(|m| std::os::unix::fs::MetadataExt::mtime(&m));
        if self.since.is_some_and(|s| time(p).is_none_or(|t| t < s)) { return }
        let there = goal.exists();
        if self.there && !there || self.newer && there && time(p) <= time(goal) { return }
        if self.each && !yes(&format!("{said}")) { return }
        if there && self.over == Some(false) && !yes(&format!("Overwrite {}", path::show(goal))) { return }
        if !self.quiet { line(&if self.whole { format!("{} -> {}", path::show(p), path::show(goal)) } else { said.to_string() }); }
        if self.only_say { self.done += 1; return }
        let same = there && std::fs::canonicalize(p).ok() == std::fs::canonicalize(goal).ok();
        if same { self.fail(said, "File cannot be copied onto itself"); return }
        if let Some(d) = goal.parent() { if std::fs::create_dir_all(d).is_err() { self.fail(said, "Unable to create directory"); return } }
        let locked = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.permissions().readonly());
        if there && locked(goal) { if !self.read_only { self.fail(&path::show(goal), "Access denied"); return } free(goal); }
        match files::one_copy(p, goal, false) { Ok(()) => { self.done += 1; if !self.keep && locked(goal) { free(goal); } } Err(e) => self.fail(said, &files::why(&e)) }
    }
}
pub fn free(p: &Path) { use std::os::unix::fs::PermissionsExt; if let Ok(m) = std::fs::metadata(p) { let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.permissions().mode() | 0o200)); } }

// ---- timeout
fn timeout(rest: &str) -> u32 {
    let (mut n, mut hold) = (None, false);
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() { match a.to_lowercase().as_str() { "/nobreak" => hold = true, "/t" => n = w.next().and_then(|n| sum::number(&n)), x => n = sum::number(x) } }
    let Some(n) = n.filter(|n| (-1..=99999).contains(n)) else { wrong("ERROR: Invalid value for timeout (/T) specified. Valid range is -1 to 99999."); return 1 };
    let (shows, keys) = (screen(1), screen(0) && !hold);
    let end = Instant::now() + Duration::from_secs(n.max(0) as u64);
    let mut was: libc::termios = unsafe { std::mem::zeroed() };
    if keys { unsafe { libc::tcgetattr(0, &mut was); let mut t = was; t.c_lflag &= !(libc::ICANON | libc::ECHO); libc::tcsetattr(0, libc::TCSANOW, &t); } }
    if n < 0 { super::out("\r\nPress any key to continue ..."); } else if !shows { super::out(&format!("\r\nWaiting for {n} seconds{}", if hold { ", press CTRL+C to quit ..." } else { ", press a key to continue ..." })); }
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if n >= 0 && left.is_zero() { break }
        if n >= 0 && shows { super::out(&format!("\rWaiting for {:>width$} seconds{}", left.as_secs_f32().ceil() as u32, if hold { ", press CTRL+C to quit ..." } else { ", press a key to continue ..." }, width = n.to_string().len())); }
        let step = if n < 0 { Duration::from_secs(1) } else { left.min(Duration::from_secs(1)) };
        if keys { let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 }; if unsafe { libc::poll(&mut p, 1, step.as_millis() as i32 + 1) } > 0 { let mut b = 0u8; unsafe { libc::read(0, &raw mut b as _, 1); } break } } else if n < 0 { break } else { std::thread::sleep(step); }
    }
    if keys { unsafe { libc::tcsetattr(0, libc::TCSANOW, &was); } }
    line("");
    0
}

// ---- reg
const KINDS: &[(&str, u32)] = &[("REG_NONE", 0), ("REG_SZ", 1), ("REG_EXPAND_SZ", 2), ("REG_BINARY", 3), ("REG_DWORD", 4), ("REG_DWORD_LITTLE_ENDIAN", 4), ("REG_DWORD_BIG_ENDIAN", 5), ("REG_MULTI_SZ", 7), ("REG_QWORD", 11)];
fn letters(d: &[u8]) -> String { String::from_utf16_lossy(&d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
fn shown(kind: u32, d: &[u8]) -> String {
    match kind { 1 | 2 => letters(d).split('\0').next().unwrap_or("").into(), 7 => letters(d).trim_end_matches('\0').replace('\0', "\\0"), 4 if d.len() == 4 => format!("0x{:x}", u32::from_le_bytes(d.try_into().unwrap())), 11 if d.len() == 8 => format!("0x{:x}", u64::from_le_bytes(d.try_into().unwrap())), _ => d.iter().map(|b| format!("{b:02X}")).collect() }
}
fn meant(kind: u32, t: &str, between: &str) -> Option<Vec<u8>> {
    let text = |t: &str| -> Vec<u8> { t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() };
    let n = || if let Some(h) = t.to_lowercase().strip_prefix("0x") { u64::from_str_radix(h, 16).ok() } else { t.parse().ok() };
    Some(match kind {
        1 | 2 => text(t),
        7 => { let mut b: Vec<u8> = t.split(between).filter(|p| !p.is_empty()).flat_map(text).collect(); b.extend([0, 0]); b }
        4 | 5 => { let n = u32::try_from(if t.is_empty() { 0 } else { n()? }).ok()?; if kind == 4 { n.to_le_bytes().into() } else { n.to_be_bytes().into() } }
        11 => if t.is_empty() { 0u64 } else { n()? }.to_le_bytes().into(),
        _ => { if !t.is_ascii() { return None } let t = if t.len() % 2 == 1 { format!("0{t}") } else { t.into() }; (0..t.len() / 2).map(|i| u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()).collect::<Option<_>>()? }
    })
}
fn whole(k: &str) -> Option<String> {
    let k = k.trim_end_matches('\\');
    let (top, rest) = k.split_once('\\').map_or((k, ""), |x| x);
    let top = match top.to_uppercase().as_str() { "HKLM" | "HKEY_LOCAL_MACHINE" => "HKEY_LOCAL_MACHINE", "HKCU" | "HKEY_CURRENT_USER" => "HKEY_CURRENT_USER", "HKCR" | "HKEY_CLASSES_ROOT" => "HKEY_CLASSES_ROOT", "HKU" | "HKEY_USERS" => "HKEY_USERS", "HKCC" | "HKEY_CURRENT_CONFIG" => "HKEY_CURRENT_CONFIG", _ => return None };
    Some(if rest.is_empty() { top.into() } else { format!("{top}\\{rest}") })
}
fn reg(rest: &str) -> u32 {
    let mut w = pieces(rest).into_iter();
    let what = w.next().unwrap_or_default().to_lowercase();
    let syntax = || { wrong(&format!("ERROR: Invalid syntax.\r\nType \"REG {} /?\" for usage.", what.to_uppercase())); 1 };
    let gone = || { wrong("ERROR: The system was unable to find the specified registry key or value."); 1 };
    let did = |e: u32| match e { 0 => { line("The operation completed successfully."); 0 } 2 => gone(), 5 => { wrong("ERROR: Access is denied."); 1 } e => { wrong(&format!("ERROR: {}", k32::words(e))); 1 } };
    if what == "import" {
        let Some(f) = w.next() else { return syntax() };
        let Ok(b) = std::fs::read(path::real(&f)) else { wrong("ERROR: Error opening the file. There may be a disk or file system error."); return 1 };
        return match registry::take_in(&super::text_of(&b)) { Some(e) => did(e), None => { wrong("ERROR: The specified file isn't a registration file."); 1 } }
    }
    if !matches!(what.as_str(), "query" | "add" | "delete" | "export") { if matches!(what.as_str(), "copy" | "save" | "restore" | "load" | "unload" | "compare" | "flags") { wrong(&format!("ERROR: REG {} isn't here yet.", what.to_uppercase())); return 1 } return syntax() }
    let Some(key) = w.next() else { return syntax() };
    let Some(key) = whole(&key) else { wrong("ERROR: Invalid key name."); return 1 };
    if what == "export" {
        let Some(f) = w.next() else { return syntax() };
        let p = path::real(&f);
        if p.exists() && !w.any(|a| a.eq_ignore_ascii_case("/y")) && !yes(&format!("File {f} already exists. Overwrite")) { return 0 }
        let Some(t) = registry::written(&key) else { return gone() };
        // (as Windows writes them: two bytes for each letter)
        let b: Vec<u8> = [0xff, 0xfe].into_iter().chain(t.replace('\n', "\r\n").encode_utf16().flat_map(u16::to_le_bytes)).collect();
        return match std::fs::write(p, b) { Ok(()) => did(0), Err(_) => { wrong("ERROR: Unable to write to the file. There may be a disk or file system error."); 1 } }
    }
    let (mut name, mut kind, mut data, mut between, mut force, mut deep, mut all, mut find, mut of) = (None::<String>, None, None::<String>, "\\0".to_string(), false, false, false, None::<String>, None);
    let (mut keys, mut values, mut datas, mut exact, mut case) = (false, false, false, false, false);
    while let Some(a) = w.next() {
        match a.to_lowercase().as_str() {
            "/v" => { if what == "query" { name = w.next().or(Some(String::new())); values = true; } else { let Some(n) = w.next() else { return syntax() }; name = Some(n); } }
            "/ve" => name = Some(String::new()),
            "/va" if what == "delete" => all = true,
            "/t" => { let Some(t) = w.next() else { return syntax() }; let Some(k) = KINDS.iter().find(|k| k.0.eq_ignore_ascii_case(&t)) else { wrong(&format!("ERROR: Invalid syntax. Specify valid numeric value for '/t'.")); return 1 }; kind = Some(k.1); of = Some(k.1); }
            "/d" if what == "add" => { let Some(d) = w.next() else { return syntax() }; data = Some(d); }
            "/s" if what == "add" => { let Some(s) = w.next() else { return syntax() }; between = s; }
            "/s" => deep = true,
            "/f" if what == "query" => { let Some(f) = w.next() else { return syntax() }; find = Some(f); }
            "/f" => force = true,
            "/k" => keys = true, "/d" => datas = true, "/e" => exact = true, "/c" => case = true,
            // (there's only one of it here, for both kinds of programs)
            "/reg:32" | "/reg:64" | "/z" => {}
            _ => return syntax(),
        }
    }
    match what.as_str() {
        "add" => {
            if name.is_none() && data.is_none() && kind.is_none() { return did(registry::make_at(&key)) }
            let (n, k) = (name.unwrap_or_default(), kind.unwrap_or(1));
            let Some(d) = meant(k, &data.unwrap_or_default(), &between) else { wrong("ERROR: Invalid syntax. Specify valid numeric value for '/d'."); return 1 };
            let there = registry::key_at(&key).is_some_and(|x| x.1.iter().any(|v| v.0.eq_ignore_ascii_case(&n)));
            if there && !force && !yes(&format!("Value {} exists, overwrite", if n.is_empty() { "(Default)" } else { &n })) { return 0 }
            did(registry::put_at(&key, &n, k, d))
        }
        "delete" => {
            let Some(k) = registry::key_at(&key) else { return gone() };
            if all { if !force && !yes(&format!("Delete all values under the registry key {key}")) { return 0 } for v in k.1 { let e = registry::drop_value_at(&key, &v.0); if e != 0 { return did(e) } } return did(0) }
            if let Some(n) = name { if !force && !yes(&format!("Delete the registry value {n}")) { return 0 } return did(registry::drop_value_at(&key, &n)) }
            if !force && !yes(&format!("Permanently delete the registry key {key}")) { return 0 }
            did(registry::drop_key_at(&key))
        }
        _ => {
            if registry::key_at(&key).is_none() { return gone() }
            let fold = |t: &str| if case { t.to_string() } else { t.to_lowercase() };
            let hit = |t: &str| find.as_ref().is_none_or(|f| { let (t, f) = (fold(t), fold(f)); if exact { t == f } else if f.contains(['*', '?']) { crate::file::fits(&t, &format!("*{f}*")) } else { t.contains(&f) } });
            // (with nothing said about where, it's looked for everywhere)
            let some = keys || values || datas;
            let (in_keys, in_values, in_data) = (!some || keys, !some || values, !some || datas);
            let (mut found, mut todo) = (0, vec![(key.clone(), true)]);
            while let Some((k, top)) = todo.pop() {
                let Some((_, v, subs)) = registry::key_at(&k) else { continue };
                let rows: Vec<String> = v.iter().filter(|v| name.as_ref().is_none_or(|n| n.is_empty() && find.is_some() || v.0.eq_ignore_ascii_case(n)) && of.is_none_or(|o| o == v.1) && (find.is_none() || in_values && hit(&v.0) || in_data && hit(&shown(v.1, &v.2)))).map(|v| format!("    {}    {}    {}", if v.0.is_empty() { "(Default)" } else { &v.0 }, KINDS.iter().find(|x| x.1 == v.1).map_or(format!("REG_TYPE_{}", v.1), |x| x.0.into()), shown(v.1, &v.2))).collect();
                let itself = find.is_some() && in_keys && !top && name.is_none() && hit(k.rsplit('\\').next().unwrap_or(""));
                if !rows.is_empty() || itself || deep && find.is_none() && name.is_none() && !top { line(&format!("\r\n{k}")); for r in &rows { line(r); } found += rows.len().max(1); }
                if deep { for s in subs.iter().rev() { todo.push((format!("{k}\\{s}"), false)); } }
                else if find.is_some() { for s in subs.iter().filter(|s| in_keys && name.is_none() && hit(s)) { line(&format!("{k}\\{s}")); found += 1; } }
                else if name.is_none() && of.is_none() { if !rows.is_empty() || !subs.is_empty() { line(""); } for s in &subs { line(&format!("{k}\\{s}")); } found += 1; }
            }
            if find.is_some() || deep && name.is_some() { line(&format!("\r\nEnd of search: {found} match(es) found.")); return (found == 0) as u32 }
            if found == 0 { return gone() }
            line("");
            0
        }
    }
}

// ---- tasklist
/// Only those that a filter of tasklist's and taskkill's wants: "imagename eq x*". False: it can't be understood.
pub fn chosen(all: &mut Vec<(String, u32, u64)>, f: &str) -> bool {
    let p: Vec<&str> = f.split_whitespace().collect();
    if p.len() < 3 { return false }
    let (what, op, v) = (p[0].to_lowercase(), p[1].to_lowercase(), p[2..].join(" "));
    let number = |x: u64| -> Option<bool> { let n: u64 = v.parse().ok()?; Some(match op.as_str() { "eq" => x == n, "ne" => x != n, "gt" => x > n, "lt" => x < n, "ge" => x >= n, "le" => x <= n, _ => return None }) };
    let text = |t: &str| -> Option<bool> { let yes = crate::file::fits(t, &v); match op.as_str() { "eq" => Some(yes), "ne" => Some(!yes), _ => None } };
    let mut odd = false;
    all.retain(|t| match what.as_str() { "imagename" => text(&t.0), "pid" => number(t.1 as u64), "memusage" => number(t.2), "session" => number(1), "sessionname" => text("Console"), "status" => text("running"), "username" => text(&path::places().user), _ => None }.unwrap_or_else(|| { odd = true; false }));
    !odd
}
fn tasklist(rest: &str) -> u32 {
    let (mut how, mut heads, mut all) = ("table".to_string(), true, system::tasks());
    let mut w = pieces(rest).into_iter();
    while let Some(a) = w.next() {
        match a.to_lowercase().as_str() {
            "/nh" => heads = false,
            "/v" => {}
            "/fo" => { how = w.next().unwrap_or_default().to_lowercase(); if !matches!(how.as_str(), "table" | "csv" | "list") { wrong("ERROR: Invalid argument/option - value expected for '/FO'."); return 1 } }
            "/fi" => if !chosen(&mut all, &w.next().unwrap_or_default()) { wrong("ERROR: The search filter cannot be recognized."); return 1 },
            "/svc" | "/m" | "/s" | "/u" | "/p" | "/apps" => { wrong(&format!("ERROR: {} isn't here yet.", a.to_uppercase())); return 1 }
            _ => { wrong(&format!("ERROR: Invalid argument/option - '{a}'.\r\nType \"TASKLIST /?\" for usage.")); return 1 }
        }
    }
    if all.is_empty() { line("INFO: No tasks are running which match the specified criteria."); return 0 }
    let names = ["Image Name", "PID", "Session Name", "Session#", "Mem Usage"];
    if heads && how == "table" { line(&format!("\r\n{:<25} {:>8} {:<16} {:>11} {:>12}\r\n{} {} {} {} {}", names[0], names[1], names[2], names[3], names[4], "=".repeat(25), "=".repeat(8), "=".repeat(16), "=".repeat(11), "=".repeat(12))); }
    if heads && how == "csv" { line(&names.map(|n| format!("\"{n}\"")).join(",")); }
    for (n, pid, kb) in all {
        let mem = format!("{} K", files::grouped(kb));
        match how.as_str() { "csv" => line(&format!("\"{n}\",\"{pid}\",\"Console\",\"1\",\"{mem}\"")), "list" => { line(""); for (k, v) in names.iter().zip([n, pid.to_string(), "Console".into(), "1".into(), mem]) { line(&format!("{:<13} {v}", format!("{k}:"))); } } _ => line(&format!("{:<25} {pid:>8} {:<16} {:>11} {mem:>12}", n.chars().take(25).collect::<String>(), "Console", 1)) }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_as_they_are_said() {
        for (k, t) in [(1, "a b"), (4, "0x1f"), (11, "0x10"), (3, "0AFF"), (7, "one\\0two")] { assert_eq!(shown(k, &meant(k, t, "\\0").unwrap()), t); }
        assert!(meant(4, "31", "") == Some(vec![31, 0, 0, 0]) && meant(4, "x", "").is_none() && meant(4, "0x100000000", "").is_none() && meant(3, "0g", "").is_none());
        assert_eq!((whole("hklm\\Software\\X\\").as_deref(), whole("HKEY_CURRENT_USER").as_deref(), whole("here\\x")), (Some("HKEY_LOCAL_MACHINE\\Software\\X"), Some("HKEY_CURRENT_USER"), None));
    }
}
