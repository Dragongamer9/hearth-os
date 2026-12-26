//! Where Hearth Files may change things, its errors in plain words, and what one item looks like in a list.
use crate::obj;
use crate::py::{self, json, json::J, path::{self, *}, run};
use std::os::unix::fs::MetadataExt;

/// Why a command didn't happen.
#[derive(Debug)]
pub enum Bad {
    /// Words for the person.
    Fail(String),
    /// The system said no: the error number, and the file it was about when known.
    Os(i32, Option<String>),
    /// The Cancel button.
    Cancelled,
}
pub type Res<T = J> = Result<T, Bad>;
pub fn fail<T>(s: impl Into<String>) -> Res<T> { Err(Bad::Fail(s.into())) }
pub fn code(e: &std::io::Error) -> i32 { e.raw_os_error().unwrap_or(libc::EIO) }
impl From<std::io::Error> for Bad { fn from(e: std::io::Error) -> Bad { Bad::Os(code(&e), None) } }
/// An error with the file it was about.
pub trait At<T> { fn at(self, f: &str) -> Res<T>; fn says(self, f: &str) -> Res<T>; }
impl<T> At<T> for std::io::Result<T> {
    fn at(self, f: &str) -> Res<T> { self.map_err(|e| Bad::Os(code(&e), Some(f.to_string()))) }
    /// The same, as finished words.
    fn says(self, f: &str) -> Res<T> { self.map_err(|e| Bad::Fail(friendly(code(&e), Some(f)))) }
}
pub fn quoted(p: &str) -> String { format!("“{}”", basename(p)) }
pub fn gone<T>(p: &str) -> Res<T> { fail(format!("{} isn't there any more", quoted(p))) }

/// An error number in plain words.
pub fn friendly(code: i32, path: Option<&str>) -> String {
    let path = path.filter(|p| !p.is_empty());
    let name = quoted(path.unwrap_or(""));
    match code {
        libc::EACCES | libc::EPERM => if path.is_some() { format!("You don't have permission to change {name}") } else { "You don't have permission to do that".into() },
        libc::ENOENT => format!("{name} isn't there any more"),
        libc::ENOSPC | libc::EDQUOT => "The drive is full".into(),
        libc::EROFS => "This drive is read-only".into(),
        libc::EFBIG => format!("{name} is bigger than 4 GB, which this drive's format (FAT32) can't hold"),
        libc::EINVAL => format!("This drive can't hold a file named {name}"),
        libc::ENOTEMPTY => format!("{name} isn't empty"),
        libc::EEXIST => format!("There's already something called {name} here"),
        libc::ENAMETOOLONG => "That name is too long".into(),
        libc::EBUSY => format!("{name} is in use"),
        c => py::strerror(c) + &if path.is_some() { format!(" ({name})") } else { String::new() },
    }
}

/// Where removable drives and SD cards get mounted.
pub fn media_bases() -> Vec<String> { let u = user(); vec![format!("/run/media/{u}"), format!("/media/{u}")] }
pub fn on_media(p: &str) -> bool { let r = realpath(p); media_bases().iter().any(|b| under(&r, &realpath(b))) }
/// Where gvfs shows mounted network folders.
pub fn gvfs_root() -> String { join(&py::env("XDG_RUNTIME_DIR").unwrap_or_else(|| format!("/run/user/{}", uid())), "gvfs") }
pub fn write_roots() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in std::iter::once(home()).chain(media_bases()).chain(["/tmp".into(), gvfs_root()]) { let r = realpath(&r); if !out.contains(&r) { out.push(r); } }
    out
}
/// Absolute; the folders leading to it resolved, the last part (maybe a link) left alone.
pub fn norm(s: &str) -> String { let p = full(s); if p == "/" { p } else { join(&realpath(dirname(&p)), basename(&p)) } }
pub fn under(p: &str, root: &str) -> bool { p == root || p.strip_prefix(root.trim_end_matches('/')).is_some_and(|r| r.starts_with('/')) }
pub fn allowed(s: &str) -> bool { let p = norm(s); write_roots().iter().any(|r| under(&p, r)) }
/// The path about to be changed, if that's allowed.
pub fn writable(s: &str, root_too: bool) -> Res<String> {
    if s.starts_with("hearth:c") { return fail(Some(super::letters::view_refusal(s)).filter(|w| !w.is_empty()).unwrap_or_else(|| "That's one of Hearth (C:)'s names, not a folder".into())); }
    if s.contains('\0') { return fail("That name can't be used"); }
    let (p, roots) = (norm(s), write_roots());
    if !roots.iter().any(|r| under(&p, r)) {
        let why = if under(&p, "/usr") || under(&p, "/var/lib") { super::letters::view_refusal(&p) } else { String::new() };
        return fail(if why.is_empty() { "Hearth Files only changes things in your home folder, on USB drives and SD cards, and in /tmp".into() } else { why });
    }
    if !root_too && roots.contains(&p) { return fail("That folder can't be changed"); }
    Ok(p)
}
pub fn valid_name(n: &str) -> Res<&str> {
    if n.is_empty() || n == "." || n == ".." || n.contains(['/', '\0']) { return fail("That name can't be used"); }
    if py::to_bytes(n).len() > 255 { return fail("That name is too long"); }
    Ok(n)
}

pub static EXTRA_TYPES: &[(&str, &str)] = &[
    (".mkv", "video/x-matroska"), (".webm", "video/webm"), (".mp4", "video/mp4"), (".m4v", "video/mp4"), (".mov", "video/quicktime"),
    (".flac", "audio/flac"), (".opus", "audio/ogg"), (".ogg", "audio/ogg"), (".m4a", "audio/mp4"), (".mp3", "audio/mpeg"),
    (".webp", "image/webp"), (".avif", "image/avif"), (".heic", "image/heic"), (".jxl", "image/jxl"), (".svg", "image/svg+xml"),
    (".7z", "application/x-7z-compressed"), (".rar", "application/vnd.rar"), (".zst", "application/zstd"),
    (".xz", "application/x-xz"), (".iso", "application/x-iso9660-image"), (".appimage", "application/vnd.appimage"),
    (".desktop", "application/x-desktop"), (".exe", "application/x-ms-dos-executable"), (".msi", "application/x-msi"),
    (".sh", "application/x-shellscript"), (".md", "text/markdown"), (".json", "application/json"), (".log", "text/plain"),
    (".nsp", "application/octet-stream"), (".xci", "application/octet-stream"), (".rpm", "application/x-rpm"),
    (".flatpakref", "application/vnd.flatpak.ref"), (".deb", "application/vnd.debian.binary-package"), (".txt", "text/plain"), (".png", "image/png"),
    (".jpg", "image/jpeg"), (".jpeg", "image/jpeg"), (".gif", "image/gif"), (".pdf", "application/pdf"), (".zip", "application/zip"),
];
pub fn ext_of(p: &str) -> String { splitext(p).1.to_lowercase() }
/// The type a name says it is.
pub fn mime_of(p: &str, dir: bool) -> String {
    if dir { return "inode/directory".into(); }
    let e = ext_of(p);
    if let Some(t) = EXTRA_TYPES.iter().find(|t| t.0 == e) { return t.1.into(); }
    py::mimes::guess(basename(p)).unwrap_or_else(|| "application/octet-stream".into())
}
/// The type GLib would use (it looks inside the file), or the guess from the name.
pub fn sniff_mime(p: &str) -> String {
    if isdir(p) { return "inode/directory".into(); }
    if run::has("gio") {
        if let Ok(r) = run::run(&["gio", "info", "-a", "standard::content-type", "--", p], 4.0) {
            // The last match line that is the attribute itself: a file's own name is printed above it.
            if let Some(t) = r.out.lines().rev().find_map(|l| l.trim_start().strip_prefix("standard::content-type:")).and_then(|t| t.split_whitespace().next()) { return t.into(); }
        }
    }
    mime_of(p, false)
}

/// One item as the lists show it; None when it isn't there.
pub fn entry(p: &str, name: &str) -> Option<J> {
    let l = lstat(p).ok()?;
    let link = l.file_type().is_symlink();
    let st = if link { stat(p).unwrap_or(l) } else { l };         // a broken link: shown as the link itself
    let dir = st.is_dir();
    let mut e = obj! {"name" => name, "path" => p, "dir" => dir, "size" => if dir { 0 } else { st.size() }, "mtime" => st.mtime(),
        "mime" => mime_of(name, dir), "isLink" => link, "hidden" => name.starts_with('.')};
    if st.is_file() && st.mode() & 0o111 != 0 { e.set("exec", true); }
    let net = p.starts_with(&(gvfs_root() + "/"));
    if dir && !net && p != gvfs_root() && isfile(&join(p, ".briefcase.json")) { e.set("briefcase", briefcase_look(p)); }
    // Tags (user.xdg.tags, Dolphin's too). Not on network folders: a round trip per file there.
    if !net {
        if let Some(t) = getxattr(p, "user.xdg.tags") {
            let t: Vec<String> = py::lossy(&t).split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            if !t.is_empty() { e.set("tags", t); }
        }
    }
    Some(e)
}
/// A folder that is a Briefcase: its look and whether it's locked.
pub fn briefcase_look(p: &str) -> J {
    let Some(d) = std::fs::read(py::p(&join(p, ".briefcase.json"))).ok().and_then(|b| json::loads_bytes(&b)) else {
        return obj! {"icon" => "briefcase", "color" => "accent", "badge" => "", "locked" => false};
    };
    let l = d.get("look");
    let or = |k: &str, d: &str| if l.get(k).truthy() { l.get(k).clone() } else { J::from(d) };
    obj! {"icon" => or("icon", "briefcase"), "color" => or("color", "accent"), "badge" => or("badge", ""), "name" => or("name", ""),
        "locked" => d.get("locked").truthy(), "view" => or("view", ""), "sort" => or("sort", "")}
}

/// XDG's own folders (~/.config/user-dirs.dirs).
pub fn user_dirs() -> Vec<(String, String)> {
    let h = home();
    let Ok(b) = std::fs::read(py::p(&join(&config_dir(), "user-dirs.dirs"))) else { return vec![] };
    py::from_bytes(&b).lines().filter_map(|l| {
        let (k, v) = l.trim().split_once('=')?;
        let k = k.trim_end().strip_prefix("XDG_")?.strip_suffix("_DIR")?;
        let v = v.trim_start().strip_prefix('"')?.strip_suffix('"')?.replace("$HOME", &h);
        Some((k.to_string(), normpath(&join(&h, &v))))
    }).collect()
}
pub fn user_dir(key: &str) -> Option<String> { user_dirs().into_iter().rev().find(|d| d.0 == key).map(|d| d.1) }
pub fn config_dir() -> String { py::env("XDG_CONFIG_HOME").unwrap_or_else(|| join(&home(), ".config")) }
pub fn data_home() -> String { py::env("XDG_DATA_HOME").unwrap_or_else(|| joins(&home(), &[".local", "share"])) }
pub fn cache_home() -> String { py::env("XDG_CACHE_HOME").unwrap_or_else(|| join(&home(), ".cache")) }

/// Python's re-made answers for a number of bytes: "1.5 GB".
pub fn human(n: u64) -> String {
    let mut v = n as f64;
    for u in ["bytes", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 || u == "TB" { return if u == "bytes" { format!("{n} bytes") } else { format!("{v:.1} {u}") }; }
        v /= 1024.0;
    }
    unreachable!()
}
/// Starts an app and leaves it be.
pub fn spawn<S: AsRef<str>>(argv: &[S], cwd: Option<&str>) -> Res<()> {
    let mut c = run::command(argv);
    if let Some(d) = cwd { c.current_dir(py::p(d)); }
    run::detached(c).map(drop).or_else(|e| fail(format!("Couldn't start {}: {}", basename(argv[0].as_ref()), py::strerror(code(&e)))))
}
