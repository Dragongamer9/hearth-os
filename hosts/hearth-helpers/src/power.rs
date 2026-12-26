//! hearth-power: the power mode and power limit. Each has several ways to be set; the first one this PC has is used and named
//! ("via"). While Handheld Daemon has a power plugin the limit is its alone: nothing else may write it (two writers fight).

use crate::common::{files, json::dumps, py_round, run, value::*};
use crate::{hhd, out};
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, String>;
const PP: [(&str, &str); 2] = [("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles"), ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles")];
const SOM: &str = "com.steampowered.SteamOSManager1";
const SOM_PATH: &str = "/com/steampowered/SteamOSManager1";
const PROFILE: &str = "com.steampowered.SteamOSManager1.PerformanceProfile1";
const LIMIT: &str = "com.steampowered.SteamOSManager1.TdpLimit1";
const PS: &str = "org.shadowblip.PowerStation";
const PS_IFACE: &str = "org.shadowblip.GPU.Card.TDP";
const ADMIN: &str = "/usr/libexec/nimbus/hearth-admin";
const MODES: [&str; 3] = ["power-saver", "balanced", "performance"];
const SEAT: &str = "Player 1 chooses this PC's power mode and power limit";

fn ours(theirs: &Value) -> Option<&'static str> {
    match theirs.as_str()? { "low-power" | "quiet" | "power-saver" => Some("power-saver"), "balanced" => Some("balanced"), "performance" => Some("performance"), _ => None }
}

fn busctl(bus: &str, args: &[&str], seconds: f64) -> Res<String> {
    if run::which("busctl").is_none() { return Err("busctl is missing".into()); }
    let b = format!("--{bus}");
    let d = run::run(&[&["busctl", &b], args].concat(), seconds).map_err(|e| e.to_string())?;
    if d.ok() { return Ok(d.out); }
    Err(if d.err.is_empty() { &d.out } else { &d.err }.trim().lines().last().unwrap_or("busctl failed").to_string())
}
fn get(bus: &str, svc: &str, path: &str, iface: &str, name: &str) -> Res<Value> {
    let t = busctl(bus, &["--json=short", "get-property", svc, path, iface, name], 6.0)?;
    serde_json::from_str::<Value>(&t).ok().and_then(|v| v.get("data").cloned()).ok_or_else(|| format!("{name}: an unexpected answer"))
}
fn whole(v: &Value) -> Res<i64> { number(v).map(|n| n as i64).ok_or_else(|| "not a number".into()) }

/// What's asked once a run: which names are on each bus, and whether Handheld Daemon runs (it can take seconds).
#[derive(Default)]
struct Pc { user: OnceCell<Option<Vec<String>>>, system: OnceCell<Option<Vec<String>>>, hhd: OnceCell<bool> }
impl Pc {
    /// Does someone hold this name now? Asking one nobody holds makes D-Bus start its service, and the call then waits for that:
    /// names that aren't running are skipped. True when it can't be told.
    fn running(&self, bus: &str, name: &str) -> bool {
        let names = if bus == "user" { &self.user } else { &self.system }.get_or_init(|| {
            busctl(bus, &["--acquired", "--no-legend", "list"], 4.0).ok().map(|o| o.lines().filter_map(|l| l.split_whitespace().next().map(String::from)).collect())
        });
        names.as_ref().map_or(true, |n| n.iter().any(|x| x == name))
    }
    fn hhd(&self) -> bool { *self.hhd.get_or_init(hhd::available) }
    fn hhd_tdp(&self) -> Option<hhd::Tdp> { if self.hhd() { hhd::state(false).ok().map(|s| hhd::tdp_info(&s, &Value::Null)) } else { None } }
    fn som(&self) -> bool { self.running("user", SOM) }
}

fn state_file() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| files::home().join(".local/state")).join("nimbus/tdp")
}
fn remember(w: i64) {
    let _ = std::fs::create_dir_all(state_file().parent().unwrap_or(Path::new("/")));
    let _ = std::fs::write(state_file(), format!("{w}\n"));
}
fn remembered() -> Option<i64> { files::read(state_file())?.parse().ok() }

// ---------------------------------------------------------------------- power mode
struct Mode { v: Value, via: &'static str, raw: Vec<Value> }
fn mode(active: Value, available: Value, via: &'static str) -> Mode { Mode { v: json!({"supported": true, "active": active, "available": available, "via": via}), via, raw: Vec::new() } }

fn som_mode(pc: &Pc) -> Res<Mode> {
    if !pc.som() { return Err("SteamOS Manager is not running".into()); }
    let active = get("user", SOM, SOM_PATH, PROFILE, "PerformanceProfile")?;
    let raw = get("user", SOM, SOM_PATH, PROFILE, "AvailablePerformanceProfiles")?.as_array().cloned().ok_or("an unexpected answer")?;
    let have: Vec<&str> = MODES.into_iter().filter(|m| raw.iter().any(|r| ours(r) == Some(m))).collect();
    if have.is_empty() { return Err("no modes".into()); }
    let mut m = mode(ours(&active).map(Value::from).unwrap_or(active.clone()), json!(have), "steamos-manager");
    m.v["raw"] = raw.clone().into();
    m.v["rawActive"] = active;
    m.raw = raw;
    Ok(m)
}
fn profiles(svc: &str, path: &str) -> Res<Mode> {
    let active = get("system", svc, path, svc, "ActiveProfile")?;
    let list = get("system", svc, path, svc, "Profiles")?;
    let p: Vec<Value> = list.as_array().ok_or("an unexpected answer")?.iter().map(|p| p["Profile"].get("data").cloned().ok_or("an unexpected answer")).collect::<Result<_, _>>()?;
    let have: Vec<Value> = MODES.into_iter().map(Value::from).filter(|m| p.contains(m)).collect();
    Ok(mode(active, if have.is_empty() { p } else { have }.into(), "power-profiles"))
}
fn mode_status(pc: &Pc) -> Mode {
    // SteamOS Manager first: where it runs it owns the power profile, and a change made anywhere else is undone.
    if let Ok(m) = som_mode(pc) { return m; }
    if let Some(m) = PP.iter().filter(|p| pc.running("system", p.0)).find_map(|p| profiles(p.0, p.1).ok()) { return m; }
    if run::which("powerprofilesctl").is_some() && PP.iter().any(|p| pc.running("system", p.0)) {
        if let Some(a) = run::run(&["powerprofilesctl", "get"], 5.0).ok().map(|d| d.out.trim().to_string()).filter(|a| !a.is_empty()) { return mode(a.into(), json!(MODES), "powerprofilesctl"); }
    }
    if pc.hhd() {
        let i = hhd::state(false).and_then(|s| Ok(hhd::tdp_info(&s, &hhd::settings()?)));
        if let Some(i) = i.ok().filter(|i| i.driver.is_some()) {
            let have: Vec<&str> = hhd::MODES.iter().filter(|m| m.1.iter().any(|x| i.modes.iter().any(|y| x == y))).map(|m| m.0).collect();
            return mode(hhd::hearth_mode(&i.mode).unwrap_or("balanced").into(), if have.is_empty() { json!(MODES) } else { json!(have) }, "hhd");
        }
    }
    Mode { v: json!({"supported": false, "active": "balanced", "available": [], "via": null}), via: "", raw: Vec::new() }
}
fn set_mode(pc: &Pc, name: &str) -> Res<()> {
    if !MODES.contains(&name) { return Err(format!("unknown power mode {name}")); }
    let st = mode_status(pc);
    match st.via {
        "power-profiles" => {
            let mut first = None;
            for (svc, path) in PP.iter().filter(|p| pc.running("system", p.0)) {
                match busctl("system", &["set-property", svc, path, svc, "ActiveProfile", "s", name], 6.0) { Ok(_) => return Ok(()), Err(e) => { first.get_or_insert(e); } }
            }
            Err(first.unwrap_or_else(|| "the power-profiles service stopped".into()))
        }
        "powerprofilesctl" => {
            let d = run::run(&["powerprofilesctl", "set", name], 10.0).map_err(|e| e.to_string())?;
            if d.ok() { Ok(()) } else { Err(Some(d.err.trim()).filter(|e| !e.is_empty()).unwrap_or("powerprofilesctl failed").into()) }
        }
        "steamos-manager" => {
            let raw = st.raw.iter().find(|r| ours(r) == Some(name)).and_then(Value::as_str).ok_or_else(|| format!("this device has no {name} mode"))?;
            busctl("user", &["set-property", SOM, SOM_PATH, PROFILE, "PerformanceProfile", "s", raw], 6.0).map(|_| ())
        }
        "hhd" => hhd::set_mode(name),
        _ => Err("power modes aren't available on this device".into()),
    }
}

// ---------------------------------------------------------------------- power limit
fn ps_card(pc: &Pc) -> Res<String> {
    if !pc.running("system", PS) { return Err("PowerStation is not running".into()); }
    let t = busctl("system", &["--list", "tree", PS], 4.0)?;
    t.lines().map(str::trim).filter(|p| p.starts_with("/org/shadowblip/Performance/GPU/card") && p.rsplit("card").next().is_some_and(crate::common::digits))
        .find(|p| get("system", PS, p, PS_IFACE, "TDP").is_ok()).map(String::from).ok_or_else(|| "no PowerStation GPU".into())
}
/// hearth-admin's read-only answer: how this device's limit can be set.
fn admin_info() -> Value {
    if !Path::new(ADMIN).exists() { return json!({}); }
    run::run(&[ADMIN, "tdp-info"], 10.0).ok().and_then(|d| serde_json::from_str(d.out.trim().lines().last()?).ok()).unwrap_or(json!({}))
}
fn admin_set(w: &str) -> Res<()> {
    if !Path::new(ADMIN).exists() { return Err("hearth-admin is missing".into()); }
    let d = run::run(&["pkexec", ADMIN, "tdp", w], 30.0).map_err(|e| e.to_string())?;
    if let Some(e) = d.out.lines().find_map(|l| l.strip_prefix("error: ")) { return Err(e.into()); }
    if d.ok() { Ok(()) } else { Err(d.err.trim().lines().last().unwrap_or("hearth-admin failed").into()) }
}

struct Limit { v: Value, via: String, min: i64, max: i64 }
fn limit(w: i64, min: i64, max: i64, via: &str) -> Limit { Limit { v: json!({"supported": true, "watts": w, "min": min, "max": max, "via": via}), via: via.into(), min, max } }
/// The limit to show, inside the range: a remembered one can be another device's.
fn shown(w: Option<i64>, min: i64, max: i64) -> i64 { w.filter(|w| *w != 0).unwrap_or(15).min(max).max(min) }

fn som_limit(pc: &Pc) -> Res<Limit> {
    if !pc.som() { return Err("SteamOS Manager is not running".into()); }
    let ask = |n| get("user", SOM, SOM_PATH, LIMIT, n);
    let (w, lo, hi) = (ask("TdpLimit")?, ask("TdpLimitMin")?, ask("TdpLimitMax")?);
    if !truthy(&hi) { return Err("no range".into()); }
    Ok(limit(whole(&w)?, if truthy(&lo) { whole(&lo)? } else { 3 }, whole(&hi)?, "steamos-manager"))
}
fn tdp_status(pc: &Pc) -> Res<Limit> {
    if let Ok(l) = som_limit(pc) { return Ok(l); }
    let some = |v: &Value| number(v).map(|n| n as i64).filter(|n| *n != 0);
    if let Some(h) = pc.hhd_tdp() {
        if h.enabled {
            let (lo, hi) = (some(&h.min).unwrap_or(3), whole(&h.max)?);
            let mut l = limit(shown(h.watts.filter(|w| *w != 0).or_else(remembered).or(some(&h.default)), lo, hi), lo, hi, "hhd");
            l.v["mode"] = h.mode;
            return Ok(l);
        }
        // It has a power plugin but its limit isn't on (or not ready yet): left to it.
        if h.driver.is_some() { return Ok(Limit { v: json!({"supported": false, "via": "hhd", "reason": "Handheld Daemon manages the power limit on this device"}), via: "hhd".into(), min: 0, max: 0 }); }
    }
    let info = admin_info();
    let method = info["method"].as_str().unwrap_or("").to_string();
    let direct = || -> Res<Limit> {
        let (lo, hi) = (whole(&info["min"])?, whole(&info["max"])?);
        Ok(limit(shown(some(&info["watts"]).or_else(remembered).or(some(&info["default"])), lo, hi), lo, hi, &format!("hearth:{method}")))
    };
    // ASUS handhelds with the firmware driver: set directly (PowerStation's older way fails on them without saying so).
    if method == "firmware" { return direct(); }
    if let Some(w) = ps_card(pc).and_then(|c| get("system", PS, &c, PS_IFACE, "TDP")).ok().and_then(|w| number(&w)) { return Ok(limit(py_round(w), 5, 30, "powerstation")); }
    if !method.is_empty() { return direct(); }
    Ok(Limit { v: json!({"supported": false, "via": null}), via: String::new(), min: 0, max: 0 })
}

fn som_set(w: i64) -> Res<()> {
    // It only applies in SteamOS Manager's "custom" profile (like Steam's Quick Access).
    let have = get("user", SOM, SOM_PATH, PROFILE, "AvailablePerformanceProfiles")?;
    if have.as_array().is_some_and(|a| a.iter().any(|x| x == "custom")) && get("user", SOM, SOM_PATH, PROFILE, "PerformanceProfile")? != "custom" {
        busctl("user", &["set-property", SOM, SOM_PATH, PROFILE, "PerformanceProfile", "s", "custom"], 6.0)?;
    }
    som_pass_on(w)
}
fn som_pass_on(w: i64) -> Res<()> { busctl("user", &["set-property", SOM, SOM_PATH, LIMIT, "TdpLimit", "u", &w.to_string()], 6.0).map(|_| ()) }
fn ps_set(pc: &Pc, w: i64) -> Res<()> {
    let card = ps_card(pc)?;
    busctl("system", &["set-property", PS, &card, PS_IFACE, "TDP", "d", &w.to_string()], 6.0)?;
    // It accepts a value even when it couldn't apply it: checked that it really changed.
    let got = number(&get("system", PS, &card, PS_IFACE, "TDP")?).map(py_round).ok_or("not a number")?;
    if (got - w).abs() > 1 { return Err(format!("kept {got} W")); }
    Ok(())
}
/// Each way in turn, until one takes; the watts it's set to.
fn set_tdp(pc: &Pc, watts: f64) -> Res<i64> {
    let st = tdp_status(pc)?;
    if st.v["supported"] != true { return Err("this device's power limit can't be changed here".into()); }
    let w = py_round(watts).min(st.max).max(st.min);
    let near = |got: Option<i64>| got.is_some_and(|g| (g - w).abs() <= 1);
    let watts = |g: Option<i64>| g.map(|g| g.to_string()).unwrap_or_else(|| "None".into());
    let mut errors = Vec::new();
    let took = |w| { remember(w); Ok(w) };
    let couldnt = |e: Vec<String>| Err(format!("couldn't set the power limit ({})", e.join("; ")));
    if st.via == "steamos-manager" {
        match som_set(w).and_then(|_| whole(&get("user", SOM, SOM_PATH, LIMIT, "TdpLimit")?)) {
            Ok(g) if g == w => return took(w),
            Ok(_) => errors.push("SteamOS Manager kept the old limit".to_string()),
            Err(e) => errors.push(format!("SteamOS Manager: {e}")),
        }
    }
    if st.via == "hhd" {
        // SteamOS Manager first, where it runs (it passes a new limit on, the way Steam sets it), then its own event. Nothing else:
        // that would fight it (it puts its own back).
        if pc.som() && busctl("user", &["introspect", SOM, SOM_PATH, LIMIT], 4.0).is_ok() {
            match som_pass_on(w).and_then(|_| hhd::state(true)).map(|s| hhd::tdp_info(&s, &Value::Null).watts) {
                Ok(g) if near(g) => return took(w),
                Ok(g) => errors.push(format!("SteamOS Manager passed it on, but Handheld Daemon has {} W", watts(g))),
                Err(e) => errors.push(format!("SteamOS Manager: {e}")),
            }
        }
        match hhd::set_tdp(w) {
            Ok(g) if g.is_none() || near(g) => return took(w),
            Ok(g) => errors.push(format!("Handheld Daemon kept {} W", watts(g))),
            Err(e) => errors.push(format!("Handheld Daemon: {e}")),
        }
        return couldnt(errors);
    }
    match if st.via == "hearth:firmware" { Err("skipped (set directly instead)".into()) } else { ps_set(pc, w) } { Ok(()) => return took(w), Err(e) => errors.push(format!("PowerStation: {e}")) }
    match admin_set(&w.to_string()) { Ok(()) => return took(w), Err(e) => errors.push(e) }
    couldnt(errors)
}

fn act(a: &[&str]) -> Res<Option<Value>> {
    let pc = Pc::default();
    // Several players on one PC: the mode and limit are the whole PC's, so they're player 1's.
    let seat = !std::env::var("HEARTH_SEAT").unwrap_or_default().is_empty();
    Ok(Some(match a {
        ["mode" | "tdp", _] if seat => return Err(SEAT.into()),
        [] | ["status", ..] if seat => json!({"mode": {"supported": false, "active": "balanced", "available": [], "via": null}, "tdp": {"supported": false, "via": null, "reason": SEAT}}),
        ["restore", ..] if seat => json!({"tdp": null, "skipped": SEAT}),
        [] | ["status", ..] => json!({"mode": mode_status(&pc).v, "tdp": tdp_status(&pc)?.v}),
        ["mode", m] => { set_mode(&pc, m)?; json!({"mode": mode_status(&pc).v}) }
        ["tdp", w] => {
            let n = w.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("could not convert string to float: {}", repr(w)))?;
            set_tdp(&pc, n)?;
            json!({"tdp": tdp_status(&pc)?.v})
        }
        ["restore", ..] => match remembered().filter(|w| *w != 0) {
            Some(_) if pc.hhd_tdp().is_some_and(|t| t.enabled || t.driver.is_some()) => json!({"tdp": null, "skipped": "Handheld Daemon keeps its own power limit"}),
            Some(w) => json!({"tdp": {"watts": set_tdp(&pc, w as f64)?}}),
            None => json!({"tdp": null}),
        },
        _ => return Ok(None),
    }))
}

pub fn run(a: &[String]) -> i32 {
    match act(&a.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(Some(v)) => { out!("{}", dumps(&v)); 0 }
        Ok(None) => { out!("usage: hearth-power status | mode power-saver|balanced|performance | tdp WATTS | restore"); 2 }
        Err(e) => { out!("error: {e}"); 1 }
    }
}
