//! What Hearth Files shows about things (lists, details, sizes, checksums), its settings, the bookmarks, templates, and
//! the watch that keeps an open folder up to date.
use super::base::*;
use super::{desktop, ops, trash};
use crate::obj;
use crate::py::{self, json::{self, J}, path::*, run};
use crate::settings_io as hs;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, Instant};

pub fn list(path: &str, hidden: bool) -> Res {
    let mut p = if path.is_empty() { home() } else { full(path) };
    let mut select = None;
    if lexists(&p) && !isdir(&p) { select = Some(basename(&p).to_string()); p = dirname(&p).to_string(); }
    if !isdir(&p) { return fail("This folder isn't there any more"); }
    let names = match listdir(&p) {
        Ok(n) => n,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return fail("You don't have permission to open this folder"),
        Err(e) => return fail(friendly(code(&e), Some(&p))),
    };
    let in_trash = realpath(&p) == realpath(&join(&trash::home_trash(), "files"));
    let app = |e: &J| e.get("name").s().to_lowercase().ends_with(".appimage") && !e.get("dir").truthy();
    let mut out = Vec::new();
    for n in names {
        if !hidden && n.starts_with('.') && select.as_ref() != Some(&n) { continue; }
        let f = join(&p, &n);
        let Some(mut e) = entry(&f, &n) else { continue };
        if in_trash {
            let (info, top) = trash::info_for(&f);
            let (orig, when) = trash::read_info(&info, top.as_deref());
            e.set("origPath", orig);
            e.set("deleted", when);
        }
        out.push(e);
    }
    if out.iter().any(app) {
        let menu = super::appimage::menu_entries();
        for e in out.iter_mut().filter(|e| app(e)) {
            let real = realpath(e.get("path").s());
            e.set("appimage", true);
            e.set("inMenu", menu.iter().any(|m| m.0 == real));
        }
    }
    let (free, total) = free_space(&p);
    let mut r = obj! {"path" => &p, "name" => if p == "/" { "/" } else { basename(&p) }, "parent" => (p != "/").then(|| dirname(&p)), "writable" => allowed(&p) && access(&p, libc::W_OK),
        "trash" => in_trash, "entries" => J::Arr(out), "free" => free, "total" => total};
    if let Some(s) = select { r.set("select", s); }
    if !under(&p, &gvfs_root()) && isfile(&join(&p, ".briefcase.json")) { r.set("briefcase", briefcase_look(&p)); }
    Ok(r)
}

fn owner(uid: u32) -> String { user_of(uid).map(|u| u.0).unwrap_or_else(|| uid.to_string()) }
fn trash_facts(p: &str, o: &mut J) {
    let (info, top) = trash::info_for(p);
    let (orig, when) = trash::read_info(&info, top.as_deref());
    o.set("origPath", orig);
    o.set("deleted", when);
}
pub fn info(path: &str) -> Res {
    let p = full(path);
    let l = lstat(&p).says(&p)?;
    let link = l.file_type().is_symlink();
    let st = stat(&p).unwrap_or(l);
    let dir = st.is_dir();
    let (size, files, folders) = if dir && !link { ops::tree_size(&p) } else { (st.size(), 1, 0) };
    let (free, total) = free_space(if dir { &p } else { dirname(&p) });
    let mut o = obj! {"name" => if p == "/" { "/" } else { basename(&p) }, "path" => &p, "parent" => dirname(&p), "dir" => dir, "isLink" => link, "size" => size, "files" => files, "folders" => folders,
        "mtime" => st.mtime(), "atime" => st.atime(), "ctime" => st.ctime(), "mime" => sniff_mime(&p), "mode" => filemode(st.mode()), "owner" => owner(st.uid()),
        "writable" => allowed(&p) && access(dirname(&p), libc::W_OK), "free" => free, "total" => total};
    if link { o.set("target", readlink(&p).unwrap_or_default()); }
    if trash::in_trash(&p) { trash_facts(&p, &mut o); }
    Ok(o)
}
/// The plain-words name of a type ("PNG image") from the shared MIME database, or "".
fn mime_comment(mime: &str) -> String {
    if !mime.contains('/') || mime.contains("..") { return String::new(); }
    for d in desktop::data_dirs() {
        let Ok(b) = std::fs::read(py::p(&joins(&d, &["mime", &format!("{mime}.xml")]))) else { continue };
        let t = py::lossy(&b);
        if let Some(c) = t.split_once("<comment>").and_then(|x| x.1.split_once("</comment>")) { return c.0.trim().into(); }
    }
    String::new()
}
/// (theme icon name, what to use without it) for a type.
fn icon_names(mime: &str, dir: bool) -> (String, &'static str) {
    if dir { return ("folder".into(), "inode-directory"); }
    let has = |w: &[&str]| w.iter().any(|x| mime.contains(x));
    let g = match mime.split('/').next().unwrap_or("") {
        _ if !mime.contains('/') => "text-x-generic",
        "image" => "image-x-generic", "video" => "video-x-generic", "audio" => "audio-x-generic", "text" => "text-x-generic", "font" => "font-x-generic",
        _ if has(&["zip", "x-7z", "rar", "x-tar", "gzip", "x-xz", "zstd", "bzip", "compressed"]) => "package-x-generic",
        _ if has(&["executable", "x-msi", "appimage", "x-shellscript"]) => "application-x-executable",
        _ if has(&["pdf", "document", "msword", "opendocument", "epub"]) => "x-office-document",
        _ => "text-x-generic",
    };
    (mime.replace('/', "-"), g)
}
/// When the file was made, if the drive keeps that.
fn birth_time(p: &str) -> Option<i64> { std::fs::metadata(py::p(p)).ok()?; lstat(p).ok()?.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64).filter(|t| *t > 0) }
/// (width, height) from a picture's header (PNG, GIF, JPEG, BMP, WebP). No decoding.
pub fn image_size(p: &str) -> Option<(i64, i64)> {
    use std::io::{Read, Seek, SeekFrom};
    let h = desktop::head(p, 64);
    let le = |a: usize, n: usize| h.get(a..a + n).map(|b| b.iter().rev().fold(0i64, |v, x| v << 8 | *x as i64));
    let be = |a: usize| h.get(a..a + 4).map(|b| b.iter().fold(0i64, |v, x| v << 8 | *x as i64));
    if h.starts_with(b"\x89PNG\r\n\x1a\n") && h.get(12..16) == Some(b"IHDR") { return Some((be(16)?, be(20)?)); }
    if h.starts_with(b"GIF87a") || h.starts_with(b"GIF89a") { return Some((le(6, 2)?, le(8, 2)?)); }
    if h.starts_with(b"BM") && h.len() >= 26 { return Some((le(18, 4)? as i32 as i64, (le(22, 4)? as i32 as i64).abs())); }
    if h.starts_with(b"RIFF") && h.get(8..12) == Some(b"WEBP") {
        return match h.get(12..16)? {
            b"VP8X" => Some((1 + le(24, 3)?, 1 + le(27, 3)?)),
            b"VP8 " => Some((le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff)),
            b"VP8L" => { let b = le(21, 4)?; Some((1 + (b & 0x3fff), 1 + (b >> 14 & 0x3fff))) }
            _ => None,
        };
    }
    if !h.starts_with(b"\xff\xd8") { return None; }
    let mut f = std::io::BufReader::new(std::fs::File::open(py::p(p)).ok()?);
    f.seek(SeekFrom::Start(2)).ok()?;
    loop {
        let mut m = [0u8; 2];
        f.read_exact(&mut m).ok()?;
        if m[0] != 0xff { return None; }
        if matches!(m[1], 0xd8 | 0x01 | 0xd0..=0xd7) { continue; }
        let mut n = [0u8; 2];
        f.read_exact(&mut n).ok()?;
        let n = u16::from_be_bytes(n) as i64;
        if matches!(m[1], 0xc0..=0xcf) && !matches!(m[1], 0xc4 | 0xc8 | 0xcc) {
            let mut s = [0u8; 5];
            f.read_exact(&mut s).ok()?;
            return Some((u16::from_be_bytes([s[3], s[4]]) as i64, u16::from_be_bytes([s[1], s[2]]) as i64));
        }
        if n < 2 { return None; }
        f.seek_relative(n - 2).ok()?;
    }
}
fn duration(p: &str) -> Option<f64> {
    if !run::has("ffprobe") { return None; }
    let r = run::run(&["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", "--", p], 4.0).ok()?;
    r.out.trim().lines().next()?.trim().parse::<f64>().ok().filter(|v| *v > 0.0 && v.is_finite()).map(|v| (v * 100.0).round() / 100.0)
}
/// What the Properties window shows about one item, or a summary of several.
pub fn props(paths: &[String]) -> Res {
    if paths.len() == 1 { return props_one(&paths[0]); }
    let mut items = Vec::new();
    for s in paths {
        let p = full(s);
        if let Some(e) = entry(&p, basename(&p)) { items.push(obj! {"name" => e.get("name").clone(), "path" => p, "dir" => e.get("dir").clone(), "mime" => e.get("mime").clone(), "size" => e.get("size").clone()}); }
    }
    let Some(first) = items.first().map(|i| i.get("path").s().to_string()) else { return fail("These aren't there any more") };
    let same = |f: &dyn Fn(&J) -> String| { let a = f(&items[0]); items.iter().all(|i| f(i) == a).then_some(a) };
    let parent = same(&|i| dirname(i.get("path").s()).to_string());
    let mime = same(&|i| i.get("mime").s().to_string()).unwrap_or_default();
    let dirs = items.iter().filter(|i| i.get("dir").truthy()).count();
    let (free, total) = free_space(&first);
    Ok(obj! {"multi" => true, "count" => items.len(), "files" => items.len() - dirs, "folders" => dirs, "items" => J::Arr(items), "parent" => parent,
        "desc" => mime_comment(&mime), "mime" => mime, "free" => free, "total" => total})
}
fn props_one(path: &str) -> Res {
    let p = full(path);
    let l = lstat(&p).says(&p)?;
    let link = l.file_type().is_symlink();
    let disk = l.blocks() * 512;
    let target = stat(&p);
    let broken = link && target.is_err();
    let st = target.unwrap_or(l);
    let dir = st.is_dir();
    let mime = if broken { "inode/symlink".to_string() } else { sniff_mime(&p) };
    let (icon, generic) = icon_names(&mime, dir);
    let at = if dir { p.clone() } else { dirname(&p).to_string() };
    let mp = trash::mount_point(&at);
    let (dev, fs) = mounts().into_iter().find(|m| m.0 == mp).map(|m| (m.1, m.2)).unwrap_or_default();
    let (free, total) = free_space(&at);
    let up = if dirname(&p).is_empty() { "/" } else { dirname(&p) };
    let ok = allowed(&p);
    let trashed = trash::in_trash(&p);
    let mut o = obj! {"name" => if p == "/" { "/" } else { basename(&p) }, "path" => &p, "parent" => dirname(&p), "dir" => dir, "isLink" => link, "broken" => broken, "mime" => &mime, "desc" => mime_comment(&mime),
        "icon" => icon, "iconFallback" => generic, "size" => if dir { 0 } else { st.size() }, "disk" => if dir { 0 } else { disk }, "mtime" => st.mtime(), "atime" => st.atime(), "ctime" => st.ctime(),
        "btime" => birth_time(&p), "owner" => owner(st.uid()), "group" => group_name(st.gid()), "uid" => st.uid(), "gid" => st.gid(), "mode" => st.mode() & 0o7777, "modeText" => filemode(st.mode()),
        "mine" => (uid() == 0 || uid() == st.uid()) && ok && !link, "canRename" => ok && access(up, libc::W_OK) && !write_roots().contains(&p) && p != "/",
        "exec" => st.is_file() && st.mode() & 0o111 != 0, "mount" => dir && !link && ismount(&p), "mountPoint" => mp, "device" => dev, "fs" => fs, "free" => free, "total" => total, "trashed" => trashed};
    if link { o.set("target", readlink(&p).unwrap_or_default()); }
    if trashed { trash_facts(&p, &mut o); }
    if !dir && !broken {
        if mime.starts_with("image/") { if let Some((w, h)) = image_size(&p) { o.set("width", w); o.set("height", h); } }
        if mime.starts_with("audio/") || mime.starts_with("video/") { o.set("duration", duration(&p)); }
        o.set("app", desktop::default_app(&mime));
    }
    Ok(o)
}

/// Adds up folders, with "progress: {…}" lines on the way.
pub fn count(paths: &[String]) -> Res {
    let (mut size, mut disk, mut files, mut folders, mut bad) = (0u64, 0u64, 0u64, 0u64, 0u64);
    run::catch_stop();
    crate::common::out::release();
    let mut last = Instant::now();
    macro_rules! now { () => { obj! {"size" => size, "disk" => disk, "files" => files, "folders" => folders, "unreadable" => bad} } }
    for s in paths {
        let p = full(s);
        let Ok(m) = lstat(&p) else { continue };
        if !m.is_dir() { size += m.size(); disk += m.blocks() * 512; files += 1; continue; }
        let mut todo = vec![py::p(&p)];
        while let Some(d) = todo.pop() {
            let Ok(it) = std::fs::read_dir(&d) else { bad += 1; continue };
            for e in it.flatten() {
                if run::stopped() { return Ok(now!().with("cancelled", true)); }
                let Ok(m) = e.metadata() else { continue };          // (of a link: the link itself)
                if m.is_dir() { folders += 1; todo.push(e.path()); } else { files += 1; size += m.size(); disk += m.blocks() * 512; }
            }
            if last.elapsed() >= Duration::from_millis(200) { last = Instant::now(); py::say(&format!("progress: {}", now!().dumps())); }
        }
    }
    py::say(&format!("progress: {}", now!().dumps()));
    Ok(now!().with("ok", true))
}
pub fn checksum(algo: &str, path: &str) -> Res {
    use md5::Digest;
    let algo = algo.to_lowercase().replace('-', "");
    if !["md5", "sha1", "sha256", "sha512"].contains(&algo.as_str()) { return fail("Hearth Files knows MD5, SHA-1, SHA-256 and SHA-512"); }
    let p = full(path);
    if !isfile(&p) { return fail("Only files have checksums"); }
    run::catch_stop();
    crate::common::out::release();
    let mut f = std::fs::File::open(py::p(&p)).says(&p)?;
    let total = f.metadata().says(&p)?.len();
    let (mut m, mut s1, mut s2, mut s5) = (md5::Md5::new(), sha1_smol::Sha1::new(), sha2::Sha256::new(), sha2::Sha512::new());
    let (mut buf, mut done, mut last) = (vec![0; 1 << 20], 0, Instant::now());
    loop {
        let n = ops::read_full(&mut f, &mut buf).says(&p)?;
        if run::stopped() { return Ok(obj! {"cancelled" => true}); }
        if n == 0 { break; }
        let b = &buf[..n];
        match algo.as_str() { "md5" => m.update(b), "sha1" => s1.update(b), "sha256" => s2.update(b), _ => s5.update(b) }
        done += n;
        if last.elapsed() >= Duration::from_millis(200) { last = Instant::now(); py::say(&format!("progress: {}", obj! {"done" => done, "total" => total}.dumps())); }
    }
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let sum = match algo.as_str() { "md5" => hex(&m.finalize()), "sha1" => s1.digest().to_string(), "sha256" => hex(&s2.finalize()), _ => hex(&s5.finalize()) };
    Ok(obj! {"ok" => true, "algo" => algo, "sum" => sum, "path" => p})
}

pub fn templates() -> Res {
    let t = user_dir("TEMPLATES").unwrap_or_else(|| join(&home(), "Templates"));
    let mut out = Vec::new();
    if realpath(&t) != realpath(&home()) {
        walk(&t, &mut |d| { d.retain(|n| !n.starts_with('.')); d.sort(); }, &mut |root, _, files| {
            let mut files: Vec<&String> = files.iter().filter(|n| !n.starts_with('.')).collect();
            files.sort_by_key(|n| n.to_lowercase());
            for n in files {
                let (stem, rel) = (splitext(n).0, relpath(root, &t));
                out.push(obj! {"name" => if rel == "." { stem.to_string() } else { format!("{rel} › {stem}") }, "file" => n, "path" => join(root, n), "mime" => mime_of(n, false)});
            }
            out.len() <= 100
        });
    }
    Ok(obj! {"dir" => t, "templates" => J::Arr(out)})
}

// ---- bookmarks (GTK's file, shared with other file managers)
fn bookmarks_file() -> String { joins(&config_dir(), &["gtk-3.0", "bookmarks"]) }
fn bookmark(l: &str) -> Option<(String, String)> { let (u, n) = l.split_once(' ').unwrap_or((l, "")); u.starts_with("file://").then(|| (py::uri_path(u), n.trim().to_string())) }
pub fn read_bookmarks() -> Vec<(String, String)> { std::fs::read(py::p(&bookmarks_file())).map(|b| py::from_bytes(&b).lines().filter_map(bookmark).collect()).unwrap_or_default() }
pub fn bookmarks() -> Res { Ok(obj! {"bookmarks" => J::Arr(read_bookmarks().into_iter().map(|(p, l)| obj! {"path" => p, "label" => l}).collect())}) }
/// The bookmarks without `path`, and with `line` at the end. Lines that aren't a folder here (a network place another file
/// manager keeps in the same file) stay; a file that can't be read is an error, never an empty list.
fn change_bookmarks(path: &str, line: Option<String>) -> Res {
    let f = bookmarks_file();
    let old = match std::fs::read(py::p(&f)) { Ok(b) => py::from_bytes(&b), Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(), Err(e) => return Err(e).says(&f) };
    let new: String = old.lines().filter(|l| !l.trim().is_empty() && bookmark(l).is_none_or(|b| b.0 != path)).map(String::from).chain(line).map(|l| l + "\n").collect();
    hs::atomic(&f, &py::to_bytes(&new), None).says(&f)?;
    Ok(obj! {"ok" => true})
}
pub fn bookmark_add(path: &str, label: &str) -> Res {
    let p = full(path);
    if !isdir(&p) { return fail("Only folders can be bookmarked"); }
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = format!("{}{}{label}", py::file_uri(&p), if label.is_empty() { "" } else { " " });
    change_bookmarks(&p, Some(line))
}
pub fn bookmark_remove(path: &str) -> Res { change_bookmarks(&full(path), None) }

// ---- Hearth Files' settings
pub fn prefs_file() -> String { joins(&config_dir(), &["nimbus", "files.json"]) }
pub fn prefs() -> J { hs::load(&prefs_file()) }
/// Merges the object into the settings; "folders" (each folder's view) one folder at a time, newest last, 400 kept.
pub fn prefs_set(text: &str) -> Res {
    let Some(mut new) = json::loads(text) else { return fail("Settings have to be JSON") };
    if !new.is_obj() { return fail("Settings have to be a JSON object"); }
    let f = prefs_file();
    hs::update(&f, None, |cur| {
        let add = new.pop("folders");
        for (k, v) in new.items() { cur.set(k, v.clone()); }
        if let Some(J::Obj(add)) = add {
            let mut fs = if cur.get("folders").is_obj() { cur.get("folders").clone() } else { obj! {} };
            for (k, v) in add { fs.pop(&k); fs.set(&k, v); }
            cur.set("folders", fs);
        }
        if let J::Obj(m) = cur { if let Some((_, J::Obj(fs))) = m.iter_mut().find(|x| x.0 == "folders") { let n = fs.len().saturating_sub(400); fs.drain(..n); } }
    }).says(&f)?;
    Ok(obj! {"ok" => true})
}
/// The start of a text file, for the quick preview.
pub fn peek(path: &str) -> Res {
    let p = full(path);
    let mut b = vec![0; 65537];
    let n = std::fs::File::open(py::p(&p)).and_then(|mut f| ops::read_full(&mut f, &mut b)).says(&p)?;
    b.truncate(n);
    if b[..n.min(8192)].contains(&0) { return fail("This isn't a text file"); }
    Ok(obj! {"text" => py::lossy(&b[..n.min(65536)]), "more" => n > 65536})
}

// ---- `watch`: one line whenever an open folder changes. Nothing is used while nothing happens.
const REMOTE_FS: [&str; 10] = ["cifs", "smb3", "smbfs", "nfs", "nfs4", "fuse.sshfs", "fuse.gvfsd-fuse", "fuse.rclone", "davfs", "fuse.davfs2"];
/// The kind of file system a path is on.
fn fs_type(p: &str) -> String {
    let t = std::fs::read("/proc/self/mountinfo").map(|b| py::from_bytes(&b)).unwrap_or_default();
    let mut best = (String::new(), String::new());
    for l in t.lines() {
        let (Some(m), Some(f)) = (l.split_whitespace().nth(4).map(octal), l.split_once(" - ").and_then(|x| x.1.split_whitespace().next())) else { continue };
        if under(p, &m) && m.len() >= best.0.len() { best = (m, f.into()); }
    }
    best.1
}
/// What the folder holds, cheaply: the same while nothing changed.
fn signature(p: &str) -> Option<Vec<(std::ffi::OsString, i64, i64)>> {
    let mut v: Vec<_> = std::fs::read_dir(py::p(p)).ok()?.take(50_001).flatten().map(|e| { let m = e.metadata().ok(); (e.file_name(), m.as_ref().map_or(-1, |m| m.size() as i64), m.map_or(-1, |m| m.mtime())) }).collect();
    v.sort();
    Some(v)
}
/// Is there something to read on fd within ms? (Waiting doesn't count as being stuck: common/busy.rs.)
fn ready(fd: i32, events: i16, ms: i32) -> bool {
    let mut p = libc::pollfd { fd, events, revents: 0 };
    crate::common::busy::idle();
    // SAFETY: one pollfd.
    let n = unsafe { libc::poll(&mut p, 1, ms) };
    crate::common::busy::busy();
    n > 0
}
pub fn watch(path: &str, once: bool) -> i32 {
    crate::common::out::release();
    // Ends when Files does: the kernel says so at once (our keeper passes it on), and it's looked at too.
    let parent = unsafe { libc::getppid() };           // SAFETY: only asks
    let alive = || unsafe { libc::getppid() } == parent;
    let say = |w: &str| { py::say(w); if once { crate::common::out::finish(0); } };
    if path == "--mounts" {
        use std::io::{Read, Seek, SeekFrom};
        use std::os::fd::AsRawFd;
        let Ok(mut f) = std::fs::File::open("/proc/self/mounts") else { return 0 };
        let mut b = Vec::new();
        let _ = f.read_to_end(&mut b);
        while alive() {
            if ready(f.as_raw_fd(), libc::POLLPRI | libc::POLLERR, 5000) { let _ = f.seek(SeekFrom::Start(0)); b.clear(); let _ = f.read_to_end(&mut b); say("mounts"); }
        }
        return 0;
    }
    let p = full(path);
    if !isdir(&p) { say("gone"); return 0; }
    let kind = fs_type(&p);
    if !(REMOTE_FS.contains(&kind.as_str()) || kind == "9p" || under(&p, &gvfs_root())) && notify(&p, &alive, &say) { return 0; }
    // A network folder can't tell: looked at every few seconds. The waiting and the looking may take as long as the network does.
    crate::common::busy::idle();
    let mut last = signature(&p);
    while alive() {
        std::thread::sleep(Duration::from_secs(3));
        let now = signature(&p);
        if now.is_none() && !isdir(&p) { say("gone"); return 0; }
        if now != last { last = now; say("changed"); }
    }
    0
}
/// inotify. False: it can't be used here.
fn notify(p: &str, alive: &dyn Fn() -> bool, say: &dyn Fn(&str)) -> bool {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let Ok(c) = py::cstr(p) else { return false };
    let mask = libc::IN_ATTRIB | libc::IN_CLOSE_WRITE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_DELETE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
    // SAFETY: a new descriptor, owned (and closed) by `fd`; a NUL-terminated path.
    let fd = unsafe {
        let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
        if fd < 0 { return false; }
        let fd = OwnedFd::from_raw_fd(fd);
        if libc::inotify_add_watch(fd.as_raw_fd(), c.as_ptr(), mask) < 0 { return false; }
        fd
    };
    let (mut pending, mut last, mut burst) = (None::<Instant>, None::<Instant>, 0);
    let mut buf = [0u8; 65536];
    while alive() {
        // Nothing waiting: only woken by a change (and now and then to see that Files is still there).
        let got = ready(fd.as_raw_fd(), libc::POLLIN, if pending.is_none() { 5000 } else { 100 });
        if got {
            // SAFETY: at most buf.len() bytes are written.
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) }.max(0) as usize;
            let mut i = 0;
            while i + 16 <= n {
                let u = |a: usize| u32::from_ne_bytes([buf[i + a], buf[i + a + 1], buf[i + a + 2], buf[i + a + 3]]);
                let (m, len) = (u(4), u(12) as usize);
                if m & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_IGNORED) != 0 { say("gone"); return true; }
                i += 16 + len;
            }
            pending.get_or_insert_with(Instant::now);
            burst += 1;
        }
        // Quiet for a moment, or a busy burst that has gone on a while: one line for all of it.
        let quiet = Duration::from_millis(if burst > 20 { 1000 } else { 400 });
        if pending.is_some_and(|t| !got || t.elapsed() >= quiet) && last.is_none_or(|t| t.elapsed() >= quiet) {
            say("changed");
            (pending, last, burst) = (None, Some(Instant::now()), 0);
        }
    }
    true
}
