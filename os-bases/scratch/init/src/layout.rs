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

/// The folders at the top, and where each one really is.
pub const TOP: [(&str, &str); 4] = [("Games", "/data/games"), ("Program Files", "/data/apps"), ("Users", "/home"), ("Windows", "/usr")];

/// Everything else at the top, hidden from file managers.
pub const HIDDEN: [&str; 18] = ["bin", "boot", "data", "dev", "etc", "home", "init", "lib", "lib64", "media", "mnt", "opt", "proc", "root", "run", "sys", "tmp", "usr"];

/// The folders made in each person's folder in Users.
pub const PERSON: [&str; 6] = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"];

/// AppData's folders, and the Linux names that lead into them (made once, in each person's folder).
pub const APPDATA: [(&str, &str); 3] = [("AppData/Roaming", ".config"), ("AppData/Local", ".local/share"), ("AppData/Local/Temp", ".cache")];

/// Makes `person`'s Windows folders: the six you see, and AppData with Linux's names leading into it (an existing
/// real folder of the same Linux name is left as it is: nothing of yours is moved or replaced).
pub fn person_folders(person: &Path) -> Vec<String> {
    let mut said = Vec::new();
    for d in PERSON {
        let _ = std::fs::create_dir_all(person.join(d));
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
    // Interactive shells read Hearth's own settings (the terminal speaks C:\), unless you have your own .bashrc.
    if std::fs::symlink_metadata(person.join(".bashrc")).is_err() {
        let _ = std::fs::write(person.join(".bashrc"), "# Hearth's own (the terminal speaks C:\\): yours can go below\n[ -r /etc/bash.bashrc ] && . /etc/bash.bashrc\n");
    }
    // AppData is hidden, as on Windows (shown with hidden files on).
    if !person.join(".hidden").exists() {
        let _ = std::fs::write(person.join(".hidden"), "AppData\n");
    }
    said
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
        Some(dev) if mount(&dev, "/data", "ext4", libc::MS_NOATIME) => Kept::Disk(dev),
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
    let person = Path::new("/data/home/hearth");
    said.extend(person_folders(person));
    own(person, 1000, 1000);
    for d in ["/data/apps", "/data/games"] {
        own(Path::new(d), 1000, 1000);
    }
    // ProgramData (Linux's /var/lib) on the data partition too: what apps share between people, kept across updates.
    let _ = std::fs::create_dir_all("/data/programdata/hearth");
    if !mount("/data/programdata", "/var/lib", "", libc::MS_BIND) {
        said.push("couldn't put ProgramData at /var/lib".into());
    }
    // Users in Linux's own place too (/home), for programs that look there.
    if !mount("/data/home", "/home", "", libc::MS_BIND) {
        said.push("couldn't put Users at /home".into());
    }
    (kept, said)
}

fn own(p: &Path, uid: u32, gid: u32) {
    let Ok(c) = std::ffi::CString::new(p.to_string_lossy().as_bytes()) else { return };
    unsafe {
        libc::chown(c.as_ptr(), uid, gid);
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
        std::fs::write(p.join(".config/app.json"), "{}").unwrap();
        assert!(p.join("AppData/Roaming/app.json").exists(), ".config is AppData\\Roaming");
        std::fs::write(p.join(".local/share/notes.txt"), "x").unwrap();
        assert!(p.join("AppData/Local/notes.txt").exists(), ".local/share is AppData\\Local");
        assert!(p.join(".cache").canonicalize().unwrap().ends_with("AppData/Local/Temp"));
        assert_eq!(shown(&p), vec!["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"], "AppData hidden");
        // An existing real .config is left as it is.
        let q = p.join("other");
        std::fs::create_dir_all(q.join(".config")).unwrap();
        person_folders(&q);
        assert!(std::fs::symlink_metadata(q.join(".config")).unwrap().is_dir());
        std::fs::remove_dir_all(&p).unwrap();
    }
}
