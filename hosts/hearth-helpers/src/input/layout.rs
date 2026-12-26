//! Controller layouts (version 2; version 1 files are changed into it) and typing. Checked strictly: known controls, keys from
//! input-layouts.json, numbers in range; an action can only press keys, click, scroll, switch sets and layers, turn gyro
//! aiming on or open the radial menu. The same rules and words as the Python hearth-input's validate_layout.

use crate::common::{digits, value::*};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::rc::Rc;

pub type Res<T> = Result<T, String>;
type Obj = Map<String, Value>;
pub const DPAD: [&str; 4] = ["up", "down", "left", "right"];
pub const TRIGGERS: [&str; 2] = ["lt", "rt"];

pub fn mouse_code(b: &str) -> Option<&'static str> { Some(match b { "left" => "BTN_LEFT", "right" => "BTN_RIGHT", "middle" => "BTN_MIDDLE", "back" => "BTN_SIDE", "forward" => "BTN_EXTRA", _ => return None }) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gyro { Toggle, Hold, Ratchet }
#[derive(Clone, PartialEq, Debug)]
pub enum Does { Nothing, Keys(Vec<String>), Mouse(Vec<String>), Scroll(i32, i32), Gyro(Gyro), Radial, Layer(String), LayerToggle(String), Set(String) }
#[derive(Clone, PartialEq, Debug)]
pub struct Action { pub does: Does, pub raw: String }
impl Action {
    fn nothing() -> Action { Action { does: Does::Nothing, raw: "none".into() } }
    pub fn presses(&self) -> bool { matches!(self.does, Does::Keys(_) | Does::Mouse(_)) }
    fn simple(&self) -> bool { self.presses() || matches!(self.does, Does::Nothing | Does::Scroll(..)) }
}
#[derive(Clone, Debug)]
pub struct Binding {
    pub press: Action, pub hold: Option<Action>, pub double: Option<Action>, pub release: Option<Action>, pub chords: Vec<(String, Action, bool)>,
    pub turbo: bool, pub hold_turbo: bool, pub double_turbo: bool, pub toggle: bool, pub threshold: f64,
}
impl Binding {
    fn empty() -> Binding { Binding { press: Action::nothing(), hold: None, double: None, release: None, chords: Vec::new(), turbo: false, hold_turbo: false, double_turbo: false, toggle: false, threshold: 0.5 } }
}
#[derive(Clone, Debug)]
pub struct Stick { pub mode: String, pub dirs: Vec<Action>, pub threshold: f64, pub sensitivity: f64, pub deadzone: f64, pub outer: f64, pub curve: f64, pub invert_x: bool, pub invert_y: bool, pub turn: i64 }
#[derive(Clone, Debug)]
pub struct GyroCfg { pub sensitivity: f64, pub deadzone: f64, pub invert_x: bool, pub invert_y: bool, pub start_on: bool, pub when: String, pub axis: String }
/// A set of controls: the default set, another one, or a layer (only what it changes).
#[derive(Clone, Debug)]
pub struct Group { pub id: String, pub name: String, pub buttons: Vec<(String, Rc<Binding>)>, pub sticks: Vec<(String, Rc<Stick>)>, pub gyro: Option<GyroCfg> }
#[derive(Clone, Debug)]
pub struct Layout { pub base: String, pub main: Group, pub gyro: GyroCfg, pub sets: Vec<Group>, pub layers: Vec<Group>, pub radial: Vec<Action>, pub hold_ms: i64, pub double_ms: i64, pub turbo_hz: f64 }

// ---------------------------------------------------------------------- the tables (input-layouts.json, osk-keymap.json)
pub struct Tables { keys: Obj, mouse: Obj, scroll: Obj, pub buttons: Vec<String>, sticks: Vec<String>, templates: Vec<String>, limits: Value, letters: String, layouts: Obj }

impl Tables {
    pub fn load(dir: &Path) -> Res<Tables> {
        let t: Value = std::fs::read(dir.join("input-layouts.json")).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())).map_err(|e| format!("input-layouts.json: {e}"))?;
        let pairs = |v: &Value| -> Obj { v.as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].clone()))).collect() };
        let ids = |v: &Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x[0].as_str().map(String::from)).collect() };
        let km: Value = std::fs::read(dir.join("osk-keymap.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({"letters": "abcdefghijklmnopqrstuvwxyz", "layouts": {"us": {}}}));
        Ok(Tables {
            keys: t["keys"].as_array().into_iter().flatten().flat_map(|g| pairs(&g["keys"])).collect(), mouse: pairs(&t["mouse"]), scroll: pairs(&t["scroll"]), buttons: ids(&t["buttons"]), sticks: ids(&t["sticks"]),
            templates: t["templates"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str().map(String::from)).collect(), limits: t["limits"].clone(),
            letters: text(&km["letters"]), layouts: km["layouts"].as_object().cloned().unwrap_or_default(),
        })
    }
    fn most(&self, k: &str) -> usize { self.limits[k].as_u64().unwrap_or(0) as usize }

    /// Every key a layout or the typing can press.
    pub fn key_names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.keys.keys().map(|k| format!("KEY_{k}")).chain(self.letters.chars().map(|c| format!("KEY_{}", c.to_ascii_uppercase())))
            .chain(SPECIAL.iter().chain(&MODS).map(|k| k.1.to_string())).collect();
        for t in self.layouts.values().filter_map(Value::as_object) {
            v.extend(t.iter().filter(|(k, _)| !k.starts_with('_')).filter_map(|(_, s)| s.as_str()).map(|s| format!("KEY_{}", s.rsplit('+').next().unwrap_or(s))));
        }
        v.sort();
        v.dedup();
        v
    }

    // ------------------------------------------------------------------ typing
    /// The table for a layout name ("de", "fr,us", "de(nodeadkeys)": its first), US if it's not known.
    pub fn layout(&self, name: &str) -> (String, &Value) {
        let n = if name.is_empty() { "us" } else { name };
        let n = n.split(',').next().unwrap_or("").split('(').next().unwrap_or("").trim().to_lowercase();
        let known = (2..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_lowercase());
        match self.layouts.get(&n).filter(|_| known) {
            None => ("us".into(), self.layouts.get("us").unwrap_or(&Value::Null)),
            Some(t) => { let same = t["_same"].as_str().map(|s| self.layouts.get(s).unwrap_or(&Value::Null)); (n, same.unwrap_or(t)) }
        }
    }
    /// The keys that type a character on this layout (modifiers first); None: it can't be typed.
    pub fn char_keys(&self, c: char, layout: &str) -> Option<Vec<String>> {
        match c { ' ' => return Some(vec!["KEY_SPACE".into()]), '\n' => return Some(vec!["KEY_ENTER".into()]), '\t' => return Some(vec!["KEY_TAB".into()]), _ => {} }
        let t = self.layout(layout).1;
        let (mut spec, mut shift) = (t[c.to_string()].as_str().map(String::from), false);
        if spec.is_none() {
            let low = c.to_lowercase().to_string();
            if low.chars().count() != 1 || !self.letters.contains(&low) { return None; }
            spec = Some(t[&low].as_str().map(String::from).unwrap_or_else(|| low.to_uppercase()));
            shift = low != c.to_string();
        }
        let spec = spec?;
        if shift && spec.contains('+') { return None; }   // the capital of a shifted or AltGr character
        let mut p: Vec<&str> = spec.split('+').collect();
        let key = p.pop()?;
        let mut out: Vec<String> = Vec::new();
        if shift { out.push("KEY_LEFTSHIFT".into()); }
        for m in p { out.push(modifier(m)?.into()); }
        out.push(format!("KEY_{key}"));
        Some(out)
    }

    // ------------------------------------------------------------------ what an action is called
    pub fn label(&self, a: &Action) -> String {
        let r = a.raw.as_str();
        let of = |t: &Obj, k: &str| t.get(k).map(text).unwrap_or_else(|| r.to_string());
        match &a.does {
            Does::Nothing => "Nothing".into(),
            Does::Radial => "Radial menu".into(),
            Does::Gyro(Gyro::Toggle) => "Gyro aiming on/off".into(),
            Does::Gyro(Gyro::Hold) => "Gyro aiming (hold)".into(),
            Does::Gyro(Gyro::Ratchet) => "Gyro off while held (ratchet)".into(),
            Does::Keys(_) => r[4..].split('+').map(|k| self.keys.get(k).map(text).unwrap_or_else(|| k.into())).collect::<Vec<_>>().join(" + "),
            Does::Mouse(_) => of(&self.mouse, &r[6..]),
            Does::Scroll(..) => of(&self.scroll, &r[7..]),
            Does::Layer(l) => format!("Layer {l} (hold)"),
            Does::LayerToggle(l) => format!("Layer {l} on/off"),
            Does::Set(s) => format!("Action set {s}"),
        }
    }
}
const SPECIAL: [(&str, &str); 12] = [("space", "KEY_SPACE"), ("bksp", "KEY_BACKSPACE"), ("tab", "KEY_TAB"), ("enter", "KEY_ENTER"), ("esc", "KEY_ESC"), ("up", "KEY_UP"), ("down", "KEY_DOWN"), ("left", "KEY_LEFT"),
    ("right", "KEY_RIGHT"), ("home", "KEY_HOME"), ("end", "KEY_END"), ("delete", "KEY_DELETE")];
const MODS: [(&str, &str); 4] = [("ctrl", "KEY_LEFTCTRL"), ("alt", "KEY_LEFTALT"), ("shift", "KEY_LEFTSHIFT"), ("altgr", "KEY_RIGHTALT")];
pub fn special(k: &str) -> Option<&'static str> { SPECIAL.iter().find(|s| s.0 == k).map(|s| s.1) }
pub fn modifier(k: &str) -> Option<&'static str> { MODS.iter().find(|s| s.0 == k).map(|s| s.1) }

// ---------------------------------------------------------------------- checking
#[derive(Default)]
struct Ids { layers: Vec<String>, sets: Vec<String> }
/// Where an action may be used: a set's buttons take everything; a layer's no other held layer or the radial menu; long, double
/// and release presses, chords and stick directions only keys, clicks and scrolling.
#[derive(Clone, Copy, PartialEq)]
enum Place { Button, LayerButton, Simple, Radial }

fn cut(s: &str, n: usize) -> String { repr(&s.chars().take(n).collect::<String>()) }
fn obj<'a>(v: &'a Value, path: &str, allowed: &[&str]) -> Res<&'a Obj> {
    let o = v.as_object().ok_or_else(|| format!("{path}: should be an object"))?;
    match o.keys().find(|k| !allowed.contains(&k.as_str())) { Some(k) => Err(format!("{path}: unknown setting {}", cut(k, 30))), None => Ok(o) }
}
fn yes(o: &Obj, k: &str, path: &str) -> Res<bool> { match o.get(k) { None => Ok(false), Some(v) => v.as_bool().ok_or_else(|| format!("{path}.{k}: should be true or false")) } }

struct Check<'a> { t: &'a Tables, ids: Ids }
impl Check<'_> {
    fn action(&self, v: Option<&Value>, place: Place, path: &str) -> Res<Action> {
        let s = match v { None => "none", Some(v) => v.as_str().filter(|s| !s.is_empty() && s.chars().count() <= 80).ok_or_else(|| format!("{path}: should be an action like \"key:SPACE\""))? };
        let after = |p: &str| s.strip_prefix(p);
        let does = if s == "none" { Does::Nothing } else if s == "radial" { Does::Radial }
            else if let Some(g) = match s { "gyro:toggle" => Some(Gyro::Toggle), "gyro:hold" => Some(Gyro::Hold), "gyro:ratchet" => Some(Gyro::Ratchet), _ => None } { Does::Gyro(g) }
            else if let Some(k) = after("key:") {
                let n: Vec<&str> = k.split('+').collect();
                let most = self.t.most("combo_keys");
                if n.len() > most { return Err(format!("{path}: a key combination has 1 to {most} keys")); }
                if (1..n.len()).any(|i| n[..i].contains(&n[i])) { return Err(format!("{path}: the same key twice")); }
                if let Some(x) = n.iter().find(|x| !self.t.keys.contains_key(**x)) { return Err(format!("{path}: unknown key {}", cut(x, 20))); }
                Does::Keys(n.iter().map(|x| format!("KEY_{x}")).collect())
            }
            else if let Some(b) = after("mouse:").and_then(mouse_code) { Does::Mouse(vec![b.into()]) }
            else if let Some(d) = after("scroll:").and_then(|d| match d { "up" => Some((120, 0)), "down" => Some((-120, 0)), "left" => Some((0, -120)), "right" => Some((0, 120)), _ => None }) { Does::Scroll(d.0, d.1) }
            else if let Some((held, l)) = after("layer:").map(|l| (true, l)).or(after("layer_toggle:").map(|l| (false, l))) {
                if !self.ids.layers.iter().any(|x| x == l) { return Err(format!("{path}: there's no layer {}", cut(l, 20))); }
                if held { Does::Layer(l.into()) } else { Does::LayerToggle(l.into()) }
            }
            else if let Some(x) = after("set:") {
                if x != "default" && !self.ids.sets.iter().any(|y| y == x) { return Err(format!("{path}: there's no action set {}", cut(x, 20))); }
                Does::Set(x.into())
            }
            else { return Err(format!("{path}: unknown action {}", cut(s, 30))) };
        let a = Action { does, raw: s.into() };
        let ok = match place {
            Place::Button => true,
            Place::LayerButton => !matches!(a.does, Does::Radial | Does::Layer(_)),
            Place::Simple => a.simple(),
            Place::Radial => a.presses() || matches!(a.does, Does::Scroll(..)),
        };
        if ok { Ok(a) } else { Err(format!("{path}: {} can't be used here", repr(s))) }
    }
    fn num(&self, v: Option<&Value>, or: f64, limit: &str, path: &str, whole: bool) -> Res<f64> {
        let n = match v { None => or, Some(v) => num(v).filter(|n| n.is_finite()).ok_or_else(|| format!("{path}: should be a number"))? };
        if whole && n.fract() != 0.0 { return Err(format!("{path}: should be a whole number")); }
        let l = &self.t.limits[limit];
        if n < num(&l[0]).unwrap_or(f64::MIN) || n > num(&l[1]).unwrap_or(f64::MAX) { return Err(format!("{path}: should be between {} and {}", py_str(&l[0]), py_str(&l[1]))); }
        Ok(n)
    }
    fn name(&self, v: Option<&Value>, path: &str, or: &str) -> Res<String> {
        let most = self.t.most("name_len");
        let s = match v { None | Some(Value::Null) => Some(or), Some(v) => v.as_str() };
        s.filter(|s| !s.trim().is_empty() && s.chars().count() <= most && !s.chars().any(|c| (c as u32) < 32)).map(String::from).ok_or_else(|| format!("{path}: up to {most} characters"))
    }

    fn button(&self, ctl: &str, v: &Value, place: Place, path: &str) -> Res<Binding> {
        let short = json!({"press": v});
        let v = if v.is_string() { &short } else { v };
        let mut allowed = vec!["press", "hold", "double", "release", "chords", "turbo", "hold_turbo", "double_turbo", "toggle"];
        if TRIGGERS.contains(&ctl) { allowed.push("threshold"); }
        let o = obj(v, path, &allowed)?;
        let mut b = Binding::empty();
        b.press = self.action(o.get("press"), place, &format!("{path}.press"))?;
        let also = |k: &str| o.get(k).filter(|v| !v.is_null()).map(|v| self.action(Some(v), Place::Simple, &format!("{path}.{k}"))).transpose();
        b.hold = also("hold")?;
        b.double = also("double")?;
        b.release = also("release")?;
        let most = self.t.most("chords");
        let none = json!([]);
        let chords = o.get("chords").unwrap_or(&none).as_array().filter(|c| c.len() <= most).ok_or_else(|| format!("{path}.chords: up to {most}"))?;
        for (i, c) in chords.iter().enumerate() {
            let cp = format!("{path}.chords.{i}");
            let c = obj(c, &cp, &["with", "do", "turbo"])?;
            let w = c.get("with").and_then(Value::as_str).filter(|w| self.t.buttons.iter().any(|x| x == w) && *w != ctl && !b.chords.iter().any(|x| x.0 == *w)).ok_or_else(|| format!("{cp}.with: another button (once each)"))?;
            let a = self.action(c.get("do"), Place::Simple, &format!("{cp}.do"))?;
            let turbo = yes(c, "turbo", &cp)?;
            if turbo && !a.presses() { return Err(format!("{cp}: turbo repeats a key or a click")); }
            b.chords.push((w.into(), a, turbo));
        }
        b.turbo = yes(o, "turbo", path)?;
        b.hold_turbo = yes(o, "hold_turbo", path)?;
        b.double_turbo = yes(o, "double_turbo", path)?;
        b.toggle = yes(o, "toggle", path)?;
        let extra = b.hold.is_some() || b.double.is_some() || b.release.is_some() || !b.chords.is_empty() || b.turbo || b.toggle;
        if extra && !b.press.simple() { return Err(format!("{path}: tap and hold, double presses, chords, turbo and toggle work with keys, clicks and scrolling")); }
        if b.turbo && (b.hold.is_some() || b.toggle || !b.press.presses()) { return Err(format!("{path}: turbo repeats a key or a click (and can't be used with hold or toggle)")); }
        if b.toggle && (b.hold.is_some() || b.double.is_some() || !b.press.presses()) { return Err(format!("{path}: toggle holds a key or a click (and can't be used with hold or a double press)")); }
        for (on, a, k) in [(b.hold_turbo, &b.hold, "hold_turbo"), (b.double_turbo, &b.double, "double_turbo")] {
            if on && !a.as_ref().is_some_and(Action::presses) { return Err(format!("{path}.{k}: turbo repeats a key or a click")); }
        }
        if o.contains_key("threshold") { b.threshold = self.num(o.get("threshold"), 0.5, "threshold", &format!("{path}.threshold"), false)?; }
        Ok(b)
    }
    fn stick(&self, v: &Value, path: &str) -> Res<Stick> {
        const MODES: [(&str, &[&str]); 7] = [
            ("none", &["mode"]), ("keys", &["mode", "up", "down", "left", "right", "threshold"]), ("dpad", &["mode", "up", "down", "left", "right", "threshold"]),
            ("mouse", &["mode", "sensitivity", "deadzone", "outer", "curve", "invert_x", "invert_y"]), ("scroll", &["mode", "sensitivity", "deadzone"]), ("wheel", &["mode", "sensitivity", "threshold"]), ("flick", &["mode", "turn", "threshold"]),
        ];
        let Some((mode, fields)) = MODES.iter().find(|m| v["mode"] == m.0) else { return Err(format!("{path}: needs a mode: {}", MODES.map(|m| m.0).join(", "))) };
        let o = obj(v, path, fields)?;
        let n = |k: &str, or: f64, limit: &str| self.num(o.get(k), or, limit, &format!("{path}.{k}"), false);
        let mut s = Stick { mode: mode.to_string(), dirs: Vec::new(), threshold: 0.5, sensitivity: 1.0, deadzone: 0.0, outer: 1.0, curve: 1.0, invert_x: false, invert_y: false, turn: 0 };
        match *mode {
            "keys" | "dpad" => {
                for d in DPAD { s.dirs.push(self.action(o.get(d), Place::Simple, &format!("{path}.{d}"))?); }
                s.threshold = n("threshold", 0.5, "stick_threshold")?;
            }
            "mouse" | "scroll" => {
                s.sensitivity = n("sensitivity", 1.0, "sensitivity")?;
                s.deadzone = n("deadzone", 0.12, "deadzone")?;
                if *mode == "mouse" {
                    s.outer = n("outer", 0.95, "outer")?;
                    s.curve = n("curve", 1.8, "curve")?;
                    s.invert_x = yes(o, "invert_x", path)?;
                    s.invert_y = yes(o, "invert_y", path)?;
                    if s.outer < s.deadzone + 0.1 { return Err(format!("{path}: the outer dead zone must be well past the dead zone")); }
                }
            }
            "wheel" => { s.sensitivity = n("sensitivity", 1.0, "sensitivity")?; s.threshold = n("threshold", 0.5, "stick_threshold")?; }
            "flick" => { s.turn = self.num(o.get("turn"), 3600.0, "turn_px", &format!("{path}.turn"), true)? as i64; s.threshold = n("threshold", 0.7, "stick_threshold")?; }
            _ => {}
        }
        Ok(s)
    }
    fn gyro(&self, v: Option<&Value>, path: &str) -> Res<GyroCfg> {
        let none = json!({});
        let o = obj(v.unwrap_or(&none), path, &["sensitivity", "deadzone", "invert_x", "invert_y", "start_on", "when", "axis"])?;
        let one = |k: &str, all: &[&str]| match o.get(k) { None => Ok(all[0].to_string()), Some(v) => v.as_str().filter(|v| all.contains(v)).map(String::from).ok_or_else(|| format!("{path}.{k}: one of {}", all.join(", "))) };
        let (when, axis) = (one("when", &["button", "always", "stick"])?, one("axis", &["yaw", "roll"])?);
        Ok(GyroCfg {
            sensitivity: self.num(o.get("sensitivity"), 1.0, "gyro_sensitivity", &format!("{path}.sensitivity"), false)?, deadzone: self.num(o.get("deadzone"), 1.0, "gyro_deadzone", &format!("{path}.deadzone"), false)?,
            invert_x: yes(o, "invert_x", path)?, invert_y: yes(o, "invert_y", path)?, start_on: yes(o, "start_on", path)?, when, axis,
        })
    }
    /// A set's or layer's controls. `full`: every one (what isn't given does nothing); else only those given.
    fn group(&self, o: &Obj, path: &str, place: Place, full: bool) -> Res<Group> {
        let pre = if path.is_empty() { String::new() } else { format!("{path}.") };
        let none = json!({});
        let names = |v: &[String]| -> Vec<String> { v.to_vec() };
        let (all_b, all_s) = (names(&self.t.buttons), names(&self.t.sticks));
        let given = obj(o.get("buttons").unwrap_or(&none), &format!("{pre}buttons"), &all_b.iter().map(String::as_str).collect::<Vec<_>>())?;
        let mut g = Group { id: String::new(), name: String::new(), buttons: Vec::new(), sticks: Vec::new(), gyro: None };
        for c in &all_b {
            if let Some(v) = given.get(c) { g.buttons.push((c.clone(), Rc::new(self.button(c, v, place, &format!("{pre}buttons.{c}"))?))); } else if full { g.buttons.push((c.clone(), Rc::new(Binding::empty()))); }
        }
        let given = obj(o.get("sticks").unwrap_or(&none), &format!("{pre}sticks"), &all_s.iter().map(String::as_str).collect::<Vec<_>>())?;
        for s in &all_s {
            if let Some(v) = given.get(s) { g.sticks.push((s.clone(), Rc::new(self.stick(v, &format!("{pre}sticks.{s}"))?))); } else if full { g.sticks.push((s.clone(), Rc::new(self.stick(&json!({"mode": "none"}), "")?))); }
        }
        Ok(g)
    }
    fn list<'a>(&self, v: Option<&'a Value>, path: &str) -> Res<Vec<&'a Value>> {
        let Some(v) = v else { return Ok(Vec::new()) };
        let most = self.t.most(path);
        v.as_array().filter(|a| a.len() <= most).map(|a| a.iter().collect()).ok_or_else(|| format!("{path}: up to {most}"))
    }
}

/// Version 1's second set ("shift", used by buttons set to "shift").
fn is_shift(v: &Value) -> bool { v == "shift" || v["press"] == "shift" }
fn uses_shift(o: &Obj) -> bool { o.get("buttons").and_then(Value::as_object).is_some_and(|b| b.values().any(is_shift)) }
/// A version 1 layout as version 2: its second set becomes the layer "shift", held by the same buttons.
fn migrate(v: &Value) -> Res<Value> {
    let o = obj(v, "layout", &["version", "name", "base", "buttons", "sticks", "gyro", "shift", "radial", "hold_ms", "double_ms", "turbo_hz"])?;
    let mut n: Obj = o.iter().filter(|(k, _)| *k != "version" && *k != "shift").map(|(k, v)| (k.clone(), v.clone())).collect();
    n.insert("version".into(), 2.into());
    let changed = |b: &Value| -> Value {
        let Some(b) = b.as_object() else { return b.clone() };
        b.iter().map(|(k, v)| {
            let mut v = v.clone();
            if v == "shift" { v = "layer:shift".into(); } else if is_shift(&v) { v["press"] = "layer:shift".into(); }
            (k.clone(), v)
        }).collect::<Obj>().into()
    };
    if let Some(b) = o.get("buttons") { n.insert("buttons".into(), changed(b)); }
    let none = json!({});
    let shift = o.get("shift").filter(|s| !s.is_null());
    if shift.is_some() || uses_shift(o) {
        let s = obj(shift.unwrap_or(&none), "shift", &["buttons", "sticks"])?;
        let mut l = json!({"id": "shift", "name": "Second set"});
        if let Some(b) = s.get("buttons") { l["buttons"] = changed(b); }
        if let Some(b) = s.get("sticks") { l["sticks"] = b.clone(); }
        n.insert("layers".into(), json!([l]));
    }
    Ok(n.into())
}

pub fn validate(t: &Tables, v: &Value) -> Res<Layout> {
    let o = v.as_object().ok_or("layout: should be an object")?;
    // Files without a version: 1 if they use its second set, else 2.
    let version = match o.get("version") { None | Some(Value::Null) => if o.contains_key("shift") || uses_shift(o) { 1.0 } else { 2.0 }, Some(v) => num(v).unwrap_or(0.0) };
    if version != 1.0 && version != 2.0 { return Err("layout.version: only versions 1 and 2 are known".into()); }
    let newer;
    let v = if version == 1.0 { newer = migrate(v)?; &newer } else { v };
    let o = obj(v, "layout", &["version", "name", "base", "buttons", "sticks", "gyro", "sets", "layers", "radial", "hold_ms", "double_ms", "turbo_hz"])?;
    let mut c = Check { t, ids: Ids::default() };
    let name = c.name(o.get("name"), "layout.name", "Custom")?;
    let base = match o.get("base") { None => "", Some(b) => b.as_str().filter(|b| b.is_empty() || t.templates.iter().any(|x| x == b)).ok_or("layout.base: unknown template")? }.to_string();
    // Ids first, so actions can name layers and sets anywhere.
    let (layers, sets) = (c.list(o.get("layers"), "layers")?, c.list(o.get("sets"), "sets")?);
    for (kind, items) in [("layers", &layers), ("sets", &sets)] {
        let mut seen: Vec<String> = Vec::new();
        for (i, it) in items.iter().enumerate() {
            let ok = |s: &&str| (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') && *s != "default";
            let id = it["id"].as_str().filter(ok).ok_or_else(|| format!("{kind}.{i}.id: lower-case letters, digits and _ (not \"default\")"))?;
            if seen.iter().any(|s| s == id) { return Err(format!("{kind}.{i}.id: {} twice", repr(id))); }
            seen.push(id.into());
        }
        if kind == "layers" { c.ids.layers = seen; } else { c.ids.sets = seen; }
    }
    let mut main = c.group(o, "", Place::Button, true)?;
    main.id = "default".into();
    main.name = name;
    let gyro = c.gyro(o.get("gyro"), "gyro")?;
    let mut l = Layout { base, main, gyro, sets: Vec::new(), layers: Vec::new(), radial: Vec::new(), hold_ms: 0, double_ms: 0, turbo_hz: 0.0 };
    for (i, it) in sets.iter().enumerate() {
        let p = format!("sets.{i}");
        let it = obj(it, &p, &["id", "name", "buttons", "sticks", "gyro"])?;
        let mut g = c.group(it, &p, Place::Button, true)?;
        g.id = text(&it["id"]);
        g.name = c.name(it.get("name"), &format!("{p}.name"), &g.id)?;
        g.gyro = it.get("gyro").map(|v| c.gyro(Some(v), &format!("{p}.gyro"))).transpose()?;
        l.sets.push(g);
    }
    for (i, it) in layers.iter().enumerate() {
        let p = format!("layers.{i}");
        let it = obj(it, &p, &["id", "name", "buttons", "sticks"])?;
        let mut g = c.group(it, &p, Place::LayerButton, false)?;
        g.id = text(&it["id"]);
        g.name = c.name(it.get("name"), &format!("{p}.name"), &g.id)?;
        l.layers.push(g);
    }
    let most = t.most("radial_items");
    let none = json!([]);
    let radial = o.get("radial").unwrap_or(&none).as_array().filter(|r| r.len() <= most).ok_or_else(|| format!("radial: up to {most} actions"))?;
    for (i, a) in radial.iter().enumerate() { l.radial.push(c.action(Some(a), Place::Radial, &format!("radial.{i}"))?); }
    l.hold_ms = c.num(o.get("hold_ms"), 300.0, "hold_ms", "hold_ms", true)? as i64;
    l.double_ms = c.num(o.get("double_ms"), 250.0, "double_ms", "double_ms", true)? as i64;
    l.turbo_hz = c.num(o.get("turbo_hz"), 10.0, "turbo_hz", "turbo_hz", false)?;
    Ok(l)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs { pub sensitivity: f64, pub gyro: bool }
impl Default for Prefs { fn default() -> Prefs { Prefs { sensitivity: 1.0, gyro: false } } }
/// Your choices for a game from Quick Access.
pub fn prefs(t: &Tables, v: &Value) -> Res<Prefs> {
    if v.is_null() { return Ok(Prefs::default()); }
    let o = obj(v, "prefs", &["sensitivity", "gyro"])?;
    let c = Check { t, ids: Ids::default() };
    Ok(Prefs { sensitivity: c.num(o.get("sensitivity"), 1.0, "pref_sensitivity", "prefs.sensitivity", false)?, gyro: yes(o, "gyro", "prefs")? })
}

impl Layout {
    pub fn uses_gyro(&self) -> bool {
        let groups = std::iter::once(&self.main).chain(&self.sets).chain(&self.layers);
        groups.flat_map(|g| &g.buttons).any(|b| matches!(b.1.press.does, Does::Gyro(_))) || std::iter::once(&self.gyro).chain(self.sets.iter().filter_map(|s| s.gyro.as_ref())).any(|g| g.when != "button")
    }
    /// Back as version 2 JSON, everything filled in.
    pub fn dump(&self) -> Value {
        let mut o = json!({"version": 2, "name": self.main.name, "base": self.base});
        let put = |o: &mut Value, more: Value| if let (Some(o), Value::Object(m)) = (o.as_object_mut(), more) { o.extend(m); };
        put(&mut o, controls(&self.main));
        o["gyro"] = gyro_json(&self.gyro);
        let group = |g: &Group| { let mut d = json!({"id": g.id, "name": g.name}); put(&mut d, controls(g)); if let Some(y) = &g.gyro { d["gyro"] = gyro_json(y); } d };
        if !self.sets.is_empty() { o["sets"] = self.sets.iter().map(group).collect(); }
        if !self.layers.is_empty() { o["layers"] = self.layers.iter().map(group).collect(); }
        put(&mut o, json!({"radial": self.radial.iter().map(|a| &a.raw).collect::<Vec<_>>(), "hold_ms": self.hold_ms, "double_ms": self.double_ms, "turbo_hz": self.turbo_hz}));
        o
    }
}
fn gyro_json(g: &GyroCfg) -> Value { json!({"sensitivity": g.sensitivity, "deadzone": g.deadzone, "invert_x": g.invert_x, "invert_y": g.invert_y, "start_on": g.start_on, "when": g.when, "axis": g.axis}) }
fn controls(g: &Group) -> Value {
    let button = |c: &str, b: &Binding| {
        let mut o = Map::new();
        let more = b.hold.is_some() || b.double.is_some() || b.release.is_some() || !b.chords.is_empty();
        if b.press.does != Does::Nothing || !more { o.insert("press".into(), b.press.raw.clone().into()); }
        for (k, a) in [("hold", &b.hold), ("double", &b.double), ("release", &b.release)] { if let Some(a) = a { o.insert(k.into(), a.raw.clone().into()); } }
        if !b.chords.is_empty() {
            o.insert("chords".into(), b.chords.iter().map(|(w, a, t)| { let mut c = json!({"with": w, "do": a.raw}); if *t { c["turbo"] = true.into(); } c }).collect());
        }
        for (k, v) in [("turbo", b.turbo), ("hold_turbo", b.hold_turbo), ("double_turbo", b.double_turbo), ("toggle", b.toggle)] { if v { o.insert(k.into(), true.into()); } }
        if TRIGGERS.contains(&c) { o.insert("threshold".into(), json!(b.threshold)); }
        if o.len() == 1 && o.contains_key("press") { o["press"].clone() } else { Value::Object(o) }
    };
    let stick = |s: &Stick| {
        let mut o = json!({"mode": s.mode});
        for (d, a) in DPAD.iter().zip(&s.dirs) { o[*d] = a.raw.clone().into(); }
        match s.mode.as_str() {
            "keys" | "dpad" => o["threshold"] = json!(s.threshold),
            "mouse" => for (k, v) in [("sensitivity", json!(s.sensitivity)), ("deadzone", json!(s.deadzone)), ("outer", json!(s.outer)), ("curve", json!(s.curve)), ("invert_x", s.invert_x.into()), ("invert_y", s.invert_y.into())] { o[k] = v; },
            "scroll" => { o["sensitivity"] = json!(s.sensitivity); o["deadzone"] = json!(s.deadzone); }
            "wheel" => { o["sensitivity"] = json!(s.sensitivity); o["threshold"] = json!(s.threshold); }
            "flick" => { o["turn"] = s.turn.into(); o["threshold"] = json!(s.threshold); }
            _ => {}
        }
        o
    };
    json!({"buttons": g.buttons.iter().map(|(k, b)| (k.clone(), button(k, b))).collect::<Obj>(), "sticks": g.sticks.iter().map(|(k, s)| (k.clone(), stick(s))).collect::<Obj>()})
}

/// Whether a display's name is one (":1", ":1.0").
pub fn is_display(d: &str) -> bool {
    let Some(d) = d.strip_prefix(':') else { return false };
    let (n, s) = d.split_once('.').unwrap_or((d, "0"));
    digits(n) && n.len() <= 3 && digits(s) && s.len() == 1
}
