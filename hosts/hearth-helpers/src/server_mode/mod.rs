//! hearth-server-mode: Server mode (docs/SERVER-MODE.md): its dashboard's data, its buttons and its helper that follows the
//! schedule. The same commands, JSON lines, files and exit codes as the Python one. Still the Python one's, decided from the
//! command alone: what the PC starts in (start-in, start-mode, session-check), the PIN, the web page itself (serve,
//! web-html), and starting, showing or putting Ithil to sleep.

mod acts;
mod dash;
mod ithil;

use crate::common::json::dumps_utf8;
use crate::common::py::*;
use crate::common::settings as sf;
use crate::home_server;
use acts::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const WEB_UNIT: &str = "hearth-server-mode-web.service";
const SERVICES: [&str; 8] = ["ai", "pictures", "voices", "media", "aishare", "remote", "team", "colibri"];
const ACTIONS: [&str; 3] = ["restart", "pause", "resume"];

pub fn stays(args: &[String]) -> bool { args == ["agent"] }
pub fn run(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match answer(&a) {
        None => crate::switch::python_has_it("hearth-server-mode"),
        Some(Ok(v)) => { crate::out!("{}", v); 0 }
        Some(Err(e)) => { crate::out!("error: {}", e.0); 1 }
    }
}
/// What to print, or None for a command that's still the Python one's.
fn answer(a: &[&str]) -> Option<Res<String>> {
    let say = |r: Res<Value>| r.map(|v| dumps_utf8(&v));
    Some(match a {
        ["status"] => say(Ok(status())),
        ["set", k, v] => say(set_key(k, v).map(|c| json!({"changed": c}))),
        ["schedule-set"] => say(schedule_set(&typed(8192)).map(|c| json!({"changed": c}))),
        // Sleep after idle chosen: the session then doesn't hold sleep off while Server mode runs.
        ["sleep-idle"] => Ok(if num(home_server::load().get("power").and_then(|p| p.get("sleepIdle"))) > 0.0 { "on" } else { "off" }.into()),
        ["ai-unload"] => say(ai_unload()),
        ["dash"] => say(Ok(dash::dash())),
        ["summary"] => say(Ok(dash::summary(&dash::dash()))),
        ["ithil-brain", h] => say(Ok(ithil::brain(if h.chars().any(|c| c.is_ascii_digit()) && h.chars().all(|c| c.is_ascii_digit() || c == '.') { h.parse().unwrap_or(24.0) } else { 24.0 }))),
        ["back"] => say(Ok(back())),
        ["go", mode] => say(go(mode)),
        ["request"] => say(serde_json::from_str(&typed(4096)).map_err(|_| Fail("a JSON object".into())).and_then(|r| request(&r))),
        ["countdown"] => say(Ok(json!({"countdown": countdown_view()}))),
        ["cancel"] => say(Ok(cancel())),
        ["rules"] => say(Ok(dash::rules_status())),
        ["rules", c @ ..] => say(dash::change(&dash::rules_helper(), &dash::RULES, c, false)),
        ["dns"] => say(Ok(dash::dns_status())),
        ["dns", c @ ..] => say(dash::change(&dash::dns_helper(), &dash::DNS, c, true)),
        ["service", action, name] => say(service(action, name)),
        ["power", what] => say(power(what)),
        ["idle-power", v @ ("on" | "off")] => say(idle_power(*v == "on")),
        ["leaving"] => say(Ok(leaving())),
        ["nudge"] => say(Ok(nudge(false))),
        ["nudge", "--wait-game"] => say(Ok(nudge(true))),
        ["agent"] => say(agent()),
        ["web-apply"] => say(web_apply()),
        _ => return None,
    })
}
/// What came with the command: HEARTH_INPUT, or else what's on its input.
fn typed(limit: u64) -> String {
    use std::io::Read;
    if let Ok(t) = std::env::var("HEARTH_INPUT") { return t; }
    let mut b = Vec::new();
    let _ = std::io::stdin().take(limit).read_to_end(&mut b);
    String::from_utf8_lossy(&b).into_owned()
}

// ---- files and time

pub fn run_dir() -> PathBuf { env_or("XDG_RUNTIME_DIR", || format!("/run/user/{}", uid()).into()) }
/// A file in Server mode's runtime folder.
pub fn rt(name: &str) -> PathBuf { run_dir().join("hearth-server").join(name) }
pub fn state(name: &str) -> PathBuf { home_server::state_home().join("nimbus").join(name) }
pub fn plan() -> PathBuf { env_or("HEARTH_HOME_SERVER_PLAN", || "/etc/hearth/home-server.json".into()) }
pub fn port() -> u16 { std::env::var("HEARTH_SERVER_WEB_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8460) }
/// A small file's text ("" when it can't be read), at most `limit` characters.
pub fn read(p: &Path, limit: usize) -> String { std::fs::read(p).map(|b| cut(&String::from_utf8_lossy(&b), limit)).unwrap_or_default() }
/// A runtime or state file as it is; null when it's missing or damaged.
pub fn rjson(p: &Path) -> Value { serde_json::from_str(&read(p, 65536)).unwrap_or_default() }
pub fn local(t: f64) -> chrono::DateTime<chrono::Local> { chrono::DateTime::from_timestamp(t.floor() as i64, 0).unwrap_or_default().with_timezone(&chrono::Local) }
pub fn clock(t: f64) -> String { local(t).format("%-I:%M %p").to_string() }
/// When the day of `t` started, in seconds.
pub fn day_start(t: f64) -> i64 {
    use chrono::TimeZone;
    let d = local(t).date_naive().and_time(chrono::NaiveTime::MIN);
    chrono::Local.from_local_datetime(&d).earliest().map(|x| x.timestamp()).unwrap_or(t as i64)
}

// ---- settings: only what you change is written

fn settings_path() -> PathBuf { home_server::config_home().join("nimbus/server-mode.json") }
fn defaults() -> Obj {
    obj_or_empty(Some(&json!({"on": false, "idlePower": true, "gpuWatts": 120, "idleMinutes": 10, "dim": 2, "off": 10,
        "web": {"on": false, "perms": {"services": true, "modes": true, "power": true, "devices": true}},
        "schedule": {"on": false, "weekday": [{"at": "00:00", "mode": "server"}, {"at": "18:00", "mode": "game"}], "weekend": [{"at": "01:00", "mode": "server"}, {"at": "10:00", "mode": "game"}]}})))
}
fn filled(mut m: Obj) -> Obj { sf::with_defaults(&mut m, &defaults()); m }
pub fn load() -> Obj { filled(sf::read(&settings_path()).map().unwrap_or_default()) }
/// Your choices without repairing anything.
pub fn peek_settings() -> Value { filled(home_server::peek(&settings_path())).into() }

fn set_key(key: &str, raw: &str) -> Res<bool> {
    let of: &[i64] = match key { "gpuWatts" => &[80, 100, 120, 150, 200], "idleMinutes" => &[5, 10, 20, 30], "dim" => &[0, 1, 2, 5, 10], "off" => &[0, 5, 10, 20, 30, 60], _ => &[] };
    let path: &[&str] = match key {
        "on" => &["on"], "idlePower" => &["idlePower"], "webOn" => &["web", "on"], "scheduleOn" => &["schedule", "on"],
        "permServices" => &["web", "perms", "services"], "permModes" => &["web", "perms", "modes"], "permPower" => &["web", "perms", "power"], "permDevices" => &["web", "perms", "devices"],
        "gpuWatts" => &["gpuWatts"], "idleMinutes" => &["idleMinutes"], "dim" => &["dim"], "off" => &["off"],
        _ => return fail("Unknown setting"),
    };
    let v: Value = if of.is_empty() { home_server::on_off(raw)?.into() } else {
        home_server::digits(raw, 3).filter(|n| of.contains(n)).ok_or_else(|| Fail(format!("one of {}", of.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))))?.into()
    };
    let now: Value = load().into();
    if py_eq(path.iter().fold(&now, |n, k| &n[*k]), &v) { return Ok(false); }
    sf::update_json(&settings_path(), |d| put(d, path, v))?;
    Ok(true)
}
fn put(d: &mut Obj, path: &[&str], v: Value) {
    match path {
        [k] => { d.insert(k.to_string(), v); }
        [k, rest @ ..] => {
            let mut inner = obj_or_empty(d.get(*k));
            put(&mut inner, rest, v);
            d.insert(k.to_string(), inner.into());
        }
        [] => {}
    }
}
fn schedule_set(t: &str) -> Res<bool> {
    let Ok(req) = serde_json::from_str::<Value>(t) else { return fail("the schedule must be JSON") };
    if !req.is_object() { return fail("the schedule must be a JSON object"); }
    let day = |k: &str| clean_changes(&req[k]).map(|v| v.into_iter().map(|(at, mode)| json!({"at": at, "mode": mode})).collect::<Value>());
    let (weekday, weekend) = (day("weekday")?, day("weekend")?);
    let cur: Value = load().into();
    if cur["schedule"]["weekday"] == weekday && cur["schedule"]["weekend"] == weekend { return Ok(false); }
    sf::update_json(&settings_path(), |d| {
        let mut s = obj_or_empty(d.get("schedule"));
        s.insert("weekday".into(), weekday);
        s.insert("weekend".into(), weekend);
        d.insert("schedule".into(), s.into());
    })?;
    Ok(true)
}
pub fn has_pin() -> bool { truthy(home_server::peek(&state("server-mode-web.json")).get("pin")) }

fn ai_unload() -> Res<Value> {
    let (code, out, _) = go_run(&strs(&helper("hearth-home-server", &["ai-unload"])), 60.0);
    if code != 0 { return fail(out.trim().strip_prefix("error: ").unwrap_or("That didn't work")); }
    Ok(json!({"unloaded": true}))
}

/// What pauses while you play, from Light mode's own settings (one source of truth).
pub fn pauses_view(hs: &Value, srv: &Value) -> Value {
    let on = |k: &str| hs[k]["on"] == true;
    let stops = |k: &str| hs[k].get("pause") != Some(&Value::Bool(false));
    let light = hs.get("lightMode") != Some(&Value::Bool(false));
    let ai = &hs["ai"];
    let small = ai["small"].as_bool().unwrap_or(srv["on"] == true);
    let word = if truthy(ai.get("pause")) { "stop" } else if small { "small" } else if ai.get("unload") != Some(&Value::Bool(false)) { "unload" } else { "keep" };
    let model = ai["smallModel"].as_str().filter(|m| ["qwen3:14b", "huihui_ai/qwen3-abliterated:14b"].contains(m)).unwrap_or("qwen3:14b");
    json!({"lightMode": light, "ai": word, "aiOn": on("ai"), "pictures": if stops("pictures") { "stop" } else { "keep" }, "picturesOn": on("pictures"),
        "voices": if hs["voices"]["pause"] == true { "pause" } else { "keep" }, "voicesOn": on("voices"), "media": if hs["media"]["pause"] == true { "pause" } else { "keep" }, "mediaOn": on("media"),
        "backups": if light { "wait" } else { "run" }, "colibri": if stops("colibri") { "stop" } else { "keep" }, "colibriOn": on("colibri"), "small": model, "big": "qwen3:30b-a3b"})
}
/// Something here can turn the screens off.
pub fn screens_off() -> bool { which("wlopm").is_some() || (std::env::var("HEARTH_WM").as_deref() == Ok("kwin") && which("kscreen-doctor").is_some()) }
/// What the PC starts in (session.conf's last NIMBUS_START_MODE), only read here.
fn start_in() -> String {
    let t = std::fs::read(home_server::config_home().join("nimbus/session.conf")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let line = regex::Regex::new(r#"(?m)^[ \t]*(?:export[ \t]+)?NIMBUS_START_MODE=["']?([a-z]*)"#).expect("a fixed pattern");
    let m = line.captures_iter(&t).last().map(|c| c[1].to_string()).unwrap_or_default();
    if ["game", "desktop", "server"].contains(&m.as_str()) { m } else { "game".into() }
}
fn status() -> Value {
    let (s, hs, host): (Value, Value, String) = (load().into(), home_server::load().into(), hostname());
    let power = |k: &str| hs["power"].get(k).cloned().unwrap_or(0.into());
    json!({"settings": s, "startIn": start_in(), "pin": has_pin(), "host": host, "url": format!("http://{host}:{}", port()), "port": port(), "pauses": pauses_view(&hs, &s),
        "spinDown": power("spinDown"), "sleepIdle": power("sleepIdle"), "webActive": home_server::unit_active(WEB_UNIT, true), "tsIp": dash::ts_ip4(), "now": mode_now(),
        "wlopm": screens_off(), "nvidia": which("nvidia-smi").is_some()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_pc_starts_in_the_pin_and_the_web_page_stay_with_python() {
        for c in ["start-in", "start-in game", "start-mode game", "session-check", "pin-set", "pin-clear", "serve", "web-html x", "ithil-start", "ithil-talk", "ithil-talk settings", "ithil-restart", "ithil-sleep", "", "nope", "dash x", "idle-power maybe"] {
            assert!(answer(&c.split_whitespace().collect::<Vec<_>>()).is_none(), "{c}");
        }
        assert!(stays(&["agent".to_string()]) && !stays(&["dash".to_string()]));
    }
}
