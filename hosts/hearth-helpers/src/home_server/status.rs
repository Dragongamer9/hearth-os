//! Home server in one answer (`status`, for Settings) and in short (`quick`, for Game Mode's Quick Access).

use super::settings::*;
use super::system::*;
use super::{backups, shares, web};
use crate::common::py::*;
use crate::common::settings as sf;
use serde_json::{json, Value};
use std::path::Path;

const SEEN_KINDS: [&str; 3] = ["commandCenter", "camera", "ups"];
const DAY_MS: f64 = 86_400_000.0;
const KOKORO: &str = "hearth-kokoro.service";

pub fn mark_seen(kind: &str, device: &str) -> Res<Value> {
    if !SEEN_KINDS.contains(&kind) { return fail("Unknown kind"); }
    let now = now_ms();
    sf::merge_json(&seen_path(), &one(kind, json!({"at": now, "device": cut(device, 80)})))?;
    Ok(one(kind, now).into())
}
fn one(k: &str, v: impl Into<Value>) -> Obj { [(k.to_string(), v.into())].into_iter().collect() }

/// For each kind: when it was last seen and whether its items show. Hiding never turns anything off.
fn seen_state(data: &Obj) -> Obj {
    let mut seen = sf::read(&seen_path()).map().unwrap_or_default();
    // The AI service noted the Command Center using it from one of your devices (root's own state).
    for (k, v) in peek(&seen_sys()) {
        if v.is_object() && !seen.get(&k).is_some_and(|s| s.is_object() && num(v.get("at")) <= num(s.get("at"))) { seen.insert(k, v); }
    }
    let now = now_ms() as f64;
    SEEN_KINDS.iter().map(|kind| {
        let v = seen.get(*kind);
        let last = match v { Some(Value::Object(o)) => get_or(o, "at", 0), Some(n) if n.is_i64() => n.clone(), _ => 0.into() };
        let t = num(Some(&last));
        let hidden = t == 0.0 || now - t > num(data.get("ccDays")) * DAY_MS;
        let device = v.and_then(|v| v.get("device")).cloned().unwrap_or_else(|| "".into());
        (kind.to_string(), json!({"lastSeen": last, "hidden": hidden, "shown": !hidden || truthy(data.get("showHidden")), "device": device}))
    }).collect()
}
/// The Command Center on this PC: its settings folder changed within your window (it saves as it's used).
fn command_center_seen(data: &Obj) -> Option<i64> {
    use std::os::unix::fs::MetadataExt;
    ["Hearth AI Command Center", "hearth-ai-command-center"].iter().filter_map(|n| std::fs::metadata(config_home().join(n)).ok())
        .map(|m| ((m.mtime() as f64 + m.mtime_nsec() as f64 * 1e-9) * 1000.0) as i64)
        .find(|t| (now_ms() - t) as f64 <= num(data.get("ccDays")) * DAY_MS)
}
fn paused(sv: &Obj, name: &str) -> bool { list(sv.get("paused")).iter().any(|p| p == name) }

/// AI voices: on, running, and (when it isn't) why.
fn voices_row(data: &Obj, sv: &Obj) -> Value {
    let on = g(data, "voices", "on").cloned().unwrap_or_default();
    let active = unit_active(KOKORO, true);
    let why = if truthy(Some(&on)) && !paused(sv, "kokoro") && !active { voices_why() } else { String::new() };
    json!({"on": on, "active": active, "failing": !why.is_empty(), "failReason": why})
}
fn voices_why() -> String {
    let k = obj_or_empty(peek(&home_ai_path()).get("kokoro"));
    if truthy(k.get("stopped")) && !s_of(k.get("stopReason")).is_empty() { return s_of(k.get("stopReason")).into(); }
    let p = unit_show(KOKORO, true);
    let get = |n: &str| p.get(n).map(String::as_str).unwrap_or("");
    if get("ExecMainStatus") == "127" && !matches!(get("ActiveState"), "active" | "reloading")
        && (matches!(get("Result"), "exit-code" | "start-limit-hit") || get("SubState") == "auto-restart" || get("ActiveState") == "failed") {
        return Some(s_of(k.get("lastReason"))).filter(|r| !r.is_empty()).unwrap_or("the voice program couldn't be started").into();
    }
    fail_reason(&p, false)
}

/// When a thing was last noted as seen here.
fn noted(kind: &str) -> f64 { num(peek(&seen_path()).get(kind).and_then(|v| v.get("at"))) }

pub fn status() -> Value {
    let data = load();
    let host = hostname();
    let helper = exists(&root_helper());
    let tss = ts_status().unwrap_or_else(|_| one("installed", false));
    let ts_name = if s_of(tss.get("state")) == "Running" { s_of(tss.get("dns")) } else { "" };
    let shown: Vec<Obj> = rows(&data, "shares").cloned().map(|mut s| {
        for (k, d) in [("on", json!(true)), ("reach", json!("home")), ("recycle", json!(true))] { s.entry(k).or_insert(d); }
        let path = s_of(s.get("path")).to_string();
        let there = is_dir(&path);
        s.insert("there".into(), there.into());
        let snap = if helper && there { snap_info(&path).map(|_| ()) } else { fail("The folder isn't there (is its drive plugged in?)") };
        s.insert("snapOk".into(), snap.is_ok().into());
        s.insert("snapWhy".into(), snap.err().map(|e| e.0).unwrap_or_default().into());
        let n = s_of(s.get("name"));
        let mut how = json!({"windows": format!("\\\\{host}\\{n}"), "mac": format!("smb://{host}/{n}"), "phone": format!("smb://{host}/{n}")});
        if !ts_name.is_empty() { how["away"] = format!("\\\\{ts_name}\\{n}").into(); }
        s.insert("how".into(), how);
        s
    }).collect();
    let tools: Obj = [("samba", "smbd", "/usr/sbin/smbd"), ("tailscale", "tailscale", "/usr/bin/tailscale"), ("smartctl", "smartctl", "/usr/sbin/smartctl"),
        ("btrfs", "btrfs", "/usr/bin/btrfs"), ("qrencode", "qrencode", "/usr/bin/qrencode"), ("nft", "nft", "/usr/sbin/nft"),
        ("restic", "restic", "/usr/bin/restic"), ("rclone", "rclone", "/usr/bin/rclone"), ("syncthing", "syncthing", "/usr/bin/syncthing"),
        ("hdparm", "hdparm", "/usr/sbin/hdparm"), ("nut", "upsmon", "/usr/sbin/upsmon")]
        .into_iter().map(|(k, b, p)| (k.to_string(), (which(b).is_some() || Path::new(p).exists()).into())).collect();
    // A UPS plugged in, or the Command Center used here: noted at most once an hour. State, never a setting.
    const HOUR: f64 = 3_600_000.0;
    let ups = ups_found();
    if !ups.is_empty() && now_ms() as f64 - noted("ups") > HOUR { let _ = mark_seen("ups", &ups); }
    if let Some(cc) = command_center_seen(&data).filter(|t| *t as f64 - noted("commandCenter") > HOUR) {
        let _ = sf::merge_json(&seen_path(), &one("commandCenter", json!({"at": cc, "device": host})));
    }
    let seen = seen_state(&data);
    let hidden = seen.values().filter(|v| truthy(v.get("hidden"))).count();
    let sv = peek(&services_state());
    let app = |group: &str, name: &str| {
        let mut a = obj_or_empty(Some(&json!({"on": g(&data, group, "on"), "installed": true, "paused": paused(&sv, name)})));
        app_health(&mut a, &format!("hearth-{name}"));
        a
    };
    let svc = json!({"media": app("media", "jellyfin"), "ai": app("ai", "ollama"),
        "web": {"on": web::needed(&data), "active": unit_active(web::UNIT, true)},
        "links": rows(&data, "links").count(), "guardTripped": get_or(&peek(&guard_state()), "tripped", 0),
        "pictures": {"on": g(&data, "pictures", "on"), "active": unit_active("hearth-comfyui.service", true)},
        "voices": voices_row(&data, &sv),
        "studio": {"on": g(&data, "studio", "on"), "active": unit_active("hearth-voice-studio.service", true)}});
    let usage = fs_usage(shown.iter().filter(|s| truthy(s.get("there")) && truthy(s.get("on"))).map(|s| s_of(s.get("path"))));
    let wired: Vec<Value> = wired_cards().into_iter().map(|(n, m)| json!({"iface": n, "mac": m})).collect();
    json!({"settings": data, "file": text(&settings_path()), "user": user(), "host": host, "shares": shown, "tools": tools, "usage": usage,
        "applied": peek(&applied_path()), "tailscale": tss, "seen": seen, "hiddenCount": hidden, "playing": helper && game_running(), "wired": wired,
        "helper": helper, "people": shares::accounts(&data), "backups": backups::state(&data), "alerts": peek(&alert_state()),
        "power": peek(Path::new("/run/hearth/home-server-power.json")), "ups": ups, "resumed": resumed(), "services": svc, "devices": my_devices()})
}

/// Quick: no root, no network.
pub fn quick() -> Value {
    let data = load();
    let on: Vec<&Obj> = rows(&data, "shares").filter(|s| is_on(s)).collect();
    let jobs = if truthy(data.get("backups")) { backups::state(&data) } else { vec![] };
    let of = |j: &Obj, k: &str| j.get("state").and_then(|s| s.get(k)).cloned().unwrap_or_default();
    let named = |f: &dyn Fn(&Obj) -> bool| jobs.iter().filter(|j| f(j)).map(|j| j.get("name").cloned().unwrap_or_default()).collect::<Vec<_>>();
    let last_ok = jobs.iter().map(|j| num(Some(&of(j, "lastOk")))).fold(0.0, f64::max);
    let playing = exists(&root_helper()) && game_running();
    let (light, resumed) = (truthy(data.get("lightMode")), resumed());
    let is = |a: &str, k: &str| truthy(g(&data, a, k));
    let yes_unless = |o: &Obj, k: &str| o.get(k).is_none_or(|v| truthy(Some(v)));
    let mut waits: Vec<&str> = Vec::new();
    if light && playing && !resumed {
        if truthy(data.get("snapshots")) || on.iter().any(|s| yes_unless(s, "recycle") && truthy(s.get("write"))) { waits.push("snapshots"); }
        if rows(&data, "backups").any(|j| yes_unless(j, "on")) { waits.push("backups"); }
        if is("ai", "on") && (is("ai", "unload") || is("ai", "pause")) { waits.push("AI models"); }
        for (k, n) in [("media", "media server"), ("pictures", "AI pictures"), ("voices", "AI voices"), ("studio", "Voice Studio"), ("colibri", "Colibri")] {
            if is(k, "on") && is(k, "pause") { waits.push(n); }
        }
    }
    let sv = peek(&services_state());
    let app = |key: &str, name: &str| -> Value {
        if !is(key, "on") { return json!({"on": false, "state": "off"}); }
        let stands_back = |k: &str| playing && light && is(key, k) && !resumed;
        let st = match key {
            _ if paused(&sv, name) => "paused",
            "ai" if stands_back("unload") => "unloaded",
            "ai" => "ready",
            _ if stands_back("pause") => "paused",
            _ => "ready",
        };
        json!({"on": true, "state": st})
    };
    let alerts: Vec<Value> = list(peek(&alert_state()).get("active")).iter().filter_map(Value::as_object).take(3).map(|a| get_or(a, "text", "")).collect();
    json!({"available": true, "host": hostname(), "lightMode": data.get("lightMode") != Some(&json!(false)), "playing": playing, "resumed": resumed,
        "paused": waits, "shares": on.len(), "people": list(data.get("people")).len(), "usage": fs_usage(on.iter().map(|s| s_of(s.get("path"))).filter(|p| is_dir(p))),
        "backups": {"count": jobs.len(), "lastOk": (last_ok * 1000.0) as i64, "waiting": named(&|j| truthy(Some(&of(j, "waiting")))),
            "failed": named(&|j| of(j, "last").get("ok") == Some(&json!(false))), "running": jobs.iter().any(|j| truthy(Some(&of(j, "running"))))},
        "alerts": alerts, "setupDone": truthy(data.get("setupDone")), "ai": app("ai", "ollama"), "pictures": app("pictures", "comfyui"),
        "voices": app("voices", "kokoro"), "studio": app("studio", "voicestudio"), "remote": remote()})
}

/// Use this PC from anywhere (hearth-remote-desktop quick): who's streaming now.
fn remote() -> Value {
    let cfg = sf::read_json(&config_home().join("nimbus/remote-desktop.json"));
    if !truthy(cfg.get("on")) { return json!({"on": false, "streaming": false}); }
    let (connected, since) = streaming();
    let sess = peek(&env_or("XDG_RUNTIME_DIR", || "/tmp".into()).join("hearth-remote-desktop/session.json"));
    json!({"on": true, "streaming": connected, "who": s_of(sess.get("who")), "since": since})
}
fn sunshine_unit() -> Option<String> {
    ["app-dev.lizardbyte.app.Sunshine.service", "sunshine.service"].iter().find_map(|u| {
        let (code, out) = cmd(&["systemctl", "--user", "show", "-p", "LoadState", "-p", "Id", "--value", u], 5.0);
        let l: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        (code == 0 && l.contains(&"loaded") && !l.contains(&"not-found")).then(|| l.iter().find(|x| x.ends_with(".service")).unwrap_or(u).to_string())
    })
}
fn streaming() -> (bool, i64) {
    if !sunshine_unit().is_some_and(|u| unit_active(&u, true)) { return (false, 0); }
    let dir = config_home().join("sunshine");
    let conf = tail(&dir.join("sunshine.conf"), 1 << 20);
    let path = conf.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == "log_path").last().map(|(_, v)| v.trim().to_string());
    log_state(&tail(&dir.join(path.filter(|p| !p.is_empty()).unwrap_or_else(|| "sunshine.log".into())), 2 << 20))
}
fn tail(p: &Path, limit: u64) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(p) else { return String::new() };
    let size = f.seek(SeekFrom::End(0)).unwrap_or(0);
    let mut b = Vec::new();
    if f.seek(SeekFrom::Start(size.saturating_sub(limit))).is_err() || f.read_to_end(&mut b).is_err() { return String::new(); }
    String::from_utf8_lossy(&b).into_owned()
}
/// From Sunshine's log (it starts a new one each time it starts): connected now, and since when.
fn log_state(text: &str) -> (bool, i64) {
    let (mut on, mut since) = (false, 0);
    let time = regex::Regex::new(r"^\[([0-9]{4})[-:]([0-9]{2})[-:]([0-9]{2})[ :T]([0-9]{2}):([0-9]{2}):([0-9]{2})").expect("a fixed pattern");
    for l in text.lines() {
        if l.contains("CLIENT CONNECTED") {
            on = true;
            since = time.captures(l).and_then(|c| local_time(&c[1], &c[2], &c[3], &c[4], &c[5], &c[6])).unwrap_or(0);
        } else if l.contains("CLIENT DISCONNECTED") { on = false; }
    }
    (on, since)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_streaming_comes_from_the_last_line_that_says_so() {
        let on = "[2026-11-05 09:00:02.000]: Info: CLIENT CONNECTED\n";
        let (c, since) = log_state(on);
        assert!(c && since > 1_760_000_000);
        assert!(!log_state(&format!("{on}[2026-11-05 10:00:00.000]: Info: CLIENT DISCONNECTED\n")).0);
        assert_eq!(log_state("nothing yet\n"), (false, 0));
    }
}
