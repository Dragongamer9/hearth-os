//! Resolution, refresh rate and scale (Settings › Display). Port of hosts/linux/src/display.js. Which tool does
//! the work depends on where Hearth runs:
//!   gamescope (Game Mode)       an external screen's real modes from gamescope (GAMESCOPE_DISPLAY_MODE_LIST_EXTERNAL),
//!                               else the kernel's sizes; a new mode is a gamescope option (-W -H -r: gamescope picks
//!                               that exact mode when it starts, or falls back to the screen's own), applied by
//!                               restarting Game Mode, and switched back by itself unless you keep it (a screen that
//!                               can't show it stays black: 20 seconds later it's back as it was). The built-in
//!                               screen's refresh rate changes on the spot (GAMESCOPE_DYNAMIC_REFRESH, as SteamOS
//!                               does). Scale is Hearth's own interface zoom
//!   kde       (Plasma)          kscreen-doctor; Plasma remembers the settings itself
//!   screens   (Mantel: labwc or KWin, 1.14) Desktop Mode's own hearth-screens (docs/SCREENS.md): it changes the
//!                               screen (wlr-randr / kscreen-doctor) and keeps it in ~/.config/nimbus/screens.json, the
//!                               one source of truth, with display.sh kept in step; nothing here writes either file
//!   wlr       (labwc, Sway...)  wlr-randr; saved to ~/.config/nimbus/display.sh, which Desktop Mode runs at start
//!   xrandr    (X11 desktops)    xrandr; scale is Hearth's interface zoom

use serde_json::{json, Value};
use std::path::Path;

pub const SCALES: [u32; 5] = [100, 125, 150, 175, 200];
// gamescope can't list refresh rates; these are the usual ones (it uses the nearest the screen has).
const COMMON_RATES: [f64; 9] = [30.0, 40.0, 50.0, 60.0, 75.0, 90.0, 120.0, 144.0, 165.0];

#[derive(Debug, Clone, PartialEq)]
pub struct Mode { pub id: String, pub w: u32, pub h: u32, pub rate: f64, pub exact: f64 }

#[derive(Debug, Clone, Default)]
pub struct Screen { pub output: String, pub modes: Vec<Mode>, pub current: Option<(u32, u32, f64)>, pub preferred: Option<(u32, u32)>, pub scale: u32 }

fn round2(n: f64) -> f64 { (n * 100.0).round() / 100.0 }
fn mode(w: u32, h: u32, rate: f64) -> Mode { Mode { id: String::new(), w, h, rate: round2(rate), exact: rate } }

pub fn detect() -> Option<&'static str> {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let desk = env("XDG_CURRENT_DESKTOP").to_uppercase();
    if !env("GAMESCOPE_WAYLAND_DISPLAY").is_empty() { return Some("gamescope"); }
    // Mantel (HEARTH_WM=labwc or kwin, set by the session): hearth-screens, so screens.json stays the one source of truth.
    if screens_backend(&env("HEARTH_WM"), &env("WAYLAND_DISPLAY"), screens_helper().is_file()) { return Some("screens"); }
    if desk.contains("KDE") && crate::system::has("kscreen-doctor") { return Some("kde"); }
    if !env("WAYLAND_DISPLAY").is_empty() && crate::system::has("wlr-randr") && !desk.contains("GNOME") { return Some("wlr"); }
    if !env("DISPLAY").is_empty() && env("WAYLAND_DISPLAY").is_empty() && crate::system::has("xrandr") { return Some("xrandr"); }
    None
}

/// Desktop Mode's screens helper (hosts/linux/desktop/shell/hearth-screens), where the session's other helpers are.
pub fn screens_helper() -> std::path::PathBuf { crate::paths::desktop_dir().join("shell/hearth-screens") }

/// Whether Mantel's hearth-screens does the work: in Mantel's session (HEARTH_WM labwc or kwin) on Wayland, when it's there.
pub fn screens_backend(wm: &str, wayland: &str, helper_there: bool) -> bool {
    matches!(wm, "labwc" | "kwin") && !wayland.is_empty() && helper_there
}

/// hearth-screens with these arguments: its JSON line (the last line starting with "{" or "[").
fn screens(args: &[&str]) -> Result<String, String> {
    let helper = screens_helper();
    let h = helper.to_string_lossy().to_string();
    let mut a: Vec<&str> = vec![&h];
    a.extend_from_slice(args);
    let out = crate::system::run_timeout("python3", &a, std::time::Duration::from_secs(30))?;
    out.lines().rev().find(|l| l.starts_with('{') || l.starts_with('[')).map(str::to_string).ok_or_else(|| "hearth-screens said nothing".to_string())
}

/// The change hearth-screens `set` takes for one screen ({"outputs": {name: change}}): applied and kept in screens.json.
pub fn screens_change(output: &str, change: Value) -> String {
    let mut outs = serde_json::Map::new();
    outs.insert(output.to_string(), change);
    json!({"outputs": Value::Object(outs)}).to_string()
}

pub fn parse_kscreen(text: &str) -> Option<Screen> {
    let j: Value = serde_json::from_str(text).ok()?;
    let outs: Vec<&Value> = j["outputs"].as_array()?.iter().filter(|o| o["enabled"] == true && o["connected"] != false).collect();
    let o = outs.iter().find(|o| o["priority"] == 1).or(outs.first())?;
    let modes: Vec<Mode> = o["modes"].as_array().cloned().unwrap_or_default().iter().map(|m| Mode {
        id: m["id"].to_string().trim_matches('"').to_string(), w: m["size"]["width"].as_u64().unwrap_or(0) as u32, h: m["size"]["height"].as_u64().unwrap_or(0) as u32,
        rate: round2(m["refreshRate"].as_f64().unwrap_or(0.0)), exact: m["refreshRate"].as_f64().unwrap_or(0.0) }).collect();
    let cur_id = o["currentModeId"].to_string().trim_matches('"').to_string();
    let cur = modes.iter().find(|m| m.id == cur_id).or(modes.first()).map(|m| (m.w, m.h, m.rate));
    Some(Screen { output: o["name"].as_str().unwrap_or("").into(), modes, current: cur, preferred: None, scale: (o["scale"].as_f64().unwrap_or(1.0) * 100.0).round() as u32 })
}

pub fn parse_wlr(text: &str) -> Option<Screen> {
    let j: Value = serde_json::from_str(text).ok()?;
    let o = j.as_array()?.iter().find(|o| o["enabled"] == true)?;
    let list = o["modes"].as_array().cloned().unwrap_or_default();
    let wh = |m: &Value| (m["width"].as_u64().unwrap_or(0) as u32, m["height"].as_u64().unwrap_or(0) as u32);
    let modes = list.iter().map(|m| { let (w, h) = wh(m); mode(w, h, m["refresh"].as_f64().unwrap_or(0.0)) }).collect();
    let cur = list.iter().find(|m| m["current"] == true).map(|m| { let (w, h) = wh(m); (w, h, round2(m["refresh"].as_f64().unwrap_or(0.0))) });
    let pref = list.iter().find(|m| m["preferred"] == true).map(wh);
    Some(Screen { output: o["name"].as_str().unwrap_or("").into(), modes, current: cur, preferred: pref, scale: (o["scale"].as_f64().unwrap_or(1.0) * 100.0).round() as u32 })
}

pub fn parse_xrandr(text: &str) -> Option<Screen> {
    let mut outs: Vec<(Screen, bool)> = Vec::new();
    let mut in_out = false;
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            in_out = false;
            let mut it = line.split_whitespace();
            if let (Some(name), Some("connected")) = (it.next(), it.next()) {
                outs.push((Screen { output: name.into(), scale: 100, ..Default::default() }, line.contains(" connected primary")));
                in_out = true;
            }
            continue;
        }
        if !in_out { continue; }
        let mut it = line.split_whitespace();
        let Some(res) = it.next() else { continue };
        let Some((w, h)) = res.split_once('x') else { continue };
        let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.trim_end_matches(|c: char| !c.is_ascii_digit()).parse::<u32>()) else { continue };
        let s = &mut outs.last_mut().unwrap().0;
        for tok in it {
            let num: String = tok.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let Ok(r) = num.parse::<f64>() else { continue };
            let m = mode(w, h, r);
            if tok.contains('*') { s.current = Some((w, h, m.rate)); }
            if tok.contains('+') { s.preferred = Some((w, h)); }
            s.modes.push(m);
        }
    }
    let pick = outs.iter().position(|(s, p)| *p && !s.modes.is_empty()).or_else(|| outs.iter().position(|(s, _)| !s.modes.is_empty()))?;
    Some(outs.swap_remove(pick).0)
}

/// The connected screen's resolutions from the kernel (/sys/class/drm/*/modes), native first.
pub fn drm_modes(root: &Path) -> Option<(String, Vec<(u32, u32)>)> {
    let mut names: Vec<String> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("card") && n.contains('-')).collect();
    names.sort();
    for n in names {
        if std::fs::read_to_string(root.join(&n).join("status")).unwrap_or_default().trim() != "connected" { continue; }
        let mut list = Vec::new();
        for l in std::fs::read_to_string(root.join(&n).join("modes")).unwrap_or_default().lines() {
            if let Some((w, h)) = l.split_once('x') {
                let h: String = h.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) { if !list.contains(&(w, h)) { list.push((w, h)); } }
            }
        }
        if !list.is_empty() { return Some((n.split_once('-').map(|x| x.1).unwrap_or(&n).to_string(), list)); }
    }
    None
}

/// gamescope's list of an external screen's modes: "1920x1080@60 1920x1080@144 3840x2160@60 ...".
pub fn parse_gamescope_modes(text: &str) -> Vec<Mode> {
    text.split_whitespace().filter_map(|t| {
        let (wh, r) = t.split_once('@')?;
        let (w, h) = wh.split_once('x')?;
        Some(mode(w.parse().ok()?, h.parse().ok()?, r.parse::<f64>().ok()?))
    }).filter(|m| m.w > 0 && m.h > 0 && m.rate > 0.0).collect()
}

/// The external screen's modes as gamescope sees them (empty on the built-in screen or outside Game Mode).
fn gamescope_external_modes() -> Vec<Mode> {
    if !crate::gamescope::inside() { return vec![]; }
    if crate::gamescope::cardinals("GAMESCOPE_DISPLAY_IS_EXTERNAL", None).first().copied() != Some(1) { return vec![]; }
    pickable_external(parse_gamescope_modes(&crate::gamescope::root_str("GAMESCOPE_DISPLAY_MODE_LIST_EXTERNAL")))
}
/// gamescope lists every mode the screen has, but never starts with a 4096 × 2160 one (its blocklist: many TVs list
/// them and can't really show them); picked, Game Mode came back at another mode while Settings showed that one.
pub fn pickable_external(modes: Vec<Mode>) -> Vec<Mode> { modes.into_iter().filter(|m| (m.w, m.h) != (4096, 2160)).collect() }

/// NIMBUS_GAMESCOPE_ARGS in session.conf: read it, or set our own options in it (keeping everything else).
pub fn gamescope_args_text(text: &str, set: Option<&str>) -> (String, String) {
    let re = regex::Regex::new(r#"(?m)^NIMBUS_GAMESCOPE_ARGS="([^"]*)""#).unwrap();
    let args = re.captures(text).map(|c| c[1].to_string()).unwrap_or_default();
    let Some(set) = set else { return (args, text.to_string()) };
    let ours = regex::Regex::new(r"(^|\s)-(W|H|r)\s+\S+|(^|\s)--(output-width|output-height|nested-refresh)[= ]\S+").unwrap();
    let kept = ours.replace_all(&args, "").trim().to_string();
    let next = [kept.as_str(), set].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
    let line = format!("NIMBUS_GAMESCOPE_ARGS=\"{next}\"");
    let out = if re.is_match(text) { re.replace(text, regex::NoExpand(&line)).into_owned() }
        else { format!("{}{}{line}\n", text, if !text.is_empty() && !text.ends_with('\n') { "\n" } else { "" }) };
    (next, out)
}
fn gamescope_args(set: Option<&str>) -> String {
    let file = crate::admin::session_conf();
    let Some(_) = set else { return gamescope_args_text(&std::fs::read_to_string(&file).unwrap_or_default(), None).0 };
    // All at once, under session.conf's lock, every other line kept (settings_file): the session reads this file when
    // Game Mode starts, right after a change restarts it.
    let mut args = String::new();
    match crate::settings_file::update_text(&file, |text| { let (a, out) = gamescope_args_text(text, set); args = a; out }) {
        Ok(_) => args,
        // Not kept (the person is told by settings_file), but what was picked still goes to the screen now.
        Err(_) => gamescope_args_text("", set).0,
    }
}
/// The -W/-H options in gamescope's options, as they are ("-W 1280 -H 800"), without -r.
pub fn size_flags(args: &str) -> String {
    regex::Regex::new(r"(^|\s)-(W|H)\s+\S+").unwrap().find_iter(args).map(|m| m.as_str().trim().to_string()).collect::<Vec<_>>().join(" ")
}
fn flag(args: &str, f: &str) -> Option<u32> { regex::Regex::new(&format!(r"-{f}\s+(\d+)")).unwrap().captures(args).and_then(|c| c[1].parse().ok()) }

pub fn read(backend: &str, zoom: u32) -> Option<Screen> {
    match backend {
        "kde" => parse_kscreen(&crate::system::run("kscreen-doctor", &["-j"]).ok()?),
        "wlr" => parse_wlr(&crate::system::run("wlr-randr", &["--json"]).ok()?),
        // hearth-screens get answers in wlr-randr's shape on labwc and KWin alike.
        "screens" => parse_wlr(&screens(&["get"]).ok()?),
        "xrandr" => parse_xrandr(&crate::system::run("xrandr", &["--query"]).ok()?),
        "gamescope" => {
            let drm = drm_modes(Path::new("/sys/class/drm"));
            let args = gamescope_args(None);
            let external = gamescope_external_modes();
            if !external.is_empty() {
                // The screen's own modes: only these can be picked. What's showing is the chosen one if it's in the
                // list (gamescope then picked exactly it), else the screen's own first mode.
                let first = (external[0].w, external[0].h, external[0].rate);
                let chosen = match (flag(&args, "W"), flag(&args, "H"), flag(&args, "r")) {
                    (Some(w), Some(h), Some(r)) => external.iter().find(|m| m.w == w && m.h == h && m.rate.round() as u32 == r).map(|m| (m.w, m.h, m.rate)),
                    _ => None,
                };
                return Some(Screen { output: drm.map(|d| d.0).unwrap_or("screen".into()), current: Some(chosen.unwrap_or(first)), preferred: Some((first.0, first.1)), modes: external, scale: zoom });
            }
            let native = drm.as_ref().map(|d| d.1[0]).unwrap_or((1280, 800));
            let (w, h) = (flag(&args, "W").unwrap_or(native.0), flag(&args, "H").unwrap_or(native.1));
            let dynamic = crate::gamescope::cardinals("GAMESCOPE_DYNAMIC_REFRESH", None).first().copied().filter(|r| *r > 0);
            let rate = dynamic.or(flag(&args, "r").map(|r| r as u64)).unwrap_or(60) as f64;
            let sizes = drm.as_ref().map(|d| d.1.clone()).unwrap_or(vec![(w, h)]);
            // The built-in screen: its own size only, at the usual handheld rates (gamescope's display scripts know
            // which the panel can do and use the nearest).
            let modes = sizes.iter().take(1).flat_map(|&(w, h)| COMMON_RATES.iter().filter(|r| **r >= 40.0 && **r <= 120.0).map(move |&r| mode(w, h, r))).collect();
            Some(Screen { output: drm.map(|d| d.0).unwrap_or("screen".into()), modes, current: Some((w, h, rate)), preferred: Some(sizes[0]), scale: zoom })
        }
        _ => None,
    }
}

/// What the UI shows, in the Windows host's shape: the current mode, every resolution (native first) with its
/// refresh rates in whole hertz, and the scale choices.
pub fn get(zoom: u32) -> Value {
    let Some(backend) = detect() else { return json!({}) };
    let Some(d) = read(backend, zoom) else { return json!({}) };
    let (w, h, rate) = d.current.unwrap_or((0, 0, 60.0));
    let mut groups: Vec<(u32, u32, Vec<f64>)> = Vec::new();
    for m in &d.modes {
        match groups.iter_mut().find(|g| g.0 == m.w && g.1 == m.h) {
            Some(g) => if !g.2.iter().any(|r| (r - m.rate).abs() < 0.01) { g.2.push(m.rate) },
            None => groups.push((m.w, m.h, vec![m.rate])),
        }
    }
    groups.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.0.cmp(&a.0)));
    if let Some(p) = d.preferred.and_then(|p| groups.iter().position(|g| (g.0, g.1) == p)) { let g = groups.remove(p); groups.insert(0, g); }
    let zoom_scale = backend == "gamescope" || backend == "xrandr";
    let pct = if zoom_scale { zoom } else { d.scale };
    let modes: Vec<Value> = groups.iter().map(|(w, h, rates)| {
        let mut r: Vec<u32> = rates.iter().map(|x| x.round() as u32).collect();
        r.sort_by(|a, b| b.cmp(a)); r.dedup();
        json!({"width": w, "height": h, "rates": r})
    }).collect();
    json!({"resolution": format!("{w} × {h}"), "scale": format!("{pct}%"), "width": w, "height": h, "refreshRate": rate.round() as u32,
           "modes": modes, "scalePercent": pct, "scaleRecommended": 100, "scales": SCALES,
           "backend": backend, "scaleIsInterface": zoom_scale, "appliesOnRestart": backend == "gamescope" && !gamescope_external_modes().is_empty(),
           "pending": backend == "gamescope" && pending(), "reverted": reverted()})
}

/// Changes the mode. Returns true when Game Mode has to restart for it (gamescope).
pub fn set_mode(w: u32, h: u32, rate: f64, zoom: u32) -> Result<bool, String> {
    let backend = detect().ok_or("Changing the resolution isn't supported on this desktop")?;
    let d = read(backend, zoom).ok_or("Changing the resolution isn't supported on this desktop")?;
    let m = d.modes.iter().filter(|x| x.w == w && x.h == h).min_by(|a, b| (a.rate - rate).abs().partial_cmp(&(b.rate - rate).abs()).unwrap())
        .ok_or(format!("{w} × {h} isn't available on this screen"))?.clone();
    match backend {
        "kde" => { crate::system::run("kscreen-doctor", &[&format!("output.{}.mode.{}", d.output, m.id)])?; }
        "screens" => {
            let out = screens(&["set", &screens_change(&d.output, json!({"mode": {"w": m.w, "h": m.h, "r": m.exact}}))])?;
            let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
            if let Some(p) = v["problem"].as_str().filter(|p| !p.is_empty()) { return Err(p.to_string()); }
        }
        "wlr" => {
            let spec = format!("{}x{}@{}Hz", m.w, m.h, m.exact);
            crate::system::run("wlr-randr", &["--output", &d.output, "--mode", &spec])?;
            save_wlr(&d.output, "mode", &spec);
        }
        "xrandr" => { crate::system::run("xrandr", &["--output", &d.output, "--mode", &format!("{}x{}", m.w, m.h), "--rate", &m.rate.to_string()])?; }
        _ => {
            let external = gamescope_external_modes();
            if external.is_empty() {
                // The built-in screen: the refresh rate changes on the spot, as on SteamOS. No restart, no -r.
                crate::gamescope::set_root("GAMESCOPE_DYNAMIC_REFRESH", m.rate.round() as u64)?;
                // Only -r goes: a resolution set in session.conf (-W/-H) stays.
                let args = gamescope_args(None);
                gamescope_args(Some(&size_flags(&args)));
                return Ok(false);
            }
            if !external.iter().any(|x| x.w == m.w && x.h == m.h && x.rate.round() == m.rate.round()) {
                return Err(format!("This screen can't show {} × {} at {} Hz", m.w, m.h, m.rate.round()));
            }
            let before = gamescope_args(None);
            gamescope_args(Some(&format!("-W {} -H {} -r {}", m.w, m.h, m.rate.round())));
            pending_save(&before);
            return Ok(true);
        }
    }
    Ok(false)
}

// ------------------------------------------------------------------ keep or switch back (Game Mode)

fn pending_file() -> std::path::PathBuf { crate::paths::config_dir().join("display-pending.json") }

/// A new Game Mode mode is on trial: the options before it, to go back to.
fn pending_save(before: &str) {
    // A second change while one is still on trial goes back to the options before both (not to the one on trial,
    // which may be the mode the screen can't show).
    if pending_before().is_some() { return; }
    let _ = crate::settings_file::write_json(&pending_file(), &json!({"before": before, "at": crate::library::now_ms()}));
}

/// Whether a new mode is waiting for "Keep" (display.get shows it; the UI asks).
pub fn pending() -> bool { pending_file().exists() }

/// "Keep these display settings".
pub fn keep() { let _ = std::fs::remove_file(pending_file()); }

/// Back to the options before the trial. Returns true when there was one (Game Mode then restarts).
fn pending_before() -> Option<String> {
    std::fs::read(pending_file()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["before"].as_str().map(str::to_string))
}
pub fn revert() -> bool {
    let Some(before) = pending_before() else { return false };
    let file = crate::admin::session_conf();
    // Put back exactly what was there (our own options removed first, then the old ones of them added back).
    let old_ours: Vec<String> = regex::Regex::new(r"(^|\s)-(W|H|r)\s+\S+").unwrap().find_iter(&before).map(|m| m.as_str().trim().to_string()).collect();
    if let Err(e) = crate::settings_file::update_text(&file, |text| gamescope_args_text(text, Some(&old_ours.join(" "))).1) {
        crate::bridge::log(&format!("display: the old mode couldn't be put back yet: {e}"));
        return false;      // still pending: tried again the next time
    }
    keep();
    crate::bridge::log(&format!("display: the new mode wasn't kept; back to \"{}\"", before));
    true
}

// ------------------------------------------------------------------ a mode the session had to switch back
// nimbus-session goes back to the screen's own mode when gamescope can't start twice with the one you chose. It keeps
// your choice in display-reverted.json and Game Mode tells you, with "Try again" (on trial, as a new mode is) or OK:
// the session never drops a setting of yours without saying so (docs/SETTINGS-PERSISTENCE.md).
fn reverted_file() -> std::path::PathBuf { crate::paths::config_dir().join("display-reverted.json") }
pub fn reverted() -> Value {
    let v = crate::settings_file::read_json(&reverted_file());
    if v["args"].as_str().map(|a| a.trim().is_empty()).unwrap_or(true) { return Value::Null; }
    v
}
pub fn dismiss_reverted() { let _ = std::fs::remove_file(reverted_file()); }
/// The mode options from the reverted choice ("-W 2560 -H 1440 -r 120").
pub fn reverted_mode(args: &str) -> String {
    regex::Regex::new(r"(^|\s)(-(W|H|r)\s+\S+|--(output-width|output-height|nested-refresh)[= ]\S+)").unwrap()
        .find_iter(args).map(|m| m.as_str().trim().to_string()).collect::<Vec<_>>().join(" ")
}
/// "Try again": the reverted mode back in session.conf, on trial (switched back after 20 s unless kept).
pub fn retry_reverted() -> bool {
    let mode = reverted_mode(reverted()["args"].as_str().unwrap_or(""));
    dismiss_reverted();
    if mode.is_empty() { return false; }
    let before = gamescope_args(None);
    gamescope_args(Some(&mode));
    pending_save(&before);
    true
}

/// Started with Game Mode: a mode on trial that isn't kept within 20 seconds is switched back (`restart` then
/// restarts Game Mode). A screen that can't show the mode stays black, and this brings it back by itself.
pub fn watch_pending(restart: std::sync::Arc<dyn Fn() + Send + Sync>) {
    // Only in Game Mode: a Hearth window in Desktop Mode switching it back would end that window and send the
    // session to Game Mode. The trial waits for Game Mode's next start.
    if !pending() || !crate::gamescope::inside() { return; }
    std::thread::spawn(move || {
        for _ in 0..40 { std::thread::sleep(std::time::Duration::from_millis(500)); if !pending() { return; } }
        if revert() { restart(); }
    });
}

/// Sets the scale. Returns Some(percent) when it's Hearth's own interface zoom (the host applies it).
pub fn set_scale(pct: u32, zoom: u32) -> Result<Option<u32>, String> {
    if !SCALES.contains(&pct) { return Err("Unknown scale".into()); }
    match detect() {
        Some("kde") => { let d = read("kde", zoom).ok_or("No screen")?; crate::system::run("kscreen-doctor", &[&format!("output.{}.scale.{}", d.output, pct as f64 / 100.0)])?; Ok(None) }
        Some("screens") => {
            let d = read("screens", zoom).ok_or("No screen")?;
            screens(&["set", &screens_change(&d.output, json!({"scale": pct as f64 / 100.0}))])?;
            Ok(None)
        }
        Some("wlr") => {
            let d = read("wlr", zoom).ok_or("No screen")?;
            let v = (pct as f64 / 100.0).to_string();
            crate::system::run("wlr-randr", &["--output", &d.output, "--scale", &v])?;
            save_wlr(&d.output, "scale", &v);
            Ok(None)
        }
        _ => Ok(Some(pct)),
    }
}

/// Desktop Mode (labwc) forgets wlr-randr changes on restart: they're kept in a script its autostart runs.
/// display.sh itself is what's kept (Desktop Mode's own Settings › Display writes it too): only this screen's line
/// changes, every other line stays as it was.
fn save_wlr(output: &str, key: &str, value: &str) {
    let conf = crate::paths::config_dir();
    let sh = conf.join("display.sh");
    let _ = std::fs::create_dir_all(&conf);
    let _ = crate::settings_file::update_text(&sh, |t| display_sh_text(t, output, key, value));
    let _ = crate::system::run("chmod", &["755", &sh.to_string_lossy()]);
}

/// display.sh with `output`'s mode or scale set: its other setting and the other screens' lines are kept.
pub fn display_sh_text(old: &str, output: &str, key: &str, value: &str) -> String {
    let ours = format!("wlr-randr --output '{output}'");
    let mine = |l: &str| l == ours || l.starts_with(&format!("{ours} "));
    let prev = old.lines().find(|l| mine(l)).unwrap_or("");
    let grab = |re: &str| regex::Regex::new(re).unwrap().captures(prev).map(|c| c[1].to_string());
    let mut mode = grab(r"--mode '([^']*)'");
    let mut scale = grab(r"--scale (\S+)");
    if key == "mode" { mode = Some(value.to_string()) } else { scale = Some(value.to_string()) }
    let line = format!("{ours}{}{}", mode.map(|m| format!(" --mode '{m}'")).unwrap_or_default(), scale.map(|s| format!(" --scale {s}")).unwrap_or_default());
    let mut lines: Vec<String> = old.lines().filter(|l| l.starts_with("wlr-randr ") && !mine(l)).map(str::to_string).collect();
    lines.push(line);
    format!("#!/bin/sh\n# Written by Hearth › Settings › Display\n{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reverted_mode_is_only_the_mode_options() {
        assert_eq!(reverted_mode("--adaptive-sync -W 2560 -H 1440 -r 120 --hdr-enabled"), "-W 2560 -H 1440 -r 120");
        assert_eq!(reverted_mode("--hdr-enabled"), "");
    }
    #[test]
    fn gamescope_mode_list() {
        let m = parse_gamescope_modes("3840x2160@60 1920x1080@144 1920x1080@60 junk 0x0@60");
        assert_eq!(m.len(), 3);
        assert_eq!((m[1].w, m[1].h, m[1].rate), (1920, 1080, 144.0));
        assert!(parse_gamescope_modes("").is_empty());
    }
    #[test]
    fn reads_the_tools() {
        let x = parse_xrandr("Screen 0: minimum 8 x 8\nHDMI-1 connected primary 1920x1080+0+0\n   1920x1080     60.00*+  59.94    50.00\n   1280x720      60.00\nDP-1 disconnected\n").unwrap();
        assert_eq!(x.output, "HDMI-1"); assert_eq!(x.current, Some((1920, 1080, 60.0))); assert_eq!(x.preferred, Some((1920, 1080))); assert_eq!(x.modes.len(), 4);
        let w = parse_wlr(r#"[{"name":"eDP-1","enabled":true,"scale":1.5,"modes":[{"width":2560,"height":1600,"refresh":165.0,"preferred":true,"current":true},{"width":1920,"height":1200,"refresh":60.0}]}]"#).unwrap();
        assert_eq!((w.scale, w.current, w.preferred), (150, Some((2560, 1600, 165.0)), Some((2560, 1600))));
        let k = parse_kscreen(r#"{"outputs":[{"name":"DP-2","enabled":true,"priority":1,"scale":1,"currentModeId":"3","modes":[{"id":"3","size":{"width":3840,"height":2160},"refreshRate":59.997}]}]}"#).unwrap();
        assert_eq!(k.current, Some((3840, 2160, 60.0)));
    }
    #[test]
    fn gamescope_options_keep_the_rest() {
        let (args, text) = gamescope_args_text("NIMBUS_START=game\nNIMBUS_GAMESCOPE_ARGS=\"--hdr-enabled -W 1280 -H 720 -r 60\"\n", Some("-W 1920 -H 1080 -r 120"));
        assert_eq!(args, "--hdr-enabled -W 1920 -H 1080 -r 120");
        assert!(text.starts_with("NIMBUS_START=game\n") && text.contains(&format!("\"{args}\"")));
        let (_, t2) = gamescope_args_text("A=1", Some("-W 800 -H 600 -r 60"));
        assert_eq!(t2, "A=1\nNIMBUS_GAMESCOPE_ARGS=\"-W 800 -H 600 -r 60\"\n");
    }
    #[test]
    fn refresh_change_keeps_the_size() {
        assert_eq!(size_flags("--adaptive-sync -W 1280 -H 800 -r 60"), "-W 1280 -H 800");
        assert_eq!(size_flags("-r 90"), "");
        let (args, _) = gamescope_args_text("NIMBUS_GAMESCOPE_ARGS=\"--adaptive-sync -W 1280 -H 800 -r 60\"\n", Some(&size_flags("--adaptive-sync -W 1280 -H 800 -r 60")));
        assert_eq!(args, "--adaptive-sync -W 1280 -H 800");
    }
    #[test]
    fn blocklisted_modes_left_out() {
        let m = pickable_external(parse_gamescope_modes("4096x2160@60 3840x2160@60 4096x2160@30 1920x1080@120"));
        assert_eq!(m.iter().map(|m| (m.w, m.h)).collect::<Vec<_>>(), vec![(3840, 2160), (1920, 1080)]);
    }
    #[test]
    fn mantel_uses_hearth_screens() {
        assert!(screens_backend("kwin", "wayland-0", true));
        assert!(screens_backend("labwc", "wayland-1", true));
        assert!(!screens_backend("", "wayland-0", true));
        assert!(!screens_backend("kwin", "", true));
        assert!(!screens_backend("kwin", "wayland-0", false));
        let c: Value = serde_json::from_str(&screens_change("DP-1", json!({"scale": 1.25}))).unwrap();
        assert_eq!(c["outputs"]["DP-1"]["scale"], 1.25);
    }

    #[test]
    fn display_sh_keeps_other_screens() {
        // A line Desktop Mode's Settings › Display wrote for another screen, and one for this screen.
        let old = "#!/bin/sh\n# Written by Hearth Settings › Display\nwlr-randr --output 'HDMI-A-1' --mode '1920x1080@60.000Hz' --scale 1\nwlr-randr --output 'DP-1' --mode '2560x1440@59.951Hz' --scale 1.5\n";
        let t = display_sh_text(old, "DP-1", "mode", "2560x1440@164.958Hz");
        assert!(t.contains("wlr-randr --output 'HDMI-A-1' --mode '1920x1080@60.000Hz' --scale 1\n"));
        assert!(t.contains("wlr-randr --output 'DP-1' --mode '2560x1440@164.958Hz' --scale 1.5\n"));
        assert_eq!(t.matches("'DP-1'").count(), 1);
        let t = display_sh_text(&t, "DP-1", "scale", "1.25");
        assert!(t.contains("wlr-randr --output 'DP-1' --mode '2560x1440@164.958Hz' --scale 1.25\n") && t.contains("'HDMI-A-1'"));
        // DP-1 isn't a prefix match for DP-10.
        let t = display_sh_text("wlr-randr --output 'DP-10' --scale 2\n", "DP-1", "scale", "1");
        assert!(t.contains("'DP-10' --scale 2\n") && t.contains("'DP-1' --scale 1\n") && t.starts_with("#!/bin/sh\n"));
    }
}
