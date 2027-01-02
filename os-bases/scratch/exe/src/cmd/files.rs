//! copy, move, del, ren, md, rd, type, dir, mklink: as the command prompt has them, with what they say.
use std::{fs, io::{Read, Write}, os::unix::fs::MetadataExt, path::{Path, PathBuf}};

use super::{args, bare, line, short_clock, text_of, words, wrong, yes};
use crate::{file, path};

pub fn why(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::ENOENT) => "The system cannot find the file specified.".into(),
        Some(libc::EACCES | libc::EPERM | libc::EROFS | libc::EISDIR) => "Access is denied.".into(),
        Some(libc::ENOTDIR) => "The directory name is invalid.".into(),
        Some(libc::ENOTEMPTY) => "The directory is not empty.".into(),
        Some(libc::ENOSPC) => "There is not enough space on the disk.".into(),
        Some(libc::EEXIST) => "Cannot create a file when that file already exists.".into(),
        Some(libc::EXDEV) => "The system cannot move the file to a different disk drive.".into(),
        _ => e.to_string(),
    }
}
fn wild(t: &str) -> bool { t.contains(['*', '?']) }
/// The folder as it was said, its \ still on, and the last name.
fn cut(t: &str) -> (&str, &str) { t.split_at(t.rfind(['\\', '/']).map_or(if t.as_bytes().get(1) == Some(&b':') { 2 } else { 0 }, |i| i + 1)) }
pub fn all_in(d: &Path) -> Vec<(String, PathBuf)> { let mut v: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect(); v.sort_by_cached_key(|e| e.0.to_lowercase()); v }
fn hidden(n: &str) -> bool { n.starts_with('.') }
fn link(p: &Path) -> bool { fs::symlink_metadata(p).is_ok_and(|m| m.is_symlink()) }
/// A folder and all folders in it, but none that a link leads to: what's there isn't in here.
pub fn tree(d: &Path) -> Vec<PathBuf> { let mut v = vec![d.to_path_buf()]; for (_, p) in all_in(d) { if p.is_dir() && !link(&p) { v.extend(tree(&p)); } } v }

/// `if exist`: with * and ? too, and "folder\nul", the old way to ask for a folder.
pub fn there(t: &str) -> bool {
    let (d, n) = cut(t);
    if n.eq_ignore_ascii_case("nul") { return d.is_empty() || path::real(d).is_dir() }
    if t.trim().is_empty() { return false }
    if wild(n) { return all_in(&path::real(if d.is_empty() { "." } else { d })).iter().any(|e| file::fits(&e.0, n)) }
    let p = path::real(t);
    if n.is_empty() { p.is_dir() } else { p.exists() }
}
/// What a word of `for` stands for: itself, or the files (or folders) that its * and ? fit.
pub fn named(w: &str, folders: bool, under: &str) -> Vec<String> {
    let b = bare(w);
    let under = if under.is_empty() { String::new() } else { format!("{}\\", under.trim_end_matches('\\')) };
    if !wild(&b) { return vec![if under.is_empty() { w.into() } else { under + &b }] }
    let (d, n) = cut(&b);
    let at = format!("{under}{d}");
    all_in(&path::real(if at.is_empty() { "." } else { &at })).into_iter().filter(|e| file::fits(&e.0, n) && !hidden(&e.0) && e.1.is_dir() == folders).map(|e| format!("{at}{}", e.0)).collect()
}

/// What a folder shows of one.
pub struct About { attrs: u32, pub size: u64, when: i64 }
impl About {
    pub fn of(p: &Path) -> Option<About> { let m = fs::metadata(p).or_else(|_| fs::symlink_metadata(p)).ok()?; Some(About { attrs: file::attributes(p, &m), size: if m.is_dir() { 0 } else { m.len() }, when: m.mtime() }) }
    pub fn letters(&self) -> String { [(0x10, 'd'), (1, 'r'), (0x20, 'a'), (2, 'h'), (4, 's'), (0x800, 'c'), (0x1000, 'o'), (0x100, 't'), (0x400, 'l')].map(|(b, c)| if self.attrs & b != 0 { c } else { '-' }).iter().collect::<String>() + "--" }
    pub fn when(&self) -> String { let m = unsafe { let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&self.when, &mut m); m }; format!("{:02}/{:02}/{} {}", m.tm_mon + 1, m.tm_mday, m.tm_year + 1900, short_clock(&m)) }
    fn folder(&self) -> bool { self.attrs & 0x10 != 0 }
    /// Whether it's one of those asked for: "d-h" is folders that aren't hidden.
    fn fits(&self, t: &str) -> bool { let mut not = false; for c in t.trim_start_matches(':').chars() { let b = match c { '-' => { not = true; continue } 'd' => 0x10, 'r' => 1, 'a' => 0x20, 'h' => 2, 's' => 4, 'l' => 0x400, _ => 0 }; if b != 0 && (self.attrs & b != 0) == not { return false } not = false; } true }
}

/// What nobody means to empty: a whole drive, your own folder, and what these are in. An empty %name% before a \ is how that gets said.
pub fn guarded(p: &Path) -> bool {
    let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.into());
    let mut kept = vec![real(&path::real("C:\\")), real(&path::real("C:\\Users\\Public"))];
    kept.extend(std::env::var_os("HOME").map(|h| real(Path::new(&h))));
    let p = real(p);
    path::show(&p).len() <= 3 || holds_any(&p, &kept)
}
/// Whether one of these is this very folder, or somewhere in it.
fn holds_any(p: &Path, kept: &[PathBuf]) -> bool { kept.iter().any(|k| k.starts_with(p)) }

pub fn run(name: &str, t: &str, asks: bool) -> u32 {
    match name {
        "copy" => copy(t, asks),
        "move" => move_(t, asks),
        "del" | "erase" => del(t),
        "ren" | "rename" => ren(t),
        "md" | "mkdir" => each(t, |n| { let p = path::real(n); if p.exists() { return wrong(&format!("A subdirectory or file {n} already exists.")) } fs::create_dir_all(&p).map_or_else(|e| wrong(&if e.raw_os_error() == Some(libc::ENOENT) { "The system cannot find the path specified.".into() } else { why(&e) }), |_| 0) }),
        "rd" | "rmdir" => rd(t),
        "type" => type_(t),
        "dir" => dir(t),
        "mklink" => mklink(t),
        _ => wrong("The syntax of the command is incorrect."),
    }
}
fn bad() -> u32 { wrong("The syntax of the command is incorrect.") }
fn each(t: &str, f: impl Fn(&str) -> u32) -> u32 { let (_, what) = args(t); if what.is_empty() { return bad() } what.iter().fold(0, |r, n| r.max(f(n))) }

/// The files a name stands for: (as it's shown, where it is).
fn files(t: &str) -> Vec<(String, PathBuf)> {
    let p = path::real(t);
    let t = if !wild(t) && p.is_dir() { format!("{}\\*", t.trim_end_matches(['\\', '/'])) } else { t.to_string() };
    if !wild(&t) { return if p.exists() || link(&p) { vec![(t, p)] } else { Vec::new() } }
    let (d, n) = cut(&t);
    all_in(&path::real(if d.is_empty() { "." } else { d })).into_iter().filter(|e| file::fits(&e.0, n) && !e.1.is_dir()).map(|e| (format!("{d}{}", e.0), e.1)).collect()
}
/// "a.txt" by "*.bak" is "a.bak".
fn by(name: &str, mask: &str) -> String {
    if !wild(mask) { return mask.into() }
    if mask == "*" || mask == "*.*" { return name.into() }
    let one = |n: &str, m: &str| { let n: Vec<char> = n.chars().collect(); let (mut o, mut i) = (String::new(), 0); for c in m.chars() { match c { '*' => { o.extend(n.get(i..).unwrap_or(&[])); i = n.len(); } '?' => { o.extend(n.get(i)); i += 1; } c => { o.push(c); i += 1; } } } o };
    let (n, e) = name.rsplit_once('.').unwrap_or((name, ""));
    match mask.rsplit_once('.') { Some((m, x)) => { let (a, b) = (one(n, m), one(e, x)); if b.is_empty() { a } else { format!("{a}.{b}") } } None => one(name, mask) }
}
fn device(p: &Path) -> bool { p.starts_with("/dev") }
pub fn one_copy(a: &Path, b: &Path, more: bool) -> std::io::Result<()> {
    if !more && !device(a) && !device(b) {
        fs::copy(a, b)?;
        // (a copy is as old as what it's of)
        if let Ok(t) = fs::metadata(a).and_then(|m| m.modified()) { let _ = fs::File::options().write(true).open(b).and_then(|f| f.set_modified(t)); }
        return Ok(())
    }
    let mut v = Vec::new();
    fs::File::open(a)?.read_to_end(&mut v)?;
    fs::File::options().write(true).create(true).append(more).truncate(!more).open(b)?.write_all(&v)
}
fn may(p: &Path, asks: bool) -> bool { !asks || device(p) || !p.exists() || yes(&format!("Overwrite {}?", path::show(p))) }

fn copy(t: &str, asks: bool) -> u32 {
    let (how, _) = args(t);
    let asks = asks && !how.iter().any(|h| h == "y") || how.iter().any(|h| h == "-y");
    // (a + between names joins them: with or without blanks round it)
    let (mut parts, mut join): (Vec<Vec<String>>, bool) = (Vec::new(), false);
    for w in words(t).iter().filter(|w| !w.starts_with('/')) {
        for (i, p) in if w.contains('"') || path::real(w).exists() { vec![w.as_str()] } else { w.split('+').collect() }.into_iter().enumerate() {
            join |= i > 0;
            if p.is_empty() { join = true; continue }
            match parts.last_mut().filter(|_| join) { Some(l) => l.push(bare(p)), None => parts.push(vec![bare(p)]) }
            join = false;
        }
    }
    if parts.is_empty() || parts.len() > 2 || parts.get(1).is_some_and(|p| p.len() > 1) { return bad() }
    let (from, to) = (&parts[0], parts.get(1).map_or(".", |p| p[0].as_str()));
    let (joined, many) = (from.len() > 1, from.iter().any(|f| wild(f) || path::real(f).is_dir()));
    let into = path::real(to);
    let all: Vec<(String, PathBuf)> = from.iter().flat_map(|f| files(f)).collect();
    if all.is_empty() { if many { line(&from[0]); } return wrong("The system cannot find the file specified.") }
    if to.ends_with(['\\', '/']) && !into.is_dir() { return wrong("The system cannot find the path specified.") }
    // (many into one file that isn't a folder are joined, too)
    let joined = joined || many && !into.is_dir() && !wild(to) && all.len() > 1;
    let (mut n, mut r, mut last) = (0, 0, None::<PathBuf>);
    for (said, a) in &all {
        let name = a.file_name().unwrap_or_default().to_string_lossy();
        let b = if into.is_dir() { into.join(&*(if joined { all[0].1.file_name().unwrap_or_default().to_string_lossy() } else { name })) } else if wild(to) { let (d, m) = cut(to); path::real(&format!("{d}{}", by(&name, m))) } else { into.clone() };
        if many || joined { line(said); }
        let more = joined && last.as_ref() == Some(&b);
        if !device(a) && fs::canonicalize(a).ok().is_some_and(|x| fs::canonicalize(&b).is_ok_and(|y| x == y)) { if joined && !more { last = Some(b); continue } r = wrong("The file cannot be copied onto itself."); continue }
        if !more && !may(&b, asks) { continue }
        match one_copy(a, &b, more) { Ok(()) => if !more { n += 1 }, Err(e) => r = wrong(&if e.raw_os_error() == Some(libc::ENOENT) { "The system cannot find the path specified.".into() } else { why(&e) }) }
        last = Some(b);
    }
    line(&format!("{:>9} file(s) copied.", if joined && r == 0 { 1 } else { n }));
    r
}

fn move_(t: &str, asks: bool) -> u32 {
    let (how, what) = args(t);
    let asks = asks && !how.iter().any(|h| h == "y") || how.iter().any(|h| h == "-y");
    let (from, to) = match &what[..] { [a] => (a, "."), [a, b] => (a, b.as_str()), _ => return bad() };
    let (a, into) = (path::real(from), path::real(to));
    if !wild(from) && a.is_dir() {
        let b = if into.is_dir() { into.join(a.file_name().unwrap_or_default()) } else { into };
        if guarded(&a) { return wrong("Access is denied.") }
        return match fs::rename(&a, &b) { Ok(()) => { line(&format!("{:>9} dir(s) moved.", 1)); 0 } Err(e) => wrong(&if b.exists() || e.raw_os_error() == Some(libc::EXDEV) { "Access is denied.".into() } else { why(&e) }) }
    }
    let all = files(from);
    if all.is_empty() { return wrong("The system cannot find the file specified.") }
    if all.len() > 1 && !into.is_dir() { return wrong("Cannot move multiple files to a single file.") }
    let (mut n, mut r) = (0, 0);
    for (said, a) in &all {
        let b = if into.is_dir() { into.join(a.file_name().unwrap_or_default()) } else { into.clone() };
        if wild(from) { line(&path::whole(said)); }
        if !may(&b, asks) { continue }
        let done = match fs::rename(a, &b) { Err(e) if e.raw_os_error() == Some(libc::EXDEV) => one_copy(a, &b, false).and_then(|_| fs::remove_file(a)), d => d };
        match done { Ok(()) => n += 1, Err(e) => r = wrong(&if e.raw_os_error() == Some(libc::ENOENT) { "The system cannot find the path specified.".into() } else { why(&e) }) }
    }
    line(&format!("{n:>9} file(s) moved."));
    r
}

fn ren(t: &str) -> u32 {
    let (_, what) = args(t);
    let [from, to] = &what[..] else { return bad() };
    if to.contains(['\\', '/', ':']) { return bad() }
    let p = path::real(from);
    let all = if !wild(from) && p.exists() { vec![(from.clone(), p)] } else { files(from) };
    if all.is_empty() { return wrong("The system cannot find the file specified.") }
    all.iter().fold(0, |r, (_, a)| {
        let name = a.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let new = by(&name, to);
        let b = a.with_file_name(&new);
        // (only its letters' size changed is no other file)
        let taken = a.parent().is_some_and(|d| all_in(d).iter().any(|e| e.0.eq_ignore_ascii_case(&new) && e.1 != *a));
        if taken { return wrong("A duplicate file name exists, or the file\r\ncannot be found.") }
        fs::rename(a, b).map_or_else(|e| wrong(&why(&e)), |_| r)
    })
}

fn del(t: &str) -> u32 {
    let (how, what) = args(t);
    if what.is_empty() { return bad() }
    let has = |h: &str| how.iter().any(|x| x == h);
    let only = how.iter().find(|h| h.starts_with('a')).map(|h| h[1..].to_string());
    let mut r = 0;
    for w in &what {
        let p = path::real(w);
        let w = if !wild(w) && p.is_dir() && !link(&p) { format!("{}\\*", w.trim_end_matches(['\\', '/'])) } else { w.clone() };
        let (d, n) = cut(&w);
        let top = path::real(if d.is_empty() { "." } else { d });
        let whole = matches!(n, "*" | "*.*");
        if whole && guarded(&top) { r = wrong(&format!("{}\r\nAccess is denied.", path::whole(&w))); continue }
        if whole && !has("q") && !yes(&format!("{}, Are you sure", path::whole(&w))) { continue }
        let mut any = false;
        for d in if has("s") { tree(&top) } else { vec![top] } {
            for (name, p) in all_in(&d) {
                if !(if wild(n) { file::fits(&name, n) } else { name.eq_ignore_ascii_case(n) }) || p.is_dir() && !link(&p) { continue }
                if p.is_dir() { continue }
                let Some(a) = About::of(&p) else { continue };
                if only.as_ref().map_or(wild(n) && hidden(&name), |o| !a.fits(o)) { continue }
                any = true;
                if has("p") && !yes(&format!("{}, Delete", path::show(&p))) { continue }
                let done = if a.attrs & 1 != 0 && !link(&p) && !has("f") { Err(std::io::Error::from_raw_os_error(libc::EACCES)) } else { fs::remove_file(&p) };
                match done { Ok(()) => if has("s") && !has("q") { line(&format!("Deleted file - {}", path::show(&p))); }, Err(e) => r = wrong(&format!("{}\r\n{}", path::show(&p), why(&e))) }
            }
        }
        // (said, but no mistake: that's how it is on Windows)
        if !any { wrong(&format!("Could Not Find {}", path::whole(&w))); }
    }
    r
}

fn rd(t: &str) -> u32 {
    let (how, _) = args(t);
    let (s, q) = (how.iter().any(|h| h == "s"), how.iter().any(|h| h == "q"));
    each(t, |n| {
        let p = path::real(n);
        if link(&p) && p.is_dir() { return fs::remove_file(&p).map_or_else(|e| wrong(&why(&e)), |_| 0) }
        if !p.exists() { wrong("The system cannot find the file specified."); return 2 }
        if !p.is_dir() { wrong("The directory name is invalid."); return 267 }
        if !s { return fs::remove_dir(&p).map_or_else(|e| { wrong(&why(&e)); if e.raw_os_error() == Some(libc::ENOTEMPTY) { 145 } else { 5 } }, |_| 0) }
        if guarded(&p) { wrong("Access is denied."); return 5 }
        if !q && !yes(&format!("{n}, Are you sure")) { return 0 }
        fs::remove_dir_all(&p).map_or_else(|e| { wrong(&format!("{n} - {}", why(&e))); 5 }, |_| 0)
    })
}

fn type_(t: &str) -> u32 {
    let (_, what) = args(t);
    if what.is_empty() { return bad() }
    let mut r = 0;
    for w in &what {
        let all = files(w);
        if all.is_empty() || path::real(w).is_dir() { r = wrong(if path::real(w).is_dir() { "Access is denied." } else { "The system cannot find the file specified." }); continue }
        for (said, p) in &all {
            if what.len() > 1 || all.len() > 1 { wrong(&format!("\r\n{said}\r\n\r\n")); }
            // (as it is, but for the kind with two bytes for each letter)
            match fs::read(p) { Ok(b) if b.starts_with(&[0xff, 0xfe]) => super::out(&text_of(&b)), Ok(b) => super::write(1, &b), Err(e) => r = wrong(&why(&e)) }
        }
    }
    r
}

fn mklink(t: &str) -> u32 {
    let (how, what) = args(t);
    let [new, to] = &what[..] else { return bad() };
    let p = path::real(new);
    let hard = how.iter().any(|h| h == "h");
    // (one that's said from where the link is stays like that, so that both can be moved together)
    let whole = to.starts_with(['\\', '/']) || to.contains(':');
    let done = if hard { fs::hard_link(path::real(to), &p) } else if whole || how.iter().any(|h| h == "j") { std::os::unix::fs::symlink(path::real(to), &p) } else { std::os::unix::fs::symlink(to.replace('\\', "/"), &p) };
    match done { Ok(()) => { line(&format!("{} created for {new} <<===>> {to}", if hard { "Hardlink" } else if how.iter().any(|h| h == "j") { "Junction" } else { "symbolic link" })); 0 } Err(e) => wrong(&why(&e)) }
}

pub fn grouped(n: u64) -> String { let t = n.to_string(); t.chars().enumerate().flat_map(|(i, c)| (i > 0 && (t.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect() }
fn dir(t: &str) -> u32 {
    let (how, mut what) = args(t);
    let (mut short, mut deep, mut plain, mut small, mut only, mut order) = (false, false, false, false, None, "gn".to_string());
    let mut asked_order = false;
    for h in &how {
        match h.as_str() {
            "b" => short = true, "s" => deep = true, "-c" => plain = true, "l" => small = true, "c" | "n" | "4" | "p" => {}
            _ if h.starts_with('a') => only = Some(h[1..].to_string()),
            _ if h.starts_with('o') => { asked_order = true; order = h[1..].trim_start_matches(':').to_string(); if order.is_empty() { order = "gn".into(); } }
            _ => return wrong(&format!("Invalid switch - \"{h}\".")),
        }
    }
    if !asked_order { order = "n".into(); }
    if what.is_empty() { what.push(".".into()); }
    let number = |n: u64| if plain { n.to_string() } else { grouped(n) };
    let letters = |t: String| if small { t.to_lowercase() } else { t };
    let (mut any, mut sums) = (false, (0u64, 0u64, 0u64));
    let mut last = String::new();
    for w in &what {
        let p = path::real(w);
        let w = if !wild(w) && p.is_dir() { format!("{}\\*", w.trim_end_matches(['\\', '/'])) } else { w.clone() };
        let (d, n) = cut(&w);
        let top = path::real(if d.is_empty() { "." } else { d });
        if !top.is_dir() { return wrong(if short { "The system cannot find the file specified." } else { "The system cannot find the path specified." }) }
        let drive = path::show(&top)[..1].to_string();
        if !short && drive != last { line(&format!(" Volume in drive {drive} has no label.\r\n Volume Serial Number is {:04X}-{:04X}", fs::metadata(&top).map_or(0, |m| m.dev() >> 16 & 0xffff), fs::metadata(&top).map_or(0, |m| m.dev() & 0xffff))); last = drive; }
        for d in if deep { tree(&top) } else { vec![top.clone()] } {
            let here = path::show(&d);
            let mut all = all_in(&d);
            all.retain(|e| file::fits(&e.0, n));
            if !short && wild(n) && here.len() > 3 { for (i, n2) in [".", ".."].into_iter().enumerate().filter(|x| file::fits(x.1, n)) { all.insert(i, (n2.into(), d.join(n2))); } }
            let mut all: Vec<(String, About)> = all.into_iter().filter_map(|(n, p)| Some((n.clone(), About::of(&p)?))).filter(|(n, a)| match &only { Some(o) => a.fits(o), None => !hidden(n) || n == "." || n == ".." }).collect();
            if all.is_empty() { continue }
            all.sort_by(|a, b| {
                let (mut o, mut back) = (std::cmp::Ordering::Equal, false);
                for c in order.chars() {
                    let ext = |n: &str| n.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
                    let one = match c { '-' => { back = true; continue } 'n' => a.0.to_lowercase().cmp(&b.0.to_lowercase()), 'e' => ext(&a.0).cmp(&ext(&b.0)), 's' => a.1.size.cmp(&b.1.size), 'd' => a.1.when.cmp(&b.1.when), 'g' => b.1.folder().cmp(&a.1.folder()), _ => std::cmp::Ordering::Equal };
                    o = o.then(if back { one.reverse() } else { one });
                    back = false;
                }
                o
            });
            any = true;
            if short { for (n, _) in &all { line(&letters(if deep { format!("{}\\{n}", here.trim_end_matches('\\')) } else { n.clone() })); } continue }
            line(&format!("\r\n Directory of {here}\r\n"));
            let (mut f, mut k, mut size) = (0, 0, 0);
            for (n, a) in &all {
                if a.folder() { k += 1; } else { f += 1; size += a.size; }
                let when = a.when();
                line(&format!("{}  {}    {} {}", &when[..10], &when[11..], if a.folder() { "<DIR>         ".to_string() } else { format!("{:>14}", number(a.size)) }, letters(n.clone())));
            }
            line(&format!("{f:>16} File(s) {:>14} bytes", number(size)));
            sums = (sums.0 + f, sums.1 + k, sums.2 + size);
        }
        if !short && any {
            if deep { line(&format!("\r\n     Total Files Listed:\r\n{:>16} File(s) {:>14} bytes", sums.0, number(sums.2))); }
            let free = unsafe { let mut s: libc::statvfs = std::mem::zeroed(); let n = std::ffi::CString::new(top.as_os_str().as_encoded_bytes()).unwrap_or_default(); if libc::statvfs(n.as_ptr(), &mut s) == 0 { s.f_bavail * s.f_frsize } else { 0 } };
            line(&format!("{:>16} Dir(s) {:>15} bytes free", sums.1, number(free)));
        }
    }
    if !any { return wrong("File Not Found") }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_nobody_means_to_empty() {
        let kept = ["/home/robin", "/home/robin/.local/share/brackhorn/windows/x/C"].map(PathBuf::from);
        for p in ["/", "/home", "/home/robin", "/home/robin/.local", "/home/robin/.local/share/brackhorn/windows/x/C"] { assert!(holds_any(Path::new(p), &kept), "{p}"); }
        for p in ["/home/robin/work", "/home/rob", "/tmp/x", "/home/robin/.local/share/brackhorn/windows/x/C/Windows/Temp"] { assert!(!holds_any(Path::new(p), &kept), "{p}"); }
    }

    #[test]
    fn names_by_a_mask() {
        for (n, m, r) in [("a.txt", "*.bak", "a.bak"), ("a.b.txt", "*.c", "a.b.c"), ("abc.txt", "x?*.*", "xbc.txt"), ("a.txt", "b", "b"), ("a", "*.txt", "a.txt"), ("a.txt", "*", "a.txt")] { assert_eq!(by(n, m), r, "{n} {m}"); }
        assert_eq!((cut("a\\b.c"), cut("D:x"), cut("x")), (("a\\", "b.c"), ("D:", "x"), ("", "x")));
        assert_eq!((grouped(1234567), grouped(12), grouped(123)), ("1,234,567".into(), "12".into(), "123".into()));
        let a = About { attrs: 0x21, size: 1, when: 0 };
        assert!(a.letters() == "-ra--------" && a.fits("-d") && a.fits(":r-h") && !a.fits("d") && !a.fits("-r"));
    }
}
