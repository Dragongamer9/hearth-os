//! What a home server still needs after a move from Hearth OS on Debian (moving.rs), done by this Hearth itself at its first starts: the programs that
//! come from the Hearth Store (Podman, restic...), and its switches made true once from the person's own settings, as Settings' "apply" does. The person
//! said yes to it with the move, so no password is asked again. What's left for a person is only said (`state`), each step as it really is.
//!
//! The move leaves a note (`NOTE`); without one this does nothing. Nothing of a person's settings is ever changed here.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use crate::install::{e2s, R};

pub const NOTE: &str = "/data/system/server-finish.json";
const HELPER: &str = "/usr/libexec/nimbus/hearth-home-server-helper";
/// Hearth's open-source servers, and the timer that's on when one is.
const OSS: [(&str, &str); 3] = [("vaultwarden", "hearth-vaultwarden.timer"), ("nextcloud", "hearth-nextcloud.timer"), ("homeassistant", "hearth-home-assistant.timer")];
const SETTINGS: &str = ".config/nimbus/home-server.json";
/// What didn't work (without internet, say) is tried again every minute, for this many; then every ten.
const MINUTES: u32 = 30;

fn read(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// The Store's programs that somebody's home server uses. `tailscale`: this PC has a place in a Tailscale network.
pub fn programs(home: &Path, tailscale: bool) -> Vec<&'static str> {
    let s = read(&home.join(SETTINGS)).unwrap_or_default();
    let some = |k: &str| s[k].as_array().is_some_and(|a| !a.is_empty());
    let on = |k: &str| s[k]["on"] == true;
    let kinds: Vec<&str> = s["backups"].as_array().into_iter().flatten().filter_map(|b| b["target"]["kind"].as_str()).collect();
    let apps = read(&home.join(".config/nimbus/server-apps.json")).is_some_and(|a| a["apps"].as_object().is_some_and(|m| m.values().any(|x| x["on"] == true)));
    let own = OSS.iter().any(|(n, _)| home.join(format!(".local/state/nimbus/oss-server/{n}.ready")).exists());
    let mut v = Vec::new();
    v.extend(tailscale.then_some("tailscale"));
    v.extend((apps || own || on("voices")).then_some("podman"));
    v.extend(some("syncs").then_some("syncthing"));
    v.extend((some("backups") || on("receive")).then_some("restic"));
    v.extend((kinds.iter().any(|k| *k != "drive") || on("receive")).then_some("rclone"));
    v
}

/// The servers in containers that somebody had: "oss:NAME" (Hearth's open-source servers; "oss-off:NAME" when it was there but switched off: it's
/// got again, and stays off) and "app:ID" (Settings' Server apps that are on). Their images
/// aren't brought along: this Hearth's Podman gets them again.
pub fn containers(home: &Path) -> Vec<String> {
    let units = home.join(".config/systemd/user");
    let on = |unit: &str| std::fs::read_dir(&units).into_iter().flatten().flatten().any(|d| d.file_name().to_string_lossy().ends_with(".wants") && d.path().join(unit).symlink_metadata().is_ok());
    let mut v: Vec<String> = OSS.iter().filter(|(n, _)| home.join(format!(".local/state/nimbus/oss-server/{n}.ready")).exists()).map(|(n, unit)| format!("{}:{n}", if on(unit) { "oss" } else { "oss-off" })).collect();
    let apps = read(&home.join(".config/nimbus/server-apps.json")).unwrap_or_default();
    let plain = |k: &str| !k.is_empty() && k.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    v.extend(apps["apps"].as_object().into_iter().flatten().filter(|(k, a)| a["on"] == true && plain(k)).map(|(k, _)| format!("app:{k}")));
    v
}

/// What the move writes down for it. `was`: what was open to the network on Debian (`open_on_debian`).
pub fn note(user: &str, programs: &[&str], containers: &[String], was: Value) -> Value {
    json!({"user": user, "programs": programs, "containers": containers, "got": [], "rules": false, "was": was, "failed": {}, "applied": false, "done": false})
}

/// What Debian's home server really let others at, from the files its helper made (not from the settings, which may say something that was
/// never made true there): `etc` is Debian's. Names only, no secrets.
pub fn open_on_debian(etc: &Path) -> R<Value> {
    let text = |f: &str| match std::fs::read_to_string(etc.join(f)) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{f} on Hearth OS on Debian can't be read ({e})")),
    };
    let mut shares = serde_json::Map::new();
    let mut at: Option<String> = None;
    for l in text("samba/hearth-home-server.conf")?.lines().map(str::trim) {
        if let Some(n) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            at = (n != "global").then(|| n.to_string());
            if let Some(n) = &at {
                shares.insert(n.clone(), json!({"write": false, "tailscale": false, "people": []}));
            }
        } else if let (Some(s), Some((k, v))) = (at.as_ref().and_then(|n| shares.get_mut(n)), l.split_once('=')) {
            match (k.trim(), v.trim()) {
                ("read only", v) => s["write"] = (v == "no").into(),
                ("hosts allow", _) => s["tailscale"] = true.into(),
                ("path", v) => s["path"] = v.into(),
                ("valid users", v) => s["people"] = v.split_whitespace().collect(),
                ("read list", v) => s["readers"] = v.split_whitespace().collect(),
                _ => {}
            }
        }
    }
    let plan: Value = serde_json::from_str(&text("hearth/home-server.json")?).unwrap_or_default();
    let firewall = text("ufw/ufw.conf")?.lines().any(|l| l.trim() == "ENABLED=yes") || etc.join("systemd/system/multi-user.target.wants/firewalld.service").symlink_metadata().is_ok();
    Ok(json!({"shares": shares, "media": plan["media"], "ai": plan["ai"], "receive": etc.join("hearth/backup-receiver").is_dir(), "timers": timers(etc),
        "aiRule": etc.join("hearth/ai-share.nft").exists() && !etc.join("hearth/ai-share.off").exists(), "firewall": firewall}))
}

/// Hearth's own timers that were switched on.
fn timers(etc: &Path) -> Vec<String> {
    let mut v = Vec::new();
    for d in std::fs::read_dir(etc.join("systemd/system")).into_iter().flatten().flatten().filter(|d| d.file_name().to_string_lossy().ends_with(".wants")) {
        v.extend(std::fs::read_dir(d.path()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("hearth-") && n.ends_with(".timer")));
    }
    v.sort();
    v.dedup();
    v
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// What's asked for, made no wider than it was on Debian: a folder that wasn't shared there isn't shared by this, one that could only be read or
/// only be reached through Tailscale stays so, and nobody gets in who didn't.
pub fn no_wider(mut ask: Value, was: &Value) -> Value {
    // (/var/home is /home here: the same folder)
    let same = |a: &Value, b: &Value| a.as_str().map(|p| p.trim_start_matches("/var")) == b.as_str().map(|p| p.trim_start_matches("/var")) && a.is_string();
    if let Some(l) = ask["shares"].as_array_mut() {
        l.retain(|s| s["name"].as_str().is_some_and(|n| same(&s["path"], &was["shares"][n]["path"])));
        for s in l {
            let old = &was["shares"][s["name"].as_str().unwrap_or_default()];
            if old["write"] != true {
                s["write"] = false.into();
            }
            if old["tailscale"] == true {
                s["reach"] = "tailscale".into();
            }
            if let Some(p) = s["people"].as_object_mut() {
                p.retain(|n, _| names(&old["people"]).contains(&n.as_str()));
                for (n, how) in p.iter_mut() {
                    if names(&old["readers"]).contains(&n.as_str()) && how == "write" {
                        *how = "read".into();
                    }
                }
            }
        }
    }
    if let Some(l) = ask["people"].as_array_mut() {
        l.retain(|p| p["folder"].as_str().is_none_or(str::is_empty) || p["name"].as_str().is_some_and(|n| same(&p["folder"], &was["shares"][n]["path"])));
    }
    for k in ["media", "ai"] {
        if was[k]["on"] != true && ask[k]["on"] == true {
            ask[k]["on"] = false.into();
        }
    }
    if ask["media"]["on"] == true && was["media"]["reach"] == "tailscale" {
        ask["media"]["reach"] = "tailscale".into();
    }
    if was["receive"] != true && ask["receive"]["on"] == true {
        ask["receive"]["on"] = false.into();
    }
    ask
}

fn there(id: &str) -> bool {
    Path::new("/data/system/extras").join(id).is_dir() || [format!("/usr/bin/{id}"), format!("/bin/{id}")].iter().any(|p| Path::new(p).exists())
}

fn is_there(note: &Value, there: impl Fn(&str) -> bool) -> (Vec<String>, Vec<String>) {
    note["programs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).partition(|p| there(p))
}

/// The steps, for a page: each with what it's doing now. "ready" | "getting" | "waits" (with why) | "you" (only a person can).
pub fn steps(note: &Value, have: impl Fn(&str) -> bool, sign_in: bool) -> Value {
    let podman = have("podman");
    let (ready, missing) = is_there(note, have);
    let mut v: Vec<Value> = ready.iter().map(|p| json!({"id": p, "state": "ready"})).collect();
    v.extend(missing.iter().map(|p| match note["failed"][p].as_str() {
        Some(why) => json!({"id": p, "state": "waits", "why": why}),
        None => json!({"id": p, "state": "getting"}),
    }));
    v.push(match (note["applied"] == true, note["failed"]["server"].as_str()) {
        (_, Some(why)) => json!({"id": "server", "state": "waits", "why": why}),
        (true, _) => json!({"id": "server", "state": "ready"}),
        _ => json!({"id": "server", "state": "getting"}),
    });
    v.extend(names(&note["containers"]).iter().map(|c| match note["failed"][c].as_str() {
        _ if names(&note["got"]).contains(c) => json!({"id": c, "state": "ready"}),
        Some(why) => json!({"id": c, "state": "waits", "why": why}),
        None if !podman => json!({"id": c, "state": "waits", "why": "it needs Podman, which isn't here yet"}),
        None => json!({"id": c, "state": "getting"}),
    }));
    if sign_in {
        v.push(json!({"id": "tailscale-sign-in", "state": "you"}));
    }
    for id in ["rules", "dns"] {
        v.extend(note["failed"][id].as_str().map(|why| json!({"id": id, "state": "waits", "why": why})));
    }
    let done = v.iter().all(|s| s["state"] == "ready");
    json!({"steps": v, "done": done})
}

pub fn state() -> Value {
    let Some(note) = read(Path::new(NOTE)) else { return json!({"steps": [], "lines": [], "done": true}) };
    // (Tailscale keeps this PC's name from Debian; only when its maker's server doesn't take it any more somebody has to sign in)
    let sign_in = Command::new("/run/hearth/extras/bin/tailscale").args(["status", "--json"]).stdin(Stdio::null()).output().ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).is_some_and(|j| j["BackendState"] == "NeedsLogin");
    let mut s = steps(&note, there, sign_in);
    s["lines"] = lines(&note, &s, &ThisPc::look());
    s
}

/// What's really going on in this PC right now, asked by `lines`.
pub trait Now {
    /// Does something in this PC answer there (a TCP port that's listened on)?
    fn listens(&self, port: u16) -> bool;
    /// Is a container of that name running?
    fn runs(&self, container: &str) -> bool;
    /// How much of a program is here by now, and how much it is in all. None: nobody can tell.
    fn size(&self, id: &str) -> Option<(u64, u64)>;
}

struct ThisPc {
    ports: Vec<u16>,
    containers: Vec<String>,
    sizes: Value,
}

impl ThisPc {
    fn look() -> ThisPc {
        let ports = ["/proc/net/tcp", "/proc/net/tcp6"].iter().filter_map(|f| std::fs::read_to_string(f).ok()).flat_map(|t| {
            t.lines().filter_map(|l| {
                let w: Vec<&str> = l.split_whitespace().collect();
                (w.get(3) == Some(&"0A")).then(|| u16::from_str_radix(w[1].rsplit(':').next()?, 16).ok()).flatten()
            }).collect::<Vec<_>>()
        }).collect();
        // (each running container has a conmon beside it, whose line says the container's name)
        let containers = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|d| {
            let c = std::fs::read(d.path().join("cmdline")).ok()?;
            let w: Vec<String> = c.split(|b| *b == 0).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
            if !w[0].ends_with("conmon") {
                return None;
            }
            w.iter().position(|a| a == "-n").and_then(|i| w.get(i + 1).cloned())
        }).collect();
        ThisPc { ports, containers, sizes: read(Path::new(crate::extras::LIST)).unwrap_or_default() }
    }
}

impl Now for ThisPc {
    fn listens(&self, port: u16) -> bool {
        self.ports.contains(&port)
    }
    fn runs(&self, container: &str) -> bool {
        self.containers.iter().any(|c| c == container)
    }
    fn size(&self, id: &str) -> Option<(u64, u64)> {
        let all = self.sizes["extras"].as_array()?.iter().find(|x| x["part"]["id"] == id)?["part"]["size"].as_u64()?;
        let here = std::fs::metadata(format!("/data/system/extras/.get-{id}")).map_or(0, |m| m.len());
        Some((here.min(all), all))
    }
}

fn program_name(id: &str) -> String {
    match id {
        "restic" | "rclone" => id.into(),
        _ => id[..1].to_uppercase() + &id[1..],
    }
}

/// "a, b and c"
fn and(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The container of a server: "oss:vaultwarden" is hearth-vaultwarden, "app:immich" hearth-app-immich (their helpers name them so).
fn container_name(c: &str) -> String {
    let (kind, id) = c.split_once(':').unwrap_or(("", c));
    match (kind, id) {
        ("app", _) => format!("hearth-app-{id}"),
        (_, "homeassistant") => "hearth-home-assistant".into(),
        _ => format!("hearth-{id}"),
    }
}

/// What the page shows, a line for each part of the home server: `state` "on" | "off" | "getting" | "waits" | "you", its name, a few words, and
/// what's at the end of the line. Nothing in it is remembered: on means it answers, or runs, now.
pub fn lines(note: &Value, steps: &Value, now: &impl Now) -> Value {
    let step = |id: &str| steps["steps"].as_array().into_iter().flatten().find(|s| s["id"] == id);
    let state = |id: &str| step(id).and_then(|s| s["state"].as_str()).unwrap_or_default();
    let why = |id: &str| step(id).and_then(|s| s["why"].as_str()).unwrap_or_default();
    // (said as it is for whoever reads it: what to do about it, not what a program printed)
    let plain = |w: &str| {
        if w.contains("check the internet connection") {
            "There's no internet right now. It goes on by itself once there is.".to_string()
        } else {
            // (a program's own words are for the log)
            let mut w = if w.starts_with("Unit ") || w.starts_with("Failed to ") || w.starts_with("Job for ") { "it couldn't be started".into() } else { w.trim_end_matches('.').to_string() };
            if let Some(c) = w.get(..1).map(str::to_uppercase) {
                w.replace_range(..1, &c);
            }
            w + "."
        }
    };
    let line = |id: &str, state: &str, title: &str, text: &str, value: &str| json!({"id": id, "state": state, "title": title, "text": text, "value": value});
    let mut v = Vec::new();
    let mut part = |id: &str, title: &str, text: &str, port: u16| {
        v.push(match state("server") {
            "waits" => line(id, "waits", title, &plain(why("server")), "Waiting"),
            "ready" if now.listens(port) => line(id, "on", title, text, "On"),
            "ready" => line(id, "off", title, "It's switched on, but it doesn't answer right now.", "Not answering"),
            _ => line(id, "getting", title, "It's being switched on.", "Starting"),
        });
    };
    if note["was"]["shares"].as_object().is_some_and(|s| !s.is_empty()) {
        part("shares", "Shared folders", "The same names, people and passwords as before", 445);
    }
    if note["was"]["media"]["on"] == true {
        part("media", "Jellyfin", "With its library", 8096);
    }
    if v.is_empty() {
        v.push(match state("server") {
            "waits" => line("server", "waits", "Your home server's switches", &plain(why("server")), "Waiting"),
            "ready" => line("server", "on", "Your home server's switches", "As they were", "Done"),
            _ => line("server", "getting", "Your home server's switches", "They're being set as they were.", "Starting"),
        });
    }

    let programs = names(&note["programs"]);
    let needs = |l: &[&str]| {
        let mut n: Vec<String> = Vec::new();
        for (what, ids) in [("server apps", &["podman"][..]), ("backups", &["restic", "rclone"]), ("folder sync", &["syncthing"]), ("way in from elsewhere", &["tailscale"])] {
            if l.iter().any(|p| ids.contains(p)) {
                n.push(what.into());
            }
        }
        let many = n.len() > 1 || n.first().is_some_and(|n| n.ends_with('s'));
        format!("Your {} {} {}", and(&n), if many { "need" } else { "needs" }, if l.len() > 1 { "them" } else { "it" })
    };
    let title = |l: &[&str]| and(&l.iter().map(|p| program_name(p)).collect::<Vec<_>>());
    let of = |s: &str| programs.iter().copied().filter(|p| state(p) == s).collect::<Vec<_>>();
    let (here, coming, stuck) = (of("ready"), of("getting"), of("waits"));
    if !coming.is_empty() {
        // One line, and one bar, for all that's got in one go: what of it is here already counts.
        let all: Vec<&str> = programs.iter().copied().filter(|p| !stuck.contains(p)).collect();
        let mut l = line("programs", "getting", &title(&all), &needs(&all), "Getting");
        let sizes: Vec<Option<(u64, u64)>> = all.iter().map(|p| now.size(p).map(|(h, a)| (if here.contains(p) { a } else { h }, a))).collect();
        if let Some(s) = sizes.into_iter().collect::<Option<Vec<_>>>() {
            l["here"] = s.iter().map(|x| x.0).sum::<u64>().into();
            l["all"] = s.iter().map(|x| x.1).sum::<u64>().into();
        }
        v.push(l);
    } else if !here.is_empty() {
        v.push(line("programs", "on", &title(&here), &needs(&here), "Here"));
    }
    for p in &stuck {
        v.push(line(p, "waits", &program_name(p), &plain(why(p)), "Waiting"));
    }

    // The servers in containers: those that wait for the same thing in one line, the others each in their own.
    let call = |c: &str| crate::moving::server_name(c);
    let containers = names(&note["containers"]);
    let mut together: Vec<(String, Vec<&str>)> = Vec::new();
    for c in &containers {
        match state(c) {
            "ready" if c.starts_with("oss-off:") => v.push(line(c, "on", &call(c), "It was switched off before, and still is. Its data is here.", "Off")),
            "ready" if now.runs(&container_name(c)) => v.push(line(c, "on", &call(c), "With its data", "On")),
            "ready" => v.push(line(c, "off", &call(c), "It doesn't run right now. Its data is here.", "Not running")),
            "getting" => v.push(line(c, "getting", &call(c), "It's being got again. Its data is here already.", "Getting")),
            _ => match together.iter_mut().find(|(w, _)| w == why(c)) {
                Some((_, l)) => l.push(c),
                None => together.push((why(c).to_string(), vec![c])),
            },
        }
    }
    for (w, l) in together {
        let one = l.len() == 1;
        let (start, their) = if one { ("Starts by itself", "Its") } else { ("Start by themselves", "Their") };
        let text = if w.contains("needs Podman") {
            format!("{start} once Podman is here. {their} data is.")
        } else if w.contains("signed in") {
            format!("{start} once {} has signed in. {their} data is here.", note["user"].as_str().unwrap_or("the one they belong to"))
        } else {
            plain(&w)
        };
        v.push(line(l[0], "waits", &l.iter().map(|c| call(c)).collect::<Vec<_>>().join(", "), &text, "Waiting"));
    }
    if state("tailscale-sign-in") == "you" {
        v.push(line("tailscale-sign-in", "you", "Tailscale", "It wants you to sign in once more on this PC", ""));
    }
    if state("rules") == "waits" {
        v.push(line("rules", "waits", "What your server may be asked from", &plain(why("rules")), "Waiting"));
    }
    if state("dns") == "waits" {
        v.push(line("dns", "waits", "The home's DNS", &plain(why("dns")), "Waiting"));
    }
    v.into()
}

fn last_line(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b).into_owned();
    t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it didn't say why").trim().trim_start_matches("error: ").chars().take(300).collect()
}

/// The home server's switches made true from the person's settings: read as the person, done by the helper that Settings asks too.
fn apply(user: &str, was: &Value) -> R<()> {
    if was["firewall"] == true {
        return Err("a firewall was added to Hearth OS on Debian, and its rules aren't here: turn the home server on in Settings when you've looked at what may be open".into());
    }
    let (uid, gid, home) = person(user)?;
    let home = home.as_str();
    // Never the defaults (everything off) in place of settings that can't be read.
    match std::fs::read(Path::new(home).join(SETTINGS)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("the home server's settings can't be read ({e})")),
        Ok(b) => serde_json::from_slice::<Value>(&b).map_err(|_| "the home server's settings can't be read")?,
    };
    let asked = Command::new("/usr/bin/python3").args(["/usr/share/nimbus/desktop/shell/hearth-home-server", "payload"]).uid(uid).gid(gid).env("HOME", home).env("USER", user).current_dir("/").stdin(Stdio::null()).output().map_err(e2s)?;
    if !asked.status.success() {
        return Err(last_line(&asked.stdout));
    }
    let ask = no_wider(serde_json::from_slice(&asked.stdout).map_err(|_| "what the settings ask for can't be read")?, was).to_string();
    let mut c = Command::new(HELPER).arg("apply").env("PKEXEC_UID", uid.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(e2s)?;
    std::io::Write::write_all(&mut c.stdin.take().ok_or("it takes nothing")?, ask.as_bytes()).map_err(e2s)?;
    let o = c.wait_with_output().map_err(e2s)?;
    let said: Value = String::from_utf8_lossy(&o.stdout).lines().rev().find_map(|l| serde_json::from_str(l).ok()).unwrap_or_default();
    if said["ok"] != true {
        return Err(said["error"].as_str().unwrap_or("it didn't say why").to_string());
    }
    left_out(&said)
}

/// The helper leaves out a shared folder that isn't there and turns the rest on: that isn't all of it yet.
fn left_out(said: &Value) -> R<()> {
    let v: Vec<String> = said["missing"].as_array().into_iter().flatten().map(|m| m.as_str().or(m["name"].as_str()).unwrap_or("one").to_string()).collect();
    if v.is_empty() { Ok(()) } else { Err(format!("not there now, maybe on a drive that isn't plugged in: {}", v.join(", "))) }
}

/// Waits a moment for the drives with a place of their own (hearth-drives kept opens them beside everything else).
fn drives() {
    let kept = crate::drives::kept(&std::fs::read_to_string("/etc/fstab").unwrap_or_default());
    for _ in 0..45 {
        let open = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        if kept.iter().all(|k| open.lines().any(|l| l.split(' ').nth(1).is_some_and(|m| m.replace("\\040", " ") == k.target))) {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn ran(c: &mut Command) -> R<()> {
    let o = c.stdin(Stdio::null()).output().map_err(e2s)?;
    if o.status.success() { Ok(()) } else { Err(last_line(if o.stdout.is_empty() { &o.stderr } else { &o.stdout })) }
}

/// First of all, before anybody signs in: the rule that keeps AI sharing to the person's own devices, and the server rules' timer. Both only where
/// they were on.
fn rules(was: &Value) -> R<()> {
    let on = |t: &str| names(&was["timers"]).contains(&t);
    if was["aiRule"] == true || on("hearth-ai-share-firewall.timer") {
        ran(Command::new("/usr/libexec/nimbus/hearth-ai-share-helper").arg("firewall-default"))?;
        ran(Command::new("/usr/bin/systemctl").args(["enable", "hearth-ai-share-firewall.timer"]))?;
    }
    if on("hearth-server-rules.timer") {
        ran(Command::new("/usr/bin/systemctl").args(["enable", "--now", "hearth-server-rules.timer"]))?;
    }
    Ok(())
}

/// The home's DNS and game cache, which runs Podman as root and gets its images itself.
fn dns() -> R<()> {
    ran(Command::new("/usr/libexec/nimbus/hearth-server-dns").arg("start"))?;
    ran(Command::new("/usr/bin/systemctl").args(["enable", "hearth-server-dns.timer"]))
}

/// One server in a container: its image again, and on. As the person, with what their session has.
fn container(user: &str, uid: u32, gid: u32, home: &str, what: &str) -> R<()> {
    let shell = "/usr/share/nimbus/desktop/shell";
    let run = |c: &mut Command| {
        ran(c.uid(uid).gid(gid).current_dir("/").env_clear().env("HOME", home).env("USER", user).env("LOGNAME", user).env("LANG", "C.UTF-8")
            .env("PATH", "/run/hearth/extras/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin").env("XDG_RUNTIME_DIR", format!("/run/user/{uid}")).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path=/run/user/{uid}/bus")))
    };
    let (kind, id) = what.split_once(':').ok_or("it isn't one of the servers")?;
    let python = |tool: &str, args: &[&str]| run(Command::new("/usr/bin/python3").arg(format!("{shell}/{tool}")).args(args));
    if kind == "oss-off" {
        python("hearth-oss-server", &["install", id])
    } else if kind == "oss" {
        python("hearth-oss-server", &["install", id])?;
        python("hearth-oss-server", &["on", id])
    } else if !containers(Path::new(home)).iter().any(|c| c == what) {
        // (switched off here since the move: it stays off)
        Ok(())
    } else {
        python("hearth-server-apps", &["job", id])?;
        // (as Settings turns it on: its service is written for where this Hearth keeps its programs. What Debian's Mantel wrote can lead to a copy of
        // it from the Hearth Store, which each system has of its own.)
        python("hearth-server-apps", &["set", id, "on", "on"])
    }
}

fn person(user: &str) -> R<(u32, u32, String)> {
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(e2s)?;
    let l: Vec<&str> = passwd.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|l| l.len() > 6 && l[0] == user).ok_or("there's no such person")?;
    Ok((l[2].parse().map_err(e2s)?, l[3].parse().map_err(e2s)?, l[5].to_string()))
}

/// The person's settings as they are now, to see whether they changed (a sum, not what's in them).
fn settings(user: &str) -> String {
    let b = person(user).ok().and_then(|p| std::fs::read(Path::new(&p.2).join(SETTINGS)).ok());
    b.map_or("none".into(), |b| format!("{:08x} {}", hearth_bootstate::crc32(&b), b.len()))
}

/// Goes on with it until all is done, however long that takes.
pub fn run() -> R<()> {
    let file = Path::new(NOTE);
    let Some(mut note) = read(file) else { return Ok(()) };
    if note["done"] == true {
        return Ok(());
    }
    let keep = |n: &Value| crate::etc::replace(file, &(n.to_string() + "\n"), 0o644).map_err(e2s);
    let user = note["user"].as_str().unwrap_or_default().to_string();
    // Each step is written down as soon as it's done: the page shows it, and a download may take long.
    let set = |n: &mut Value, id: &str, r: &R<()>| {
        let was = n["failed"][id].clone();
        match r {
            Ok(()) => {
                if let Some(f) = n["failed"].as_object_mut() {
                    f.remove(id);
                }
            }
            Err(e) => n["failed"][id] = e.as_str().into(),
        }
        if r.is_ok() || n["failed"][id] != was {
            println!("[hearth-move] the home server, {id}: {}", r.as_ref().err().map_or("done", String::as_str));
            return keep(n);
        }
        Ok(())
    };
    let mut minute = 0;
    loop {
        let mut waiting = false;
        if note["rules"] != true {
            let r = rules(&note["was"]);
            note["rules"] = r.is_ok().into();
            set(&mut note, "rules", &r)?;
        }
        // The switches first, with what's there: shared folders don't wait for a download.
        // (when the person changed them after a try, Settings made them true, and that's not to be narrowed again)
        let now = settings(&user);
        if note["applied"] != true && note["settings"].as_str().is_some_and(|s| s != now) {
            note["applied"] = true.into();
            set(&mut note, "server", &Ok(()))?;
        }
        if note["applied"] != true {
            drives();
            let r = apply(&user, &note["was"]);
            note["applied"] = r.is_ok().into();
            note["settings"] = now.into();
            set(&mut note, "server", &r)?;
        }
        let mut new = false;
        for p in is_there(&note, there).1 {
            let o = Command::new("/bin/hearth-extra").args(["install", &p]).stdin(Stdio::null()).output().map_err(e2s)?;
            let r = if o.status.success() && there(&p) { Ok(()) } else { Err(last_line(if o.stdout.is_empty() { &o.stderr } else { &o.stdout })) };
            new |= r.is_ok();
            set(&mut note, &p, &r)?;
        }
        // Again when a program came that some of them were for. Not when the person has changed the settings since: that made them true already, and
        // what they opened here themselves stays open.
        if new && note["applied"] == true && note["settings"] == settings(&user) {
            let r = apply(&user, &note["was"]);
            set(&mut note, "server", &r)?;
        }
        if names(&note["was"]["timers"]).contains(&"hearth-server-dns.timer") && note["dns"] != true && there("podman") {
            let r = dns();
            note["dns"] = r.is_ok().into();
            set(&mut note, "dns", &r)?;
        }
        let todo: Vec<String> = names(&note["containers"]).into_iter().filter(|c| !names(&note["got"]).contains(c)).map(str::to_string).collect();
        if !todo.is_empty() && there("podman") {
            let (uid, gid, home) = person(&user)?;
            waiting = !Path::new(&format!("/run/user/{uid}/bus")).exists();
            for c in todo {
                let r = if waiting { Err("it starts once you've signed in".into()) } else { container(&user, uid, gid, &home, &c) };
                if r.is_ok() {
                    note["got"].as_array_mut().ok_or("the note is damaged")?.push(c.as_str().into());
                }
                set(&mut note, &c, &r)?;
            }
        }
        note["done"] = steps(&note, there, false)["done"].clone();
        if note["done"] == true {
            keep(&note)?;
        }
        // (a minute at which nobody had signed in yet isn't one of the tries)
        minute += u32::from(!waiting);
        if note["done"] == true {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(match () {
            _ if waiting => 10,
            _ if minute > MINUTES => 600,
            _ => 60,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_programs_somebody_used_are_got() {
        let d = std::env::temp_dir().join(format!("hearth-finish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(".config/nimbus")).unwrap();
        assert!(programs(&d, false).is_empty());
        let set = |v: Value| std::fs::write(d.join(SETTINGS), v.to_string()).unwrap();
        set(json!({"shares": [{"id": "a"}], "syncs": [], "backups": [{"target": {"kind": "drive"}}]}));
        assert_eq!(programs(&d, true), ["tailscale", "restic"]);
        set(json!({"syncs": [{"id": "x"}], "backups": [{"target": {"kind": "cloud"}}], "voices": {"on": true}}));
        assert_eq!(programs(&d, false), ["podman", "syncthing", "restic", "rclone"]);
        set(json!({}));
        std::fs::write(d.join(".config/nimbus/server-apps.json"), r#"{"apps": {"immich": {"on": false}}}"#).unwrap();
        assert!(programs(&d, false).is_empty());
        std::fs::write(d.join(".config/nimbus/server-apps.json"), r#"{"apps": {"immich": {"on": true}}}"#).unwrap();
        assert_eq!(programs(&d, false), ["podman"]);
        std::fs::create_dir_all(d.join(".local/state/nimbus/oss-server")).unwrap();
        std::fs::write(d.join(".local/state/nimbus/oss-server/nextcloud.ready"), "").unwrap();
        assert_eq!(containers(&d), ["oss-off:nextcloud", "app:immich"]);
        std::fs::create_dir_all(d.join(".config/systemd/user/timers.target.wants")).unwrap();
        std::os::unix::fs::symlink("/usr/lib/systemd/user/hearth-nextcloud.timer", d.join(".config/systemd/user/timers.target.wants/hearth-nextcloud.timer")).unwrap();
        assert_eq!(containers(&d), ["oss:nextcloud", "app:immich"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn nothing_is_open_that_was_not_on_debian() {
        let d = std::env::temp_dir().join(format!("hearth-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("samba")).unwrap();
        std::fs::create_dir_all(d.join("hearth")).unwrap();
        std::fs::create_dir_all(d.join("ufw")).unwrap();
        std::fs::write(d.join("samba/hearth-home-server.conf"), "# x\n[global]\n  smb ports = 445\n[Films]\n   path = /var/home/sam/Films\n   valid users = sam tv\n   read only = yes\n[Work]\n   path = /var/mnt/Big/Work\n   valid users = sam ann bob\n   read list = bob\n   read only = no\n   hosts allow = 100.64.0.0/10\n").unwrap();
        std::fs::write(d.join("hearth/home-server.json"), r#"{"media": {"on": true, "reach": "tailscale"}, "ai": {"on": false}}"#).unwrap();
        let was = open_on_debian(&d).unwrap();
        assert_eq!((&was["firewall"], &was["receive"]), (&json!(false), &json!(false)));
        let ask = json!({"shares": [
            {"name": "Films", "path": "/home/sam/Films", "write": true, "reach": "home", "people": {"tv": "write", "new": "read"}},
            {"name": "Work", "path": "/var/mnt/Big/Work", "write": true, "reach": "home", "people": {"ann": "write", "bob": "write"}},
            {"name": "Secret", "path": "/home/sam/Secret", "write": false, "reach": "home"},
            {"name": "Films", "path": "/home/sam", "write": false, "reach": "home"}],
            "people": [{"name": "tv", "folder": "/home/sam/All"}, {"name": "ann", "folder": ""}],
            "media": {"on": true, "reach": "home"}, "ai": {"on": true}, "receive": {"on": true, "path": "/x"}, "keep": 1});
        let got = no_wider(ask, &was);
        assert_eq!(got["shares"], json!([
            {"name": "Films", "path": "/home/sam/Films", "write": false, "reach": "home", "people": {"tv": "write"}},
            {"name": "Work", "path": "/var/mnt/Big/Work", "write": true, "reach": "tailscale", "people": {"ann": "write", "bob": "read"}}]));
        assert_eq!(got["people"], json!([{"name": "ann", "folder": ""}]));
        assert_eq!((&got["media"]["reach"], &got["ai"]["on"], &got["receive"]["on"], &got["keep"]), (&json!("tailscale"), &json!(false), &json!(false), &json!(1)));
        // nothing was shared there: nothing is here
        assert_eq!(no_wider(json!({"shares": [{"name": "Films", "path": "/home/sam/Films"}]}), &json!({"shares": {}}))["shares"], json!([]));
        std::fs::create_dir_all(d.join("systemd/system/timers.target.wants")).unwrap();
        for t in ["hearth-server-dns.timer", "apt-daily.timer"] {
            std::os::unix::fs::symlink("/usr/lib/systemd/system/x", d.join("systemd/system/timers.target.wants").join(t)).unwrap();
        }
        assert_eq!(open_on_debian(&d).unwrap()["timers"], json!(["hearth-server-dns.timer"]));
        std::fs::write(d.join("ufw/ufw.conf"), "ENABLED=yes\n").unwrap();
        assert_eq!(open_on_debian(&d).unwrap()["firewall"], true);
        assert!(apply("sam", &open_on_debian(&d).unwrap()).unwrap_err().contains("firewall"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_folder_that_was_left_out_is_not_done() {
        assert!(left_out(&json!({"ok": true, "missing": []})).is_ok() && left_out(&json!({"ok": true})).is_ok());
        assert!(left_out(&json!({"ok": true, "missing": ["Big"]})).unwrap_err().contains("Big"));
        assert!(left_out(&json!({"ok": true, "missing": [{"name": "Films", "path": "/x"}]})).unwrap_err().contains("Films"));
    }

    struct Pretend(Vec<u16>, Vec<&'static str>, bool);
    impl Now for Pretend {
        fn listens(&self, p: u16) -> bool {
            self.0.contains(&p)
        }
        fn runs(&self, c: &str) -> bool {
            self.1.contains(&c)
        }
        fn size(&self, id: &str) -> Option<(u64, u64)> {
            self.2.then_some(if id == "podman" { (24, 37) } else { (0, 10) })
        }
    }

    #[test]
    fn the_page_says_what_really_runs() {
        let mut n = note("sam", &["podman", "restic"], &["oss:vaultwarden".into(), "app:immich".into(), "oss-off:nextcloud".into()], json!({"shares": {"Films": {}}, "media": {"on": true}}));
        n["applied"] = true.into();
        let of = |n: &Value, have: &[&str], you: bool, now: &Pretend| {
            let l = lines(n, &steps(n, |p| have.contains(&p), you), now);
            l.as_array().unwrap().iter().map(|l| (l["state"].as_str().unwrap().to_string(), l["title"].as_str().unwrap().to_string(), l["text"].as_str().unwrap().to_string(), l["value"].as_str().unwrap().to_string(), l["here"].as_u64(), l["all"].as_u64())).collect::<Vec<_>>()
        };
        // the approved picture (docs/mockups/move-from-debian/6-finish-home-server.png)
        let l = of(&n, &["restic"], true, &Pretend(vec![445, 8096], vec![], true));
        assert_eq!(l[0], ("on".into(), "Shared folders".into(), "The same names, people and passwords as before".into(), "On".into(), None, None));
        assert_eq!(l[1], ("on".into(), "Jellyfin".into(), "With its library".into(), "On".into(), None, None));
        assert_eq!(l[2], ("getting".into(), "Podman and restic".into(), "Your server apps and backups need them".into(), "Getting".into(), Some(34), Some(47)));
        assert_eq!(l[3], ("waits".into(), "Vaultwarden, Immich, Nextcloud".into(), "Start by themselves once Podman is here. Their data is.".into(), "Waiting".into(), None, None));
        assert_eq!((l[4].0.as_str(), l[4].1.as_str(), l[4].2.as_str(), l.len()), ("you", "Tailscale", "It wants you to sign in once more on this PC", 5));
        // no size known: no bar; nothing listens: not "On"
        let l = of(&n, &[], false, &Pretend(vec![], vec![], false));
        assert_eq!((l[0].0.as_str(), l[0].3.as_str(), l[2].4), ("off", "Not answering", None));
        // no internet
        n["failed"]["podman"] = "Podman couldn't be downloaded: check the internet connection and try again".into();
        let l = of(&n, &["restic"], false, &Pretend(vec![445], vec![], true));
        assert_eq!((l[2].1.as_str(), l[2].3.as_str()), ("restic", "Here"));
        assert_eq!((l[3].1.as_str(), l[3].2.as_str()), ("Podman", "There's no internet right now. It goes on by itself once there is."));
        // all of it there: one that stopped again isn't on
        n["failed"] = json!({});
        n["got"] = json!(["oss:vaultwarden", "app:immich", "oss-off:nextcloud"]);
        let l = of(&n, &["podman", "restic"], false, &Pretend(vec![445, 8096], vec!["hearth-vaultwarden"], true));
        assert_eq!(l[3..].iter().map(|l| (l.1.as_str(), l.3.as_str())).collect::<Vec<_>>(), [("Vaultwarden", "On"), ("Immich", "Not running"), ("Nextcloud", "Off")]);
        // the switches couldn't be set: why, on their own lines
        n["failed"]["server"] = "not there now, maybe on a drive that isn't plugged in: Films".into();
        n["applied"] = false.into();
        assert_eq!(of(&n, &["podman", "restic"], false, &Pretend(vec![445], vec![], true))[0].2, "Not there now, maybe on a drive that isn't plugged in: Films.");
    }

    #[test]
    fn a_step_is_only_ready_when_it_is() {
        let mut n = note("sam", &["podman", "restic"], &["oss:vaultwarden".to_string()], json!({}));
        n["got"] = json!(["oss:vaultwarden"]);
        assert_eq!(steps(&note("sam", &[], &["app:immich".into()], json!({})), |_| true, false)["steps"][1], json!({"id": "app:immich", "state": "getting"}));
        assert_eq!(steps(&note("sam", &[], &["app:immich".into()], json!({})), |_| false, false)["steps"][1]["state"], "waits");
        let s = steps(&n, |p| p == "restic", false);
        assert_eq!((s["steps"].as_array().unwrap().len(), &s["done"]), (4, &json!(false)));
        assert_eq!(s["steps"][0], json!({"id": "restic", "state": "ready"}));
        assert_eq!(s["steps"][1], json!({"id": "podman", "state": "getting"}));
        n["failed"]["podman"] = "no internet".into();
        n["applied"] = true.into();
        assert_eq!(steps(&n, |p| p == "restic", false)["steps"][1], json!({"id": "podman", "state": "waits", "why": "no internet"}));
        assert_eq!(steps(&n, |_| true, false)["done"], true);
        assert_eq!(steps(&n, |_| true, true)["done"], false);
    }
}
