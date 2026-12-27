//! Hearth's folders, the Windows C: way (the owner, Nov 29: "Have it look and feel like windows C:", Windows names
//! picked). What you see at the top of the disk, Hearth (C:), is
//!
//!   Users\<you>     your files (Desktop, Documents, Downloads, Music, Pictures, Videos), and AppData (hidden, as
//!                   on Windows): Roaming is where apps keep settings (Linux's ~/.config), Local their data
//!                   (~/.local/share, the Recycle Bin too), Local\Temp what can be made again (~/.cache)
//!   Program Files   what you got from the Hearth Store
//!   Games           your games (Steam's library goes here)
//!   Windows         Hearth itself, read-only
//!   ProgramData     what apps share between people (Linux's /var/lib), hidden as on Windows
//!
//! the same names Hearth Files' C: view uses (hosts/hearth-ui/apps/files/src/drive.rs); USB sticks and other disks
//! are D:, E: and on in Files. Linux's own folders (/usr, /etc, /var...) stay where programs expect them, but are
//! hidden (`/.hidden`, which file managers follow). Users, Program Files and Games live on the data partition
//! (HEARTH-DATA), which updates never touch; the system slots stay read-only.

use std::path::Path;

use crate::held;

/// The folders at the top, and where each one really is.
pub const TOP: [(&str, &str); 4] = [("Games", "/data/games"), ("Program Files", "/data/apps"), ("Users", "/home"), ("Windows", "/usr")];

/// Everything else at the top, hidden from file managers.
pub const HIDDEN: [&str; 18] = ["bin", "boot", "data", "dev", "etc", "home", "init", "lib", "lib64", "media", "mnt", "opt", "proc", "root", "run", "sys", "tmp", "usr"];

/// The folders made in each person's folder in Users.
pub const PERSON: [&str; 6] = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"];

/// AppData's folders, and the Linux names that lead into them (made once, in each person's folder).
pub const APPDATA: [(&str, &str); 3] = [("AppData/Roaming", ".config"), ("AppData/Local", ".local/share"), ("AppData/Local/Temp", ".cache")];

/// xdg-user-dirs' file for the folders in PERSON (Linux's two that Windows doesn't have are the home folder, as it does itself).
pub fn user_dirs() -> String {
    let named = |k: &str, d: &str| format!("XDG_{k}_DIR=\"$HOME/{d}\"\n");
    [("DESKTOP", "Desktop"), ("DOWNLOAD", "Downloads"), ("TEMPLATES", ""), ("PUBLICSHARE", ""), ("DOCUMENTS", "Documents"), ("MUSIC", "Music"), ("PICTURES", "Pictures"), ("VIDEOS", "Videos")]
        .iter()
        .map(|(k, d)| named(k, d))
        .collect()
}

/// Makes `person`'s Windows folders: the six you see, and AppData with Linux's names leading into it (an existing
/// real folder of the same Linux name is left as it is: nothing of yours is moved or replaced).
pub fn person_folders(person: &Path) -> Vec<String> {
    let mut said = Vec::new();
    for d in PERSON {
        let _ = std::fs::create_dir_all(person.join(d));
    }
    for d in crate::held::APART_OF_A_PERSON {
        // (only for somebody new: a folder that's there stays what it is)
        let _ = crate::held::apart(&person.join(d));
    }
    for (win, linux) in APPDATA {
        let _ = std::fs::create_dir_all(person.join(win));
        let link = person.join(linux);
        if let Some(parent) = link.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::symlink_metadata(&link).is_err() {
            // relative, so it still leads there from /home and /Users alike
            let depth = linux.matches('/').count();
            let target = format!("{}{win}", "../".repeat(depth));
            if let Err(e) = std::os::unix::fs::symlink(&target, &link) {
                said.push(format!("couldn't lead {linux} into {win}: {e}"));
            }
        }
    }
    // Which folder is which, for every program that asks (xdg-user-dir): without it Pictures was the home folder itself, and
    // screenshots went beside your folders instead of in Pictures.
    let dirs = person.join(".config/user-dirs.dirs");
    if std::fs::symlink_metadata(&dirs).is_err() {
        let _ = std::fs::write(&dirs, user_dirs());
    }
    // Interactive shells read Hearth's own settings (the terminal speaks C:\), unless you have your own .bashrc.
    if std::fs::symlink_metadata(person.join(".bashrc")).is_err() {
        let _ = std::fs::write(person.join(".bashrc"), "# Hearth's own (the terminal speaks C:\\): yours can go below\n[ -r /etc/bash.bashrc ] && . /etc/bash.bashrc\n");
    }
    // Hearth from scratch starts in Desktop Mode until you pick Game Mode (Settings, Startup, "Start in", kept in this file).
    // Only for somebody new: once this folder is there, nothing here writes in it.
    let hearths = person.join(".config/nimbus");
    if !hearths.exists() && std::fs::create_dir_all(&hearths).is_ok() {
        // (whole or not at all: written beside it, then given its name)
        let new = hearths.join(".first");
        if std::fs::write(&new, "NIMBUS_START_MODE=desktop\n").is_ok() {
            let _ = std::fs::rename(&new, hearths.join("session.conf"));
        }
        let file = person.join(MANTELS);
        if !file.exists() && file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) {
            let _ = std::fs::write(file, FIRST);
        }
    }
    // AppData is hidden, as on Windows (shown with hidden files on).
    if !person.join(".hidden").exists() {
        let _ = std::fs::write(person.join(".hidden"), "AppData\n");
    }
    said
}

/// Mantel's settings file, and what somebody new starts with: the same as on Debian (os/system_files/etc/skel). Keeping what you copy is off
/// until you turn it on.
const MANTELS: &str = ".local/share/nimbus/desktop.json";
const FIRST: &str = include_str!("../../../../os/system_files/etc/skel/.local/share/nimbus/desktop.json");

/// "Ask, and when it wakes up too" picked while making the account: Mantel's own setting for it (Settings, Signing in), in a
/// settings file nobody has changed yet. Any other is never touched.
pub fn lock_on_wake(person: &Path) {
    let file = person.join(MANTELS);
    let first = std::fs::read_to_string(&file).map_or(!file.exists(), |t| t == FIRST);
    if first && file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) {
        let _ = std::fs::write(file, FIRST.replacen('{', "{\n  \"lockOnWake\": true,", 1));
    }
}

/// What `/.hidden` says (also `var` and `srv`, and the top folders' own Linux names).
pub fn hidden_list() -> String {
    let mut v: Vec<&str> = HIDDEN.to_vec();
    v.extend(["srv", "var", "sbin", "lost+found", "ProgramData"]);
    v.sort();
    v.join("\n") + "\n"
}

/// Where your files are kept, as found: on the data partition, or in memory when there isn't one.
#[derive(Debug, PartialEq)]
pub enum Kept {
    Disk(String),
    Memory,
}

/// Mounts the data partition at /data (in memory when there's none, and says so), makes Users, Program Files and
/// Games, and puts Users in Linux's place too (/home). `mount` mounts (source, target, kind, flags) and says whether it worked.
pub fn setup(data: Option<String>, mount: &dyn Fn(&str, &str, &str, libc::c_ulong) -> bool) -> (Kept, Vec<String>) {
    let mut said = Vec::new();
    let _ = std::fs::create_dir_all("/data");
    let kept = match data {
        // (early.rs opened it, whichever kind it is)
        Some(dev) if crate::crash::mounted("/data") => Kept::Disk(dev),
        Some(dev) => {
            said.push(format!("couldn't open the data partition {dev}: your files are kept in memory until restart"));
            mount("tmpfs", "/data", "tmpfs", 0);
            Kept::Memory
        }
        None => {
            mount("tmpfs", "/data", "tmpfs", 0);
            Kept::Memory
        }
    };
    for d in ["/data/home", "/data/apps", "/data/games", "/run/media"] {
        let _ = std::fs::create_dir_all(d);
    }
    // /etc with this PC's own changes (the people here among them), the PC's name, and the logs (early.rs).
    said.extend(crate::early::settle(matches!(kept, Kept::Disk(_))));
    let mut people = crate::etc::people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
    if people.is_empty() {
        people.push(crate::etc::Person { name: "hearth".into(), uid: 1000, gid: 1000 });
    }
    // On another partition (home.rs): then nothing there is made or changed here, and without it there's nothing to make.
    let elsewhere = if matches!(kept, Kept::Disk(_)) { crate::home::setup("/data/home", &people, &mut said) } else { None };
    for p in people.iter().filter(|_| elsewhere.is_none()) {
        let home = Path::new("/data/home").join(&p.name);
        let new = !home.exists();
        said.extend(person_folders(&home));
        // Only a new one, or one with the wrong owner: going through all of somebody's files at every start is slow.
        if new || owner(&home) != Some(p.uid) || PERSON.iter().any(|d| owner(&home.join(d)) == Some(0)) {
            own_all(&home, p.uid, p.gid);
        }
    }
    for d in ["/data/apps", "/data/games"] {
        if owner(Path::new(d)) != Some(people[0].uid) {
            own(Path::new(d), people[0].uid, people[0].gid);
        }
    }
    // ProgramData (Linux's /var/lib) on the data partition too: what apps share between people, kept across updates.
    let _ = std::fs::create_dir_all("/data/programdata/hearth");
    if !mount("/data/programdata", "/var/lib", "", libc::MS_BIND) {
        said.push("couldn't put ProgramData at /var/lib".into());
    }
    if elsewhere == Some(true) {
        crate::home::apps(&mut said);
    }
    // Users in Linux's own place too (/home), for programs that look there (with what lies over it: home.rs).
    if !mount("/data/home", "/home", "", libc::MS_BIND | libc::MS_REC) {
        said.push("couldn't put Users at /home".into());
    }
    if let (Kept::Disk(_), Some(free)) = (&kept, free_bytes("/data")) {
        // (opened only to read, /data is what's kept in memory on top)
        if free < 1 << 30 && !Path::new(held::READ_ONLY).exists() {
            said.push(format!("DISK-NEARLY-FULL: {} MB left for your files", free >> 20));
            let _ = std::fs::write("/run/hearth/disk-nearly-full", format!("{free}\n"));
        }
    }
    if let (Some(true), Some(free)) = (elsewhere, free_bytes("/data/home")) {
        if free < 1 << 30 {
            said.push(format!("DISK-NEARLY-FULL: {} MB left for your files", free >> 20));
            let _ = std::fs::write("/run/hearth/disk-nearly-full", format!("{free}\n"));
        }
    }
    (kept, said)
}

fn owner(p: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(p).ok().map(|m| m.uid())
}

/// Bytes people can still use where `path` is. Btrfs' usual answer can promise room that isn't there, and on a locked drive leaves room out: it's
/// asked how much of each kind it has as well.
pub fn free_bytes(path: &str) -> Option<u64> {
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let c = std::ffi::CString::new(path).ok()?;
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let says = s.f_bavail as u64 * s.f_frsize as u64;
    if held::kind_at(Path::new(path)) != Some(held::Kind::Btrfs) {
        return Some(says);
    }
    let counted = crate::btrfs::free(Path::new(path), s.f_blocks as u64 * s.f_frsize as u64).unwrap_or(says);
    Some(if s.f_flag & libc::ST_RDONLY != 0 { counted } else { counted.min(says) })
}

/// Gives a folder and everything in it to somebody (the installer, for a new person's folder).
pub fn own_all(p: &Path, uid: u32, gid: u32) {
    let Ok(c) = std::ffi::CString::new(p.to_string_lossy().as_bytes()) else { return };
    unsafe {
        libc::lchown(c.as_ptr(), uid, gid);
    }
    if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            own_all(&e.path(), uid, gid);
        }
    }
}

fn own(p: &Path, uid: u32, gid: u32) {
    let Ok(c) = std::ffi::CString::new(p.to_string_lossy().as_bytes()) else { return };
    unsafe {
        libc::lchown(c.as_ptr(), uid, gid);
    }
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                own(&e.path(), uid, gid);
            }
        }
    }
}

/// What a file manager shows at the top: the folders in `/` that aren't hidden, sorted.
pub fn shown(root: &Path) -> Vec<String> {
    let hidden: Vec<String> = std::fs::read_to_string(root.join(".hidden")).unwrap_or_default().lines().map(str::to_string).collect();
    let mut v: Vec<String> = std::fs::read_dir(root)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.') && !hidden.contains(n)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_shows_only_hearths_folders() {
        let d = std::env::temp_dir().join(format!("hearth-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in HIDDEN.iter().chain(["var", "sbin"].iter()) {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        for (n, _) in TOP {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        std::fs::write(d.join(".hidden"), hidden_list()).unwrap();
        std::fs::create_dir_all(d.join("ProgramData")).unwrap();
        assert_eq!(shown(&d), vec!["Games", "Program Files", "Users", "Windows"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn appdata_is_where_linux_apps_keep_their_settings() {
        let p = std::env::temp_dir().join(format!("hearth-person-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        assert!(person_folders(&p).is_empty());
        let dirs = std::fs::read_to_string(p.join(".config/user-dirs.dirs")).unwrap();
        assert!(dirs.contains("XDG_PICTURES_DIR=\"$HOME/Pictures\"\n") && PERSON.iter().all(|d| dirs.contains(&format!("$HOME/{d}\""))), "{dirs}");
        std::fs::write(p.join(".config/app.json"), "{}").unwrap();
        assert!(p.join("AppData/Roaming/app.json").exists(), ".config is AppData\\Roaming");
        std::fs::write(p.join(".local/share/notes.txt"), "x").unwrap();
        assert!(p.join("AppData/Local/notes.txt").exists(), ".local/share is AppData\\Local");
        assert!(p.join(".cache").canonicalize().unwrap().ends_with("AppData/Local/Temp"));
        assert_eq!(shown(&p), vec!["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"], "AppData hidden");
        let conf = p.join(".config/nimbus/session.conf");
        assert_eq!(std::fs::read_to_string(&conf).unwrap(), "NIMBUS_START_MODE=desktop\n");
        std::fs::write(&conf, "NIMBUS_START_MODE=game\n").unwrap();
        person_folders(&p);
        assert_eq!(std::fs::read_to_string(&conf).unwrap(), "NIMBUS_START_MODE=game\n", "what you picked stays");
        let mine = p.join(".local/share/nimbus/desktop.json");
        let said = || serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&mine).unwrap()).unwrap();
        assert!(said()["clipboardHistory"] == false && said()["defaults"] == 2, "as on Debian");
        lock_on_wake(&p);
        assert!(said()["clipboardHistory"] == false && said()["lockOnWake"] == true);
        std::fs::write(&mine, "not json").unwrap();
        lock_on_wake(&p);
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "not json", "a settings file that's there is left alone");
        // An existing real .config is left as it is.
        let q = p.join("other");
        std::fs::create_dir_all(q.join(".config")).unwrap();
        person_folders(&q);
        assert!(std::fs::symlink_metadata(q.join(".config")).unwrap().is_dir());
        std::fs::remove_dir_all(&p).unwrap();
    }
}
