//! Brackhorn's own desktop, asked directly over the socket its Settings use (`$XDG_RUNTIME_DIR/brackhorn-<display>.settings`,
//! only this person's): the open windows, the pointer, typing and keys. It also shows the person who is at it and what
//! it's doing, with Pause and Stop, and asks them things. One JSON line each way. Nothing here on another desktop.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

static WHO: Mutex<String> = Mutex::new(String::new());

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| {
        // SAFETY: it only gives the number of who runs this.
        PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }))
    })
}

fn sockets(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("brackhorn-") && n.ends_with(".settings")).unwrap_or(false)).collect();
    v.sort();
    v
}

/// The desktop that's running, if it's Brackhorn's. (One that ended leaves its socket's name behind: only one that answers counts.)
fn desk() -> Option<UnixStream> {
    sockets(&runtime()).iter().rev().find_map(|p| UnixStream::connect(p).ok())
}

pub fn there() -> bool {
    desk().is_some()
}

fn say_to(mut s: UnixStream, what: &Value, wait: Duration) -> Result<Value, String> {
    let gone = |e: std::io::Error| format!("The desktop didn't answer ({e}).");
    s.set_read_timeout(Some(wait)).map_err(gone)?;
    s.write_all(format!("{what}\n").as_bytes()).map_err(gone)?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(gone)?;
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| "The desktop's answer couldn't be read.".to_string())?;
    match v["is"].as_str() {
        Some("no") | Some("error") => Err(v["error"].as_str().unwrap_or("The desktop said no.").to_string()),
        _ => Ok(v),
    }
}

pub fn ask(what: &Value) -> Result<Value, String> {
    say_to(desk().ok_or("Brackhorn's desktop isn't running.")?, what, Duration::from_secs(20))
}

/// Shows the person who is at it and what it does now. An error is the person's no (Pause, Stop, a locked PC).
pub fn begins(who: &str, doing: &str) -> Result<(), String> {
    *WHO.lock().unwrap_or_else(|e| e.into_inner()) = who.to_string();
    if !there() {
        return Ok(());
    }
    ask(&json!({"ai": {"who": who, "doing": doing}})).map(|_| ())
}

/// The switch in Settings changed: what was stopped may go on, or stops now.
pub fn allowed(on: bool) {
    if there() {
        let _ = ask(&json!({"ai": {"on": on}}));
    }
}

/// Asks the person on the screen. Nobody answering is a no.
pub fn person(what: &str, why: &str, yes: &str) -> Result<bool, String> {
    let who = WHO.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let who = if who.is_empty() { "An AI".to_string() } else { who };
    let v = say_to(desk().ok_or("Brackhorn's desktop isn't running.")?, &json!({"ask": {"who": who, "what": what, "why": why, "yes": yes}}), Duration::from_secs(100))?;
    Ok(v["yes"].as_bool() == Some(true))
}

pub fn windows() -> Result<Value, String> {
    let v = ask(&json!({"windows": true}))?;
    let list = v["windows"].as_array().cloned().unwrap_or_default();
    let front = list.iter().find(|w| w["front"] == true).map(|w| w["title"].clone()).unwrap_or(Value::Null);
    let windows: Vec<Value> = list.iter().map(|w| json!({"title": w["title"], "app": w["app"], "in_front": w["front"], "minimized": w["minimized"], "maximized": w["maximized"], "fullscreen": w["fullscreen"]})).collect();
    Ok(json!({"found": true, "in_front": front, "count": windows.len(), "windows": windows}))
}

pub fn window_do(title: &str, what: &str) -> Result<Value, String> {
    let v = ask(&json!({"windows": true}))?;
    let id = v["windows"].as_array().into_iter().flatten().find(|w| w["title"] == title).map(|w| w["id"].clone())
        .ok_or("No window with exactly that title was found (list_windows shows them).")?;
    ask(&json!({"window": id, "do": if what == "activate" { "front" } else { what }}))?;
    Ok(json!({"window": title, "did": what}))
}

/// The screens, as the desktop has them now.
pub fn screens() -> Result<Value, String> {
    let v = ask(&json!({"watch": true}))?;
    Ok(json!({"found": true, "screens": v["screens"], "note": "To change a screen open Settings, Display (open_app)."}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn answers(with: &'static str) -> UnixStream {
        let p = std::env::temp_dir().join(format!("hh-desk-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_file(&p);
        let l = UnixListener::bind(&p).unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut line = String::new();
            BufReader::new(s.try_clone().unwrap()).read_line(&mut line).unwrap();
            assert!(serde_json::from_str::<Value>(&line).is_ok());
            s.write_all(with.as_bytes()).unwrap();
        });
        UnixStream::connect(&p).unwrap()
    }

    #[test]
    fn the_desktops_no_is_told_in_its_own_words() {
        let t = Duration::from_secs(5);
        assert_eq!(say_to(answers("{\"is\":\"no\",\"error\":\"The person paused this.\"}\n"), &json!({"keys": "Enter"}), t).unwrap_err(), "The person paused this.");
        assert_eq!(say_to(answers("{\"is\":\"done\",\"typed\":3}\n"), &json!({"type": "abc"}), t).unwrap()["typed"], 3);
        assert!(say_to(answers("nonsense\n"), &json!({}), t).is_err());
    }

    #[test]
    fn only_the_desktops_own_sockets_are_looked_at() {
        let d = std::env::temp_dir().join(format!("hh-desks-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["brackhorn-wayland-1.settings", "brackhorn-wayland-1", "wayland-1", "other.settings"] {
            std::fs::write(d.join(n), "").unwrap();
        }
        assert_eq!(sockets(&d), [d.join("brackhorn-wayland-1.settings")]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
