//! The dashboard's data (asked for every few seconds while it's on screen) and its small tiles' own answers. It only looks:
//! nothing here starts, stops or changes anything, but for a look at the drives when their record is old.

use super::*;
use crate::common::http::get_json;
use crate::common::{net, py_round};
use std::collections::{BTreeMap, BTreeSet};

// ---- this PC

fn gpu() -> Value {
    if which("nvidia-smi").is_some() {
        let q = |what: &str| go_run(&["nvidia-smi", what, "--format=csv,noheader,nounits"], 4.0);
        let (code, out, _) = q("--query-gpu=name,memory.used,memory.total,temperature.gpu,utilization.gpu,power.draw");
        if code == 0 && !out.trim().is_empty() {
            let f: Vec<&str> = out.lines().next().unwrap_or("").split(',').map(str::trim).collect();
            let n = |i: usize| f.get(i).and_then(|x| x.parse::<f64>().ok()).map_or(Value::Null, Value::from);
            let (code, out, _) = q("--query-compute-apps=pid,used_memory");
            let apps: Vec<Value> = if code == 0 { out.lines().filter_map(|l| { let (pid, mb) = l.split_once(',')?; Some(json!({"who": owner_of(pid.trim()), "mb": mb.trim().parse::<f64>().ok()?})) }).collect() } else { vec![] };
            return json!({"name": f[0].replace("NVIDIA GeForce ", ""), "memUsed": n(1), "memTotal": n(2), "temp": n(3), "busy": n(4), "power": n(5), "apps": apps});
        }
    }
    for card in names("/sys/class/drm").unwrap_or_default() {
        let get = |f: &str| read(Path::new(&format!("/sys/class/drm/{card}/device/{f}")), 100).trim().parse::<u64>().ok();
        if let (Some(used), Some(total)) = (get("mem_info_vram_used"), get("mem_info_vram_total")) {
            return json!({"name": "Graphics card", "memUsed": used as f64 / 1048576.0, "memTotal": total as f64 / 1048576.0, "temp": null, "busy": get("gpu_busy_percent").map(|b| b as f64), "power": null, "apps": []});
        }
    }
    Value::Null
}
/// Which of the home server's services a process belongs to.
fn owner_of(pid: &str) -> &'static str {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) { return "other"; }
    let cg = read(Path::new(&format!("/proc/{pid}/cgroup")), 65536);
    [("hearth-ollama", "ai"), ("hearth-colibri", "ai"), ("hearth-comfyui", "pictures"), ("hearth-kokoro", "voices"), ("hearth-jellyfin", "media")].iter().find(|u| cg.contains(u.0)).map_or("other", |u| u.1)
}
fn cpu_temp() -> Value {
    let base = "/sys/class/hwmon";
    let all: Vec<String> = std::fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    for want in ["k10temp", "zenpower", "coretemp", "cpu_thermal"] {
        for h in &all {
            let get = |f: &str| read(Path::new(&format!("{base}/{h}/{f}")), 100).trim().to_string();
            if get("name") == want { if let Ok(t) = get("temp1_input").parse::<i64>() { return py_round(t as f64 / 1000.0).into(); } }
        }
    }
    Value::Null
}
/// Memory: all of it, and what's used.
fn memory() -> (u64, u64) {
    let t = read(Path::new("/proc/meminfo"), 65536);
    let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    (get("MemTotal"), get("MemTotal").saturating_sub(get("MemAvailable")))
}
/// Processor use and network speed since the last look (kept in the runtime folder).
fn rates() -> Value {
    let now = now_f();
    let cpu: Vec<i64> = read(Path::new("/proc/stat"), 65536).lines().next().unwrap_or("").split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
    let (tot, idle) = if cpu.len() > 3 { (cpu.iter().sum::<i64>(), cpu[3] + cpu.get(4).unwrap_or(&0)) } else { (0, 0) };
    let (mut rx, mut tx) = (0i64, 0i64);
    for l in read(Path::new("/proc/net/dev"), 65536).lines().skip(2) {
        let Some((name, rest)) = l.split_once(':') else { continue };
        let f: Vec<i64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if name.trim() != "lo" && f.len() >= 9 { rx += f[0]; tx += f[8]; }
    }
    let last = rjson(&rt("sample.json"));
    let mut r = json!({"cpu": null, "rx": null, "tx": null});
    let dt = now - num(last.get("at"));
    if let (true, Some(t0), Some(i0), Some(rx0), Some(tx0)) = (0.5 < dt && dt < 600.0, last["tot"].as_i64(), last["idle"].as_i64(), last["rx"].as_i64(), last["tx"].as_i64()) {
        if tot > t0 { r["cpu"] = py_round(100.0 * (1.0 - (idle - i0) as f64 / (tot - t0) as f64)).clamp(0, 100).into(); }
        let per = |d: i64| if d > 0 { Value::from(d as f64 / dt) } else { 0.into() };
        r["rx"] = per(rx - rx0);
        r["tx"] = per(tx - tx0);
    }
    let _ = write_now(&rt("sample.json"), &json!({"at": now, "tot": tot, "idle": idle, "rx": rx, "tx": tx}));
    r
}

// ---- who's connected

fn tailscale() -> Value {
    if which("tailscale").is_none() { return json!({}); }
    let (code, out, _) = go_run(&["tailscale", "status", "--json"], 5.0);
    if code == 0 { serde_json::from_str::<Value>(&out).ok().filter(Value::is_object).unwrap_or(json!({})) } else { json!({}) }
}
pub fn ts_ip4() -> String { list(tailscale()["Self"].get("TailscaleIPs")).iter().filter_map(Value::as_str).find(|ip| ip.starts_with("100.") && ip.parse::<std::net::Ipv4Addr>().is_ok()).unwrap_or("").into() }
/// Addresses connected to this PC's service ports right now, and to what.
fn connections() -> BTreeMap<String, BTreeSet<&'static str>> {
    let (code, out, _) = go_run(&["ss", "-Htn", "state", "established"], 5.0);
    let mut res: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
    for l in if code == 0 { out.lines() } else { "".lines() } {
        let c: Vec<&str> = l.split_whitespace().collect();
        if c.len() < 4 { continue; }
        let what = match c[c.len() - 2].rsplit_once(':').and_then(|p| p.1.parse::<u16>().ok()) {
            Some(445 | 139) => "Shared folders", Some(8096) => "Media", Some(11434 | 11440) => "AI chat", Some(8188) => "Pictures", Some(8880) => "Voices", Some(8189) => "AI sharing",
            Some(8097) => "Files on the web", Some(8460) => "Web page", Some(47984 | 47989 | 47990 | 48010) => "Remote desktop", Some(8384 | 22000) => "Folder sync", _ => continue,
        };
        let peer = c[c.len() - 1];
        let ip = peer.rsplit_once(':').map_or(peer, |p| p.0).trim_matches(|c| c == '[' || c == ']');
        if !ip.starts_with("127.") && ip != "::1" { res.entry(ip.into()).or_default().insert(what); }
    }
    res
}

// ---- words

fn drive_size(b: f64) -> String { if b >= 1e12 { format!("{:.1} TB", b / 1e12) } else { format!("{} GB", py_round(b / 1e9)) } }
fn gb(b: f64) -> String { if b < 10e9 { let t = format!("{:.1}", b / 1e9); t.trim_end_matches('0').trim_end_matches('.').into() } else { py_round(b / 1e9).to_string() } }
fn speed(v: &Value) -> String { match v.as_f64() { None => "—".into(), Some(b) if b >= 1e5 => format!("{:.1} MB/s", b / 1e6), Some(b) => format!("{} KB/s", py_round(b / 1e3)) } }
fn one_place(f: f64) -> f64 { format!("{f:.1}").parse().unwrap_or(f) }
/// Python's '%g' for a number with one digit after the point.
fn plain(f: f64) -> String { let t = if f.abs() < 99999.95 { format!("{f:.1}") } else { format!("{f:.0}") }; t.strip_suffix(".0").map(String::from).unwrap_or(t) }
fn thousands(n: i64) -> String {
    let d = n.unsigned_abs().to_string();
    let t: Vec<&str> = (0..d.len()).filter(|i| (d.len() - i) % 3 == 0 || *i == 0).map(|i| &d[i..(i + (d.len() - i - 1) % 3 + 1)]).collect();
    format!("{}{}", if n < 0 { "-" } else { "" }, t.join(","))
}
/// qwen3:30b-a3b → Qwen3 30B
fn pretty_model(name: &str) -> String {
    let (base, tag) = name.split_once(':').unwrap_or((name, ""));
    let size = tag.split('-').next().unwrap_or("").to_uppercase();
    let t = format!("{} {size}", cap(basename(base)));
    Some(t.trim()).filter(|t| !t.is_empty()).unwrap_or("AI chat").into()
}
fn t(v: &Value) -> bool { truthy(Some(v)) }
fn s(v: &Value) -> &str { s_of(Some(v)) }
fn n(v: &Value) -> f64 { num(Some(v)) }
fn whole(v: &Value) -> i64 { n(v) as i64 }
fn join_names(v: &Value) -> String { list(Some(v)).iter().map(s).collect::<Vec<_>>().join(", ") }

// ---- drive health

/// Each drive's self-check, from the record the root helper keeps. Over 6 hours old: looked at again in the background, at
/// most every 30 minutes.
fn drive_record(now: f64) -> Value {
    let rec = Some(rjson(Path::new("/var/lib/hearth/home-server-drives.json"))).filter(Value::is_object).unwrap_or(json!({}));
    if now - n(&rec["at"]) > 6.0 * 3600.0 && look_due(now) { let _ = detach(&helper("hearth-home-server", &["drives"])); }
    rec
}
/// Whether a look at the drives may start now, whoever asks (the Python one takes the same lock and mark). When that can't
/// be noted down, none starts.
fn look_due(now: f64) -> bool {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let mark = rt("drive-look");
    let Ok(mut f) = make_private(&rt("")).and_then(|_| std::fs::OpenOptions::new().append(true).create(true).open(&mark).map_err(Fail::from)) else { return false };
    // SAFETY: a lock on a file we hold open until we return.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { return false; }
    let before = f.metadata().is_ok_and(|m| m.len() > 0) && mtime(&mark).is_some_and(|t| (0.0..=1800.0).contains(&(now - t)));
    !before && f.write_all(b".").is_ok()
}
fn age(hours: &Value) -> String {
    let Some(h) = hours.as_i64().filter(|h| *h > 0) else { return String::new() };
    let days = h / 24;
    if days >= 365 { let (y, m) = (days / 30 / 12, days / 30 % 12); return if m > 0 { format!("{y} yr {m} mo") } else { format!("{y} yr") }; }
    if days >= 30 { format!("{} mo", days / 30) } else if days > 0 { format!("{days} days") } else { format!("{h} h") }
}
fn warning(text: String) -> Value { json!({"level": "warn", "text": text, "sub": "", "at": ""}) }
fn drives_tile(rec: &Value) -> (Value, Vec<Value>) {
    let ds: Vec<&Value> = list(rec.get("drives")).iter().filter(|d| d.is_object()).collect();
    let (mut rows, mut worst, mut warn) = (Vec::new(), "ok", Vec::new());
    for d in &ds {
        let sm = &d["smart"];
        let lvl = if sm["passed"] == false { "failing" } else if t(&sm["level"]) { s(&sm["level"]) } else if t(&sm["passed"]) { "ok" } else { "unknown" };
        if lvl == "failing" || (lvl == "watch" && worst != "failing") { worst = lvl; }
        let mut bits = vec![match lvl { "failing" => "Failing", "watch" => "Wearing", "ok" => "Good", _ => "No data" }.to_string()];
        if let Some(c) = sm["temp"].as_i64() { bits.push(format!("{c} °C")); }
        bits.extend(Some(age(&sm["hours"])).filter(|a| !a.is_empty()));
        if let Some(l) = sm["lifeUsed"].as_i64() { bits.push(format!("{l}% life used")); }
        let model = |other: &str| Some(s(&d["model"])).filter(|m| !m.is_empty()).unwrap_or(other).to_string();
        rows.push(json!([format!("{}{}", model("Drive"), if t(&d["system"]) { " (system)" } else { "" }), bits.join(" · ")]));
        if lvl == "failing" { warn.push(warning(format!("{} is failing its health check: copy what's on it now", model("A drive")))); }
        else if lvl == "watch" { warn.push(warning(format!("{} is wearing out ({}): back it up soon", model("A drive"), list(sm.get("signs")).iter().take(2).map(s).collect::<Vec<_>>().join(", ")))); }
        else if let Some(c) = sm["temp"].as_i64().filter(|c| *c >= 65) { warn.push(warning(format!("{} is very hot ({c} °C)", model("A drive")))); }
    }
    let some = !ds.is_empty();
    rows.truncate(6);
    (json!({"id": "drives", "title": "Drive health", "engine": "Self-check (SMART), every few hours", "icon": "drive",
        "state": if worst != "ok" { "warn" } else if some { "running" } else { "off" }, "chip": match worst { "failing" => "Failing", "watch" => "Watch", _ if some => "Healthy", _ => "Checking" },
        "big": if some { ds.len().to_string() } else { "—".into() }, "unit": match ds.len() { 0 => "looking at the drives…", 1 => "drive", _ => "drives" },
        "sub": if t(&rec["at"]) { format!("Looked at {}", clock(n(&rec["at"]))) } else { String::new() }, "rows": rows, "actions": []}), warn)
}

// ---- the download cache, the ad blocker, quiet hours and rules (root's own helpers; their switches go through pkexec)

pub fn dns_helper() -> String { std::env::var("HEARTH_SERVER_DNS").unwrap_or_else(|_| "/usr/libexec/nimbus/hearth-server-dns".into()) }
pub fn rules_helper() -> String { std::env::var("HEARTH_SERVER_RULES").unwrap_or_else(|_| "/usr/libexec/nimbus/hearth-server-rules".into()) }
/// The changes each may be asked for, and with how many words. Nothing else ever reaches pkexec.
pub const DNS: [(&str, usize); 7] = [("cache", 2), ("store", 3), ("cache-empty", 2), ("ads", 2), ("ads-pause", 2), ("allow", 2), ("device", 3)];
pub const RULES: [(&str, usize); 8] = [("quiet-add", 5), ("quiet-set", 3), ("quiet-remove", 2), ("while", 3), ("rule-add", 3), ("rule-set", 3), ("rule-pause", 3), ("rule-remove", 2)];
/// `exit_counts`: a failure is one by its exit code too (the rules' helper only ever says it in words).
pub fn change(prog: &str, may: &[(&str, usize)], args: &[&str], exit_counts: bool) -> Res<Value> {
    if !may.iter().any(|m| args.first() == Some(&m.0) && args.len() == m.1) { return fail("which change"); }
    let mut c = vec!["pkexec", prog];
    c.extend(args);
    crate::switch::done_once();
    let (code, out, _) = go_run(&c, 120.0);
    let line = out.trim().lines().last().unwrap_or("");
    if let Some(e) = line.strip_prefix("error: ") { return fail(e); }
    let no = || Fail(if line.is_empty() { "the change didn't go through".into() } else { line.into() });
    if code != 0 && exit_counts { return Err(no()); }
    serde_json::from_str(line).map_err(|_| no())
}
fn last_json(prog: &str) -> Value {
    let (code, out, _) = go_run(&["python3", prog, "status"], 20.0);
    if code != 0 { return json!({}); }
    out.trim().lines().last().and_then(|l| serde_json::from_str(l).ok()).unwrap_or(json!({}))
}
pub fn rules_status() -> Value { last_json(&rules_helper()) }
pub fn dns_status() -> Value {
    let st = rjson(&env_or("HEARTH_SERVER_DNS_STATUS", || "/run/hearth/server-dns/status.json".into()));
    let fresh = st.is_object() && now_f() - n(&st["at"]) < 120.0;
    with_hearth_devices(if fresh { st } else { last_json(&dns_helper()) }, now_f())
}
/// The ad blocker's switch for each of your devices on the Hearth network, by its address; a Tailscale row for the same
/// device goes (one row each).
fn with_hearth_devices(st: Value, now: f64) -> Value {
    if !st["ads"].is_object() { return st; }
    let v4 = |a: &str| a.strip_prefix("10.77.").is_some_and(|r| r.split('.').count() == 2 && r.split('.').all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())));
    let mine: Vec<Obj> = net::peers().into_iter().filter(|p| s_of(p.get("via")) == "hearth" && v4(s_of(p.get("address")))).collect();
    if mine.is_empty() { return st; }
    let known: BTreeSet<String> = mine.iter().flat_map(|p| [net::short(s_of(p.get("name"))), net::short(s_of(p.get("host")))]).collect();
    let (lan, rest): (Vec<Value>, Vec<Value>) = list(st["ads"]["view"].get("devices")).iter().filter(|r| r.is_object())
        .filter(|r| r["id"] == "lan" || s(&r["name"]).contains("(this PC)") || !known.contains(&net::short(s(&r["id"])))).cloned().partition(|r| r["id"] == "lan");
    let added = mine.iter().map(|p| {
        let addr = s_of(p.get("address"));
        let dv = &st["ads"]["devices"][addr];
        let (until, off) = (n(&dv["pausedUntil"]), dv["on"] == false);
        let paused = until > now;
        let name = Some(s_of(p.get("name"))).filter(|x| !x.is_empty()).map(String::from).unwrap_or_else(|| net::short(s_of(p.get("host"))));
        json!({"id": addr, "name": format!("{name} · over the Hearth network"), "where": s_of(p.get("host")), "hearth": true, "on": !off && !paused,
            "state": if paused { format!("Paused for {} min", py_round((until - now) / 60.0).max(1)) } else if off { "Off".into() } else { "Using it".into() }})
    });
    let first = rest.len().min(1);
    let all: Vec<Value> = rest[..first].iter().cloned().chain(added).chain(rest[first..].iter().cloned()).chain(lan).collect();
    let mut out = st.clone();
    if !out["ads"]["view"].is_object() { out["ads"]["view"] = json!({}); }
    out["ads"]["view"]["devices"] = all.into();
    out
}
fn with(v: &Value, k: &str, x: &Value) -> Value { let mut m = obj_or_empty(Some(v)); m.insert(k.into(), if t(x) { x.clone() } else { json!({}) }); m.into() }
fn dns_tiles(st: &Value) -> [Value; 2] {
    let (c, a) = (&st["cache"], &st["ads"]);
    let (cv, av) = (&c["view"], &a["view"]);
    let (con, aon) = (c["on"] == true, a["on"] == true);
    let up = |v: &Value, on: bool| if !on { "off" } else if t(&v["running"]) { "running" } else { "stopped" };
    let rate = |v: &Value| { let b = n(v); if b >= 1e6 { format!("{} MB/s", py_round(b / 1e6)) } else { format!("{} KB/s", py_round(b / 1e3)) } };
    let mut rows: Vec<Value> = list(cv.get("now")).iter().take(3).map(|r| json!([format!("{} · {}", s(&r["device"]), s(&r["what"])), format!("{} · {}", s(&r["from"]), rate(&r["rate"]))])).collect();
    if rows.is_empty() && con { rows.push(json!(["Right now", "nobody downloading"])); }
    let size = match &c["sizeGB"] { Value::String(x) => x.clone(), Value::Null => String::new(), x => dumps(x) };
    let cache = json!({"id": "cache", "title": "Game download cache", "engine": "LANCache", "icon": "update", "state": up(c, con), "chip": if !con { "Off" } else if t(&c["running"]) { "On" } else { "Starting" },
        "big": if con { gb(n(&cv["savedWeek"])) } else { "—".into() }, "unit": if con { "GB saved this week" } else { "off until you turn it on" },
        "sub": if con { format!("{} GB of {size} GB for the cache", gb(n(&cv["used"]))) } else { "Steam, Epic, Battle.net and Xbox downloads come from the internet once".into() }, "rows": rows, "actions": [], "cache": with(c, "view", cv)});
    let (today, some) = (&av["today"], t(&av["today"]));
    let top: Vec<Value> = list(av.get("top")).iter().take(3).map(|r| json!([r["name"], thousands(whole(&r["count"]))])).collect();
    let ads = json!({"id": "ads", "title": "Ad blocker", "engine": "AdGuard Home", "icon": "shield", "state": up(a, aon),
        "chip": if !aon { "Off" } else if t(&av["pausedUntil"]) { "Paused" } else if t(&a["running"]) { "On" } else { "Starting" },
        "big": if aon && some { format!("{} %", whole(&today["percent"])) } else { "—".into() }, "unit": if aon { "of lookups blocked today" } else { "off until you turn it on" },
        "sub": if aon && some { format!("{} ads and trackers stopped", thousands(whole(&today["blocked"]))) } else { "Your home Wi-Fi, and your Hearth devices anywhere over the Hearth network".into() }, "rows": top, "actions": [], "ads": with(a, "view", av)});
    [cache, ads]
}
fn rules_tile(st: Value, ts: &Value, now: f64) -> Value {
    let at = &st["now"];
    let fresh = now - n(&at["at"]) < 180.0;
    let quiet = if fresh { s(&at["quiet"]) } else { "" };
    let on = |k: &str| list(st.get(k)).iter().filter(|r| t(&r["on"])).count();
    let any = on("quiet") + on("rules") > 0;
    let rows: Vec<Value> = list(st.get("rules")).iter().take(3).map(|r| {
        let w = s(&r["whenText"]);
        let first = cap(&cut(w, 1));
        json!([first + &w.chars().skip(1).collect::<String>().to_lowercase(), format!("→ {}{}", s(&r["doText"]), if t(&r["paused"]) { " · paused" } else if t(&r["on"]) { "" } else { " · off" })])
    }).collect();
    let near: BTreeSet<&str> = obj_values(&ts["Peer"]).filter_map(|p| p["HostName"].as_str()).filter(|h| !h.is_empty()).map(|h| h.split('.').next().unwrap_or("")).collect();
    json!({"id": "rules", "title": "Quiet hours & rules", "engine": "Your times and your rules", "icon": "moon", "state": if any { "running" } else { "off" },
        "chip": if !quiet.is_empty() { "Quiet now" } else if any { "On" } else { "Off" },
        "big": if !quiet.is_empty() && t(&at["quietUntil"]) { format!("until {}", clock(n(&at["quietUntil"]))) } else { on("rules").to_string() },
        "unit": if !quiet.is_empty() { quiet } else if any { "rules on" } else { "nothing here is on until you make it" },
        "sub": if fresh { list(at.get("why")).iter().map(s).collect::<Vec<_>>().join(" · ") } else { String::new() }, "rows": rows, "actions": [], "rules": st, "devices": near})
}
fn obj_values(v: &Value) -> impl Iterator<Item = &Value> { v.as_object().into_iter().flat_map(|m| m.values()) }

// ---- Colibri, server apps, the AI team

/// Colibri while it's on: its service, and what it answers on this PC. Null when it's off.
fn colibri(hs: &Value) -> Value {
    if hs["colibri"]["on"] != true { return Value::Null; }
    let active = home_server::unit_active("hearth-colibri.service", true);
    let cfg = rjson(&home_server::config_home().join("nimbus/ai-engines.json"));
    let mut out = json!({"active": active, "health": "down", "model": cut(s(&cfg["colibri"]["model"]), 64), "tps": null, "answers": 0});
    if !active { return out; }
    let ready = get_json(11440, "/health", 1.5).is_some_and(|h| h["status"] == "ok");
    out["health"] = if ready { "ready" } else { "loading" }.into();
    if ready {
        let p = get_json(11440, "/profile", 1.5).unwrap_or_default();
        let turns = list(p.get("turns"));
        if let Some(l) = turns.last().filter(|l| n(&l["wall_s"]) > 0.0) {
            out["tps"] = one_place(n(&l["completion_tokens"]) / n(&l["wall_s"])).into();
            out["answers"] = turns.len().into();
        }
    }
    out
}
fn colibri_tile(co: &Value, st: &str, pauses: &Value) -> Value {
    let (model, tps) = (s(&co["model"]), co["tps"].as_f64().filter(|x| *x != 0.0));
    let chip = match st { "stopped" => "Stopped", "off" => "Off", "paused" => "Stopped for your game", "paused-you" => "Paused", _ if co["health"] == "ready" => "Ready", _ if !model.is_empty() => "Loading the model", _ => "No model picked" };
    json!({"id": "colibri", "title": "Big AI", "engine": if model.is_empty() { "Colibri".into() } else { format!("Colibri · {model}") }, "icon": "chat", "state": st, "chip": chip,
        "big": tps.map_or("—".into(), plain), "unit": if tps.is_some() { "tokens/s on the last answer" } else { "tokens/s after the first answer" },
        "sub": if model.is_empty() { "Pick a model in Settings › Home server › AI engine".into() } else { format!("Model: {model}") },
        "rows": [["Model", if model.is_empty() { "none picked" } else { model }], ["Speed", tps.map_or("not measured yet".into(), |x| format!("{} tokens/s", plain(x)))], ["Address", "127.0.0.1:11440/v1 and Tailscale"],
            ["While you play", if pauses["colibri"] == "stop" { "Stops, starts again after" } else { "Keeps running" }]], "model": model, "tokensPerSecond": co["tps"], "actions": ["restart", "pause"]})
}
/// Server apps that are on, in short; {} when there are none.
fn server_apps() -> Value {
    if home_server::config_home().join("nimbus/server-apps.json").exists() { crate::server_apps::quick() } else { json!({}) }
}
fn team(today: &Value, who: &[Value], engines: &[Value], making: bool, queue: usize, pauses: &Value, sharing: bool, host: &str, now: f64) -> Value {
    let or = |v: &Value, d: &str| if t(v) { v.clone() } else { d.into() };
    let mut sent_by: Vec<(&String, &Value)> = today["senders"].as_object().into_iter().flatten().collect();
    sent_by.sort_by_key(|(_, e)| -whole(&e["n"]));
    let mut senders: Vec<Value> = sent_by.into_iter().filter(|(_, e)| e.is_object()).map(|(name, e)| json!({"name": name, "n": whole(&e["n"]), "last": or(&e["last"], ""), "kind": or(&e["kind"], "chat"),
        "via": or(&e["via"], ""), "active": now - (whole(&e["at"]) as f64) < 90.0})).collect();
    for w in who {   // connected now but nothing asked today yet
        if !senders.iter().any(|x| x["name"] == w["name"]) { senders.push(json!({"name": w["name"], "n": 0, "last": cut(&join_names(&w["what"]), 40), "kind": "idle", "via": "", "active": false})); }
    }
    if queue > 0 {
        senders.push(json!({"name": "Pictures queue", "n": queue, "kind": "pictures", "via": "", "active": making, "last": if making { format!("Making picture 1 of {queue}") } else { format!("{queue} waiting") }}));
    }
    senders.truncate(10);
    let mut sent: Vec<(&String, &Value)> = today["sent"].as_object().into_iter().flatten().collect();
    sent.sort_by(|a, b| n(b.1).total_cmp(&n(a.1)));
    let sent: Vec<Value> = sent.iter().take(3).map(|(k, c)| {
        let (dev, kind) = k.split_once('|').unwrap_or((k.as_str(), ""));
        json!([dev, whole(c), match kind { "chat" => "AI chat", "voice" => "voices", "stt" => "speech to text", x => x }])
    }).collect();
    let mut busiest: Option<&Value> = None;
    for x in senders.iter().filter(|x| !["pictures", "idle", "web"].contains(&s(&x["kind"]))) { if busiest.is_none_or(|b| whole(&x["n"]) > whole(&b["n"])) { busiest = Some(x); } }
    let working = engines.iter().any(|e| e["state"] == "working") || senders.iter().any(|x| x["active"] == true);
    let state = if !sharing && engines.iter().all(|e| e["state"] == "off") { "off" } else if working { "busy" } else { "ready" };
    let le = &today["lastEvent"];
    let event = if t(le) && now - (whole(&le["at"]) as f64) < 3600.0 {
        let by = if t(&le["model"]) { pretty_model(s(&le["model"])).split(' ').next().unwrap_or("").to_lowercase() } else { le["dev"].as_str().unwrap_or("this PC").into() };
        format!("{}{} asked for {} · answered by {by}", s(&le["who"]), if t(&le["via"]) { format!(" ({})", s(&le["via"])) } else { String::new() }, match s(&le["kind"]) { "chat" => "a reply", "voice" => "a voice", "stt" => "a transcript", _ => "help" })
    } else { String::new() };
    json!({"state": state, "chip": match state { "busy" => "Busy", "ready" => "Ready", _ => "Off" }, "address": format!("http://{host}:8189/v1"), "engines": engines, "senders": senders,
        "today": {"requests": whole(&today["total"]), "here": whole(&today["here"]), "sent": sent, "busiest": busiest.filter(|b| t(&b["n"])).map(|b| json!([b["name"], b["n"]]))},
        "play": [["AI chat", match s(&pauses["ai"]) { "small" => "small model", "unload" => "model unloaded", "stop" => "stops", _ => "keeps going" }], ["Pictures", if pauses["pictures"] == "stop" { "stop, keep the queue" } else { "keep going" }], ["Other devices", "take over"]],
        "event": event})
}
/// A QR code of the web page's address (made once by qrencode), or "" without it.
fn qr(on: bool, host: &str) -> String {
    if !on || which("qrencode").is_none() { return String::new(); }
    let url = format!("http://{host}:{}", port());
    let (path, mark) = (rt("web-qr.svg"), rt("web-qr.svg.url"));
    if read(&mark, 300).trim() == url && path.exists() { return text(&path); }
    let (code, out, _) = go_run(&["qrencode", "-t", "SVG", "-m", "1", "--foreground=FFE9C7", "--background=0C0702", "-o", "-", &url], 6.0);
    let put = |p: &Path, t: &str| { let tmp = PathBuf::from(text(p) + ".tmp"); std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, p)).is_ok() };
    if code == 0 && out.contains("<svg") && put(&path, &out) && put(&mark, &url) { text(&path) } else { String::new() }
}

// ---- all of it

const PAUSED: &str = "Paused for your game";
fn chip(state: &str, paused: &'static str) -> &'static str { match state { "running" => "Running", "stopped" => "Stopped", "off" => "Off", "paused" => paused, _ => "Paused" } }
fn short_state(state: &str) -> String { state.replace("-you", "") }

pub fn dash() -> Value {
    if let Some(f) = std::env::var_os("HEARTH_SERVER_DASH_FIXTURE").filter(|f| !f.is_empty()) {   // tests and CI's pictures only
        let mut d = rjson(Path::new(&f));
        if d.is_null() { d = json!({}); }
        d["countdown"] = countdown_view();
        return d;
    }
    let now = now_f();
    let hs: Value = home_server::load().into();
    // Everything that has to ask someone, at once.
    let (g, ts, q, conns, ps, tags, cq, co, dns, rules, sa, her) = std::thread::scope(|sc| {
        let (g, ts, q, conns) = (sc.spawn(gpu), sc.spawn(tailscale), sc.spawn(home_server::quick), sc.spawn(connections));
        let ask = |port: u16, path: &'static str| sc.spawn(move || get_json(port, path, 1.5).unwrap_or_default());
        let (ps, tags, cq) = (ask(11434, "/api/ps"), ask(11434, "/api/tags"), ask(8188, "/queue"));
        let (co, dns, rules, sa, her) = (sc.spawn(|| colibri(&hs)), sc.spawn(dns_status), sc.spawn(rules_status), sc.spawn(server_apps), sc.spawn(move || ithil::view(now)));
        fn got<T>(h: std::thread::ScopedJoinHandle<T>) -> T { h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)) }
        (got(g), got(ts), got(q), got(conns), got(ps), got(tags), got(cq), got(co), got(dns), got(rules), got(sa), got(her))
    });
    let (srv, sv, host) = (peek_settings(), rjson(&env_or("HEARTH_HOME_SERVER_SERVICES_STATE", || "/run/hearth/home-server-services.json".into())), hostname());
    let sys_paused = if t(&sv["paused"]) { sv["paused"].clone() } else { json!([]) };
    let stopped_for_game = |k: &str| list(Some(&sys_paused)).iter().any(|x| x == k);
    let (mine, r, (mem_total, mem_used)) = (user_paused(), rates(), memory());
    let up = read(Path::new("/proc/uptime"), 100).split_whitespace().next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    let since = mtime(&run_dir().join("hearth-server-mode.pid")).unwrap_or(now);
    let (g_num, pauses) = (|k: &str| g[k].as_f64(), pauses_view(&hs, &srv));

    // ---- who's connected (Tailscale's names for the addresses using a service)
    let mut peers: BTreeMap<&str, &str> = BTreeMap::new();
    for p in obj_values(&ts["Peer"]) { for ip in list(p.get("TailscaleIPs")).iter().filter_map(Value::as_str) { peers.insert(ip, Some(s(&p["HostName"])).filter(|h| !h.is_empty()).unwrap_or(ip)); } }
    let who: Vec<Value> = conns.iter().map(|(ip, what)| json!({"name": peers.get(ip.as_str()).copied().unwrap_or(ip), "what": what, "ts": peers.contains_key(ip.as_str())})).collect();
    let using = |what: &str| who.iter().filter(|w| list(w.get("what")).iter().any(|x| x == what)).map(|w| s(&w["name"])).collect::<Vec<_>>();
    let online = obj_values(&ts["Peer"]).filter(|p| t(&p["Online"])).count();
    let state_of = |key: &str, on: bool, active: bool, waits: bool| -> &'static str { if !on { "off" } else if mine.iter().any(|m| m == key) { "paused-you" } else if waits { "paused" } else if active { "running" } else { "stopped" } };
    let is_on = |k: &str| hs[k]["on"] == true;
    let active = |on: bool, unit: &str, user: bool| on && home_server::unit_active(unit, user);
    let buttons = |on: bool| if on { json!(["restart", "pause"]) } else { json!([]) };
    let mut tiles: Vec<Value> = Vec::new();

    // ---- AI chat
    let ai_on = is_on("ai");
    let ai_active = active(ai_on, "hearth-ollama.service", false);
    let ai_state = state_of("ai", ai_on, ai_active, stopped_for_game("ollama"));
    let in_memory: Vec<&Value> = list(ps.get("models")).iter().filter(|m| m.is_object()).collect();
    let loaded: Vec<&str> = in_memory.iter().map(|m| if t(&m["name"]) { s(&m["name"]) } else { s(&m["model"]) }).collect();
    let models: Vec<&Value> = list(tags.get("models")).iter().filter(|m| m.is_object()).map(|m| &m["name"]).collect();
    let asking = using("AI chat").len();
    let some_models = models.iter().take(3).map(|m| s(m)).collect::<Vec<_>>().join(", ");
    tiles.push(json!({"id": "ai", "title": "AI chat", "engine": "Ollama", "icon": "chat", "state": ai_state, "chip": chip(ai_state, PAUSED), "big": asking.to_string(),
        "unit": if asking == 1 { "device asking now" } else { "devices asking now" },
        "sub": if !loaded.is_empty() { format!("Model loaded: {}", loaded.join(", ")) } else if ai_active { "Ready · loads a model on the first question".into() } else { "Turn it on in Settings › Home server › Services".into() },
        "rows": [["Models", if some_models.is_empty() { "none downloaded" } else { some_models.as_str() }]], "models": models, "loaded": loaded,
        "vramGb": one_place(in_memory.iter().map(|m| n(&m["size_vram"])).sum::<f64>() / 1e9), "actions": buttons(ai_on)}));
    // ---- Voices (Kokoro, Voice Studio): put third, below
    let voi_on = is_on("voices");
    let voi_active = active(voi_on, "hearth-kokoro.service", true);
    let voi_state = state_of("voices", voi_on, voi_active, stopped_for_game("kokoro"));
    let studio = home_server::unit_active("hearth-voice-studio.service", true);
    let speaks = voi_active || studio;
    let voices = json!({"id": "voices", "title": "Voices", "engine": if studio { "Kokoro · Voice Studio" } else { "Kokoro" }, "icon": "wave", "state": if voi_on { voi_state } else if studio { "running" } else { "off" },
        "chip": chip(if voi_on { voi_state } else if studio { "running" } else { "off" }, PAUSED), "big": if speaks { "Ready" } else { "Off" }, "unit": if speaks { "for your devices" } else { "" },
        "sub": if voi_on || studio { "" } else { "Turn it on in Settings › Home server › Services" }, "rows": [["While you play", if pauses["voices"] == "pause" { "Pauses" } else { "Keeps running" }]], "actions": buttons(voi_on)});
    // ---- Colibri, right after AI chat while it's on
    let co_state = if co.is_null() { "off" } else { state_of("colibri", true, co["active"] == true, stopped_for_game("colibri")) };
    if !co.is_null() { tiles.push(colibri_tile(&co, co_state, &pauses)); }
    // ---- Pictures (ComfyUI)
    let pic_on = is_on("pictures");
    let (making, waiting) = (list(cq.get("queue_running")).len(), list(cq.get("queue_pending")).len());
    let pic_active = active(pic_on, "hearth-comfyui.service", true);
    let pic_state = state_of("pictures", pic_on, pic_active, stopped_for_game("comfyui"));
    tiles.push(json!({"id": "pictures", "title": "Pictures", "engine": "ComfyUI", "icon": "image", "state": pic_state,
        "chip": if pic_state != "running" { chip(pic_state, "Stopped for your game") } else if making > 0 { "Making" } else { "Ready" }, "big": waiting.to_string(), "unit": "waiting",
        "sub": if !pic_active { "The queue is kept while it's stopped" } else if making > 0 { "Making a picture now" } else { "Nothing in the queue" },
        "rows": [["While you play", if pauses["pictures"] == "stop" { "Stops, keeps the queue" } else { "Keeps running" }]], "actions": buttons(pic_on)}));
    // ---- Media (Jellyfin)
    let med_on = is_on("media");
    let med_state = state_of("media", med_on, active(med_on, "hearth-jellyfin.service", false), stopped_for_game("jellyfin"));
    let watching = using("Media");
    tiles.push(json!({"id": "media", "title": "Media", "engine": "Jellyfin", "icon": "film", "state": med_state, "chip": chip(med_state, PAUSED), "big": watching.len().to_string(), "unit": "watching now",
        "sub": if watching.is_empty() { "Nobody watching".into() } else { watching.join(", ") }, "rows": [["While you play", if pauses["media"] == "pause" { "Pauses" } else { "Keeps streaming" }]], "actions": buttons(med_on)}));
    // ---- Storage (the shares' drives)
    let (used, total) = (n(&q["usage"]["used"]), n(&q["usage"]["total"]));
    let shares: Vec<&Value> = list(hs.get("shares")).iter().filter(|x| x.is_object() && x["on"] != false).collect();
    let names = |k: usize| shares.iter().take(k).map(|x| s(&x["name"])).collect::<Vec<_>>().join(", ");
    let alerts_hs = list(q.get("alerts"));
    let full = if total > 0.0 { Value::from(py_round(100.0 * used / total)) } else { Value::Null };
    let mut rows: Vec<Value> = shares.iter().take(3).map(|x| json!([s(&x["name"]), s(&x["path"])])).collect();
    if total > 0.0 { rows.push(json!(["Free", drive_size((total - used).max(0.0))])); }
    tiles.push(json!({"id": "storage", "title": "Storage", "engine": if shares.is_empty() { "No shared folders yet".into() } else { format!("Shared folders: {}", names(3)) }, "icon": "drive",
        "state": if alerts_hs.is_empty() { "running" } else { "warn" }, "chip": if alerts_hs.is_empty() { "Healthy" } else { "Check" }, "big": if total > 0.0 { drive_size(used) } else { "—".into() },
        "unit": if total > 0.0 { format!("of {} used", drive_size(total)) } else { "nothing shared".into() }, "bar": full, "rows": rows, "actions": []}));
    let (dtile, dwarn) = drives_tile(&drive_record(now));
    tiles.push(dtile);
    tiles.extend(dns_tiles(&dns));
    tiles.push(rules_tile(rules, &ts, now));
    // ---- Backups
    let b = &q["backups"];
    let (failed, wait, last) = (t(&b["failed"]), t(&b["waiting"]), n(&b["lastOk"]) / 1000.0);
    let running_now = t(&b["running"]);
    tiles.push(json!({"id": "backups", "title": "Backups", "engine": if t(&b["count"]) { format!("{} set up", whole(&b["count"])) } else { "None set up".into() }, "icon": "cloud",
        "state": if !t(&b["count"]) { "off" } else if failed { "warn" } else { "running" }, "chip": if running_now { "Running" } else if failed { "Didn't finish" } else if wait { "Waiting for your game" } else if last > 0.0 { "Up to date" } else { "Off" },
        "big": if running_now { "Running" } else if last > 0.0 { "Done" } else { "—" }, "unit": if last > 0.0 && !running_now { format!("at {}", clock(last)) } else { String::new() },
        "sub": if failed { format!("Didn't finish: {}", join_names(&b["failed"])) } else if wait { format!("Waiting: {}", join_names(&b["waiting"])) } else { String::new() },
        "rows": [["While you play", if pauses["backups"] == "wait" { "Wait until you stop" } else { "Run anyway" }]], "actions": []}));
    // ---- Heat & power
    let ct = cpu_temp();
    let hot = n(&ct) >= 90.0 || g_num("temp").unwrap_or(0.0) >= 85.0;
    let watts = g_num("power").filter(|p| *p != 0.0).map_or("—".to_string(), |p| format!("{} W", p as i64));
    let billions = |x: u64| py_round(x as f64 / 1e9);
    tiles.push(json!({"id": "heat", "title": "Heat & power", "engine": if t(&rjson(&rt("idle.json"))["on"]) { "Lower limits while idle" } else { "Full power, no limits" }, "icon": "cpu", "state": if hot { "warn" } else { "running" }, "chip": if hot { "Hot" } else { "Cool" },
        "boxes": [["Processor", ct.as_i64().map_or("—".into(), |c| format!("{c} °C")), r["cpu"].as_i64().map_or(String::new(), |c| format!("{c}% busy"))],
            ["Graphics card", g_num("temp").map_or("—".into(), |c| format!("{} °C", c as i64)), format!("{}{}", s(&g["name"]), g_num("busy").map_or(String::new(), |x| format!(" · {}% busy", x as i64)))],
            ["Power now", watts, "graphics card"], ["Memory", format!("{} GB", billions(mem_used)), format!("of {} GB", billions(mem_total))]], "actions": []}));
    // ---- Who's connected
    let ts_up = ts["BackendState"] == "Running";
    tiles.push(json!({"id": "who", "title": "Who's connected", "engine": "Tailscale", "icon": "tailscale", "state": if ts_up { "running" } else { "off" }, "chip": if ts_up { "Connected" } else { "Tailscale is off" },
        "big": who.len().to_string(), "unit": if who.len() == 1 { "device" } else { "devices" }, "list": who.iter().take(3).map(|w| json!([w["name"], list(w.get("what")).iter().map(s).collect::<Vec<_>>().join(" · ")])).collect::<Vec<_>>(),
        "rows": [["Network", format!("↓ {} · ↑ {}", speed(&r["rx"]), speed(&r["tx"]))], ["Online on Tailscale", online.to_string()]], "actions": []}));
    // ---- Remote desktop (Sunshine)
    let rq = &q["remote"];
    let (r_on, streams) = (t(&rq["on"]), t(&rq["streaming"]));
    let r_word = if streams { "Streaming" } else if r_on { "Ready" } else { "Off" };
    tiles.push(json!({"id": "remote", "title": "Remote desktop", "engine": "Sunshine", "icon": "desktops", "state": if r_on { "running" } else { "off" }, "chip": r_word, "big": r_word,
        "unit": if streams && t(&rq["who"]) { format!("to {}", s(&rq["who"])) } else if r_on { "no one connected".into() } else { String::new() },
        "sub": if r_on { "Connect with Moonlight or Hearth Link to use this PC from anywhere" } else { "Settings › Gaming › Remote play" }, "rows": [], "actions": if r_on { json!(["restart"]) } else { json!([]) }}));
    // ---- Server apps
    let apps: Vec<&Value> = list(sa.get("apps")).iter().filter(|a| a.is_object()).collect();
    let up_apps: Vec<&str> = apps.iter().filter(|a| a["state"] == "active").map(|a| s(&a["name"])).collect();
    let apps_state = if !t(&sa["on"]) { "off" } else if t(&sa["failed"]) { "stopped" } else { "running" };
    tiles.insert(2, voices);
    tiles.push(json!({"id": "apps", "title": "Server apps", "engine": if apps.is_empty() { "None added".into() } else { format!("{} on", apps.len()) }, "icon": "grid", "state": apps_state,
        "chip": if t(&sa["failed"]) { "Check" } else if up_apps.is_empty() { "Off" } else { "Running" }, "big": up_apps.len().to_string(), "unit": if up_apps.is_empty() { "apps running" } else { "running" },
        "rows": [["Running", if up_apps.is_empty() { "none".into() } else { up_apps.iter().take(3).copied().collect::<Vec<_>>().join(", ") }]], "actions": []}));

    // ---- the AI team: the engines, today's senders, what happens while you play
    let sharing = home_server::unit_active("hearth-ai-share.service", true);
    let first = loaded.first().copied().unwrap_or("");
    let ai_runs = ai_state == "running";
    let ai_word = if matches!(ai_state, "off" | "stopped") { "off" } else if asking > 0 && !first.is_empty() { "working" } else { "ready" };
    let pic_word = if making > 0 { "working" } else if pic_state == "running" { "ready" } else { "off" };
    let ready = |on: bool| if on { "ready" } else { "off" };
    let engines = [
        json!({"id": "chat", "name": "AI chat", "icon": "chat", "model": first, "state": ai_word,
            "status": if !ai_runs { short_state(ai_state) } else if first.is_empty() { "ready".into() } else if asking > 0 { format!("{first} · {asking} asking") } else { format!("{first} · loaded") }}),
        json!({"id": "pictures", "name": "Pictures", "icon": "image", "engine": "ComfyUI", "state": pic_word, "status": if making > 0 { format!("making 1 of {}", making + waiting) } else if pic_state == "running" { "ready".into() } else { short_state(pic_state) }}),
        json!({"id": "voices", "name": "Voices", "icon": "vol", "engine": if studio { "Voice Studio" } else { "Kokoro" }, "state": ready(speaks), "status": if !speaks { "off" } else if studio { "Voice Studio" } else { "Kokoro" }}),
        json!({"id": "stt", "name": "Speech to text", "icon": "mic", "engine": "whisper", "state": ready(studio), "status": if studio { "whisper · ready" } else { "off" }}),
    ];
    let day = local(now).format("%Y-%m-%d").to_string();
    let today = Some(rjson(&state("ai-team.json"))).filter(|d| d["day"] == day.as_str()).unwrap_or_default();
    let team = team(&today, &who, &engines, making > 0, making + waiting, &pauses, sharing, &host, now);
    let team_paused = mine.iter().any(|m| m == "team");
    tiles.insert(0, json!({"id": "team", "title": "AI team", "engine": format!("One AI address · {} engines", engines.iter().filter(|e| e["state"] != "off").count()), "icon": "sparkle",
        "state": if team_paused { "paused-you" } else if team["state"] == "off" { "off" } else { "running" }, "chip": if team_paused { "Paused".into() } else { team["chip"].clone() }, "new": true, "mesh": true, "actions": ["restart", "pause"]}));
    // ---- Ithil, beside the AI team, when her app is on this PC
    let her = her.unwrap_or_default();
    let awake = t(&her["running"]);
    if t(&her) {
        tiles.insert(1, json!({"id": "ithil", "title": her["name"], "engine": if t(&her["version"]) { format!("Her own mind · Hearth AI {}", s(&her["version"])) } else { "Her own mind".into() }, "icon": "moon",
            "state": if awake { "running" } else { "off" }, "chip": her["chip"], "new": true, "wide": true, "ithil": her, "actions": []}));
    }
    let cores = json!([
        {"id": "gpu", "name": if first.is_empty() { "AI chat".into() } else { pretty_model(first) }, "state": ai_word, "status": if ai_runs && asking > 0 { format!("{asking} asking") } else { match ai_state { "running" => "ready", "paused" => "paused for your game", "paused-you" => "paused", x => x }.into() }},
        {"id": "comfy", "name": "ComfyUI", "state": pic_word, "status": if making > 0 { format!("making 1 · {waiting} waiting") } else if pic_state != "running" { short_state(pic_state) } else if waiting > 0 { format!("{waiting} waiting") } else { "ready".into() }},
        {"id": "voice", "name": "Voices", "state": ready(speaks), "status": if !speaks { "off" } else if studio { "Kokoro · Voice Studio" } else { "Kokoro" }},
        {"id": "listen", "name": "Whisper", "state": ready(studio), "status": if studio { "in Voice Studio" } else { "off" }},
        {"id": "hearth", "name": "AI sharing", "state": ready(sharing), "status": if !sharing { "off".into() } else if who.is_empty() { "ready".into() } else { format!("shared with {}", who.len()) }},
    ]);
    // ---- the pills: every service in a word
    let two = names(2);
    let pills: Vec<Value> = [("Shared folders", two.as_str(), if shares.is_empty() { "off" } else { "running" }), ("Media", "", med_state), ("AI chat", "", ai_state), ("Colibri", "", co_state),
        ("Ithil", "", if !t(&her) { "off" } else if awake { "running" } else { "stopped" }), ("Pictures", "", pic_state), ("Voices", "Kokoro", voi_state), ("Remote desktop", "", if r_on { "running" } else { "off" }),
        ("Backups", "", if t(&b["count"]) { "running" } else { "off" }), ("Server apps", "", apps_state)].iter().filter(|p| p.2 != "off").map(|(name, extra, st)| json!({"name": name, "extra": extra, "state": st})).collect();
    let running = pills.iter().filter(|p| p["state"] == "running").count();
    // ---- alerts. A drive wearing out shows even when Alerts are off (the same drive once, if Alerts said it too).
    let mut alerts: Vec<Value> = dwarn.into_iter().filter(|w| { let drive = s(&w["text"]).split(" is ").next().unwrap_or(""); !alerts_hs.iter().any(|a| s(a).contains(drive)) }).collect();
    alerts.extend(alerts_hs.iter().map(|a| json!({"level": "warn", "text": a, "sub": "", "at": ""})));
    let sf = read(&run_dir().join("hearth-steam-mode-failed"), 300);
    if !sf.trim().is_empty() { alerts.push(json!({"level": "warn", "text": "Steam Game Mode didn't start", "sub": sf.trim(), "at": ""})); }
    let ev = rjson(&state("server-mode-events.json"));
    for e in list(Some(&ev)).iter().rev().take(3).filter(|e| e.is_object()) {
        alerts.push(json!({"level": e.get("level").cloned().unwrap_or("info".into()), "text": e.get("text").cloned().unwrap_or("".into()), "sub": "", "at": clock(e.get("at").map_or(now, n))}));
    }
    if t(&her["sleepLine"]) { alerts.insert(0, json!({"level": "ithil", "text": her["sleepLine"][0], "sub": her["sleepLine"][1], "at": ""})); }
    if t(&team["event"]) { alerts.insert(0, json!({"level": "team", "text": team["event"], "sub": "", "at": ""})); }
    alerts.truncate(3);
    let problems: Vec<&Value> = tiles.iter().filter(|x| x["state"] == "warn" || x["state"] == "stopped").map(|x| &x["title"]).collect();
    let fine = problems.is_empty() && alerts_hs.is_empty();
    let gib = |k: &str| one_place(g_num(k).unwrap_or(0.0) / 1024.0);
    let web_on = srv["web"]["on"] == true;
    let mode = Some(mode_now()).filter(|m| !m.is_empty()).unwrap_or("server".into());
    let busy = (!loaded.is_empty() && asking > 0) || making + waiting > 0 || running_now || streams;
    let vram: Vec<Value> = list(g.get("apps")).iter().map(|a| json!({"who": a["who"], "gb": one_place(n(&a["mb"]) / 1024.0)})).collect();
    json!({"host": host, "gpuName": s(&g["name"]), "memTotalGb": billions(mem_total), "uptime": up as i64, "since": since as i64, "sinceText": clock(since), "mode": mode,
        "status": {"level": if fine { "ok" } else { "warn" }, "title": if fine { "All good" } else { "Needs a look" }, "sub": if running == 1 { "1 service running".into() } else { format!("{running} services running") }, "problems": problems},
        "devices": who.len(),
        "facts": [["Graphics memory", g_num("memTotal").filter(|m| *m != 0.0).map_or("—".into(), |m| format!("{:.1} / {} GB", g_num("memUsed").unwrap_or(0.0) / 1024.0, py_round(m / 1024.0)))],
            ["Storage", if total > 0.0 { format!("{} / {}", drive_size(used), drive_size(total)) } else { "—".into() }], ["Power", g_num("power").filter(|p| *p != 0.0).map_or("—".into(), |p| format!("{} W", p as i64))]],
        "vram": vram, "vramTotal": gib("memTotal"), "vramUsed": gib("memUsed"),
        "tiles": tiles, "pills": pills, "apps": sa, "alerts": alerts, "who": who, "pauses": pauses, "playing": t(&q["playing"]), "paused": sys_paused, "pausedByYou": mine, "busy": busy,
        "web": {"on": web_on, "url": format!("http://{host}:{}", port())},
        "idle": {"dim": srv["dim"], "off": srv["off"], "idlePower": srv["idlePower"] == true, "idleMinutes": srv["idleMinutes"], "wlopm": screens_off()},
        "live": {"vram": gib("memUsed"), "power": g["power"], "rx": r["rx"], "tx": r["tx"], "storage": full, "cpu": r["cpu"], "cpuTemp": ct, "gpuBusy": g["busy"], "gpuTemp": g["temp"], "online": online},
        "cores": cores, "team": team, "ithil": her, "next": next_change(&srv["schedule"], local(now)), "qr": qr(web_on, &host), "countdown": countdown_view(), "now": now as i64})
}

/// The dashboard in short: Quick Access on this PC, Hearth Link on your other devices.
pub fn summary(d: &Value) -> Value {
    let or = |x: &Value, k: &str| x.get(k).cloned().unwrap_or("".into());
    let services: Vec<Value> = list(d.get("tiles")).iter().map(|x| json!({"id": x["id"], "title": x["title"], "engine": or(x, "engine"), "icon": or(x, "icon"), "state": x["state"], "chip": or(x, "chip"),
        "big": or(x, "big"), "unit": or(x, "unit"), "sub": or(x, "sub"), "actions": x.get("actions").cloned().unwrap_or(json!([]))})).collect();
    let apps: Vec<Value> = list(d["apps"].get("apps")).iter().map(|r| json!({"name": r["name"], "state": r["state"], "kind": r["kind"]})).collect();
    let mut out: Obj = ["host", "mode", "status", "devices", "facts", "vramUsed", "vramTotal", "vram"].iter().map(|k| (k.to_string(), d[*k].clone())).collect();
    out.insert("services".into(), services.into());
    for k in ["alerts", "who", "pauses", "playing", "countdown", "uptime", "sinceText", "gpuName", "memTotalGb"] { out.insert(k.into(), d[k].clone()); }
    out.insert("apps".into(), apps.into());
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        for (x, want) in [(0, "0"), (999, "999"), (1000, "1,000"), (1234567, "1,234,567"), (-1000, "-1,000")] { assert_eq!(thousands(x), want); }
        for (x, want) in [(12.0, "12"), (12.3, "12.3"), (0.5, "0.5"), (1234.5, "1234.5")] { assert_eq!(plain(x), want); }
        assert_eq!((gb(0.0), gb(2.55e9), gb(12.6e9)), ("0".into(), "2.5".into(), "13".into()));
        assert_eq!((drive_size(1.5e12), drive_size(5e11)), ("1.5 TB".into(), "500 GB".into()));
        assert_eq!((pretty_model("qwen3:30b-a3b"), pretty_model("a/b/llama"), pretty_model("")), ("Qwen3 30B".into(), "Llama".into(), "AI chat".into()));
        assert_eq!((age(&json!(5)), age(&json!(800)), age(&json!(24 * 400)), age(&json!(null))), ("5 h".into(), "1 mo".into(), "1 yr 1 mo".into(), "".into()));
    }
    #[test]
    fn only_known_changes_reach_root() {
        for a in [&[][..], &["cache"], &["cache", "on", "x"], &["status", "x"], &["--help", "x"], &["quiet-add", "a", "b", "c", "d"]] { assert_eq!(change("/no/such/helper", &DNS, a, true), fail("which change"), "{a:?}"); }
        assert_eq!(change("/no/such/helper", &RULES, &["cache", "on"], false), fail("which change"));
    }
}
