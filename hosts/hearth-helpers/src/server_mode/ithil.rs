//! Ithil (Hearth AI) in Server mode, as hearth_ithil.py reads her: her state, settings, sleeps and event log (opened read
//! only). Nothing is ever written there. Starting her, showing her window and putting her to sleep are still the
//! Python one's.

use crate::common::http::get_json;
use crate::common::py::*;
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::path::PathBuf;

fn her_home() -> PathBuf { env_or("HEARTH_AI_HOME", || format!("{}/HearthAI", home()).into()) }
fn file(name: &str) -> Value { std::fs::read(her_home().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// The last rows of one of her lists; a damaged row is left out.
fn lines(name: &str, limit: usize) -> Vec<Value> {
    let t = std::fs::read_to_string(her_home().join(name)).unwrap_or_default();
    let all: Vec<&str> = t.lines().collect();
    all[all.len().saturating_sub(limit)..].iter().filter_map(|l| serde_json::from_str(l).ok()).collect()
}
fn installed() -> bool {
    ["/opt/Hearth AI/hearth-ai", "/usr/bin/hearth-ai", "/usr/local/bin/hearth-ai"].iter().any(|p| which(p).is_some()) || which("hearth-ai").is_some() || her_home().join("state.json").is_file()
}
fn running() -> bool { ask(&["pgrep", "-u", &uid().to_string(), "-f", "hearth-ai"], 3.0).is_some_and(|d| d.ok()) }
fn version() -> String {
    let v = ask(&["dpkg-query", "-W", "-f=${Version}", "hearth-ai"], 3.0).map(|d| d.out.trim().to_string()).unwrap_or_default();
    v.strip_suffix(".0").map(String::from).unwrap_or(v)
}
fn log() -> Option<Connection> {
    let p = her_home().join("events.db");
    if !p.is_file() { return None; }
    let db = Connection::open_with_flags(&p, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    db.busy_timeout(std::time::Duration::from_secs(1)).ok()?;
    Some(db)
}
/// Her log's times are ISO in UTC ("2026-11-15T07:04:05.123Z").
fn iso_ms(ts: &str) -> i64 {
    let Some(base) = ts.get(..19).and_then(|t| chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S").ok()) else { return 0 };
    let frac: String = ts[19..].trim_start_matches('.').trim_end_matches('Z').chars().take(3).collect();
    let ms = if !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit()) { format!("{frac:0<3}").parse().unwrap_or(0) } else { 0 };
    base.and_utc().timestamp() * 1000 + ms
}
/// Any value as Python's str() has it, on one line and at most `n` characters.
fn short(v: &Value, n: usize) -> String {
    let t = if truthy(Some(v)) { text_of(v) } else { String::new() };
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= n { t } else { cut(&t, n - 1) + "…" }
}
fn text_of(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Bool(b) => if *b { "True" } else { "False" }.into(), Value::Null => "None".into(), v => dumps(v) } }
fn two(v: f64) -> f64 { format!("{v:.2}").parse().unwrap_or(v) }

/// Her real log entries in the window (0 hours: her whole life), as the parts of the 3D brain show them.
pub fn brain(hours: f64) -> Value {
    let to = (now_f() * 1000.0) as i64;
    let window = if hours == 0.0 { 24.0 } else { hours.max(1.0) };
    let mut from = to - (window * 3_600_000.0) as i64;
    let Some(db) = log() else { return json!({"from": from, "to": to, "events": [], "moods": [], "sleeps": []}) };
    if hours == 0.0 {
        from = db.query_row("SELECT ts FROM events ORDER BY id LIMIT 1", [], |r| r.get::<_, String>(0)).map(|t| iso_ms(&t).min(to - 60000)).unwrap_or(to - 3_600_000);
    }
    type Row = (i64, String, String, String, Option<String>, Option<i64>);
    let mut rows: Vec<Row> = db.prepare("SELECT id, ts, actor, kind, body, ref_id FROM events ORDER BY id DESC LIMIT 6000")
        .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect()).unwrap_or_default();
    rows.reverse();
    let (mut ev, mut moods, mut sleeps): (Vec<Value>, Vec<Value>, Vec<Value>) = Default::default();
    for (id, ts, actor, kind, body, on) in rows {
        let ms = iso_ms(&ts);
        if ms < from { continue; }
        let b: Value = body.and_then(|b| serde_json::from_str(&b).ok()).unwrap_or_default();
        let on = on.map(|n| n.to_string()).unwrap_or_else(|| "None".into());
        let has = |k: &str| truthy(Some(&b[k]));
        let spaced = |k: &str| if b[k].is_null() { String::new() } else { text_of(&b[k]).replace('_', " ") };
        let mut add = |ms: i64, part: &str, text: String, mark: &[&str]| {
            let mut e = json!({"id": id, "ms": ms, "reg": part, "text": text});
            for m in mark { e[*m] = true.into(); }
            ev.push(e);
        };
        match kind.as_str() {
            "owner.message" => add(ms, "senses", format!("He said: {}", short(&b["text"], 70)), &["turn"]),
            "ithil.message" => {
                add(ms - 1200, "workspace", "Broadcast to every part".into(), &["bc", "quiet"]);
                add(ms - 800, "confidence", "Claims tagged: remembered / summary / guess".into(), &[]);
                add(ms - 300, "gate", "Gate: reply allowed".into(), &[]);
                add(ms, "workspace", format!("Replies: {}", short(&b["text"], 70)), &[]);
                add(ms + 300, "memory", format!("Event #{id} written (passed the gate)"), &[]);
            }
            "system.input" if has("observedKind") => add(ms, "prediction", format!("His reply was: {}", spaced("observedKind")), &[]),
            "system.input" if has("allowed") => add(ms, "gate", format!("Gate: {} allowed", text_of(&b["allowed"])), &[]),
            "system.input" if b["applied"] == "settings" => add(ms, "gate", format!("Your signed setting applied: {}", short(&b["key"], 40)), &[]),
            "system.input" if has("from") => add(ms, "senses", format!("{}: {}", short(&b["from"], 20), short(&b["text"], 70)), &["turn"]),
            "memory.pin" => add(ms, "knowledge", format!("{}{}", if actor == "owner" { "You pinned: " } else { "Kept: " }, short(&b["value"], 60)), &[]),
            "memory.correct" => add(ms, "knowledge", format!("Correction to #{on} (new entry)"), &[]),
            "memory.delete" => add(ms, "memory", format!("You marked #{on} deleted (still in the log)"), &[]),
            "owner.restore" => add(ms, "memory", format!("You restored #{on}"), &[]),
            "owner.purge" => add(ms, "memory", format!("You erased #{on} (words wiped)"), &[]),
            "memory.forget" => add(ms, "sleep", format!("Marked #{on} \"forget\" (left out of search; nothing erased)"), &[]),
            "reflection" if has("sleep") => add(ms, "knowledge", format!("Sleep summary: {}", short(&b["text"], 70)), &[]),
            "reflection" if has("field") => add(ms, "selfmodel", format!("Self-model: {}", short(&format!("{}: {}", text_of(&b["field"]), text_of(&b["value"])).into(), 70)), &[]),
            "reflection" => add(ms, "selfmodel", format!("Reflection: {}", short(&b["text"], 70)), &[]),
            "mood.snapshot" => {
                moods.push(json!({"ms": ms, "energy": b["energy"], "social": b["social"], "curiosity": b["curiosity"], "stability": b["stability"]}));
                add(ms, "needs", format!("Needs by fixed rules: energy {:.2}, curiosity {:.2}", num(Some(&b["energy"])), num(Some(&b["curiosity"]))), &["quiet"]);
            }
            "gate.reject" => add(ms, "gate", format!("Gate: BLOCKED (hard limit: {}) · {}", spaced("limit"), if b["effect"].is_null() { String::new() } else { text_of(&b["effect"]) }), &["block"]),
            _ => {}
        }
    }
    for s in lines("sleeps.jsonl", 400) {
        let (a, z) = slept(&s);
        if z < from { continue; }
        sleeps.push(json!({"from": a, "to": z}));
        ev.push(json!({"id": format!("s{a}"), "ms": a, "reg": "sleep", "text": "Sleep cycle starts"}));
        if z > a { ev.push(json!({"id": format!("w{z}"), "ms": z, "reg": "sleep", "text": "Wakes up"})); }
    }
    ev.sort_by_key(|e| e["ms"].as_i64());
    let ev = ev.split_off(ev.len().saturating_sub(4000));
    json!({"from": from, "to": to, "events": ev, "moods": moods, "sleeps": sleeps})
}
fn slept(s: &Value) -> (i64, i64) {
    let a = num(Some(&s["at"])) as i64;
    (a, if truthy(Some(&s["end"])) { num(Some(&s["end"])) as i64 } else { a })
}

/// Her model is in memory: Ollama's, or Colibri's while it serves it.
fn loaded(model: &str) -> bool {
    let base = |n: &str| n.split(':').next().unwrap_or("").to_string();
    let ps = get_json(11434, "/api/ps", 1.5).unwrap_or_default();
    if list(ps.get("models")).iter().map(|m| if truthy(Some(&m["name"])) { s_of(m.get("name")) } else { s_of(m.get("model")) }).any(|n| n == model || base(n) == base(model)) { return true; }
    let c = get_json(11440, "/v1/models", 1.5).unwrap_or_default();
    list(c.get("data")).iter().any(|m| m["id"] == model)
}
fn ago(t: f64, now: f64) -> String {
    match ((now - t).max(0.0) / 60.0).floor() as i64 {
        0 => "just now".into(), m @ 1..60 => format!("{m} min ago"), m if m / 60 < 24 => format!("{} h ago", m / 60), m => format!("{} days ago", m / 1440),
    }
}
/// Her mood words from her needs, by the same rules as her app.
fn mood(n: &Obj) -> String {
    let v = |k: &str, d: f64| n.get(k).map_or(d, |x| num(Some(x)));
    let mut out = Vec::new();
    if v("energy", 1.0) < 0.35 { out.push("tired"); } else if v("energy", 0.0) > 0.75 { out.push("rested"); }
    if v("curiosity", 0.0) > 0.65 { out.push("curious"); }
    if v("stability", 1.0) < 0.5 { out.push("unsettled"); }
    if out.is_empty() { "steady".into() } else { out.join(", ") }
}

/// Everything the tile and the opened view show, or None when she isn't on this PC.
pub fn view(now: f64) -> Option<Value> {
    if !installed() { return None; }
    let (st, se, up) = (file("state.json"), file("settings.json"), running());
    let (mut needs, mut talks, mut memories, mut blocks) = (Obj::new(), 0, 0, 0);
    let day0 = super::day_start(now) * 1000;
    if let Some(db) = log() {
        let last: Option<String> = db.query_row("SELECT body FROM events WHERE kind = 'mood.snapshot' AND purged = 0 ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).ok().flatten();
        needs = last.and_then(|b| serde_json::from_str::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default().into_iter().filter(|(_, v)| v.is_number() || v.is_boolean()).collect();
        let today: Vec<(String, String)> = db.prepare("SELECT ts, kind FROM events WHERE kind IN ('owner.message', 'memory.pin', 'gate.reject') ORDER BY id DESC LIMIT 3000")
            .and_then(|mut q| q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).unwrap_or_default();
        for (_, k) in today.iter().take_while(|(ts, _)| iso_ms(ts) >= day0) { match k.as_str() { "owner.message" => talks += 1, "memory.pin" => memories += 1, _ => blocks += 1 } }
    }
    let or = |v: &Value, d: &str| if truthy(Some(v)) { v.clone() } else { d.into() };
    let name = or(&st["name"], "Ithil");
    let asleep = st["status"] == "sleeping";
    let focus = [&st["spotlight"]["label"], &st["current"]["wants"]].into_iter().find(|v| truthy(Some(v))).cloned().unwrap_or_default();
    let model = or(&se["chatModel"], "");
    let last_reply = lines("chat.jsonl", 200).into_iter().rev().find(|m| m["role"] == "ithil" && !truthy(Some(&m["error"])));
    let mut seen: Vec<(String, Value)> = file("link-clients.json").as_object().cloned().unwrap_or_default().into_iter().filter(|(k, v)| v.is_object() && k != "Hearth Server mode").collect();
    seen.sort_by_key(|(_, e)| -(num(Some(&e["at"])) as i64));
    let mut reach: Vec<Value> = seen.iter().map(|(n, e)| {
        let at = num(Some(&e["at"])).trunc();
        let chip = if now * 1000.0 - at < 600_000.0 { "Connected".into() } else { format!("Seen {}", ago(at / 1000.0, now)) };
        json!({"name": n, "via": or(&e["via"], ""), "chip": chip + if e["via"] == "Tailscale" { " · over Tailscale" } else { "" }, "ok": true})
    }).collect();
    let allowed = se["allowCommandCenter"] != false;
    if reach.is_empty() { reach.push(json!({"name": "AI Command Center", "via": "", "chip": if allowed { "Allowed" } else { "Turned off in her settings" }, "ok": allowed})); }
    reach.push(json!({"name": "Anything not yours", "via": "", "chip": "Never", "ok": false, "never": true}));
    let sleep_line = lines("sleeps.jsonl", 5).pop().filter(|s| now * 1000.0 - (slept(s).1 as f64) < 18.0 * 3_600_000.0).map(|s| {
        let (a, z) = slept(&s);
        let hm = |ms: i64| super::local(ms as f64 / 1000.0).format("%H:%M").to_string();
        let mut bits = Vec::new();
        if !s["replayed"].is_null() { bits.push(format!("{} moments replayed", num(Some(&s["replayed"])) as i64)); }
        if !s["energyBefore"].is_null() && !s["energyAfter"].is_null() {
            let e = |k: &str| format!("{:.2}", num(Some(&s[k]))).trim_start_matches('0').to_string();
            bits.push(format!("energy {} → {}", e("energyBefore"), e("energyAfter")));
        }
        json!([format!("{} slept {}–{}", text_of(&name), hm(a), hm(z)), bits.join(", ")])
    });
    let rounded: Obj = ["energy", "social", "curiosity", "stability"].iter().map(|k| (k.to_string(), match needs.get(*k) { Some(v) => two(num(Some(v))).into(), None => 0.into() })).collect();
    Some(json!({"name": name, "version": version(), "running": up, "state": if !up { "off" } else if asleep { "asleep" } else { "awake" },
        "chip": if !up { "Not running" } else if asleep { "Asleep" } else { "Awake" }, "mood": if needs.is_empty() { or(&st["current"]["mood"], "") } else { mood(&needs).into() },
        "focus": short(&focus, 60), "needs": if needs.is_empty() { Value::Null } else { rounded.into() }, "brainModel": model, "brainLoaded": up && truthy(Some(&model)) && loaded(s_of(Some(&model))),
        "answered": last_reply.filter(|m| truthy(Some(&m["at"]))).map(|m| ago(num(Some(&m["at"])).trunc() / 1000.0, now)).unwrap_or_default(),
        "today": {"talks": talks, "memories": memories, "blocks": blocks}, "sleepTime": or(&se["sleepTime"], ""), "address": format!("http://{}:47860", hostname()), "reach": reach, "sleepLine": sleep_line}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_times_and_words() {
        assert_eq!(iso_ms("2026-11-15T07:04:05.123Z"), 1_794_726_245_123);
        assert_eq!(iso_ms("2026-11-15T07:04:05.5Z") % 1000, 500);
        assert_eq!(iso_ms("nonsense é that is long enough"), 0);
        assert_eq!(short(&json!("  a\n b  "), 70), "a b");
        assert_eq!(short(&json!("é".repeat(80)), 70).chars().count(), 70);
        assert_eq!(ago(0.0, 3600.0 * 50.0), "2 days ago");
    }
}
