//! hearth-powerset: Settings › Power's lid, what keeps the PC awake, whether it can hibernate, and the batteries. Only reads.

use crate::common::{digits, files, json::dumps, py_round, round_to, run, starting, value::truthy};
use crate::out;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const USAGE: &str = include_str!("powerset.txt");
const LID: [&str; 3] = ["HandleLidSwitch", "HandleLidSwitchExternalPower", "HandleLidSwitchDocked"];
const LOGIN: [&str; 3] = ["org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager"];
const OURS: &str = "60-hearth-lid.conf";

fn dir(var: &str, usual: &str) -> PathBuf { std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| usual.into()) }
fn sys() -> PathBuf { dir("HEARTH_POWERSET_SYS", "/sys") }
fn proc() -> PathBuf { dir("HEARTH_POWERSET_PROC", "/proc") }
fn read(p: impl AsRef<Path>) -> String { files::read(p).unwrap_or_default() }
/// What it printed when it went well.
fn ask(cmd: &[&str]) -> Option<String> { run::run(cmd, 10.0).ok().filter(|d| d.ok()).map(|d| d.out) }
fn busctl(args: &[&str]) -> Option<String> { run::which("busctl")?; ask(&[&["busctl"], args].concat()) }
fn name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }

/// What logind does with the lid: its files in the order it reads them (later wins; /etc's file of the same name wins).
fn lid() -> Value {
    let etc = dir("HEARTH_POWERSET_ETC", "/etc");
    let mut drops: std::collections::BTreeMap<String, PathBuf> = Default::default();
    for d in [PathBuf::from("/usr/lib/systemd/logind.conf.d"), "/usr/local/lib/systemd/logind.conf.d".into(), etc.join("systemd/logind.conf.d")] {
        for f in starting(d, "") { let n = name(&f); if n.ends_with(".conf") && !n.starts_with('.') { drops.insert(n, f); } }
    }
    let mut vals: [Option<(String, String)>; 3] = Default::default();   // value, the file it's from
    for f in std::iter::once(etc.join("systemd/logind.conf")).chain(drops.into_values()) {
        let t = read(&f);
        let mut sec = "";
        for l in t.lines().map(str::trim) {
            if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { sec = s; continue; }
            let Some((k, v)) = l.split_once('=').filter(|_| sec == "Login" && !l.starts_with(['#', ';'])) else { continue };
            if let Some(i) = LID.iter().position(|x| *x == k.trim()) { vals[i] = Some((v.trim().into(), name(&f))); }
        }
    }
    let get = |i: usize| vals[i].as_ref().map(|v| v.0.clone());
    let battery = get(0).unwrap_or_else(|| "suspend".into());
    let mut others: Vec<&String> = vals.iter().flatten().map(|v| &v.1).filter(|f| !f.ends_with(OURS)).collect();
    others.sort();
    others.dedup();
    json!({"battery": battery, "ac": get(1).unwrap_or_else(|| battery.clone()), "docked": get(2).unwrap_or_else(|| "ignore".into()),
           "hearths": others.is_empty(), "setBy": others, "present": has_lid()})
}
fn has_lid() -> bool {
    !starting(proc().join("acpi/button/lid"), "").is_empty() || starting(sys().join("class/input"), "input").iter().any(|p| read(p.join("name")).to_lowercase().contains("lid"))
}

/// The programs keeping the PC awake, without the system's own.
fn inhibitors() -> Vec<Value> {
    let said = busctl(&[&["--json=short", "call"], &LOGIN[..], &["ListInhibitors"]].concat());
    let Some(js) = said.and_then(|o| serde_json::from_str::<Value>(&o).ok()) else { return Vec::new() };
    js["data"][0].as_array().into_iter().flatten().filter_map(|r| {
        let r = r.as_array().filter(|r| r.len() >= 6)?;
        let kinds: Vec<&str> = r[0].as_str()?.split(':').filter(|w| ["sleep", "idle", "shutdown"].contains(w)).collect();
        if kinds.is_empty() || ["ModemManager", "NetworkManager", "UPower", "Unattended Upgrades Shutdown"].iter().any(|n| r[1] == *n) { return None; }
        let app = r[5].as_i64().map(|p| read(proc().join(p.to_string()).join("comm"))).unwrap_or_default();
        Some(json!({"what": kinds, "who": r[1], "why": r[2], "mode": r[3], "pid": r[5], "uid": r[4], "app": if app.is_empty() { r[1].clone() } else { app.into() }}))
    }).collect()
}

/// "yes", "no", "na", or nothing when logind doesn't say.
fn logind_can(what: &str) -> String {
    busctl(&[&["call"], &LOGIN[..], &[what]].concat()).and_then(|o| o.split('"').nth(1).map(String::from)).unwrap_or_default()
}
fn or_no_answer(c: &str) -> &str { if c.is_empty() { "no answer" } else { c } }

/// Offered only when all of it holds; a PC that can't is told why.
fn hibernate() -> Value {
    let mem = read(proc().join("meminfo"));
    let kb = |n: &str| mem.lines().filter_map(|l| { let mut f = l.split_whitespace(); Some((f.next()?.trim_end_matches(':'), f.next()?)) })
        .filter(|f| f.0 == n && digits(f.1)).last().and_then(|f| f.1.parse::<i64>().ok()).unwrap_or(0) * 1024;
    // Swap on a drive: zram can't hold a hibernation.
    let swaps: Vec<(i64, i64)> = read(proc().join("swaps")).lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 4 || f[0].starts_with("/dev/zram") { return None; }
        let n = |s: &str| Some(s).filter(|s| digits(s)).and_then(|s| s.parse::<i64>().ok()).map(|k| k * 1024);
        Some((n(f[2])?, n(f[3])?))
    }).collect();
    let used = (kb("MemTotal") - kb("MemAvailable")).max(0) + swaps.iter().map(|s| s.1).sum::<i64>();
    let swap = swaps.iter().map(|s| s.0).sum::<i64>();
    let locked = read(sys().join("kernel/security/lockdown"));
    let why: String = if !read(sys().join("power/state")).split_whitespace().any(|w| w == "disk") { "This PC's firmware or kernel doesn't offer hibernation".into() }
        else if locked.contains("[integrity]") || locked.contains("[confidentiality]") { "Secure Boot locks hibernation away on this PC (the kernel is in lockdown)".into() }
        else if swap == 0 { "Hibernating needs a swap file on the drive the size of your memory (Settings › Memory can make one)".into() }
        else if (swap as f64) < used as f64 * 1.1 { "The swap file on the drive is too small for what is in memory now".into() }
        else {
            let c = logind_can("CanHibernate");
            if c == "yes" { String::new() } else { format!("The system says this PC can't hibernate right now ({})", or_no_answer(&c)) }
        };
    json!({"can": why.is_empty(), "why": why, "proven": Path::new("/var/lib/hearth/hibernate-proven").exists(), "swap": swap, "needed": used, "memory": kb("MemTotal")})
}
/// Hybrid sleep: only where Hibernate is offered, the PC can also sleep, and logind agrees.
fn hybrid(hib: &Value) -> Value {
    let state = read(sys().join("power/state"));
    let why: String = if hib["can"] != true { "Hybrid sleep needs Hibernate to work on this PC".into() }
        else if !state.split_whitespace().any(|w| w == "mem" || w == "freeze") { "This PC can't sleep, so it can't use hybrid sleep".into() }
        else {
            let c = logind_can("CanHybridSleep");
            if c == "yes" { String::new() } else { format!("The system says this PC can't use hybrid sleep right now ({})", or_no_answer(&c)) }
        };
    json!({"can": why.is_empty(), "why": why})
}

fn is_battery(p: &str) -> bool {
    p.strip_prefix("/org/freedesktop/UPower/devices/").is_some_and(|n| (1..=80).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}
/// The number a value starts with ("87%", "45.2 Wh").
fn num(v: &str) -> Option<f64> { let v = v.trim_start(); v[..v.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count()].parse().ok() }

fn batteries() -> Vec<Value> {
    if run::which("upower").is_none() { return Vec::new(); }
    let all = ask(&["upower", "-e"]).unwrap_or_default();
    all.lines().map(str::trim).filter(|p| p.contains("battery_") && is_battery(p)).filter_map(|p| {
        let t = ask(&["upower", "-i", p])?;
        let get = |k: &str| t.lines().filter_map(|l| l.split_once(':')).filter(|l| l.0.trim() == k).last().map(|l| l.1.trim());
        if get("power supply").unwrap_or("yes") != "yes" || get("present").unwrap_or("yes") != "yes" { return None; }
        let (full, design) = (get("energy-full").and_then(num), get("energy-full-design").and_then(num));
        let name = p.rsplit_once("battery_")?.1;
        let mut cycles = get("charge-cycles").unwrap_or("").to_string();
        if !digits(&cycles) && !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric()) { cycles = read(sys().join("class/power_supply").join(name).join("cycle_count")); }
        let cycles = Some(cycles).filter(|c| digits(c)).and_then(|c| c.parse::<i64>().ok()).filter(|c| *c > 0);
        let health = full.zip(design).filter(|(f, d)| *f != 0.0 && *d != 0.0).map(|(f, d)| py_round(100.0 * f / d));
        let text = |k: &str| get(k).unwrap_or("");
        Some(json!({"path": p, "name": name, "vendor": text("vendor"), "model": text("model"), "technology": text("technology"), "state": text("state"),
                    "percentage": get("percentage").and_then(num), "energyFull": full, "energyDesign": design, "energyRate": get("energy-rate").and_then(num),
                    "cycles": cycles, "health": health}))
    }).collect()
}

fn history(path: &str, kind: &str, hours: &str) -> Result<Value, &'static str> {
    if !is_battery(path) { return Err("not a battery"); }
    if kind != "charge" && kind != "rate" { return Err("charge or rate"); }
    let hours = hours.trim().parse::<i64>().ok().filter(|h| (1..=168).contains(h)).ok_or("1 to 168 hours")?;
    if run::which("busctl").is_none() { return Err("busctl isn't on this system"); }
    let o = busctl(&["--json=short", "call", "org.freedesktop.UPower", path, "org.freedesktop.UPower.Device", "GetHistory", "suu", kind, &(hours * 3600).to_string(), "240"])
        .ok_or("UPower has no history for this battery")?;
    let js: Value = serde_json::from_str(&o).unwrap_or_default();
    let mut p: Vec<(i64, f64, i64)> = js["data"][0].as_array().into_iter().flatten().filter_map(Value::as_array).filter(|r| r.len() >= 3 && truthy(&r[0]))
        .filter_map(|r| Some((r[0].as_f64()? as i64, round_to(r[1].as_f64()?, 2), r[2].as_f64()? as i64))).collect();
    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(json!({"points": p}))
}

fn status() -> Value {
    let (lid, inhibitors, hib) = (lid(), inhibitors(), hibernate());
    let hyb = hybrid(&hib);
    let mut r = json!({"lid": lid, "inhibitors": inhibitors, "hibernate": hib, "hybrid": hyb, "batteries": batteries()});
    // Hearth's own checks only (HEARTH_CHECKS=1): a stand-in answer for the pictures.
    if std::env::var("HEARTH_CHECKS").as_deref() == Ok("1") {
        let f = files::runtime_dir().unwrap_or_else(|| "/nonexistent".into()).join("hearth-powerset-preview.json");
        let d: Value = std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for k in ["hibernate", "hybrid"] {
            if let (Some(to), Some(from)) = (r[k].as_object_mut(), d[k].as_object()) { to.extend(from.clone()); }
        }
    }
    r
}

pub fn run(a: &[String]) -> i32 {
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["status", ..] => Ok(status()),
        ["history", p, k, h] => history(p, k, h),
        _ => { out!("{USAGE}"); return 2; }
    };
    match r { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {e}"); 1 } }
}
