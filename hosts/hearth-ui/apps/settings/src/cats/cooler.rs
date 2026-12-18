//! Hearth › Cooler screen (red flag 24: its own section; board 6 of docs/mockups/cooler-screen: "The same choices,
//! findable by searching cooler"): Hearth Cooler Screen's settings, read from its own file
//! (~/.config/nimbus/cooler-screen.json) and changed through hearth_settings_io (merged, atomic, a .bak: red flag 9).
//! On and Off go through the app itself (`hearth-cooler-screen-app --on/--off`: it makes or removes its service and
//! turns the cooler's screen on or off). The faces and their pages are in the app (Faces and the rest). Without the
//! app it says so, with Get it from the Hearth Store. Opening the page writes nothing. See cats/mod.rs for the shape.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{t, G};
use iced::widget::{row, Column};
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["cooler-screen"];

#[derive(Default)]
pub struct State {
    /// the app's file as it is
    pub conf: Value,
    /// Some(true): the app is on this PC (the Hearth Store's copy)
    pub have: Option<bool>,
    /// what the cooler's screen shows now (the service's own word), or its problem
    pub status: Value,
    pub said: String,
    pub busy: bool,
    pub slide: Option<f32>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Value, Option<bool>, Value),
    Set(&'static str, Value),
    Saved(run::Output),
    Power(bool),
    Powered(run::Output),
    Slide(f32),
    SlideDone,
    Open,
    Get,
}

fn path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    base.join("nimbus/cooler-screen.json")
}

/// The app's command (the Store puts it in ~/.local/bin).
fn app_cmd(args: &[&str]) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-cooler-screen-app \"$@\"".into(), "hearth-cooler-screen-app".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

fn read() -> (Value, Option<bool>, Value) {
    let conf = run::read_json(&path());
    let have = run::blocking(&["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-cooler-screen-app".into()]).ok;
    let run_dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let st: Value = run::read_text(&run_dir.join("hearth/cooler-screen.json")).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    // only the service's fresh word counts (red flag 18)
    let at = st.get("at").and_then(|x| x.as_i64()).unwrap_or(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    (conf, Some(have), if now - at <= 6000 { st } else { Value::Null })
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.have = None;
    Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s))
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Read(c, h, s) => {
            st.conf = c;
            st.have = h;
            st.status = s;
        }
        Msg::Set(k, v) => {
            if let Some(o) = st.conf.as_object_mut() {
                o.insert(k.to_string(), v.clone());
            } else {
                st.conf = json!({ k: v.clone() });
            }
            return Task::perform(run::spawn(sh.json_cmd(&path(), json!({ k: v }))), Msg::Saved);
        }
        Msg::Saved(o) => {
            st.said = if o.ok { String::new() } else { format!("Couldn't save that: {}", o.why()) };
            return Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s));
        }
        Msg::Power(on) => {
            st.busy = true;
            return Task::perform(run::spawn(app_cmd(&[if on { "--on" } else { "--off" }])), Msg::Powered);
        }
        Msg::Powered(o) => {
            st.busy = false;
            st.said = if o.ok { String::new() } else { o.why() };
            return Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s));
        }
        Msg::Slide(v) => st.slide = Some(v),
        Msg::SlideDone => {
            if let Some(v) = st.slide.take() {
                return update(sh, st, Msg::Set("brightness", json!(v.round() as i64)));
            }
        }
        Msg::Open => {
            let _ = std::process::Command::new("sh").args(["-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-cooler-screen-app"]).spawn();
        }
        Msg::Get => run::detached(&["hearth-store-app", "--app", "cooler-screen"]),
    }
    Task::none()
}

fn b(c: &Value, k: &str, d: bool) -> bool {
    c.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn n(c: &Value, k: &str, d: f64) -> f64 {
    c.get(k).and_then(|x| x.as_f64()).unwrap_or(d)
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "cooler-screen" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.cooler;
    let mut c = Column::new().spacing(6.0);
    match st.have {
        None => return Some(c.push(note(&p, "Looking for Hearth Cooler Screen…", false)).into()),
        Some(false) => {
            c = c.push(srow(&p, G::Store, "Hearth Cooler Screen isn't on this PC", "Temperatures, the clock, game stats, a picture, music and Ithil on your cooler's own screen. Get it from the Hearth Store.", button(&p, "Get it", hearth_ui::ui::Kind::Primary, Some(Msg::Get))));
            return Some(c.into());
        }
        Some(true) => {}
    }
    let cf = &st.conf;
    let on = b(cf, "on", false);
    let unit_f = cf.get("unit").and_then(|u| u.as_str()).unwrap_or("F") != "C";
    let shown = if !on {
        "Off: the cooler's screen stays dark".to_string()
    } else if let Some(e) = st.status.get("error").and_then(|e| e.as_str()).filter(|e| !e.is_empty()) {
        e.to_string()
    } else if let Some(f) = st.status.get("face").and_then(|f| f.as_str()) {
        format!("On: showing {}", match f {
            "temps" => "Temperatures",
            "clock" => "the Clock",
            "game" => "game stats",
            "picture" => "your picture",
            "music" => "Now playing",
            "ithil" => "Ithil",
            x => x,
        })
    } else {
        "On: the cooler's screen hasn't answered yet".to_string()
    };
    c = c.push(srow(&p, G::Display, "Show faces on the cooler's screen", shown, switch(&p, on, (!st.busy).then_some(Msg::Power(!on)))));
    c = c.push(link_row(&p, G::Grid, "Faces and the rest", "What takes turns, each face's choices, While you play: in Hearth Cooler Screen", Msg::Open));
    c = c.push(head(&p, "Screen"));
    let br = st.slide.unwrap_or(n(cf, "brightness", 70.0) as f32);
    c = c.push(srow(&p, G::Display, "Brightness", format!("{br:.0}%"), slider_f32(br, 10.0..=100.0, 10.0, Msg::Slide, Msg::SlideDone)));
    let night = b(cf, "night", true);
    let hw = |h: f64| {
        let h = h as u32 % 24;
        match h {
            0 => "12 AM".to_string(),
            12 => "12 PM".into(),
            h if h < 12 => format!("{h} AM"),
            h => format!("{} PM", h - 12),
        }
    };
    c = c.push(srow(&p, G::Moon, "Dim at night", format!("{} to {}, down to {:.0}%", hw(n(cf, "nightFrom", 22.0)), hw(n(cf, "nightTo", 7.0)), n(cf, "nightPct", 20.0)), switch(&p, night, Some(Msg::Set("night", json!(!night))))));
    let lock = b(cf, "offLocked", true);
    c = c.push(srow(&p, G::Power, "Turn off when the PC sleeps or locks", "", switch(&p, lock, Some(Msg::Set("offLocked", json!(!lock))))));
    // Settings › Power's screen-off leaves the cooler's screen on unless you choose (hearth-screen-power; chris-hearth, Dec 17)
    let idle = b(cf, "offIdle", false);
    c = c.push(srow(&p, G::Power, "Turn off with the other screens when the PC is idle", if idle { "On: it goes dark with them" } else { "Off: it keeps showing while the others are off" }, switch(&p, idle, Some(Msg::Set("offIdle", json!(!idle))))));
    // Steam's Game Mode (the owner, Dec 18): Hearth's gamescope leases the cooler's screen; the session reads this as
    // Game Mode starts (nimbus-session's cooler block), so it takes effect from the next start
    let gm = b(cf, "gameMode", true);
    c = c.push(srow(&p, G::Pad, "Show the cooler screen in Game Mode", if gm { "On: from the next time Steam's Game Mode starts (with the Session update from the Hearth Store)" } else { "Off: it's dark while Steam's Game Mode runs" }, switch(&p, gm, Some(Msg::Set("gameMode", json!(!gm))))));
    let up = cf.get("rotate").and_then(|r| r.as_str()).unwrap_or("upright") != "upside-down";
    c = c.push(srow(&p, G::Restore, "Turn the picture", "To match how the pump is mounted", seg(&p, vec![("Upright".into(), up, Some(Msg::Set("rotate", json!("upright")))), ("Upside down".into(), !up, Some(Msg::Set("rotate", json!("upside-down"))))])));
    c = c.push(head(&p, "Warnings"));
    let warn = b(cf, "warn", true);
    c = c.push(srow(&p, G::Bell, "Show temperatures when something gets hot", format!("CPU at {:.0}°{u}, GPU at {:.0}°{u}, coolant at {:.0}°{u}", deg(n(cf, "cpuHot", 85.0), unit_f), deg(n(cf, "gpuHot", 80.0), unit_f), deg(n(cf, "coolantHot", 40.0), unit_f), u = if unit_f { "F" } else { "C" }), switch(&p, warn, Some(Msg::Set("warn", json!(!warn))))));
    let tell = b(cf, "notify", true);
    c = c.push(srow(&p, G::Bell, "Also tell me on the desktop", "A notification with what's hot and which app is using the most", switch(&p, tell, Some(Msg::Set("notify", json!(!tell))))));
    c = c.push(srow(&p, G::Clock, "Temperatures in", "", seg(&p, vec![("°F".into(), unit_f, Some(Msg::Set("unit", json!("F")))), ("°C".into(), !unit_f, Some(Msg::Set("unit", json!("C"))))])));
    if !st.said.is_empty() {
        c = c.push(row![t(st.said.clone(), sz(13.0), p.danger)]);
    }
    Some(c.into())
}

fn deg(c: f64, f: bool) -> f64 {
    if f {
        c * 9.0 / 5.0 + 32.0
    } else {
        c
    }
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(_st: &mut State) -> bool {
    false
}

pub fn subscription(_st: &State) -> Subscription<Msg> {
    Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_apps_own_command_and_file() {
        let c = app_cmd(&["--on"]);
        assert!(c[2].contains(".local/bin") && c.last().map(|s| s.as_str()) == Some("--on"));
        assert!(path().ends_with("nimbus/cooler-screen.json"));
        assert_eq!(deg(85.0, true).round(), 185.0);
    }
}
