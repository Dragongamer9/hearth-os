//! Files moved straight, with no mouse (board "The app": Undo where it can be undone). Tidying a folder by dragging
//! files one by one is slow; moving them here takes a moment, and every move is written in the job so Undo puts each
//! file back exactly where it was and takes away the folders it made (only while they're empty). Only inside your
//! home folder, never a hidden folder or one where passwords, keys or sign-ins are kept (Hearth Helper's own list),
//! and nothing is ever written over: a file with the same name gets " (2)" added.

use std::path::{Path, PathBuf};

/// What a job moved: each (from, to), and the folders it made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Moved {
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub made: Vec<PathBuf>,
}

/// "~/Downloads/a.png" or "/home/me/Downloads/a.png" as a full path inside home, or why not.
pub fn full(p: &str, home: &Path) -> Result<PathBuf, String> {
    let p = p.trim();
    if p.is_empty() || p.contains('\0') || p.len() > 4000 {
        return Err("that isn't a path".into());
    }
    let f = if p == "~" { home.to_path_buf() } else if let Some(r) = p.strip_prefix("~/") { home.join(r) } else { PathBuf::from(p) };
    if !f.is_absolute() {
        return Err(format!("\u{201c}{p}\u{201d} isn't a full path"));
    }
    // no "..": what's checked is what's moved
    if f.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("\u{201c}{p}\u{201d} goes up a folder"));
    }
    let rest = f.strip_prefix(home).map_err(|_| format!("{} isn't in your home folder, so it's left alone.", f.display()))?;
    if rest.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
        return Err(format!("{} is in a hidden folder, so it's left alone.", f.display()));
    }
    if let Some(why) = hearth_helper::tools::files::private(&f) {
        return Err(why.to_string());
    }
    Ok(f)
}

/// A name that's free in `dir`: "a.png", else "a (2).png", "a (3).png"...
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() && first.symlink_metadata().is_err() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..10_000).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| p.symlink_metadata().is_err()).unwrap_or(first)
}

fn move_one(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        // another drive: copy, check, then remove (files only; a folder across drives is left alone)
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) && from.is_file() => {
            std::fs::copy(from, to)?;
            if std::fs::metadata(to)?.len() != std::fs::metadata(from)?.len() {
                let _ = std::fs::remove_file(to);
                return Err(std::io::Error::other("the copy came out a different size"));
            }
            std::fs::remove_file(from)
        }
        Err(e) => Err(e),
    }
}

/// Moves `files` into the folder `to` (made if it isn't there). Stops at the first problem; what was moved by then is
/// still returned (and can be undone).
pub fn move_files(files: &[String], to: &str, home: &Path) -> (Moved, Result<(), String>) {
    let mut done = Moved::default();
    let r = (|| {
        let dir = full(to, home)?;
        if dir.exists() && !dir.is_dir() {
            return Err(format!("{} is a file, not a folder.", dir.display()));
        }
        // the folders it makes, outermost first, so Undo can take them away innermost first
        let mut missing = Vec::new();
        let mut d = dir.as_path();
        while !d.exists() && d != home {
            missing.push(d.to_path_buf());
            d = d.parent().unwrap_or(home);
        }
        for m in missing.iter().rev() {
            std::fs::create_dir(m).map_err(|e| format!("{} couldn't be made: {e}", m.display()))?;
            done.made.push(m.clone());
        }
        for f in files {
            let from = full(f, home)?;
            if from.symlink_metadata().is_err() {
                return Err(format!("{} isn't there.", from.display()));
            }
            if dir.starts_with(&from) {
                return Err(format!("{} can't go inside itself.", from.display()));
            }
            let name = from.file_name().map(|n| n.to_string_lossy().to_string()).ok_or("that isn't a file")?;
            if from.parent() == Some(dir.as_path()) {
                continue;
            }
            let dest = free_name(&dir, &name);
            move_one(&from, &dest).map_err(|e| format!("{} couldn't be moved: {e}", from.display()))?;
            done.moves.push((from, dest));
        }
        Ok(())
    })();
    (done, r)
}

/// Puts everything back exactly: each file to where it was (newest move first), then takes away the folders it made
/// if they're empty. Returns how many went back, and the ones that couldn't (moved or renamed since, or something new
/// is now where it was) in plain words.
pub fn undo(m: &Moved) -> (usize, Vec<String>) {
    let mut back = 0;
    let mut not = Vec::new();
    for (from, to) in m.moves.iter().rev() {
        if to.symlink_metadata().is_err() {
            not.push(format!("{} isn't there any more", to.display()));
        } else if from.symlink_metadata().is_ok() {
            not.push(format!("something new is at {}", from.display()));
        } else {
            if let Some(p) = from.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            match move_one(to, from) {
                Ok(()) => back += 1,
                Err(e) => not.push(format!("{}: {e}", to.display())),
            }
        }
    }
    for d in m.made.iter().rev() {
        // only when empty: anything you've put there since stays
        let _ = std::fs::remove_dir(d);
    }
    (back, not)
}

/// A folder's contents for the planner: names, with "/" after folders and when each file last changed (hidden ones
/// left out), at most 300.
pub fn list(folder: &str, home: &Path) -> Result<String, String> {
    let dir = full(folder, home)?;
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{} couldn't be read: {e}", dir.display()))?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') {
                return None;
            }
            // when it last changed, so "today's recordings" can be picked by date
            let at = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| hearth_ui::time::when(d.as_secs() as i64)).unwrap_or_default();
            Some(if e.path().is_dir() { format!("{n}/") } else if at.is_empty() { n } else { format!("{n}  ({at})") })
        })
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    let count = names.len();
    names.truncate(300);
    let mut out = format!("In {} ({count}), today is {}:\n{}", dir.display(), hearth_ui::time::day(hearth_ui::time::now()), names.join("\n"));
    if count > 300 {
        out.push_str(&format!("\n\u{2026} and {} more", count - 300));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        let d = std::env::temp_dir().join(format!("pilot-files-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(d.join("Downloads")).unwrap();
        d
    }

    #[test]
    fn moves_are_put_back_exactly_and_made_folders_go() {
        let h = home();
        std::fs::write(h.join("Downloads/a.png"), b"a").unwrap();
        std::fs::write(h.join("Downloads/b.png"), b"b").unwrap();
        std::fs::create_dir_all(h.join("Pictures/From downloads")).unwrap();
        std::fs::write(h.join("Pictures/From downloads/a.png"), b"old").unwrap();
        let (m, r) = move_files(&["~/Downloads/a.png".into(), "~/Downloads/b.png".into()], "~/Pictures/From downloads/Screens", &h);
        r.unwrap();
        assert_eq!(m.made, vec![h.join("Pictures/From downloads/Screens")]);
        assert!(h.join("Pictures/From downloads/Screens/a.png").exists());
        assert!(!h.join("Downloads/a.png").exists());
        let (back, not) = undo(&m);
        assert_eq!((back, not.len()), (2, 0));
        assert_eq!(std::fs::read(h.join("Downloads/a.png")).unwrap(), b"a");
        assert!(!h.join("Pictures/From downloads/Screens").exists());
        assert_eq!(std::fs::read(h.join("Pictures/From downloads/a.png")).unwrap(), b"old");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn nothing_is_written_over() {
        let h = home();
        std::fs::create_dir_all(h.join("Pictures")).unwrap();
        std::fs::write(h.join("Pictures/a.png"), b"keep").unwrap();
        std::fs::write(h.join("Downloads/a.png"), b"new").unwrap();
        let (m, r) = move_files(&["~/Downloads/a.png".into()], "~/Pictures", &h);
        r.unwrap();
        assert_eq!(m.moves[0].1, h.join("Pictures/a (2).png"));
        assert_eq!(std::fs::read(h.join("Pictures/a.png")).unwrap(), b"keep");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn hidden_private_and_outside_home_are_left_alone() {
        let h = home();
        assert!(full("~/.ssh/id_ed25519", &h).is_err());
        assert!(full("~/Documents/../.config/x", &h).is_err());
        assert!(full("/etc/passwd", &h).is_err());
        assert!(full("Downloads/a", &h).is_err());
        assert!(full("~/Downloads/token.txt", &h).is_err());
        assert!(full("~/Downloads/a.png", &h).is_ok());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn undo_leaves_what_changed_since() {
        let h = home();
        std::fs::write(h.join("Downloads/a.png"), b"a").unwrap();
        let (m, r) = move_files(&["~/Downloads/a.png".into()], "~/Pictures", &h);
        r.unwrap();
        std::fs::write(h.join("Downloads/a.png"), b"new one").unwrap();
        let (back, not) = undo(&m);
        assert_eq!((back, not.len()), (0, 1));
        assert_eq!(std::fs::read(h.join("Downloads/a.png")).unwrap(), b"new one");
        let _ = std::fs::remove_dir_all(&h);
    }
}
