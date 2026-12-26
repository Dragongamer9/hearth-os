//! The Trash (gio's, else the freedesktop Trash spec done here), and putting things back from it.
use super::base::*;
use super::ops::{remove, unique};
use crate::obj;
use crate::py::{self, json::J, path::*, run};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

pub fn home_trash() -> String { join(&data_home(), "Trash") }
/// (info file, the folder its Path= starts from) for something in a Trash's files/ folder.
pub fn info_for(f: &str) -> (String, Option<String>) {
    let t = dirname(dirname(f));
    let top = (realpath(t) != realpath(&home_trash())).then(|| dirname(t).to_string());
    (joins(t, &["info", &format!("{}.trashinfo", basename(f))]), top)
}
/// (where it came from, when it was trashed)
pub fn read_info(info: &str, top: Option<&str>) -> (Option<String>, Option<String>) {
    let Ok(b) = std::fs::read(py::p(info)) else { return (None, None) };
    let t = py::from_bytes(&b);
    let line = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    let orig = line("Path=").map(|p| py::unquote(&p)).map(|p| match top { Some(top) if !p.is_empty() && !p.starts_with('/') => join(top, &p), _ => p });
    (orig, line("DeletionDate="))
}
pub fn in_trash(p: &str) -> bool {
    let p = norm(p);
    let parent = dirname(&p);
    let t = dirname(parent);
    basename(parent) == "files" && (realpath(t) == realpath(&home_trash()) || basename(t).starts_with(".Trash"))
}
pub fn mount_point(p: &str) -> String { let mut p = realpath(p); while p != "/" && !ismount(&p) { p = dirname(&p).to_string(); } p }

/// The Trash for `p`: your own when it's on the same drive, else the drive's .Trash-UID.
fn trash_for(p: &str) -> Res<(String, Option<String>)> {
    let ht = home_trash();
    let made = std::fs::create_dir_all(py::p(&join(&ht, "files"))).and_then(|_| std::fs::create_dir_all(py::p(&join(&ht, "info"))));
    if made.is_ok() { if let (Ok(a), Ok(b)) = (lstat(p), stat(&ht)) { if a.dev() == b.dev() { return Ok((ht, None)); } } }
    let top = mount_point(dirname(p));
    let t = join(&top, &format!(".Trash-{}", uid()));
    for sub in ["files", "info"] {
        if std::fs::DirBuilder::new().recursive(true).mode(0o700).create(py::p(&join(&t, sub))).is_err() { return fail("This drive has no Trash. Use Delete permanently instead"); }
    }
    Ok((t, Some(top)))
}
fn own_trash(p: &str) -> Res<String> {
    let (t, top) = trash_for(p)?;
    let rel = match &top { Some(top) => relpath(p, top), None => p.to_string() };
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={}\n", py::quote(&rel, "/"), py::strftime("%Y-%m-%dT%H:%M:%S"));
    let (stem, ext) = splitext(basename(p));
    let mut n = 1;
    loop {
        let name = if n == 1 { basename(p).to_string() } else { format!("{stem}.{n}{ext}") };
        n += 1;
        let (info, to) = (joins(&t, &["info", &format!("{name}.trashinfo")]), joins(&t, &["files", &name]));
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(py::p(&info)) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).at(p),
        };
        let r = f.write_all(&py::to_bytes(&text)).and_then(|_| rename_new(p, &to));
        match r {
            Ok(()) => return Ok(to),
            Err(e) => {
                let _ = std::fs::remove_file(py::p(&info));
                // Something is in files/ without its info (another program's leftover): it isn't written over.
                if code(&e) == libc::EEXIST { continue; }
                return Err(e).at(p);
            }
        }
    }
}
pub fn trash(paths: &[String]) -> Res {
    let mut done: Vec<String> = Vec::new();
    for s in paths {
        let p = writable(s, false)?;
        if !lexists(&p) { return gone(&p); }
        if in_trash(&p) { return fail(format!("{} is already in the Trash", quoted(&p))); }
        let gio = run::has("gio") && run::run(&["gio", "trash", "--", &p], 60.0).is_ok_and(|r| r.ok()) && !lexists(&p);
        // (gio may have finished just as its time ran out: then there's nothing left to do.)
        if !gio && lexists(&p) {
            own_trash(&p).map_err(|e| match e { Bad::Os(c, _) => Bad::Fail(friendly(c, Some(&p))), e => e })?;
        }
        done.push(p);
    }
    Ok(obj! {"ok" => true, "trashed" => done})
}
fn put_back(p: &str) -> Res<String> {
    let p = norm(p);
    if !in_trash(&p) { return fail(format!("{} isn't in the Trash", quoted(&p))); }
    let (info, top) = info_for(&p);
    let Some(orig) = read_info(&info, top.as_deref()).0.filter(|o| !o.is_empty()) else { return fail(format!("Hearth Files doesn't know where {} came from", quoted(&p))) };
    let to = writable(&orig, false)?;
    std::fs::create_dir_all(py::p(dirname(&to))).says(&orig)?;
    let dest = loop {
        let d = unique(&to);
        match rename_new(&p, &d) { Ok(()) => break d, Err(e) if code(&e) == libc::EEXIST && lexists(&d) => continue, Err(e) => return Err(e).says(&orig) }
    };
    let _ = std::fs::remove_file(py::p(&info));
    Ok(dest)
}
pub fn restore(paths: &[String]) -> Res {
    let back = paths.iter().map(|p| put_back(p)).collect::<Res<Vec<_>>>()?;
    Ok(obj! {"ok" => true, "restored" => back})
}
/// Every Trash Files may have used: yours, then each drive's.
fn trashes() -> Vec<(String, Option<String>)> {
    let mut out = vec![(home_trash(), None)];
    let mut seen = vec![realpath(&home_trash())];
    for b in media_bases() {
        for n in listdir(&b).unwrap_or_default() {
            let top = join(&b, &n);
            let t = join(&top, &format!(".Trash-{}", uid()));
            if isdir(&t) && !seen.contains(&realpath(&t)) { seen.push(realpath(&t)); out.push((t, Some(top))); }
        }
    }
    out
}
/// Undo of Move to Trash: each item back where it was trashed from (the newest one from there), never over anything.
pub fn untrash(paths: &[String]) -> Res {
    let mut back = Vec::new();
    for s in paths {
        let want = norm(s);
        let mut best: Option<(String, String)> = None;
        for (t, top) in trashes() {
            for n in listdir(&join(&t, "info")).unwrap_or_default() {
                let Some(stem) = n.strip_suffix(".trashinfo") else { continue };
                let (orig, when) = read_info(&joins(&t, &["info", &n]), top.as_deref());
                if !orig.is_some_and(|o| !o.is_empty() && norm(&o) == want) { continue; }
                let (f, when) = (joins(&t, &["files", stem]), when.unwrap_or_default());
                if lexists(&f) && best.as_ref().is_none_or(|b| when >= b.1) { best = Some((f, when)); }
            }
        }
        let Some((f, _)) = best else { return fail(format!("{} isn't in the Trash any more", quoted(&want))) };
        back.push(put_back(&f)?);
    }
    Ok(obj! {"ok" => true, "restored" => back})
}
pub fn empty() -> Res {
    for sub in ["files", "info", "expunged"] {
        let d = join(&home_trash(), sub);
        if !isdir(&d) { continue; }
        for n in listdir(&d)? { let f = join(&d, &n); remove(&f).map_err(|e| Bad::Os(code(&e), Some(f.clone())))?; }
    }
    Ok(obj! {"ok" => true})
}
pub fn place() -> J {
    let f = join(&home_trash(), "files");
    let n = listdir(&f).map(|l| l.len()).unwrap_or(0);
    obj! {"id" => "trash", "label" => "Trash", "path" => f, "kind" => "trash", "section" => "trash", "count" => n}
}
