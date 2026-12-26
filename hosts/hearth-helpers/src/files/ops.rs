//! The changes to people's files: new, rename, delete, copy, move, link, permissions.
//!
//! The rules here (tests at the bottom and in test/test_files.py):
//!   * a name that's taken is never written over unless you chose Replace. That is asked of the system in the same
//!     step (create_new, RENAME_NOREPLACE), not looked up a moment before;
//!   * what is cleaned up after a stop or an error is only what this run made itself;
//!   * a file being replaced stays until its new version is complete;
//!   * moving to another drive deletes the original only once the copy is really on the drive (syncfs), and only when
//!     everything in it could be copied;
//!   * links are copied as links and removed as links, never followed.
use super::base::*;
use super::trash::{in_trash, info_for};
use crate::obj;
use crate::py::{self, json::J, path::*, run};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::time::{Duration, Instant};

pub const CHUNK: usize = 4 * 1024 * 1024;

pub fn mkdir(s: &str) -> Res {
    let p = writable(s, false)?;
    valid_name(basename(&p))?;
    std::fs::create_dir(py::p(&p)).says(&p)?;
    Ok(obj! {"ok" => true, "path" => p})
}
pub fn new_file(s: &str) -> Res {
    let p = writable(s, false)?;
    valid_name(basename(&p))?;
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(py::p(&p)).says(&p)?;
    Ok(obj! {"ok" => true, "path" => p})
}
fn taken<T>(name: &str) -> Res<T> { fail(format!("There's already something called “{name}” here")) }
pub fn rename(s: &str, new: &str) -> Res {
    let p = writable(s, false)?;
    let new = valid_name(new.trim())?;
    let dest = writable(&join(dirname(&p), new), false)?;
    let Ok(a) = lstat(&p) else { return gone(&p) };
    if dest != p {
        // On a drive that doesn't tell a from A, "photo" and "Photo" are the same thing: changing only that is fine.
        let same = p.to_lowercase() == dest.to_lowercase() && lstat(&dest).is_ok_and(|b| (a.dev(), a.ino()) == (b.dev(), b.ino()));
        let r = if same { std::fs::rename(py::p(&p), py::p(&dest)) } else { rename_new(&p, &dest) };
        if let Err(e) = r { return if code(&e) == libc::EEXIST { taken(new) } else { Err(e).says(&p) }; }
    }
    Ok(obj! {"ok" => true, "path" => dest})
}

/// Deletes for good. A link is removed itself; nothing behind a link inside a folder is touched, and a folder with
/// another drive open inside it isn't deleted (that would empty the drive).
pub fn remove(p: &str) -> std::io::Result<()> {
    if !lstat(p)?.is_dir() { return std::fs::remove_file(py::p(p)); }
    let real = realpath(p);
    if mounts().iter().any(|m| under(&m.0, &real)) { return Err(std::io::Error::from_raw_os_error(libc::EBUSY)); }
    match std::fs::remove_dir_all(py::p(p)) {
        Err(e) if matches!(e.raw_os_error(), Some(libc::EACCES | libc::EPERM)) => {
            // Read-only folders inside (Go's module cache, some games): make them changeable, then again.
            fn open_up(d: &str) {
                let _ = std::fs::set_permissions(py::p(d), std::fs::Permissions::from_mode(0o700));
                for n in listdir(d).unwrap_or_default() { let f = join(d, &n); if realdir(&f) { open_up(&f); } }
            }
            open_up(p);
            std::fs::remove_dir_all(py::p(p))
        }
        r => r,
    }
}
pub fn delete(paths: &[String]) -> Res {
    let mut done = Vec::new();
    for s in paths {
        let p = writable(s, false)?;
        if !lexists(&p) { continue; }
        let trashed = in_trash(&p);
        remove(&p).says(&p)?;
        if trashed { let _ = std::fs::remove_file(py::p(&info_for(&p).0)); }
        done.push(p);
    }
    Ok(obj! {"ok" => true, "deleted" => done})
}

/// The name itself, or "name (2).ext", "name (3).ext"… when it's taken.
pub fn unique(target: &str) -> String {
    if !lexists(target) { return target.into(); }
    let (d, base) = (dirname(target), basename(target));
    let (mut stem, mut ext) = if realdir(target) { (base, "") } else { splitext(base) };
    if stem.starts_with('.') && ext.is_empty() { (stem, ext) = (base, ""); }
    let numbered = stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).and_then(|(s, n)| {
        let n = if n.bytes().all(|c| c.is_ascii_digit()) { n.parse::<u64>().ok() } else { None };
        n.filter(|n| *n < u64::MAX / 2).map(|n| (s, n))
    });
    let (stem, mut n) = numbered.unwrap_or((stem, 1));
    loop {
        n += 1;
        let t = join(d, &format!("{stem} ({n}){ext}"));
        if !lexists(&t) { return t; }
    }
}
/// (bytes, files, folders) below a path, without following links.
pub fn tree_size(p: &str) -> (u64, u64, u64) {
    let Ok(m) = lstat(p) else { return (0, 0, 0) };
    if !m.is_dir() { return (m.size(), 1, 0); }
    let (mut size, mut files, mut folders) = (0, 0, 0);
    walk(p, &mut |_| {}, &mut |d, dirs, fs| {
        folders += dirs.len() as u64;
        for n in dirs.iter().chain(fs) { if let Ok(m) = lstat(&join(d, n)) { if !m.is_dir() { size += m.size(); files += 1; } } }
        true
    });
    (size, files, folders)
}

/// "progress: {…}" lines while something runs, a few a second.
pub struct Progress { pub total: u64, items: usize, done: u64, pub start: Instant, last: Instant, last_done: u64, speed: f64, pub file: String, pub item: usize, slow: f64 }
impl Progress {
    pub fn new(total: u64, items: usize) -> Progress {
        let now = Instant::now();
        // HEARTH_FILES_SLOW: tests only, seconds per chunk.
        let slow = py::env("HEARTH_FILES_SLOW").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        Progress { total, items, done: 0, start: now, last: now, last_done: 0, speed: 0.0, file: String::new(), item: 0, slow }
    }
    pub fn tick(&mut self, n: u64, force: bool) {
        self.done += n;
        if self.slow > 0.0 { std::thread::sleep(Duration::from_secs_f64(self.slow)); }
        let dt = self.last.elapsed().as_secs_f64();
        if !force && dt < 0.25 { return; }
        let inst = (self.done - self.last_done) as f64 / dt.max(1e-3);
        self.speed = if self.speed == 0.0 { inst } else { self.speed * 0.6 + inst * 0.4 };
        self.last = Instant::now();
        self.last_done = self.done;
        let j = obj! {"done" => self.done, "total" => self.total, "speed" => self.speed as i64, "file" => &self.file, "item" => self.item, "items" => self.items};
        py::say(&format!("progress: {}", j.dumps()));
    }
}
/// The Cancel button, looked at between two steps.
pub fn go_on() -> Res<()> { if run::stopped() { Err(Bad::Cancelled) } else { Ok(()) } }
/// Fills `buf` as far as the file goes.
pub fn read_full(f: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => if run::stopped() { break; },
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

enum Source { Item(String), EmptyFolder(String) }
/// One copy or move under way.
pub struct Job {
    pub prog: Progress,
    moving: bool,
    sync: bool,
    buf: Vec<u8>,
    /// What's half made now, by us: taken away when this stops.
    current: Option<String>,
    /// Something in the item being copied couldn't be (a socket, a link on a drive without links, a file still growing).
    left_out: bool,
    /// Originals whose copy is complete: deleted once the copies are on the drive.
    copied: Vec<Source>,
    kept: Vec<String>,
}
impl Job {
    pub fn new(total: u64, items: usize, moving: bool, sync: bool) -> Job {
        Job { prog: Progress::new(total, items), moving, sync, buf: Vec::new(), current: None, left_out: false, copied: Vec::new(), kept: Vec::new() }
    }
    fn made(&mut self, d: &str) { if self.current.is_none() { self.current = Some(d.to_string()); } }

    fn file(&mut self, s: &str, d: &str) -> Res<()> {
        self.prog.file = basename(s).to_string();
        let mut i = std::fs::File::open(py::p(s)).at(s)?;
        let mut o = std::fs::OpenOptions::new().write(true).create_new(true).open(py::p(d)).at(d)?;
        self.made(d);
        if self.buf.is_empty() { self.buf = vec![0; CHUNK]; }
        let mut total = 0;
        loop {
            go_on()?;
            let n = read_full(&mut i, &mut self.buf).at(s)?;
            go_on()?;
            if n == 0 { break; }
            o.write_all(&self.buf[..n])?;
            total += n as u64;
            self.prog.tick(n as u64, false);
        }
        if i.metadata().is_ok_and(|m| m.size() != total) { self.left_out = true; }     // still being written by something
        if self.sync { o.sync_all()?; }
        drop(o);
        copystat(s, d);                       // FAT and exFAT drives can't keep permissions: fine
        Ok(())
    }
    fn tree(&mut self, s: &str, d: &str) -> Res<()> {
        go_on()?;
        let m = lstat(s).at(s)?;
        let t = m.file_type();
        if t.is_symlink() {
            let to = readlink(s).at(s)?;
            match std::os::unix::fs::symlink(py::to_os(&to), py::p(d)) {
                Ok(()) => self.made(d),
                Err(e) => {
                    // FAT32 and exFAT drives can't hold links: the file a link points to goes in its place, and a link
                    // to a folder or to nothing is left out, instead of the whole copy failing.
                    if !matches!(e.raw_os_error(), Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS)) || lexists(d) { return Err(e).at(d); }
                    self.left_out = true;
                    if isfile(s) { return self.file(s, d); }
                }
            }
            self.prog.tick(m.size(), false);
        } else if t.is_dir() {
            std::fs::create_dir(py::p(d)).at(d)?;
            self.made(d);
            for n in listdir(s).says(s)? { self.tree(&join(s, &n), &join(d, &n))?; }
            copystat(s, d);
        } else if t.is_file() {
            self.file(s, d)?;
        } else {
            self.left_out = true;             // sockets, pipes and devices aren't copied
        }
        Ok(())
    }
    /// The copy of s is complete.
    fn complete(&mut self, s: &str) {
        self.current = None;
        if self.moving { if self.left_out { self.kept.push(s.into()); } else { self.copied.push(Source::Item(s.into())); } }
    }
    /// s copied whole to the free name d.
    fn copy(&mut self, s: &str, d: &str) -> Res<()> {
        self.left_out = false;
        self.tree(s, d)?;
        self.complete(s);
        Ok(())
    }
    /// The originals of finished copies go, now that the copies are on the drive.
    fn settle(&mut self, dest: &str) -> Res<()> {
        let list = std::mem::take(&mut self.copied);
        if list.iter().any(|c| matches!(c, Source::Item(_))) {
            use std::os::fd::AsRawFd;
            let f = std::fs::File::open(py::p(dest)).at(dest)?;
            // SAFETY: a folder on the drive copied to, open.
            if unsafe { libc::syncfs(f.as_raw_fd()) } != 0 { return Err(std::io::Error::last_os_error().into()); }
        }
        for c in list {
            match c { Source::Item(s) => remove(&s).at(&s)?, Source::EmptyFolder(s) => { let _ = std::fs::remove_dir(py::p(&s)); } }
        }
        Ok(())
    }
    /// s to the free name d: a rename when moving on the same drive, else a copy.
    fn put(&mut self, s: &str, d: &str) -> Res<()> {
        self.prog.file = basename(s).to_string();
        if self.moving && same_device(s, dirname(d)) {
            let size = tree_size(s).0;
            match rename_new(s, d) {
                Ok(()) => { self.prog.tick(size, false); return Ok(()); }
                Err(e) if code(&e) == libc::EXDEV => {}
                Err(e) => return Err(e).at(d),
            }
        }
        self.copy(s, d)
    }
    /// s in place of d (Replace was chosen). d stays until s is there whole.
    fn replace(&mut self, s: &str, d: &str) -> Res<()> {
        let dir = dirname(d).to_string();
        if !realdir(s) && !realdir(d) {
            if self.moving && same_device(s, &dir) {
                self.prog.file = basename(s).to_string();
                match std::fs::rename(py::p(s), py::p(d)) {
                    Ok(()) => { self.prog.tick(tree_size(d).0, false); return Ok(()); }
                    Err(e) if code(&e) == libc::EXDEV => {}
                    Err(e) => return Err(e).at(d),
                }
            }
            let part = join(&dir, &format!(".{}.hearth-part", basename(d)));
            if lexists(&part) { remove(&part).at(&part)?; }
            self.left_out = false;
            self.tree(s, &part)?;
            if lexists(&part) { std::fs::rename(py::p(&part), py::p(d)).at(d)?; }     // (a link left out has no part)
            self.complete(s);
            return Ok(());
        }
        // A file where a folder was, or the other way round: the old one waits beside it until the new one is there.
        let old = unique(&join(&dir, &format!(".{}.hearth-old", basename(d))));
        rename_new(d, &old).at(d)?;
        let r = self.put(s, d);
        if r.is_err() {
            if let Some(c) = self.current.take() { let _ = remove(&c); }
            let _ = rename_new(&old, d);
            return r;
        }
        if lexists(d) { remove(&old).at(d) } else { rename_new(&old, d).at(d) }
    }
    /// The folder s into the folder d that's there: what's missing goes in, files that clash are replaced, folders
    /// that clash are merged the same way.
    fn merge(&mut self, s: &str, d: &str) -> Res<()> {
        for n in listdir(s).says(s)? {
            go_on()?;
            let (a, b) = (join(s, &n), join(d, &n));
            if !lexists(&b) { self.put(&a, &b)?; } else if realdir(&a) && realdir(&b) { self.merge(&a, &b)?; } else { self.replace(&a, &b)?; }
            if self.copied.len() >= 500 { self.settle(d)?; }
        }
        if self.moving { self.copied.push(Source::EmptyFolder(s.into())); }
        Ok(())
    }
}
pub fn same_device(a: &str, b: &str) -> bool { matches!((lstat(a), stat(b)), (Ok(a), Ok(b)) if a.dev() == b.dev()) }

/// What's already in dest with the name of something about to go there.
pub fn conflicts(srcs: &[String], dest: &str) -> Res {
    let d = norm(dest);
    let mut out = Vec::new();
    for s in srcs {
        let s = norm(s);
        if !lexists(&s) || realpath(dirname(&s)) == realpath(&d) { continue; }
        let t = join(&d, basename(&s));
        let (Some(a), Some(b)) = (entry(&s, basename(&s)), entry(&t, basename(&t))) else { continue };
        let g = |e: &J, k: &str| e.get(k).clone();
        out.push(obj! {"name" => g(&a, "name"), "src" => s, "target" => t, "srcDir" => g(&a, "dir"), "targetDir" => g(&b, "dir"),
            "srcSize" => g(&a, "size"), "targetSize" => g(&b, "size"), "srcMtime" => g(&a, "mtime"), "targetMtime" => g(&b, "mtime")});
    }
    Ok(obj! {"conflicts" => J::Arr(out), "dest" => d})
}

#[derive(PartialEq, Clone, Copy)]
enum How { Rename, Copy, Replace, Merge }
struct Plan { src: String, target: String, how: How, size: u64 }

fn one(job: &mut Job, x: &Plan, item: usize, dest: &str) -> Res<String> {
    go_on()?;
    job.prog.item = item;
    job.prog.file = basename(&x.src).to_string();
    let mut t = x.target.clone();
    match x.how {
        How::Replace => job.replace(&x.src, &t)?,
        How::Merge => job.merge(&x.src, &t)?,
        How::Rename | How::Copy => {
            let mut renaming = x.how == How::Rename;
            loop {
                t = unique(&t);
                if renaming {
                    match rename_new(&x.src, &t) {
                        Ok(()) => { job.prog.tick(x.size, true); break; }
                        Err(e) if code(&e) == libc::EEXIST && lexists(&t) => continue,
                        // The same drive mounted in two places can't be renamed across: copied then.
                        Err(e) if code(&e) == libc::EXDEV => renaming = false,
                        Err(e) => return Err(e).at(&x.src),
                    }
                }
                match job.copy(&x.src, &t) {
                    // The name was taken by something else this very moment: the next one.
                    Err(Bad::Os(libc::EEXIST, _)) if job.current.is_none() && lexists(&t) => continue,
                    r => { r?; break; }
                }
            }
        }
    }
    job.settle(dest)?;
    Ok(t)
}
/// Copies or moves srcs into the folder dest. decide: {name: replace|skip|rename} for names already there; the rest get
/// default ("rename" keeps both).
pub fn transfer(srcs: &[String], dest: &str, moving: bool, decide: &J, default: &str) -> Res {
    let d = writable(dest, true)?;
    if !isdir(&d) { return fail("The place to copy to has to be a folder"); }
    if !access(&d, libc::W_OK) { return fail(format!("You don't have permission to put things in {}", quoted(&d))); }
    let rd = realpath(&d);
    let (mut plan, mut skipped) = (Vec::new(), Vec::new());
    let mut need = 0;
    for s in srcs {
        let s = if moving { writable(s, false)? } else { norm(s) };
        if !lexists(&s) { return gone(&s); }
        if realdir(&s) && under(&rd, &realpath(&s)) { return fail("A folder can't go inside itself"); }
        let here = realpath(dirname(&s)) == rd;
        if moving && here { continue; }
        let mut t = join(&d, basename(&s));
        let near = same_device(&s, &d);
        let mut how = if moving && near { How::Rename } else { How::Copy };
        if lexists(&t) {
            match if here { "rename" } else { decide.get(basename(&s)).str().unwrap_or(default) } {
                "skip" => { skipped.push(s); continue; }
                "replace" => how = if realdir(&s) && realdir(&t) { How::Merge } else { How::Replace },
                _ => t = unique(&t),
            }
        }
        let size = tree_size(&s).0;
        if !(moving && near) { need += size; }
        plan.push(Plan { src: s, target: t, how, size });
    }
    if let (Some(free), _) = free_space(&d) {
        if need > free { return fail(format!("Not enough space: this needs {} and there is {} free", human(need), human(free))); }
    }
    let mut job = Job::new(plan.iter().map(|p| p.size).sum(), plan.len(), moving, on_media(&d));
    run::catch_stop();
    crate::switch::changing("It stopped partway. Nothing was thrown away: look in both folders, then try again");
    job.prog.tick(0, true);
    let mut finished: Vec<String> = Vec::new();
    for (i, x) in plan.iter().enumerate() {
        let e = match one(&mut job, x, i + 1, &d) { Ok(t) => { finished.push(t); continue; } Err(e) => e };
        let half = job.current.take();
        if let Some(c) = &half { let _ = remove(c); }
        let settled = job.settle(&d);          // what was copied whole before the stop is moved whole
        return match e {
            Bad::Cancelled => { settled?; Ok(obj! {"cancelled" => true, "items" => finished}) }
            Bad::Os(c, f) => fail(friendly(c, f.or(half).as_deref())),
            e => Err(e),
        };
    }
    job.prog.tick(0, true);
    let mut out = obj! {"ok" => true, "items" => finished, "skipped" => skipped, "bytes" => job.prog.total,
        "seconds" => (job.prog.start.elapsed().as_secs_f64() * 100.0).round() / 100.0};
    if !job.kept.is_empty() { out.set("kept", job.kept); }
    Ok(out)
}

/// Drag with Alt: a link to each item, never over anything.
pub fn links(srcs: &[String], dest: &str) -> Res {
    let d = writable(dest, false)?;
    if !isdir(&d) { return fail(format!("{} isn't a folder", quoted(&d))); }
    let mut made = Vec::new();
    for s in srcs {
        let s = norm(s);
        if !lexists(&s) { return gone(&s); }
        let t = unique(&join(&d, basename(&s)));
        std::os::unix::fs::symlink(py::p(&s), py::p(&t)).says(&t)?;
        made.push(t);
    }
    Ok(obj! {"ok" => true, "items" => made})
}

pub fn octal_mode(m: &str) -> Res<u32> {
    let m = m.trim();
    let m = m.strip_prefix("0o").or_else(|| m.strip_prefix("0O")).unwrap_or(m);
    match u32::from_str_radix(m, 8) { Ok(v) if v <= 0o7777 && !m.starts_with('+') => Ok(v), _ => fail("That isn't a permission number") }
}
pub fn chmod(s: &str, mode: &str) -> Res {
    let p = writable(s, true)?;
    let m = octal_mode(mode)?;
    if islink(&p) { return fail("A shortcut's permissions are the ones of what it points to"); }
    std::fs::set_permissions(py::p(&p), std::fs::Permissions::from_mode(m)).says(&p)?;
    Ok(obj! {"ok" => true, "mode" => stat(&p)?.mode() & 0o7777})
}
/// "Holiday #" → Holiday 1.jpg, Holiday 2.jpg… (### pads: 001). Endings stay.
pub fn batch_rename(pattern: &str, paths: &[String]) -> Res {
    let pattern = if pattern.contains('#') { pattern.to_string() } else { format!("{pattern} #") };
    let at = pattern.find('#').unwrap_or(0);
    let width = pattern[at..].bytes().take_while(|b| *b == b'#').count();
    let mut plan: Vec<(String, String)> = Vec::new();
    for (i, s) in paths.iter().enumerate() {
        let p = writable(s, false)?;
        if !lexists(&p) { return gone(&p); }
        let ext = if isdir(&p) { "" } else { splitext(basename(&p)).1 };
        let new = format!("{}{:0width$}{}{ext}", &pattern[..at], i + 1, &pattern[at + width..]);
        let to = join(dirname(&p), valid_name(&new)?);
        plan.push((p, to));
    }
    if let Some((_, d)) = plan.iter().find(|(_, d)| lexists(d) && !plan.iter().any(|(p, _)| p == d)) {
        return fail(format!("There's already something called {} there", quoted(d)));
    }
    // Through names of their own first, so "b → a, a → b" works. Any trouble puts every one back.
    let own = |p: &str, k: &str, n: usize| join(dirname(p), &format!(".hearth-rename-{}-{k}{n}", std::process::id()));
    let mut now: Vec<(String, String)> = Vec::new();        // (where it is, where it was)
    let mut go = || -> std::io::Result<()> {
        for (n, (p, _)) in plan.iter().enumerate() { let t = own(p, "", n); rename_new(p, &t)?; now.push((t, p.clone())); }
        for (n, (_, d)) in plan.iter().enumerate() { rename_new(&now[n].0, d)?; now[n].0 = d.clone(); }
        Ok(())
    };
    if let Err(e) = go() {
        for (n, x) in now.iter_mut().enumerate() { let t = own(&x.1, "b", n); if rename_new(&x.0, &t).is_ok() { x.0 = t; } }
        for (t, p) in &now { let _ = rename_new(t, p); }
        return fail(friendly(code(&e), None));
    }
    Ok(obj! {"ok" => true, "paths" => plan.into_iter().map(|p| p.1).collect::<Vec<_>>()})
}
pub fn from_template(t: &str, folder: &str, name: Option<&str>) -> Res {
    let src = full(t);
    if !isfile(&src) { return fail("That template isn't there any more"); }
    let d = writable(folder, true)?;
    let name = valid_name(name.filter(|n| !n.is_empty()).unwrap_or(basename(&src)).trim())?;
    let target = loop {
        let t = writable(&unique(&join(&d, name)), false)?;
        let mut i = std::fs::File::open(py::p(&src)).says(&t)?;
        match std::fs::OpenOptions::new().write(true).create_new(true).open(py::p(&t)) {
            Ok(mut o) => {
                if let Err(e) = std::io::copy(&mut i, &mut o) { let _ = std::fs::remove_file(py::p(&t)); return Err(e).says(&t); }
                break t;
            }
            Err(e) if code(&e) == libc::EEXIST => continue,
            Err(e) => return Err(e).says(&t),
        }
    };
    Ok(obj! {"ok" => true, "path" => target})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp() -> (tempfile::TempDir, String) { let d = tempfile::tempdir().unwrap(); let r = realpath(&py::from_os(d.path().as_os_str())); (d, r) }
    fn put(p: &str, t: &str) { fs::create_dir_all(py::p(dirname(p))).unwrap(); fs::write(py::p(p), t).unwrap(); }
    fn get(p: &str) -> String { fs::read_to_string(py::p(p)).unwrap_or_else(|e| format!("({e})")) }

    #[test]
    fn a_name_that_appears_meanwhile_is_not_deleted_by_the_clean_up() {
        let (_d, r) = tmp();
        put(&format!("{r}/a"), "new");
        put(&format!("{r}/d/a"), "theirs");
        let mut j = Job::new(0, 1, false, false);
        assert!(matches!(j.copy(&format!("{r}/a"), &format!("{r}/d/a")), Err(Bad::Os(libc::EEXIST, _))));
        assert!(j.current.is_none());
        assert_eq!(get(&format!("{r}/d/a")), "theirs");
    }

    #[test]
    fn a_file_for_a_folder_that_fails_leaves_the_folder() {
        let (_d, r) = tmp();
        put(&format!("{r}/d/x/inside"), "keep me");
        let mut j = Job::new(0, 1, false, false);
        assert!(j.replace(&format!("{r}/not-there"), &format!("{r}/d/x")).is_err());
        assert_eq!(get(&format!("{r}/d/x/inside")), "keep me");
        assert_eq!(listdir(&format!("{r}/d")).unwrap(), ["x"]);
    }

    #[test]
    fn a_move_that_couldnt_copy_everything_keeps_the_original() {
        let (_d, r) = tmp();
        put(&format!("{r}/s/a"), "a");
        let c = py::cstr(&format!("{r}/s/pipe")).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let mut j = Job::new(0, 1, true, false);
        j.copy(&format!("{r}/s"), &format!("{r}/d")).unwrap();
        j.settle(&r).unwrap();
        assert_eq!(get(&format!("{r}/d/a")), "a");
        assert_eq!(get(&format!("{r}/s/a")), "a");
        assert_eq!(j.kept, [format!("{r}/s")]);
        let mut j = Job::new(0, 1, true, false);
        put(&format!("{r}/t/a"), "a");
        j.copy(&format!("{r}/t"), &format!("{r}/e")).unwrap();
        assert!(lexists(&format!("{r}/t")), "not before it's on the drive");
        j.settle(&r).unwrap();
        assert!(!lexists(&format!("{r}/t")));
    }

    #[test]
    fn deleting_never_goes_through_a_link() {
        let (_d, r) = tmp();
        put(&format!("{r}/real/f"), "keep");
        put(&format!("{r}/x/ro/f"), "");
        std::os::unix::fs::symlink(format!("{r}/real"), format!("{r}/x/link")).unwrap();
        fs::set_permissions(format!("{r}/x/ro"), fs::Permissions::from_mode(0o500)).unwrap();
        remove(&format!("{r}/x")).unwrap();
        assert!(!lexists(&format!("{r}/x")));
        assert_eq!(get(&format!("{r}/real/f")), "keep");
    }

    #[test]
    fn free_names() {
        let (_d, r) = tmp();
        for n in ["a.txt", "a (2).txt", ".conf", "b (7).x", "(3)"] { put(&format!("{r}/{n}"), ""); }
        fs::create_dir(format!("{r}/v1.5")).unwrap();
        for (n, w) in [("a.txt", "a (3).txt"), (".conf", ".conf (2)"), ("b (7).x", "b (8).x"), ("v1.5", "v1.5 (2)"), ("new", "new"), ("(3)", "(3) (2)")] {
            assert_eq!(unique(&format!("{r}/{n}")), format!("{r}/{w}"));
        }
    }

    #[test]
    fn swapping_names_and_putting_back() {
        let (_d, r) = tmp();
        put(&format!("{r}/x 1"), "one");
        put(&format!("{r}/x 2"), "two");
        batch_rename("x #", &[format!("{r}/x 2"), format!("{r}/x 1")]).unwrap();
        assert_eq!((get(&format!("{r}/x 1")), get(&format!("{r}/x 2"))), ("two".into(), "one".into()));
        assert!(batch_rename("y #", &[format!("{r}/x 1"), format!("{r}/x 1")]).is_err());
        assert_eq!(get(&format!("{r}/x 1")), "two");
        assert_eq!(listdir(&r).unwrap().len(), 2);
    }
}
