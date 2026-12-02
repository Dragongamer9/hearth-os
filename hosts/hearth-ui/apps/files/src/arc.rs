//! Archives that open like folders (docs/mockups/checklists/files-rustyfiles.md, board 1; the owner's approved boards
//! of Dec 2, 2026): ZIP, 7z, RAR, tar (gz, xz, zst, bz2) and ISO, read and changed with hearth-archive (apps/archive,
//! from rustyfiles' rf-archive, MIT). A place inside one is the archive's path and the folder in it, joined with `/`
//! (`~/Downloads/Capture-Card-1.1.zip/app`), so the address, Up, Back and the tabs work as they do for folders.
//!
//! Every answer is a [`Reply`], as hearth-files gives, so Files' own handlers take them. Everything runs off the
//! window's thread. Light: an archive's list is read once and kept while it doesn't change (its size and time); a
//! password is kept only while you're in that archive. Before a change, the archive is copied into Files' cache so
//! Undo can put it back ("a copy is kept until it's done").

use crate::backend::Reply;
use hearth_archive as ha;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

type Listed = (u64, i64, Vec<ha::ArchiveEntry>);
static LISTS: Mutex<Option<HashMap<String, Listed>>> = Mutex::new(None);
static PASSWORDS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// The error a locked archive answers with (Files asks for its password and tries again).
pub const LOCKED: &str = "hearth-archive: locked";
pub const WRONG: &str = "hearth-archive: wrong password";

/// Can Hearth Files open this file like a folder?
pub fn is_archive(path: &str) -> bool {
    let p = Path::new(path);
    p.is_file() && ha::is_supported(p)
}

/// A place inside an archive: (the archive's path, the folder in it, "" for its top). None for any other place.
pub fn split(path: &str) -> Option<(String, String)> {
    let path = path.trim_end_matches('/');
    if path.is_empty() || Path::new(path).is_dir() {
        return None;
    }
    // each place on the way down: a folder goes on, the first file decides
    let cuts = path.match_indices('/').map(|(i, _)| i).filter(|&i| i > 0).chain(std::iter::once(path.len()));
    for i in cuts {
        let head = &path[..i];
        let p = Path::new(head);
        if p.is_file() {
            return if ha::is_supported(p) { Some((head.to_string(), path[i..].trim_matches('/').to_string())) } else { None };
        }
        if !p.exists() {
            return None;
        }
    }
    None
}

/// Is this place inside an archive?
pub fn inside(path: &str) -> bool {
    split(path).is_some()
}

fn stamp(p: &Path) -> (u64, i64) {
    let m = std::fs::metadata(p).ok();
    let size = m.as_ref().map(|m| m.len()).unwrap_or(0);
    let t = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0);
    (size, t)
}

fn password(ar: &str) -> Option<String> {
    PASSWORDS.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(ar).cloned()))
}

/// Keeps the password typed for an archive (until [`forget`]).
pub fn set_password(ar: &str, pw: &str) {
    if let Ok(mut g) = PASSWORDS.lock() {
        g.get_or_insert_with(HashMap::new).insert(ar.to_string(), pw.to_string());
    }
    forget_list(ar);
}

/// Leaving an archive: its password and list are forgotten.
pub fn forget(ar: &str) {
    if let Ok(mut g) = PASSWORDS.lock() {
        if let Some(m) = g.as_mut() {
            m.remove(ar);
        }
    }
    forget_list(ar);
}

fn forget_list(ar: &str) {
    if let Ok(mut g) = LISTS.lock() {
        if let Some(m) = g.as_mut() {
            m.remove(ar);
        }
    }
}

fn opts(ar: &str) -> ha::Options {
    ha::Options { password: password(ar), ..Default::default() }
}

fn err_of(e: &anyhow::Error) -> String {
    if let Some(p) = e.downcast_ref::<ha::PasswordError>() {
        return match p {
            ha::PasswordError::Required => LOCKED.into(),
            ha::PasswordError::Wrong => WRONG.into(),
        };
    }
    format!("{e:#}")
}

fn fail(e: String) -> Reply {
    Reply { value: Value::Null, err: e }
}

fn ok(v: Value) -> Reply {
    Reply { value: v, err: String::new() }
}

fn entries_of(ar: &str) -> Result<Vec<ha::ArchiveEntry>, String> {
    let p = Path::new(ar);
    let (size, t) = stamp(p);
    if let Ok(g) = LISTS.lock() {
        if let Some((s, tt, l)) = g.as_ref().and_then(|m| m.get(ar)) {
            if *s == size && *tt == t {
                return Ok(l.clone());
            }
        }
    }
    if password(ar).is_none() && ha::needs_password(p).unwrap_or(false) {
        return Err(LOCKED.into());
    }
    let l = ha::list_with(p, &opts(ar)).map_err(|e| err_of(&e))?;
    if let Ok(mut g) = LISTS.lock() {
        g.get_or_insert_with(HashMap::new).insert(ar.to_string(), (size, t, l.clone()));
    }
    Ok(l)
}

fn norm(s: &str) -> String {
    s.replace('\\', "/").split('/').filter(|c| !c.is_empty() && *c != ".").collect::<Vec<_>>().join("/")
}

/// A few kinds by name, for the icons and the Type column (hearth-files' mime_of does this for real files).
fn mime_of(name: &str, dir: bool) -> String {
    if dir {
        return "inode/directory".into();
    }
    let ext = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "md" | "log" | "ini" | "cfg" | "conf" => "text/plain",
        "json" => "application/json",
        "html" | "htm" => "text/html",
        "sh" => "application/x-shellscript",
        "py" => "text/x-python",
        "rs" => "text/rust",
        "desktop" => "application/x-desktop",
        "pdf" => "application/pdf",
        "mp4" | "mkv" | "webm" | "mov" => "video/mp4",
        "mp3" | "flac" | "ogg" | "wav" | "opus" => "audio/mpeg",
        "zip" => "application/zip",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "iso" => "application/x-cd-image",
        "gz" | "xz" | "zst" | "bz2" | "tar" => "application/x-tar",
        "exe" | "msi" => "application/x-msdownload",
        "deb" => "application/vnd.debian.binary-package",
        "appimage" => "application/x-iso9660-appimage",
        _ => "application/octet-stream",
    }
    .into()
}

/// The archive's kind in words.
pub fn kind_words(ar: &str) -> &'static str {
    let l = ar.to_lowercase();
    if l.ends_with(".zip") {
        "ZIP archive"
    } else if l.ends_with(".7z") || l.contains(".7z.") {
        "7z archive"
    } else if l.ends_with(".rar") || l.contains(".part") && l.ends_with(".rar") {
        "RAR archive"
    } else if l.ends_with(".iso") {
        "Disc image (ISO)"
    } else if l.contains(".tar") || l.ends_with(".tgz") || l.ends_with(".tzst") || l.ends_with(".txz") || l.ends_with(".tbz2") {
        "tar archive"
    } else {
        "Compressed file"
    }
}

fn short(ar: &str) -> &'static str {
    match kind_words(ar) {
        "ZIP archive" => "ZIP",
        "7z archive" => "7z",
        "RAR archive" => "RAR",
        "Disc image (ISO)" => "ISO",
        "tar archive" => "tar",
        _ => "archive",
    }
}

/// hearth-files list's answer for a folder inside an archive, with `archive` (what the banner, the pane and the
/// status bar show).
pub fn list_sync(path: &str) -> Reply {
    let Some((ar, inner)) = split(path) else { return fail("This isn't an archive".into()) };
    let all = match entries_of(&ar) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let pre = if inner.is_empty() { String::new() } else { format!("{inner}/") };
    let mut kids: Vec<(String, bool, u64, u64, i64, bool)> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    let (mut unpacked, mut folders, mut files, mut enc) = (0u64, 0u64, 0u64, false);
    let mut dirs_seen: std::collections::HashSet<String> = Default::default();
    for e in &all {
        let p = norm(&e.path);
        if p.is_empty() {
            continue;
        }
        unpacked += e.size;
        enc |= e.encrypted;
        // every folder on the way counts once
        let parts: Vec<&str> = p.split('/').collect();
        for k in 1..parts.len() {
            dirs_seen.insert(parts[..k].join("/"));
        }
        if e.is_dir {
            dirs_seen.insert(p.clone());
        } else {
            files += 1;
        }
        let Some(rest) = p.strip_prefix(pre.as_str()) else { continue };
        if rest.is_empty() {
            continue;
        }
        let (name, deeper) = match rest.split_once('/') {
            Some((n, _)) => (n.to_string(), true),
            None => (rest.to_string(), false),
        };
        let dir = deeper || e.is_dir;
        match at.get(&name) {
            Some(&i) => {
                let k = &mut kids[i];
                k.1 |= dir;
                if !deeper && !e.is_dir {
                    k.2 = e.size;
                    k.3 = e.packed;
                    k.4 = e.modified_ms;
                    k.5 = e.encrypted;
                }
                if dir && k.4 == 0 {
                    k.4 = e.modified_ms;
                }
            }
            None => {
                at.insert(name.clone(), kids.len());
                kids.push((name, dir, if dir { 0 } else { e.size }, if dir { 0 } else { e.packed }, e.modified_ms, !dir && e.encrypted));
            }
        }
    }
    folders += dirs_seen.len() as u64;
    if !inner.is_empty() && kids.is_empty() && !dirs_seen.contains(&inner) {
        return fail("That folder isn't in the archive".into());
    }
    let base_path = if inner.is_empty() { ar.clone() } else { format!("{ar}/{inner}") };
    let entries: Vec<Value> = kids
        .iter()
        .map(|(n, d, s, pk, t, en)| {
            json!({"name": n, "path": format!("{base_path}/{n}"), "dir": d, "size": s, "packed": pk, "mtime": t / 1000,
                   "mime": mime_of(n, *d), "isLink": false, "hidden": n.starts_with('.'), "encrypted": en})
        })
        .collect();
    let packed = std::fs::metadata(&ar).map(|m| m.len()).unwrap_or(0);
    let dir_of = Path::new(&ar).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let editable = ha::is_editable(Path::new(&ar)) && access_w(&dir_of) && access_w(&ar);
    let name = if inner.is_empty() { base(&ar) } else { base(&inner) };
    let parent = if inner.is_empty() { dir_of.clone() } else { match inner.rsplit_once('/') { Some((p, _)) => format!("{ar}/{p}"), None => ar.clone() } };
    ok(json!({
        "path": base_path, "name": name, "parent": parent, "writable": editable, "trash": false, "entries": entries,
        "archive": {"file": ar, "inner": inner, "kind": kind_words(&ar), "short": short(&ar), "packed": packed,
                    "unpacked": unpacked, "items": files, "folders": folders, "encrypted": enc, "editable": editable,
                    "all": all.len()}
    }))
}

fn base(p: &str) -> String {
    p.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string()
}

fn access_w(p: &str) -> bool {
    let c = match std::ffi::CString::new(p) {
        Ok(c) => c,
        Err(_) => return false,
    };
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// Runs `f` on a thread of its own; its Reply when it ends.
pub fn bg<F: FnOnce() -> Reply + Send + 'static>(f: F) -> impl Future<Output = Reply> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::Builder::new().name("hearth-archive".into()).spawn(move || {
        let _ = tx.send(f());
    }).ok();
    async move { rx.await.unwrap_or_else(|_| fail("Something went wrong".into())) }
}

pub fn list(path: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || list_sync(&path))
}

fn cache_dir(what: &str) -> PathBuf {
    let c = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    c.join("hearth/files").join(what)
}

/// Inner paths of places inside the archive `ar` (others left out).
fn inner_paths(ar: &str, paths: &[String]) -> Vec<String> {
    paths.iter().filter_map(|p| split(p).filter(|(a, _)| a == ar).map(|x| x.1)).filter(|i| !i.is_empty()).collect()
}

/// A copy of the archive for Undo, made before it's changed.
fn keep_copy(ar: &str) -> Result<String, String> {
    let d = cache_dir("archive-undo");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let n = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let to = d.join(format!("{n}-{}", base(ar)));
    std::fs::copy(ar, &to).map_err(|e| format!("Couldn't keep a copy for Undo: {e}"))?;
    Ok(to.to_string_lossy().into_owned())
}

fn edited(ar: &str, backup: String, said: String) -> Reply {
    forget_list(ar);
    ok(json!({"archive": ar, "backup": backup, "said": said}))
}

fn edit<F: FnOnce(&Path, &ha::Options) -> anyhow::Result<ha::EditStats>>(ar: &str, said: String, f: F) -> Reply {
    let backup = match keep_copy(ar) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    match f(Path::new(ar), &opts(ar)) {
        Ok(_) => edited(ar, backup, said),
        Err(e) => {
            let _ = std::fs::remove_file(&backup);
            fail(err_of(&e))
        }
    }
}

/// Rename an item inside an archive (its new name only).
pub fn rename(path: String, to: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let Some((ar, inner)) = split(&path) else { return fail("This isn't in an archive".into()) };
        edit(&ar, format!("Renamed it to “{to}”"), |p, o| ha::rename(p, &inner, &to, o, &mut |_| {}, &|| false))
    })
}

/// Delete items from an archive.
pub fn delete(paths: Vec<String>) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let Some((ar, _)) = paths.first().and_then(|p| split(p)) else { return fail("This isn't in an archive".into()) };
        let inner = inner_paths(&ar, &paths);
        let n = inner.len();
        edit(&ar, if n == 1 { "Deleted it from the archive".into() } else { format!("Deleted {n} items from the archive") }, |p, o| ha::delete(p, &inner, o, &mut |_| {}, &|| false))
    })
}

/// A new folder inside an archive.
pub fn new_folder(dir: String, name: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let Some((ar, inner)) = split(&dir) else { return fail("This isn't in an archive".into()) };
        edit(&ar, format!("Made “{name}”"), |p, o| ha::create_dir(p, &inner, &name, o, &mut |_| {}, &|| false))
    })
}

/// Add files and folders (from this PC) into the folder `dir` inside an archive.
pub fn add(dir: String, srcs: Vec<String>) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let Some((ar, inner)) = split(&dir) else { return fail("This isn't in an archive".into()) };
        let src: Vec<PathBuf> = srcs.iter().filter(|s| !inside(s)).map(PathBuf::from).collect();
        if src.is_empty() {
            return fail("Copy files from a folder on this PC to add them".into());
        }
        let n = src.len();
        edit(&ar, if n == 1 { format!("Added “{}”", base(&srcs[0])) } else { format!("Added {n} items") }, |p, o| ha::add(p, &src, &inner, o, &mut |_| {}, &|| false))
    })
}

/// Undo or redo a change to an archive: the kept copy goes back, and what was there is kept for the other way.
pub fn restore(ar: String, backup: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let other = match keep_copy(&ar) {
            Ok(b) => b,
            Err(e) => return fail(e),
        };
        let part = format!("{ar}.hearth-part");
        if let Err(e) = std::fs::copy(&backup, &part).and_then(|_| std::fs::rename(&part, &ar)) {
            let _ = std::fs::remove_file(&part);
            let _ = std::fs::remove_file(&other);
            return fail(format!("Couldn't put the archive back: {e}"));
        }
        let _ = std::fs::remove_file(&backup);
        forget_list(&ar);
        ok(json!({"archive": ar, "backup": other}))
    })
}

/// Unpack some items (or, with none, everything) into the folder `dest`; the paths written.
pub fn extract(paths: Vec<String>, ar: String, dest: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || extract_sync(&paths, &ar, &dest))
}

fn extract_sync(paths: &[String], ar: &str, dest: &str) -> Reply {
    let mut o = opts(ar);
    o.only = inner_paths(ar, paths);
    let only = o.only.clone();
    // "Extract all" into a folder named after the archive (or straight in when it holds one folder); chosen items
    // straight into dest, each under its own name.
    let tmp = cache_dir("archive-out").join(format!("{}", std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    if let Err(e) = ha::extract_with(Path::new(ar), &tmp, &o, &mut |_| {}, &|| false) {
        let _ = std::fs::remove_dir_all(&tmp);
        return fail(err_of(&e));
    }
    let _ = std::fs::create_dir_all(dest);
    let mut written = vec![];
    let tops: Vec<PathBuf> = if only.is_empty() {
        vec![tmp.clone()]
    } else {
        only.iter().map(|i| tmp.join(i)).filter(|p| p.exists()).collect()
    };
    for t in tops {
        let name = if t == tmp { ha::named_dir(Path::new(ar), Path::new(dest)).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "output".into()) } else { t.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
        let to = free_name(Path::new(dest), &name);
        if std::fs::rename(&t, &to).is_err() && copy_all(&t, &to).is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            return fail(format!("Couldn't write into {dest}"));
        }
        written.push(to.to_string_lossy().into_owned());
    }
    let _ = std::fs::remove_dir_all(&tmp);
    ok(json!({"written": written, "dest": dest}))
}

/// `name` in `dir`, or "name (2)" and on when it's taken.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..10000).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap_or(p)
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Unpack items into Files' cache, for opening one, copying them out or dragging them out.
pub fn unpack(paths: Vec<String>) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let Some((ar, _)) = paths.first().and_then(|p| split(p)) else { return fail("This isn't in an archive".into()) };
        let n = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dest = cache_dir("archive-open").join(format!("{n}"));
        extract_sync(&paths, &ar, &dest.to_string_lossy())
    })
}

/// Test it: every file unpacked and checked (CRC), nothing kept.
pub fn test(ar: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let tmp = cache_dir("archive-test").join(format!("{}", std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        let r = ha::extract_with(Path::new(&ar), &tmp, &opts(&ar), &mut |_| {}, &|| false);
        let _ = std::fs::remove_dir_all(&tmp);
        match r {
            Ok(s) => ok(json!({"archive": ar, "checked": true, "files": s.files})),
            Err(e) => ok(json!({"archive": ar, "checked": false, "error": err_of(&e)})),
        }
    })
}

/// A new ZIP, 7z or tar.zst from these files and folders.
pub fn compress(srcs: Vec<String>, archive: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let low = archive.to_lowercase();
        let fmt = if low.ends_with(".7z") { ha::Format::SevenZ } else if low.ends_with(".tar.zst") || low.ends_with(".tzst") { ha::Format::TarZst } else if low.ends_with(".tar.gz") || low.ends_with(".tgz") { ha::Format::TarGz } else if low.ends_with(".tar") { ha::Format::Tar } else { ha::Format::Zip };
        let src: Vec<PathBuf> = srcs.iter().map(PathBuf::from).collect();
        match ha::compress(&src, Path::new(&archive), fmt, 6, &mut |_| {}, &|| false) {
            Ok(s) => ok(json!({"path": s.path.to_string_lossy(), "files": s.files})),
            Err(e) => fail(err_of(&e)),
        }
    })
}

/// Add files…: Hearth's own Open window (hearth-file-chooser), several files or folders; {paths} or {cancel}.
pub fn pick_files(start: String) -> impl Future<Output = Reply> + Send + 'static {
    bg(move || {
        let res = cache_dir("pick").join(format!("{}.json", std::process::id()));
        let _ = std::fs::create_dir_all(res.parent().unwrap_or(Path::new("/tmp")));
        let _ = std::fs::remove_file(&res);
        let req = json!({"kind": "open", "title": "Add to the archive", "accept": "Add", "multiple": true, "folder": start});
        let me = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("hearth-file-chooser"))).filter(|p| p.is_file());
        let prog = me.map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "hearth-file-chooser".into());
        let st = std::process::Command::new(prog).env("HEARTH_PICK_REQUEST", req.to_string()).env("HEARTH_PICK_RESULT", &res).status();
        if st.is_err() {
            return fail("Couldn't open the window to pick files".into());
        }
        let v: Value = std::fs::read(&res).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({"cancel": true}));
        let _ = std::fs::remove_file(&res);
        ok(v)
    })
}

/// Old copies kept for Undo and unpacked files from earlier sessions: cleared when Files starts.
pub fn tidy_cache() {
    std::thread::spawn(|| {
        for w in ["archive-out", "archive-test", "archive-undo"] {
            let _ = std::fs::remove_dir_all(cache_dir(w));
        }
        // files opened from an archive: kept a day (an app may still have one open)
        if let Ok(rd) = std::fs::read_dir(cache_dir("archive-open")) {
            for e in rd.flatten() {
                let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() > 86_400).unwrap_or(false);
                if old {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_inside_an_archive_splits() {
        let d = std::env::temp_dir().join(format!("hearth-arc-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("a.txt");
        std::fs::write(&src, b"hello").unwrap();
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/b.txt"), b"world").unwrap();
        let ar = d.join("t.zip");
        ha::compress(&[src, d.join("sub")], &ar, ha::Format::Zip, 6, &mut |_| {}, &|| false).unwrap();
        let a = ar.to_string_lossy().to_string();
        assert_eq!(split(&a), Some((a.clone(), String::new())));
        assert_eq!(split(&format!("{a}/sub")), Some((a.clone(), "sub".into())));
        assert_eq!(split(&d.to_string_lossy()), None);
        let r = list_sync(&a);
        assert!(r.ok(), "{}", r.err);
        let names: Vec<String> = r.value["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap().to_string()).collect();
        assert!(names.contains(&"a.txt".into()) && names.contains(&"sub".into()), "{names:?}");
        let r = list_sync(&format!("{a}/sub"));
        assert_eq!(r.value["entries"][0]["name"], "b.txt");
        assert_eq!(r.value["archive"]["items"], 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
