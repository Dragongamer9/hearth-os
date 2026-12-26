//! hearth-ptt: push to talk. While it runs the microphone is muted; holding the key you picked unmutes it. On Firebox the
//! key is one of its own shortcuts, which signal this process (held: USR1, let go: USR2). KWin's way is retired and stays in
//! the Python one. When it stops, the microphone gets back the mute it had; when it crashes, the Python one reads that from
//! the same file.

use crate::common::{files, json::dumps, run, value::truthy};
use crate::{out, switch};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const USAGE: &str = include_str!("ptt.txt");
const KEYS: [(&str, &str); 7] = [("f13", "F13"), ("f14", "F14"), ("pause", "Pause"), ("scrolllock", "Scroll Lock"), ("ctrl-grave", "Ctrl+`"),
    ("meta-alt-space", "Super+Alt+Space"), ("ctrl-alt-t", "Ctrl+Alt+T")];

fn on_firebox() -> bool { std::env::var("FIREBOX_KEY_PAIRS").as_deref() == Ok("1") }
fn on_kwin() -> bool { std::env::var("HEARTH_WM").as_deref() == Ok("kwin") }
fn label(key: &str) -> Option<&'static str> { KEYS.iter().find(|k| k.0 == key).map(|k| k.1) }

pub fn stays(a: &[String]) -> bool { matches!(a, [r, k] if r == "run" && label(k).is_some()) && on_firebox() }

fn mute(on: bool) { let _ = run::run(&["pactl", "set-source-mute", "@DEFAULT_SOURCE@", if on { "1" } else { "0" }], 5.0); }
fn muted_now() -> bool { run::run(&["pactl", "get-source-mute", "@DEFAULT_SOURCE@"], 5.0).is_ok_and(|d| d.out.to_lowercase().contains("yes")) }
fn flag() -> PathBuf { files::runtime_dir().unwrap_or_else(|| "/tmp".into()).join("hearth-ptt.json") }

/// Firebox's shortcuts made again (hearth-system reads the flag) and read by Firebox.
fn reload_keys() -> Result<(), String> {
    let system = files::shell_dir().join("hearth-system");
    let r = run::run(&[Path::new("python3"), system.as_path(), Path::new("labwc-config")], 20.0).map_err(|e| format!("the shortcut couldn't be set ({e})"))?;
    if !r.ok() {
        let said = if r.out.is_empty() { &r.err } else { &r.out };
        return Err(format!("the shortcut couldn't be set ({})", said.trim().chars().take(160).collect::<String>()));
    }
    let pid: i32 = std::env::var("LABWC_PID").ok().and_then(|p| p.trim().parse().ok()).filter(|p| *p > 1).ok_or("Firebox didn't say which process it is")?;
    // SAFETY: only sends a signal (what `labwc --reconfigure` does).
    if unsafe { libc::kill(pid, libc::SIGHUP) } != 0 { return Err("Firebox isn't running".into()); }
    Ok(())
}

fn hold_and_talk(key: &str, label: &str) -> Result<(), String> {
    // One that ended without tidying up left the mute from before it.
    let left: Option<Value> = std::fs::read(flag()).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let before = left.as_ref().and_then(|v| v.get("before")).map(truthy).unwrap_or_else(muted_now);
    // SAFETY: plain signal sets; blocked before the shortcuts know this process, so none is missed.
    let told = unsafe {
        let mut s: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut s);
        for x in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM, libc::SIGINT] { libc::sigaddset(&mut s, x); }
        libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut());
        s
    };
    files::write_atomic(&flag(), dumps(&json!({"key": key, "pid": std::process::id(), "before": before})).as_bytes()).map_err(|e| format!("the shortcut couldn't be set ({e})"))?;
    let r = reload_keys();
    if r.is_ok() {
        mute(true);
        out!("log: push to talk on {label}");
        // One at a time: two pactl at once could finish the wrong way round on a quick tap and leave the microphone open.
        loop {
            let mut s = 0;
            // SAFETY: waits for one of the blocked signals.
            unsafe { libc::sigwait(&told, &mut s); }
            if s == libc::SIGTERM || s == libc::SIGINT { break; }
            mute(s == libc::SIGUSR2);
        }
    }
    let _ = std::fs::remove_file(flag());
    mute(before);
    let _ = reload_keys();
    out!("log: push to talk off");
    r
}

pub fn run(a: &[String]) -> i32 {
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["keys", ..] => { out!("{}", dumps(&json!({"keys": KEYS.iter().map(|k| json!({"id": k.0, "label": k.1})).collect::<Vec<_>>()}))); return 0; }
        ["run", k] => match label(k) {
            None => Err("not a push-to-talk key".to_string()),
            Some(l) if on_firebox() => hold_and_talk(k, l),
            Some(_) if on_kwin() => return switch::python_does_this(),
            Some(_) => Err("push to talk needs Firebox (Settings › Windows & desktops › Firebox)".to_string()),
        },
        _ => { out!("{USAGE}"); return 2; }
    };
    match r { Ok(()) => 0, Err(e) => { out!("error: {e}"); 1 } }
}
