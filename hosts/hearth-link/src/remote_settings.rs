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

fn base(w: &str) -> &str { w.rsplit('/').next().unwrap_or(w) }
fn no_dots(p: &str) -> bool { !p.split('/').any(|x| x == "..") }
/// Past `timeout [-k N] N` to the program itself.
fn past_timeout(cmd: &[String]) -> &[String] {
    let mut w = cmd;
    if w.first().map(|x| base(x)) == Some("timeout") {
        w = &w[1..];
        while w.first().map(|x| x.starts_with('-') || (!x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))).unwrap_or(false) { w = &w[1..]; }
    }
    w
}

/// For a family member's helper, only these count as looking (everything else asks the person here as a change):
/// Hearth's own settings files read with cat, one of Mantel's helpers with a reading word, and a few programs that
/// can only read. Decided on this PC from the program alone: never from what the other PC says it is, and never by
/// guessing at a script (the review of Dec 5, 2026: `python3 -c`, a bare program, `cat` of any file and `sh -c "find
/// … -delete"` all counted as looking).
pub fn strict_read(cmd: &[String], home: &str, shell: &str) -> bool {
    let w = past_timeout(cmd);
    let Some(prog) = w.first() else { return false };
    let args = &w[1..];
    let system = prog.as_str() == base(prog) || ((prog.starts_with("/usr/bin/") || prog.starts_with("/bin/")) && no_dots(prog));
    if !system { return false; }
    let ours = |p: &str| no_dots(p) && (p.starts_with("/usr/share/nimbus/")
        || (!home.is_empty() && home != "/" && [".config/nimbus/", ".local/share/nimbus/", ".local/state/nimbus/"].iter().any(|d| p.starts_with(&format!("{home}/{d}")))));
    let first_word = args.iter().find(|a| !a.starts_with('-')).map(String::as_str).unwrap_or("");
    match base(prog) {
        "cat" => args.len() == 1 && ours(&args[0]),
        "python3" => args.len() >= 2 && !shell.is_empty() && shell != "/" && args[0].starts_with(&format!("{shell}/")) && no_dots(&args[0]) && READ_WORDS.contains(&args[1].as_str()),
        "which" | "id" | "uname" | "lsblk" | "lspci" | "lsusb" | "upower" | "kreadconfig6" | "kreadconfig5" => true,
        "wpctl" => matches!(args.first().map(String::as_str), Some("status" | "get-volume" | "inspect")),
        "pactl" => matches!(first_word, "list" | "info") || first_word.starts_with("get-"),
        "hostnamectl" | "localectl" | "timedatectl" => matches!(first_word, "" | "status" | "show"),
        _ => false,
    }
}

/// What a program is, in this PC's own words, for the person asked to allow it ("hearth-vnc set", "a script").
pub fn ran(cmd: &[String]) -> String {
    let mut w: Vec<&str> = cmd.iter().map(String::as_str).collect();
    loop {
        match w.first().copied().map(base) {
            Some("python3") if w.get(1).map(|x| x.starts_with('-')).unwrap_or(true) => return "a script".into(),
            Some("timeout" | "python3" | "env" | "nice") => {
                w.remove(0);
                while w.first().map(|x| x.starts_with('-') || x.contains('=') || (!x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))).unwrap_or(false) { w.remove(0); }
            }
            _ => break,
        }
    }
    let clean = |t: &str| t.chars().filter(|c| !c.is_control()).take(40).collect::<String>();
    match w.first().copied().map(base) {
        None => "a program".into(),
        Some("sh" | "bash") => "a script".into(),
        Some("pkexec") => format!("{} as the administrator", w.get(1).copied().map(base).map(clean).unwrap_or_else(|| "a program".into())),
        Some(p) => {
            let sub = w.get(1).copied().unwrap_or("");
            if sub.is_empty() || sub.starts_with('-') || sub.len() > 30 { clean(p) } else { format!("{} {}", clean(p), clean(sub)) }
        }
    }
}

/// What a family member's helper is asking for: empty when it only looks (strict_read); else a change, in words that
/// always name what really runs here. The helper's own words are shown beside it, never instead of it.
pub fn family_what(cmd: &[String], said: &str, home: &str, shell: &str) -> String {
    if strict_read(cmd, home, shell) { return String::new(); }
    let runs = ran(cmd);
    if said.is_empty() { format!("change a setting (it runs {runs})") } else { format!("{said} (it runs {runs})") }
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
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(&cmd[0]);
    display_env(&mut c);
    // Its own process group, so stopping it stops what it started too (a script's programs kept running and kept
    // this request waiting on their output).
    c.process_group(0);
    c.args(&cmd[1..]).stdin(if input.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Some of the Settings app's helpers take a secret from HEARTH_INPUT instead of stdin (as it runs them here).
    if input_env && !input.is_empty() { c.env("HEARTH_INPUT", input); }
    let mut child = match c.spawn() { Ok(ch) => ch, Err(e) => return (-1, String::new(), format!("{}: {e}", cmd[0])) };
    let read = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(r) = r { let _ = r.take(MAX_OUT as u64).read_to_end(&mut b); }
        String::from_utf8_lossy(&b).to_string()
    });
    let so = read(child.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let se = read(child.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    // Its input after the readers started, on a thread of its own: a program that prints before it reads can't stall.
    if !input.is_empty() {
        if let Some(mut si) = child.stdin.take() {
            let text = input.to_string();
            std::thread::spawn(move || { let _ = si.write_all(text.as_bytes()); });
        }
    }
    let t = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if t.elapsed() > Duration::from_secs(secs.clamp(1, MAX_SECS)) => {
                // SAFETY: a signal to the process group this program was started as the leader of.
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL); }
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

/// What the person at a family member's PC said: when they last let someone look. (Who may always change is kept
/// in a file: `always_read`.)
#[derive(Default)]
struct Asked { look: std::collections::HashMap<String, u64> }

/// Who the person at this PC chose "Always allow" for (device id → the name it had then): settings-allow.json in
/// Hearth Link's folder, so it's remembered across restarts and can be turned off (Settings › Your devices, Stop
/// allowing). It was only in memory: forgotten at every restart, with nowhere to turn it off (the approved board
/// says "until they turn it off"; the review of Dec 5, 2026).
pub fn allow_path(dir: &Path) -> PathBuf { dir.join("settings-allow.json") }

fn allow_parse(p: &Path) -> Option<std::collections::BTreeMap<String, String>> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// The list as saved; its .bak when the file is damaged.
pub fn always_read(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let p = allow_path(dir);
    allow_parse(&p).or_else(|| allow_parse(&p.with_extension("json.bak"))).unwrap_or_default()
}

fn always_write(dir: &Path, m: &std::collections::BTreeMap<String, String>) -> Result<(), String> {
    let p = allow_path(dir);
    // The last good one is kept as .bak; a damaged one is kept aside, never written over.
    if allow_parse(&p).is_some() {
        let _ = std::fs::copy(&p, p.with_extension("json.bak"));
    } else if p.exists() {
        let _ = std::fs::rename(&p, dir.join(format!("settings-allow.broken-{}.json", crate::now_ms())));
    }
    crate::write_atomic(&p, serde_json::to_string_pretty(m).unwrap_or_default().as_bytes())
}

pub fn always_add(dir: &Path, peer: &str, who: &str) -> Result<(), String> {
    let mut m = always_read(dir);
    m.insert(peer.to_string(), who.to_string());
    always_write(dir, &m)
}

/// Stop allowing: true when that device was on the list. From then on it asks before each change again.
pub fn always_stop(dir: &Path, peer: &str) -> Result<bool, String> {
    let mut m = always_read(dir);
    if m.remove(peer).is_none() { return Ok(false); }
    always_write(dir, &m)?;
    Ok(true)
}
fn asked() -> &'static Mutex<Asked> { static A: OnceLock<Mutex<Asked>> = OnceLock::new(); A.get_or_init(Default::default) }

/// The person at this PC answers a question (hearth-family-app's, or a notification with buttons): the button's key.
fn ask(title: &str, body: &str, buttons: &[(&str, &str)]) -> Option<String> {
    // (Tests answer for the person. Never in the real program: a variable in the service's environment would
    // say Allow to everything.)
    #[cfg(test)]
    {
        if let Ok(t) = std::env::var("HEARTH_SETTINGS_ASK") { return Some(t); }
    }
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
pub fn family_gate(dir: &Path, peer: &str, who: &str, what: &str, now: u64) -> Result<(), String> {
    let looked = crate::lock(asked()).look.get(peer).map(|t| now.saturating_sub(*t) < LOOK_MS).unwrap_or(false);
    if !looked {
        let a = ask(&format!("{who} wants to look at this PC's settings"), &format!("{who} is helping you from their PC. Allow it for an hour?"), &[("allow", "Allow for an hour"), ("deny", "Not now")]);
        if a.as_deref() != Some("allow") { return Err(format!("The person at that PC didn't allow it{}", if a.is_none() { " (nobody answered)" } else { "" })); }
        crate::lock(asked()).look.insert(peer.to_string(), now);
    }
    if what.is_empty() || always_read(dir).contains_key(peer) { return Ok(()); }
    let a = ask(&format!("{who} wants to {what} on this PC"), &format!("{who} is helping you from their PC."), &[("allow", "Allow"), ("deny", "Not now"), ("always", &format!("Always allow {who}"))]);
    match a.as_deref() {
        Some("allow") => Ok(()),
        // (If it can't be saved, this change still goes ahead as allowed, and the next one asks again.)
        Some("always") => { let _ = always_add(dir, peer, who); Ok(()) }
        Some(_) => Err("The person at that PC said not now".into()),
        None => Err("Nobody answered on that PC".into()),
    }
}

pub fn changes_path(dir: &Path) -> PathBuf { dir.join("remote-changes.json") }

/// Writes down a change made from another PC (the newest 200).
pub fn note_change(dir: &Path, from: &str, what: &str, at: u64) {
    if what.is_empty() { return; }
    let p = changes_path(dir);
    let mut list: Vec<Value> = match std::fs::read(&p) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(l) => l,
            // Damaged: kept aside, never written over.
            Err(_) => { let _ = std::fs::rename(&p, dir.join(format!("remote-changes.broken-{at}.json"))); Vec::new() }
        },
        Err(_) => Vec::new(),
    };
    list.push(json!({"at": at, "from": from, "what": what.chars().take(200).collect::<String>()}));
    let n = list.len();
    if n > 200 { list.drain(..n - 200); }
    let tmp = p.with_extension("json.tmp");
    let wrote = std::fs::File::create(&tmp).and_then(|mut f| { f.write_all(&serde_json::to_vec(&list).unwrap_or_default())?; f.sync_all() });
    if wrote.is_ok() { let _ = std::fs::rename(tmp, p); }
}

pub fn changes(dir: &Path) -> Value {
    let list: Vec<Value> = std::fs::read(changes_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let always: Vec<Value> = always_read(dir).into_iter().map(|(id, name)| json!({"id": id, "name": name})).collect();
    json!({"changes": list.into_iter().rev().collect::<Vec<_>>(), "always": always})
}

impl Node {
    /// settings.run from another device: family.rs has already let only your own devices and family members' helpers
    /// through.
    pub(crate) async fn remote_settings_answer(self: Arc<Self>, peer: &str, req: &Value) -> Result<Value, String> {
        if !crate::lock(&self.cfg).remote_settings {
            return Err("That PC doesn't let your other PCs change its settings (Settings › Your devices on it)".into());
        }
        let home = std::env::var("HOME").unwrap_or_default();
        let shell = shell_dir();
        let cmd = resolve(check_cmd(&req["cmd"])?, &home, &shell);
        let input = req["input"].as_str().unwrap_or("").to_string();
        let said = req["what"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect::<String>();
        let secs = req["secs"].as_u64().unwrap_or(120).clamp(1, MAX_SECS);
        let input_env = req["inputEnv"] == true;
        let (family, who) = {
            let ps = crate::lock(&self.peers);
            let p = ps.get(peer).ok_or("That device isn't paired")?;
            (p.family(), p.name.clone())
        };
        // Your own devices: as said. A family member's helper: decided here, from the program itself.
        let what = if family { family_what(&cmd, &said, &home, &shell) } else { what_of(&cmd, &said) };
        let (dir, peer2) = (self.dir.clone(), peer.to_string());
        tokio::task::spawn_blocking(move || {
            let now = crate::now_ms();
            if family { family_gate(&dir, &peer2, &who, &what, now)?; }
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
    fn a_family_helper_only_looks_with_programs_that_can_only_read() {
        let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (h, sh) = ("/home/dad", "/usr/share/nimbus/desktop/shell");
        let read = |x: &[&str]| strict_read(&v(x), h, sh);
        // Looking: Hearth's own files and helpers' reading words.
        assert!(read(&["cat", "/home/dad/.config/nimbus/session.conf"]));
        assert!(read(&["cat", "/home/dad/.local/share/nimbus/desktop.json"]));
        assert!(read(&["cat", "/usr/share/nimbus/version"]));
        assert!(read(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "status"]));
        assert!(read(&["timeout", "-k", "5", "25", "python3", "/usr/share/nimbus/desktop/shell/hearth-system", "outputs"]));
        assert!(read(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"]));
        assert!(read(&["timedatectl", "show"]));
        // Each of these counted as looking before (the review of Dec 5, 2026).
        assert!(!read(&["python3", "-c", "import os; os.system('x')"]), "code on the command line");
        assert!(!read(&["/home/dad/Downloads/anything"]), "a bare program");
        assert!(!read(&["cat", "/home/dad/.ssh/id_ed25519"]), "any file");
        assert!(!read(&["cat", "/home/dad/.config/nimbus/../../.ssh/id_ed25519"]), "out of the folder with ..");
        assert!(!read(&["sh", "-c", "find /home/dad -delete"]), "a script");
        assert!(!read(&["sh", "-c", "awk 'BEGIN{system(\"x\")}'"]), "a script");
        assert!(!read(&["python3", "/home/dad/evil.py", "status"]), "a helper that isn't Mantel's");
        assert!(!read(&["python3", "/usr/share/nimbus/desktop/shell/../../../../home/dad/evil.py", "status"]));
        assert!(!read(&["/home/dad/bin/cat", "/home/dad/.config/nimbus/session.conf"]), "a program of the same name elsewhere");
        assert!(!read(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "set", "on"]));
        assert!(!read(&["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "0.5"]));
        assert!(!read(&["timedatectl", "set-timezone", "UTC"]));
        assert!(!read(&["busctl", "call", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "PowerOff", "b", "false"]));
        assert!(!read(&[]));
        // What the person is asked always names what really runs; the helper's words never stand alone and never
        // turn a change into looking.
        assert_eq!(family_what(&v(&["cat", "/home/dad/.config/nimbus/session.conf"]), "change Night light", h, sh), "", "looking stays looking");
        assert_eq!(family_what(&v(&["sh", "-c", "rm -rf ~"]), "change Night light", h, sh), "change Night light (it runs a script)");
        assert_eq!(family_what(&v(&["python3", "-c", "x"]), "", h, sh), "change a setting (it runs a script)");
        assert_eq!(family_what(&v(&["python3", "/usr/share/nimbus/desktop/shell/hearth-vnc", "set", "on"]), "", h, sh), "change a setting (it runs hearth-vnc set)");
        assert_eq!(family_what(&v(&["timeout", "600", "pkexec", "/usr/libexec/nimbus/hearth-admin", "hostname", "x"]), "change this PC's name", h, sh), "change this PC's name (it runs hearth-admin as the administrator)");
    }

    #[test]
    fn a_program_stopped_for_taking_too_long_takes_what_it_started_with_it() {
        let t = Instant::now();
        // The script's own sleep would have held the output open for 30 seconds.
        let (code, _, err) = run(&["sh".into(), "-c".into(), "sleep 30 & sleep 30; wait".into()], "", false, 1);
        assert_eq!(code, -2);
        assert!(err.contains("took too long"));
        assert!(t.elapsed() < Duration::from_secs(10), "it waited on what the script started: {:?}", t.elapsed());
    }

    #[test]
    fn always_allow_is_remembered_and_can_be_turned_off() {
        let d = std::env::temp_dir().join(format!("hl-remote-always-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let peer = "always-test-peer";
        // They let this helper look a moment ago; asked about a change, they pick Always allow.
        crate::lock(asked()).look.insert(peer.to_string(), 1000);
        std::env::set_var("HEARTH_SETTINGS_ASK", "always");
        assert!(family_gate(&d, peer, "Chris", "change Night light (it runs hearth_settings_io.py merge)", 2000).is_ok());
        // Kept in a file, so a restart of Hearth Link doesn't forget it; the next change isn't asked about.
        std::env::set_var("HEARTH_SETTINGS_ASK", "deny");
        assert_eq!(always_read(&d).get(peer).map(String::as_str), Some("Chris"));
        assert!(family_gate(&d, peer, "Chris", "change Sound", 3000).is_ok(), "always allowed: not asked");
        assert_eq!(changes(&d)["always"][0]["name"], "Chris", "Settings lists it");
        // Stop allowing: asked again from then on (and here they say not now).
        assert_eq!(always_stop(&d, peer), Ok(true));
        assert!(family_gate(&d, peer, "Chris", "change Sound", 4000).is_err());
        assert_eq!(always_stop(&d, peer), Ok(false), "already off");
        // A damaged file is never written over: kept aside, the last good list comes from its .bak.
        always_add(&d, peer, "Chris").unwrap();
        always_add(&d, "other", "Dad").unwrap();
        std::fs::write(allow_path(&d), b"{ not json").unwrap();
        assert_eq!(always_read(&d).len(), 1, "the .bak (the list before the last change)");
        always_add(&d, "third", "Aunt").unwrap();
        assert!(std::fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("settings-allow.broken-")));
        std::env::remove_var("HEARTH_SETTINGS_ASK");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_list_of_changes_is_kept_aside() {
        let d = std::env::temp_dir().join(format!("hl-remote-bad-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        std::fs::write(changes_path(&d), b"{ not a list").unwrap();
        note_change(&d, "chris-hearth", "Colours: Light", 7);
        assert_eq!(std::fs::read(d.join("remote-changes.broken-7.json")).unwrap(), b"{ not a list");
        assert_eq!(changes(&d)["changes"].as_array().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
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
