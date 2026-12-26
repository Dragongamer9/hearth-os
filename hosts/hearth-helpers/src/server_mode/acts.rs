//! What Server mode does: switching, countdowns, the web page's requests, one service, power, the schedule. Every
//! command is a list of arguments; services of the system go through the root helper, which checks them again.

use super::*;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};

const MODES: [&str; 3] = ["game", "desktop", "server"];
const COUNTDOWN_S: i64 = 10;
const MODE_WORDS: [(&str, &str); 3] = [("game", "Game Mode"), ("desktop", "Desktop Mode"), ("server", "Server mode")];

pub fn run_ok(args: &[&str], secs: f64) -> bool { ask(args, secs).is_some_and(|d| d.ok()) }
/// (exit code, output, errors) of a command; 127 when it couldn't run or took too long.
pub fn go_run(args: &[&str], secs: f64) -> (i32, String, String) {
    match run_with(args, secs, Some(b""), &[]) { Ok(d) => (d.code, d.out, d.err), Err(e) => (127, String::new(), e.to_string()) }
}
/// Another of Hearth's helpers, as everyone starts them, so it can still be the Python one.
pub fn helper(name: &str, args: &[&str]) -> Vec<String> {
    let p = crate::common::files::shell_dir().join(name);
    ["python3".to_string(), text(&p)].into_iter().chain(args.iter().map(|a| a.to_string())).collect()
}
pub fn strs(v: &[String]) -> Vec<&str> { v.iter().map(String::as_str).collect() }
/// This helper again, on its own (never waited on).
fn spawn(args: &[&str]) { let _ = detach(&helper("hearth-server-mode", args)); }
pub fn make_private(d: &Path) -> Res<()> { std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d).map_err(Fail::from) }
/// A runtime file, all at once.
pub fn write_now(p: &Path, v: &Value) -> Res<()> {
    if let Some(d) = p.parent() { make_private(d)?; }
    let tmp = p.with_file_name(format!("{}.{}.tmp", p.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    std::fs::write(&tmp, dumps(v))?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}
pub fn mtime(p: &Path) -> Option<f64> { std::fs::metadata(p).ok().map(|m| m.mtime() as f64 + m.mtime_nsec() as f64 * 1e-9) }

// ---- the mode that's up, games

pub fn mode_now() -> String { let m = read(&run_dir().join("nimbus-mode-now"), 65536).trim().to_string(); if ["steam", "game", "desktop", "server", "setup"].contains(&m.as_str()) { m } else { String::new() } }
fn processes() -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).map(|e| e.path())
}
fn game_mode_up() -> bool { processes().any(|p| std::fs::read_to_string(p.join("comm")).is_ok_and(|c| matches!(c.trim(), "gamescope" | "gamescope-wl"))) }
/// A game is running in Game Mode (Steam's or Hearth's mark on a process of yours). Nothing switches then.
fn game_running() -> bool {
    processes().filter(|p| std::fs::metadata(p).is_ok_and(|m| m.uid() == uid())).any(|p| std::fs::read(p.join("environ")).is_ok_and(|e| marked_as_game(&e)))
}
fn marked_as_game(env: &[u8]) -> bool {
    env[..env.len().min(65536)].split(|b| *b == 0).any(|v| ["SteamGameId=", "SteamAppId=", "HEARTH_GAME_ID="].iter().any(|k| v.strip_prefix(k.as_bytes()).and_then(<[u8]>::first).is_some_and(|c| (b'1'..=b'9').contains(c))))
}
fn dashboard_up() -> bool {
    let Ok(pid) = read(&run_dir().join("hearth-server-mode.pid"), 100).trim().parse::<i32>() else { return false };
    // SAFETY: signal 0 only asks whether it's there.
    unsafe { libc::kill(pid, 0) == 0 && run_dir().join("hearth-server-dash-up").exists() && mode_now() == "server" }
}

// ---- countdown, results

pub fn countdown_view() -> Value {
    let c = rjson(&rt("countdown.json"));
    if c["action"].is_null() { return Value::Null; }
    let left = num(c.get("deadline")) - now_f();
    let or = |k: &str, d: Value| c.get(k).cloned().unwrap_or(d);
    json!({"to": or("to", "".into()), "what": or("what", "mode".into()), "from": or("from", "".into()), "by": or("by", "".into()),
        "left": crate::common::py_round(left).max(0), "total": or("total", COUNTDOWN_S.into())})
}
/// The file stays, holding {}: the dashboard watches it every second.
fn countdown_clear() { let _ = write_now(&rt("countdown.json"), &json!({})); }
pub fn cancel() -> Value {
    let on = !rjson(&rt("countdown.json"))["action"].is_null();
    if on { countdown_clear(); result("Cancelled on the home screen", true); }
    json!({"cancelled": on})
}
fn result(t: &str, ok: bool) {
    let mut r = list(Some(&rjson(&rt("results.json")))).to_vec();
    r.push(json!({"at": now_f() as i64, "text": cut(t, 200), "ok": ok}));
    let r = r.split_off(r.len().saturating_sub(10));
    let _ = write_now(&rt("results.json"), &r.into());
}

// ---- requests

/// What someone may ask for: only these shapes, checked again before anything happens.
fn clean_request(r: &Value) -> Res<Value> {
    if !r.is_object() { return fail("a JSON object"); }
    let is = |k: &str, of: &[&str]| r[k].as_str().is_some_and(|v| of.contains(&v));
    if r["kind"] == "mode" && is("to", &MODES) { return Ok(json!({"kind": "mode", "to": r["to"]})); }
    if r["kind"] == "power" && is("what", &["sleep", "restart"]) { return Ok(json!({"kind": "power", "what": r["what"]})); }
    if r["kind"] == "service" && is("name", &SERVICES) && is("action", &ACTIONS) { return Ok(json!({"kind": "service", "name": r["name"], "action": r["action"]})); }
    fail("Not something the web page can ask for")
}
/// `hearth-server-mode request`: asked over Hearth Link; the agent does it.
pub fn request(req: &Value) -> Res<Value> {
    let mut r = clean_request(req)?;
    r["from"] = "link".into();
    r["by"] = "".into();
    let d = rt("requests");
    make_private(&d)?;
    let name = format!("{}-{}.json", now_ms(), hex_token(4)?);
    let tmp = d.join(format!(".{name}"));
    std::fs::write(&tmp, dumps(&r))?;
    std::fs::rename(&tmp, d.join(name))?;
    Ok(json!({"sent": true}))
}
#[derive(PartialEq)]
enum Handled { Done, Wait }
/// One request: services at once; a switch or sleep counts down on the home screen when the dashboard is up, never while a
/// game runs, and never away from Desktop Mode (someone may be working there).
fn handle(req: &Value) -> Res<Handled> {
    let r = clean_request(req)?;
    if r["kind"] == "service" {
        let (a, n) = (s_of(r.get("action")), s_of(r.get("name")));
        match service(a, n) { Ok(_) => result(&format!("{n}: {a}"), true), Err(e) => result(&e.0, false) }
        return Ok(Handled::Done);
    }
    let cur = mode_now();
    if r["kind"] == "mode" && (r["to"] == cur.as_str() || (r["to"] == "game" && cur == "steam")) { return Ok(Handled::Done); }
    if cur == "server" && dashboard_up() {
        let from = Some(s_of(req.get("from"))).filter(|f| !f.is_empty()).unwrap_or("web");
        let to = if r["kind"] == "mode" { &r["to"] } else { &r["what"] };
        write_now(&rt("countdown.json"), &json!({"action": r, "to": to, "what": r["kind"], "deadline": now_f() + COUNTDOWN_S as f64, "total": COUNTDOWN_S, "from": from, "by": cut(s_of(req.get("by")), 60)}))?;
        return Ok(Handled::Done);
    }
    if cur == "desktop" { result("Desktop Mode is open on the PC: switch there", false); return Ok(Handled::Done); }
    if game_running() { result("A game is running on the PC: nothing switches until it ends", false); return Ok(Handled::Wait); }
    execute(&r);
    Ok(Handled::Done)
}
fn execute(r: &Value) {
    let said = if r["kind"] == "mode" {
        let to = s_of(r.get("to"));
        go(to).map(|_| format!("Switching to {}", word(to)))
    } else {
        power(s_of(r.get("what"))).map(|_| format!("The PC goes to {}", if r["what"] == "sleep" { "sleep" } else { "restart" }))
    };
    match said { Ok(t) => result(&t, true), Err(e) => result(&e.0, false) }
}
fn word(mode: &str) -> &str { MODE_WORDS.iter().find(|m| m.0 == mode).map_or(mode, |m| m.1) }

/// The requests waiting (oldest first), then the countdown's end. Whether there were any.
fn step() -> bool {
    let waiting: Vec<String> = names(&text(&rt("requests"))).unwrap_or_default().into_iter().filter(|n| n.ends_with(".json") && !n.starts_with('.')).collect();
    for n in &waiting {
        let p = rt("requests").join(n);
        let req = rjson(&p);
        // Gone before it's done: nothing is ever done twice, whatever happens after.
        if let Err(e) = std::fs::remove_file(&p).map_err(Fail::from).and_then(|_| handle(&req)) { result(&e.0, false); }
    }
    let c = rjson(&rt("countdown.json"));
    if c["action"].is_object() && now_f() >= num(c.get("deadline")) {
        countdown_clear();
        match clean_request(&c["action"]) { Ok(r) if r["kind"] != "service" => execute(&r), _ => {} }
    }
    !waiting.is_empty()
}
/// The session's helper, one at a time: requests, the countdown and the schedule at its changes only (so a switch you make
/// yourself is never undone). Ends when Server mode and the web page are both off.
pub fn agent() -> Res<Value> {
    use std::os::fd::AsRawFd;
    make_private(&rt(""))?;
    let lock = std::fs::File::create(rt("agent.lock"))?;
    // SAFETY: a lock on a file we hold open until we end.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { return Ok(json!({"agent": "already running"})); }
    let (mut last, mut tick) = (None::<String>, 0u64);
    loop {
        let asked = step();
        if tick % 30 == 0 {
            let s = peek_settings();
            if s["on"] != true && s["web"]["on"] != true && !asked { return Ok(json!({"agent": "ended"})); }
            last = schedule_step(&s, last);
        }
        tick += 1;
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
/// At a change (the mode it says differs from the last look) ask for that mode; one that has to wait is tried again.
fn schedule_step(s: &Value, last: Option<String>) -> Option<String> {
    let want = if s["on"] == true { schedule_mode(&s["schedule"], local(now_f())) } else { None }?;
    match last {
        None => Some(want),
        Some(l) if l == want => Some(l),
        Some(l) => {
            let r = handle(&json!({"kind": "mode", "to": want, "from": "schedule", "by": "Schedule"}));
            if matches!(r, Ok(Handled::Wait)) { Some(l) } else { Some(want) }
        }
    }
}

// ---- the schedule

pub fn clean_changes(v: &Value) -> Res<Vec<(String, String)>> {
    let items = list(Some(v));
    if !(1..=8).contains(&items.len()) { return fail("1 to 8 changes a day"); }
    let mut out: Vec<(String, String)> = Vec::new();
    for it in items {
        let (at, mode) = (s_of(it.get("at")), s_of(it.get("mode")));
        if !home_server::clock(at) || !MODES.contains(&mode) { return fail("each change needs a time like 18:00 and a mode (server, game or desktop)"); }
        if out.iter().any(|o| o.0 == at) { return fail(format!("two changes at {at}")); }
        out.push((at.into(), mode.into()));
    }
    out.sort();
    Ok(out)
}
type When = chrono::DateTime<chrono::Local>;
fn day_changes(sched: &Value, t: &When) -> Option<Vec<(String, String)>> {
    use chrono::Datelike;
    clean_changes(&sched[if t.weekday().num_days_from_monday() >= 5 { "weekend" } else { "weekday" }]).ok()
}
/// The mode the schedule says for now, or None when it's off or unusable.
pub fn schedule_mode(sched: &Value, t: When) -> Option<String> {
    if sched["on"] != true { return None; }
    let (items, hm) = (day_changes(sched, &t)?, t.format("%H:%M").to_string());
    // Before the first change of the day: the last one's (it runs past midnight).
    items.iter().rev().find(|i| i.0 <= hm).or(items.last()).map(|i| i.1.clone())
}
/// The schedule's next switch from now, or null when it's off.
pub fn next_change(sched: &Value, t: When) -> Value {
    if sched["on"] != true { return Value::Null; }
    let hm = t.format("%H:%M").to_string();
    for add in 0..8i64 {
        let Some(items) = day_changes(sched, &local((t.timestamp() + add * 86400) as f64)) else { return Value::Null };
        for (at, mode) in items {
            if add == 0 && at <= hm { continue; }
            let (h, m) = at.split_once(':').unwrap_or(("0", "0"));
            let h: i32 = h.parse().unwrap_or(0);
            let when = format!("{} at {}:{m} {}{}", word(&mode), if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }, if add == 1 { " tomorrow" } else { "" });
            return json!({"at": at, "mode": mode, "day": add, "text": when});
        }
    }
    Value::Null
}

// ---- switching

/// Switch now. Power limits go back to normal first; Light mode is asked to act right away. nimbus-mode does the switch.
pub fn go(mode: &str) -> Res<Value> {
    if !MODES.contains(&mode) && mode != "logout" { return fail("game, desktop, server or logout"); }
    let _ = idle_power(false);
    // Not the dashboard's own labwc: nimbus-mode finds the mode that's up itself.
    if std::env::var("HEARTH_SERVER_MODE").as_deref() != Ok("1") { for k in ["LABWC_PID", "HEARTH_DESKTOP_PID", "HEARTH_WM"] { std::env::remove_var(k); } }
    let prog = std::env::var("HEARTH_NIMBUS_MODE").ok().filter(|p| !p.is_empty()).or_else(|| which("nimbus-mode").map(|p| text(&p))).unwrap_or_else(|| "/usr/bin/nimbus-mode".into());
    crate::switch::done_once();
    let (code, out, err) = go_run(&[&prog, mode], 20.0);
    if code != 0 {
        let why = [err.trim().to_string(), out.trim().to_string(), code.to_string()].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
        return fail(format!("The switch didn't start ({})", cut(&why, 120)));
    }
    match mode { "game" => spawn(&["nudge", "--wait-game"]), "server" => spawn(&["nudge"]), _ => {} }
    Ok(json!({"switching": mode}))
}
/// The services timer's run now (Light mode: pause for the game, or resume after it). Never fatal.
pub fn nudge(wait_game: bool) -> Value {
    let root = home_server::root_helper();
    if !plan().exists() || !exists(&root) || which("pkexec").is_none() { return json!({"nudged": false}); }
    if wait_game { for _ in 0..40 { if game_mode_up() { break; } std::thread::sleep(std::time::Duration::from_secs(1)); } }
    json!({"nudged": run_ok(&["pkexec", &root, "services", "run"], 150.0)})
}
/// Once after Game Mode (the session moved its mark here): how long you played. The mark goes.
pub fn back() -> Value {
    let mark = run_dir().join("hearth-server-back");
    let Some(t) = mtime(&mark) else { return json!({"back": false}) };
    let _ = std::fs::remove_file(&mark);
    // Steam Game Mode didn't start: the alert says so instead.
    if mtime(&run_dir().join("hearth-steam-mode-failed")).is_some_and(|f| f >= t) { return json!({"back": false, "steamFailed": true}); }
    json!({"back": true, "played": ((now_f() - t) as i64).max(0), "pauses": pauses_view(&home_server::load().into(), &peek_settings())})
}

// ---- services, power

pub fn user_paused() -> Vec<String> { list(Some(&rjson(&rt("paused.json")))).iter().filter_map(Value::as_str).filter(|s| SERVICES.contains(s)).map(String::from).collect() }
/// A pause you make is remembered until you resume it (runtime state, not a setting).
fn remember_pause(action: &str, name: &str) {
    let mut mine = user_paused();
    let has = mine.iter().any(|m| m == name);
    if action == "pause" && !has { mine.push(name.into()); } else if action == "resume" && has { mine.retain(|m| m != name); }
    let _ = write_now(&rt("paused.json"), &json!(mine));
}
/// Restart, pause or resume one service: your own directly, the system's (AI chat, media) through the root helper.
pub fn service(action: &str, name: &str) -> Res<Value> {
    if !ACTIONS.contains(&action) || !SERVICES.contains(&name) { return fail("Unknown service or action"); }
    if name == "team" {
        // AI chat, Pictures and Voices together, each only when it's on.
        let hs = home_server::load();
        let done: Vec<&str> = ["ai", "pictures", "voices"].into_iter().filter(|n| hs.get(*n).is_some_and(|g| g["on"] == true) && service(action, n).is_ok()).collect();
        remember_pause(action, "team");
        return Ok(json!({"ok": true, "service": "team", "action": action, "done": done}));
    }
    let verb = match action { "pause" => "stop", "resume" => "start", _ => "restart" };
    crate::switch::done_once();
    match name {
        "ai" | "media" => {
            if which("pkexec").is_none() { return fail("pkexec is missing"); }
            let (code, out, _) = go_run(&["pkexec", &home_server::root_helper(), "svc", verb, if name == "ai" { "ollama" } else { "jellyfin" }], 60.0);
            let v: Value = out.trim().lines().last().and_then(|l| serde_json::from_str(l).ok()).unwrap_or_default();
            if code != 0 || !truthy(v.get("ok")) { return fail(Some(s_of(v.get("error"))).filter(|e| !e.is_empty()).unwrap_or("That didn't work")); }
        }
        "remote" => {
            if action != "restart" { return fail("Remote desktop can only be restarted here"); }
            if let Some(u) = ["app-dev.lizardbyte.app.Sunshine.service", "sunshine.service"].into_iter().find(|u| home_server::unit_active(u, true)) { run_ok(&["systemctl", "--user", "restart", u], 60.0); }
        }
        _ => {
            let unit = match name { "pictures" => "hearth-comfyui.service", "voices" => "hearth-kokoro.service", "aishare" => "hearth-ai-share.service", _ => "hearth-colibri.service" };
            let (code, _, err) = go_run(&["systemctl", "--user", verb, unit], 60.0);
            if code != 0 { return fail(format!("That didn't work ({})", cut(err.trim(), 100))); }
        }
    }
    remember_pause(action, name);
    Ok(json!({"ok": true, "service": name, "action": action}))
}
pub fn power(what: &str) -> Res<Value> {
    let verb = match what { "sleep" => "suspend", "restart" => "reboot", "off" => "poweroff", _ => return fail("sleep, restart or off") };
    let _ = idle_power(false);
    crate::switch::done_once();
    let (code, _, err) = go_run(&["systemctl", verb], 30.0);
    if code != 0 { return fail(format!("That didn't work ({})", cut(err.trim(), 100))); }
    Ok(json!({"ok": true}))
}
/// Lower power limits while nothing is busy, or exactly back to how they were: what was changed is kept in the runtime
/// folder, so "back" never touches a limit Hearth didn't change.
pub fn idle_power(on: bool) -> Res<Value> {
    let f = rt("idle.json");
    let (st, s, root) = (rjson(&f), peek_settings(), home_server::root_helper());
    let was_on = truthy(st.get("on"));
    let has_power = exists(&helper("hearth-power", &[])[1]);
    let power = |a: &[&str]| go_run(&strs(&helper("hearth-power", a)), 15.0);
    if on {
        if was_on || s["idlePower"] != true { return Ok(json!({"idlePower": was_on})); }
        let mut new = json!({"on": true, "at": now_f() as i64});
        if has_power {
            let (code, out, _) = power(&["status"]);
            let cur = if code == 0 { serde_json::from_str::<Value>(&out).unwrap_or_default()["mode"]["current"].clone() } else { Value::Null };
            if (cur == "balanced" || cur == "performance") && power(&["mode", "power-saver"]).0 == 0 { new["mode"] = cur; }
        }
        if which("nvidia-smi").is_some() && which("pkexec").is_some() && exists(&root) && run_ok(&["pkexec", &root, "gpu-limit", &dumps(&s["gpuWatts"])], 30.0) { new["gpu"] = true.into(); }
        write_now(&f, &new)?;
        return Ok(json!({"idlePower": true}));
    }
    if was_on {
        if let (Some(m @ ("balanced" | "performance")), true) = (st["mode"].as_str(), has_power) { power(&["mode", m]); }
        if truthy(st.get("gpu")) && which("pkexec").is_some() { run_ok(&["pkexec", &root, "gpu-limit", "reset"], 30.0); }
        let _ = std::fs::remove_file(&f);
    }
    Ok(json!({"idlePower": false}))
}
/// After Server mode ended, however it ended: power limits back, the screen on.
pub fn leaving() -> Value {
    let r = idle_power(false).unwrap_or_else(|_| json!({}));
    let _ = std::fs::remove_file(run_dir().join("hearth-server-dash-up"));
    countdown_clear();
    if which("wlopm").is_some() || std::env::var("HEARTH_WM").as_deref() == Ok("kwin") {
        let p = crate::common::files::shell_dir().join("hearth-screen-power");
        run_ok(&["sh", &text(&p), "on"], 12.0);
    }
    r
}
/// The web page's service on or off to match (on only with a PIN set), and the firewall rule for its port made again.
pub fn web_apply() -> Res<Value> {
    let s: Value = load().into();
    let on = s["web"]["on"] == true && has_pin();
    let ctl = |verb: &[&str]| { let mut c = vec!["systemctl", "--user"]; c.extend(verb); go_run(&c, 30.0) };
    let mut r = ctl(&[if on { "enable" } else { "disable" }, "--now", WEB_UNIT]);
    if on && r.0 == 0 { r = ctl(&["restart", WEB_UNIT]); }
    if plan().exists() { go_run(&strs(&helper("hearth-home-server", &["apply"])), 120.0); }
    if on || s["on"] == true { spawn(&["agent"]); }
    if on && r.0 != 0 {
        let first = r.2.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no reason given");
        return fail(format!("The web page didn't start ({}). Turn \"Dashboard web page\" off and on again; if it still doesn't start, restart the PC and use Send logs", cut(first, 160)));
    }
    Ok(json!({"web": if on { "on" } else { "off" }}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn only_these_shapes_are_ever_done() {
        for r in [json!({"kind": "mode", "to": "game", "x": 1}), json!({"kind": "power", "what": "sleep"}), json!({"kind": "service", "name": "ai", "action": "pause"})] { assert!(clean_request(&r).is_ok(), "{r}"); }
        for r in [json!({"kind": "mode", "to": "logout"}), json!({"kind": "power", "what": "off"}), json!({"kind": "service", "name": "ssh", "action": "restart"}),
                  json!({"kind": "service", "name": "ai", "action": "remove"}), json!([]), json!({"kind": ["mode"], "to": "game"}), json!({"to": "game"}), Value::Null] { assert!(clean_request(&r).is_err(), "{r}"); }
    }
    #[test]
    fn the_schedule_runs_past_midnight() {
        let s = json!({"on": true, "weekday": [{"at": "18:00", "mode": "game"}, {"at": "00:30", "mode": "server"}], "weekend": [{"at": "10:00", "mode": "desktop"}]});
        let t = |d, h, m| chrono::Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap();   // the 21st is a Monday
        for (when, want) in [(t(21, 0, 0), "game"), (t(21, 0, 30), "server"), (t(21, 17, 59), "server"), (t(21, 18, 0), "game"), (t(26, 1, 0), "desktop")] { assert_eq!(schedule_mode(&s, when).as_deref(), Some(want)); }
        assert_eq!(next_change(&s, t(21, 18, 0))["text"], "Server mode at 12:30 AM tomorrow");
        assert_eq!(next_change(&s, t(21, 1, 0))["text"], "Game Mode at 6:00 PM");
        assert_eq!(schedule_mode(&json!({"on": true, "weekday": []}), t(21, 1, 0)), None);
    }
    #[test]
    fn a_running_game_is_known_by_its_mark() {
        assert!(marked_as_game(b"A=1\0SteamAppId=730\0B=2"));
        for e in [&b"SteamAppId=0"[..], b"XSteamAppId=730", b"SteamAppId=", b""] { assert!(!marked_as_game(e)); }
    }
}
