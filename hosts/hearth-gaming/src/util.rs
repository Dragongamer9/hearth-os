//! Small things the three apps share: Hearth's folders, writing a file all at once, safe file names, times,
//! opening a folder, and reading the command line.

use std::path::{Component, Path, PathBuf};

pub fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")) }

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(fallback))
}
/// ~/.local/share (or $XDG_DATA_HOME)
pub fn xdg_data() -> PathBuf { xdg("XDG_DATA_HOME", ".local/share") }
/// ~/.config (or $XDG_CONFIG_HOME)
pub fn xdg_config() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config") }
/// ~/.cache (or $XDG_CACHE_HOME)
pub fn xdg_cache() -> PathBuf { xdg("XDG_CACHE_HOME", ".cache") }
/// Hearth's data folder (~/.local/share/nimbus), the same one the Hearth app uses.
pub fn data_dir() -> PathBuf { xdg_data().join("nimbus") }
/// Hearth's settings folder (~/.config/nimbus).
pub fn config_dir() -> PathBuf { xdg_config().join("nimbus") }

/// Writes a file all at once (a temporary file next to it, then a rename), so a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent() { if !dir.as_os_str().is_empty() { std::fs::create_dir_all(dir)?; } }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}-{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst)));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}

/// Reads a JSON file; anything missing or damaged is `Null`.
pub fn read_json(path: &Path) -> serde_json::Value {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::Value::Null)
}
/// Saves a JSON file atomically. A file that's there but damaged (it doesn't read as JSON) is never written over:
/// it's kept next to it as `<name>.damaged-<ms>` first (same owner and permissions), so a setting that couldn't be
/// read is never silently replaced by defaults with nothing left to recover (docs/SETTINGS-PERSISTENCE.md).
pub fn write_json(path: &Path, v: &serde_json::Value) -> Result<(), String> {
    keep_damaged(path);
    write_atomic(path, serde_json::to_string_pretty(v).unwrap_or_default().as_bytes()).map_err(|e| format!("Couldn't save {} ({e})", path.display()))
}
/// A damaged JSON file moved aside (not empty and not JSON); true when it was.
pub fn keep_damaged(path: &Path) -> bool {
    let Ok(b) = std::fs::read(path) else { return false };
    if b.iter().all(|c| c.is_ascii_whitespace()) || serde_json::from_slice::<serde_json::Value>(&b).is_ok() { return false; }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    std::fs::rename(path, path.with_file_name(format!("{name}.damaged-{}", now_ms()))).is_ok()
}

/// A name for a file or folder made from a title: no slashes or characters Windows and FAT/exFAT drives refuse,
/// at most 80 characters, never "." or "..". Spaces and other letters stay readable.
pub fn safe_name(title: &str) -> String {
    let s: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.trim_matches(|c: char| c == '.' || c == ' ').chars().take(80).collect();
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() { "Game".into() } else { s }
}

/// A library id as a folder name: letters, digits, - and _ as they are, anything else %XX (so "steam:620" is
/// "steam%3A620"). No id can name another folder.
pub fn id_key(id: &str) -> String {
    let mut out = String::new();
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
    }
    if out.is_empty() { "game".into() } else { out }
}

/// A path inside an archive or a backup, checked: relative, no "..", no empty parts. Returned with / between parts.
pub fn clean_rel(p: &str) -> Option<PathBuf> {
    let p = p.replace('\\', "/");
    if p.starts_with('/') || p.is_empty() { return None; }
    let mut out = PathBuf::new();
    for c in Path::new(&p).components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
pub fn mtime_ms(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}
/// The local date and time for a file name: 2026-10-22 18-05.
pub fn stamp() -> String { chrono::Local::now().format("%Y-%m-%d %H-%M").to_string() }
pub fn iso_now() -> String { chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string() }

/// This computer's name (for "backed up on ...").
pub fn host_name() -> String {
    std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok()).or_else(|| std::env::var("COMPUTERNAME").ok()).unwrap_or_else(|| "this PC".into())
}

/// Opens a folder in the file manager.
pub fn open_folder(p: &Path) -> Result<(), String> {
    if !p.exists() { return Err(format!("{} isn't there anymore.", p.display())); }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
    r.map(|mut c| { std::thread::spawn(move || { let _ = c.wait(); }); }).map_err(|e| format!("Couldn't open the folder ({e})"))
}

/// `--name value` or `--name=value` from the command line.
pub fn arg_value(args: &[String], name: &str) -> Option<String> {
    let eq = format!("{name}=");
    for (i, a) in args.iter().enumerate() {
        if a == name { return args.get(i + 1).cloned(); }
        if let Some(v) = a.strip_prefix(&eq) { return Some(v.to_string()); }
    }
    None
}
pub fn has_arg(args: &[String], name: &str) -> bool { args.iter().any(|a| a == name) }

/// Size of a file or everything in a folder (links aren't followed).
pub fn tree_size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_file() { return m.len(); }
    if !m.is_dir() { return 0; }
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| tree_size(&e.path())).sum()).unwrap_or(0)
}

/// Every file under a folder (or the file itself), links not followed.
pub fn files_under(p: &Path, out: &mut Vec<PathBuf>) {
    let Ok(m) = std::fs::symlink_metadata(p) else { return };
    if m.is_file() { out.push(p.to_path_buf()); return; }
    if !m.is_dir() { return; }
    if let Ok(rd) = std::fs::read_dir(p) {
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        v.sort();
        for e in v { files_under(&e, out); }
    }
}

/// One of Hearth's apps to start again now (`hearth-mods` for Play modded, the nxm handler…), found at the moment it's
/// needed, never only where this program was started from: a Hearth Store update replaces the Store's copy
/// (~/.local/share/hearth/parts/<app>/<version>/) while an old window is still open, and that window's own path is gone
/// then ("No such file or directory (os error 2)", the owner, Dec 11, 2026). In order: this program, while its file is
/// still there; /usr/bin/<app> (it starts the Store's newest copy through hearth-part, else the built-in one); the
/// Store's copy itself (part.json); the built-in one. `updated` says this program's own file was replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppExe {
    pub path: PathBuf,
    pub updated: bool,
}

pub fn app_exe(app: &str) -> AppExe {
    app_exe_in(app, std::env::current_exe().ok(), Path::new("/"), &xdg_data().join("hearth/parts"))
}

/// The same with the places given (tests): `root` stands for /, `parts` for ~/.local/share/hearth/parts.
pub fn app_exe_in(app: &str, me: Option<PathBuf>, root: &Path, parts: &Path) -> AppExe {
    let runnable = |p: &Path| -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
    };
    // Linux names a replaced program "<path> (deleted)" in /proc/self/exe.
    let mine = me.as_ref().map(|p| {
        let s = p.to_string_lossy();
        (PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s).to_string()), s.ends_with(" (deleted)"))
    });
    if let Some((p, deleted)) = &mine {
        if !deleted && runnable(p) {
            return AppExe { path: p.clone(), updated: false };
        }
    }
    let updated = mine.is_some();
    let wrapper = root.join("usr/bin").join(app);
    if runnable(&wrapper) {
        return AppExe { path: wrapper, updated };
    }
    let part = read_json(&parts.join(app).join("part.json"));
    if let Some(v) = part["version"].as_str().filter(|v| !v.is_empty() && !v.contains('/') && !v.starts_with('.')) {
        let inner = part["path"].as_str().unwrap_or(app).trim_matches('/');
        if !inner.split('/').any(|x| x == "..") {
            let p = parts.join(app).join(v).join(inner);
            if runnable(&p) {
                return AppExe { path: p, updated };
            }
        }
    }
    for b in [root.join("usr/libexec/hearth/apps").join(app), root.join("usr/lib/nimbus").join(app)] {
        if runnable(&b) {
            return AppExe { path: b, updated };
        }
    }
    AppExe { path: PathBuf::from(app), updated }
}

/// For a path kept in a file (a Steam shortcut, a menu entry, a timer): /usr/bin/<app> when there is one, so it never
/// names a Store copy that the next update replaces; else what app_exe finds.
pub fn app_exe_kept(app: &str) -> PathBuf {
    let w = Path::new("/usr/bin").join(app);
    if w.is_file() { w } else { app_exe(app).path }
}

/// What Play modded says when Mods itself was updated underneath an open window and the start still failed. The window
/// looks for this to show its Restart Mods button.
pub const UPDATED_UNDERNEATH: &str = "Mods was updated while this window was open";

#[cfg(test)]
mod tests {
    #[test]
    fn a_damaged_file_is_kept_not_written_over() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("settings.json");
        std::fs::write(&f, b"{\"adult\": tru").unwrap();
        super::write_json(&f, &serde_json::json!({"adult": false})).unwrap();
        let kept: Vec<_> = std::fs::read_dir(t.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("settings.json.damaged-")).collect();
        assert_eq!(kept.len(), 1, "the damaged copy is kept");
        assert_eq!(std::fs::read(t.path().join(&kept[0])).unwrap(), b"{\"adult\": tru");
        // A good file is simply replaced (no extra files).
        super::write_json(&f, &serde_json::json!({"adult": true})).unwrap();
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 2);
        assert_eq!(super::read_json(&f)["adult"], true);
    }

    use super::*;

    fn prog(p: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn mods_finds_itself_after_the_store_replaced_its_copy() {
        // The owner, Dec 11: Play modded said "No such file or directory (os error 2)" after the Store updated Mods to
        // 1.18.9 while a 1.18.8 window was open.
        let t = tempfile::tempdir().unwrap();
        let (root, parts) = (t.path().join("root"), t.path().join("parts"));
        let old = parts.join("hearth-mods/1.18.8/hearth-mods");
        let new = parts.join("hearth-mods/1.18.9/hearth-mods");
        prog(&new);
        std::fs::write(parts.join("hearth-mods/part.json"), br#"{"version": "1.18.9", "path": "hearth-mods"}"#).unwrap();
        // still there: itself
        prog(&old);
        assert_eq!(app_exe_in("hearth-mods", Some(old.clone()), &root, &parts), AppExe { path: old.clone(), updated: false });
        // replaced (Linux says "(deleted)"), no /usr/bin wrapper: the Store's new copy
        std::fs::remove_dir_all(old.parent().unwrap()).unwrap();
        let gone = PathBuf::from(format!("{} (deleted)", old.display()));
        assert_eq!(app_exe_in("hearth-mods", Some(gone.clone()), &root, &parts), AppExe { path: new.clone(), updated: true });
        assert_eq!(app_exe_in("hearth-mods", Some(old.clone()), &root, &parts).path, new);
        // with /usr/bin/hearth-mods (hearth-part picks the newest copy, or the built-in one): that first
        let w = root.join("usr/bin/hearth-mods");
        prog(&w);
        assert_eq!(app_exe_in("hearth-mods", Some(gone.clone()), &root, &parts), AppExe { path: w.clone(), updated: true });
        // no Store copy and no wrapper: the built-in one
        std::fs::remove_file(&w).unwrap();
        std::fs::remove_dir_all(parts.join("hearth-mods")).unwrap();
        let built = root.join("usr/libexec/hearth/apps/hearth-mods");
        prog(&built);
        assert_eq!(app_exe_in("hearth-mods", Some(gone), &root, &parts).path, built);
        // a part.json pointing outside its folder is never used
        std::fs::create_dir_all(parts.join("hearth-mods")).unwrap();
        std::fs::write(parts.join("hearth-mods/part.json"), br#"{"version": "..", "path": "../../x"}"#).unwrap();
        std::fs::remove_file(&built).unwrap();
        assert_eq!(app_exe_in("hearth-mods", None, &root, &parts).path, PathBuf::from("hearth-mods"));
    }

    #[test]
    fn names() {
        assert_eq!(safe_name("Baldur's Gate 3: Deluxe"), "Baldur's Gate 3 Deluxe");
        assert_eq!(safe_name("../.."), "Game");
        assert_eq!(safe_name("  A/B  "), "A B");
        assert_eq!(id_key("steam:620"), "steam%3A620");
        assert_eq!(id_key("../x"), "%2E%2E%2Fx");
    }
    #[test]
    fn relative_paths() {
        assert_eq!(clean_rel("a/b/c.txt"), Some(PathBuf::from("a/b/c.txt")));
        assert_eq!(clean_rel("a\\b"), Some(PathBuf::from("a/b")));
        assert_eq!(clean_rel("./a"), Some(PathBuf::from("a")));
        assert!(clean_rel("../a").is_none());
        assert!(clean_rel("a/../../b").is_none());
        assert!(clean_rel("/etc/passwd").is_none());
        assert!(clean_rel("").is_none());
    }
    #[test]
    fn args() {
        let a: Vec<String> = ["x", "--game", "steam:1", "--to=/tmp"].iter().map(|s| s.to_string()).collect();
        assert_eq!(arg_value(&a, "--game").as_deref(), Some("steam:1"));
        assert_eq!(arg_value(&a, "--to").as_deref(), Some("/tmp"));
        assert!(arg_value(&a, "--nope").is_none());
    }
}
