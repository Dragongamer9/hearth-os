//! hearth-screens: Desktop Mode's screens on Firebox and labwc (wlr-randr, grim, xrandr). Your settings are kept in screens.json, with
//! display.sh beside it in step. Never every screen off, never a cooler's screen as the main one. Mantel on KWin is retired:
//! there, and for the light sensor's own service, the Python one does it (the Python file's description has every command).

use crate::common::{digits, files, json::*, kconfig, os_error, py_round, round_to, run, settings, starting, value::*};
use crate::{out, switch};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

type Obj = Map<String, Value>;
enum No { Refused(String), NoWindow(String), Bad(String) }
type Res<T> = Result<T, No>;
fn no<T>(s: impl Into<String>) -> Res<T> { Err(No::Refused(s.into())) }

const NEEDS_KWIN: &str = "Needs Mantel on KWin";
/// What only KWin could change about a screen.
#[rustfmt::skip]
const KWIN_ONLY: [(&str, &str); 12] = [
    ("hdr", "HDR"), ("wcg", "Wide colour"), ("vrr", "Variable refresh rate"), ("icc", "Colour profiles"), ("sdrBrightness", "SDR brightness"), ("priority", "Main screen"), ("overscan", "Overscan"),
    ("rgbRange", "RGB range"), ("sdrGamut", "Colour intensity"), ("colorPower", "Colour accuracy"), ("hdrCal", "HDR calibration"), ("edr", "Extended dynamic range"),
];

fn var(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }
fn nimbus(f: &str) -> PathBuf { var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| files::home().join(".config")).join("nimbus").join(f) }
fn have(p: &str) -> bool { run::which(p).is_some() }
fn on_kwin() -> bool {
    match std::env::var("HEARTH_WM").unwrap_or_default().trim().to_lowercase().as_str() {
        "kwin" => true,
        "labwc" => false,
        _ => std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase().contains("KDE") && have("kscreen-doctor"),
    }
}
/// (exit code, output, errors); 127 when it isn't there or took too long.
fn ask(cmd: &[&str], s: f64) -> (i32, String, String) { run::run(cmd, s).map(|d| (d.code, d.out, d.err)).unwrap_or_else(|e| (127, String::new(), e.to_string())) }
fn last_line(err: &str, out: &str) -> Option<String> {
    let t = if err.is_empty() { out } else { err };
    t.trim().lines().last().map(String::from)
}
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }
fn f(v: &Value) -> f64 { number(v).unwrap_or(0.0) }

fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(o) => { let mut k: Vec<&String> = o.keys().collect(); k.sort(); Value::Object(k.into_iter().map(|k| (k.clone(), sorted(&o[k]))).collect()) }
        Value::Array(a) => a.iter().map(sorted).collect(),
        v => v.clone(),
    }
}
/// "%g"
fn g(v: f64) -> String {
    if v == 0.0 { return "0".into(); }
    let e: i32 = format!("{v:.5e}").split_once('e').and_then(|x| x.1.parse().ok()).unwrap_or(0);
    let trim = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if (-4..6).contains(&e) { return trim(format!("{v:.*}", (5 - e) as usize)); }
    let s = format!("{v:.5e}");
    format!("{}e{}{:02}", trim(s.split('e').next().unwrap_or("").into()), if e < 0 { '-' } else { '+' }, e.abs())
}

// ---------------------------------------------------------------------- the screens now
/// What labwc can't say about a screen, marked so.
fn fill(o: &mut Obj) {
    let turned = match o.get("transform").map(text).unwrap_or_default().as_str() { "90" => "left", "180" => "inverted", "270" => "right", _ => "normal" };
    let vrr = if truthy(o.get("adaptive_sync").unwrap_or(&Value::Null)) { "automatic" } else { "never" };
    let cannot = |v: Value| { let mut m = Map::new(); m.insert("capable".into(), false.into()); if let Value::Object(x) = v { m.extend(x); } Value::Object(m) };
    for (k, v) in [
        ("rotation", json!(turned)), ("hdr", cannot(json!({"on": false}))), ("sdrBrightness", Value::Null), ("wcg", cannot(json!({"on": false}))), ("vrr", cannot(json!({"policy": vrr}))),
        ("icc", cannot(json!({"path": "", "source": "sRGB"}))), ("priority", json!(0)), ("overscan", cannot(json!({"value": 0}))), ("rgbRange", cannot(json!({"value": "automatic"}))),
        ("sdrGamut", cannot(json!({"value": 0}))), ("colorPower", cannot(json!({"value": "efficiency"}))), ("hdrCal", cannot(json!({}))), ("edr", cannot(json!({"policy": "never"}))),
        ("kwinBrightness", cannot(json!({"value": 100}))), ("depth", cannot(json!({}))), ("redTint", cannot(json!({}))),
    ] { o.entry(k).or_insert(v); }
    o.insert("wm".into(), "labwc".into());
}
fn read() -> Vec<Value> {
    let (code, o, _) = ask(&["wlr-randr", "--json"], 10.0);
    let mut live: Vec<Value> = if code == 0 { serde_json::from_str(&o).unwrap_or_default() } else { Vec::new() };
    live.retain(Value::is_object);
    for o in live.iter_mut().filter_map(Value::as_object_mut) { fill(o); }
    let main = pick_main(&live);
    for o in &mut live {
        let scale = auto_scale(o).unwrap_or(1.0);
        o["cooler"] = is_cooler(o).into();
        o["main"] = (o["name"] == main.as_str()).into();
        o["recommendedScale"] = json!(scale);
    }
    live
}
fn named<'a>(live: &'a [Value], name: &str) -> Option<&'a Value> { live.iter().find(|o| o["name"] == name) }
fn name(o: &Value) -> &str { o["name"].as_str().unwrap_or("") }
fn is_on(o: &Value) -> bool { truthy(&o["enabled"]) }
fn modes(o: &Value) -> &[Value] { o["modes"].as_array().map(Vec::as_slice).unwrap_or(&[]) }
fn mode_now(o: &Value) -> Option<&Value> { modes(o).iter().find(|m| truthy(&m["current"])) }

/// A little screen on a cooler, fan or case: a real monitor by its plug, with a name like these.
fn is_cooler(o: &Value) -> bool {
    let re = regex::Regex::new(r"(?i)nautilus\s*lcd|elite\s*lcd|lcd\s*cap|capellix|kraken|titan.*lcd|icue.*lcd|lian\s*li.*lcd|hydroshift|galahad.*lcd|aio\s*lcd|turzx|sensor\s*panel");
    re.is_ok_and(|re| [&o["model"], &o["description"]].iter().any(|v| truthy(v) && re.is_match(&py_str(v))))
}
/// Your pick, found again by model and serial (or its plug), else the first that isn't a cooler's, external ones first.
fn pick_main(live: &[Value]) -> String {
    let Some(first) = live.first() else { return String::new() };
    let usable: Vec<&Value> = live.iter().filter(|o| !is_cooler(o)).collect();
    let saved: Value = std::fs::read(nimbus("screens.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let m = &saved["main"];
    if truthy(&m["name"]) || truthy(&m["model"]) {
        if truthy(&m["model"]) {
            // The serial can be spelled differently: the model alone when no serial matches.
            let with = |serial: bool| -> Vec<&Value> { usable.iter().copied().filter(|o| text(&o["model"]) == text(&m["model"]) && (!serial || !truthy(&m["serial"]) || text(&o["serial"]) == text(&m["serial"]))).collect() };
            let mut same = with(true);
            if same.is_empty() { same = with(false); }
            if let Some(f) = same.first() { return name(same.iter().find(|o| same.len() > 1 && o["name"] == m["name"]).unwrap_or(f)).into(); }
        }
        if let Some(o) = usable.iter().find(|o| o["name"] == m["name"]) { return name(o).into(); }
    }
    let built_in = |o: &Value| ["eDP", "LVDS", "DSI"].iter().any(|p| name(o).starts_with(p));
    name(usable.iter().find(|o| !built_in(o)).or(usable.first()).copied().unwrap_or(first)).into()
}
/// The comfortable scale for a small sharp screen (handhelds, sharp laptops); None: as it is.
fn auto_scale(o: &Value) -> Option<f64> {
    let (m, mm) = (mode_now(o)?, f(&o["physical_size"]["width"]));
    if !is_on(o) || mm <= 0.0 { return None; }
    let w = f(&m[if ["left", "right"].iter().any(|r| o["rotation"] == *r) { "height" } else { "width" }]);
    let dpi = w / (mm / 25.4);
    if dpi > 250.0 { Some(1.5) } else if dpi > 175.0 { Some(1.25) } else { None }
}
fn scale(o: &Value) -> f64 { if truthy(&o["scale"]) { f(&o["scale"]) } else { 1.0 } }
fn needs_scale(o: &Value) -> Option<f64> { auto_scale(o).filter(|_| (scale(o) - 1.0).abs() < 0.01) }

// ---------------------------------------------------------------------- the saved settings (screens.json and display.sh)
fn split_words(l: &str) -> Option<Vec<String>> {
    let (mut out, mut w, mut c) = (Vec::new(), None::<String>, l.chars());
    while let Some(x) = c.next() {
        match x {
            '\'' => { let w = w.get_or_insert_default(); loop { match c.next()? { '\'' => break, y => w.push(y) } } }
            '"' => { let w = w.get_or_insert_default(); loop { match c.next()? { '"' => break, '\\' => { let y = c.next()?; if y != '"' && y != '\\' { w.push('\\'); } w.push(y); } y => w.push(y) } } }
            '\\' => w.get_or_insert_default().push(c.next()?),
            x if x.is_ascii_whitespace() => out.extend(w.take()),
            x => w.get_or_insert_default().push(x),
        }
    }
    out.extend(w);
    Some(out)
}
fn pair<T: std::str::FromStr>(s: &str, by: char) -> Option<(T, T)> { let (a, b) = s.split_once(by)?; Some((a.parse().ok()?, b.parse().ok()?)) }
/// display.sh's wlr-randr lines: what each says of a screen.
fn parse_display_sh(t: &str) -> Obj {
    let mut got = Map::new();
    for a in t.lines().filter(|l| l.starts_with("wlr-randr ")).filter_map(split_words) {
        let (mut cur, mut i) = (None::<String>, 1);
        while i < a.len() {
            let v = a.get(i + 1).map(String::as_str).unwrap_or("");
            if a[i] == "--output" { got.entry(v).or_insert(json!({})); cur = Some(v.into()); i += 2; continue; }
            let Some(e) = cur.as_ref().and_then(|c| got.get_mut(c)) else { i += 1; continue };
            match a[i].as_str() {
                "--on" => e["enabled"] = true.into(),
                "--off" => e["enabled"] = false.into(),
                k @ ("--mode" | "--scale" | "--pos" | "--transform") => {
                    match k {
                        "--mode" => {
                            let (size, rate) = v.split_once('@').unwrap_or((v, "0"));
                            let r = rate.strip_suffix("Hz").unwrap_or(rate).parse::<f64>().ok().filter(|r| *r >= 0.0);
                            if let (Some((w, h)), Some(r)) = (pair::<u32>(size, 'x'), r) { e["mode"] = json!({"w": w, "h": h, "r": r}); }
                        }
                        "--scale" => if let Ok(s) = v.parse::<f64>() { e["scale"] = json!(s); },
                        "--pos" => if let Some((x, y)) = pair::<i64>(v, ',') { e["pos"] = json!({"x": x, "y": y}); },
                        _ => e["rotation"] = match v { "90" => "left", "180" => "inverted", "270" => "right", _ => "normal" }.into(),
                    }
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
    }
    got
}
fn transform(r: &Value) -> &'static str { match r.as_str() { Some("left") => "90", Some("inverted") => "180", Some("right") => "270", _ => "normal" } }
fn display_line(n: &str, e: &Value) -> String {
    let q = if n.chars().all(|c| c.is_alphanumeric() || "_@%+=:,./-".contains(c)) { format!("'{n}'") } else { format!("'{}'", n.replace('\'', "'\"'\"'")) };
    if e["enabled"] == false { return format!("wlr-randr --output {q} --off"); }
    let mut p = format!("wlr-randr --output {q} --on");
    let m = &e["mode"];
    if truthy(&m["w"]) && truthy(&m["h"]) { p += &format!(" --mode '{}x{}@{:.3}Hz'", f(&m["w"]) as i64, f(&m["h"]) as i64, if truthy(&m["r"]) { f(&m["r"]) } else { 60.0 }); }
    if truthy(&e["scale"]) { p += &format!(" --scale {}", g(f(&e["scale"]))); }
    if !e["pos"].is_null() { p += &format!(" --pos {},{}", f(&e["pos"]["x"]) as i64, f(&e["pos"]["y"]) as i64); }
    if truthy(&e["rotation"]) && e["rotation"] != "normal" { p += &format!(" --transform {}", transform(&e["rotation"])); }
    p
}
fn mtime(p: &Path) -> f64 { std::fs::metadata(p).ok().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()).unwrap_or(0.0) }
fn plain_json(p: &Path) -> Value { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(Value::is_object).unwrap_or(json!({})) }
fn offset(v: &Value) -> i64 { number(v).filter(|n| n.is_finite()).map(|n| py_round(n).clamp(-40, 40)).unwrap_or(0) }

/// What you saved, with a newer display.sh's lines on top (written by something else). Never written here.
fn saved() -> Value {
    let (js, sh) = (nimbus("screens.json"), nimbus("display.sh"));
    let d = plain_json(&js);
    let mut outs: Obj = d["outputs"].as_object().into_iter().flatten().filter(|(_, v)| v.is_object()).map(|(k, v)| (k.clone(), v.clone())).collect();
    if !js.exists() || mtime(&sh) > mtime(&js) + 1.0 {
        for (n, e) in parse_display_sh(&String::from_utf8_lossy(&std::fs::read(&sh).unwrap_or_default())) { merge(&mut outs, &n, &e); }
    }
    json!({"outputs": outs, "tearing": d["tearing"], "desktopsMainOnly": truthy(&d["desktopsMainOnly"]), "autoBrightness": truthy(&d["autoBrightness"]), "autoBrightnessOffset": offset(&d["autoBrightnessOffset"]),
           "reconnectRestore": d["reconnectRestore"] != false, "gamesScreen": if d["gamesScreen"].is_object() { d["gamesScreen"].clone() } else { Value::Null }})
}
/// A screen's settings over the ones it had: what isn't said stays.
fn merge(outs: &mut Obj, n: &str, e: &Value) {
    let cur = outs.entry(n).or_insert(json!({}));
    if !cur.is_object() { *cur = json!({}); }
    if let (Some(c), Some(e)) = (cur.as_object_mut(), e.as_object()) { c.extend(e.clone()); }
}
/// What a screen shows now, as it's saved.
fn entry_of(o: &Value) -> Value {
    let pos = if truthy(&o["position"]) { o["position"].clone() } else { json!({"x": 0, "y": 0}) };
    let mut e = json!({"enabled": is_on(o), "scale": if truthy(&o["scale"]) { o["scale"].clone() } else { json!(1) }, "pos": pos, "rotation": if truthy(&o["rotation"]) { o["rotation"].clone() } else { "normal".into() }});
    if let Some(m) = mode_now(o) { e["mode"] = json!({"w": m["width"], "h": m["height"], "r": round_to(f(&m["refresh"]), 3)}); }
    e
}
/// Into screens.json (each screen's settings merged) and display.sh (those screens' lines replaced, every other one kept).
/// display.sh first, so screens.json is the newer of the two.
fn save(entries: &Obj, extra: Obj) -> Res<()> {
    let bad = |e: std::io::Error| No::Bad(os_error(&e));
    if !entries.is_empty() {
        let sh = nimbus("display.sh");
        let _lock = settings::lock(&sh).map_err(bad)?;
        let old = std::fs::read(&sh).unwrap_or_default();
        let mut cur = saved()["outputs"].as_object().cloned().unwrap_or_default();
        for (n, e) in entries { merge(&mut cur, n, e); }
        let mut t = "#!/bin/sh\n# Written by Hearth Settings › Display (hearth-screens; the settings are in screens.json)\n".as_bytes().to_vec();
        for l in old.split(|b| *b == b'\n').filter(|l| l.starts_with(b"wlr-randr ")) {
            let says = parse_display_sh(&String::from_utf8_lossy(l));
            if !entries.keys().any(|n| says.contains_key(n)) { t.extend_from_slice(l); t.push(b'\n'); }
        }
        for n in entries.keys() { t.extend_from_slice(display_line(n, &cur[n]).as_bytes()); t.push(b'\n'); }
        settings::write_bytes(&sh, &t, |b| !b.iter().all(u8::is_ascii_whitespace)).map_err(bad)?;
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755));
    }
    settings::update_json(&nimbus("screens.json"), |d| {
        let outs = d.entry("outputs").or_insert(json!({}));
        if !outs.is_object() { *outs = json!({}); }
        if let Some(o) = outs.as_object_mut() { for (n, e) in entries { merge(o, n, e); } }
        d.extend(extra);
        d.insert("version".into(), 1.into());
    }).map_err(bad)?;
    settings::log_event(&format!("Screens kept: {}", dumps(&sorted(&Value::Object(entries.clone())))));
    Ok(())
}
fn keep(names: &[String], live: &[Value]) -> Res<()> { save(&live.iter().filter(|o| names.iter().any(|n| n == name(o))).map(|o| (name(o).to_string(), entry_of(o))).collect(), Map::new()) }

// ---------------------------------------------------------------------- changing them
/// The screen's own mode for {w, h, r} (r rounded, as the buttons show it; 0: its fastest).
fn mode_of<'a>(o: &'a Value, want: &Value) -> Option<&'a Value> {
    let (w, h, r) = (f(&want["w"]) as i64, f(&want["h"]) as i64, f(&want["r"]));
    modes(o).iter().filter(|m| f(&m["width"]) as i64 == w && f(&m["height"]) as i64 == h && (r == 0.0 || py_round(f(&m["refresh"])) == py_round(r)))
        .reduce(|a, b| if f(&b["refresh"]) > f(&a["refresh"]) { b } else { a })
}
fn asked_mode(m: &Value) -> String { format!("{} × {} at {} Hz", py_str(&m["w"]), py_str(&m["h"]), py_round(f(&m["r"]))) }
/// The screens left on after these changes.
fn left_on<'a>(live: &'a [Value], ch: &Obj) -> Vec<&'a str> {
    live.iter().filter(|o| ch.get(name(o)).and_then(|c| c.get("enabled")).map(truthy).unwrap_or_else(|| is_on(o))).map(name).collect()
}
fn arguments(live: &[Value], ch: &Obj) -> Res<Vec<String>> {
    let mut a: Vec<String> = vec!["wlr-randr".into()];
    let mut add = |k: &str, v: Option<String>| { a.push(k.into()); a.extend(v); };
    for (n, e) in ch {
        let Some(o) = named(live, n) else { return no(format!("There is no screen called {n} now.")) };
        add("--output", Some(n.clone()));
        if e["enabled"] == false { add("--off", None); continue; }
        if truthy(&e["enabled"]) { add("--on", None); }
        if truthy(&e["mode"]) {
            let Some(m) = mode_of(o, &e["mode"]) else { return no(format!("This screen doesn't list {}.", asked_mode(&e["mode"]))) };
            add("--mode", Some(format!("{}x{}@{:.3}Hz", f(&m["width"]) as i64, f(&m["height"]) as i64, f(&m["refresh"]))));
        }
        if truthy(&e["scale"]) { add("--scale", Some(g(f(&e["scale"])))); }
        if !e["pos"].is_null() { add("--pos", Some(format!("{},{}", (f(&e["pos"]["x"]) as i64).max(0), (f(&e["pos"]["y"]) as i64).max(0)))); }
        if truthy(&e["rotation"]) { add("--transform", Some(transform(&e["rotation"]).into())); }
        if let Some((_, l)) = KWIN_ONLY.iter().find(|k| e.get(k.0).is_some()) { return no(format!("{l}: {NEEDS_KWIN}")); }
    }
    Ok(a)
}
/// Changes the screens now, saving nothing. The screens after it, and what a screen didn't take.
fn apply(ch: &Obj, live: Vec<Value>) -> Res<(Vec<Value>, String)> {
    if ch.is_empty() { return Ok((live, String::new())); }
    if !live.is_empty() && left_on(&live, ch).is_empty() { return no("That's the only screen that's on, so it stays on."); }
    let a = arguments(&live, ch)?;
    let (code, o, err) = ask(&a.iter().map(String::as_str).collect::<Vec<_>>(), 20.0);
    let after = read();
    let mut problem = String::new();
    for (n, e) in ch.iter().filter(|(_, e)| truthy(&e["mode"])) {
        let (w, Some(m)) = (&e["mode"], named(&after, n).filter(|o| is_on(o)).and_then(mode_now)) else { continue };
        let same = m["width"] == w["w"] && m["height"] == w["h"] && (!truthy(&w["r"]) || py_round(f(&m["refresh"])) == py_round(f(&w["r"])));
        if !same { problem = format!("The screen stayed at {} × {}, {} Hz: it didn't accept {}.", f(&m["width"]) as i64, f(&m["height"]) as i64, py_round(f(&m["refresh"])), asked_mode(w)); }
    }
    if code != 0 && problem.is_empty() { problem = last_line(&err, &o).map(|l| cut(&l, 200)).unwrap_or_else(|| "The screen didn't accept that.".into()); }
    Ok((after, problem))
}

// ---------------------------------------------------------------------- the main screen, and the one games open on
/// Never a cooler's screen; kept by model and serial (found again on another plug), and the plug.
fn choice(live: &[Value], n: &str, cooler: &str) -> Res<Value> {
    let Some(o) = named(live, n) else { return no("That screen isn't plugged in now") };
    if o["cooler"] == true { return no(cooler); }
    Ok(json!({"name": n, "model": text(&o["model"]), "serial": text(&o["serial"])}))
}
fn set_main(n: &str) -> Res<Value> {
    let c = choice(&read(), n, "A cooler's screen can't be the main screen")?;
    save(&Map::new(), Map::from_iter([("main".into(), c)]))?;
    xprimary(None);
    Ok(info(None))
}
fn set_games(n: &str) -> Res<Value> {
    let c = if ["", "auto", "main"].contains(&n) { Value::Null } else { choice(&read(), n, "Games can't open on a cooler's screen")? };
    save(&Map::new(), Map::from_iter([("gamesScreen".into(), c)]))?;
    let mut i = info(None);
    i["games"] = xprimary(None);
    Ok(i)
}
/// The screen games open on, and why.
fn games_screen(live: &[Value], sv: &Value) -> (String, &'static str) {
    let usable: Vec<&Value> = live.iter().filter(|o| is_on(o) && o["cooler"] != true).collect();
    let want = &sv["gamesScreen"];
    if truthy(want) {
        let by_id = usable.iter().find(|o| truthy(&want["model"]) && o["model"] == want["model"] && text(&o["serial"]) == text(&want["serial"]));
        if let Some(o) = by_id.or_else(|| usable.iter().find(|o| o["name"] == want["name"])) { return (name(o).into(), "your pick"); }
    }
    if let Some(o) = usable.iter().find(|o| o["main"] == true) { return (name(o).into(), if truthy(want) { "your pick isn't plugged in or is off, so the main screen" } else { "the main screen" }); }
    usable.first().map(|o| (name(o).to_string(), "the first screen that's on")).unwrap_or((String::new(), "no screen that's on (a cooler's screen is never used)"))
}
/// Wine and Proton games open on X's main screen: Xwayland is told which that is.
fn xprimary(live: Option<&[Value]>) -> Value {
    let read_now;
    let live = match live { Some(l) => l, None => { read_now = read(); &read_now } };
    let (n, why) = games_screen(live, &saved());
    if n.is_empty() { return json!({"screen": "", "why": why, "done": false, "problem": why}); }
    let display = var("DISPLAY").unwrap_or_else(|| ":0".into());
    let mut problem = String::new();
    for _ in 0..10 {
        let (code, err) = run::run_with(&["xrandr", "--output", &n, "--primary"], 10.0, None, &[("DISPLAY", &display)]).map(|d| (d.code, d.err)).unwrap_or_else(|e| (127, e.to_string()));
        if code == 0 { return json!({"screen": n, "why": why, "done": true}); }
        problem = Some(cut(err.trim(), 200)).filter(|e| !e.is_empty()).unwrap_or_else(|| format!("xrandr ended with code {code}"));
        if code == 127 { break; }
        std::thread::sleep(std::time::Duration::from_secs(1));   // Xwayland may still be starting
    }
    settings::log_event(&format!("Games screen {n}: {problem}"));
    json!({"screen": n, "why": why, "done": false, "problem": problem})
}

// ---------------------------------------------------------------------- everything Settings › Display shows
/// The light sensor: its own service's (iio-sensor-proxy), else the kernel's file.
fn sensor() -> Option<(&'static str, Option<f64>)> {
    if have("busctl") {
        let bus = if var("HEARTH_SCREENS_SENSOR_BUS").as_deref() == Some("session") { "--user" } else { "--system" };
        let get = |p: &str| {
            let (code, o, _) = ask(&["busctl", bus, "--auto-start=no", "get-property", "net.hadess.SensorProxy", "/net/hadess/SensorProxy", "net.hadess.SensorProxy", p], 2.0);
            o.split_whitespace().nth(1).filter(|_| code == 0).map(String::from)
        };
        if get("HasAmbientLight").as_deref() == Some("true") { return Some(("iio-sensor-proxy", get("LightLevel").and_then(|l| l.parse::<f64>().ok()).map(|l| l.max(0.0)))); }
    }
    let (file, by) = sysfs_sensor()?;
    Some(("sysfs", files::read(file).and_then(|t| t.parse::<f64>().ok()).map(|l| (l * by).max(0.0))))
}
fn sysfs_sensor() -> Option<(PathBuf, f64)> {
    starting(std::env::var("HEARTH_SCREENS_IIO").unwrap_or_else(|_| "/sys/bus/iio/devices".into()), "iio:device").iter().find_map(|d| {
        let (input, raw) = (d.join("in_illuminance_input"), d.join("in_illuminance_raw"));
        if input.exists() { return Some((input, 1.0)); }
        raw.exists().then(|| (raw, files::read(d.join("in_illuminance_scale")).and_then(|t| t.parse().ok()).unwrap_or(1.0)))
    })
}
fn auto_status(sv: &Value) -> Value {
    let s = sensor();
    let on = sv["autoBrightness"] == true;
    let st = if on { plain_json(&files::runtime_dir().unwrap_or_else(|| "/tmp".into()).join("hearth-autobright.json")) } else { json!({}) };
    json!({"capable": s.is_some(), "source": s.map(|s| s.0), "on": on, "offset": sv["autoBrightnessOffset"], "paused": truthy(&st["paused"]), "lux": st["lux"]})
}
fn night() -> Value {
    let d = plain_json(&files::home().join(".local/share/nimbus/desktop.json"));
    let mut n = json!({"nightLight": false, "nightTemp": 3700, "nightMode": "times", "nightFrom": "19:30", "nightTo": "07:00", "nightLat": 0, "nightLon": 0, "nightPlace": "", "nightFade": 30});
    if let Some(o) = n.as_object_mut() { for (k, v) in o.iter_mut() { if let Some(x) = d.get(k) { *v = x.clone(); } } }
    n["engine"] = "wlsunset".into();
    n["available"] = have("wlsunset").into();
    n
}
/// Which of Super+P's choices is in use now.
fn switch_state(live: &[Value]) -> &'static str {
    let on: Vec<&Value> = live.iter().filter(|o| is_on(o)).collect();
    if live.len() < 2 || on.len() == 1 {
        let main = live.iter().find(|o| o["priority"] == 1).or(on.first().copied());
        return if on.is_empty() || main.is_none_or(|m| m["name"] == on[0]["name"]) { "main" } else { "other" };
    }
    "extend"
}
fn info(live: Option<Vec<Value>>) -> Value {
    let live = live.unwrap_or_else(read);
    let sv = saved();
    let kde = |file: &str, group: &str, key: &str| kconfig::effective(file).and_then(|c| c.get(group)?.get(key).cloned());
    let tearing = if sv["tearing"].is_null() { ini(&nimbus("../kwinrc"), "Compositing", "AllowTearing").unwrap_or_else(|| "true".into()) == "true" } else { truthy(&sv["tearing"]) };
    let (screen, why) = games_screen(&live, &sv);
    let pick = if truthy(&sv["gamesScreen"]["name"]) { sv["gamesScreen"]["name"].clone() } else { "auto".into() };
    let not_false = |v: Option<String>| !v.is_some_and(|v| v.eq_ignore_ascii_case("false"));
    json!({
        "wm": "labwc", "outputs": live, "saved": sv, "games": {"screen": screen, "why": why, "pick": pick}, "nightLight": night(),
        "tearing": {"capable": false, "on": tearing, "why": NEEDS_KWIN}, "mirror": {"capable": false, "why": NEEDS_KWIN}, "iccProfiles": [],
        "x11Scale": {"capable": false, "self": not_false(kde("kdeglobals", "KScreen", "XwaylandClientsScale")), "why": NEEDS_KWIN},
        "barrier": {"capable": false, "px": kde("kwinrc", "EdgeBarrier", "EdgeBarrier").and_then(|p| p.trim().parse::<i64>().ok()).unwrap_or(100),
                    "corner": not_false(kde("kwinrc", "EdgeBarrier", "CornerBarrier")), "why": NEEDS_KWIN},
        "desktops": {"capable": false, "mode": if sv["desktopsMainOnly"] == true { "main" } else { "all" }, "perScreen": false, "why": NEEDS_KWIN},
        "autoBrightness": auto_status(&sv), "reconnectRestore": sv["reconnectRestore"], "switch": switch_state(&live),
    })
}
/// One value from one KDE file, as it is there.
fn ini(p: &Path, group: &str, key: &str) -> Option<String> {
    let t = String::from_utf8_lossy(&std::fs::read(p).ok()?).into_owned();
    let mut l = t.lines().skip_while(|l| l.trim() != format!("[{group}]")).skip(1).take_while(|l| !l.trim().starts_with('['));
    l.find_map(|l| l.split_once('=').filter(|x| x.0.trim() == key).map(|x| x.1.trim().to_string()))
}

// ---------------------------------------------------------------------- Super+P: one screen, extend
fn logical_width(o: &Value) -> i64 {
    let usual = json!({"width": 1920, "height": 1080});
    let m = mode_now(o).or_else(|| modes(o).iter().find(|m| truthy(&m["preferred"]))).or(modes(o).first()).unwrap_or(&usual);
    py_round(f(&m[if o["rotation"] == "left" || o["rotation"] == "right" { "height" } else { "width" }]) / scale(o))
}
fn plan(mode: &str, live: &[Value]) -> Res<Obj> {
    if mode == "mirror" { return no(NEEDS_KWIN); }
    let Some(main) = live.iter().find(|o| o["priority"] == 1).or_else(|| live.iter().find(|o| is_on(o))).or(live.first()) else { return no("No screens are connected.") };
    let others: Vec<&Value> = live.iter().filter(|o| o["name"] != main["name"]).collect();
    if (mode == "other" || mode == "extend") && others.is_empty() { return no("Only one screen is connected."); }
    let mut ch = Map::new();
    let mut put = |o: &Value, e: Value| { ch.insert(name(o).into(), e); };
    let off = || json!({"enabled": false});
    match mode {
        "main" => {
            if !is_on(main) { put(main, json!({"enabled": true})); }
            for o in others.iter().filter(|o| is_on(o)) { put(o, off()); }
        }
        "other" => {
            if !is_on(others[0]) { put(others[0], json!({"enabled": true, "pos": {"x": 0, "y": 0}})); }
            if is_on(main) { put(main, off()); }
            for o in others[1..].iter().filter(|o| is_on(o)) { put(o, off()); }
        }
        "extend" => {
            let mut right = live.iter().filter(|o| is_on(o)).map(|o| f(&o["position"]["x"]) as i64 + logical_width(o)).max().unwrap_or(0);
            for o in live.iter().filter(|o| !is_on(o)) { put(o, json!({"enabled": true, "pos": {"x": right, "y": 0}})); right += logical_width(o); }
        }
        m => return no(format!("Unknown choice {m}")),
    }
    Ok(ch)
}

// ---------------------------------------------------------------------- at Desktop Mode's start
fn restore_plan(live: &[Value], sv: &Value) -> (Obj, Vec<String>) {
    let (mut ch, mut left) = (Map::new(), Vec::new());
    for o in live {
        let e = &sv["outputs"][name(o)];
        if !truthy(e) { if let Some(s) = needs_scale(o) { ch.insert(name(o).into(), json!({"scale": s})); } continue; }
        let mut c = Map::new();
        if let Some(on) = e.get("enabled").map(truthy).filter(|on| *on != is_on(o)) { c.insert("enabled".into(), on.into()); }
        if e["enabled"] != false {
            if truthy(&e["mode"]) {
                match (mode_of(o, &e["mode"]), mode_now(o)) {
                    (None, _) => left.push(format!("{}: {} (the screen doesn't list it now)", name(o), asked_mode(&e["mode"]))),
                    (Some(m), Some(n)) if n["width"] == m["width"] && n["height"] == m["height"] && n["refresh"] == m["refresh"] => {}
                    (Some(m), _) => { c.insert("mode".into(), json!({"w": m["width"], "h": m["height"], "r": m["refresh"]})); }
                }
            }
            if truthy(&e["scale"]) && (f(&e["scale"]) - scale(o)).abs() > 0.001 { c.insert("scale".into(), json!(f(&e["scale"]))); }
            let p = &e["pos"];
            if !p.is_null() && (number(&p["x"]), number(&p["y"])) != (number(&o["position"]["x"]), number(&o["position"]["y"])) { c.insert("pos".into(), p.clone()); }
            if truthy(&e["rotation"]) && e["rotation"] != o["rotation"] { c.insert("rotation".into(), e["rotation"].clone()); }
        }
        if !c.is_empty() { ch.insert(name(o).into(), Value::Object(c)); }
    }
    // A cooler's little screen isn't a desktop: turned off, unless it's the only one, you turned it on yourself, or the Cooler
    // Screen app shows on it.
    let app_on = || truthy(&plain_json(&nimbus("cooler-screen.json"))["on"]);
    if live.iter().any(|o| is_on(o) && o["cooler"] != true) {
        for o in live.iter().filter(|o| o["cooler"] == true && is_on(o) && sv["outputs"][name(o)]["enabled"] != true) {
            if !app_on() { merge(&mut ch, name(o), &json!({"enabled": false})); }
        }
    }
    // Never every screen off: one turned off, and the one left on unplugged now.
    if !live.is_empty() && left_on(live, &ch).is_empty() {
        for c in ch.values_mut().filter_map(Value::as_object_mut) { c.shift_remove("enabled"); }
        if !is_on(&live[0]) { merge(&mut ch, name(&live[0]), &json!({"enabled": true})); }
        left.push("turning every screen off (the one that was left on isn't connected now)".into());
    }
    ch.retain(|_, c| truthy(c));
    (ch, left)
}
/// Puts the saved settings back at Desktop Mode's start. `reconnect`: a screen came back; no screen that's on is turned off then.
fn restore(reconnect: bool) -> Value {
    let live = read();
    let (mut ch, mut left) = restore_plan(&live, &saved());
    if reconnect {
        for o in live.iter().filter(|o| is_on(o)) {
            if let Some(c) = ch.get_mut(name(o)).and_then(Value::as_object_mut) { if c.get("enabled") == Some(&json!(false)) { c.shift_remove("enabled"); } }
        }
        ch.retain(|_, c| truthy(c));
    }
    if !ch.is_empty() {
        let problem = match apply(&ch, live) { Ok((_, p)) => p, Err(No::Refused(e) | No::NoWindow(e) | No::Bad(e)) => e };
        if !problem.is_empty() {
            // Again without the modes: a screen at its own is better than settings left half done.
            let mut plain = ch.clone();
            for c in plain.values_mut().filter_map(Value::as_object_mut) { c.shift_remove("mode"); }
            plain.retain(|_, c| truthy(c));
            let _ = apply(&plain, read());
            left.push(problem);
        }
    }
    if !left.is_empty() {
        let said = left.join("; ");
        notice(&format!("screens:{}", cut(&left.join("|"), 200)), &format!("Hearth left out some of your screen settings this time: {said}. They are still saved; Settings › Display shows what the screen is using."), "Hearth screens");
        settings::log_event(&format!("Screens at start left out: {said}"));
    }
    json!({"wm": "labwc", "changed": ch, "leftOut": left, "games": xprimary(None)})
}
/// Tells the person once per id (hearth_settings_io's notice, with this title).
fn notice(id: &str, t: &str, title: &str) {
    let d = var("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| files::home().join(".local/state")).join("nimbus/settings-notified");
    let mark = d.join(&sha1_smol::Sha1::from(id.as_bytes()).digest().to_string()[..16]);
    if mark.exists() { return; }
    settings::log_event(&format!("notice: {t}"));
    let _ = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(mark, format!("{t}\n")));
    if var("DBUS_SESSION_BUS_ADDRESS").or(var("XDG_RUNTIME_DIR")).is_some() {
        let quiet = std::process::Stdio::null;
        let _ = std::process::Command::new("notify-send").args(["-a", "Hearth", title, t]).stdout(quiet()).stderr(quiet()).spawn();
    }
}
fn autoscale() -> Value {
    let live = read();
    let ch: Obj = live.iter().filter_map(|o| Some((name(o).to_string(), json!({"scale": needs_scale(o)?})))).collect();
    if !ch.is_empty() { let _ = apply(&ch, live); }
    json!({"changed": ch})
}

// ---------------------------------------------------------------------- external screens' brightness (DDC/CI)
/// `ddcutil detect --terse` → each screen's plug and its bus. Only the ones it calls a Display.
fn detected(o: &str) -> std::collections::BTreeMap<String, String> {
    let (mut found, mut bus, mut valid) = (std::collections::BTreeMap::new(), None, false);
    for l in o.lines() {
        if ["Display", "Invalid display", "Phantom display"].iter().any(|p| l.strip_prefix(p).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))) { bus = None; valid = l.starts_with("Display"); continue; }
        let Some((k, v)) = l.trim_start().split_once(':').map(|(k, v)| (k, v.trim())) else { continue };
        if k == "I2C bus" { bus = v.strip_prefix("/dev/i2c-").map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>()).filter(|n| !n.is_empty()).or(bus); }
        if k == "DRM connector" || k == "DRM_connector" {
            let c = v.strip_prefix("card").map(|c| c.trim_start_matches(|c: char| c.is_ascii_digit())).and_then(|c| c.strip_prefix('-')).and_then(|c| c.split_whitespace().next());
            if let (Some(c), Some(b), true) = (c, &bus, valid) { found.insert(c.to_string(), b.clone()); }
        }
    }
    found
}
fn ddc() -> Value {
    let not = |why: String| json!({"available": false, "why": why, "screens": []});
    if !have("ddcutil") || starting("/dev", "i2c-").is_empty() { return not("ddcutil or the i2c-dev module is missing".into()); }
    let (code, o, err) = ask(&["ddcutil", "detect", "--terse"], 15.0);
    if code != 0 { return not(last_line(&err, &o).map(|l| cut(&l, 160)).unwrap_or_else(|| "ddcutil found no screens".into())); }
    let screens: Vec<Value> = detected(&o).into_iter().filter_map(|(n, b)| {
        let (code, o, _) = ask(&["ddcutil", "--bus", &b, "getvcp", "10", "--terse"], 6.0);
        let w: Vec<&str> = o.split_whitespace().collect();
        let v = w.windows(5).find(|w| w[..3] == ["VCP", "10", "C"] && digits(w[3]) && digits(w[4])).filter(|_| code == 0)?;
        let (now, most) = (v[3].parse::<i64>().ok()?, v[4].parse::<i64>().ok()?);
        Some(json!({"name": n, "bus": b.parse::<i64>().ok()?, "value": now, "max": if most == 0 { 100 } else { most }}))
    }).collect();
    json!({"available": true, "why": if screens.is_empty() { "No screen answered over DDC/CI (turn DDC/CI on in the screen's own menu)" } else { "" }, "screens": screens})
}
fn ddc_set(n: &str, pct: &str) -> Res<Value> {
    let d = ddc();
    let Some(s) = d["screens"].as_array().into_iter().flatten().find(|s| s["name"] == n) else { return no(format!("{n} doesn't answer over DDC/CI.")) };
    let p = pct.trim().parse::<f64>().map_err(|_| No::Bad(format!("could not convert string to float: {}", repr(pct))))?;
    let v = py_round(p.min(100.0).max(0.0) * f(&s["max"]) / 100.0);
    let (code, o, err) = ask(&["ddcutil", "--bus", &py_str(&s["bus"]), "setvcp", "10", &v.to_string()], 10.0);
    if code != 0 {
        let why = cut(if err.is_empty() { &o } else { &err }.trim(), 160);
        return no(format!("The screen didn't take it: {}", if why.is_empty() { code.to_string() } else { why }));
    }
    Ok(json!({"name": n, "value": v, "max": s["max"]}))
}

// ---------------------------------------------------------------------- screenshots (grim)
fn grab(a: &[&str]) -> Res<i32> {
    let mode = a.first().copied().unwrap_or("");
    if !["screen", "all", "window", "area"].contains(&mode) { return no("grab what? screen, all, window or area"); }
    let (mut screen, mut place, mut pointer, mut file, mut i) = (None, None, false, None, 1);
    while i < a.len() {
        match (a[i], a.get(i + 1).copied()) {
            ("--screen", Some(v)) => { screen = Some(v); i += 1; }
            ("--geometry", Some(v)) => {
                let n: Vec<i64> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                if n.len() != 4 || v.split(',').count() != 4 || n[2] <= 0 || n[3] <= 0 { return no(format!("Not an area: {v} (it's X,Y,WIDTH,HEIGHT)")); }
                place = Some(format!("{},{} {}x{}", n[0], n[1], n[2], n[3]));
                i += 1;
            }
            ("--out", Some(v)) => { file = Some(v); i += 1; }
            ("--pointer", _) => pointer = true,
            (x, _) => return no(format!("Unknown option {x}")),
        }
        i += 1;
    }
    let Some(file) = file.filter(|f| !f.is_empty()) else { return no("Where should the picture go? (--out FILE, or --out - for the output)") };
    if mode == "area" && place.is_none() { return no("An area needs --geometry X,Y,WIDTH,HEIGHT"); }
    let mut c: Vec<String> = vec!["grim".into()];
    if pointer { c.push("-c".into()); }
    match (mode, place) {
        ("area" | "window", Some(p)) => c.extend(["-g".into(), p]),
        // labwc tells nobody which window is active: Capture gives its place, or gets exit 3.
        ("window", None) => return Err(No::NoWindow("labwc can't say which window is active; give the window's place with --geometry.".into())),
        ("screen", _) => {
            let live = read();
            let on: Vec<&str> = live.iter().filter(|o| is_on(o)).map(name).collect();
            let n = match screen {
                None => on.first().copied(),
                Some(s) if on.contains(&s) => Some(s),
                Some(s) => {
                    let Ok(n) = s.trim().parse::<i64>() else { return no(format!("There is no screen called {s}.")) };
                    let Some(x) = on.get((n - 1).max(0) as usize) else { return no(format!("There is no screen {s} (there are {}).", on.len())) };
                    Some(*x)
                }
            };
            if let Some(n) = n { c.extend(["-o".into(), n.into()]); }
        }
        _ => {}
    }
    c.push(file.into());
    Ok(grim(&c))
}
fn grim(c: &[String]) -> i32 { let e = run::exec(c, &[], false); eprintln!("grim: {}", os_error(&e)); 1 }

// ---------------------------------------------------------------------- the commands
fn parse(t: &str, empty: &str) -> Res<Value> { serde_json::from_str(if t.is_empty() { empty } else { t }).map_err(|e| No::Bad(e.to_string())) }
fn option(o: &Value) -> Res<Value> {
    if ["x11Scale", "barrier", "desktopsMainOnly"].iter().any(|k| o.get(k).is_some()) { return no(NEEDS_KWIN); }
    let mut e = Map::new();
    if let Some(v) = o.get("autoBrightness") {
        if truthy(v) && sensor().is_none() { return no("This PC has no light sensor."); }
        e.insert("autoBrightness".into(), truthy(v).into());
    }
    if let Some(v) = o.get("autoBrightnessOffset") { e.insert("autoBrightnessOffset".into(), offset(v).into()); }
    if let Some(v) = o.get("reconnectRestore") { e.insert("reconnectRestore".into(), truthy(v).into()); }
    if !e.is_empty() { save(&Map::new(), e)?; }
    Ok(info(None))
}
fn act(cmd: &str, a: &[&str]) -> Res<Result<Value, i32>> {
    let given = std::env::var("HEARTH_INPUT").unwrap_or_default();
    let arg = a.first().copied().unwrap_or(&given);
    Ok(Ok(match cmd {
        "get" => read().into(),
        "info" => info(None),
        "apply" | "set" => {
            let ch = parse(arg, "{}")?;
            let outs = ch["outputs"].as_object().cloned().unwrap_or_default();
            let (live, problem) = apply(&outs, read())?;
            if cmd == "set" {
                if ch.get("tearing").is_some() { return no(format!("Tearing: {NEEDS_KWIN}")); }
                if problem.is_empty() && !outs.is_empty() { keep(&outs.keys().cloned().collect::<Vec<_>>(), &live)?; }
            }
            let mut i = info(Some(live));
            i["problem"] = problem.into();
            i
        }
        "keep" => {
            let n = parse(arg, "[]")?;
            let n: Vec<String> = n.as_array().cloned().unwrap_or_else(|| vec![n]).iter().map(py_str).collect();
            keep(&n, &read())?;
            info(None)
        }
        "main" => set_main(arg)?,
        "games" => set_games(arg)?,
        "xprimary" => xprimary(None),
        "restore" => restore(arg == "reconnect"),
        "autoscale" => autoscale(),
        "night" => { if !arg.trim().is_empty() { parse(arg, "")?; } json!({"engine": "wlsunset"}) }
        "plan" => {
            let (live, mode) = (read(), if arg.is_empty() { "extend" } else { arg });
            let ch = plan(mode, &live)?;
            let prev: Obj = live.iter().filter(|o| ch.contains_key(name(o))).map(|o| (name(o).to_string(), entry_of(o))).collect();
            let mut n: Vec<&String> = ch.keys().collect();
            n.sort();
            json!({"mode": mode, "changes": {"outputs": ch}, "prev": {"outputs": prev}, "names": n})
        }
        "option" => option(&parse(arg, "{}")?)?,
        "ddc" => ddc(),
        "ddc-set" if a.len() >= 2 => ddc_set(a[0], a[1])?,
        "brightness" if a.len() >= 2 => return Ok(Err(switch::python_does_this())),
        "light" => { let s = sensor(); json!({"sensor": s.is_some(), "source": s.map(|s| s.0), "lux": s.and_then(|s| s.1)}) }
        "shot" => return Ok(Err(grim(&std::iter::once("grim").chain(a.iter().copied()).map(String::from).collect::<Vec<_>>()))),
        "grab" => return Ok(Err(grab(a)?)),
        _ => { eprintln!("{USAGE}"); return Ok(Err(1)); }
    }))
}
const USAGE: &str = include_str!("screens.txt");

pub fn run(a: &[String]) -> i32 {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let cmd = a.first().copied().unwrap_or("");
    // KWin, its preview pictures, and the light sensor's loop (it has to stay on the bus to hold the sensor).
    if on_kwin() || var("HEARTH_SCREENS_FIXTURE").is_some() || cmd == "autobright" { return switch::python_does_this(); }
    match act(cmd, a.get(1..).unwrap_or(&[])) {
        Ok(Ok(v)) => { out!("{}", dumps(&v)); 0 }
        Ok(Err(code)) => code,
        Err(No::Refused(e)) => { out!("error: {e}"); 1 }
        Err(No::NoWindow(e)) => { out!("error: {e}"); 3 }
        Err(No::Bad(e)) => { out!("error: {e}"); 2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_and_words() {
        assert_eq!([1.25, 1.0, 1.5, 1.3333333, 0.00001, 1234567.0].map(g), ["1.25", "1", "1.5", "1.33333", "1e-05", "1.23457e+06"]);
        assert_eq!(split_words("a 'b c' \"d\\\"e\" f\\ g ''"), Some(vec!["a".into(), "b c".into(), "d\"e".into(), "f g".into(), "".into()]));
        assert_eq!(split_words("a 'b"), None);
    }
    #[test]
    fn ddcutils_screens() {
        let o = "Display 1\n   I2C bus:  /dev/i2c-5\n   DRM connector:  card1-DP-3\n   Monitor: X\n\nInvalid display\n   I2C bus: /dev/i2c-6\n   DRM connector: card1-eDP-1\nDisplay 2\n   I2C bus: /dev/i2c-12\n   DRM_connector: card0-HDMI-A-1\n";
        assert_eq!(detected(o).into_iter().collect::<Vec<_>>(), [("DP-3".to_string(), "5".to_string()), ("HDMI-A-1".into(), "12".into())]);
    }
    #[test]
    fn never_every_screen_off() {
        let live = [json!({"name": "A", "enabled": true, "modes": []}), json!({"name": "B", "enabled": false, "modes": []})];
        let (ch, left) = restore_plan(&live, &json!({"outputs": {"A": {"enabled": false}}}));
        assert!(ch.is_empty() && left.len() == 1);
        assert!(matches!(apply(json!({"A": {"enabled": false}}).as_object().unwrap(), live.to_vec()), Err(No::Refused(_))));
    }
}
