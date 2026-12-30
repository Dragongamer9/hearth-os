//! Process spawning and session environment.

use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

use tracing::{info, warn};

/// True when running as the login session (on a TTY) rather than nested.
static IS_SESSION: AtomicBool = AtomicBool::new(false);

pub fn set_session(is_session: bool) {
    IS_SESSION.store(is_session, Ordering::Relaxed);
}

pub fn is_session() -> bool {
    IS_SESSION.load(Ordering::Relaxed)
}

/// True when running as the login screen under greetd.
static IS_GREETER: AtomicBool = AtomicBool::new(false);

pub fn set_greeter(on: bool) {
    IS_GREETER.store(on, Ordering::Relaxed);
}

pub fn is_greeter() -> bool {
    IS_GREETER.load(Ordering::Relaxed)
}

/// Runs `cmd` through the shell, detached into its own process group.
pub fn spawn(cmd: &str) {
    let cmd = cmd.to_string();
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(&cmd)
        .stdin(Stdio::null())
        .process_group(0);
    match command.spawn() {
        Ok(mut child) => {
            // Reap it so it doesn't linger as a zombie.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => warn!(cmd, "failed to spawn: {err}"),
    }
}

/// Sets the variables clients need. Called once the wayland socket exists.
pub fn setup_environment(socket_name: &std::ffi::OsStr) {
    // Safety: called from the main thread during startup, before helper threads read env.
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", socket_name);
        // Both installed sessions and nested development runs spawn sibling
        // apps by name. Prefer the running compositor's own binary directory,
        // then the user installation. Nested runs change only their own env;
        // export_environment below never updates the host session for them.
        let data_home = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
        let installed_bin = data_home.join("lumen/bin");
        let old_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths: Vec<_> = std::env::split_paths(&old_path).collect();
        paths.retain(|path| path != &installed_bin);
        paths.insert(0, installed_bin);
        if let Some(bin) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf)) {
            paths.retain(|path| path != &bin);
            paths.insert(0, bin);
        }
        if let Ok(path) = std::env::join_paths(paths) { std::env::set_var("PATH", path); }
        if is_session() {
            std::env::set_var("XDG_CURRENT_DESKTOP", "Lumen");
            std::env::set_var("XDG_SESSION_DESKTOP", "Lumen");
            std::env::set_var("XDG_SESSION_TYPE", "wayland");
            std::env::set_var("MOZ_ENABLE_WAYLAND", "1");
            std::env::set_var("QT_QPA_PLATFORM", "wayland;xcb");
            std::env::set_var("QT_WAYLAND_DISABLE_WINDOWDECORATION", "0");
            // Prefer the desktop portal for GTK file chooser requests. This lets
            // Lumen own the chooser route instead of apps creating fallback dialogs.
            std::env::set_var("GTK_USE_PORTAL", "1");
            std::env::set_var("SDL_VIDEODRIVER", "wayland,x11");
            std::env::set_var("_JAVA_AWT_WM_NONREPARENTING", "1");
            std::env::set_var("ELECTRON_OZONE_PLATFORM_HINT", "auto");
        }
        std::env::remove_var("DISPLAY");
    }
    export_environment(&[
        "WAYLAND_DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "XDG_SESSION_TYPE",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "PATH",
        "GTK_USE_PORTAL",
        "XCURSOR_THEME",
        "XCURSOR_SIZE",
        "XCURSOR_PATH",
    ]);
    if is_session() {
        // Activate after exporting the actual Wayland socket and desktop name.
        // The frontend selects lumen-portals.conf and activates the backend via
        // its installed D-Bus service. Do not start duplicate daemons or replace
        // a frontend belonging to another active graphical session.
        start_portal();
    }
}

fn start_portal() {
    std::thread::spawn(|| {
        // The helper tries D-Bus activation, then execs a frontend directly if
        // graphical-session.target's Requisite prevents systemd activation.
        // setpriv ties that direct frontend to Lumen's lifetime without
        // starting/stopping a shared graphical target or replacing a daemon.
        let helper = portal_helper_path(std::env::current_exe().ok());
        match Command::new("setpriv").args(["--pdeathsig", "TERM"]).arg(helper).arg("--start-frontend")
            .stdin(Stdio::null()).process_group(0).spawn()
        {
            Ok(mut child) => { let _ = child.wait(); }
            Err(error) => warn!(%error, "could not start desktop portal frontend helper"),
        }
    });
}

fn portal_helper_path(executable: Option<std::path::PathBuf>) -> std::path::PathBuf {
    // The compositor and its portal are packaged together, whether installed
    // system-wide, per-user, or running from a development build directory.
    executable.map(|exe| exe.with_file_name("lumen-portal"))
        .unwrap_or_else(|| "lumen-portal".into())
}

#[cfg(test)]
mod package_tests {
    use super::portal_helper_path;

    #[test]
    fn portal_uses_the_running_installation() {
        for dir in ["/usr/bin", "/home/test/.local/share/lumen/bin", "/build/target/release"] {
            let dir = std::path::Path::new(dir);
            assert_eq!(portal_helper_path(Some(dir.join("lumen"))), dir.join("lumen-portal"));
        }
        assert_eq!(portal_helper_path(None), std::path::PathBuf::from("lumen-portal"));
    }
}

/// Makes `vars` visible to systemd user units and D-Bus activated services
/// (portals, notification daemons…). Only done for a real session, so a nested
/// test run doesn't hijack the host desktop's environment.
pub fn export_environment(vars: &[&str]) {
    if !is_session() {
        return;
    }
    let vars: Vec<&str> = vars.iter().copied().filter(|v| std::env::var_os(v).is_some()).collect();
    if vars.is_empty() {
        return;
    }
    let _ = Command::new("systemctl")
        .arg("--user")
        .arg("import-environment")
        .args(&vars)
        .status();
    let _ = Command::new("dbus-update-activation-environment")
        .arg("--systemd")
        .args(&vars)
        .status();
    info!(?vars, "exported session environment");
}

pub fn run_autostart(commands: &[String]) {
    for cmd in commands {
        info!(cmd, "autostart");
        spawn(cmd);
    }
}
