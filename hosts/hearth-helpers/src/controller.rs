//! hearth-controller: the built-in controller's kind (Xbox, DualSense…) and the Nintendo layout, through Handheld Daemon.
//! InputPlumber (Bazzite's way, single buttons too) isn't on Hearth OS any more: where it does run, the Python one does it.

use crate::common::{files, json::*, os_error, run, settings, value::truthy};
use crate::{hhd, out, switch};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

#[rustfmt::skip]
const LABELS: [(&str, &str); 22] = [
    ("South", "A"), ("East", "B"), ("West", "X"), ("North", "Y"), ("LeftBumper", "LB"), ("RightBumper", "RB"), ("Select", "View"), ("Start", "Menu"),
    ("Guide", "Guide (Xbox)"), ("LeftStick", "Left stick click"), ("RightStick", "Right stick click"), ("DPadUp", "D-pad up"), ("DPadDown", "D-pad down"),
    ("DPadLeft", "D-pad left"), ("DPadRight", "D-pad right"), ("LeftPaddle1", "Left back button"), ("RightPaddle1", "Right back button"),
    ("LeftPaddle2", "Left back button 2"), ("RightPaddle2", "Right back button 2"), ("QuickAccess", "Quick Access button"),
    ("QuickAccess2", "Quick Access button (hold)"), ("Keyboard", "Keyboard button"),
];
/// The first ones every controller has.
const ALWAYS: usize = 15;
#[rustfmt::skip]
const KEYS: [(&str, &str); 13] = [
    ("key:KeyEnter", "Enter"), ("key:KeyEsc", "Esc"), ("key:KeySpace", "Space"), ("key:KeyTab", "Tab"), ("key:KeyLeftAlt+KeyTab", "Alt + Tab (switch apps)"),
    ("key:KeyLeftMeta", "Super (Windows key)"), ("key:KeyUp", "Arrow up"), ("key:KeyDown", "Arrow down"), ("key:KeyLeft", "Arrow left"),
    ("key:KeyRight", "Arrow right"), ("key:KeyPageUp", "Page up"), ("key:KeyPageDown", "Page down"), ("key:KeyF11", "F11 (full screen)"),
];
#[rustfmt::skip]
const TYPES: [(&str, &str, &str); 6] = [
    ("", "Automatic", "Whatever InputPlumber picks for this device"), ("xbox-elite", "Xbox Elite", "Back buttons work in most games"),
    ("xbox-series", "Xbox Series", "A standard Xbox controller"), ("ds5", "DualSense", "PlayStation button prompts in games that have them"),
    ("ds5-edge", "DualSense Edge", "DualSense with back buttons"), ("deck", "Steam Deck", "Best with Steam Input"),
];
const NINTENDO: [(&str, &str); 4] = [("South", "East"), ("East", "South"), ("West", "North"), ("North", "West")];
const ONE_BUTTON: &str = "Handheld Daemon runs this controller, and it can't change single buttons from outside. Here you can pick the controller type and the Nintendo layout; more under Handheld Daemon below.";

/// Each kind → its emulation modes, the first one this device offers wins, and what its back buttons are then.
fn modes_of(kind: &str) -> &'static [(&'static str, Option<&'static str>)] {
    match kind {
        "xbox-series" => &[("uinput", None)],
        "xbox-elite" => &[("xbox_elite", None), ("uinput", Some("steam_input"))],
        "ds5" => &[("dualsense", Some("touchpad"))],
        "ds5-edge" => &[("dualsense", Some("steam_input"))],
        "deck" => &[("hori_steam", None)],
        _ => &[],
    }
}
fn pick(kind: &str, modes: &[String]) -> Option<(&'static str, Option<&'static str>)> { modes_of(kind).iter().copied().find(|m| modes.iter().any(|x| x == m.0)) }

struct Conf { map: Map<String, Value>, target: String }
fn conf_path() -> PathBuf { files::config_dir().join("controller.json") }
fn load() -> Conf {
    let c = settings::read_json(&conf_path());
    Conf { map: c["map"].as_object().cloned().unwrap_or_default(), target: if truthy(&c["target"]) { crate::common::value::py_str(&c["target"]) } else { String::new() } }
}
impl Conf {
    fn json(&self) -> Value { json!({"map": self.map, "target": self.target}) }
    /// Merged into the latest file: what this version doesn't know (or another window changed) stays.
    fn save(&self) -> Result<(), String> { settings::merge_json(&conf_path(), &self.json().as_object().cloned().unwrap_or_default()).map(|_| ()).map_err(|e| os_error(&e)) }
}

fn choices(o: &mut Map<String, Value>) {
    let named = |k: &str, l: &str, kind: &str| json!({"id": k, "label": l, "kind": kind});
    let mut targets: Vec<Value> = LABELS.iter().map(|(k, l)| named(k, l, "button")).collect();
    targets.push(named("Screenshot", "Screenshot", "button"));
    targets.extend(KEYS.iter().map(|(k, l)| named(k, l, "key")));
    targets.push(named("none", "Nothing (turn the button off)", "none"));
    o.insert("buttons".into(), LABELS[..ALWAYS].iter().map(|(k, l)| json!({"id": k, "label": l})).collect());
    o.insert("targets".into(), targets.into());
    o.insert("types".into(), TYPES.iter().map(|(i, l, s)| json!({"id": i, "label": l, "sub": s})).collect());
}

/// What Handheld Daemon had chosen for each device before Hearth first changed it (what Automatic goes back to).
fn originals_path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| files::home().join(".local/state")).join("nimbus/hhd-controller.json")
}
fn originals() -> Map<String, Value> { std::fs::read(originals_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

fn hhd_status() -> Result<Value, String> {
    let (st, sets) = (hhd::state(false)?, hhd::settings()?);
    let devs = hhd::controllers(&st, &sets);
    let mut o = Map::new();
    let list: Vec<Value> = devs.iter().map(|d| json!({"path": format!("hhd:controllers.{}", d.key), "name": format!("{} (Handheld Daemon)", d.name),
        "profile": if truthy(&d.mode) { d.mode.clone() } else { "".into() }, "capabilities": []})).collect();
    let error = if devs.is_empty() { json!("Handheld Daemon doesn't manage a controller here") } else { Value::Null };
    for (k, v) in [("available", json!(!devs.is_empty())), ("backend", json!("hhd")), ("config", load().json()), ("error", error), ("devices", list.into())] { o.insert(k.into(), v); }
    choices(&mut o);
    let modes: Vec<String> = devs.iter().flat_map(|d| d.modes.clone()).collect();
    let types: Vec<Value> = TYPES.iter().filter(|t| t.0.is_empty() || pick(t.0, &modes).is_some())
        .map(|(i, l, s)| json!({"id": i, "label": l, "sub": if i.is_empty() { "Handheld Daemon's choice for this device" } else { s }})).collect();
    o.insert("buttons".into(), json!([]));   // single buttons: not through Handheld Daemon
    o.insert("types".into(), types.into());
    o.insert("nintendo".into(), devs.iter().any(|d| truthy(&d.nintendo)).into());
    o.insert("note".into(), ONE_BUTTON.into());
    Ok(Value::Object(o))
}

/// The settings that make a device match yours, without what already does. The Nintendo layout only when it's part of your
/// settings (or on reset), so a choice made in Handheld Daemon's own settings isn't undone by picking a kind here.
fn changes(d: &hhd::Controller, c: &Conf, now: &Map<String, Value>, original: Option<&Value>, reset: bool) -> Vec<(String, Value)> {
    let base = format!("controllers.{}", d.key);
    let mode = format!("{base}.{}", d.mode_key);
    let mut ch = Vec::new();
    if let Some((m, paddles)) = pick(&c.target, &d.modes) {
        ch.push((format!("{mode}.mode"), json!(m)));
        let has = d.children.iter().any(|x| x.0 == m && x.1.iter().any(|k| k == "paddles_as"));
        if let Some(p) = paddles.filter(|_| has) { ch.push((format!("{mode}.{m}.paddles_as"), json!(p))); }
    } else if let Some(o) = original.filter(|o| c.target.is_empty() && d.modes.iter().any(|m| *o == m)) { ch.push((format!("{mode}.mode"), o.clone())); }
    if !d.nintendo.is_null() && (reset || NINTENDO.iter().any(|n| c.map.contains_key(n.0))) {
        ch.push((format!("{base}.nintendo_mode"), json!(NINTENDO.iter().all(|(k, v)| c.map.get(*k) == Some(&json!(v))))));
    }
    ch.retain(|(k, v)| now.get(k) != Some(v));
    ch
}
fn hhd_apply(c: &Conf, forget: bool) -> Result<(), String> {
    let st = hhd::state(false)?;
    let devs = hhd::controllers(&st, &hhd::settings()?);
    if devs.is_empty() { return Err("Handheld Daemon doesn't manage a controller here".into()); }
    let (now, mut orig, mut all) = (hhd::unroll(&st), originals(), Map::new());
    for d in &devs {
        let ch = changes(d, c, &now, orig.get(&d.key), forget);
        // Remembered before the first change.
        if ch.iter().any(|(k, v)| k.ends_with(&format!("{}.mode", d.mode_key)) && truthy(v)) && !orig.contains_key(&d.key) && truthy(&d.mode) { orig.insert(d.key.clone(), d.mode.clone()); }
        all.extend(ch);
    }
    if !forget && !orig.is_empty() { settings::write_text(&originals_path(), &(dumps_utf8(&Value::Object(orig)) + "\n")).map_err(|e| os_error(&e))?; }
    if !all.is_empty() { hhd::set_state(all)?; }
    if forget { let _ = std::fs::remove_file(originals_path()); }
    Ok(())
}

/// Whether InputPlumber runs here, or what was said instead.
fn inputplumber() -> Result<(), String> {
    match run::run(&["busctl", "--system", "--list", "tree", "org.shadowblip.InputPlumber"], 10.0) {
        Ok(d) if d.ok() => Ok(()),
        Ok(d) => Err(Some(if d.err.is_empty() { d.out } else { d.err }.trim().to_string()).filter(|e| !e.is_empty()).unwrap_or_else(|| "busctl failed".into())),
        Err(run::Failed::Start(e)) => Err(format!("{}: 'busctl'", os_error(&e))),
        Err(e) => Err(e.to_string()),
    }
}
fn last_line(s: &str) -> &str { s.lines().last().unwrap_or(s) }

fn status(no_inputplumber: &str) -> Value {
    let error = if hhd::available() {
        match hhd_status() { Ok(v) => return v, Err(e) => format!("Handheld Daemon: {}", last_line(&e)) }
    } else { last_line(no_inputplumber).to_string() };
    let mut o = Map::new();
    for (k, v) in [("available", json!(false)), ("devices", json!([])), ("config", load().json()), ("error", error.into())] { o.insert(k.into(), v); }
    choices(&mut o);
    Value::Object(o)
}

/// Keeps InputPlumber's settings applied. Where that isn't installed there's nothing to keep: a look now and then.
fn watch() -> i32 {
    loop {
        let there = run::which("inputplumber").is_some() || std::path::Path::new("/usr/share/inputplumber").exists();
        if there && inputplumber().is_ok() { return switch::python_does_this(); }
        std::thread::sleep(std::time::Duration::from_secs(if there { 5 } else { 60 }));
    }
}

fn act(a: &[&str], ip: &str) -> Result<Value, String> {
    let apply = |c: &Conf| if hhd::available() { hhd_apply(c, false) } else { Err(ip.to_string()) };
    match a {
        ["apply"] => { apply(&load())?; return Ok(json!({"ok": true})); }
        ["reset"] => {
            let _ = std::fs::remove_file(conf_path());
            if !hhd::available() { return Err(ip.into()); }
            hhd_apply(&Conf { map: Map::new(), target: String::new() }, true)?;
        }
        ["set", b, to @ ..] => {
            let to = to.first().copied().unwrap_or("");
            if !LABELS.iter().any(|l| l.0 == *b) { return Err(format!("unknown button {b}")); }
            if !["", "none", "Screenshot"].contains(&to) && !LABELS.iter().chain(&KEYS).any(|l| l.0 == to) { return Err(format!("unknown target {to}")); }
            if hhd::available() { return Err(ONE_BUTTON.into()); }
            let mut c = load();
            if to.is_empty() || to == *b { c.map.shift_remove(*b); } else { c.map.insert(b.to_string(), to.into()); }
            c.save()?;
            return Err(ip.into());
        }
        ["type", kind @ ..] => {
            let kind = kind.first().copied().unwrap_or("");
            if !kind.is_empty() && !TYPES.iter().any(|t| t.0 == kind) { return Err(format!("unknown controller type {kind}")); }
            let mut c = load();
            c.target = kind.into();
            c.save()?;
            apply(&c)?;
        }
        ["preset", name] => {
            let mut c = load();
            match *name {
                "nintendo" => for (k, v) in NINTENDO { c.map.insert(k.into(), v.into()); },
                // Back where they are: "A is A" for the moment of applying, so Handheld Daemon turns its Nintendo layout off too.
                "standard" => for (k, v) in NINTENDO { if c.map.get(k).is_none_or(|x| x.is_null() || x == v) { c.map.insert(k.into(), k.into()); } },
                n => return Err(format!("unknown preset {n}")),
            }
            c.save()?;
            let r = apply(&c);
            c.map.retain(|k, v| v != k);
            c.save()?;
            r?;
        }
        _ => {}
    }
    Ok(status(ip))
}

pub fn stays(a: &[String]) -> bool { a.len() == 1 && a[0] == "watch" }

pub fn run(a: &[String]) -> i32 {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a[..] {
        ["watch"] => return watch(),
        [] | ["status"] | ["apply"] | ["reset"] | ["set", _] | ["set", _, _] | ["type"] | ["type", _] | ["preset", _] => {}
        _ => { out!("usage: hearth-controller status|apply|reset|watch | set BUTTON [TO] | type [TYPE] | preset nintendo|standard"); return 2; }
    }
    let Err(ip) = inputplumber() else { return switch::python_does_this() };
    match act(&a, &ip) { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {}", last_line(&e)); 1 } }
}
