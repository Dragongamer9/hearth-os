//! Where things live. Settings in ~/.config/nimbus with Hearth's others; nothing is written beside a wallpaper.
use std::path::{Path, PathBuf};

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}
/// The home folder (settings_file.rs asks for it too).
pub fn home() -> PathBuf { env_dir("HOME").unwrap_or_else(|| PathBuf::from("/")) }
pub fn settings() -> PathBuf { env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("nimbus/live-wallpaper.json") }
/// What it learned by itself (a wallpaper that failed and why); never a setting.
pub fn state() -> PathBuf { env_dir("XDG_STATE_HOME").unwrap_or_else(|| home().join(".local/state")).join("nimbus/live-wallpaper.json") }
pub fn cache() -> PathBuf { env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache")).join("hearth-live-wallpaper") }
pub fn runtime_root() -> Option<PathBuf> { env_dir("XDG_RUNTIME_DIR") }
/// What shows on which screen, for Mantel. Right in the session's folder: that folder is there when Mantel starts, so it
/// can watch for the file before the player has ever run.
pub fn shown() -> Option<PathBuf> { runtime_root().map(|r| r.join("hearth-live-wallpaper.json")) }
/// The control socket and the lock. None without a session.
pub fn runtime() -> Option<PathBuf> { runtime_root().map(|r| r.join("hearth-live-wallpaper")) }

pub fn hash(text: &[u8]) -> String { sha1_smol::Sha1::from(text).digest().to_string() }
/// A name for a wallpaper's own cache folder.
pub fn key(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    hash(path.as_os_str().as_bytes())[..24].to_string()
}
/// Makes a folder only this person can open.
pub fn private_dir(p: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(p)
}
