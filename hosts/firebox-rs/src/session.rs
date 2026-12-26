//! What Firebox does around a sign-in: its files (rc.xml, menu.xml, themerc-override, environment, autostart, shutdown)
//! found the way labwc's manual says (labwc(1), labwc-config(5)), the `environment` file's variables, the words Mantel's
//! helpers look for in their environment, the autostart and shutdown scripts, and telling D-Bus and systemd which
//! display this is. Files are only read, never written.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use tracing::{info, warn};

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn config_home() -> PathBuf {
    env_path("XDG_CONFIG_HOME").unwrap_or_else(|| env_path("HOME").unwrap_or_else(|| "/".into()).join(".config"))
}

/// The folders to look in, the person's own first: the one given with -C and no other, else ~/.config/labwc and
/// /etc/xdg/labwc (or $XDG_CONFIG_DIRS).
pub fn folders(config_dir: Option<&Path>) -> Vec<PathBuf> {
    if let Some(d) = config_dir {
        return vec![d.to_path_buf()];
    }
    let system = std::env::var("XDG_CONFIG_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/etc/xdg".into());
    std::iter::once(config_home().join("labwc"))
        .chain(system.split(':').filter(|s| s.starts_with('/')).map(|s| Path::new(s).join("labwc")))
        .collect()
}

/// The files called `name`, in the order to read them: the first folder's only, or with -m every one, the person's last.
pub fn files(name: &str) -> Vec<PathBuf> {
    let o = crate::options::get();
    if name == "rc.xml" {
        if let Some(c) = &o.config {
            return vec![c.clone()];
        }
    }
    let mut all: Vec<PathBuf> =
        folders(o.config_dir.as_deref()).into_iter().map(|d| d.join(name)).filter(|p| p.is_file()).collect();
    if o.merge {
        all.reverse();
    } else {
        all.truncate(1);
    }
    all
}

/// One line of an `environment` file: VARIABLE=value, with $VARIABLE, ${VARIABLE} and ~ filled in.
pub fn env_line(line: &str, get: &dyn Fn(&str) -> Option<String>) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (k, v) = line.split_once('=')?;
    let k = k.trim();
    if k.is_empty() {
        return None;
    }
    let v = v.trim();
    let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
    Some((k.to_string(), fill_in(v, get)))
}

/// $NAME and ${NAME} (nothing when unset), and a ~ that starts a path.
pub fn fill_in(v: &str, get: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let b: Vec<char> = v.chars().collect();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '$' => {
                let braces = b.get(i + 1) == Some(&'{');
                let from = i + 1 + braces as usize;
                let mut to = from;
                while to < b.len() && word(b[to]) {
                    to += 1;
                }
                if to == from || (braces && b.get(to) != Some(&'}')) {
                    out.push('$');
                    i += 1;
                    continue;
                }
                let name: String = b[from..to].iter().collect();
                out.push_str(&get(&name).unwrap_or_default());
                i = to + braces as usize;
            }
            '~' if (i == 0 || b[i - 1] == ':' || b[i - 1] == '=') && matches!(b.get(i + 1), None | Some('/') | Some(':')) => {
                out.push_str(&get("HOME").unwrap_or_else(|| "~".into()));
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The variables every app started here gets, and Mantel's helpers ask for.
pub fn set_environment() {
    let unset = |k: &str| std::env::var_os(k).is_none();
    if unset("XDG_CURRENT_DESKTOP") {
        std::env::set_var("XDG_CURRENT_DESKTOP", "labwc:wlroots");
    }
    std::env::set_var("XDG_SESSION_TYPE", "wayland");
    if unset("_JAVA_AWT_WM_NONREPARENTING") {
        std::env::set_var("_JAVA_AWT_WM_NONREPARENTING", "1");
    }
    let get = |k: &str| std::env::var(k).ok();
    for f in environment_files() {
        let Ok(text) = std::fs::read_to_string(&f) else {
            warn!(file = %f.display(), "environment: can't be read");
            continue;
        };
        for l in text.lines() {
            if let Some((k, v)) = env_line(l, &get) {
                std::env::set_var(k, v);
            }
        }
        info!(file = %f.display(), "environment read");
    }
    // `kill -HUP $LABWC_PID` is how Mantel's settings make it read its files again
    std::env::set_var("LABWC_PID", std::process::id().to_string());
}

fn environment_files() -> Vec<PathBuf> {
    let o = crate::options::get();
    let mut out: Vec<Vec<PathBuf>> = Vec::new();
    for d in folders(o.config_dir.as_deref()) {
        let mut here = Vec::new();
        let f = d.join("environment");
        if f.is_file() {
            here.push(f);
        }
        let mut more: Vec<PathBuf> = std::fs::read_dir(d.join("environment.d"))
            .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "env")).collect())
            .unwrap_or_default();
        more.sort();
        here.append(&mut more);
        if !here.is_empty() {
            out.push(here);
            if !o.merge {
                break;
            }
        }
    }
    out.reverse();
    out.concat()
}

/// The autostart script, `-s` and `-S`'s commands.
pub fn autostart() -> Vec<String> {
    files("autostart").last().map(|f| vec!["sh".to_string(), f.to_string_lossy().into_owned()]).unwrap_or_default()
}

/// Ending: the shutdown script is started (nothing waits for it).
pub fn shutdown() {
    for f in files("shutdown") {
        if let Err(e) = Command::new("sh").arg(&f).stdin(Stdio::null()).spawn() {
            warn!(file = %f.display(), "shutdown script: {e}");
        }
    }
}

const TELL: [&str; 7] =
    ["WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE", "XCURSOR_SIZE", "XCURSOR_THEME", "LABWC_PID"];

/// Programs D-Bus and systemd start get this display too; only on real screens, unless LABWC_UPDATE_ACTIVATION_ENV says.
pub fn tell_activation(on_screens: bool, up: bool) {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        return;
    }
    let want = match std::env::var("LABWC_UPDATE_ACTIVATION_ENV").as_deref() {
        Ok("1" | "true" | "yes" | "on") => true,
        Ok("0" | "false" | "no" | "off") => false,
        _ => on_screens,
    };
    if !want {
        return;
    }
    let quiet = |c: &mut Command| {
        let c = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Ok(mut child) = c.spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    };
    if up {
        quiet(Command::new("dbus-update-activation-environment").args(TELL));
        quiet(Command::new("systemctl").args(["--user", "import-environment"]).args(TELL));
    } else {
        quiet(Command::new("dbus-update-activation-environment").args(TELL.iter().map(|k| format!("{k}="))));
        quiet(Command::new("systemctl").args(["--user", "unset-environment"]).args(TELL));
    }
}

/// `--exit` and `--reconfigure`: a signal to the Firebox this was started in. Its exit code.
pub fn signal_running(signal: i32) -> i32 {
    let Some(pid) = std::env::var("LABWC_PID").ok().and_then(|p| p.trim().parse::<i32>().ok()).filter(|p| *p > 1) else {
        eprintln!("firebox-rs: LABWC_PID isn't set: this isn't inside a running Firebox");
        return 1;
    };
    let word = if signal == signal_hook::consts::SIGHUP { "-HUP" } else { "-TERM" };
    match Command::new("kill").args([word, &pid.to_string()]).status() {
        Ok(s) if s.success() => 0,
        _ => {
            eprintln!("firebox-rs: no Firebox with the number {pid} is running");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_lines() {
        let get = |k: &str| match k {
            "HOME" => Some("/home/chris".to_string()),
            "A" => Some("one".to_string()),
            _ => None,
        };
        let line = |l: &str| env_line(l, &get);
        assert_eq!(line("XCURSOR_SIZE=24"), Some(("XCURSOR_SIZE".into(), "24".into())));
        assert_eq!(line("# a word"), None);
        assert_eq!(line(""), None);
        assert_eq!(line("X=$A-${A}!$B."), Some(("X".into(), "one-one!.".into())));
        assert_eq!(line("X=~/bin:~/lib"), Some(("X".into(), "/home/chris/bin:/home/chris/lib".into())));
        assert_eq!(line("X=a~b $ ${"), Some(("X".into(), "a~b $ ${".into())));
        assert_eq!(line("QT_QPA_PLATFORM=wayland;xcb"), Some(("QT_QPA_PLATFORM".into(), "wayland;xcb".into())));
        assert_eq!(line("_JAVA=\"1\""), Some(("_JAVA".into(), "1".into())));
    }

    #[test]
    fn only_the_given_folder() {
        assert_eq!(folders(Some(Path::new("/x"))), vec![PathBuf::from("/x")]);
        assert!(folders(None).last().unwrap().ends_with("labwc"));
    }
}
