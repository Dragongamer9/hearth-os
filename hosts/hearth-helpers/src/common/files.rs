//! Folders and small files.

use std::path::{Path, PathBuf};

pub use hearth_core::paths::{config_dir, data_dir, home, write_atomic};

/// $XDG_RUNTIME_DIR, or None without one.
pub fn runtime_dir() -> Option<PathBuf> { std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(PathBuf::from) }

/// The folder with Hearth's other helpers (desktop/shell): the one this was started from (argv[0] is the old
/// program's own path), so a Store copy keeps to its own files; else where Hearth OS has them.
pub fn shell_dir() -> PathBuf {
    let started_as = std::env::args_os().take(2).map(PathBuf::from);
    for p in started_as.chain([PathBuf::from("/proc/self/exe")]).filter_map(|p| std::fs::canonicalize(p).ok()) {
        if let Some(d) = p.parent().filter(|d| d.join("hearth_rust.py").is_file()) { return d.to_path_buf(); }
    }
    hearth_core::paths::desktop_dir().join("shell")
}

/// A small file's text without the spaces around it.
pub fn read(p: impl AsRef<Path>) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).trim().to_string())
}

/// os.access: whether this person may read, write or run it.
pub fn access(p: impl AsRef<Path>, mode: libc::c_int) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_ref().as_os_str().as_bytes()) else { return false };
    // SAFETY: c is a finished C string.
    unsafe { libc::access(c.as_ptr(), mode) == 0 }
}
