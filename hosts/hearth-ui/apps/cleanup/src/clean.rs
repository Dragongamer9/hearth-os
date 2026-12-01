//! Cleaning up: what the person picked, and nothing else. Caches are removed at once (they're made again by
//! themselves); everything else goes to the Trash (the freedesktop Trash every file manager uses), where it stays for
//! the days Settings says before the Trash is emptied, so Put them back works. Never: anything an open program is
//! using, the Hearth OS version to go back to (the image's own files are never in a list), saves (Keep the saves
//! copies them out first), settings, Steam's own files, a Store part's built-in copy.
//!
//! System parts (Debian's packages, the journal) go through pkexec, which asks for the administrator's password.

use crate::scan::{self, How, Item};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Done {
    pub freed: u64,
    pub trashed: Vec<String>,
    pub in_trash: u64,
    pub problems: Vec<String>,
}

/// The Trash a path goes to: your home's (~/.local/share/Trash) when it's on the same drive, else that drive's own
/// (<drive>/.Trash-<uid>, the freedesktop spec's), so nothing is copied across drives. (files/, info/, the drive's top
/// for relative paths.)
fn trash_for(p: &Path) -> (PathBuf, PathBuf, Option<PathBuf>) {
    use std::os::unix::fs::MetadataExt;
    let home_t = scan::trash_dir();
    let dev = |x: &Path| std::fs::metadata(x).map(|m| m.dev()).ok();
    let home_dev = dev(&scan::home());
    let here = dev(p.parent().unwrap_or(p));
    if here.is_none() || here == home_dev {
        return (home_t.join("files"), home_t.join("info"), None);
    }
    // the drive's top: go up while the device stays the same
    let mut top = p.parent().unwrap_or(p).to_path_buf();
    while let Some(up) = top.parent() {
        if dev(up) != here {
            break;
        }
        top = up.to_path_buf();
    }
    let t = top.join(format!(".Trash-{}", unsafe { libc::getuid() }));
    (t.join("files"), t.join("info"), Some(top))
}

/// Every Trash: your home's and each drive's own.
pub fn trashes() -> Vec<(PathBuf, PathBuf)> {
    let t = scan::trash_dir();
    let mut v = vec![(t.join("files"), t.join("info"))];
    let uid = unsafe { libc::getuid() };
    for d in scan::drives() {
        let t = Path::new(&d.mount).join(format!(".Trash-{uid}"));
        if t.is_dir() {
            v.push((t.join("files"), t.join("info")));
        }
    }
    v
}

fn iso_now() -> String {
    let t = scan::now();
    let (y, m, d) = scan::civil(t / 86_400);
    let s = t % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// Percent-encodes a path for a .trashinfo (the spec: RFC 2396's unreserved characters and / stay).
fn encode(p: &Path) -> String {
    let mut o = String::new();
    for b in p.to_string_lossy().as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || "/-_.~!*'()".contains(c) {
            o.push(c);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Moves a file or folder to the Trash (a rename, on its own drive). The path of its .trashinfo comes back (for Put
/// them back).
pub fn to_trash(p: &Path) -> Result<String, String> {
    let (files, info, top) = trash_for(p);
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let base = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "item".into());
    let mut name = base.clone();
    let mut n = 1;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        n += 1;
        name = format!("{base}.{n}");
    }
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let shown = match &top {
        Some(t) => abs.strip_prefix(t).map(Path::to_path_buf).unwrap_or(abs.clone()),
        None => abs.clone(),
    };
    let ti = info.join(format!("{name}.trashinfo"));
    std::fs::write(&ti, format!("[Trash Info]\nPath={}\nDeletionDate={}\n", encode(&shown), iso_now())).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(p, files.join(&name)) {
        let _ = std::fs::remove_file(&ti);
        return Err(format!("couldn't move {} to the Trash ({e})", p.display()));
    }
    Ok(ti.to_string_lossy().to_string())
}

/// Puts things back from the Trash where they were (never over something there now). `infos`: to_trash's answers.
pub fn put_back(infos: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for i in infos {
        let ti = Path::new(i);
        let Some(info) = ti.parent() else { continue };
        let Some(tdir) = info.parent() else { continue };
        let name = ti.file_name().map(|n| n.to_string_lossy().trim_end_matches(".trashinfo").to_string()).unwrap_or_default();
        let Some(path) = std::fs::read_to_string(ti).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("Path=").map(decode))) else { continue };
        // a drive's own Trash keeps paths from the drive's top
        let to = if path.starts_with('/') { PathBuf::from(&path) } else { tdir.parent().map(|t| t.join(&path)).unwrap_or_else(|| PathBuf::from(&path)) };
        if to.exists() {
            problems.push(format!("{} is there again, so its copy stays in the Trash", to.display()));
            continue;
        }
        if let Some(d) = to.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if std::fs::rename(tdir.join("files").join(&name), &to).is_ok() {
            let _ = std::fs::remove_file(ti);
        } else {
            problems.push(format!("couldn't put {} back", to.display()));
        }
    }
    problems
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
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

fn remove(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Empties the Trash (yours and each drive's): everything, or only what's been there longer than `days`.
pub fn empty_trash(days: Option<u64>) -> u64 {
    let cut = days.map(|d| scan::now().saturating_sub(d * 86_400));
    let mut freed = 0u64;
    for (files, info) in trashes() {
        let Ok(rd) = std::fs::read_dir(&files) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let ti = info.join(format!("{n}.trashinfo"));
            if let Some(cut) = cut {
                let when = std::fs::metadata(&ti).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                if when == 0 || when > cut {
                    continue;
                }
            }
            let size = scan::size_of(&e.path(), &[]);
            if remove(&e.path()).is_ok() {
                freed += size;
                let _ = std::fs::remove_file(&ti);
            }
        }
    }
    freed
}

/// Copies a prefix's saves out to ~/Hearth/Saves/<game>/ before the prefix goes (Keep the saves).
pub fn keep_saves(item: &Item) -> Result<PathBuf, String> {
    let name: String = item.label.split(" (").next().unwrap_or("game").trim_start_matches("Proton prefix of ").chars().filter(|c| !"/\\:".contains(*c)).collect();
    let to = scan::home().join("Hearth/Saves").join(name.trim());
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    for s in &item.saves {
        let ok = std::process::Command::new("cp").arg("-a").arg("--").arg(s).arg(&to).status().map(|x| x.success()).unwrap_or(false);
        if !ok {
            return Err(format!("couldn't copy the saves in {s}"));
        }
    }
    Ok(to)
}

/// Runs a command (through pkexec when it needs the administrator).
fn run(argv: &[String], admin: bool) -> Result<(), String> {
    let mut cmd: Vec<String> = Vec::new();
    if admin {
        cmd.push("pkexec".into());
        // pkexec wants the full path
        let p = ["/usr/bin/", "/usr/sbin/", "/bin/"].iter().map(|d| format!("{d}{}", argv[0])).find(|p| Path::new(p).exists()).unwrap_or_else(|| argv[0].clone());
        cmd.push(p);
        cmd.extend(argv[1..].iter().cloned());
    } else {
        cmd.extend(argv.iter().cloned());
    }
    let o = hearth_ui::run::blocking(&cmd);
    if o.ok {
        Ok(())
    } else if admin && (o.code == 126 || o.code == 127) {
        Err("the administrator's password wasn't given".into())
    } else {
        Err(o.why())
    }
}

/// Cleans up the items picked. Nothing an open program is using is touched (it's left for next time).
pub fn clean(items: &[Item], trash_days: u64) -> Done {
    let mut d = Done::default();
    let home = scan::home();
    let open = scan::open_files(&home);
    let busy = |p: &Path| open.iter().any(|o| o.starts_with(p));
    for it in items {
        match &it.how {
            How::Remove => {
                for p in &it.paths {
                    let p = Path::new(p);
                    if busy(p) || !safe(p) {
                        continue;
                    }
                    let size = scan::size_of(p, &[]);
                    match remove(p) {
                        Ok(_) => d.freed += size,
                        Err(e) => d.problems.push(format!("{}: {e}", p.display())),
                    }
                }
            }
            How::Trash => {
                for p in &it.paths {
                    let p = Path::new(p);
                    if busy(p) || !safe(p) {
                        continue;
                    }
                    let size = scan::size_of(p, &[]);
                    match to_trash(p) {
                        Ok(n) => {
                            d.trashed.push(n);
                            d.in_trash += size;
                        }
                        Err(e) => d.problems.push(e),
                    }
                }
            }
            How::Run { argv, admin } => match run(argv, *admin) {
                Ok(_) => d.freed += if it.up_to { 0 } else { it.size },
                Err(e) => d.problems.push(format!("{}: {e}", it.label)),
            },
            How::EmptyTrash => d.freed += empty_trash(None),
        }
    }
    let _ = trash_days;
    d
}

/// Never anything outside the home folder and Steam's libraries, and never what must stay: saves folders Hearth keeps,
/// settings (~/.config), the Store parts' folder itself, the Trash.
pub fn safe(p: &Path) -> bool {
    let home = scan::home();
    let libs = scan::steam_libraries();
    let inside = p.starts_with(&home) || libs.iter().any(|l| p.starts_with(l));
    let never = [home.join(".config"), home.join("Hearth/Saves"), home.join(".local/share/hearth/parts/part.json"), scan::trash_dir()];
    inside && p != home && !never.iter().any(|n| p == n.as_path() || n.starts_with(p)) && !p.starts_with(home.join(".config"))
}

/// The others of a copy: to the Trash, or (a model file) a link to the one kept, so both places still have it.
pub fn dup_go(keep: &str, others: &[String], link: bool) -> Done {
    let mut d = Done::default();
    for o in others {
        let p = Path::new(o);
        if !safe(p) {
            continue;
        }
        let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if link {
            let tmp = p.with_extension("hearth-link");
            let ok = std::fs::hard_link(keep, &tmp).is_ok() || std::os::unix::fs::symlink(keep, &tmp).is_ok();
            if ok && std::fs::rename(&tmp, p).is_ok() {
                d.freed += size;
            } else {
                let _ = std::fs::remove_file(&tmp);
                d.problems.push(format!("couldn't link {}", p.display()));
            }
        } else {
            match to_trash(p) {
                Ok(n) => {
                    d.trashed.push(n);
                    d.in_trash += size;
                }
                Err(e) => d.problems.push(e),
            }
        }
    }
    d
}

/// Moves files or folders to a drive (into <drive>/Hearth Cleanup/<the folder they were in>).
pub fn move_to(paths: &[String], mount: &str) -> Done {
    let mut d = Done::default();
    let home = scan::home();
    for p in paths {
        let p = Path::new(p);
        let rel = p.parent().and_then(|x| x.strip_prefix(&home).ok()).map(Path::to_path_buf).unwrap_or_default();
        let to = Path::new(mount).join("Hearth Cleanup").join(rel);
        if std::fs::create_dir_all(&to).is_err() {
            d.problems.push(format!("couldn't make {}", to.display()));
            continue;
        }
        let size = scan::size_of(p, &[]);
        let dest = to.join(p.file_name().unwrap_or_default());
        if dest.exists() {
            d.problems.push(format!("{} is there already", dest.display()));
            continue;
        }
        let ok = std::fs::rename(p, &dest).is_ok() || (std::process::Command::new("cp").arg("-a").arg("--").arg(p).arg(&dest).status().map(|s| s.success()).unwrap_or(false) && remove(p).is_ok());
        if ok {
            d.freed += size;
        } else {
            d.problems.push(format!("couldn't move {}", p.display()));
        }
    }
    d
}

/// Notes the last cleanup (last.json) for Last time and Put them back.
pub fn note_last(d: &Done, auto: bool, trash_days: u64) {
    let last = scan::Last { when: scan::now(), freed: d.freed + d.in_trash, auto, in_trash: d.in_trash, trash_until: scan::now() + trash_days * 86_400, trashed: d.trashed.clone() };
    let _ = std::fs::create_dir_all(scan::own_dir());
    let _ = hearth_ui::settings_file::write_text(&scan::own_dir().join("last.json"), &serde_json::to_string(&last).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_info_paths_round_trip() {
        let p = Path::new("/home/me/My Videos/a%b é.mp4");
        assert_eq!(decode(&encode(p)), p.to_string_lossy());
    }
}
