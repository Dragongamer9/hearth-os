//! Your servers without anybody signed in (Settings › Home server's own apps in containers, the AI engines): a home server that
//! comes back after a power cut serves again by itself. Off until an administrator turns it on (/etc/hearth/serve-always, a name a line).
//!
//! `hearth-session --serve` (services/home-servers.service, as root) looks after it: once the sign-in screen or the desktop is really
//! there, and while a person on the list isn't signed in, it runs `hearth-session --servers` as them. That one is a small service
//! manager with nothing in it but the timers they turned on for servers: no sound, no message bus, nothing of a desktop. logind keeps
//! their /run/user (linger), which Podman needs to be the same one all the time.
//!
//! Signing in: the desktop's own manager takes over. The small one lets go of its place at once, so signing in waits for nothing, and
//! stops its servers in the background; the ordinary timers start them again a minute later. Signing out: the other way round.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const LIST: &str = "/etc/hearth/serve-always";

/// The timers that are servers: what they start asks for no screen, no sound and nobody's answer.
const SERVERS: [&str; 9] = ["hearth-vaultwarden", "hearth-nextcloud", "hearth-home-assistant", "hearth-kokoro", "hearth-comfyui", "hearth-voice-studio", "hearth-colibri", "hearth-server-worlds", "hearth-server-ntfy"];

/// Whose servers run without them, from the list. A name that couldn't be an account is left out.
pub fn names(list: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for n in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if n.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c)) && !v.iter().any(|x| x == n) {
            v.push(n.into());
        }
    }
    v
}

pub fn is_server(timer: &str) -> bool {
    let Some(n) = timer.strip_suffix(".timer") else { return false };
    SERVERS.contains(&n) || n.strip_prefix("hearth-app@").is_some_and(|i| !i.is_empty())
}

pub fn mark(runtime: &str) -> PathBuf {
    Path::new(runtime).join("hearth/servers.pid")
}

/// Signing in: the small manager is asked to let go, and has let go of its place (its socket) when this returns. Never longer than `limit`.
pub fn hand_over(runtime: &str, socket: &Path, limit: Duration) -> bool {
    let Some(pid) = std::fs::read_to_string(mark(runtime)).ok().and_then(|t| t.trim().parse::<i32>().ok()).filter(|p| *p > 1) else { return false };
    let named = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    if !named.split(|b| *b == 0).any(|w| w == b"--servers") {
        return false;
    }
    unsafe { libc::kill(pid, libc::SIGTERM) };
    let begun = Instant::now();
    while socket.exists() && begun.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(20));
    }
    if socket.exists() {
        // It's stuck: signing in matters more.
        unsafe { libc::kill(pid, libc::SIGKILL) };
        let _ = std::fs::remove_file(socket);
    }
    true
}

/// After signing out: what a desktop left lying in /run/user (sockets, "the desktop is up"). logind empties the folder then, but not for
/// somebody whose servers go on; the next start of a desktop, and the login screen, must not take them for real. Folders stay: Podman's are there.
pub fn tidy(runtime: &Path) {
    for e in std::fs::read_dir(runtime).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| !t.is_dir()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_servers_run_without_anybody() {
        for t in ["hearth-app@immich.timer", "hearth-vaultwarden.timer", "hearth-nextcloud.timer", "hearth-server-worlds.timer"] {
            assert!(is_server(t), "{t}");
        }
        for t in ["hearth-app@.timer", "hearth-store-check.timer", "hearth-claude-update.timer", "hearth-app-history.timer", "hearth-vaultwarden.service", "syncthing.service", "x"] {
            assert!(!is_server(t), "{t}");
        }
    }

    #[test]
    fn a_desktop_leaves_nothing_that_looks_like_one() {
        let d = std::env::temp_dir().join(format!("hearth-tidy-{}", std::process::id()));
        std::fs::create_dir_all(d.join("containers/storage")).unwrap();
        std::fs::write(d.join("containers/storage/x"), "").unwrap();
        std::fs::write(d.join("hearth-shell-up"), "").unwrap();
        let _s = std::os::unix::net::UnixListener::bind(d.join("wayland-0")).unwrap();
        tidy(&d);
        assert!(!d.join("hearth-shell-up").exists() && std::fs::symlink_metadata(d.join("wayland-0")).is_err() && d.join("containers/storage/x").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_list_is_names() {
        assert_eq!(names("# who\nchris\n\n chris \n../x\ndad y\nmum\n"), ["chris", "mum"]);
    }

    #[test]
    fn somebody_elses_number_is_never_stopped() {
        let d = std::env::temp_dir().join(format!("hearth-serve-{}", std::process::id()));
        std::fs::create_dir_all(d.join("hearth")).unwrap();
        let r = d.to_str().unwrap();
        assert!(!hand_over(r, &d.join("sock"), Duration::from_millis(50)));
        std::fs::write(mark(r), format!("{}\n", std::process::id())).unwrap();
        assert!(!hand_over(r, &d.join("sock"), Duration::from_millis(50)), "a number left from another start: this test's own");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
