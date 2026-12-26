//! AppImages: what one is, running it, and which are in the app menu. (Putting one in the menu is still the Python's.)
use super::base::*;
use super::desktop::{mark, parse};
use super::ops::unique;
use crate::obj;
use crate::py::{self, json::J, path::*, run as r};
use std::os::unix::fs::MetadataExt;

/// 2 or 1 for an AppImage of that type, 0 when it isn't one: by its bytes, never its name.
pub fn kind(p: &str) -> u8 { let h = super::desktop::head(p, 11); if h.len() == 11 && h.starts_with(b"\x7fELF") && &h[8..10] == b"AI" && matches!(h[10], 1 | 2) { h[10] } else { 0 } }
/// (real path of an AppImage, its menu entry) for the entries Hearth made.
pub fn menu_entries() -> Vec<(String, String)> {
    let d = join(&data_home(), "applications");
    listdir(&d).unwrap_or_default().iter().filter(|n| n.starts_with("appimage-") && n.ends_with(".desktop")).filter_map(|n| {
        let f = join(&d, n);
        let t = parse(&f)?.s("X-Hearth-AppImage").to_string();
        (!t.is_empty()).then(|| (realpath(&t), f))
    }).collect()
}
/// libfuse.so.2 (classic AppImages load it) and what mounts with it.
fn fuse2() -> bool {
    ["/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib", "/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu"].iter().any(|d| exists(&join(d, "libfuse.so.2")))
        && (r::has("fusermount") || r::has("fusermount3")) && exists("/dev/fuse")
}
pub fn info(path: &str) -> Res {
    let p = full(path);
    let (t, real) = (kind(&p), realpath(&p));
    Ok(obj! {"path" => &p, "appimage" => t != 0, "type" => t as i32, "executable" => access(&p, libc::X_OK), "inMenu" => menu_entries().iter().any(|m| m.0 == real), "fuse" => fuse2(), "folder" => dirname(&p)})
}
fn runnable(p: &str) -> Res<()> {
    if stat(p).at(p)?.mode() & 0o100 != 0 { return Ok(()); }
    mark(p, "Apps can't run from this drive. Copy the AppImage to your home folder first.", "This drive can't mark files as runnable. Copy the AppImage to your home folder first.")
}
/// From a drive where nothing can be marked as runnable: its copy in ~/Applications, last time's when it's the same file.
fn local_copy(p: &str) -> Res<String> {
    let (apps, m) = (join(&home(), "Applications"), stat(p).at(p)?);
    std::fs::create_dir_all(py::p(&apps)).says(&apps)?;
    let (stem, ext) = splitext(basename(p));
    for n in listdir(&apps)? {
        let same = n == basename(p) || n.strip_prefix(stem).and_then(|x| x.strip_suffix(ext)).and_then(|x| x.strip_prefix(" (")?.strip_suffix(')')).is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()));
        let c = join(&apps, &n);
        if same && lstat(&c).is_ok_and(|x| x.is_file() && x.size() == m.size() && (x.mtime() - m.mtime()).abs() < 3) { runnable(&c)?; return Ok(c); }
    }
    if free_space(&apps).0.is_some_and(|f| f < m.size() + (64 << 20)) { return fail("Apps can't run from this drive, and there isn't enough room on this PC to copy it here"); }
    let dest = unique(&join(&apps, basename(p)));
    let part = join(&apps, &format!(".{}.part", basename(&dest)));
    let made = std::fs::copy(py::p(p), py::p(&part)).map(|_| copystat(p, &part)).at(p).and_then(|_| runnable(&part)).and_then(|_| rename_new(&part, &dest).at(&dest));
    if made.is_err() { let _ = std::fs::remove_file(py::p(&part)); }
    match made { Ok(()) => Ok(dest), Err(Bad::Os(c, _)) => fail(format!("Couldn't copy it to Applications: {}", friendly(c, Some(p)))), Err(e) => Err(e) }
}
/// The AppImage to start, runnable. trust: the person said yes to "Run this app?".
fn check(path: &str, trust: bool) -> Res<String> {
    let p = full(path);
    if !isfile(&p) { return gone(&p); }
    if kind(&p) == 0 { return fail(format!("{} isn't an AppImage", quoted(&p))); }
    if access(&p, libc::X_OK) { return Ok(p); }
    if !trust { return fail(format!("confirm: {} isn't marked as runnable yet", quoted(&p))); }
    match runnable(&p) { Err(Bad::Fail(_)) if on_media(&p) => local_copy(&p), Err(e) => Err(e), Ok(()) => Ok(p) }
}
/// Starts it; one that stops at once because it can't mount itself is started again unpacked. {ok, fallback}
pub fn run(path: &str, trust: bool) -> Res {
    use std::io::{Read, Seek};
    let p = check(path, trust)?;
    // Started once here: a crash of ours after this must not start it a second time.
    crate::switch::changing("The app may have started, but Files lost sight of it");
    let mut fallback = !fuse2();
    let start = |unpacked: bool| -> std::io::Result<(Option<i32>, String)> {
        let mut c = r::command(&[&p]);
        c.current_dir(py::p(dirname(&p)));
        if unpacked { c.env("APPIMAGE_EXTRACT_AND_RUN", "1"); }
        let t = join(&py::from_os(std::env::temp_dir().as_os_str()), &format!("hearth-appimage-{}-{unpacked}", std::process::id()));
        let mut err = { use std::os::unix::fs::OpenOptionsExt; std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(py::p(&t))? };
        let _ = std::fs::remove_file(py::p(&t));          // only held open
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(err.try_clone()?);
        r::session(&mut c);
        let mut ch = c.spawn()?;
        for _ in 0..60 {
            if let Some(s) = ch.try_wait()? {
                use std::os::unix::process::ExitStatusExt;
                let mut b = vec![];
                err.rewind()?;
                err.by_ref().take(65536).read_to_end(&mut b)?;
                return Ok((Some(s.code().unwrap_or_else(|| -s.signal().unwrap_or(1))), py::lossy(&b)));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok((None, String::new()))
    };
    let go = |u| start(u).or_else(|e| fail(format!("Couldn't start it: {}", py::strerror(code(&e)))));
    let (mut end, mut said) = go(fallback)?;
    if !matches!(end, None | Some(0)) && !fallback {
        let l = said.to_lowercase();
        if ["fuse", "dlopen", "fusermount", "squashfs", "mount"].iter().any(|w| l.contains(w)) { fallback = true; (end, said) = go(true)?; }
    }
    if let Some(c) = end.filter(|c| *c != 0) {
        let last = said.lines().rfind(|l| !l.trim().is_empty()).map(|l| format!(": {}", l.chars().take(200).collect::<String>()));
        return fail(format!("It stopped straight away{}", last.unwrap_or_else(|| format!(" (exit code {c})"))));
    }
    let mut o = obj! {"ok" => true, "fallback" => fallback};
    if p != full(path) { o.set("copied", J::from(p)); }
    Ok(o)
}
pub fn menu_remove(path: &str) -> Res {
    let p = realpath(&full(path));
    let icons = joins(&data_home(), &["icons", "hearth-appimages"]);
    let mut n = 0;
    for (_, f) in menu_entries().into_iter().filter(|m| m.0 == p) {
        let icon = parse(&f).map(|x| x.s("Icon").to_string()).unwrap_or_default();
        std::fs::remove_file(py::p(&f)).or_else(|e| fail(format!("Couldn't take it out of the menu: {}", friendly(code(&e), Some(&f)))))?;
        n += 1;
        if !icon.is_empty() && icon.starts_with('/') && under(&realpath(&icon), &realpath(&icons)) { let _ = std::fs::remove_file(py::p(&icon)); }
    }
    if n == 0 { return fail("It isn't in the app menu"); }
    Ok(obj! {"ok" => true, "removed" => n})
}
