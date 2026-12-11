//! The person's desktop session, for what the helper starts: an AI app often starts the connector with none of the
//! session's variables (found on the owner's PC, Dec 8, 2026: WAYLAND_DISPLAY, DISPLAY and XDG_RUNTIME_DIR were all
//! empty, so nothing with a window could be started). [`env`] works them out from what is really there, and
//! `open_app` starts an app the way the app menu would.

use super::Plan;
use crate::journal::Undo;
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The session's variables that are missing here, worked out from the folders given: the runtime folder
/// (`/run/user/<id>`), its Wayland socket, the X display, the session's message bus. One that is already set is
/// left alone.
/// This user's home folder from the system's list of users (when HOME isn't set: an AI app can start the helper
/// without it).
pub fn passwd_home() -> Option<PathBuf> {
    // SAFETY: getpwuid gives a pointer into libc's own storage, or null; the folder's name is copied out at once and
    // nothing else here calls into the users list meanwhile.
    let dir = unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_dir.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr((*pw).pw_dir).to_string_lossy().to_string()
    };
    let p = PathBuf::from(dir);
    (p.is_dir() && p != Path::new("/")).then_some(p)
}

pub fn env_from(runtime: &Path, x11: &Path, set: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let has = |k: &str| set(k).map(|v| !v.trim().is_empty()).unwrap_or(false);
    let mut out = Vec::new();
    let run: PathBuf = match set("XDG_RUNTIME_DIR").filter(|v| !v.trim().is_empty()) {
        Some(v) => PathBuf::from(v),
        None => {
            if !runtime.is_dir() {
                return out;
            }
            out.push(("XDG_RUNTIME_DIR".to_string(), runtime.to_string_lossy().to_string()));
            runtime.to_path_buf()
        }
    };
    let names = |dir: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        v.sort();
        v
    };
    if !has("WAYLAND_DISPLAY") {
        if let Some(w) = names(&run).into_iter().find(|n| n.starts_with("wayland-") && n["wayland-".len()..].chars().all(|c| c.is_ascii_digit()) && n.len() > "wayland-".len()) {
            out.push(("WAYLAND_DISPLAY".into(), w));
        }
    }
    if !has("DISPLAY") {
        if let Some(x) = names(x11).into_iter().find(|n| n.starts_with('X') && n.len() > 1 && n[1..].chars().all(|c| c.is_ascii_digit())) {
            out.push(("DISPLAY".into(), format!(":{}", &x[1..])));
        }
    }
    // HOME and USER too (the owner's Legion Go, Dec 9, 2026: an AI app started the helper with no HOME, so apps it opened
    // didn't find the Hearth Store's copies in the home folder and fell back to the built-in ones).
    if !has("HOME") {
        if let Some(h) = passwd_home() {
            out.push(("HOME".into(), h.to_string_lossy().to_string()));
        }
    }
    if !has("DBUS_SESSION_BUS_ADDRESS") && run.join("bus").exists() {
        out.push(("DBUS_SESSION_BUS_ADDRESS".into(), format!("unix:path={}", run.join("bus").to_string_lossy())));
    }
    out
}

/// The same for this PC, now.
pub fn env() -> Vec<(String, String)> {
    // SAFETY: getuid only reads the process's own user id.
    let uid = unsafe { libc::getuid() };
    env_from(&PathBuf::from(format!("/run/user/{uid}")), Path::new("/tmp/.X11-unix"), &|k| std::env::var(k).ok())
}

fn app_folders() -> Vec<PathBuf> {
    let home = hearth_ui::paths::home();
    vec![
        home.join(".local/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ]
}

/// A menu entry's name and what it runs (its Exec line without the %f, %u… placeholders).
pub fn entry(text: &str) -> Option<(String, String)> {
    let mut inside = false;
    let (mut name, mut exec) = (String::new(), String::new());
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            inside = l == "[Desktop Entry]";
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(v) = l.strip_prefix("Name=") {
            if name.is_empty() {
                name = v.trim().to_string();
            }
        } else if let Some(v) = l.strip_prefix("Exec=") {
            if exec.is_empty() {
                exec = v.split_whitespace().filter(|t| !(t.len() == 2 && t.starts_with('%'))).collect::<Vec<_>>().join(" ");
            }
        }
    }
    (!exec.is_empty()).then_some((if name.is_empty() { exec.clone() } else { name }, exec))
}

/// The app asked for: a menu entry by its file name ("hearth-mods", "org.mozilla.firefox"), then by the name people
/// see ("Mod Manager"), then a program by name. (name, command line)
fn find_app(app: &str, folders: &[PathBuf], programs: &[PathBuf]) -> Option<(String, String)> {
    let id = app.trim_end_matches(".desktop");
    for d in folders {
        if let Ok(t) = std::fs::read_to_string(d.join(format!("{id}.desktop"))) {
            if let Some(e) = entry(&t) {
                return Some(e);
            }
        }
    }
    let want = app.to_lowercase();
    for d in folders {
        let mut files: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "desktop").unwrap_or(false)).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            if let Some((name, exec)) = std::fs::read_to_string(&f).ok().as_deref().and_then(entry) {
                if name.to_lowercase() == want {
                    return Some((name, exec));
                }
            }
        }
    }
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        for d in programs {
            let p = d.join(id);
            if p.is_file() {
                return Some((id.to_string(), p.to_string_lossy().to_string()));
            }
        }
    }
    None
}

fn asked(args: &Value) -> Result<(String, String), String> {
    let app = args.get("app").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| "\"app\" is missing (an app's name, like Mod Manager or hearth-mods)".to_string())?;
    if app.len() > 200 || app.contains('/') || app.chars().any(|c| c.is_control()) {
        return Err(format!("\"{app}\" isn't an app's name"));
    }
    let home = hearth_ui::paths::home();
    let programs = [PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin"), home.join(".local/bin"), PathBuf::from("/usr/libexec/hearth/apps"), PathBuf::from("/usr/games")];
    let (name, exec) = find_app(app, &app_folders(), &programs).ok_or_else(|| format!("No app called \"{app}\" was found on this PC (not in the app menu, and not a program by that name)."))?;
    let more = args.get("args").and_then(Value::as_str).unwrap_or("").trim();
    if more.len() > 1000 || more.chars().any(|c| c.is_control()) {
        return Err("\"args\" is one short line".into());
    }
    let line = if more.is_empty() { exec } else { format!("{exec} {more}") };
    if super::command::guard(&line, false) != super::command::Guard::Free {
        return Err("That isn't opening an app: use run_command, admin_command or power for it. Nothing was opened.".into());
    }
    Ok((name, line))
}

pub fn open_app_plan(args: &Value) -> Result<Plan, String> {
    let (name, line) = asked(args)?;
    Ok(Plan { what: format!("Opened {name} ({line})"), undo: Undo::Nothing { why: "an app that was opened is closed by hand".into() } })
}

pub fn open_app(args: &Value) -> Result<Value, String> {
    let (name, line) = asked(args)?;
    let mut c = Command::new("/bin/sh");
    c.arg("-c").arg(format!("exec {line}")).current_dir(hearth_ui::paths::home()).envs(env()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| format!("{name} couldn't be started: {e}"))?;
    let pid = child.id();
    std::thread::sleep(std::time::Duration::from_millis(600));
    match child.try_wait() {
        Ok(Some(s)) if !s.success() => Err(format!("{name} started and stopped right away (exit code {}). Its own log may say why.", s.code().map(|c| c.to_string()).unwrap_or_else(|| "none".into()))),
        Ok(Some(_)) => Ok(json!({"opened": name, "command": line, "still_open": false, "note": "it ended at once without an error (some apps hand over to one that is already open)"})),
        _ => {
            // it stays open after this: wait for it somewhere so it never lingers as a finished process
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(json!({"opened": name, "command": line, "still_open": true, "pid": pid}))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-helper-session-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_sessions_variables_are_worked_out_when_the_ai_app_gave_none() {
        // the owner's PC, Dec 8: the Claude app started the connector with WAYLAND_DISPLAY, DISPLAY and XDG_RUNTIME_DIR empty
        let d = dir("env");
        let (run, x11) = (d.join("run"), d.join("x11"));
        std::fs::create_dir_all(&run).unwrap();
        std::fs::create_dir_all(&x11).unwrap();
        for f in ["wayland-0", "wayland-0.lock", "bus", "pipewire-0"] {
            std::fs::write(run.join(f), "").unwrap();
        }
        std::fs::write(x11.join("X0"), "").unwrap();
        let none = |_: &str| -> Option<String> { None };
        let got = env_from(&run, &x11, &none);
        let get = |k: &str| got.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
        assert_eq!(get("XDG_RUNTIME_DIR"), Some(run.to_string_lossy().to_string()));
        assert_eq!(get("WAYLAND_DISPLAY").as_deref(), Some("wayland-0"), "the socket, never its .lock");
        assert_eq!(get("DISPLAY").as_deref(), Some(":0"));
        assert_eq!(get("DBUS_SESSION_BUS_ADDRESS"), Some(format!("unix:path={}", run.join("bus").to_string_lossy())));
        // what is already set is left alone; an empty one counts as missing
        let some = |k: &str| -> Option<String> { match k { "WAYLAND_DISPLAY" => Some("wayland-7".into()), "DISPLAY" => Some("".into()), _ => None } };
        let got = env_from(&run, &x11, &some);
        assert!(!got.iter().any(|(k, _)| k == "WAYLAND_DISPLAY"));
        assert!(got.iter().any(|(k, v)| k == "DISPLAY" && v == ":0"));
        // no session at all (a server, CI): nothing is made up
        assert!(env_from(&d.join("nope"), &d.join("nope"), &none).is_empty());
    }

    #[test]
    fn an_app_is_found_by_its_file_its_name_or_as_a_program() {
        let d = dir("apps");
        let (menu, bin) = (d.join("applications"), d.join("bin"));
        std::fs::create_dir_all(&menu).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(menu.join("hearth-mods.desktop"), "[Desktop Entry]\nType=Application\nName=Mod Manager\nExec=/usr/bin/hearth-mods %U\nIcon=x\n\n[Desktop Action new]\nName=New\nExec=/usr/bin/hearth-mods --new\n").unwrap();
        std::fs::write(bin.join("foot"), "").unwrap();
        let (f, p) = (vec![menu.clone()], vec![bin.clone()]);
        assert_eq!(find_app("hearth-mods", &f, &p), Some(("Mod Manager".into(), "/usr/bin/hearth-mods".into())), "its placeholders are dropped, and only its own Exec is used");
        assert_eq!(find_app("hearth-mods.desktop", &f, &p).unwrap().1, "/usr/bin/hearth-mods");
        assert_eq!(find_app("mod manager", &f, &p).unwrap().0, "Mod Manager");
        assert_eq!(find_app("foot", &f, &p), Some(("foot".into(), bin.join("foot").to_string_lossy().to_string())));
        assert_eq!(find_app("nothing-like-it", &f, &p), None);
    }
}
