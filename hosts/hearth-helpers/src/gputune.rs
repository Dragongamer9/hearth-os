//! hearth-gputune: Task Manager › GPU › Tuning, through LACT's daemon, which keeps each change, puts it back at every start and
//! takes it back by itself when it isn't confirmed.

use crate::common::{digits, files, json::dumps, os_error, py_round, round_to, run, starting, value::*};
use crate::out;
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

const USAGE: &str = include_str!("gputune.txt");
type Curve = Vec<(i64, i64)>;   // °C, %
const QUIET: [(i64, i64); 5] = [(40, 20), (60, 30), (75, 50), (85, 75), (95, 100)];
const USUAL: &str = "30:20,50:30,65:45,75:65,90:100";

fn sock() -> PathBuf { std::env::var_os("HEARTH_LACT_SOCK").map(PathBuf::from).unwrap_or_else(|| "/run/lactd.sock".into()) }

/// One request to LACT: its answer, or what it said was wrong.
fn lact(command: &str, args: Option<Value>) -> Result<Value, String> {
    if !sock().exists() { return Err("off".into()); }
    let mut req = json!({"command": command});
    if let Some(a) = args { req["args"] = a; }
    let talk = || -> std::io::Result<Vec<u8>> {
        let mut s = std::os::unix::net::UnixStream::connect(sock())?;
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        s.write_all((dumps(&req) + "\n").as_bytes())?;
        let (mut all, mut b) = (Vec::new(), [0u8; 65536]);
        while all.last() != Some(&b'\n') {
            let n = s.read(&mut b)?;
            if n == 0 { break; }
            all.extend_from_slice(&b[..n]);
        }
        Ok(all)
    };
    let b = talk().map_err(|e| format!("LACT didn't answer ({})", os_error(&e)))?;
    let r: Value = if b.is_empty() { json!({}) } else { serde_json::from_slice(&b).map_err(|_| "LACT answered something unexpected")? };
    if r["status"] == "ok" { return Ok(r["data"].clone()); }
    Err(if truthy(&r["data"]) { text(&r["data"]) } else { "LACT said no".into() })
}
fn first_gpu() -> Result<Value, String> {
    let d = lact("list_devices", None)?;
    let d = d.get(0).filter(|d| !d.is_null()).ok_or("LACT found no graphics card")?;
    Ok(if d.is_object() { d["id"].clone() } else { d.clone() })
}

/// A curve as LACT keeps it ({"40": 0.2}) → °C and %, coolest first.
fn curve_of(v: &Value, always_share: bool) -> Curve {
    let mut c: Curve = v.as_object().into_iter().flatten().filter_map(|(t, s)| {
        let s = number(s)?;
        Some((t.trim().parse().ok()?, py_round(if always_share || s <= 1.0 { s * 100.0 } else { s })))
    }).collect();
    c.sort();
    c
}
fn curve_text(c: &[(i64, i64)]) -> String { c.iter().map(|(t, s)| format!("{t}:{s}")).collect::<Vec<_>>().join(",") }
fn parse_curve(t: &str) -> Result<Curve, String> {
    let mut c: Curve = Vec::new();
    let n = |s: &str| Some(s.trim()).filter(|s| digits(s) && s.len() <= 3).and_then(|s| s.parse::<i64>().ok());
    for p in t.split(',') {
        let (t, s) = p.split_once(':').and_then(|(t, s)| Some((n(t)?, n(s)?))).ok_or("a fan curve: points like 40:30,60:45,80:80 (°C:%)")?;
        if !(20..=110).contains(&t) || s > 100 { return Err("temperatures 20–110 °C, speeds 0–100%".into()); }
        match c.iter_mut().find(|x| x.0 == t) { Some(x) => x.1 = s, None => c.push((t, s)) }
    }
    if c.len() < 2 { return Err("at least two points".into()); }
    let mut s = c.clone();
    s.sort();
    if s.windows(2).any(|w| w[1].1 < w[0].1) { return Err("the fan must not slow down as it gets hotter".into()); }
    Ok(c)
}

/// Without LACT: power and fan from the card's own sensors, or nvidia-smi. [power, its limit, fan %, fan rpm]
fn sensors() -> [Value; 4] {
    let mut r = [Value::Null, Value::Null, Value::Null, Value::Null];
    let read = |p: PathBuf| files::read(p).filter(|t| digits(t)).and_then(|t| t.parse::<f64>().ok());
    for h in starting("/sys/class/drm", "card").into_iter().flat_map(|c| starting(c.join("device/hwmon"), "hwmon")) {
        if let Some(p) = read(h.join("power1_average")).or_else(|| read(h.join("power1_input"))) { r[0] = py_round(p / 1e6).into(); }
        if let Some(c) = read(h.join("power1_cap")) { r[1] = py_round(c / 1e6).into(); }
        if let Some(f) = read(h.join("fan1_input")) { r[3] = (f as i64).into(); }
        let max = read(h.join("pwm1_max")).unwrap_or(255.0);
        if let Some(p) = read(h.join("pwm1")).filter(|_| max > 0.0) { r[2] = py_round(100.0 * p / max).into(); }
    }
    if r[0].is_null() {
        if let Ok(d) = run::run(&["nvidia-smi", "--query-gpu=power.draw,power.limit,fan.speed", "--format=csv,noheader,nounits"], 4.0) {
            let f: Vec<&str> = d.out.lines().next().unwrap_or("").split(',').map(str::trim).collect();
            let num = |x: &str| Some(x).filter(|x| x.bytes().all(|b| b.is_ascii_digit() || b == b'.')).and_then(|x| x.parse::<f64>().ok()).map(py_round);
            if d.ok() && f.len() >= 3 { for i in 0..3 { r[i] = num(f[i]).into(); } }
        }
    }
    r
}

fn status() -> Value {
    let on = sock().exists();
    let [power, power_max, fan_pct, fan_rpm] = sensors();
    let mut o = json!({"lact": on, "installed": run::which("lact").is_some(), "power": power, "powerMax": power_max, "fanPct": fan_pct, "fanRpm": fan_rpm,
        "fps": crate::stats::fps(), "fanMode": "auto", "curve": USUAL, "powerCap": null, "powerMin": null, "powerDefault": null, "undervolt": null,
        "canUndervolt": false, "profile": "balanced", "canFan": false, "canPower": false});
    if !on { return o; }
    let asked = first_gpu().and_then(|id| Ok((lact("device_stats", Some(json!({"id": id})))?, lact("get_gpu_config", Some(json!({"id": id})))?)));
    let (st, cfg) = match asked { Ok(x) => x, Err(e) => { o["error"] = e.into(); return o; } };
    let (pw, fan) = (&st["power"], &st["fan"]);
    if let Some(p) = [&pw["average"], &pw["current"]].into_iter().find(|v| truthy(v)).and_then(number) { o["power"] = py_round(p).into(); }
    o["powerCap"] = pw["cap_current"].clone();
    if truthy(&pw["cap_max"]) { o["powerMax"] = pw["cap_max"].clone(); }
    o["powerMin"] = pw["cap_min"].clone();
    o["powerDefault"] = pw["cap_default"].clone();
    o["canPower"] = truthy(&pw["cap_max"]).into();
    if truthy(&fan["speed_current"]) { o["fanRpm"] = fan["speed_current"].clone(); }
    if let Some(p) = number(&fan["pwm_current"]) { o["fanPct"] = py_round(100.0 * p / 255.0).into(); }
    o["canFan"] = (!fan["speed_max"].is_null() || !fan["pwm_current"].is_null() || fan.get("control_enabled").is_some()).into();
    if truthy(&cfg["fan_control_enabled"]) {
        let c = &cfg["fan_control_settings"]["curve"];
        o["fanMode"] = if curve_of(c, true) == QUIET { "quiet" } else { "curve" }.into();
        if truthy(c) { o["curve"] = curve_text(&curve_of(c, false)).into(); }
    }
    let off = &cfg["voltage_offset"];
    o["undervolt"] = off.clone();
    o["canUndervolt"] = (!off.is_null() || st["clockspeed"].get("voltage_offset").is_some()).into();
    let num = |v: &Value| number(v).filter(|n| *n != 0.0);
    if let (Some(cap), Some(d)) = (num(&o["powerCap"]), num(&o["powerDefault"])) {
        let most = num(&o["powerMax"]).is_some_and(|m| cap >= m * 0.98 && m > d);
        o["profile"] = if cap <= d * 0.85 { "quiet" } else if most { "max" } else { "balanced" }.into();
    }
    o
}

/// Turns LACT on the first time (your password once).
fn ensure_on() -> Result<(), String> {
    if sock().exists() { return Ok(()); }
    let said = run::run(&["pkexec", "systemctl", "enable", "--now", "lactd.service"], 120.0).map(|d| d.err).unwrap_or_else(|e| e.to_string());
    for _ in 0..20 {
        if sock().exists() { return Ok(()); }
        std::thread::sleep(Duration::from_millis(500));
    }
    let said = said.trim();
    let end: String = said.chars().skip(said.chars().count().saturating_sub(120)).collect();
    Err(format!("LACT couldn't be turned on{}{end}", if end.is_empty() { "" } else { ": " }))
}
/// The card's settings, changed and confirmed.
fn change(edit: impl FnOnce(&mut Map<String, Value>)) -> Result<Value, String> {
    ensure_on()?;
    let id = first_gpu()?;
    let mut cfg = lact("get_gpu_config", Some(json!({"id": id})))?.as_object().cloned().unwrap_or_default();
    edit(&mut cfg);
    lact("set_gpu_config", Some(json!({"id": id, "config": cfg})))?;
    lact("confirm_pending_config", Some(json!({"command": "confirm"})))?;
    Ok(json!({"ok": true}))
}
fn set_curve(c: &[(i64, i64)]) -> Result<Value, String> {
    let curve: Map<String, Value> = c.iter().map(|(t, s)| (t.to_string(), json!(round_to(*s as f64 / 100.0, 2)))).collect();
    change(|cfg| {
        let mut fs = cfg.get("fan_control_settings").and_then(Value::as_object).cloned().unwrap_or_default();
        fs.insert("mode".into(), "curve".into());
        fs.insert("curve".into(), curve.into());
        fs.entry("temperature_key").or_insert("edge".into());
        fs.entry("interval_ms").or_insert(500.into());
        cfg.insert("fan_control_enabled".into(), true.into());
        cfg.insert("fan_control_settings".into(), fs.into());
    })
}
fn set_power(w: f64) -> Result<Value, String> { change(|c| { c.insert("power_cap".into(), json!(w)); }) }
fn set_profile(p: &str) -> Result<Value, String> {
    let st = status();
    let get = |k: &str| number(&st[k]).filter(|n| *n != 0.0);
    let d = get("powerDefault").ok_or("this card doesn't let LACT change its power limit")?;
    set_power(match p { "quiet" => (py_round(d * 0.8) as f64).max(get("powerMin").unwrap_or(0.0)), "max" => get("powerMax").unwrap_or(d), _ => d })
}
fn reset() -> Result<Value, String> {
    ensure_on()?;
    let id = first_gpu()?;
    if lact("reset_config", Some(json!({"id": id}))).is_err() { lact("set_gpu_config", Some(json!({"id": id, "config": {}})))?; }
    let _ = lact("confirm_pending_config", Some(json!({"command": "confirm"})));
    Ok(json!({"ok": true}))
}

pub fn run(a: &[String]) -> i32 {
    let whole = |s: &str, most: usize| Some(s).filter(|s| digits(s) && s.len() <= most).and_then(|s| s.parse::<i64>().ok());
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["status"] => Ok(status()),
        ["fan", "auto", ..] => change(|c| { c.insert("fan_control_enabled".into(), false.into()); }),
        ["fan", "quiet", ..] => set_curve(&QUIET),
        ["fan", "curve", c] => parse_curve(c).and_then(|c| set_curve(&c)),
        ["power", w] if whole(w, 4).is_some() => set_power(whole(w, 4).unwrap_or(0) as f64),
        ["undervolt", mv] if whole(mv.strip_prefix('-').unwrap_or(mv), 3).is_some() => {
            let mv: i64 = mv.parse().unwrap_or(0);
            if (-300..=0).contains(&mv) { change(|c| { c.insert("voltage_offset".into(), mv.into()); }) } else { Err("undervolt: 0 to -300 mV".into()) }
        }
        ["profile", p @ ("quiet" | "balanced" | "max")] => set_profile(p),
        ["reset"] => reset(),
        _ => { eprintln!("{}", USAGE.trim()); return 2; }
    };
    match r { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {e}"); 1 } }
}
