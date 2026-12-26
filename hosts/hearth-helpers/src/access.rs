//! hearth-access: Hearth's accessibility settings, one file for Desktop Mode and Game Mode; each applies what it can (the Python
//! file's description says what does what). hearth-system still loads the Python file for Firebox's rc.xml. Mantel on
//! KWin is retired: there the Python one does it all.

use crate::common::{files, json::dumps, kconfig, os_error, py_round, round_to, run, settings, value::num};
use crate::{out, switch};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Set = Map<String, Value>;
const FILTERS: [&str; 7] = ["none", "grayscale", "invert", "invert-brightness", "protanopia", "deuteranopia", "tritanopia"];
const TEXT: [f64; 4] = [1.0, 1.15, 1.3, 1.5];
const CLICKS: [&str; 4] = ["left", "double", "right", "middle"];
const LOOKS: [&str; 2] = ["/usr/share/gamescope/looks", "/usr/local/share/gamescope/looks"];
/// The switches that are KDE's own settings too: where each is in kaccessrc.
const KEYS: [(&str, &str, &str); 4] = [("stickyKeys", "Keyboard", "StickyKeys"), ("slowKeys", "Keyboard", "SlowKeys"), ("mouseKeys", "Mouse", "MouseKeys"), ("visualBell", "Bell", "VisibleBell")];
const NEEDS_FIREBOX: &str = "This needs Firebox (Settings › Windows & desktops › Firebox). It is saved";

fn defaults() -> Set {
    json!({"magnifierSize": "full", "magnifierZoom": 2.0, "magnifierStep": 0.5, "gameZoom": 1.0, "filterStrength": 1.0, "filter": "none", "screenReader": false, "textScale": 1.0,
           "highContrast": false, "largePointer": false, "invertWindow": false, "dwellClick": false, "dwellDelay": 1000, "dwellClickType": "left", "dwellTolerance": 10,
           "monoAudio": false, "visualBell": false, "stickyKeys": false, "slowKeys": false, "mouseKeys": false}).as_object().cloned().unwrap_or_default()
}
/// The settings with anything odd dropped: the default for what's missing or wrong.
fn clean(raw: &Set) -> Set {
    let mut o = defaults();
    for (k, d) in o.iter_mut() {
        let Some(v) = raw.get(k) else { continue };
        let one_of = |all: &[&str]| all.iter().any(|a| v == a);
        let within = |lo: f64, hi: f64| num(v).map(|v| v.min(hi).max(lo));
        let new = match k.as_str() {
            "magnifierSize" => one_of(&["full", "lens"]).then(|| v.clone()),
            "filter" => one_of(&FILTERS).then(|| v.clone()),
            "dwellClickType" => one_of(&CLICKS).then(|| v.clone()),
            "magnifierZoom" => within(1.25, 8.0).map(|v| json!(round_to(v, 2))),
            "magnifierStep" => within(0.1, 2.0).map(|v| json!(round_to(v, 2))),
            "gameZoom" => within(1.0, 4.0).map(|v| json!(round_to(v, 2))),
            "filterStrength" => within(0.1, 1.0).map(|v| json!(round_to(v, 2))),
            "dwellDelay" => within(300.0, 3000.0).map(|v| json!(py_round(v))),
            "dwellTolerance" => within(3.0, 40.0).map(|v| json!(py_round(v))),
            "textScale" => num(v).map(|v| json!(TEXT.into_iter().reduce(|a, b| if (b - v).abs() < (a - v).abs() { b } else { a }))),
            _ => v.is_boolean().then(|| v.clone()),
        };
        if let Some(n) = new { *d = n; }
    }
    o
}
fn path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| files::home().join(".config")).join("nimbus/accessibility.json")
}
/// A damaged file comes back from its .bak; it's never replaced with the defaults.
fn saved() -> Set { clean(settings::read_json(&path()).as_object().unwrap_or(&Map::new())) }
/// Only what changed is written over the latest file: another window may have changed something else.
fn save(s: &Set) -> Result<(), String> {
    let old = saved();
    let changed: Set = s.iter().filter(|(k, v)| old.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    if changed.is_empty() && path().exists() { return Ok(()); }
    settings::merge_json(&path(), if changed.is_empty() { s } else { &changed }).map(|_| ()).map_err(|e| os_error(&e))
}

fn var(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }
fn on(s: &Set, k: &str) -> bool { s[k] == true }
fn text<'a>(s: &'a Set, k: &str) -> &'a str { s[k].as_str().unwrap_or("") }
fn scale(s: &Set) -> f64 { s["textScale"].as_f64().unwrap_or(1.0) }

/// "game" inside gamescope, "kwin" for Mantel on KWin, "desktop" in Desktop Mode, else "other".
fn mode() -> &'static str {
    if var("HEARTH_WM").as_deref() == Some("kwin") && var("GAMESCOPE_WAYLAND_DISPLAY").is_none() { "kwin" }
    else if var("HEARTH_DESKTOP_PID").or(var("LABWC_PID")).is_some() { "desktop" }
    else if var("GAMESCOPE_WAYLAND_DISPLAY").or(var("HEARTH_GAME_MODE")).is_some() { "game" }
    else { "other" }
}
fn firebox_keys() -> bool { var("FIREBOX_ACCESS").as_deref() == Some("1") }
fn firebox_pointer() -> bool { var("FIREBOX_POINTER").as_deref() == Some("1") }

/// (exit code, what it printed); 127 when it isn't there or took too long.
fn ask(cmd: &[&str]) -> (i32, String) { run::run(cmd, 10.0).map(|d| (d.code, d.out)).unwrap_or((127, String::new())) }
/// Starts a program that keeps running after this one ends.
fn on_its_own(cmd: &[&str], err: Stdio) -> std::io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(cmd[0]);
    c.args(&cmd[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(err);
    // SAFETY: setsid is safe between fork and exec.
    unsafe { c.pre_exec(|| { libc::setsid(); Ok(()) }); }
    c.spawn()
}

// ---------------------------------------------------------------------- Desktop Mode
fn labwc_version() -> Option<[u32; 3]> {
    let (code, o) = ask(&["labwc", "--version"]);
    if code != 0 { return None; }
    o.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|w| {
        let n: Vec<u32> = w.split('.').map_while(|x| x.parse().ok()).collect();
        <[u32; 3]>::try_from(n.get(..3)?).ok()
    }).next()
}
/// Desktop Mode's folder for it made again (hearth-system), and read again.
fn reload_labwc() {
    let rt = files::runtime_dir().unwrap_or_else(|| "/tmp".into()).join("hearth-labwc");
    if rt.is_dir() { let _ = run::run(&[Path::new("python3"), &files::shell_dir().join("hearth-system"), Path::new("labwc-config")], 10.0); }
    if var("LABWC_PID").is_some() && run::which("labwc").is_some() { ask(&["labwc", "--reconfigure"]); }
}
/// Only when it differs, so applying at every start writes nothing when nothing changed.
fn gsettings(schema: &str, key: &str, v: &str) {
    if run::which("gsettings").is_none() { return; }
    let (code, now) = ask(&["gsettings", "get", schema, key]);
    if code != 0 || now.trim().trim_matches('\'') != v { ask(&["gsettings", "set", schema, key, v]); }
}
fn yes(b: bool) -> &'static str { if b { "true" } else { "false" } }
/// What running apps can pick up now.
fn desktop_look(s: &Set) {
    gsettings("org.gnome.desktop.interface", "text-scaling-factor", &format!("{:.2}", scale(s)));
    gsettings("org.gnome.desktop.a11y.interface", "high-contrast", yes(on(s, "highContrast")));
    gsettings("org.gnome.desktop.interface", "cursor-size", if on(s, "largePointer") { "48" } else { "24" });
}
fn gamma_tool() -> Option<String> { ["hearth-gamma", "/usr/bin/hearth-gamma", "/usr/libexec/nimbus/hearth-gamma"].iter().find_map(|c| run::which(c)).map(|p| p.to_string_lossy().into_owned()) }
/// Inverted colours through a gamma ramp; nothing else can be shown on the desktop.
fn filter_desktop(name: &str) -> Option<String> {
    ask(&["pkill", "-x", "hearth-gamma"]);
    if name == "none" { return None; }
    if name != "invert" { return Some("Desktop Mode can only invert colours; this filter works in Game Mode.".into()); }
    let Some(tool) = gamma_tool() else { return Some("hearth-gamma isn't installed, so Desktop Mode can't invert colours.".into()) };
    let mut p = match on_its_own(&[&tool, name], Stdio::piped()) { Ok(p) => p, Err(e) => return Some(os_error(&e)) };
    std::thread::sleep(std::time::Duration::from_millis(600));
    if !matches!(p.try_wait(), Ok(Some(_))) { return None; }
    let mut err = String::new();
    if let Some(mut e) = p.stderr.take() { let _ = std::io::Read::read_to_string(&mut e, &mut err); }
    Some(format!("{} (Night light has to be off for this.)", err.trim().lines().last().unwrap_or("hearth-gamma stopped")))
}
/// A mono copy of the sound output made the default; off puts it back.
fn mono(on: bool) -> Option<String> {
    let (code, o) = ask(&["pactl", "list", "short", "modules"]);
    if code == 127 { return Some("Mono audio needs PipeWire (pactl isn't here)".into()); }
    let ids: Vec<&str> = o.lines().filter(|l| l.contains("module-remap-sink") && l.contains("hearth_mono")).filter_map(|l| l.split_whitespace().next()).collect();
    if !on { for i in ids { ask(&["pactl", "unload-module", i]); } return None; }
    if !ids.is_empty() { return None; }
    let sink = ask(&["pactl", "get-default-sink"]).1;
    if sink.trim().is_empty() { return Some("No sound output to make mono".into()); }
    let made = ask(&["pactl", "load-module", "module-remap-sink", "sink_name=hearth_mono", &format!("master={}", sink.trim()), "channels=2", "channel_map=mono,mono", "sink_properties=device.description=Mono"]).0;
    if made != 0 { return Some("Mono audio didn't start".into()); }
    ask(&["pactl", "set-default-sink", "hearth_mono"]);
    None
}
/// Sticky, slow and mouse keys, in kaccessrc, which Firebox reads; stock labwc has none (said, never pretended).
fn set_keys(s: &Set, keys: &[&str], problems: &mut Set) {
    for (k, group, name) in KEYS.iter().filter(|k| k.0 != "visualBell" && keys.contains(&k.0)) {
        if firebox_keys() {
            let tool = files::shell_dir().join("hearth-kwin-settings");
            let input = dumps(&json!({(*group): {(*name): yes(on(s, k))}}));
            let r = run::run_with(&[Path::new("python3"), &tool, Path::new("set"), Path::new("kaccessrc")], 10.0, Some(input.as_bytes()), &[]);
            let (code, o) = r.map(|d| (d.code, d.out)).unwrap_or((127, String::new()));
            if code != 0 { problems.insert(k.to_string(), Some(o.trim().replace("error: ", "")).filter(|o| !o.is_empty()).unwrap_or_else(|| "It couldn't be saved".into()).into()); }
        } else if on(s, k) { problems.insert(k.to_string(), NEEDS_FIREBOX.into()); }
    }
}
/// Those keys as they really are, from the file that turns them on.
fn key_settings() -> Set {
    if !firebox_keys() { return Map::new(); }
    let Some(f) = kconfig::effective("kaccessrc") else { return Map::new() };
    KEYS.iter().filter(|k| k.0 != "visualBell")
        .map(|(k, g, n)| (k.to_string(), f.get(*g).and_then(|g| g.get(*n)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1").into())).collect()
}
/// Firebox reads its settings again now.
fn tell_firebox() -> bool {
    // SAFETY: only sends a signal (what `labwc --reconfigure` does).
    var("LABWC_PID").and_then(|p| p.trim().parse::<i32>().ok()).is_some_and(|p| p > 1 && unsafe { libc::kill(p, libc::SIGHUP) } == 0)
}

// ---------------------------------------------------------------------- colour filters
type V3 = [f64; 3];
type M3 = [V3; 3];
const TO_LMS: M3 = [[0.31399022, 0.63951294, 0.04649755], [0.15537241, 0.75789446, 0.08670142], [0.01775239, 0.10944209, 0.87256922]];
const TO_RGB: M3 = [[5.47221206, -4.6419601, 0.16963708], [-1.1252419, 2.29317094, -0.1678952], [0.02980165, -0.19318073, 1.16364789]];
/// Where the colours that are missed are moved to (Fidaner's daltonize).
const SHIFT: M3 = [[0.0, 0.0, 0.0], [0.7, 1.0, 0.0], [0.7, 0.0, 1.0]];
/// How each kind of colour blindness sees (LMS).
fn sees(name: &str) -> Option<M3> {
    match name {
        "protanopia" => Some([[0.0, 1.05118294, -0.05116099], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        "deuteranopia" => Some([[1.0, 0.0, 0.0], [0.9513092, 0.0, 0.04866992], [0.0, 0.0, 1.0]]),
        "tritanopia" => Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-0.86744736, 1.86727089, 0.0]]),
        _ => None,
    }
}
fn lin(c: f64) -> f64 { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn enc(c: f64) -> f64 { let c = c.min(1.0).max(0.0); if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } }
fn mul(m: &M3, v: V3) -> V3 { m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]) }

/// One colour (0 to 1, as shown) through a filter.
fn filtered(name: &str, c: V3) -> V3 {
    let l = c.map(lin);
    match name {
        "invert" => c.map(|x| 1.0 - x),
        "grayscale" => [enc(0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]); 3],
        // Light becomes dark and dark light, with the colours kept (inverted, then the hue turned back).
        "invert-brightness" => { let i = c.map(|x| 1.0 - x); let m = (i[0] + i[1] + i[2]) / 3.0; i.map(|x| (m + (m - x)).min(1.0).max(0.0)) }
        n => {
            let Some(s) = sees(n) else { return c };
            let sim = mul(&TO_RGB, mul(&s, mul(&TO_LMS, l)));
            let fix = mul(&SHIFT, [l[0] - sim[0], l[1] - sim[1], l[2] - sim[2]]);
            [enc(l[0] + fix[0]), enc(l[1] + fix[1]), enc(l[2] + fix[2])]
        }
    }
}
fn cube(name: &str) -> String {
    const SIZE: usize = 17;
    let mut t = format!("# Hearth colour filter: {name}\nTITLE \"Hearth {name}\"\nLUT_3D_SIZE {SIZE}\n");
    let n = (SIZE - 1) as f64;
    for i in 0..SIZE.pow(3) {
        let c = filtered(name, [(i % SIZE) as f64 / n, (i / SIZE % SIZE) as f64 / n, (i / SIZE / SIZE) as f64 / n]);
        t += &format!("{:.6} {:.6} {:.6}\n", c[0], c[1], c[2]);
    }
    t
}
/// A filter's file for normal and HDR colours: Valve's own when gamescope has them, else Hearth's (one for both).
fn look_paths(name: &str) -> Result<(String, String), String> {
    let v = match name { "grayscale" => "grayscale", "invert" => "invertcolors", "invert-brightness" => "invertbrightness", "protanopia" => "cb_prot", "deuteranopia" => "cb_deut", _ => "cb_trit" };
    let show = |p: &Path| p.to_string_lossy().into_owned();
    for d in LOOKS.map(Path::new) {
        let (a, b) = (d.join(format!("{v}_g22.cube")), d.join(format!("{v}_pq.cube")));
        if a.is_file() { return Ok((show(&a), show(if b.is_file() { &b } else { &a }))); }
    }
    let cache = std::env::var_os("XDG_CACHE_HOME").filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| files::home().join(".cache"));
    let p = cache.join(format!("nimbus/looks/hearth-{name}.cube"));
    if !p.is_file() { settings::write_text(&p, &cube(name)).map_err(|e| os_error(&e))?; }
    Ok((show(&p), show(&p)))
}

// ---------------------------------------------------------------------- Game Mode (gamescope's root window)
fn no_xprop() -> Option<String> { (var("DISPLAY").is_none() || run::which("xprop").is_none()).then(|| "Needs gamescope's display and xprop.".into()) }
fn filter_game(name: &str) -> Result<Option<String>, String> {
    if let Some(p) = no_xprop() { return Ok(Some(p)); }
    let atoms = ["GAMESCOPE_COLOR_LOOK_G22", "GAMESCOPE_COLOR_LOOK_PQ"];
    if name == "none" { for a in atoms { ask(&["xprop", "-root", "-remove", a]); } return Ok(None); }
    let (g22, pq) = look_paths(name)?;
    let bad = atoms.iter().zip([g22, pq]).filter(|(a, p)| ask(&["xprop", "-root", "-f", a, "8s", "-set", a, p]).0 != 0).count();
    Ok((bad == 2).then(|| "gamescope didn't take the filter.".into()))
}
fn zoom_game(z: f64) -> Option<String> {
    if let Some(p) = no_xprop() { return Some(p); }
    let a = "STEAM_SCREEN_MAGNIFICATION";
    if z <= 1.0 { ask(&["xprop", "-root", "-remove", a]); return None; }
    // A share of 0xFFFF (65535 = 1x).
    (ask(&["xprop", "-root", "-f", a, "32c", "-set", a, &py_round(z * 65535.0).to_string()]).0 != 0).then(|| "gamescope didn't take the zoom.".into())
}

// ---------------------------------------------------------------------- the screen reader (Orca)
fn orca_running() -> bool { ask(&["pgrep", "-x", "orca"]).0 == 0 }
fn screen_reader(on: bool) -> Result<(), String> {
    gsettings("org.gnome.desktop.a11y.applications", "screen-reader-enabled", yes(on));
    gsettings("org.gnome.desktop.interface", "toolkit-accessibility", yes(on));
    if on {
        if run::which("orca").is_none() { return Err("Orca, the screen reader, isn't installed.".into()); }
        if !orca_running() { let _ = on_its_own(&["orca", "--replace"], Stdio::null()); }
    } else if orca_running() {
        let quit = run::run(&["orca", "--quit"], 5.0).is_ok_and(|d| d.ok());
        if !quit || orca_running() { ask(&["pkill", "-x", "orca"]); }
    }
    Ok(())
}

// ---------------------------------------------------------------------- the commands
fn status(problems: Set) -> Value {
    let v = labwc_version();
    let has = |p: &str| run::which(p).is_some();
    let mut s = saved();
    s.extend(key_settings());
    json!({"settings": s, "mode": mode(), "available": {
        "kwin": false, "kwinVersion": "", "kwinFilters": ["none", "invert", "protanopia", "deuteranopia", "tritanopia"], "orca": has("orca"), "wtype": has("wtype"), "gamma": gamma_tool().is_some(),
        "xprop": has("xprop"), "labwc": v.map(|v| v.map(|n| n.to_string()).join(".")).unwrap_or_default(), "labwcMagnifier": v.is_some_and(|v| v >= [0, 7, 3]),
        "valveLooks": LOOKS.iter().any(|d| Path::new(d).is_dir()), "desktopFilters": ["none", "invert"], "filters": FILTERS, "textScales": TEXT,
        "dwell": firebox_pointer(), "dwellKinds": CLICKS, "keys": firebox_keys()}, "orcaRunning": orca_running(), "problems": problems})
}

/// Applies all of them (`changed` None: at the start of a mode), or the changed ones, where this runs. What didn't work, by setting.
fn apply(s: &Set, changed: Option<&[&str]>) -> Result<Set, String> {
    let (at, mut problems) = (mode(), Map::new());
    let has = |k: &[&str]| changed.map_or(true, |c| k.iter().any(|k| c.contains(k)));
    let now = changed.is_some();
    let mut note = |k: &str, p: Option<String>| if let Some(p) = p { problems.insert(k.into(), p.into()); };
    if at == "game" {
        if has(&["filter"]) { note("filter", filter_game(text(s, "filter"))?); }
        if has(&["gameZoom"]) { note("gameZoom", zoom_game(s["gameZoom"].as_f64().unwrap_or(1.0))); }
    } else if at == "desktop" {
        if has(&["filter"]) { note("filter", filter_desktop(text(s, "filter"))); }
        // (At the start of Desktop Mode they've just been read.)
        if now && has(&["magnifierSize", "magnifierZoom", "magnifierStep", "textScale", "highContrast", "largePointer", "screenReader"]) { reload_labwc(); }
        if has(&["textScale", "highContrast", "largePointer"]) { desktop_look(s); }
        if now && has(&["dwellClick", "dwellDelay", "dwellClickType", "dwellTolerance"]) {
            if !firebox_pointer() { if has(&["dwellClick"]) && on(s, "dwellClick") { note("dwellClick", Some(NEEDS_FIREBOX.into())); } }
            else if !tell_firebox() { note("dwellClick", Some("It is saved, and used from the next time you sign in".into())); }
        }
        if has(&["monoAudio"]) && (now || on(s, "monoAudio")) { note("monoAudio", mono(on(s, "monoAudio"))); }
        if let Some(c) = changed { set_keys(s, c, &mut problems); }
    }
    if at != "other" && has(&["screenReader"]) && (now || on(s, "screenReader")) {
        if let Err(e) = screen_reader(on(s, "screenReader")) { problems.insert("screenReader".into(), e.into()); }
    }
    Ok(problems)
}
fn set(raw: &str) -> Result<Value, String> {
    let req: Value = serde_json::from_str(if raw.is_empty() { "null" } else { raw }).map_err(|_| "expected JSON")?;
    let req = req.as_object().ok_or("expected {\"setting\": value, ...}")?;
    let mut old = saved();
    old.extend(key_settings());
    let mut all = old.clone();
    all.extend(req.clone());
    let new = clean(&all);
    save(&new)?;
    let changed: Vec<&str> = new.iter().filter(|(k, v)| old.get(*k) != Some(v) || req.contains_key(*k)).map(|(k, _)| k.as_str()).collect();
    Ok(status(apply(&new, Some(&changed))?))
}

fn act(a: &[&str]) -> Result<Option<Value>, String> {
    Ok(Some(match a {
        ["status"] => status(Map::new()),
        ["set"] => { let mut t = String::new(); let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut t); set(t.trim())? }
        ["set", j] => set(j)?,
        ["apply"] => status(apply(&saved(), None)?),
        // With a mode: only there (Hearth's window asks at every start, also when it's a window in Desktop Mode).
        ["apply", m @ ("game" | "desktop" | "kwin")] => status(if *m == mode() { apply(&saved(), None)? } else { Map::new() }),
        ["screen-reader", w @ ("on" | "off" | "toggle")] => {
            let turn = if *w == "toggle" { !orca_running() } else { *w == "on" };
            let mut s = saved();
            s.insert("screenReader".into(), turn.into());
            save(&s)?;
            screen_reader(turn)?;
            json!({"screenReader": turn})
        }
        ["magnifier", w @ ("in" | "out" | "off")] => {
            // The same keys as on the keyboard, typed.
            if run::which("wtype").is_none() { return Err("wtype isn't installed".into()); }
            let k = match *w { "in" => "equal", "out" => "minus", _ => "Escape" };
            if ask(&["wtype", "-M", "logo", "-k", k, "-m", "logo"]).0 != 0 { return Err("couldn't reach the magnifier".into()); }
            json!({"ok": true})
        }
        ["look", n] if FILTERS[1..].contains(n) => { out!("{}", look_paths(n)?.0); Value::Null }
        _ => return Ok(None),
    }))
}

pub fn run(a: &[String]) -> i32 {
    if mode() == "kwin" { return switch::python_does_this(); }
    match act(&a.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(Some(Value::Null)) => 0,
        Ok(Some(v)) => { out!("{}", dumps(&v)); 0 }
        Ok(None) => { out!("usage: hearth-access status | set JSON | apply [game|desktop] | screen-reader on|off|toggle | magnifier in|out|off | look NAME"); 2 }
        Err(e) => { out!("error: {e}"); 1 }
    }
}
