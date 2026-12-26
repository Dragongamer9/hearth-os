//! hearth-server-apps: Settings › Home server › Server apps and Phone notifications (docs/SERVER-APPS.md). In Rust: what the
//! pages and the dashboard show, and the switches, options and passwords. Decided from the command alone, still the Python
//! one's: everything that runs, stops, downloads, removes or restores a container or its data (run, stop, install, update,
//! job, remove, world-backup, world-restore, worlds-run), the https address itself, and sending to ntfy.
//!
//! The catalog and the service files' texts are the Python one's, copied as JSON; a test says when they differ.

use crate::common::json::dumps_indent;
use crate::common::{net, settings as sf};
use crate::common::py::*;
use crate::home_server::{digits, on_off, peek, state_home};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::LazyLock;

static CATALOG: LazyLock<Obj> = LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).expect("the catalog built in"));
static UNITS: LazyLock<Obj> = LazyLock::new(|| serde_json::from_str(include_str!("units.json")).expect("the services built in"));
/// The game servers with a world to keep.
const WORLDS: [&str; 5] = ["minecraft", "horizon", "valheim", "terraria", "palworld"];

pub fn run(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match answer(&a) {
        None => crate::switch::python_has_it("hearth-server-apps"),
        Some(Ok(v)) => { crate::out!("{}", dumps(&v)); 0 }
        Some(Err(e)) => { crate::out!("error: {}", e.0); 1 }
    }
}
fn answer(a: &[&str]) -> Option<Res<Value>> {
    Some(match a {
        ["list", ..] => Ok(list_apps()),
        ["quick", ..] => Ok(quick()),
        ["logs", id] => app(id).map(|_| logs(id)),
        ["set", id, k, v] => app(id).and_then(|a| set(id, a, k, v)),
        ["opt", id, k, v] => app(id).and_then(|a| set_opt(id, a, k, v)),
        ["password", id] => app(id).and_then(|a| set_password(id, a, &std::env::var("HEARTH_INPUT").unwrap_or_default())),
        ["https-renew", id] => app(id).and_then(|a| https_renew(id, a)),
        ["worlds", ..] => Ok(worlds_view()),
        ["worlds-set", k, v] => worlds_set(k, v),
        ["ntfy", ..] => Ok(ntfy_view()),
        ["ntfy-set", k, v] => ntfy_set(k, v),
        _ => return None,
    })
}
fn app(id: &str) -> Res<&'static Value> { CATALOG.get(id).ok_or_else(|| Fail(format!("Not in the catalog: {}", cut(id, 40)))) }
fn opts(a: &'static Value) -> impl Iterator<Item = (&'static String, &'static Value)> { a["opts"].as_object().into_iter().flatten() }
fn t(v: &Value) -> bool { truthy(Some(v)) }
fn s(v: &Value) -> &str { s_of(Some(v)) }

// ---- your choices, state, passwords

fn settings_path() -> PathBuf { crate::home_server::config_home().join("nimbus/server-apps.json") }
fn state_path() -> PathBuf { state_home().join("nimbus/server-apps.json") }
fn secrets_path() -> PathBuf { state_home().join("nimbus/server-apps-secrets.json") }
fn state() -> Value { peek(&state_path()).into() }
fn data_root() -> String { text(&env_or("HEARTH_SERVER_APPS_DATA", || format!("{}/Server apps", home()).into())) }
fn data_dir(id: &str) -> String { join(&data_root(), s(&CATALOG[id]["name"])) }

struct Settings { apps: Obj, ntfy: Value, worlds: Value }
fn over(v: Option<&Value>, d: Value) -> Obj { let mut m = obj_or_empty(v); sf::with_defaults(&mut m, &obj_or_empty(Some(&d))); m }
/// Your choices with the defaults filled in (never saved). A damaged file is put back from its .bak.
fn settings() -> Settings {
    let raw: Value = sf::read(&settings_path()).map().unwrap_or_default().into();
    let apps = CATALOG.iter().map(|(id, a)| {
        let mut m = over(raw["apps"].get(id), json!({"on": false, "reach": null, "eula": false, "opts": {}}));
        if !matches!(m.get("reach").and_then(Value::as_str), Some("home" | "tailscale")) { m.insert("reach".into(), a["reach"].clone()); }
        let had = obj_or_empty(m.get("opts"));
        let now: Obj = opts(a).map(|(k, o)| (k.clone(), had.get(k).filter(|v| opt_ok(o, v)).unwrap_or(&o["default"]).clone())).collect();
        m.insert("opts".into(), now.into());
        for k in ["on", "eula"] { let yes = m.get(k) == Some(&Value::Bool(true)); m.insert(k.into(), yes.into()); }
        (id.clone(), m.into())
    }).collect();
    let mut w = over(raw.get("worlds"), json!({"on": true, "at": "04:30", "keep": 7}));
    let on = w.get("on") != Some(&Value::Bool(false));
    w.insert("on".into(), on.into());
    if !w.get("at").and_then(Value::as_str).is_some_and(crate::home_server::clock) { w.insert("at".into(), "04:30".into()); }
    if !w.get("keep").and_then(Value::as_i64).is_some_and(|k| (1..=90).contains(&k)) { w.insert("keep".into(), 7.into()); }
    let n = over(raw.get("ntfy"), json!({"on": false, "server": "https://ntfy.sh", "topic": "", "alerts": true, "apps": true}));
    Settings { apps, ntfy: n.into(), worlds: w.into() }
}
/// Writes only this one choice: `path` from the top of the file.
fn save(path: &[&str], v: Value) -> Res<()> {
    fn put(d: &mut Obj, path: &[&str], v: Value) {
        if let [k, rest @ ..] = path {
            if rest.is_empty() { d.insert(k.to_string(), v); return; }
            let mut inner = obj_or_empty(d.get(*k));
            put(&mut inner, rest, v);
            d.insert(k.to_string(), inner.into());
        }
    }
    sf::update_json(&settings_path(), |d| put(d, path, v))?;
    Ok(())
}
fn opt_ok(o: &Value, v: &Value) -> bool {
    let Some(v) = v.as_str() else { return false };
    if let Some(c) = o["choices"].as_array() { return c.iter().any(|x| x == v); }
    if t(&o["text"]) { return (1..=40).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b" _.'-".contains(&b)); }
    let full = if let Some(r) = v.strip_prefix("~/") { join(&home(), r) } else { v.to_string() };
    t(&o["folder"]) && full.starts_with('/') && !v.split('/').any(|p| p == "..") && v.chars().count() < 300 && !["/proc", "/sys", "/dev", "/etc", "/boot"].iter().any(|p| full.starts_with(p))
}
/// Your server apps' passwords, for looking (what can't be read counts as none).
fn passwords() -> Value { peek(&secrets_path()).into() }
fn password_length(id: &str) -> usize { s(&passwords()[id]["password"]).chars().count() }
/// One password changed; the others stay. A file that can't be read is never started over: it also has the key to
/// Immich's database.
fn password_save(id: &str, pw: &str) -> Res<()> {
    let p = secrets_path();
    let _l = sf::lock(&p)?;
    let mut d = match std::fs::read(&p) {
        Ok(b) => match serde_json::from_slice::<Value>(&b) {
            Ok(Value::Object(m)) => m,
            _ if b.iter().all(u8::is_ascii_whitespace) && !sf::bak_path(&p).exists() => Obj::new(),
            _ => return fail("Your server apps' passwords are damaged on this PC, so nothing was changed (the last good copy is server-apps-secrets.json.bak)"),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&p)?;     // private from its first byte
            Obj::new()
        }
        Err(_) => return fail("Your server apps' passwords can't be read right now, so nothing was changed"),
    };
    let mut m = obj_or_empty(d.get(id));
    if pw.is_empty() { m.shift_remove("password"); } else { m.insert("password".into(), pw.into()); }
    d.insert(id.into(), m.into());
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600))?;
    sf::write_text(&p, &(dumps_indent(&d.into(), 2, true) + "\n"))?;
    Ok(())
}

// ---- its services (yours, in ~/.config/systemd/user)

fn unit(id: &str) -> String { format!("hearth-app@{id}.service") }
fn https_unit(id: &str) -> String { format!("hearth-app-https@{id}.service") }
fn ctl(what: &[&str], secs: f64) { let mut c = vec!["systemctl", "--user"]; c.extend(what); cmd(&c, secs); }
/// The services' files, written only when missing or different, then systemd reads them again.
fn ensure_units() -> Res<()> {
    let script = text(&crate::common::files::shell_dir().join("hearth-server-apps"));
    let at = settings().worlds["at"].clone();
    let dir = crate::home_server::config_home().join("systemd/user");
    std::fs::create_dir_all(&dir)?;
    let mut changed = false;
    for (name, tx) in UNITS.iter() {
        let (p, tx) = (dir.join(name), s(tx).replace("@SCRIPT@", &script).replace("@AT@", s(&at)));
        if std::fs::read(&p).is_ok_and(|b| b == tx.as_bytes()) { continue; }
        sf::write_text(&p, &tx)?;
        changed = true;
    }
    if changed { ctl(&["daemon-reload"], 30.0); }
    Ok(())
}
fn unit_state(id: &str) -> &'static str {
    let (_, o) = cmd(&["systemctl", "--user", "is-active", &unit(id)], 10.0);
    let first = o.trim().lines().next().unwrap_or("").to_string();
    ["active", "activating", "failed", "deactivating"].into_iter().find(|x| *x == first).unwrap_or("inactive")
}
fn restart_if_on(id: &str) { if settings().apps[id]["on"] == true { ctl(&["restart", &unit(id)], 60.0); } }

// ---- is it installed?

fn image_there(r: &str) -> bool { cmd(&["podman", "image", "exists", r], 20.0).0 == 0 }
fn engine_ok(id: &str, a: &Value) -> bool {
    let cur = join(&data_dir(id), "engine/current");
    !t(&a["engine"]) || ["horizon-server", "horizon-engine"].iter().all(|b| std::path::Path::new(&join(&cur, b)).is_file())
}
fn installed(id: &str, a: &Value) -> bool { which("podman").is_some() && list(a.get("images")).iter().all(|r| image_there(s(r))) && engine_ok(id, a) }
/// The game files Horizon's launcher made from your own Minecraft are there.
fn horizon_files() -> bool {
    let root = format!("{}/.local/share/horizon-launcher/versions", home());
    names(&root).unwrap_or_default().iter().any(|v| { let b = format!("{root}/{v}/.local/horizon-client"); names(&b).unwrap_or_default().iter().any(|g| std::path::Path::new(&format!("{b}/{g}/horizon-resources.json")).is_file()) })
}

// ---- the switches

fn ports_of(a: &Value) -> Vec<i64> { list(a.get("ports")).iter().map(|p| &p[0]).chain(a.get("https")).filter_map(Value::as_i64).collect() }
fn switch(id: &str, a: &Value, on: bool) -> Res<Value> {
    let st = settings();
    let cfg = &st.apps[id];
    if on {
        let name = s(&a["name"]);
        if !installed(id, a) { return fail(format!("Install {name} first")); }
        if t(&a["eula"]) && cfg["eula"] != true { return fail("Accept Minecraft's EULA first (it's Mojang's, linked on this page)"); }
        if t(&a["engine"]) && !horizon_files() { return fail("Open Horizon once from Hearth Games first: it prepares the game files from your own Minecraft, which this server uses"); }
        let min = a["password"]["min"].as_u64().unwrap_or(0);
        if t(&a["password"]["required"]) && (password_length(id) as u64) < min { return fail(format!("Set a password of at least {min} characters first")); }
        let mine = ports_of(a);
        if let Some((_, o)) = CATALOG.iter().find(|(o, x)| *o != id && st.apps[*o]["on"] == true && ports_of(x).iter().any(|p| mine.contains(p))) {
            return fail(format!("{} uses the same port: turn it off first", s(&o["name"])));
        }
    }
    if cfg["on"] != on { save(&["apps", id, "on"], on.into())?; }
    ensure_units()?;
    let (u, h, timer, web) = (unit(id), https_unit(id), format!("hearth-app@{id}.timer"), t(&a["https"]));
    ctl(&["reset-failed", &u], 10.0);
    if on {
        ctl(&["enable", &timer], 30.0);
        // Its https address starts and stops with it.
        if web { ctl(&["reset-failed", &h], 10.0); ctl(&["enable", &h], 30.0); }
        ctl(&["restart", &u], 60.0);
        if web { ctl(&["start", &h], 30.0); }
    } else {
        ctl(&["disable", &timer], 30.0);
        if web { ctl(&["disable", &h], 30.0); ctl(&["stop", &h], 30.0); }
        ctl(&["stop", &u], 90.0);
    }
    Ok(json!({"ok": true, "on": on}))
}
fn set(id: &str, a: &Value, key: &str, v: &str) -> Res<Value> {
    match key {
        "on" => return switch(id, a, on_off(v)?),
        "reach" => if ["home", "tailscale"].contains(&v) { save(&["apps", id, "reach"], v.into())? } else { return fail("home or tailscale") },
        "eula" => {
            if !t(&a["eula"]) || !["on", "off"].contains(&v) { return fail("Only Minecraft and Horizon have an EULA (on|off)"); }
            save(&["apps", id, "eula"], (v == "on").into())?;
            if v == "off" && settings().apps[id]["on"] == true { switch(id, a, false)?; }
        }
        _ => return fail("on, reach or eula"),
    }
    restart_if_on(id);
    Ok(json!({"ok": true, "name": a["name"]}))
}
fn set_opt(id: &str, a: &Value, key: &str, v: &str) -> Res<Value> {
    let Some(o) = a["opts"].get(key) else { return fail(format!("{} has no option {}", s(&a["name"]), cut(key, 30))) };
    if !opt_ok(o, &v.into()) { return fail(format!("Not a choice for {}", s(&o["label"]))); }
    save(&["apps", id, "opts", key], v.into())?;
    restart_if_on(id);
    Ok(json!({"ok": true}))
}
fn set_password(id: &str, a: &Value, typed: &str) -> Res<Value> {
    let (pw, name, v) = (&a["password"], s(&a["name"]), typed.trim());
    if pw.is_null() { return fail(format!("{name} has no password here (it has its own accounts)")); }
    let (min, n) = (pw["min"].as_u64().unwrap_or(0), v.chars().count() as u64);
    if n > 0 && (n < min || n > 64 || v.contains('\n')) { return fail(format!("At least {min} characters (64 at most)")); }
    if n == 0 && t(&pw["required"]) { return fail(format!("{name} needs a password")); }
    password_save(id, v)?;
    restart_if_on(id);
    Ok(json!({"ok": true, "set": n > 0}))
}

// ---- its https address on the Hearth network

/// Hearth Link's answer to one call, or what went wrong in words.
fn link_call(name: &str, secs: f64) -> Res<Value> {
    if which("hearth-link").is_none() { return fail("Hearth Link isn't on this PC (Hearth Store › Hearth Link)"); }
    let (code, o) = cmd(&["hearth-link", "call", name, "{}"], secs);
    let v = o.trim().lines().rev().find(|l| l.trim().starts_with('{')).and_then(|l| serde_json::from_str::<Value>(l).ok()).filter(Value::is_object);
    let Some(v) = v else { return fail("Hearth Link didn't answer") };
    if code != 0 || v.as_object().is_some_and(|m| m.len() == 1 && m.contains_key("error")) {
        return fail(if t(&v["error"]) { cut(&v["error"].as_str().map(String::from).unwrap_or_else(|| dumps(&v["error"])), 300) } else { "Hearth Link said no".into() });
    }
    Ok(v)
}
fn listening(ip: &str, port: u16) -> bool {
    ip.parse::<std::net::IpAddr>().is_ok_and(|ip| std::net::TcpStream::connect_timeout(&(ip, port).into(), std::time::Duration::from_millis(500)).is_ok())
}
/// The address as it is right now: its state, why it isn't ready in plain words, and what fixes it.
fn https_view(a: &Value, running: bool) -> Value {
    let Some(port) = a["https"].as_u64() else { return Value::Null };
    let (st, err) = match link_call("net.cert.status", 10.0) { Ok(v) => (v, None), Err(e) => (json!({}), Some(e.0)) };
    let (host, cert, ip) = (s(&st["host"]), &st["cert"], net::hearth_ip4());
    let (state, why, fix) = if let Some(e) = err { ("no-link", e + ". Its https address needs Hearth Link", "renew") }
        else if ip.is_empty() { ("no-network", "The Hearth network is off on this PC, so there's no secure address yet. Turn it on in Settings › Hearth network".into(), "network") }
        else if cert["valid"] != true {
            let w = s(&cert["why"]);
            ("no-cert", if ["", "none yet"].contains(&w) && !t(&cert["there"]) { "This PC has no certificate yet: it's made when this app starts".into() }
                else { format!("This PC's certificate needs making again ({w}). Select Try again") }, "renew")
        }
        else if !running { ("off", format!("Starts with {}", s(&a["name"])), "") }
        else if !listening(&ip, port as u16) { ("starting", "Starting… If it stays like this, Logs says why. Select Try again to start it again".into(), "renew") }
        else { ("ready", String::new(), "") };
    json!({"port": port, "url": if host.is_empty() { String::new() } else { format!("https://{host}:{port}") }, "state": state, "why": why, "fix": fix, "trusted": st["trusted"]})
}
/// Try again: this PC's certificate made or renewed now, then the address started again.
fn https_renew(id: &str, a: &Value) -> Res<Value> {
    if !t(&a["https"]) { return fail(format!("{} has no https address", s(&a["name"]))); }
    link_call("net.cert.issue", 90.0).map_err(|e| Fail(format!("This PC's certificate couldn't be made: {}", e.0)))?;
    let on = settings().apps[id]["on"] == true;
    if on {
        ensure_units()?;
        let h = https_unit(id);
        ctl(&["reset-failed", &h], 10.0);
        ctl(&["enable", &h], 30.0);
        ctl(&["restart", &h], 30.0);
    }
    Ok(json!({"ok": true, "note": "This PC's certificate is ready ✓", "https": https_view(a, on && unit_state(id) == "active")}))
}

// ---- what the pages show

fn logs(id: &str) -> Value {
    let (code, o) = cmd(&["podman", "logs", "--tail", "40", &format!("hearth-app-{id}")], 20.0);
    let l: Vec<&str> = if code == 0 { o.lines().collect() } else { vec![] };
    json!({"lines": l[l.len().saturating_sub(40)..], "error": if code == 0 { "" } else { "It isn't running" }})
}
fn ts_ip4() -> String {
    if which("tailscale").is_none() { return String::new(); }
    let (code, o) = cmd(&["tailscale", "ip", "-4"], 8.0);
    let ip = o.trim().lines().next().unwrap_or("").trim();
    if code == 0 && ip.starts_with("100.") && ip.split('.').count() == 4 && ip.split('.').all(|p| digits(p, 3).is_some()) { ip.into() } else { String::new() }
}
fn lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|u| { u.connect("192.0.2.1:9")?; u.local_addr() }).map(|a| a.ip().to_string()).unwrap_or_default()
}
fn list_apps() -> Value {
    let (st, was, sec, pod) = (settings(), state(), passwords(), which("podman").is_some());
    let (ts, lan, pc, ip) = (ts_ip4(), lan_ip(), hostname(), net::hearth_ip4());
    let mine = net::hearth_host();
    let apps: Vec<Value> = CATALOG.iter().map(|(id, a)| {
        let (cfg, ist, inst) = (&st.apps[id], &was[id], installed(id, a));
        let us = if cfg["on"] == true { unit_state(id) } else { "inactive" };
        let port = a["ports"][0][0].as_i64().unwrap_or(0);
        let at = |place: &str, h: &str| json!({"where": place, "url": if t(&a["web"]) { format!("{}://{h}:{port}", s(&a["web"])) } else { format!("{h}:{port}") }});
        let mut addrs = Vec::new();
        if inst {
            if cfg["reach"] == "home" && !lan.is_empty() && !list(a.get("private")).iter().any(|p| *p == port) { addrs.push(at("Home network", &lan)); }
            if !ip.is_empty() { addrs.push(at("Your devices", if mine.is_empty() { &ip } else { &mine })); }
            if !ts.is_empty() { addrs.push(at("Tailscale", if pc.is_empty() { &ts } else { &pc })); }
            addrs.push(at("This PC", "localhost"));
        }
        let or = |v: &Value, d: Value| if t(v) { v.clone() } else { d };
        let pw = &a["password"];
        json!({"id": id, "name": a["name"], "kind": a["kind"], "icon": a["icon"], "desc": a["desc"], "size": a["size"], "images": a["images"],
            "ports": list(a.get("ports")).iter().map(|p| format!("{}/{}", p[0], s(&p[1]))).collect::<Vec<_>>(), "installed": inst, "installing": ist["installing"] == true,
            "progress": or(&ist["progress"], 0.into()), "step": or(&ist["step"], "".into()), "error": or(&ist["error"], "".into()), "on": cfg["on"], "state": us, "running": us == "active",
            "failed": us == "failed", "reach": cfg["reach"], "defaultReach": a["reach"], "eula": if t(&a["eula"]) { cfg["eula"].clone() } else { Value::Null }, "eulaUrl": s(&a["eula"]),
            "opts": opts(a).map(|(k, o)| json!({"key": k, "label": o["label"], "value": cfg["opts"][k], "choices": or(&o["choices"], json!([])), "text": t(&o["text"]), "folder": t(&o["folder"])})).collect::<Vec<_>>(),
            "password": if pw.is_null() { Value::Null } else { json!({"set": t(&sec[id]["password"]), "min": pw["min"], "required": t(&pw["required"])}) },
            "data": data_dir(id), "addresses": addrs, "https": if inst { https_view(a, us == "active") } else { Value::Null }})
    }).collect();
    let on = apps.iter().filter(|x| x["on"] == true).count();
    json!({"podman": pod, "tailscale": !ts.is_empty(), "hearthNet": !ip.is_empty(), "apps": apps, "on": on})
}
/// The apps that are on, in short: Podman isn't asked (Server mode's dashboard wants this every few seconds).
pub fn quick() -> Value {
    let st = settings();
    let rows: Vec<Value> = CATALOG.iter().filter(|(id, _)| st.apps[*id]["on"] == true)
        .map(|(id, a)| json!({"id": id, "name": a["name"], "kind": a["kind"], "state": unit_state(id), "reach": st.apps[id]["reach"], "port": a["ports"][0][0]})).collect();
    let failed: Vec<&Value> = rows.iter().filter(|r| r["state"] == "failed").map(|r| &r["name"]).collect();
    json!({"apps": rows, "on": rows.len(), "running": rows.iter().filter(|r| r["state"] == "active").count(), "failed": failed})
}

// ---- world backups: the settings and the list (making and putting back is the Python one's)

/// "2026-12-26 0430.tar.gz", or with why it was made: "2026-12-26 0430 before update.tar.gz".
fn backup_why(name: &str) -> Option<&str> {
    let n = name.strip_suffix(".tar.gz")?;
    let shape = n.bytes().take(15).enumerate().all(|(i, b)| match i { 4 | 7 => b == b'-', 10 => b == b' ', _ => b.is_ascii_digit() });
    let why = n.get(15..).filter(|_| shape)?;
    if why.is_empty() { return Some("nightly"); }
    let w = why.strip_prefix(' ').filter(|w| (1..=40).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase() || b" -".contains(&b)))?.trim();
    Some(if w.is_empty() { "nightly" } else { w })
}
fn world_list(id: &str) -> Vec<Value> {
    use std::os::unix::fs::MetadataExt;
    let d = join(&join(&data_root(), "World backups"), s(&CATALOG[id]["name"]));
    let mut out: Vec<Value> = std::fs::read_dir(&d).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        let (why, m) = (backup_why(&n)?.to_string(), std::fs::metadata(e.path()).ok()?);
        Some(json!({"file": n, "at": m.mtime(), "why": why, "size": m.size()}))
    }).collect();
    out.sort_by_key(|b| std::cmp::Reverse(b["at"].as_i64()));
    out
}
fn worlds_view() -> Value {
    let was = state();
    let servers: Vec<Value> = WORLDS.iter().filter(|id| is_dir(&data_dir(id))).map(|id| {
        let mut b = world_list(id);
        b.truncate(30);
        json!({"id": id, "name": CATALOG[*id]["name"], "backups": b, "error": was[*id].get("worldError").cloned().unwrap_or("".into())})
    }).collect();
    json!({"settings": settings().worlds, "servers": servers})
}
fn worlds_set(key: &str, v: &str) -> Res<Value> {
    let new: Value = match key {
        "on" => on_off(v)?.into(),
        "at" => if crate::home_server::clock(v) { v.into() } else { return fail("a time like 04:30") },
        "keep" => digits(v, 9).filter(|n| (1..=90).contains(n)).ok_or(Fail("1 to 90 days".into()))?.into(),
        _ => return fail("on, at or keep"),
    };
    if settings().worlds[key] != new { save(&["worlds", key], new)?; }
    // The nightly timer is on only while backups are on and a game server is installed.
    let want = settings().worlds["on"] == true && WORLDS.iter().any(|id| is_dir(&data_dir(id)));
    ensure_units()?;
    ctl(&[if want { "enable" } else { "disable" }, "--now", "hearth-server-worlds.timer"], 30.0);
    Ok(worlds_view())
}

// ---- phone notifications: the settings (sending is the Python one's)

fn ntfy_view() -> Value {
    let (n, was) = (settings().ntfy, state());
    let url = if t(&n["topic"]) { format!("{}/{}", s(&n["server"]).trim_end_matches('/'), s(&n["topic"])) } else { String::new() };
    let last = if t(&was["ntfy"]["last"]) { was["ntfy"]["last"].clone() } else { Value::Null };
    json!({"settings": n, "url": url, "last": last, "timer": n["on"]})
}
fn ntfy_set(key: &str, v: &str) -> Res<Value> {
    let is = |rx: &str, v: &str| regex::Regex::new(rx).is_ok_and(|r| r.is_match(v));
    match key {
        "on" | "alerts" | "apps" => {
            let (n, on) = (settings().ntfy, on_off(v)?);
            if key == "on" && on && !t(&n["topic"]) { return fail("Make a topic first"); }
            if n[key] != on { save(&["ntfy", key], on.into())?; }
            if key == "on" {
                ensure_units()?;
                ctl(&[if on { "enable" } else { "disable" }, "hearth-server-ntfy.timer"], 30.0);
                ctl(&[if on { "start" } else { "stop" }, "hearth-server-ntfy.timer"], 30.0);
            }
        }
        "server" => {
            let v = v.trim().trim_end_matches('/');
            if !is(r"\Ahttps?://[A-Za-z0-9.-]+(:[0-9]{1,5})?(/[A-Za-z0-9._~/-]*)?\z", v) { return fail("An address like https://ntfy.sh or http://this-pc:2586"); }
            save(&["ntfy", "server"], v.into())?;
        }
        "topic" => {
            let v = if v == "new" { format!("hearth-{}", topic()?) } else { v.trim().to_string() };
            if !is(r"\A[A-Za-z0-9_-]{1,64}\z", &v) { return fail("Letters, numbers, - and _ only (64 at most)"); }
            save(&["ntfy", "topic"], v.into())?;
        }
        _ => return fail("on, alerts, apps, server or topic"),
    }
    Ok(ntfy_view())
}
/// 16 letters and digits nobody can guess: whoever knows a topic can read it.
fn topic() -> Res<String> {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789yx";
    Ok(random(16)?.iter().map(|b| A[(b & 63) as usize] as char).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_touches_a_container_or_its_data_stays_with_python() {
        for c in ["run minecraft", "stop minecraft", "install immich", "update immich", "job immich", "job immich update", "remove immich", "remove immich data sure really-sure", "world-backup minecraft",
                  "world-restore minecraft x", "worlds-run", "https vaultwarden", "ntfy-test", "ntfy-forward", "", "nope", "set minecraft on"] {
            assert!(answer(&c.split_whitespace().collect::<Vec<_>>()).is_none(), "{c}");
        }
    }
    #[test]
    fn options_take_only_their_own_values() {
        let o = |id: &str, k: &str, v: &str| opt_ok(&CATALOG[id]["opts"][k], &v.into());
        assert!(o("minecraft", "memory", "8G") && o("valheim", "serverName", "Sam's 2.0") && o("navidrome", "music", "~/Music") && o("urbackup", "store", "/mnt/big"));
        for (id, k, v) in [("minecraft", "memory", "9G"), ("valheim", "serverName", ""), ("valheim", "serverName", "a;b"), ("valheim", "serverName", "é"), ("navidrome", "music", "~/../x"), ("navidrome", "music", "Music"),
                           ("navidrome", "music", "/etc/ssh"), ("navidrome", "music", "~root/x"), ("minecraft", "nope", "x")] { assert!(!o(id, k, v), "{id} {k} {v}"); }
    }
    #[test]
    fn backup_names() {
        for (n, w) in [("2026-12-26 0430.tar.gz", Some("nightly")), ("2026-12-26 0430 before update.tar.gz", Some("before update")), ("2026-12-26 0430.tar.gz.part", None), ("../2026-12-26 0430.tar.gz", None),
                       ("2026-12-26 0430 A.tar.gz", None), ("2026-12-26 04.tar.gz", None), ("é026-12-26 0430.tar.gz", None)] { assert_eq!(backup_why(n), w, "{n}"); }
    }
}
