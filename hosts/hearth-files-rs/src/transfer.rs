//! copy, move, conflicts and link (hearth-files' transfer()): the same plan, the same "progress: {json}" lines while
//! working, the same final answer. Replace merges folders; a half-copied item is removed when it's stopped (SIGTERM,
//! the Cancel button), and the answer is then {"cancelled": true, ...}.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::files::{self, Fail};

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

const CHUNK: usize = 4 * 1024 * 1024;

pub struct Progress {
    total: u64,
    items: usize,
    done: u64,
    start: Instant,
    last: Instant,
    last_done: u64,
    speed: f64,
    pub file: String,
    pub item: usize,
    slow: f64,
}

impl Progress {
    fn new(total: u64, items: usize) -> Progress {
        let now = Instant::now();
        let slow = std::env::var("HEARTH_FILES_SLOW").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        Progress { total, items, done: 0, start: now, last: now, last_done: 0, speed: 0.0, file: String::new(), item: 0, slow }
    }

    fn tick(&mut self, n: u64, force: bool) -> Result<(), Stop> {
        self.done += n;
        if self.slow > 0.0 {
            std::thread::sleep(std::time::Duration::from_secs_f64(self.slow));
        }
        let now = Instant::now();
        let since = now.duration_since(self.last).as_secs_f64();
        if force || since >= 0.25 {
            let inst = (self.done - self.last_done) as f64 / since.max(1e-3);
            self.speed = if self.speed == 0.0 { inst } else { self.speed * 0.6 + inst * 0.4 };
            self.last = now;
            self.last_done = self.done;
            println!("progress: {}", json!({"done": self.done, "total": self.total, "speed": self.speed as u64, "file": self.file, "item": self.item, "items": self.items}));
            let _ = std::io::stdout().flush();
        }
        if STOP.load(Ordering::SeqCst) { Err(Stop::Cancelled) } else { Ok(()) }
    }
}

pub enum Stop {
    Cancelled,
    Io(std::io::Error, String),
    Fail(String),
}

impl From<std::io::Error> for Stop {
    fn from(e: std::io::Error) -> Stop {
        Stop::Io(e, String::new())
    }
}

fn lst(p: &str) -> Option<std::fs::Metadata> {
    std::fs::symlink_metadata(p).ok()
}

fn real_dir(p: &str) -> bool {
    lst(p).is_some_and(|m| m.is_dir())
}

pub fn same_device(a: &str, b: &str) -> bool {
    matches!((std::fs::symlink_metadata(a), std::fs::metadata(b)), (Ok(x), Ok(y)) if x.dev() == y.dev())
}

/// (bytes, files, folders) under p, links not followed.
pub fn tree_size(p: &str) -> (u64, u64, u64) {
    let Some(m) = lst(p) else { return (0, 0, 0) };
    if !m.is_dir() {
        return (m.len(), 1, 0);
    }
    let (mut size, mut files, mut folders) = (0, 0, 0);
    let mut stack = vec![p.to_string()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let path = e.path().to_string_lossy().to_string();
            let Some(m) = lst(&path) else { continue };
            if m.is_dir() {
                folders += 1;
                stack.push(path);
            } else {
                size += m.len();
                files += 1;
            }
        }
    }
    (size, files, folders)
}

fn copystat(src: &str, dst: &str, follow: bool) {
    let m = if follow { std::fs::metadata(src) } else { std::fs::symlink_metadata(src) };
    let Ok(m) = m else { return };
    let _ = std::fs::set_permissions(dst, m.permissions());
    let t = |s: i64, ns: i64| libc::timespec { tv_sec: s as libc::time_t, tv_nsec: ns as _ };
    let times = [t(m.atime(), m.atime_nsec()), t(m.mtime(), m.mtime_nsec())];
    if let Ok(c) = std::ffi::CString::new(dst) {
        unsafe {
            libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW });
        }
    }
}

fn copy_file(src: &str, dst: &str, prog: &mut Progress, sync: bool) -> Result<(), Stop> {
    prog.file = files::basename_of(src);
    let mut fi = std::fs::File::open(src).map_err(|e| Stop::Io(e, src.into()))?;
    let mut fo = std::fs::OpenOptions::new().write(true).create_new(true).open(dst).map_err(|e| Stop::Io(e, dst.into()))?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = fi.read(&mut buf).map_err(|e| Stop::Io(e, src.into()))?;
        if n == 0 {
            break;
        }
        fo.write_all(&buf[..n]).map_err(|e| Stop::Io(e, dst.into()))?;
        prog.tick(n as u64, false)?;
    }
    if sync {
        fo.flush()?;
        fo.sync_all()?;
    }
    drop(fo);
    copystat(src, dst, true);
    Ok(())
}

fn copy_tree(src: &str, dst: &str, prog: &mut Progress, sync: bool) -> Result<(), Stop> {
    let m = std::fs::symlink_metadata(src).map_err(|e| Stop::Io(e, src.into()))?;
    let ft = m.file_type();
    if ft.is_symlink() {
        let target = std::fs::read_link(src)?;
        if let Err(e) = std::os::unix::fs::symlink(&target, dst) {
            // FAT32 and exFAT (most USB sticks) can't hold links: the file it points to is copied instead, a link to
            // a folder (or to nothing) left out
            let code = e.raw_os_error();
            if !matches!(code, Some(libc::EPERM) | Some(libc::EOPNOTSUPP) | Some(libc::ENOSYS)) || lst(dst).is_some() {
                return Err(Stop::Io(e, dst.into()));
            }
            if std::path::Path::new(src).is_file() {
                return copy_file(src, dst, prog, sync);
            }
        }
        prog.tick(m.len(), false)?;
    } else if ft.is_dir() {
        std::fs::create_dir(dst).map_err(|e| Stop::Io(e, dst.into()))?;
        let names: Vec<String> = std::fs::read_dir(src).map_err(|e| Stop::Fail(files::friendly_of(&e, Some(src))))?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        for n in names {
            copy_tree(&files::join_of(src, &n), &files::join_of(dst, &n), prog, sync)?;
        }
        copystat(src, dst, false);
    } else if ft.is_file() {
        copy_file(src, dst, prog, sync)?;
    }
    Ok(())
}

struct State {
    current: Option<String>,
}

fn put_item(s: &str, d: &str, prog: &mut Progress, sync: bool, mv: bool, st: &mut State) -> Result<(), Stop> {
    prog.file = files::basename_of(s);
    if mv && same_device(s, &files::dirname_of(d)) {
        let size = tree_size(s).0;
        match std::fs::rename(s, d) {
            Ok(()) => return prog.tick(size, false),
            Err(e) if e.raw_os_error() != Some(libc::EXDEV) => return Err(Stop::Io(e, s.into())),
            Err(_) => {}
        }
    }
    st.current = Some(d.into());
    copy_tree(s, d, prog, sync)?;
    st.current = None;
    if mv {
        files::remove_of(s)?;
    }
    Ok(())
}

fn replace_item(s: &str, d: &str, prog: &mut Progress, sync: bool, mv: bool, st: &mut State) -> Result<(), Stop> {
    if !real_dir(s) && !real_dir(d) {
        // written beside it first and swapped in at the end: stopping halfway leaves the old one
        let part = files::join_of(&files::dirname_of(d), &format!(".{}.hearth-part", files::basename_of(d)));
        if lst(&part).is_some() {
            files::remove_of(&part)?;
        }
        if mv && same_device(s, &files::dirname_of(d)) {
            prog.file = files::basename_of(s);
            std::fs::rename(s, d)?;
            return prog.tick(tree_size(d).0, false);
        }
        st.current = Some(part.clone());
        copy_tree(s, &part, prog, sync)?;
        std::fs::rename(&part, d)?;
        st.current = None;
        if mv {
            files::remove_of(s)?;
        }
        return Ok(());
    }
    files::remove_of(d)?;
    put_item(s, d, prog, sync, mv, st)
}

fn merge_tree(src: &str, dst: &str, prog: &mut Progress, sync: bool, mv: bool, st: &mut State) -> Result<(), Stop> {
    let names: Vec<String> = std::fs::read_dir(src).map_err(|e| Stop::Fail(files::friendly_of(&e, Some(src))))?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    for n in names {
        let (s, d) = (files::join_of(src, &n), files::join_of(dst, &n));
        if lst(&d).is_some() {
            if real_dir(&s) && real_dir(&d) {
                merge_tree(&s, &d, prog, sync, mv, st)?;
            } else {
                replace_item(&s, &d, prog, sync, mv, st)?;
            }
            continue;
        }
        put_item(&s, &d, prog, sync, mv, st)?;
    }
    if mv {
        let _ = std::fs::remove_dir(src);
    }
    Ok(())
}

pub fn human(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["bytes", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 || unit == "TB" {
            return if unit == "bytes" { format!("{} {unit}", v as u64) } else { format!("{v:.1} {unit}") };
        }
        v /= 1024.0;
    }
    unreachable!()
}

pub fn conflicts(srcs: &[String], dest: &str) -> Result<Value, Fail> {
    let d = files::norm_of(dest);
    let mut out = Vec::new();
    for s in srcs {
        let src = files::norm_of(s);
        if lst(&src).is_none() || files::realpath_of(&files::dirname_of(&src)) == files::realpath_of(&d) {
            continue;
        }
        let target = files::join_of(&d, &files::basename_of(&src));
        if lst(&target).is_none() {
            continue;
        }
        let (Some(a), Some(b)) = (files::entry_of(&src), files::entry_of(&target)) else { continue };
        out.push(json!({"name": a["name"], "src": src, "target": target, "srcDir": a["dir"], "targetDir": b["dir"],
            "srcSize": a["size"], "targetSize": b["size"], "srcMtime": a["mtime"], "targetMtime": b["mtime"]}));
    }
    Ok(json!({"conflicts": out, "dest": d}))
}

pub fn links(srcs: &[String], dest: &str) -> Result<Value, Fail> {
    let d = files::check_writable_of(dest, false)?;
    if !std::path::Path::new(&d).is_dir() {
        return Err(Fail::Say(format!("“{}” isn't a folder", files::basename_of(&d))));
    }
    let mut made = Vec::new();
    for s in srcs {
        let src = files::norm_of(s);
        if lst(&src).is_none() {
            return Err(Fail::Say(format!("“{}” isn't there any more", files::basename_of(&src))));
        }
        let target = files::unique_of(&files::join_of(&d, &files::basename_of(&src)));
        std::os::unix::fs::symlink(&src, &target).map_err(|e| Fail::Say(files::friendly_of(&e, Some(&target))))?;
        made.push(target);
    }
    Ok(json!({"ok": true, "items": made}))
}

/// copy|move SRC... DEST [--decide JSON] [--default rename|replace|skip]
pub fn command(rest: &[String], mv: bool) -> Result<Value, Fail> {
    let (mut decide, mut default, mut plain) = (serde_json::Map::new(), "rename".to_string(), Vec::new());
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == "--decide" && i + 1 < rest.len() {
            decide = match serde_json::from_str::<Value>(&rest[i + 1]) {
                Ok(Value::Object(m)) => m,
                Ok(_) => serde_json::Map::new(),
                Err(_) => return Err(Fail::Say("--decide takes JSON".into())),
            };
            i += 2;
        } else if rest[i] == "--default" && i + 1 < rest.len() && ["rename", "replace", "skip"].contains(&rest[i + 1].as_str()) {
            default = rest[i + 1].clone();
            i += 2;
        } else {
            plain.push(rest[i].clone());
            i += 1;
        }
    }
    if plain.len() < 2 {
        return Err(Fail::Usage);
    }
    let (srcs, dest) = plain.split_at(plain.len() - 1);
    transfer(srcs, &dest[0], mv, &decide, &default)
}

fn transfer(srcs: &[String], dest: &str, mv: bool, decide: &serde_json::Map<String, Value>, default: &str) -> Result<Value, Fail> {
    let d = files::check_writable_of(dest, true)?;
    if !std::path::Path::new(&d).is_dir() {
        return Err(Fail::Say("The place to copy to has to be a folder".into()));
    }
    let c = std::ffi::CString::new(d.clone()).unwrap_or_default();
    if unsafe { libc::access(c.as_ptr(), libc::W_OK) } != 0 {
        return Err(Fail::Say(format!("You don't have permission to put things in “{}”", files::basename_of(&d))));
    }
    // [src, target, how, bytes]: how is rename | copy | replace | merge
    let mut plan: Vec<(String, String, &str, u64)> = Vec::new();
    let mut skipped = Vec::new();
    for s in srcs {
        let src = if mv { files::check_writable_of(s, false)? } else { files::norm_of(s) };
        if lst(&src).is_none() {
            return Err(Fail::Say(format!("“{}” isn't there any more", files::basename_of(&src))));
        }
        let (rs, rd) = (files::realpath_of(&src), files::realpath_of(&d));
        if real_dir(&src) && files::under_of(&rd, &rs) {
            return Err(Fail::Say("A folder can't go inside itself".into()));
        }
        let here = files::realpath_of(&files::dirname_of(&src)) == rd;
        if mv && here {
            continue;
        }
        let mut target = files::join_of(&d, &files::basename_of(&src));
        let mut how = if mv && same_device(&src, &d) { "rename" } else { "copy" };
        if lst(&target).is_some() {
            let choice = if here { "rename".to_string() } else { decide.get(&files::basename_of(&src)).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| default.to_string()) };
            if choice == "skip" {
                skipped.push(src);
                continue;
            }
            if choice == "replace" {
                how = if real_dir(&src) && real_dir(&target) { "merge" } else { "replace" };
            } else {
                target = files::unique_of(&target);
            }
        }
        let size = tree_size(&src).0;
        plan.push((src, target, how, size));
    }
    let need: u64 = if mv { plan.iter().filter(|p| !same_device(&p.0, &d)).map(|p| p.3).sum() } else { plan.iter().filter(|p| p.2 != "rename").map(|p| p.3).sum() };
    if let Some(free) = files::free_of(&d) {
        if need > free {
            return Err(Fail::Say(format!("Not enough space: this needs {} and there is {} free", human(need), human(free))));
        }
    }
    let mut prog = Progress::new(plan.iter().map(|p| p.3).sum(), plan.len());
    let sync = files::media_bases_of().iter().any(|b| files::under_of(&files::realpath_of(&d), &files::realpath_of(b)));
    let mut finished: Vec<String> = Vec::new();
    let mut st = State { current: None };
    unsafe {
        libc::signal(libc::SIGTERM, on_stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }
    let r: Result<(), Stop> = (|| {
        prog.tick(0, true)?;
        for (i, item) in plan.iter_mut().enumerate() {
            let (src, size) = (item.0.clone(), item.3);
            prog.item = i + 1;
            prog.file = files::basename_of(&src);
            let mut how = item.2;
            if how == "rename" {
                if lst(&item.1).is_some() {
                    item.1 = files::unique_of(&item.1);
                }
                match std::fs::rename(&src, &item.1) {
                    Ok(()) => {
                        prog.tick(size, true)?;
                        finished.push(item.1.clone());
                        continue;
                    }
                    // the same drive mounted in two places: copied instead
                    Err(e) if e.raw_os_error() == Some(libc::EXDEV) => how = "copy",
                    Err(e) => return Err(Stop::Io(e, src)),
                }
            }
            match how {
                "copy" => {
                    if lst(&item.1).is_some() {
                        item.1 = files::unique_of(&item.1);
                    }
                    st.current = Some(item.1.clone());
                    copy_tree(&src, &item.1, &mut prog, sync)?;
                    st.current = None;
                    if mv {
                        files::remove_of(&src)?;
                    }
                }
                "replace" => replace_item(&src, &item.1.clone(), &mut prog, sync, mv, &mut st)?,
                _ => merge_tree(&src, &item.1.clone(), &mut prog, sync, mv, &mut st)?,
            }
            finished.push(item.1.clone());
        }
        prog.tick(0, true)
    })();
    unsafe {
        libc::signal(libc::SIGTERM, libc::SIG_DFL);
        libc::signal(libc::SIGINT, libc::SIG_DFL);
    }
    let tidy = |st: &State| {
        if let Some(cur) = &st.current {
            if lst(cur).is_some() {
                let _ = files::remove_of(cur);
            }
        }
    };
    match r {
        Ok(()) => Ok(json!({"ok": true, "items": finished, "skipped": skipped, "bytes": prog.total,
            "seconds": (prog.start.elapsed().as_secs_f64() * 100.0).round() / 100.0})),
        Err(Stop::Cancelled) => {
            tidy(&st);
            Ok(json!({"cancelled": true, "items": finished}))
        }
        Err(Stop::Io(e, p)) => {
            tidy(&st);
            let p = if p.is_empty() { st.current.clone().unwrap_or_default() } else { p };
            Err(Fail::Say(files::friendly_of(&e, Some(&p))))
        }
        Err(Stop::Fail(s)) => {
            tidy(&st);
            Err(Fail::Say(s))
        }
    }
}

/// watch PATH: "changed" when the folder's contents change (once things are quiet for a moment, or every second in
/// a busy burst), "gone" when it's deleted or moved. Ends when the window that started it goes.
pub fn watch(path: &str, once: bool) -> Result<Value, Fail> {
    let p = files::abspath_of(path);
    let say = |w: &str| {
        println!("{w}");
        let _ = std::io::stdout().flush();
    };
    if !std::path::Path::new(&p).is_dir() {
        say("gone");
        std::process::exit(0);
    }
    let ppid = unsafe { libc::getppid() };
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    let c = std::ffi::CString::new(p.clone()).unwrap_or_default();
    let mask = libc::IN_ATTRIB | libc::IN_CLOSE_WRITE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_DELETE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
    if fd < 0 || unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask) } < 0 {
        return Err(Fail::Say("This folder can't be watched".into()));
    }
    let (mut pending, mut last_out, mut burst): (Option<Instant>, Option<Instant>, u32) = (None, None, 0);
    let mut buf = vec![0u8; 65536];
    while unsafe { libc::getppid() } == ppid {
        let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let ready = unsafe { libc::poll(&mut pfd, 1, if pending.is_none() { 1000 } else { 100 }) } > 0;
        let now = Instant::now();
        if ready {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            let mut i = 0usize;
            while n > 0 && i + 16 <= n as usize {
                let mask = u32::from_ne_bytes(buf[i + 4..i + 8].try_into().unwrap());
                let len = u32::from_ne_bytes(buf[i + 12..i + 16].try_into().unwrap()) as usize;
                i += 16 + len;
                if mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0 {
                    say("gone");
                    std::process::exit(0);
                }
            }
            pending.get_or_insert(now);
            burst += 1;
        }
        let quiet = if burst > 20 { 1.0 } else { 0.4 };
        if let Some(since) = pending {
            let waited = last_out.map(|l| now.duration_since(l).as_secs_f64()).unwrap_or(f64::MAX);
            if (!ready || now.duration_since(since).as_secs_f64() >= quiet) && waited >= quiet {
                say("changed");
                if once {
                    std::process::exit(0);
                }
                pending = None;
                last_out = Some(now);
                burst = 0;
            }
        }
    }
    std::process::exit(0);
}
