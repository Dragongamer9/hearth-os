//! The cooler's screen among the PC's screens (hearth-screens, Desktop Mode's one way to screens: docs/SCREENS.md).
//!
//! Desktop Mode keeps a cooler's little screen off (hearth-screens restore: "the pointer and windows can't wander onto
//! it") unless it's been turned on in Settings › Display. While Hearth Cooler Screen is on, it turns that screen on and
//! puts it far from the others (a gap the pointer can't cross, so no window or pointer goes there), saved the one
//! safe way (hearth-screens set: screens.json, atomic, merged, a .bak). Turning the app off turns the screen off again.
//! It is never the main screen and never gets the desktop (MainScreen.qml, hearth-screens main refuse it).

use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Out {
    pub name: String,
    pub model: String,
    pub enabled: bool,
    pub cooler: bool,
    pub main: bool,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub width_mm: i64,
    /// Hearth Cooler Screen borrowed it from the desktop (show.rs, `borrow`): on, though the desktop doesn't have it.
    pub lent: bool,
}

/// The cooler screens Hearth knows (the same list as hearth_main_screen.py's COOLER_RE).
pub fn is_cooler(name: &str) -> bool {
    let n = name.to_lowercase();
    let has = |a: &str, b: &str| n.find(a).map(|i| n[i..].contains(b)).unwrap_or(false);
    ["nautilus lcd", "nautiluslcd", "elite lcd", "lcd cap", "capellix", "kraken", "icue lcd", "hydroshift", "aio lcd", "turzx", "sensor panel"].iter().any(|k| n.contains(k)) || has("titan", "lcd") || has("lian li", "lcd") || has("galahad", "lcd")
}

pub fn parse(v: &Value) -> Vec<Out> {
    let mut out = Vec::new();
    for o in v.as_array().cloned().unwrap_or_default() {
        let s = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let i = |a: &Value, k: &str| a.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
        let cur = o.get("modes").and_then(|m| m.as_array()).and_then(|m| m.iter().find(|x| x.get("current").and_then(|c| c.as_bool()).unwrap_or(false)).cloned()).unwrap_or(Value::Null);
        let pos = o.get("position").cloned().unwrap_or(Value::Null);
        let model = s("model");
        let desc = s("description");
        out.push(Out {
            name: s("name"),
            cooler: o.get("cooler").and_then(|x| x.as_bool()).unwrap_or_else(|| is_cooler(&model) || is_cooler(&desc)),
            model: if model.is_empty() { desc } else { model },
            enabled: o.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
            main: o.get("main").and_then(|x| x.as_bool()).unwrap_or(false),
            x: i(&pos, "x"),
            y: i(&pos, "y"),
            w: i(&cur, "width"),
            h: i(&cur, "height"),
            width_mm: o.get("physical_size").map(|p| i(p, "width")).unwrap_or(0),
            lent: false,
        });
    }
    out
}

fn helper() -> String {
    hearth_ui::run::shell_helper("hearth-screens")
}

/// The screens now (hearth-screens get), or none when it can't tell (no Desktop Mode, no helper).
pub fn outputs() -> Vec<Out> {
    if let Some(f) = std::env::var_os("HEARTH_COOLER_SCREENS") {
        return parse(&std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null));
    }
    let o = hearth_g15::run_out(&["python3", &helper(), "get"], 10);
    with_lent(parse(&o.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)), crate::show::lent_now())
}

/// The borrowed screen is on, whatever the desktop's list says (labwc 0.8 lists it as off, newer ones not at all).
pub fn with_lent(mut outs: Vec<Out>, lent: Option<String>) -> Vec<Out> {
    let Some(name) = lent else { return outs };
    match outs.iter_mut().find(|o| o.name == name) {
        Some(o) => {
            o.enabled = true;
            o.lent = true;
        }
        None => outs.push(Out { name, model: "The cooler's screen".into(), enabled: true, cooler: true, lent: true, ..Out::default() }),
    }
    outs
}

/// The connector of the cooler's screen: from the desktop, else from the kernel (a borrowed one, or one just plugged in).
pub fn connector() -> Option<String> {
    cooler(&outputs()).map(|c| c.name).or_else(|| {
        let h = hearth_ui::run::shell_helper("hearth_main_screen.py");
        hearth_g15::run_out(&["python3", &h, "coolers"], 5)?.split_whitespace().next().map(str::to_string)
    })
}

/// The borrowed screen given back and the app off: kept off, so it isn't a desktop screen at the next sign-in either.
/// (A newer labwc lists it again a moment after it's given back, turned on: waited for.)
pub fn off_after_lent() -> Result<(), String> {
    for _ in 0..15 {
        let outs = outputs();
        if let Some(c) = cooler(&outs) {
            let o = hearth_ui::run::blocking(&["python3".to_string(), helper(), "set".into(), change(&outs, &c, false).to_string()]);
            return if o.ok { Ok(()) } else { Err(format!("Couldn't turn the cooler's screen off: {}", o.why())) };
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Ok(())
}

/// The cooler's screen, if one is plugged in.
pub fn cooler(outs: &[Out]) -> Option<Out> {
    outs.iter().find(|o| o.cooler).cloned()
}

/// Where the cooler's screen goes: past the right edge of everything else, with a 1000-pixel gap the pointer can't
/// cross (so no window or pointer can reach it).
pub fn apart(outs: &[Out], me: &str) -> (i64, i64) {
    let right = outs.iter().filter(|o| o.name != me && o.enabled).map(|o| o.x + o.w.max(0)).max().unwrap_or(0);
    (right + 1000, 0)
}

/// The change hearth-screens makes to turn it on apart (or off).
pub fn change(outs: &[Out], c: &Out, on: bool) -> Value {
    if on {
        let (x, y) = apart(outs, &c.name);
        json!({"outputs": {c.name.clone(): {"enabled": true, "pos": {"x": x, "y": y}}}})
    } else {
        json!({"outputs": {c.name.clone(): {"enabled": false}}})
    }
}

/// Turns the cooler's screen on (apart) or off, saved. Err: in plain words what went wrong.
pub fn set_on(on: bool) -> Result<(), String> {
    let outs = outputs();
    let Some(c) = cooler(&outs) else {
        return if on { Err("The cooler's screen isn't connected".into()) } else { Ok(()) };
    };
    let already = c.enabled == on && (!on || c.x >= apart(&outs, &c.name).0 - 1);
    if already {
        return Ok(());
    }
    let o = hearth_ui::run::blocking(&["python3".to_string(), helper(), "set".into(), change(&outs, &c, on).to_string()]);
    if o.ok {
        Ok(())
    } else {
        Err(format!("Couldn't turn the cooler's screen {}: {}", if on { "on" } else { "off" }, o.why()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outs() -> Vec<Out> {
        parse(&json!([
            {"name": "HDMI-A-1", "model": "TCL 55S41CG", "enabled": true, "main": true, "position": {"x": 0, "y": 0}, "physical_size": {"width": 1210},
             "modes": [{"width": 3840, "height": 2160, "current": true}]},
            {"name": "DP-3", "model": "Nautilus LCD", "enabled": false, "position": {"x": 3840, "y": 0},
             "modes": [{"width": 640, "height": 480, "current": true}]}
        ]))
    }

    #[test]
    fn finds_the_coolers_screen_and_puts_it_out_of_reach() {
        let o = outs();
        let c = cooler(&o).expect("the Nautilus LCD");
        assert_eq!(c.name, "DP-3");
        assert!(!o[0].cooler && o[0].main);
        assert_eq!(apart(&o, "DP-3"), (4840, 0), "a 1000-pixel gap past the TV");
        assert_eq!(change(&o, &c, true), json!({"outputs": {"DP-3": {"enabled": true, "pos": {"x": 4840, "y": 0}}}}));
        assert_eq!(change(&o, &c, false), json!({"outputs": {"DP-3": {"enabled": false}}}));
    }

    #[test]
    fn a_borrowed_screen_is_on_whatever_the_desktop_says() {
        // labwc 0.8 lists it as off; a newer one doesn't list it
        let o = with_lent(outs(), Some("DP-3".into()));
        let c = cooler(&o).expect("listed");
        assert!(c.enabled && c.lent && c.model == "Nautilus LCD");
        let gone: Vec<Out> = outs().into_iter().filter(|o| !o.cooler).collect();
        let o = with_lent(gone.clone(), Some("DP-3".into()));
        assert!(cooler(&o).map(|c| c.enabled && c.lent && c.name == "DP-3").unwrap_or(false));
        assert_eq!(with_lent(gone.clone(), None), gone);
    }

    #[test]
    fn the_same_coolers_as_mantel() {
        for n in ["Nautilus LCD", "NZXT Kraken Elite", "Lian Li Galahad II LCD", "TURZX 3.5", "iCUE LCD"] {
            assert!(is_cooler(n), "{n}");
        }
        for n in ["TCL 55S41CG", "DELL U2720Q", "LG ULTRAGEAR"] {
            assert!(!is_cooler(n), "{n}");
        }
    }
}
