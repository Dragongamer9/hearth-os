//! Hearth Theater (hosts/hearth-theater), your own wall of video sites, opened from Game Mode's menu (Theater). It
//! opens full screen inside gamescope like Bazaar (its window is a program Hearth opened, so it goes in front). It reads
//! the controller itself (its viewer moves its own real pointer), so the controller mouse stays off.
//!
//! Its windows are drawn by Hearth's Chromium (/usr/lib/hearth-electron, `hearth-electron --hearth-theater`), so Game
//! Mode only offers it when that is there too. Theater runs as its own program: whatever happens to it (it can't
//! start, it crashes) stays in its own log (`log_file`, a section of Send logs) and never touches Game Mode.

use std::path::{Path, PathBuf};

pub const BIN: &str = "hearth-theater";

/// Where Theater is: the system image's /usr/bin (or /usr/local/bin), looking in `root` ("/" normally).
pub fn find_in(root: &Path) -> Option<PathBuf> {
    ["usr/bin", "usr/local/bin"].iter().map(|d| root.join(d).join(BIN)).find(|b| b.is_file())
}

pub fn find() -> Option<PathBuf> { find_in(Path::new("/")) }

/// Theater's Hearth Store part (quick-update.yml hearth-theater): its copy, when installed, is
/// ~/.local/share/hearth/parts/hearth-theater/<version>/hearth-theater.
pub const PART: &str = "hearth-theater";
pub const HEARTH_PART: &str = "/usr/libexec/hearth/hearth-part";

/// Whether a Store copy of Theater is installed in `parts` (~/.local/share/hearth/parts).
pub fn store_copy_in(parts: &Path) -> bool { parts.join(PART).join("part.json").is_file() }

fn parts_dir() -> PathBuf { crate::paths::home().join(".local/share/hearth/parts") }

/// What opens Theater: with a Store copy installed and the helper there, hearth-part (it starts the copy, or the
/// built-in one whenever the copy is missing, wasn't made for this Hearth OS or fails, red flag 2); otherwise the
/// built-in program, as before. `root` stands for "/", `parts` for ~/.local/share/hearth/parts.
pub fn command_in(root: &Path, parts: &Path) -> Option<(PathBuf, Vec<String>)> {
    let builtin = find_in(root).unwrap_or_else(|| PathBuf::from("/usr/bin").join(BIN));
    let helper = root.join(HEARTH_PART.trim_start_matches('/'));
    if store_copy_in(parts) && helper.is_file() {
        return Some((helper, vec!["run".into(), PART.into(), builtin.to_string_lossy().to_string()]));
    }
    find_in(root).map(|b| (b, Vec::new()))
}

pub fn command() -> Option<(PathBuf, Vec<String>)> { command_in(Path::new("/"), &parts_dir()) }

/// Hearth's Chromium, which draws Theater's windows (looking in `root`).
pub fn electron_in(root: &Path) -> Option<PathBuf> {
    ["usr/lib/hearth-electron/hearth-electron", "usr/local/lib/hearth-electron/hearth-electron"].iter().map(|d| root.join(d)).find(|b| b.is_file())
}

/// Whether Game Mode shows Theater in its menu: when the image has it and the Chromium that draws it.
pub fn available() -> bool { cfg!(target_os = "linux") && command().is_some() && electron_in(Path::new("/")).is_some() }

/// Theater's own log (~/.local/share/hearth-theater/theater.log): its start, the renderer, pages, the pointer.
pub fn log_file() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| crate::paths::home().join(".local/share"))
        .join("hearth-theater").join("theater.log")
}

/// Opens Theater (full screen in Game Mode). Returns {ok}.
pub fn open(game_mode: bool) -> Result<serde_json::Value, String> {
    let (bin, mut args) = command().ok_or("Hearth Theater isn't on this system yet")?;
    if game_mode { args.push("--fullscreen".into()); }
    crate::bridge::log(&format!("theater: opening {} {}", bin.display(), args.join(" ")));
    std::process::Command::new(&bin).args(&args).current_dir(crate::paths::home())
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map(crate::procs::detach).map_err(|e| format!("Couldn't open Theater: {e}"))?;
    Ok(serde_json::json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_where_it_is() {
        let root = std::env::temp_dir().join(format!("hearth-theater-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(find_in(&root), None);
        std::fs::create_dir_all(root.join("usr/local/bin")).unwrap();
        std::fs::write(root.join("usr/local/bin").join(BIN), "").unwrap();
        assert_eq!(find_in(&root), Some(root.join("usr/local/bin").join(BIN)));
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("usr/bin").join(BIN), "").unwrap();
        assert_eq!(find_in(&root), Some(root.join("usr/bin").join(BIN)));
        assert_eq!(electron_in(&root), None);
        std::fs::create_dir_all(root.join("usr/lib/hearth-electron")).unwrap();
        std::fs::write(root.join("usr/lib/hearth-electron/hearth-electron"), "").unwrap();
        assert_eq!(electron_in(&root), Some(root.join("usr/lib/hearth-electron/hearth-electron")));
        assert!(log_file().ends_with("hearth-theater/theater.log"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Red flag 13: Game Mode opens the Hearth Store's copy of Theater (through hearth-part), else the built-in one.
    #[test]
    fn opens_the_stores_copy_through_hearth_part() {
        let root = std::env::temp_dir().join(format!("hearth-theater-cmd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let parts = root.join("home/.local/share/hearth/parts");
        assert_eq!(command_in(&root, &parts), None, "nothing at all");
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("usr/bin").join(BIN), "").unwrap();
        assert_eq!(command_in(&root, &parts), Some((root.join("usr/bin").join(BIN), vec![])), "no copy: the built-in one");
        std::fs::create_dir_all(parts.join(PART)).unwrap();
        std::fs::write(parts.join(PART).join("part.json"), "{}").unwrap();
        assert_eq!(command_in(&root, &parts), Some((root.join("usr/bin").join(BIN), vec![])), "no helper: the built-in one");
        std::fs::create_dir_all(root.join("usr/libexec/hearth")).unwrap();
        std::fs::write(root.join("usr/libexec/hearth/hearth-part"), "").unwrap();
        let bin = root.join("usr/bin").join(BIN).to_string_lossy().to_string();
        assert_eq!(command_in(&root, &parts), Some((root.join("usr/libexec/hearth/hearth-part"), vec!["run".to_string(), PART.to_string(), bin])));
        let _ = std::fs::remove_dir_all(&root);
    }
}
