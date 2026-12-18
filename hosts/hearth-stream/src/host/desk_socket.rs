//! Which desktop to show: the live `wayland-*` socket in the runtime folder, found by the stream host itself.
//!
//! Hearth Link (a user service) can start, or be restarted, while no desktop is up (the owner's PC, Dec 12, 2026: the
//! Firebox → labwc fallback restarted it with no WAYLAND_DISPLAY), and hearth-stream-host inherits that environment.
//! So WAYLAND_DISPLAY is only a hint: it's used when it answers, else every `wayland-*` socket in $XDG_RUNTIME_DIR
//! (or /run/user/<uid>) is tried, newest first, and the first one that answers is the desktop.

use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

/// The runtime folder: $XDG_RUNTIME_DIR, else /run/user/<uid>.
pub fn runtime_dir() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })),
    }
}

/// The desktop's socket and an open connection to it, or None when no desktop answers.
pub fn find_live(env_display: Option<&str>, runtime: &Path) -> Option<(PathBuf, UnixStream)> {
    candidates(env_display, runtime).into_iter().find_map(|p| UnixStream::connect(&p).ok().map(|s| (p, s)))
}

/// Where to look, in order: WAYLAND_DISPLAY (a name in the runtime folder, or a full path), then every `wayland-*`
/// socket there (not the `.lock` files), newest first.
pub fn candidates(env_display: Option<&str>, runtime: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(d) = env_display.map(str::trim).filter(|d| !d.is_empty()) {
        out.push(if d.starts_with('/') { PathBuf::from(d) } else { runtime.join(d) });
    }
    let mut found: Vec<(i64, PathBuf)> = std::fs::read_dir(runtime)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with("wayland-") && !n.ends_with(".lock")
        })
        .filter_map(|e| {
            let m = std::fs::metadata(e.path()).ok()?;
            m.file_type().is_socket().then(|| (m.mtime(), e.path()))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, p) in found {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// What to tell the person when no desktop answers. Never "switch to Desktop Mode" on its own: when Desktop Mode is
/// already on, Hearth Link started before the desktop did, and restarting it is the fix.
pub fn no_desktop_message(runtime: &Path, tried: &[PathBuf]) -> String {
    let where_ = runtime.display();
    if tried.is_empty() {
        format!("No desktop is running on this PC (nothing in {where_}). If this PC is in Desktop Mode, Hearth Link started before the desktop did: restarting Hearth Link (or signing out and in) fixes this")
    } else {
        format!("Can't reach this PC's desktop ({} tried, none answered). If this PC is in Desktop Mode, Hearth Link started before the desktop did: restarting Hearth Link (or signing out and in) fixes this",
            tried.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect::<Vec<_>>().join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-desk-socket-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn stale_variable_falls_back_to_the_live_socket() {
        // The owner's PC: WAYLAND_DISPLAY still names the old desktop's socket (gone, or left behind and dead).
        let d = tmp("stale");
        drop(UnixListener::bind(d.join("wayland-1")).unwrap()); // left behind, nothing listens
        let _live = UnixListener::bind(d.join("wayland-0")).unwrap();
        std::fs::write(d.join("wayland-0.lock"), b"").unwrap();
        let (p, _s) = find_live(Some("wayland-1"), &d).expect("the live desktop is found");
        assert_eq!(p, d.join("wayland-0"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_variable_still_finds_the_desktop() {
        let d = tmp("missing");
        let _live = UnixListener::bind(d.join("wayland-0")).unwrap();
        assert_eq!(find_live(None, &d).map(|x| x.0), Some(d.join("wayland-0")));
        assert_eq!(find_live(Some(""), &d).map(|x| x.0), Some(d.join("wayland-0")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_working_variable_is_used_first() {
        let d = tmp("first");
        let _a = UnixListener::bind(d.join("wayland-0")).unwrap();
        let _b = UnixListener::bind(d.join("wayland-1")).unwrap();
        assert_eq!(find_live(Some("wayland-1"), &d).map(|x| x.0), Some(d.join("wayland-1")));
        assert_eq!(find_live(Some(d.join("wayland-0").to_str().unwrap()), &d).map(|x| x.0), Some(d.join("wayland-0")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lock_files_and_other_sockets_are_not_desktops() {
        let d = tmp("other");
        std::fs::write(d.join("wayland-0.lock"), b"").unwrap();
        let _g = UnixListener::bind(d.join("gamescope-0")).unwrap();
        std::fs::write(d.join("wayland-9"), b"not a socket").unwrap();
        assert!(candidates(None, &d).is_empty());
        assert!(find_live(None, &d).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_message_says_to_restart_hearth_link_not_to_switch_modes() {
        let d = PathBuf::from("/run/user/1000");
        for m in [no_desktop_message(&d, &[]), no_desktop_message(&d, &[d.join("wayland-1")])] {
            assert!(m.contains("restarting Hearth Link"), "{m}");
            assert!(!m.contains("switch this PC to Desktop Mode"), "{m}");
        }
        assert!(no_desktop_message(&d, &[d.join("wayland-1")]).contains("wayland-1"));
    }
}
