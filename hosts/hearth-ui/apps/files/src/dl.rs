//! DirectLook from Hearth Files (rustyfiles board 2, docs/mockups/files-rustyfiles/files-rustyfiles-2-directlook.png):
//! Space starts it as its own program (hearth-directlook, src/directlook.rs), so a heavy video never slows Files. It
//! gets the folder's files in the order Files shows them, so ◀ ▶ go through them. Found beside Files' own program
//! first (the Hearth Store's copy in the home folder), then on the PATH; when it isn't there, Files' own preview shows.

use std::path::PathBuf;

/// Where hearth-directlook is: beside this program (the Store's copy), else on the PATH.
pub fn program() -> Option<PathBuf> {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        let p = dir.join("hearth-directlook");
        if p.is_file() {
            return Some(p);
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("hearth-directlook")).find(|p| p.is_file())
}

/// The list file DirectLook reads: one path a line.
fn list_file() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join(format!("hearth-directlook-{}.list", std::process::id()))
}

/// Opens `files[at]` in DirectLook with the rest of `files` to go through. False when it couldn't start.
pub fn open(files: &[String], at: usize) -> bool {
    let Some(prog) = program() else { return false };
    if files.is_empty() {
        return false;
    }
    let lf = list_file();
    if std::fs::write(&lf, files.join("\n")).is_err() {
        return false;
    }
    std::process::Command::new(prog)
        .arg("--list")
        .arg(&lf)
        .arg("--at")
        .arg(at.min(files.len() - 1).to_string())
        .stdin(std::process::Stdio::null())
        .spawn()
        .is_ok()
}
