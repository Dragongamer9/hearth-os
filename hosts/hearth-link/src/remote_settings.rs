//! Another PC's settings from this one (the owner, Dec 5, 2026: "i want to be able to change every one of my devices
//! settings from my anyone of my devices pc"; mockups docs/mockups/settings-other-pcs). The Settings app on this PC
//! is pointed at another of your PCs (its PC picker) and every program it runs to read or change a setting runs on that
//! PC instead, as you there, through Hearth Link (end to end encrypted, only with a device paired by its key).
//!
//! - **Your own devices** (Mine): let through while that PC's "Let my other PCs change this PC's settings" is on (on
//!   unless turned off; config.json remoteSettings).
//! - **A family member's PC you help on**: the person there says Allow first ("Chris wants to look at this PC's
//!   settings", for an hour), and again for each change ("Chris wants to change Colours on this PC": Allow,
//!   Not now, or Always allow Chris until they turn it off). Nothing is changed without that.
//! - **Friends** never can (family.rs refuses before anything runs).
//!
//! Every change made from another PC is written down here (remote-changes.json: when, from which PC, what), shown in
//! Settings › Your devices › Changes made from another PC; the Settings app's own change history and Undo are on the
//! PC that changed, as always (hearth_settings_io.py runs there).
//!
//! Between devices: settings.run {cmd, input, what, secs}. From the UI: settings.remote {peer, cmd, input, what, secs},
//! settings.changes.

use crate::node::Node;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// At most this much of what a program printed comes back (a settings page reads small things).
pub const MAX_OUT: usize = 4 * 1024 * 1024;
/// How long one program may run (an update check, a password change): at most ten minutes.
pub const MAX_SECS: u64 = 600;
/// A family member's "look at this PC's settings" lasts this long.
const LOOK_MS: u64 = 3600 * 1000;
/// How long the person there has to answer.
const ANSWER: Duration = Duration::from_secs(90);

/// A command that came over the network: a program and its words, nothing empty, no NUL, not too long.
pub fn check_cmd(cmd: &Value) -> Result<Vec<String>, String> {
    let a = cmd.as_array().ok_or("No program to run")?;
    if a.is_empty() || a.len() > 200 { return Err("No program to run".into()); }
    let mut out = Vec::with_capacity(a.len());
    let mut total = 0;
    for x in a {
        let s = x.as_str().ok_or("A program's words are text")?;
        if s.contains('\0') { return Err("A program's words can't hold a NUL".into()); }
        total += s.len();
        out.push(s.to_string());
    }
    if out[0].is_empty() || total > 256 * 1024 { return Err("That program's words are too long".into()); }
    Ok(out)
}

/// Words that only read: a helper's subcommand, or the program itself.
const READ_WORDS: &[&str] = &["status", "get", "list", "show", "info", "read", "current", "outputs", "input", "pointer", "keyboard",
    "keyboard-layouts", "shortcuts", "details", "devices", "search", "history", "state", "check", "lists", "files", "page", "pages"];
const READ_PROGS: &[&str] = &["cat", "kreadconfig6", "kreadconfig5", "ls", "stat", "test", "which", "id", "uname", "lsblk", "lspci", "lsusb",
    "wpctl", "pactl", "nmcli", "bluetoothctl", "tailscale", "hostnamectl", "localectl", "timedatectl", "busctl", "gdbus", "qdbus6", "upower"];

/// What a program changes, in words: the other PC's own words when it said, else its helper and subcommand ("hearth-vnc
/// set"); empty when it only reads. When unsure it counts as a change (a family member's PC then asks, which is safe).
pub fn what_of(cmd: &[String], said: &str) -> String {
    if !said.is_empty() { return said.to_string(); }
    let base = |w: &str| w.rsplit('/').next().unwrap_or(w).to_string();
    let mut words: Vec<&String> = cmd.iter().collect();
    // timeout N, pkexec, python3, env: look past them to the program
    loop {
        match words.first().map(|w| base(w)) {
            Some(ref b) if b == "timeout" => { words.remove(0); while words.first().map(|w| w.starts_with('-') || w.chars().all(|c| c.is_ascii_digit())).unwrap_or(false) { words.remove(0); } }
            Some(ref b) if b == "python3" || b == "env" || b == "nice" => { words.remove(0); while words.first().map(|w| w.starts_with('-')).unwrap_or(false) { words.remove(0); } }
            Some(ref b) if b == "pkexec" => return format!("change a system setting ({})", words.get(1).map(|w| base(w)).unwrap_or_default()),
            _ => break,
        }
    }
    let Some(prog) = words.first().map(|w| base(w)) else { return String::new() };
    let sub = words.get(1).map(|w| w.as_str()).unwrap_or("");
    if prog == "sh" || prog == "bash" {
        let script = words.get(2).map(|w| w.trim_start().to_string()).unwrap_or_default();
        let first = script.split_whitespace().next().unwrap_or("");
        let reads = ["grep", "cat", "ls", "test", "[", "command", "printf", "echo", "for", "awk", "sed", "head", "find", "stat"].contains(&first)
            && !script.contains('>') && !script.contains("rm ") && !script.contains("mv ") && !script.contains(" -i");
        return if reads { String::new() } else { "change a setting (a script)".into() };
    }
    if READ_PROGS.contains(&prog.as_str()) {
        // these change things only with their own verbs
        let changing = cmd.iter().any(|w| ["set", "set-default", "set-volume", "set-mute", "modify", "up", "down", "connect", "disconnect", "remove", "delete", "pair", "trust", "power", "set-hostname", "set-timezone", "set-locale", "set-x11-keymap", "set-ntp", "--set"].contains(&w.as_str()));
        return if changing { format!("change a setting ({prog} {sub})") } else { String::new() };
    }
    if READ_WORDS.contains(&sub) || sub.is_empty() { return String::new(); }
    format!("change a setting ({prog} {sub})").trim().to_string()
}

/// The other PC sends its home folder and Mantel's helpers folder as @HOME@ and @SHELL@: this PC's own here.
pub fn resolve(cmd: Vec<String>, home: &str, shell: &str) -> Vec<String> {
    cmd.into_iter().map(|w| w.replace("@SHELL@", shell).replace("@HOME@", home)).collect()
}

/// This PC's own copy of Mantel's helpers: the Hearth Store's copy when it's used, else the built-in folder.
pub fn shell_dir() -> String {
    const BUILTIN: &str = "/usr/share/nimbus/desktop/shell";
    if let Ok(d) = std::env::var("HEARTH_SHELL_DIR") { return d; }
    let part = "/usr/libexec/hearth/hearth-part";
    if Path::new(part).exists() {
        if let Ok(o) = Command::new("python3").args([part, "path", "mantel", BUILTIN]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !p.is_empty() && Path::new(&p).join("hearth_settings_io.py").exists() { return p; }
        }
    }
    BUILTIN.into()
}

/// The desktop's display for programs that draw or ask the screen (the service may have started before it).
fn display_env(c: &mut Command) {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() { return; }
    let rt = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if let Ok(rd) = std::fs::read_dir(&rt) {
        let mut socks: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("wayland-") && !n.ends_with(".lock")).collect();
        socks.sort();
        if let Some(s) = socks.first() { c.env("WAYLAND_DISPLAY", s); }
    }
}

/// Runs a program as this user with `input` on its stdin, for at most `secs`: (exit code, stdout, stderr).
pub fn run(cmd: &[String], input: &str, input_env: bool, secs: u64) -> (i32, String, String) {
    let mut c = Command::new(&cmd[0]);
    display_env(&mut c);
    c.args(&cmd[1..]).stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Some of the Settings app's helpers take a secret from HEARTH_INPUT instead of stdin (as it runs them here).
    if input_env && !input.is_empty() { c.env("HEARTH_INPUT", input); }
    let mut child = match c.spawn() { Ok(ch) => ch, Err(e) => return (-1, String::new(), format!("{}: {e}", cmd[0])) };
    if !input.is_empty() {
        if let Some(mut si) = child.stdin.take() { let _ = si.write_all(input.as_bytes()); }
    }
    let read = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(r) = r { let _ = r.take(MAX_OUT as u64).read_to_end(&mut b); }
        String::from_utf8_lossy(&b).to_string()
    });
    let so = read(child.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let se = read(child.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let t = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if t.elapsed() > Duration::from_secs(secs.clamp(1, MAX_SECS)) => {
                let _ = child.kill();
                let _ = child.wait();
                break -2;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break -1,
        }
    };
    let (out, mut err) = (so.join().unwrap_or_default(), se.join().unwrap_or_default());
    if code == -2 { err.push_str("\nIt took too long on that PC and was stopped"); }
    (code, out, err)
}

/// What the person at a family member's PC said: when they last let someone look, and who may always change.
#[derive(Default)]
struct Asked { look: std::collections::HashMap<String, u64>, always: std::collections::HashSet<String> }
fn asked() -> &'static Mutex<Asked> { static A: OnceLock<Mutex<Asked>> = OnceLock::new(); A.get_or_init(Default::default) }

/// The person at this PC answers a question (hearth-family-app's, or a notification with buttons): the button's key.
fn ask(title: &str, body: &str, buttons: &[(&str, &str)]) -> Option<String> {
    if let Ok(t) = std::env::var("HEARTH_SETTINGS_ASK") { return Some(t); }
    let ns = crate::moonlight::which("notify-send")?;
    let mut args: Vec<String> = vec!["--wait".into(), "-a".into(), "Hearth".into(), "-u".into(), "critical".into()];
    for (k, label) in buttons { args.push("-A".into()); args.push(format!("{k}={label}")); }
    args.push(title.into());
    args.push(body.into());
    let mut child = Command::new(ns).args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let t = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if t.elapsed() > ANSWER => { let _ = child.kill(); let _ = child.wait(); return None; }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    let mut s = String::new();
    child.stdout.take()?.read_to_string(&mut s).ok()?;
    Some(s.trim().to_string()).filter(|x| !x.is_empty())
}

/// May `who` (a family member's helper, by device id) do this on this PC? Looking needs one Allow an hour; a change
/// (`what` says which) needs its own Allow unless they're always allowed.
pub fn family_gate(peer: &str, who: &str, what: &str, now: u64) -> Result<(), String> {
    let looked = crate::lock(asked()).look.get(peer).map(|t| now.saturating_sub(*t) < LOOK_MS).unwrap_or(false);
    if !looked {
        let a = ask(&format!("{who} wants to look at this PC's settings"), &format!("{who} is helping you from their PC. Allow it for an hour?"), &[("allow", "Allow for an hour"), ("deny", "Not now")]);
        if a.as_deref() != Some("allow") { return Err(format!("The person at that PC didn't allow it{}", if a.is_none() { " (nobody answered)" } else { "" })); }
        crate::lock(asked()).look.insert(peer.to_string(), now);
    }
    if what.is_empty() || crate::lock(asked()).always.contains(peer) { return Ok(()); }
    let a = ask(&format!("{who} wants to {what} on this PC"), &format!("{who} is helping you from their PC."), &[("allow", "Allow"), ("deny", "Not now"), ("always", &format!("Always allow {who}"))]);
    match a.as_deref() {
        Some("allow") => Ok(()),
        Some("always") => { crate::lock(asked()).always.insert(peer.to_string()); Ok(()) }
        Some(_) => Err("The person at that PC said not now".into()),
        None => Err("Nobody answered on that PC".into()),
    }
}

pub fn changes_path(dir: &Path) -> PathBuf { dir.join("remote-changes.json") }

/// Writes down a change made from another PC (the newest 200).
pub fn note_change(dir: &Path, from: &str, what: &str, at: u64) {
    if what.is_empty() { return; }
    let p = changes_path(dir);
    let mut list: Vec<Value> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    list.push(json!({"at": at, "from": from, "what": what.chars().take(200).collect::<String>()}));
    let n = list.len();
    if n > 200 { list.drain(..n - 200); }
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_vec(&list).unwrap_or_default()).is_ok() { let _ = std::fs::rename(tmp, p); }
}

pub fn changes(dir: &Path) -> Value {
    let list: Vec<Value> = std::fs::read(changes_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    json!({"changes": list.into_iter().rev().collect::<Vec<_>>()})
}

impl Node {
    /// settings.run from another device: family.rs has already let only your own devices and family members' helpers
    /// through.
    pub(crate) async fn remote_settings_answer(self: Arc<Self>, peer: &str, req: &Value) -> Result<Value, String> {
        if !crate::lock(&self.cfg).remote_settings {
            return Err("That PC doesn't let your other PCs change its settings (Settings › Your devices on it)".into());
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let cmd = resolve(check_cmd(&req["cmd"])?, &home, &shell_dir());
        let input = req["input"].as_str().unwrap_or("").to_string();
        let said = req["what"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>();
        let what = what_of(&cmd, &said);
        let secs = req["secs"].as_u64().unwrap_or(120).clamp(1, MAX_SECS);
        let input_env = req["inputEnv"] == true;
        let (family, who) = {
            let ps = crate::lock(&self.peers);
            let p = ps.get(peer).ok_or("That device isn't paired")?;
            (p.family(), p.name.clone())
        };
        let (dir, peer2) = (self.dir.clone(), peer.to_string());
        tokio::task::spawn_blocking(move || {
            let now = crate::now_ms();
            if family { family_gate(&peer2, &who, &what, now)?; }
            let (code, out, err) = run(&cmd, &input, input_env, secs);
            if code == 0 { note_change(&dir, &who, &what, now); }
            Ok(json!({"code": code, "out": out, "err": err}))
        }).await.map_err(|e| e.to_string())?
    }

    /// settings.remote from this PC's Settings app: runs it on `peer`.
    pub(crate) async fn remote_settings_call(self: &Arc<Self>, a: &Value) -> Result<Value, String> {
        let peer = a["peer"].as_str().filter(|x| !x.is_empty()).ok_or("Missing 'peer'")?;
        check_cmd(&a["cmd"])?;
        let secs = a["secs"].as_u64().unwrap_or(120).clamp(1, MAX_SECS);
        let req = json!({"op": "settings.run", "cmd": a["cmd"], "input": a["input"], "inputEnv": a["inputEnv"], "what": a["what"], "secs": secs});
        // Room for the person at a family member's PC to answer too.
        match tokio::time::timeout(Duration::from_secs(secs + 200), self.request(peer, &req)).await {
            Ok(r) => r,
            Err(_) => Err("That PC didn't answer in time".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_from_the_network_are_checked() {
        assert_eq!(check_cmd(&json!(["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "status"])).unwrap().len(), 3);
        assert!(check_cmd(&json!([])).is_err());
        assert!(check_cmd(&json!("ls")).is_err());
        assert!(check_cmd(&json!(["", "x"])).is_err());
        assert!(check_cmd(&json!(["sh", "a\u{0}b"])).is_err());
        assert!(check_cmd(&json!(["sh", 5])).is_err());
    }

    #[test]
    fn reading_and_changing_are_told_apart() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(what_of(&v(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "status"]), ""), "");
        assert_eq!(what_of(&v(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "set", "on", "on"]), ""), "change a setting (hearth-vnc set)");
        assert_eq!(what_of(&v(&["python3", "/x/hearth_settings_io.py", "merge", "/h/desktop.json", "{}"]), "change Night light"), "change Night light");
        assert_eq!(what_of(&v(&["pkexec", "/usr/libexec/nimbus/hearth-admin", "hostname", "x"]), ""), "change a system setting (hearth-admin)");
        assert_eq!(what_of(&v(&["timeout", "-k", "5", "600", "pkexec", "/usr/libexec/nimbus/hearth-admin"]), ""), "change a system setting (hearth-admin)");
        assert_eq!(what_of(&v(&["cat", "/h/.config/nimbus/desktop.json"]), ""), "");
        assert_eq!(what_of(&v(&["sh", "-c", "grep -h x file | sed 1q"]), ""), "");
        assert_eq!(what_of(&v(&["sh", "-c", "echo 1 > /sys/x"]), ""), "change a setting (a script)");
        assert_eq!(what_of(&v(&["wpctl", "get-volume", "@DEFAULT_SINK@"]), ""), "");
        assert_eq!(what_of(&v(&["wpctl", "set-volume", "@DEFAULT_SINK@", "0.5"]), ""), "change a setting (wpctl set-volume)");
        assert_eq!(what_of(&v(&["kwriteconfig6", "--file", "x"]), ""), "change a setting (kwriteconfig6 --file)");
    }

    #[test]
    fn the_other_pcs_folders_become_this_ones() {
        let c = resolve(vec!["python3".into(), "@SHELL@/hearth_settings_io.py".into(), "merge".into(), "@HOME@/.config/nimbus/desktop.json".into()], "/home/dad", "/usr/share/nimbus/desktop/shell");
        assert_eq!(c[1], "/usr/share/nimbus/desktop/shell/hearth_settings_io.py");
        assert_eq!(c[3], "/home/dad/.config/nimbus/desktop.json");
    }

    #[test]
    fn a_program_runs_with_its_input_and_a_time_limit() {
        let (code, out, _) = run(&["sh".into(), "-c".into(), "cat; echo \" $HEARTH_INPUT\"".into()], "secret", true, 10);
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "secret secret");
        let (code, _, err) = run(&["sh".into(), "-c".into(), "sleep 5".into()], "", false, 1);
        assert_eq!(code, -2);
        assert!(err.contains("took too long"));
        let (code, _, err) = run(&["/no/such/program".into()], "", false, 5);
        assert_eq!(code, -1);
        assert!(err.contains("/no/such/program"));
    }

    #[test]
    fn changes_from_another_pc_are_written_down_newest_first() {
        let d = std::env::temp_dir().join(format!("hl-remote-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        note_change(&d, "chris-hearth", "Put it to sleep after: Never", 1);
        note_change(&d, "chris-hearth", "", 2);
        note_change(&d, "chris-laptop", "Colours: Light", 3);
        let c = changes(&d);
        assert_eq!(c["changes"].as_array().unwrap().len(), 2, "a read isn't a change");
        assert_eq!(c["changes"][0]["what"], "Colours: Light");
        assert_eq!(c["changes"][1]["from"], "chris-hearth");
        let _ = std::fs::remove_dir_all(&d);
    }
}
