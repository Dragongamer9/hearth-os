//! The commands. Each function is the Python one's twin (same name where it helps), giving the same JSON.

use serde_json::{json, Map, Value};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::settings_file;

pub enum Fail {
    Usage,
    Say(String),
}

type R = Result<Value, Fail>;

fn fail<T>(s: impl Into<String>) -> Result<T, Fail> {
    Err(Fail::Say(s.into()))
}

pub const USAGE: &str = "usage: hearth-files list PATH [--hidden] | places | this-pc | letter-set KEY LETTER | cdrive | mkdir PATH | \
rename PATH NEWNAME | trash PATH... | restore PATH... | untrash PATH... | empty-trash | delete PATH... | new-file PATH | \
recent | bookmarks | bookmark-add PATH [LABEL] | bookmark-remove PATH | prefs | prefs-set JSON | \
copy|move SRC... DEST [--decide JSON] [--default rename|replace|skip] | conflicts SRC... DEST | link SRC... DEST | \
watch [--once] PATH  (Rust: PARITY.md)";

// ---------------------------------------------------------------------- where things are
pub fn home() -> String {
    std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "/".into())
}

pub fn user() -> String {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if !pw.is_null() {
            return std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().to_string();
        }
    }
    std::env::var("USER").unwrap_or_default()
}

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

fn media_bases() -> Vec<String> {
    let u = user();
    vec![format!("/run/media/{u}"), format!("/media/{u}")]
}

fn runtime_dir() -> String {
    std::env::var("XDG_RUNTIME_DIR").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| format!("/run/user/{}", uid()))
}

fn gvfs_root() -> String {
    format!("{}/gvfs", runtime_dir())
}

fn realpath(p: &str) -> String {
    // Python's os.path.realpath: as far as the path exists, links resolved; the rest kept
    if let Ok(r) = std::fs::canonicalize(p) {
        return r.to_string_lossy().to_string();
    }
    let path = Path::new(p);
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => {
            let rp = realpath(&parent.to_string_lossy());
            join(&rp, &name.to_string_lossy())
        }
        _ => p.to_string(),
    }
}

fn join(a: &str, b: &str) -> String {
    if b.starts_with('/') {
        return b.to_string();
    }
    if a.ends_with('/') { format!("{a}{b}") } else { format!("{a}/{b}") }
}

fn dirname(p: &str) -> String {
    match p.rfind('/') {
        Some(0) => "/".into(),
        Some(i) => p[..i].to_string(),
        None => String::new(),
    }
}

fn basename(p: &str) -> String {
    p.rsplit('/').next().unwrap_or("").to_string()
}

/// Python's abspath(expanduser(p)): ~ expanded, made absolute, . and .. folded.
fn abspath(p: &str) -> String {
    let p = if p == "~" { home() } else if let Some(r) = p.strip_prefix("~/") { join(&home(), r) } else { p.to_string() };
    let p = if p.starts_with('/') { p } else { join(&std::env::current_dir().map(|d| d.to_string_lossy().to_string()).unwrap_or("/".into()), &p) };
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            x => parts.push(x),
        }
    }
    format!("/{}", parts.join("/"))
}

fn write_roots() -> Vec<String> {
    let mut roots: Vec<String> = Vec::new();
    for r in [home()].into_iter().chain(media_bases()).chain(["/tmp".to_string(), gvfs_root()]) {
        let rr = realpath(&r);
        if !roots.contains(&rr) {
            roots.push(rr);
        }
    }
    roots
}

/// Absolute; the folders leading to it resolved, the last part (maybe a link) left alone.
fn norm(path: &str) -> String {
    let p = abspath(path);
    if p == "/" {
        return p;
    }
    join(&realpath(&dirname(&p)), &basename(&p))
}

fn under(path: &str, root: &str) -> bool {
    path == root || path.starts_with(&format!("{}/", root.trim_end_matches('/')))
}

fn allowed(path: &str) -> bool {
    let p = norm(path);
    write_roots().iter().any(|r| under(&p, r))
}

fn check_writable(path: &str, allow_root: bool) -> Result<String, Fail> {
    if path.starts_with("hearth:c") {
        return fail("That's one of Hearth (C:)'s names, not a folder");
    }
    let p = norm(path);
    let roots = write_roots();
    if !roots.iter().any(|r| under(&p, r)) {
        // hearth_drive_letters.view_refusal
        let a = abspath(path);
        if under(&a, "/usr") {
            return fail("Windows (C:\\Windows) is Hearth itself: look only. Each update replaces it all at once.");
        }
        if under(&a, "/var/lib") {
            return fail("ProgramData (C:\\ProgramData) is look only: what apps keep there is changed by the apps themselves.");
        }
        return fail("Hearth Files only changes things in your home folder, on USB drives and SD cards, and in /tmp");
    }
    if !allow_root && roots.contains(&p) {
        return fail("That folder can't be changed");
    }
    Ok(p)
}

fn lexists(p: &str) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

fn is_dir(p: &str) -> bool {
    Path::new(p).is_dir()
}

fn quoted(p: &str) -> String {
    format!("“{}”", basename(p))
}

/// An error in plain words (friendly()).
fn friendly(e: &std::io::Error, path: Option<&str>) -> String {
    let name = quoted(path.unwrap_or(""));
    match e.raw_os_error() {
        Some(libc::EACCES) | Some(libc::EPERM) => {
            if path.is_some() { format!("You don't have permission to change {name}") } else { "You don't have permission to do that".into() }
        }
        Some(libc::ENOENT) => format!("{name} isn't there any more"),
        Some(libc::ENOSPC) => "The drive is full".into(),
        Some(libc::EROFS) => "This drive is read-only".into(),
        Some(libc::EFBIG) => format!("{name} is bigger than 4 GB, which this drive's format (FAT32) can't hold"),
        Some(libc::EINVAL) => format!("This drive can't hold a file named {name}"),
        Some(libc::ENOTEMPTY) => format!("{name} isn't empty"),
        Some(libc::EEXIST) => format!("There's already something called {name} here"),
        Some(libc::ENAMETOOLONG) => "That name is too long".into(),
        Some(libc::EBUSY) => format!("{name} is in use"),
        _ => {
            let s = e.to_string();
            let s = s.split(" (os error").next().unwrap_or(&s).to_string();
            if path.is_some() { format!("{s} ({name})") } else { s }
        }
    }
}

const EXTRA_TYPES: &[(&str, &str)] = &[
    (".mkv", "video/x-matroska"), (".webm", "video/webm"), (".mp4", "video/mp4"), (".m4v", "video/mp4"), (".mov", "video/quicktime"),
    (".flac", "audio/flac"), (".opus", "audio/ogg"), (".ogg", "audio/ogg"), (".m4a", "audio/mp4"), (".mp3", "audio/mpeg"),
    (".webp", "image/webp"), (".avif", "image/avif"), (".heic", "image/heic"), (".jxl", "image/jxl"), (".svg", "image/svg+xml"),
    (".7z", "application/x-7z-compressed"), (".rar", "application/vnd.rar"), (".zst", "application/zstd"),
    (".xz", "application/x-xz"), (".iso", "application/x-iso9660-image"), (".appimage", "application/vnd.appimage"),
    (".desktop", "application/x-desktop"), (".exe", "application/x-ms-dos-executable"), (".msi", "application/x-msi"),
    (".sh", "application/x-shellscript"), (".md", "text/markdown"), (".json", "application/json"), (".log", "text/plain"),
    (".nsp", "application/octet-stream"), (".xci", "application/octet-stream"), (".rpm", "application/x-rpm"),
    (".flatpakref", "application/vnd.flatpak.ref"), (".deb", "application/vnd.debian.binary-package"), (".txt", "text/plain"),
    (".png", "image/png"), (".jpg", "image/jpeg"), (".jpeg", "image/jpeg"), (".gif", "image/gif"), (".pdf", "application/pdf"),
    (".zip", "application/zip"),
];

/// Python's os.path.splitext's extension, lower case ("" for ".bashrc").
fn ext_of(name: &str) -> String {
    let base = basename(name);
    let stripped = base.trim_start_matches('.');
    match stripped.rfind('.') {
        Some(i) => stripped[i..].to_lowercase(),
        None => String::new(),
    }
}

fn mime_of(name: &str, isdir: bool) -> String {
    if isdir {
        return "inode/directory".into();
    }
    let ext = ext_of(name);
    if let Some((_, t)) = EXTRA_TYPES.iter().find(|(e, _)| *e == ext) {
        return t.to_string();
    }
    if ext.is_empty() {
        return "application/octet-stream".into();
    }
    mime_guess::from_ext(&ext[1..]).first_raw().unwrap_or("application/octet-stream").to_string()
}

fn free_space(p: &str) -> (Value, Value) {
    let Ok(c) = std::ffi::CString::new(p) else { return (Value::Null, Value::Null) };
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return (Value::Null, Value::Null);
    }
    (json!(s.f_bavail as u64 * s.f_frsize as u64), json!(s.f_blocks as u64 * s.f_frsize as u64))
}

// ---------------------------------------------------------------------- listing
fn xattr_tags(p: &str) -> Vec<String> {
    let (Ok(c), Ok(n)) = (std::ffi::CString::new(p), std::ffi::CString::new("user.xdg.tags")) else { return vec![] };
    let mut buf = vec![0u8; 4096];
    let len = unsafe { libc::lgetxattr(c.as_ptr(), n.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
    if len <= 0 {
        return vec![];
    }
    String::from_utf8_lossy(&buf[..len as usize]).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn entry(path: &str, name: &str) -> Option<Value> {
    let lst = std::fs::symlink_metadata(path).ok()?;
    let link = lst.file_type().is_symlink();
    let st = if link { std::fs::metadata(path).unwrap_or(lst.clone()) } else { lst };
    let isdir = st.is_dir();
    let mut e = json!({"name": name, "path": path, "dir": isdir, "size": if isdir { 0 } else { st.len() }, "mtime": st.mtime(),
        "mime": mime_of(name, isdir), "isLink": link, "hidden": name.starts_with('.')});
    if !isdir && st.mode() & 0o111 != 0 && st.is_file() {
        e["exec"] = json!(true);
    }
    if !path.starts_with(&format!("{}/", gvfs_root())) {
        let tags = xattr_tags(path);
        if !tags.is_empty() {
            e["tags"] = json!(tags);
        }
    }
    Some(e)
}

fn home_trash() -> String {
    let base = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&home(), ".local/share"));
    join(&base, "Trash")
}

fn trash_info_for(files_path: &str) -> (String, Option<String>) {
    let files_dir = dirname(files_path);
    let trash = dirname(&files_dir);
    let info = join(&join(&trash, "info"), &format!("{}.trashinfo", basename(files_path)));
    let top = if realpath(&trash) == realpath(&home_trash()) { None } else { Some(dirname(&trash)) };
    (info, top)
}

fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// quote() with hearth-files' safe characters (file_uri and trash infos).
fn quote(s: &str, safe: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "_.-~".contains(c) || safe.contains(c) {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn file_uri(p: &str) -> String {
    format!("file://{}", quote(p, "/!$&'()*+,;=:@~-._"))
}

fn read_trash_info(info: &str, top: Option<&str>) -> (Option<String>, Option<String>) {
    let Ok(text) = std::fs::read_to_string(info) else { return (None, None) };
    let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string());
    let mut orig = get("Path=").map(|p| unquote(&p));
    if let (Some(o), Some(t)) = (&orig, top) {
        if !o.starts_with('/') {
            orig = Some(join(t, o));
        }
    }
    (orig, get("DeletionDate="))
}

fn list_dir(path: &str, hidden: bool) -> R {
    let mut p = abspath(if path.is_empty() { "~" } else { path });
    let mut select = None;
    if lexists(&p) && !is_dir(&p) {
        select = Some(basename(&p));
        p = dirname(&p);
    }
    if !is_dir(&p) {
        return fail("This folder isn't there any more");
    }
    let rd = match std::fs::read_dir(&p) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return fail("You don't have permission to open this folder"),
        Err(e) => return fail(friendly(&e, None)),
    };
    let trash_view = realpath(&p) == realpath(&join(&home_trash(), "files"));
    let mut entries = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !hidden && name.starts_with('.') && Some(&name) != select.as_ref() {
            continue;
        }
        let Some(mut en) = entry(&join(&p, &name), &name) else { continue };
        if trash_view {
            let (info, top) = trash_info_for(en["path"].as_str().unwrap_or(""));
            let (orig, when) = read_trash_info(&info, top.as_deref());
            en["origPath"] = json!(orig);
            en["deleted"] = json!(when);
        }
        entries.push(en);
    }
    let (free, total) = free_space(&p);
    let c = std::ffi::CString::new(p.clone()).unwrap_or_default();
    let writable = allowed(&p) && unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0;
    let mut out = json!({"path": p, "name": if p == "/" { "/".into() } else { basename(&p) }, "parent": if p != "/" { json!(dirname(&p)) } else { Value::Null },
        "writable": writable, "trash": trash_view, "entries": entries, "free": free, "total": total});
    if let Some(s) = select {
        out["select"] = json!(s);
    }
    Ok(out)
}

fn user_dirs() -> Map<String, Value> {
    let h = home();
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&h, ".config"));
    let mut out = Map::new();
    if let Ok(t) = std::fs::read_to_string(join(&cfg, "user-dirs.dirs")) {
        for line in t.lines() {
            let l = line.trim();
            let Some(rest) = l.strip_prefix("XDG_") else { continue };
            let Some((key, val)) = rest.split_once('=') else { continue };
            let Some(key) = key.trim().strip_suffix("_DIR") else { continue };
            let v = val.trim().trim_matches('"').replace("$HOME", &h);
            let v = if v.starts_with('/') { v } else { join(&h, &v) };
            out.insert(key.to_string(), json!(abspath(&v)));
        }
    }
    out
}

const FOLDERS: [(&str, &str, &str); 6] = [("DESKTOP", "Desktop", "desktop"), ("DOCUMENTS", "Documents", "documents"), ("DOWNLOAD", "Downloads", "downloads"), ("PICTURES", "Pictures", "pictures"), ("VIDEOS", "Videos", "videos"), ("MUSIC", "Music", "music")];

fn xdg_or(xdg: &Map<String, Value>, key: &str, fallback: &str) -> String {
    xdg.get(key).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| join(&home(), fallback))
}

fn steam_roots() -> Vec<String> {
    let h = home();
    vec![join(&h, ".local/share/Steam"), join(&h, ".steam/steam"), join(&h, ".var/app/com.valvesoftware.Steam/.local/share/Steam")]
}

fn steam_libraries() -> Vec<String> {
    let mut libs = Vec::new();
    let mut seen = Vec::new();
    for root in steam_roots() {
        let mut cands = vec![root.clone()];
        if let Ok(t) = std::fs::read_to_string(join(&root, "steamapps/libraryfolders.vdf")) {
            for l in t.lines() {
                let l = l.trim();
                if let Some(rest) = l.strip_prefix("\"path\"") {
                    let v = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    cands.push(v);
                }
            }
        }
        for c in cands {
            let common = join(&c, "steamapps/common");
            let real = realpath(&common);
            if is_dir(&common) && !seen.contains(&real) {
                seen.push(real);
                libs.push(c);
            }
        }
    }
    libs
}

fn steam_root() -> String {
    steam_roots().into_iter().find(|r| is_dir(&join(r, "steamapps")) || Path::new(&join(r, "steam.sh")).is_file()).unwrap_or_default()
}

fn bookmarks_file() -> String {
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&home(), ".config"));
    join(&cfg, "gtk-3.0/bookmarks")
}

fn read_bookmarks() -> Vec<(String, String)> {
    let Ok(t) = std::fs::read_to_string(bookmarks_file()) else { return vec![] };
    t.lines()
        .filter(|l| l.starts_with("file://"))
        .map(|l| {
            let (uri, label) = l.split_once(' ').unwrap_or((l, ""));
            let path = uri.trim_start_matches("file://");
            let path = path.find('/').map(|i| &path[i..]).unwrap_or(path);
            (unquote(path.split(['?', '#']).next().unwrap_or(path)), label.trim().to_string())
        })
        .collect()
}

fn write_bookmarks(items: &[(String, String)]) -> Result<(), Fail> {
    let f = bookmarks_file();
    let _ = std::fs::create_dir_all(dirname(&f));
    let text: String = items.iter().map(|(p, l)| format!("{}{}\n", file_uri(p), if l.is_empty() { String::new() } else { format!(" {l}") })).collect();
    let tmp = format!("{f}.hearth-tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &f)).map_err(|e| Fail::Say(friendly(&e, None)))
}

fn place_key(p: &str) -> String {
    let p = p.strip_prefix("file://").map(unquote).unwrap_or_else(|| p.to_string());
    let p = p.trim_end_matches('/');
    realpath(if p.is_empty() { "/" } else { p })
}

fn bookmark_places() -> Vec<Value> {
    read_bookmarks()
        .into_iter()
        .filter(|(p, _)| is_dir(p))
        .map(|(p, label)| {
            let l = if label.is_empty() { let b = basename(p.trim_end_matches('/')); if b.is_empty() { p.clone() } else { b } } else { label };
            json!({"id": format!("bookmark:{p}"), "label": l, "path": p, "kind": "folder", "section": "bookmarks", "bookmark": true})
        })
        .collect()
}

// ---------------------------------------------------------------------- drives and their letters
fn mounts() -> Vec<(String, String, String)> {
    let t = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    // /proc/mounts writes a space as \040 (and so on, in octal)
    let unescape = |s: &str| {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'\\' && i + 3 < b.len() {
                if let Some(v) = std::str::from_utf8(&b[i + 1..i + 4]).ok().and_then(|o| u8::from_str_radix(o, 8).ok()) {
                    out.push(v);
                    i += 4;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).to_string()
    };
    t.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split_whitespace().collect();
            (p.len() >= 3).then(|| (unescape(p[1]), p[0].to_string(), p[2].to_string()))
        })
        .collect()
}

const SYSTEM_MOUNTS: [&str; 11] = ["/", "/sysroot", "/var", "/home", "/var/home", "/usr", "/etc", "/boot", "/boot/efi", "/efi", "/root"];
const REAL_FS: [&str; 18] = ["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "ntfs", "ntfs3", "exfat", "vfat", "fuseblk", "jfs", "reiserfs", "bcachefs", "hfsplus", "udf", "iso9660", "zfs"];
const SYSTEM_TOP: [&str; 25] = ["", "proc", "sys", "dev", "run", "tmp", "boot", "sysroot", "usr", "etc", "var", "home", "root", "opt", "srv", "snap", "efi", "ostree", "nix", "gnu", "lib", "lib64", "bin", "sbin", "composefs"];

/// What lsblk would say about a device: its file system's UUID and label (udev's /dev/disk/by-uuid and by-label,
/// or Hearth from scratch's hearth-drives list), whether it's on USB, and whether its disk is removable.
struct DevInfo {
    uuid: String,
    label: String,
    usb: bool,
    rm: bool,
}

fn udev_name(n: &str) -> String {
    // udev writes "My Stick" as My\x20Stick
    let mut out = Vec::new();
    let b = n.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' {
            if let Some(v) = std::str::from_utf8(&b[i + 2..i + 4]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn by(dir: &str, dev: &str) -> String {
    let Ok(want) = std::fs::canonicalize(dev) else { return String::new() };
    std::fs::read_dir(dir)
        .ok()
        .and_then(|rd| rd.flatten().find(|e| std::fs::canonicalize(e.path()).ok().as_ref() == Some(&want)).map(|e| udev_name(&e.file_name().to_string_lossy())))
        .unwrap_or_default()
}

fn dev_info(dev: &str, known: &[Value]) -> DevInfo {
    let name = basename(dev);
    let sys = std::fs::canonicalize(format!("/sys/class/block/{name}")).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let disk = if Path::new(&sys).join("partition").exists() { dirname(&sys) } else { sys.clone() };
    let rm = ["removable"].iter().any(|f| std::fs::read_to_string(join(&disk, f)).map(|t| t.trim() == "1").unwrap_or(false));
    let mut d = DevInfo { uuid: by("/dev/disk/by-uuid", dev), label: by("/dev/disk/by-label", dev), usb: sys.contains("/usb"), rm };
    if let Some(k) = known.iter().find(|k| k["device"].as_str() == Some(dev)) {
        if d.uuid.is_empty() {
            d.uuid = k["key"].as_str().and_then(|k| k.strip_prefix("uuid:")).unwrap_or("").to_string();
        }
        if d.label.is_empty() {
            d.label = k["name"].as_str().unwrap_or("").to_string();
        }
        d.usb |= k["cat"].as_str() == Some("usb");
    }
    d
}
const DRIVE_BASES: [&str; 4] = ["/run/media/", "/media/", "/mnt/", "/var/mnt/"];

fn drive_names(cat: &str) -> &'static str {
    match cat {
        "drive" => "Local Disk",
        "games" | "steam" => "Games",
        "usb" => "USB drive",
        "sd" => "SD card",
        _ => "CD/DVD drive",
    }
}

fn drive_rank(cat: &str) -> u8 {
    match cat {
        "drive" => 1,
        "games" => 2,
        "steam" => 3,
        "usb" => 4,
        "sd" => 5,
        "optical" => 6,
        _ => 9,
    }
}

pub fn system_drive() -> Value {
    let (free, total) = free_space(&home());
    json!({"id": "drive:system", "key": "system", "name": "Hearth", "letter": "C", "label": "Hearth (C:)", "path": "/",
        "kind": "system", "cat": "system", "sub": "Hearth OS", "section": "drives", "free": free, "total": total,
        "removable": false, "mounted": true, "system": true})
}

/// What hearth-drives (Hearth from scratch) knows about a mounted drive: key, name, cat.
fn known_drives() -> Vec<Value> {
    std::fs::read_to_string("/run/hearth/drives.json").ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default()
}

fn letters_file() -> PathBuf {
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&home(), ".config"));
    PathBuf::from(join(&cfg, "hearth/drive-letters.json"))
}

const LETTERS: &str = "DEFGHIJKLMNOPQRSTUVWXY";

fn letter_drives(m: &Map<String, Value>) -> Map<String, Value> {
    m.get("drives")
        .and_then(Value::as_object)
        .map(|d| {
            d.iter()
                .filter(|(_, v)| v.get("letter").and_then(Value::as_str).is_some_and(|l| l.len() == 1 && LETTERS.contains(&l.to_uppercase())))
                .map(|(k, v)| {
                    let mut v = v.clone();
                    let l = v["letter"].as_str().unwrap_or("").to_uppercase();
                    v["letter"] = json!(l);
                    (k.clone(), v)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn letters_load() -> Map<String, Value> {
    letter_drives(&settings_file::read(&letters_file()).map().unwrap_or_default())
}

fn next_free(d: &Map<String, Value>) -> Option<char> {
    let taken: Vec<String> = d.values().filter_map(|v| v["letter"].as_str().map(str::to_string)).collect();
    LETTERS.chars().find(|c| !taken.contains(&c.to_string()))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A drive's name in the letters' list: its file system's number, or where it's opened when it has none. A copy of a
/// drive has the number of the one it was made from: the second one here is told apart by its place, so they never share a letter.
fn drive_key(uuid: &str, place: &str, taken: impl Fn(&str) -> bool) -> String {
    let k = if uuid.is_empty() { format!("mount:{place}") } else { format!("uuid:{uuid}") };
    if taken(&k) { format!("{k}@{place}") } else { k }
}

/// hearth_drive_letters.assign: letters for SEEN (key, name, path, kind) in order, the file written only for a drive
/// seen the first time or one whose place moved.
fn assign(seen: &[(String, String, String, String)]) -> Map<String, Value> {
    let seen: Vec<_> = seen.iter().filter(|s| !s.0.is_empty() && s.0 != "system").collect();
    let mut drives = letters_load();
    let todo: Vec<_> = seen.iter().filter(|s| !drives.contains_key(&s.0) || (!s.2.is_empty() && drives[&s.0]["path"].as_str() != Some(&s.2))).collect();
    if !todo.is_empty() && (next_free(&drives).is_some() || todo.iter().any(|s| drives.contains_key(&s.0))) {
        let r = settings_file::update_json(&letters_file(), |m| {
            let mut d = letter_drives(m);
            for s in &todo {
                if let Some(v) = d.get_mut(&s.0) {
                    if !s.2.is_empty() {
                        v["path"] = json!(s.2);
                    }
                    continue;
                }
                let Some(l) = next_free(&d) else { continue };
                d.insert(s.0.clone(), json!({"letter": l.to_string(), "name": s.1, "path": s.2, "kind": s.3, "since": now()}));
            }
            m.insert("drives".into(), Value::Object(d.clone()));
            m.entry("version").or_insert(json!(1));
            d
        });
        if let Ok((_, d)) = r {
            drives = d;
        }
    }
    seen.iter().map(|s| (s.0.clone(), drives.get(&s.0).map(|v| v["letter"].clone()).unwrap_or(Value::Null))).collect()
}

fn pc_drives() -> Vec<Value> {
    let ms = mounts();
    let sys_devs: Vec<String> = ms.iter().filter(|(mp, dev, _)| SYSTEM_MOUNTS.contains(&mp.as_str()) && dev.starts_with("/dev/")).map(|m| m.1.clone()).collect();
    let known = known_drives();
    let bases = media_bases();
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut sorted = ms.clone();
    sorted.sort_by_key(|m| m.0.len());
    let mut seen_dev: Vec<String> = Vec::new();
    for (mp, dev, fs) in &sorted {
        // drive_candidate()
        if SYSTEM_MOUNTS.contains(&mp.as_str()) || !dev.starts_with("/dev/") || dev.starts_with("/dev/loop") || dev.starts_with("/dev/zram") || dev.starts_with("/dev/ram") {
            continue;
        }
        if sys_devs.contains(dev) || (!fs.is_empty() && !REAL_FS.contains(&fs.as_str())) {
            continue;
        }
        let ok = DRIVE_BASES.iter().any(|b| mp.starts_with(b)) || (mp.contains('/') && !SYSTEM_TOP.contains(&mp.split('/').nth(1).unwrap_or("")));
        if !ok || found.iter().any(|f| &f.0 == mp) || seen_dev.contains(dev) {
            continue;
        }
        seen_dev.push(dev.clone());
        found.push((mp.clone(), dev.clone(), fs.clone()));
    }
    for base in &bases {
        let mut names: Vec<String> = std::fs::read_dir(base).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        names.sort();
        for n in names {
            let p = join(base, &n);
            if is_dir(&p) && !found.iter().any(|f| f.0 == p) {
                let m = ms.iter().find(|m| m.0 == p);
                found.push((p, m.map(|m| m.1.clone()).unwrap_or_default(), m.map(|m| m.2.clone()).unwrap_or_default()));
            }
        }
    }
    let libs = steam_libraries();
    for lib in &libs {
        let mp = mount_point(lib);
        let dev = ms.iter().find(|m| m.0 == mp).map(|m| m.1.clone()).unwrap_or_default();
        if mp != "/" && !SYSTEM_MOUNTS.contains(&mp.as_str()) && !sys_devs.contains(&dev) && !found.iter().any(|f| f.0 == mp) && !(dev.starts_with("/dev/") && seen_dev.contains(&dev)) {
            found.push((mp.clone(), dev, ms.iter().find(|m| m.0 == mp).map(|m| m.2.clone()).unwrap_or_default()));
        }
    }
    let mut out = Vec::new();
    for (mp, dev, fs) in found {
        let d = dev_info(&dev, &known);
        let removable = bases.iter().any(|b| under(&mp, &realpath(b)) || under(&mp, b));
        let cat = if dev.contains("mmcblk") {
            "sd".to_string()
        } else if dev.starts_with("/dev/sr") {
            "optical".into()
        } else if d.usb || (d.rm && removable) {
            "usb".into()
        } else if mp.starts_with("/mnt/games-") || mp.starts_with("/var/mnt/games-") {
            "games".into()
        } else if libs.iter().any(|l| under(&realpath(l), &realpath(&mp))) || is_dir(&join(&mp, "SteamLibrary/steamapps")) {
            "steam".into()
        } else {
            "drive".into()
        };
        let label = d.label.trim().to_string();
        let name = if !label.is_empty() { label } else if removable { basename(&mp) } else { drive_names(&cat).to_string() };
        let (free, total) = free_space(&mp);
        let key = drive_key(&d.uuid, &mp, |k| out.iter().any(|x| x["key"] == k));
        let sub = match cat.as_str() {
            "sd" => "SD card",
            "usb" => "USB drive",
            "games" => "Games drive",
            "steam" => "Steam library",
            "optical" => "CD/DVD drive",
            _ => "Drive",
        };
        let kind = if cat == "steam" { "games".to_string() } else { cat.clone() };
        out.push(json!({"id": format!("drive:{mp}"), "key": key, "name": name, "path": mp, "device": dev, "kind": kind, "cat": cat, "sub": sub,
            "section": "drives", "free": free, "total": total, "removable": removable, "mounted": true, "fs": if fs.is_empty() { json!("") } else { json!(fs) }}));
    }
    out.sort_by_key(|x| (drive_rank(x["cat"].as_str().unwrap_or("")), !x["mounted"].as_bool().unwrap_or(true)));
    let seen: Vec<_> = out
        .iter()
        .map(|x| (x["key"].as_str().unwrap_or("").to_string(), x["name"].as_str().unwrap_or("").to_string(), x["path"].as_str().unwrap_or("").to_string(), x["cat"].as_str().unwrap_or("").to_string()))
        .collect();
    let got = assign(&seen);
    for x in &mut out {
        let l = got.get(x["key"].as_str().unwrap_or("")).cloned().unwrap_or(Value::Null);
        x["label"] = match l.as_str() {
            Some(l) => json!(format!("{} ({l}:)", x["name"].as_str().unwrap_or(""))),
            None => x["name"].clone(),
        };
        x["letter"] = l;
    }
    out
}

fn pc_folders() -> Vec<Value> {
    let h = home();
    let xdg = user_dirs();
    let mut out = Vec::new();
    for (key, kind, fallback) in [("DESKTOP", "desktop", "Desktop"), ("DOCUMENTS", "documents", "Documents"), ("DOWNLOAD", "downloads", "Downloads"), ("PICTURES", "pictures", "Pictures"), ("MUSIC", "music", "Music"), ("VIDEOS", "videos", "Videos")] {
        let p = xdg_or(&xdg, key, fallback);
        if is_dir(&p) && realpath(&p) != realpath(&h) {
            let b = basename(p.trim_end_matches('/'));
            out.push(json!({"id": kind, "label": if b.is_empty() { fallback.to_string() } else { b }, "path": p, "kind": kind}));
        }
    }
    out
}

fn this_pc() -> R {
    let mut drives = vec![system_drive()];
    drives.extend(pc_drives());
    let taken: Map<String, Value> = letters_load().values().map(|v| (v["letter"].as_str().unwrap_or("").to_string(), json!(v["name"].as_str().unwrap_or("")))).collect();
    Ok(json!({"folders": pc_folders(), "drives": drives, "network": [], "home": home(), "user": user(), "taken": taken}))
}

fn letter_set(key: &str, letter: &str) -> R {
    let letter = letter.trim().trim_end_matches(':').to_uppercase();
    if key == "system" || letter == "C" {
        return fail("C: is always Hearth, the drive Hearth runs from");
    }
    if letter.len() != 1 || !LETTERS.contains(&letter) {
        return fail("Pick a letter from D: to Y: (Z: is how Windows apps see the whole system)");
    }
    if key.is_empty() || key.len() > 600 {
        return fail("Not a drive");
    }
    let r = settings_file::update_json(&letters_file(), |m| {
        let mut d = letter_drives(m);
        if let Some((_, v)) = d.iter().find(|(k, v)| k.as_str() != key && v["letter"].as_str() == Some(&letter)) {
            return Err(format!("{letter}: is already used by {}", v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or("another drive")));
        }
        let mut cur = d.get(key).cloned().unwrap_or_else(|| json!({"name": "", "path": "", "kind": "", "since": now()}));
        cur["letter"] = json!(letter);
        cur["user"] = json!(true);
        d.insert(key.to_string(), cur);
        m.insert("drives".into(), Value::Object(d));
        m.entry("version").or_insert(json!(1));
        Ok(())
    });
    match r {
        Ok((_, Ok(()))) => Ok(json!({"ok": true, "key": key, "letter": letter})),
        Ok((_, Err(e))) => fail(e),
        Err(e) => fail(friendly(&e, None)),
    }
}

fn places() -> R {
    let h = home();
    let xdg = user_dirs();
    let (free, total) = free_space(&h);
    let mut out = vec![json!({"id": "home", "label": "Home", "path": h, "kind": "home", "section": "places", "free": free, "total": total})];
    for (key, label, kind) in FOLDERS {
        let p = xdg_or(&xdg, key, label);
        if is_dir(&p) && realpath(&p) != realpath(&h) {
            out.push(json!({"id": kind, "label": label, "path": p, "kind": kind, "section": "places"}));
            if kind == "pictures" {
                let shots = join(&p, "Screenshots");
                if is_dir(&shots) {
                    out.push(json!({"id": "screenshots", "label": "Screenshots", "path": shots, "kind": "pictures", "section": "places", "child": true}));
                    let hearth = join(&shots, "Hearth");
                    if is_dir(&hearth) {
                        out.push(json!({"id": "hearth-shots", "label": "Hearth screenshots", "path": hearth, "kind": "pictures", "section": "places", "child": true}));
                    }
                }
            }
        }
    }
    let saved = join(&h, "Saved Games");
    if is_dir(&saved) {
        out.push(json!({"id": "savedgames", "label": "Saved Games", "path": saved, "kind": "games", "section": "places"}));
    }
    let games = join(&h, "Games");
    if is_dir(&games) {
        out.push(json!({"id": "games", "label": "Games", "path": games, "kind": "games", "section": "games"}));
    }
    let mut dl = vec![system_drive()];
    dl.extend(pc_drives());
    for lib in steam_libraries() {
        let on = dl.iter().find(|d| d["path"].as_str().is_some_and(|p| p != "/" && under(&realpath(&lib), &realpath(p))));
        let label = if let Some(on) = on {
            format!("Steam games ({})", on["name"].as_str().unwrap_or(""))
        } else if !under(&realpath(&lib), &realpath(&h)) {
            let b = basename(lib.trim_end_matches('/'));
            format!("Steam games ({})", if b.is_empty() { lib.clone() } else { b })
        } else {
            "Steam games".into()
        };
        out.push(json!({"id": format!("steam:{lib}"), "label": label, "path": join(&lib, "steamapps/common"), "kind": "games", "section": "games"}));
    }
    let mut seen: Vec<String> = out.iter().filter_map(|q| q["path"].as_str().map(place_key)).collect();
    for b in bookmark_places() {
        let k = place_key(b["path"].as_str().unwrap_or(""));
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        out.push(b);
    }
    out.extend(dl);
    let tf = join(&home_trash(), "files");
    let count = std::fs::read_dir(&tf).map(|rd| rd.count()).unwrap_or(0);
    out.push(json!({"id": "trash", "label": "Trash", "path": tf, "kind": "trash", "section": "trash", "count": count}));
    Ok(json!({"places": out, "home": h}))
}

fn hearth_dir() -> String {
    for d in ["/usr/share/nimbus", "/usr/share/hearth"] {
        if is_dir(d) {
            return d.into();
        }
    }
    std::env::current_exe().ok().and_then(|e| e.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string())).unwrap_or_default()
}

fn cdrive() -> R {
    let h = home();
    let users = { let d = dirname(&realpath(&h)); if d.is_empty() { "/".to_string() } else { d } };
    let data = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&h, ".local/share"));
    let flat: Vec<String> = [join(&data, "flatpak/app"), "/var/lib/flatpak/app".into()].into_iter().filter(|d| is_dir(d)).collect();
    let mut top: Vec<String> = std::fs::read_dir("/")
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !n.starts_with('.') && is_dir(&format!("/{n}")) && !std::fs::symlink_metadata(format!("/{n}")).map(|m| m.file_type().is_symlink()).unwrap_or(true))
                .collect()
        })
        .unwrap_or_default();
    top.sort();
    Ok(json!({"home": h, "user": user(), "users": users, "hearth": hearth_dir(), "steam": steam_root(),
        "flatpak": if flat.is_empty() { vec!["/var/lib/flatpak/app".to_string()] } else { flat }, "linux": top}))
}

// ---------------------------------------------------------------------- changing things
fn valid_name(name: &str) -> Result<(), Fail> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return fail("That name can't be used");
    }
    if name.len() > 255 {
        return fail("That name is too long");
    }
    Ok(())
}

fn mkdir(path: &str) -> R {
    let p = check_writable(path, false)?;
    valid_name(&basename(&p))?;
    std::fs::create_dir(&p).map_err(|e| Fail::Say(friendly(&e, Some(&p))))?;
    Ok(json!({"ok": true, "path": p}))
}

fn new_file(path: &str) -> R {
    let p = check_writable(path, false)?;
    valid_name(&basename(&p))?;
    std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(|e| Fail::Say(friendly(&e, Some(&p))))?;
    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644));
    Ok(json!({"ok": true, "path": p}))
}

fn rename(path: &str, newname: &str) -> R {
    let p = check_writable(path, false)?;
    let newname = newname.trim();
    valid_name(newname)?;
    let dest = join(&dirname(&p), newname);
    check_writable(&dest, false)?;
    if !lexists(&p) {
        return fail(format!("{} isn't there any more", quoted(&p)));
    }
    if dest == p {
        return Ok(json!({"ok": true, "path": p}));
    }
    if lexists(&dest) {
        let same = p.to_lowercase() == dest.to_lowercase()
            && matches!((std::fs::symlink_metadata(&p), std::fs::symlink_metadata(&dest)), (Ok(a), Ok(b)) if a.ino() == b.ino() && a.dev() == b.dev());
        if !same {
            return fail(format!("There's already something called “{newname}” here"));
        }
    }
    std::fs::rename(&p, &dest).map_err(|e| Fail::Say(friendly(&e, Some(&p))))?;
    Ok(json!({"ok": true, "path": dest}))
}

/// Deletes for good: a link is removed itself; folders are emptied without following links, read-only ones made
/// writable first.
fn remove(p: &str) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(p)?;
    if m.is_dir() {
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700));
        for e in std::fs::read_dir(p)? {
            remove(&e?.path().to_string_lossy())?;
        }
        std::fs::remove_dir(p)
    } else {
        std::fs::remove_file(p).or_else(|e| {
            let _ = std::fs::set_permissions(dirname(p), std::fs::Permissions::from_mode(0o700));
            std::fs::remove_file(p).map_err(|_| e)
        })
    }
}

fn in_trash(path: &str) -> bool {
    let p = norm(path);
    let parent = dirname(&p);
    basename(&parent) == "files" && (realpath(&dirname(&parent)) == realpath(&home_trash()) || basename(&dirname(&parent)).starts_with(".Trash"))
}

fn mount_point(path: &str) -> String {
    let mut p = realpath(path);
    let dev = |q: &str| std::fs::metadata(q).map(|m| m.dev()).ok();
    while p != "/" {
        let parent = dirname(&p);
        if dev(&p) != dev(&parent) {
            break;
        }
        p = parent;
    }
    p
}

fn trash_dir_for(p: &str) -> Result<(String, Option<String>), Fail> {
    let ht = home_trash();
    let _ = std::fs::create_dir_all(join(&ht, "files"));
    let _ = std::fs::create_dir_all(join(&ht, "info"));
    if let (Ok(a), Ok(b)) = (std::fs::symlink_metadata(p), std::fs::metadata(&ht)) {
        if a.dev() == b.dev() {
            return Ok((ht, None));
        }
    }
    let top = mount_point(&dirname(p));
    let t = join(&top, &format!(".Trash-{}", uid()));
    for sub in ["files", "info"] {
        if std::fs::create_dir_all(join(&t, sub)).is_err() {
            return fail("This drive has no Trash. Use Delete permanently instead");
        }
    }
    let _ = std::fs::set_permissions(&t, std::fs::Permissions::from_mode(0o700));
    Ok((t, Some(top)))
}

fn splitext(base: &str) -> (String, String) {
    let lead = base.len() - base.trim_start_matches('.').len();
    match base[lead..].rfind('.') {
        Some(i) => (base[..lead + i].to_string(), base[lead + i..].to_string()),
        None => (base.to_string(), String::new()),
    }
}

fn local_time() -> String {
    let t = now() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

fn own_trash(p: &str) -> Result<String, Fail> {
    let (t, top) = trash_dir_for(p)?;
    let base = basename(p);
    let (mut name, mut n) = (base.clone(), 1);
    let file = loop {
        let info = join(&join(&t, "info"), &format!("{name}.trashinfo"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&info) {
            Ok(f) => break (f, info),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                n += 1;
                let (stem, ext) = splitext(&base);
                name = format!("{stem}.{n}{ext}");
            }
            Err(e) => return fail(friendly(&e, Some(p))),
        }
    };
    let rel = match &top {
        Some(top) => p.strip_prefix(&format!("{}/", top.trim_end_matches('/'))).unwrap_or(p).to_string(),
        None => p.to_string(),
    };
    use std::io::Write;
    let (mut f, info) = file;
    let _ = std::fs::set_permissions(&info, std::fs::Permissions::from_mode(0o600));
    let _ = write!(f, "[Trash Info]\nPath={}\nDeletionDate={}\n", quote(&rel, "/"), local_time());
    let dest = join(&join(&t, "files"), &name);
    if let Err(e) = std::fs::rename(p, &dest) {
        let _ = std::fs::remove_file(&info);
        return fail(friendly(&e, Some(p)));
    }
    Ok(dest)
}

fn trash(paths: &[String]) -> R {
    let mut done = Vec::new();
    for path in paths {
        let p = check_writable(path, false)?;
        if !lexists(&p) {
            return fail(format!("{} isn't there any more", quoted(&p)));
        }
        if in_trash(&p) {
            return fail(format!("{} is already in the Trash", quoted(&p)));
        }
        own_trash(&p)?;
        done.push(p);
    }
    Ok(json!({"ok": true, "trashed": done}))
}

fn unique(target: &str) -> String {
    if !lexists(target) {
        return target.to_string();
    }
    let (d, base) = (dirname(target), basename(target));
    let real_dir = std::fs::symlink_metadata(target).map(|m| m.is_dir()).unwrap_or(false);
    let (mut stem, ext) = if real_dir { (base.clone(), String::new()) } else { splitext(&base) };
    let mut n = 1;
    if let Some(open) = stem.rfind(" (") {
        if stem.ends_with(')') {
            if let Ok(k) = stem[open + 2..stem.len() - 1].parse::<u32>() {
                n = k;
                stem = stem[..open].to_string();
            }
        }
    }
    loop {
        n += 1;
        let t = join(&d, &format!("{stem} ({n}){ext}"));
        if !lexists(&t) {
            return t;
        }
    }
}

fn restore(paths: &[String]) -> R {
    let mut back = Vec::new();
    for path in paths {
        let p = norm(path);
        if !in_trash(&p) {
            return fail(format!("{} isn't in the Trash", quoted(&p)));
        }
        let (info, top) = trash_info_for(&p);
        let Some(orig) = read_trash_info(&info, top.as_deref()).0 else {
            return fail(format!("Hearth Files doesn't know where {} came from", quoted(&p)));
        };
        let dest = unique(&check_writable(&orig, false)?);
        let _ = std::fs::create_dir_all(dirname(&dest));
        std::fs::rename(&p, &dest).map_err(|e| Fail::Say(friendly(&e, Some(&orig))))?;
        let _ = std::fs::remove_file(&info);
        back.push(dest);
    }
    Ok(json!({"ok": true, "restored": back}))
}

fn trash_dirs() -> Vec<(String, Option<String>)> {
    let mut out = vec![(home_trash(), None)];
    let mut seen = vec![realpath(&home_trash())];
    for base in media_bases() {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            let top = join(&base, &e.file_name().to_string_lossy());
            let t = join(&top, &format!(".Trash-{}", uid()));
            if is_dir(&t) && !seen.contains(&realpath(&t)) {
                seen.push(realpath(&t));
                out.push((t, Some(top)));
            }
        }
    }
    out
}

fn untrash(paths: &[String]) -> R {
    let mut back = Vec::new();
    for path in paths {
        let want = norm(path);
        let mut best: Option<(String, String)> = None;
        for (t, top) in trash_dirs() {
            let Ok(rd) = std::fs::read_dir(join(&t, "info")) else { continue };
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let Some(stem) = n.strip_suffix(".trashinfo") else { continue };
                let (orig, when) = read_trash_info(&e.path().to_string_lossy(), top.as_deref());
                if orig.as_deref().map(norm).as_deref() == Some(want.as_str()) {
                    let files = join(&join(&t, "files"), stem);
                    let when = when.unwrap_or_default();
                    if lexists(&files) && best.as_ref().is_none_or(|b| when >= b.1) {
                        best = Some((files, when));
                    }
                }
            }
        }
        let Some((f, _)) = best else { return fail(format!("{} isn't in the Trash any more", quoted(&want))) };
        let r = restore(&[f])?;
        back.extend(r["restored"].as_array().cloned().unwrap_or_default());
    }
    Ok(json!({"ok": true, "restored": back}))
}

fn empty_trash() -> R {
    let t = home_trash();
    for sub in ["files", "info", "expunged"] {
        let d = join(&t, sub);
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            remove(&e.path().to_string_lossy()).map_err(|er| Fail::Say(friendly(&er, None)))?;
        }
    }
    Ok(json!({"ok": true}))
}

fn delete(paths: &[String]) -> R {
    let mut gone = Vec::new();
    for path in paths {
        let p = check_writable(path, false)?;
        if !lexists(&p) {
            continue;
        }
        let intrash = in_trash(&p);
        remove(&p).map_err(|e| Fail::Say(friendly(&e, Some(&p))))?;
        if intrash {
            let _ = std::fs::remove_file(trash_info_for(&p).0);
        }
        gone.push(p);
    }
    Ok(json!({"ok": true, "deleted": gone}))
}

fn recent_files(limit: usize) -> R {
    let base = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&home(), ".local/share"));
    let Ok(text) = std::fs::read_to_string(join(&base, "recently-used.xbel")) else { return Ok(json!({"recent": []})) };
    let mut items: Vec<(String, String)> = Vec::new();
    for chunk in text.split("<bookmark ").skip(1) {
        let head = chunk.split('>').next().unwrap_or("");
        let attr = |k: &str| head.split(&format!("{k}=\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
        let href = attr("href");
        let Some(p) = href.strip_prefix("file://").map(unquote) else { continue };
        if !Path::new(&p).is_file() {
            continue;
        }
        let when = [attr("visited"), attr("modified"), attr("added")].into_iter().find(|w| !w.is_empty()).unwrap_or_default();
        items.push((when, p));
    }
    items.sort_by(|a, b| b.cmp(a));
    let (mut out, mut seen) = (Vec::new(), Vec::new());
    let h = home();
    for (when, p) in items {
        if seen.contains(&p) {
            continue;
        }
        seen.push(p.clone());
        if let Some(mut e) = entry(&p, &basename(&p)) {
            e["opened"] = json!(when);
            let d = dirname(&p);
            e["where"] = json!(if h != "/" && (d == h || d.starts_with(&format!("{h}/"))) { format!("~{}", &d[h.len()..]) } else { d });
            out.push(e);
        }
        if out.len() >= limit {
            break;
        }
    }
    Ok(json!({"recent": out}))
}

fn prefs_file() -> PathBuf {
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| join(&home(), ".config"));
    PathBuf::from(join(&cfg, "nimbus/files.json"))
}

fn prefs_set(text: &str) -> R {
    let new: Value = serde_json::from_str(text).map_err(|_| Fail::Say("Settings have to be JSON".into()))?;
    let Value::Object(mut new) = new else { return fail("Settings have to be a JSON object") };
    let r = settings_file::update_json(&prefs_file(), |cur| {
        let add = new.remove("folders");
        for (k, v) in new {
            cur.insert(k, v);
        }
        if let Some(Value::Object(add)) = add {
            let mut folders = cur.get("folders").and_then(Value::as_object).cloned().unwrap_or_default();
            for (k, v) in add {
                folders.remove(&k);
                folders.insert(k, v);
            }
            cur.insert("folders".into(), Value::Object(folders));
        }
        if let Some(Value::Object(f)) = cur.get_mut("folders") {
            if f.len() > 400 {
                let keep: Map<String, Value> = f.iter().skip(f.len() - 400).map(|(k, v)| (k.clone(), v.clone())).collect();
                *f = keep;
            }
        }
    });
    r.map(|_| json!({"ok": true})).map_err(|e| Fail::Say(friendly(&e, None)))
}

// what transfer.rs uses
pub fn basename_of(p: &str) -> String { basename(p) }
pub fn dirname_of(p: &str) -> String { dirname(p) }
pub fn join_of(a: &str, b: &str) -> String { join(a, b) }
pub fn norm_of(p: &str) -> String { norm(p) }
pub fn abspath_of(p: &str) -> String { abspath(p) }
pub fn realpath_of(p: &str) -> String { realpath(p) }
pub fn under_of(p: &str, r: &str) -> bool { under(p, r) }
pub fn unique_of(p: &str) -> String { unique(p) }
pub fn entry_of(p: &str) -> Option<Value> { entry(p, &basename(p)) }
pub fn remove_of(p: &str) -> std::io::Result<()> { remove(p) }
pub fn friendly_of(e: &std::io::Error, p: Option<&str>) -> String { friendly(e, p) }
pub fn check_writable_of(p: &str, root: bool) -> Result<String, Fail> { check_writable(p, root) }
pub fn media_bases_of() -> Vec<String> { media_bases() }
pub fn free_of(p: &str) -> Option<u64> { free_space(p).0.as_u64() }

pub fn run(args: &[String]) -> R {
    let c = args.first().map(String::as_str).unwrap_or("");
    let rest = &args[args.len().min(1)..];
    match (c, rest.len()) {
        ("list", _) => {
            let hidden = rest.iter().any(|a| a == "--hidden");
            let paths: Vec<&String> = rest.iter().filter(|a| *a != "--hidden").collect();
            list_dir(paths.first().map(|s| s.as_str()).unwrap_or(""), hidden)
        }
        ("places", _) => places(),
        ("this-pc", _) => this_pc(),
        ("letter-set", 2) => letter_set(&rest[0], &rest[1]),
        ("cdrive", _) => cdrive(),
        ("mkdir", 1) => mkdir(&rest[0]),
        ("rename", 2) => rename(&rest[0], &rest[1]),
        ("new-file", 1) => new_file(&rest[0]),
        ("trash", n) if n > 0 => trash(rest),
        ("restore", n) if n > 0 => restore(rest),
        ("untrash", n) if n > 0 => untrash(rest),
        ("empty-trash", _) => empty_trash(),
        ("delete", n) if n > 0 => delete(rest),
        ("recent", _) => recent_files(40),
        ("bookmarks", _) => Ok(json!({"bookmarks": read_bookmarks().into_iter().map(|(p, l)| json!({"path": p, "label": l})).collect::<Vec<_>>()})),
        ("bookmark-add", 1 | 2) => {
            let p = abspath(&rest[0]);
            if !is_dir(&p) {
                return fail("Only folders can be bookmarked");
            }
            let mut items: Vec<_> = read_bookmarks().into_iter().filter(|b| b.0 != p).collect();
            items.push((p, rest.get(1).map(|s| s.trim().to_string()).unwrap_or_default()));
            write_bookmarks(&items)?;
            Ok(json!({"ok": true}))
        }
        ("bookmark-remove", 1) => {
            let p = abspath(&rest[0]);
            write_bookmarks(&read_bookmarks().into_iter().filter(|b| b.0 != p).collect::<Vec<_>>())?;
            Ok(json!({"ok": true}))
        }
        ("copy", n) if n >= 2 => crate::transfer::command(rest, false),
        ("move", n) if n >= 2 => crate::transfer::command(rest, true),
        ("conflicts", n) if n >= 2 => crate::transfer::conflicts(&rest[..n - 1], &rest[n - 1]),
        ("link", n) if n >= 2 => crate::transfer::links(&rest[..n - 1], &rest[n - 1]),
        ("watch", 1) => crate::transfer::watch(&rest[0], false),
        ("watch", 2) if rest[0] == "--once" => crate::transfer::watch(&rest[1], true),
        ("prefs", _) => Ok(settings_file::read_json(&prefs_file())),
        ("prefs-set", 1) => prefs_set(&rest[0]),
        _ => Err(Fail::Usage),
    }
}

#[cfg(test)]
mod letters_tests {
    use super::drive_key;

    // (two of the test's drives had D: both, as a drive and a copy of it have in a real PC: run 52829659926's picture of Files)
    #[test]
    fn a_drive_and_its_copy_never_share_a_letter() {
        let mut have: Vec<String> = Vec::new();
        for (uuid, place) in [("AB12", "/run/media/sam/Windows"), ("AB12", "/run/media/sam/Dee"), ("", "/mnt/x"), ("CD34", "/mnt/y")] {
            let k = drive_key(uuid, place, |k| have.iter().any(|h| h == k));
            assert!(!have.contains(&k), "{k} twice");
            have.push(k);
        }
        assert_eq!(have, ["uuid:AB12", "uuid:AB12@/run/media/sam/Dee", "mount:/mnt/x", "uuid:CD34"]);
    }
}
