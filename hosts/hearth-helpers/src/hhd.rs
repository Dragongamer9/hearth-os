//! hearth-hhd: Handheld Daemon, the controller and power service of a handheld, over its own small API (a socket, or a local
//! port with its token). The Python file's description has the whole of it. hearth-controller and hearth-power use this too.

use crate::common::{files, json::dumps, os_error, value::*};
use crate::out;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

pub type Res<T> = Result<T, String>;

// ---------------------------------------------------------------------- asking it
trait Link: Read + Write {}
impl<T: Read + Write> Link for T {}

fn token() -> Option<String> {
    let home = files::home();
    [PathBuf::from("/tmp/hhd/token"), home.join(".config/hhd/token"), home.join(".config/hhd/.token")].iter().filter_map(files::read).find(|t| !t.is_empty())
}

fn talk(s: &mut dyn Link, method: &str, path: &str, body: Option<&Value>, token: Option<String>) -> std::io::Result<Res<Value>> {
    let data = body.map(dumps);
    let mut q = format!("{method} {path} HTTP/1.0\r\nHost: localhost\r\nAccept-Encoding: identity\r\n");
    if let Some(t) = token { q += &format!("Authorization: Bearer {t}\r\n"); }
    if let Some(d) = &data { q += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n", d.len()); }
    s.write_all((q + "\r\n" + data.as_deref().unwrap_or("")).as_bytes())?;
    // Until it hangs up, or everything it announced is there.
    let (mut raw, mut b) = (Vec::new(), [0u8; 65536]);
    let head = |raw: &[u8]| raw.windows(4).position(|w| w == b"\r\n\r\n");
    loop {
        if let Some(h) = head(&raw) {
            let length = String::from_utf8_lossy(&raw[..h]).lines().filter_map(|l| l.split_once(':')).find(|l| l.0.eq_ignore_ascii_case("content-length")).and_then(|l| l.1.trim().parse::<usize>().ok());
            if length.is_some_and(|n| raw.len() >= h + 4 + n) { break; }
        }
        let n = s.read(&mut b)?;
        if n == 0 { break; }
        raw.extend_from_slice(&b[..n]);
    }
    let odd = || std::io::Error::other("Remote end closed connection without response");
    let h = head(&raw).ok_or_else(odd)?;
    let code: u16 = String::from_utf8_lossy(&raw[..h]).lines().next().filter(|l| l.starts_with("HTTP/")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).ok_or_else(odd)?;
    let text = String::from_utf8_lossy(&raw[h + 4..]).into_owned();
    if code != 200 { return Ok(Err(format!("Handheld Daemon answered {code}{}", text.trim().lines().last().map(|l| format!(": {l}")).unwrap_or_default()))); }
    if text.trim().is_empty() { return Ok(Ok(json!({}))); }
    Ok(serde_json::from_str(&text).map_err(|_| "Handheld Daemon sent something unreadable".to_string()))
}

/// One call: the socket first, then the local port (with the token).
fn request(method: &str, path: &str, body: Option<&Value>, seconds: u64) -> Res<Value> {
    let wait = Some(Duration::from_secs(seconds));
    let sock = std::env::var("HEARTH_HHD_SOCKET").unwrap_or_else(|_| "/run/hhd/api".into());
    let port: u16 = std::env::var("HEARTH_HHD_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5335);
    let mut errors = Vec::new();
    if std::path::Path::new(&sock).exists() {
        let r = std::os::unix::net::UnixStream::connect(&sock).and_then(|mut s| { s.set_read_timeout(wait)?; s.set_write_timeout(wait)?; talk(&mut s, method, path, body, None) });
        match r { Ok(r) => return r, Err(e) => errors.push(format!("{sock}: {}", os_error(&e))) }
    }
    let r = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(seconds))
        .and_then(|mut s| { s.set_read_timeout(wait)?; s.set_write_timeout(wait)?; talk(&mut s, method, path, body, token()) });
    match r { Ok(r) => return r, Err(e) => errors.push(format!("port {port}: {}", os_error(&e))) }
    Err(format!("Handheld Daemon is not running ({})", errors.join("; ")))
}

/// Is it running here? (Extra multi-seat players leave the shared device service alone.)
pub fn available() -> bool {
    std::env::var("HEARTH_SEAT").unwrap_or_default().is_empty() && request("GET", "/api/v1/version", None, 3).is_ok_and(|v| v.get("version").is_some())
}
/// Its settings as they are; `poll` waits for its next loop (after a change, to see what it made of it).
pub fn state(poll: bool) -> Res<Value> { request("GET", if poll { "/api/v1/state?poll" } else { "/api/v1/state" }, None, if poll { 10 } else { 6 }) }
pub fn settings() -> Res<Value> { request("GET", "/api/v1/settings", None, 6) }
/// Changes some settings (dotted keys); it applies them in its next loop.
pub fn set_state(changes: Map<String, Value>) -> Res<Value> { request("POST", "/api/v1/state", Some(&Value::Object(changes)), 15) }
fn set_one(key: String, v: Value) -> Res<Value> { set_state(Map::from_iter([(key, v)])) }

/// {"a": {"b": 1}} → {"a.b": 1}
pub fn unroll(v: &Value) -> Map<String, Value> {
    fn put(o: &mut Map<String, Value>, v: &Value, pre: &str) {
        for (k, x) in v.as_object().into_iter().flatten() {
            let key = if pre.is_empty() { k.clone() } else { format!("{pre}.{k}") };
            if x.is_object() { put(o, x, &key); } else { o.insert(key, x.clone()); }
        }
    }
    let mut o = Map::new();
    put(&mut o, v, "");
    o
}
fn sorted_keys(o: &Map<String, Value>) -> Vec<&String> { let mut k: Vec<&String> = o.keys().collect(); k.sort(); k }
fn keys(v: &Value) -> Vec<String> { v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default() }

// ---------------------------------------------------------------------- controllers
pub struct Controller { pub key: String, pub name: String, pub mode_key: &'static str, pub mode: Value, pub modes: Vec<String>, pub children: Vec<(String, Vec<String>)>, pub nintendo: Value, swap_xbox: Value }
impl Controller {
    pub fn json(&self) -> Value {
        let c: Map<String, Value> = self.children.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        json!({"key": self.key, "name": self.name, "modeKey": self.mode_key, "mode": self.mode, "modes": self.modes, "children": c, "nintendo": self.nintendo, "swapXbox": self.swap_xbox})
    }
}

/// The controllers it manages, with the kinds each can be (its emulation mode is under controller_mode, or xinput on the Legion Go).
pub fn controllers(st: &Value, sets: &Value) -> Vec<Controller> {
    let empty = Map::new();
    let all = st["controllers"].as_object().unwrap_or(&empty);
    sorted_keys(all).into_iter().filter_map(|key| {
        let val = &all[key];
        let mk = ["controller_mode", "xinput"].into_iter().find(|k| val[*k].get("mode").is_some())?;
        let (d, now) = (&sets["controllers"][key], &val[mk]);
        let tree = &d["children"][mk]["modes"];
        let mut modes = keys(tree);
        if modes.is_empty() { modes = keys(now).into_iter().filter(|m| m != "mode").collect(); }
        let children = modes.iter().map(|m| { let c = keys(&tree[m]["children"]); (m.clone(), if c.is_empty() { keys(&now[m]) } else { c }) }).collect();
        let name = if truthy(&d["title"]) { py_str(&d["title"]) } else { title_case(&key.replace('_', " ")) };
        Some(Controller { key: key.clone(), name, mode_key: mk, mode: now["mode"].clone(), modes, children, nintendo: val["nintendo_mode"].clone(), swap_xbox: val["swap_xbox"].clone() })
    }).collect()
}

// ---------------------------------------------------------------------- the power limit and power mode
#[derive(Default)]
pub struct Tdp { status: Value, pub enabled: bool, pub min: Value, pub max: Value, pub default: Value, pub mode: Value, pub watts: Option<i64>, pub driver: Option<String>, pub modes: Vec<String> }
impl Tdp {
    fn json(&self) -> Value {
        json!({"status": self.status, "enabled": self.enabled, "min": self.min, "max": self.max, "default": self.default, "mode": self.mode, "watts": self.watts, "driver": self.driver, "modes": self.modes})
    }
}
/// `watts` only in its custom mode (its other modes are the device's own profiles).
pub fn tdp_info(st: &Value, sets: &Value) -> Tdp {
    let u = unroll(st);
    let get = |k: &str| u.get(k).cloned().unwrap_or_default();
    let mut t = Tdp { status: get("hhd.steamos.tdp_status"), min: get("hhd.steamos.tdp_min"), max: get("hhd.steamos.tdp_max"), default: get("hhd.steamos.tdp_default"), ..Default::default() };
    t.enabled = t.status == "enabled" && truthy(&t.max);
    for k in sorted_keys(&u) {
        if let ["tdp", d, "tdp", "mode"] = k.split('.').collect::<Vec<_>>()[..] {
            if !d.is_empty() { t.driver = Some(d.into()); t.mode = u[k].clone(); break; }
        }
    }
    if let Some(d) = &t.driver {
        if t.mode == "custom" { t.watts = num(&get(&format!("tdp.{d}.tdp.custom.tdp"))).map(|w| w as i64); }
        t.modes = keys(&sets["tdp"][d]["children"]["tdp"]["modes"]);
    }
    t
}
/// Sets the limit the way Steam does; the watts it has then.
pub fn set_tdp(w: i64) -> Res<Option<i64>> {
    let after = request("POST", "/api/v1/event?result", Some(&json!({"type": "tdp", "tdp": w})), 15)?;
    Ok(tdp_info(&if truthy(&after) { after } else { state(false)? }, &Value::Null).watts)
}
/// Hearth's power modes, and which of its modes each is.
pub const MODES: [(&str, &[&str]); 3] = [("power-saver", &["low-power", "quiet"]), ("balanced", &["balanced"]), ("performance", &["performance"])];
pub fn hearth_mode(m: &Value) -> Option<&'static str> { MODES.iter().find(|x| x.1.iter().any(|t| m == *t)).map(|x| x.0) }
pub fn set_mode(name: &str) -> Res<()> {
    let i = tdp_info(&state(false)?, &settings()?);
    let d = i.driver.ok_or("Handheld Daemon doesn't manage power modes on this device")?;
    let pick = MODES.iter().filter(|m| m.0 == name).flat_map(|m| m.1).find(|m| i.modes.is_empty() || i.modes.iter().any(|x| x == *m)).ok_or_else(|| format!("this device has no {name} mode"))?;
    set_one(format!("tdp.{d}.tdp.mode"), (*pick).into()).map(|_| ())
}

// ---------------------------------------------------------------------- the few extra controls (Settings › Controls)
/// The parts of the key ("*": any one; "MODE": the emulation mode, only the one in use), its group, its label and a hint.
const EXTRAS: [(&str, &str, &str, &str); 10] = [
    ("controllers.*.imu", "controller", "Motion controls (gyro)", "Games that support gyro aiming can use it"),
    ("controllers.*.imu.mode", "controller", "Motion controls (gyro)", "Which side of the controller games read the gyro from"),
    ("controllers.*.controller_mode|xinput.MODE.paddles_as", "controller", "Back buttons", "What the extra buttons on the back do"),
    ("controllers.*.controller_mode|xinput.MODE.noob_mode", "controller", "Back buttons as keyboard", "Left back button opens the keyboard"),
    ("controllers.*.swap_xbox", "controller", "Swap Guide and Quick Access buttons", "For a handheld whose Guide button is in an awkward place"),
    ("controllers.*.swap_armory", "controller", "Swap the side buttons with View and Menu", ""),
    ("controllers.*.swap_legion|swap_legion_v2", "controller", "Swap the Legion buttons with View and Menu", ""),
    ("controllers.*.swap_guide", "controller", "Swap Guide with View and Menu", ""),
    ("tdp.*.fan_full_speed", "fan", "Fan at full speed", "Cooler and louder; the power limit still applies"),
    ("rgb.*.mode.mode", "lights", "Lights", "The lights around the sticks"),
];
fn fits(pattern: &str, parts: &[&str]) -> bool {
    let p: Vec<&str> = pattern.split('.').collect();
    p.len() == parts.len() && p.iter().zip(parts).all(|(p, k)| !k.is_empty() && (*p == "*" || *p == "MODE" || p.split('|').any(|x| x == *k)))
}
fn title(v: &Value, or: &str) -> String {
    let v = if v.is_object() { &v["title"] } else { v };
    v.as_str().filter(|s| !s.trim().is_empty()).unwrap_or(or).to_string()
}
fn options<'a>(o: impl IntoIterator<Item = (&'a String, &'a Value)>) -> Vec<Value> { o.into_iter().map(|(k, v)| json!({"id": k, "label": title(v, k)})).collect() }
fn offered(o: &[Value], v: &str) -> bool { o.iter().any(|x| x["id"] == v) }

/// The entry in its settings tree for a key; also for something hidden.
fn setting_node<'a>(sets: &'a Value, key: &str) -> Option<&'a Value> {
    let p: Vec<&str> = key.split('.').collect();
    if p.len() < 3 { return None; }
    let mut n = sets[p[0]].get(p[1])?;
    for (i, part) in p.iter().enumerate().skip(2) {
        let mode = n["type"] == "mode";
        if mode && *part == "mode" && i == p.len() - 1 { return Some(n); }
        n = n[if mode { "modes" } else { "children" }].get(*part)?;
    }
    Some(n).filter(|n| n.is_object())
}
fn control(key: &str, n: &Value, v: &Value) -> Option<Map<String, Value>> {
    let t = n["type"].as_str().unwrap_or("");
    let list = match t { "bool" if v.is_boolean() => return json!({"key": key, "kind": "bool", "value": v}).as_object().cloned(), "multiple" => &n["options"], "mode" if key.ends_with(".mode") => &n["modes"], _ => return None };
    let o = options(list.as_object()?);
    offered(&o, &py_str(v)).then(|| json!({"key": key, "kind": "choice", "value": py_str(v), "options": o}).as_object().cloned())?
}
/// The extra controls this device has right now.
fn extras(st: &Value, sets: &Value) -> Vec<Value> {
    let u = unroll(st);
    let mut out = Vec::new();
    for (pattern, group, label, hint) in EXTRAS {
        for key in sorted_keys(&u) {
            let p: Vec<&str> = key.split('.').collect();
            if !fits(pattern, &p) { continue; }
            if pattern.contains("MODE") && u.get(&format!("{}.mode", p[..3].join("."))) != Some(&json!(p[3])) { continue; }
            let Some(mut c) = setting_node(sets, key).and_then(|n| control(key, n, &u[key])) else { continue };
            for (k, v) in [("group", group), ("label", label), ("hint", hint)] { c.insert(k.into(), v.into()); }
            out.push(Value::Object(c));
        }
    }
    out
}
fn set_extra(key: &str, v: &str) -> Res<Value> {
    if !available() { return Err("Handheld Daemon is not running".into()); }
    let all = extras(&state(false)?, &settings()?);
    let c = all.iter().find(|c| c["key"] == key).ok_or("Hearth can't change that setting here")?;
    let t = v.trim();
    let on = match t.to_lowercase().as_str() { "true" | "on" | "1" => Some(true), "false" | "off" | "0" => Some(false), _ => None };
    let v = if c["kind"] == "bool" { json!(on.ok_or("that setting is on or off")?) } else {
        let v = on.map(|b| py_str(&json!(b))).unwrap_or_else(|| t.into());
        if !c["options"].as_array().is_some_and(|o| offered(o, &v)) { return Err("not one of the choices for that setting".into()); }
        v.into()
    };
    set_one(key.into(), v)?;
    status()
}
fn status() -> Res<Value> {
    if !available() { return Ok(json!({"running": false})); }
    let (st, sets) = (state(false)?, settings()?);
    Ok(json!({"running": true, "controllers": controllers(&st, &sets).iter().map(Controller::json).collect::<Vec<_>>(), "tdp": tdp_info(&st, &sets).json(), "controls": extras(&st, &sets)}))
}

// ---------------------------------------------------------------------- the whole page (Settings › Handheld)
fn tagged(n: &Value, any: &[&str]) -> bool { n["tags"].as_array().is_some_and(|t| t.iter().any(|t| any.iter().any(|a| t == a))) }
fn skipped(n: &Value) -> bool { !n.is_object() || tagged(n, &["hidden", "hide", "hhd-update-decky", "hhd-version-display-decky", "theme-selector"]) }
fn lookup<'a>(st: &'a Value, key: &str) -> &'a Value { key.split('.').fold(st, |v, p| if v.is_object() { &v[p] } else { &Value::Null }) }

/// The entry for a key and whether it's a mode's choice; None for anything hidden (there or above it) and for groups.
fn find<'a>(sets: &'a Value, key: &str) -> Option<(&'a Value, bool)> {
    let p: Vec<&str> = key.split('.').collect();
    if p.len() < 3 { return None; }
    let shown = |n: &'a Value| Some(n).filter(|n| !skipped(n));
    let mut n = shown(sets[p[0]].get(p[1])?)?;
    for (i, part) in p.iter().enumerate().skip(2) {
        n = match n["type"].as_str() {
            Some("mode") if *part == "mode" && i == p.len() - 1 => return Some((n, true)),
            Some("mode") => shown(n["modes"].get(*part)?)?,
            Some("container") => shown(n["children"].get(*part)?)?,
            _ => return None,
        };
    }
    (!n["type"].is_null() && n["type"] != "container" && n["type"] != "mode").then_some((n, false))
}
/// The value to send for a setting, or what's wrong with it.
fn check_value(n: &Value, is_mode: bool, v: &Value, now: &Value, key: &str) -> Res<Value> {
    let name = title(n, &key.rsplit('.').next().unwrap_or(key).replace('_', " "));
    let not_one = || format!("that isn't one of the choices for {name}");
    if is_mode { return v.as_str().filter(|v| !skipped(&n["modes"][*v])).map(Value::from).ok_or_else(not_one); }
    match n["type"].as_str().unwrap_or("") {
        "bool" => if v.is_boolean() { Ok(v.clone()) } else { Err(format!("{name} is either on or off")) },
        "action" => if v == &json!(true) { Ok(v.clone()) } else { Err(format!("{name} is a button: it only runs")) },
        "multiple" => v.as_str().filter(|v| n["options"].get(*v).is_some()).map(Value::from).ok_or_else(not_one),
        "discrete" => n["options"].as_array().into_iter().flatten().find(|o| *o == v || num(o).zip(num(v)).is_some_and(|(a, b)| (a - b).abs() < 1e-9)).cloned().ok_or_else(not_one),
        t @ ("int" | "float") => {
            let whole = t == "int";
            let x = num(v).filter(|x| !whole || x.fract() == 0.0).ok_or_else(|| format!("{name} takes a {}", if whole { "whole number" } else { "number" }))?;
            if num(&n["min"]).is_some_and(|m| x < m) { return Err(format!("{name} can't be lower than {}", py_str(&n["min"]))); }
            if num(&n["max"]).is_some_and(|m| x > m) { return Err(format!("{name} can't be higher than {}", py_str(&n["max"]))); }
            Ok(if whole { json!(x as i64) } else { json!(x) })
        }
        "custom" if tagged(n, &["dropdown"]) => v.as_str().filter(|v| now["options"].get(*v).is_some()).map(|v| json!({"options": now["options"], "value": v})).ok_or_else(not_one),
        _ => Err(format!("{name} can't be changed here")),
    }
}

/// The rows for one entry, in its own order: groups, and settings with their kind and value. A mode shows its choice, then the
/// settings of the mode in use.
fn rows(n: &Value, path: &[String], st: &Value, depth: i64, advanced: bool, out: &mut Vec<Value>) {
    if skipped(n) { return; }
    let adv = advanced || tagged(n, &["advanced", "expert"]);
    let key = path.join(".");
    let last = path.last().map(|l| capitalize(&l.replace('_', " "))).unwrap_or_default();
    let base = json!({"key": key, "title": title(n, &last), "hint": if truthy(&n["hint"]) { n["hint"].clone() } else { "".into() }, "depth": depth, "advanced": adv});
    let mut row = |more: Value| { let mut b = base.clone(); if let (Some(b), Value::Object(m)) = (b.as_object_mut(), more) { b.extend(m); } out.push(b); };
    let or_empty = |v: &Value| if v.is_null() { String::new() } else { py_str(v) };
    let v = lookup(st, &key);
    let unit = || if truthy(&n["unit"]) { n["unit"].clone() } else { "".into() };
    match n["type"].as_str().unwrap_or("") {
        "container" => {
            let group = depth > 0 && truthy(&n["title"]);
            let kids: Vec<_> = n["children"].as_object().into_iter().flatten().filter(|c| !skipped(c.1)).collect();
            if kids.is_empty() { return; }
            if group { row(json!({"kind": "group"})); }
            for (k, c) in kids { rows(c, &[path, &[k.clone()]].concat(), st, depth + group as i64, adv, out); }
        }
        "mode" => {
            let modes: Vec<_> = n["modes"].as_object().into_iter().flatten().filter(|m| !skipped(m.1)).collect();
            if modes.is_empty() { return; }
            let cur = lookup(st, &format!("{key}.mode"));
            row(json!({"key": format!("{key}.mode"), "kind": "choice", "value": or_empty(cur), "options": options(modes)}));
            let cur = py_str(cur);
            let m = &n["modes"][&cur];
            if !skipped(m) { for (k, c) in m["children"].as_object().into_iter().flatten() { rows(c, &[path, &[cur.clone(), k.clone()]].concat(), st, depth + 1, adv, out); } }
        }
        "bool" => row(json!({"kind": "bool", "value": truthy(v)})),
        "multiple" => if let Some(o) = n["options"].as_object() { row(json!({"kind": "choice", "value": or_empty(v), "options": options(o)})); },
        "discrete" => if let Some(o) = n["options"].as_array() {
            let u = if truthy(&n["unit"]) { format!(" {}", py_str(&n["unit"])) } else { String::new() };
            row(json!({"kind": "choice", "value": or_empty(v), "options": o.iter().map(|o| json!({"id": py_str(o), "label": py_str(o) + &u, "raw": o})).collect::<Vec<_>>()}));
        },
        t @ ("int" | "float") => {
            let range = |a: &str, b: &str| num(&n[a]).zip(num(&n[b])).filter(|(lo, hi)| hi > lo).map(|r| (n[a].clone(), n[b].clone(), r));
            let Some((lo, hi, (l, h))) = range("min", "max").or_else(|| range("smin", "smax")) else { return };
            let step = if num(&n["step"]).is_some_and(|s| s > 0.0) { n["step"].clone() } else if t == "int" { json!(1) } else { json!((h - l) / 20.0) };
            row(json!({"kind": "number", "value": if num(v).is_some() { v.clone() } else { lo.clone() }, "min": lo, "max": hi, "int": t == "int", "step": step, "unit": unit()}));
        }
        "action" => row(json!({"kind": "action"})),
        "display" => if !v.is_null() && v != "" { row(json!({"kind": "text", "value": if v.is_string() { v.clone() } else { dumps(v).into() }})); },
        "color" if v.is_object() => {
            let c = |k: &str| v.get(k).map(number).unwrap_or(Some(0.0)).map(|x| x as i64);
            if let (Some(r), Some(g), Some(b)) = (c("red"), c("green"), c("blue")) { row(json!({"kind": "color", "value": format!("#{r:02x}{g:02x}{b:02x}")})); }
        }
        "custom" if tagged(n, &["dropdown"]) => if let Some(o) = v["options"].as_object() { row(json!({"kind": "choice", "value": py_str(&v["value"]), "options": options(o)})); },
        _ => {}
    }
}

fn section_title(id: &str) -> String {
    match id { "tdp" => "Power".into(), "rgb" => "RGB".into(), "controllers" => "Controller".into(), "gamemode" => "General".into(), "hhd" => "Settings".into(), s => title_case(&s.replace('_', " ")) }
}
/// Where Steam has its own controls while Steam Game Mode runs.
fn steam_note(id: &str) -> &'static str {
    match id {
        "tdp" => "In Steam Game Mode, Steam's Quick Access › Performance sets the power limit (TDP) and GPU clock through Handheld Daemon; these are what Desktop Mode uses, and what Steam starts from.",
        "controllers" => "In Steam Game Mode, Steam Input maps buttons per game on top of the controller set here; HHD's Quick Access button opens Steam's.",
        _ => "",
    }
}
fn page() -> Res<Value> {
    if !available() { return Ok(json!({"running": false})); }
    let (st, sets) = (state(false)?, settings()?);
    let names = request("GET", "/api/v1/sections", None, 3).unwrap_or_default();
    let names = names.get("sections").unwrap_or(&names);
    let mut order = keys(names);
    let more: Vec<String> = keys(&sets).into_iter().filter(|k| !order.contains(k)).collect();
    order.extend(more);
    let sections: Vec<Value> = order.iter().filter_map(|sec| {
        let mut items = Vec::new();
        for (id, n) in sets[sec].as_object()? { rows(n, &[sec.clone(), id.clone()], &st, 0, false, &mut items); }
        items.iter().any(|i| i["kind"] != "group").then(|| json!({"id": sec, "title": title(&names[sec], &section_title(sec)), "steamNote": steam_note(sec), "items": items}))
    }).collect();
    Ok(json!({"running": true, "version": st["version"], "controllers": controllers(&st, &sets).iter().map(|c| c.name.clone()).collect::<Vec<_>>(), "sections": sections}))
}
fn apply(key: &str, v: &Value) -> Res<Value> {
    if !available() { return Err("Handheld Daemon is not running".into()); }
    let (st, sets) = (state(false)?, settings()?);
    let (n, is_mode) = find(&sets, key).ok_or("Hearth can't change that setting")?;
    set_one(key.into(), check_value(n, is_mode, v, lookup(&st, key), key)?)?;
    page()
}

pub fn run(a: &[String]) -> i32 {
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] | ["status"] => status(),
        ["get"] => state(false).map(|s| Value::Object(unroll(&s))),
        ["get", ..] => state(false).map(|s| { let u = unroll(&s); Value::Object(a[1..].iter().map(|k| (k.clone(), u.get(k).cloned().unwrap_or_default())).collect()) }),
        ["page"] => page(),
        ["apply", k, v] => serde_json::from_str(v).map_err(|_| "the value must be JSON".to_string()).and_then(|v| apply(k, &v)),
        ["set", k, v] => set_extra(k, v),
        _ => { out!("usage: hearth-hhd status | get [KEY ...] | set KEY VALUE | page | apply KEY JSON"); return 2; }
    };
    match r { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {e}"); 1 } }
}
