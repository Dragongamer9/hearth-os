//! Hearth › Firebox (red flag 24: its own section; Mantel's SetFirebox.qml and FireboxStatus.qml are the same page).
//! Firebox is Hearth's compositor based on labwc, the one Mantel runs on since Dec 12, 2026 (the owner: "the goal is to
//! move away from labwc and have the default our version Firebox"); stock labwc is only the safe fallback.
//!
//! Right now (live, red flag 18): what Desktop Mode is on (`hearth-your-desktop status`: wmNow, checked from the
//! compositor's own process) and, on stock labwc, why (this sign-in's reason from nimbus-session: fireboxFallback),
//! read when the page opens and every 5 s while it's open. Wherever it fell back there's a way on (red flag 20): Try
//! Firebox again (`firebox retry`: the safe start's count forgotten, no setting written), then Start Desktop Mode
//! again now (it says open windows close), Get the Session update when Firebox isn't on this PC, or Set up sign-in… when the Store's Session is here but unused.
//! Use Firebox: on unless you turned it off; only changing it writes session.conf's HEARTH_FIREBOX (through
//! hearth-your-desktop, red flag 9). Blur quality: desktop.json's fireboxQuality (auto | full | light; Automatic is the
//! light blur on laptops, handhelds and Intel graphics), through hearth_settings_io. Opening the page writes nothing.

use crate::cats::pers::kit;
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{Kind, G};
use iced::widget::Column;
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["firebox"];

#[derive(Default)]
pub struct State {
    pub desk: Option<Value>,
    pub err: String,
    pub msg: String,
    pub bad: bool,
    /// Try Firebox again was chosen while on labwc: offer to start Desktop Mode again now.
    pub ask_now: bool,
    pub busy: bool,
    /// Read again every 5 s for two minutes after the page opens (subscriptions run whatever page is open, so never
    /// for longer: nothing at rest, red flag 19).
    pub live_until: Option<std::time::Instant>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Status(run::Output),
    Did(run::Output, &'static str),
    Tick,
    Again,
    Use(bool),
    Retry,
    Now,
    Get,
    SetUp,
    Quality(&'static str),
    Saved(run::Output),
    Glass,
}

fn status() -> Task<Msg> {
    Task::perform(kit::run_in(kit::job("hearth-your-desktop", &["status"]), String::new()), Msg::Status)
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.err.clear();
    st.msg.clear();
    st.ask_now = false;
    st.live_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(120));
    status()
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Status(o) => match kit::answer(&o) {
            Ok(v) if v.is_object() => {
                st.desk = Some(v);
                st.err.clear();
            }
            Ok(_) => st.err = "Hearth's desktop helper didn't answer".into(),
            Err(e) => st.err = e,
        },
        Msg::Tick => {
            if st.live_until.is_some_and(|u| std::time::Instant::now() > u) {
                st.live_until = None;
            } else if !st.busy {
                return status();
            }
        }
        Msg::Again => {
            st.err.clear();
            return status();
        }
        Msg::Use(on) => {
            st.busy = true;
            let said = if on { "Firebox is on from the next time Desktop Mode starts ✓" } else { "Stock labwc from the next time Desktop Mode starts ✓" };
            return Task::perform(kit::run_in(kit::job("hearth-your-desktop", &["firebox", if on { "on" } else { "off" }]), String::new()), move |o| Msg::Did(o, said));
        }
        Msg::Retry => {
            st.busy = true;
            return Task::perform(kit::run_in(kit::job("hearth-your-desktop", &["firebox", "retry"]), String::new()), |o| Msg::Did(o, "Firebox is tried again the next time Desktop Mode starts ✓"));
        }
        Msg::Did(o, said) => {
            st.busy = false;
            match kit::answer(&o) {
                Ok(v) if v.is_object() => {
                    st.ask_now = said.starts_with("Firebox is tried") && v["wmNow"] == "labwc";
                    st.desk = Some(v);
                    st.msg = said.into();
                    st.bad = false;
                }
                Ok(_) => {
                    st.msg = "Hearth's desktop helper didn't answer. Try again.".into();
                    st.bad = true;
                }
                Err(e) => {
                    st.msg = format!("{e}. Try again.");
                    st.bad = true;
                }
            }
        }
        Msg::Now => run::detached(&["nimbus-mode", "desktop"]),
        Msg::Get => run::detached(&["hearth-store-app", "--app", "part-hearth-session"]),
        Msg::SetUp => run::detached(&["hearth-store-app", "--app", "part-hearth-session", "--show", "signin"]),
        Msg::Quality(q) => {
            let cmd = sh.desktop_cmd(json!({ "fireboxQuality": q }));
            return Task::perform(run::spawn(cmd), Msg::Saved);
        }
        Msg::Saved(o) => sh.result("Blur quality wasn't saved", &o),
        Msg::Glass => sh.go("glass"),
    }
    Task::none()
}

/// This sign-in runs the session built into Hearth OS (hearth-your-desktop's sessionSetup, live): "setup" when the Store's
/// Session is here and only needs Set up sign-in…, "get" when it isn't here yet, "" otherwise.
fn setup(d: &Value) -> &str {
    if d["wmNow"] == "labwc" && !d["fireboxFallback"]["kind"].is_string() { d["sessionSetup"].as_str().unwrap_or("") } else { "" }
}

/// What Desktop Mode is on right now, and why, in the same words as FireboxStatus.qml.
pub fn now_words(d: &Value) -> (String, String) {
    let now = d["wmNow"].as_str().unwrap_or("");
    let kind = d["fireboxFallback"]["kind"].as_str().unwrap_or("");
    let why = d["fireboxFallback"]["why"].as_str().unwrap_or("");
    let light = d["fireboxLight"]["light"] == true;
    match now {
        "firebox" => ("Mantel is on Firebox".into(), format!("Running now, with the blur behind windows{}.", if light { " (the light blur for this PC's graphics)" } else { "" })),
        "labwc" => (
            "Mantel is on stock labwc (the safe fallback)".into(),
            match kind {
                "off" => "Because you turned Use Firebox off.".into(),
                "safe" => "Because this sign-in uses safe graphics.".into(),
                "missing" => "Because Firebox isn't on this PC yet: it comes with the Session update in the Hearth Store.".into(),
                "gpu" | "software" => format!("Because this PC's graphics can't run Firebox: {why}."),
                "failed" => "Because Firebox didn't start this sign-in. Next time Hearth tries it again.".into(),
                "twice" => "Because Firebox didn't start twice in a row. It stays on labwc until you try Firebox again.".into(),
                "crashed" => "Because Firebox stopped twice within a few minutes this sign-in. Next time Hearth tries it again.".into(),
                _ if setup(d) == "setup" => "Because this PC still signs in with the session built into Hearth OS, which has no Firebox. The Hearth Store's Session is on this PC, but it isn't used until you press Set up sign-in… once.".into(),
                _ if setup(d) == "get" => "Because this PC signs in with the session built into Hearth OS, which has no Firebox: Firebox comes with the Session update in the Hearth Store.".into(),
                _ => "This sign-in's session didn't try Firebox (the built-in session is in use). Sign out and in again to try it.".into(),
            },
        ),
        "" => (
            "Not in Desktop Mode right now".into(),
            if d["firebox"] == true {
                if d["fireboxPaused"] == true { "Desktop Mode starts on Firebox once you try it again.".into() } else { "Desktop Mode starts on Firebox, and on stock labwc if it can't.".into() }
            } else {
                "Desktop Mode starts on stock labwc: you turned Firebox off.".into()
            },
        ),
        other => (format!("Mantel is on {other}"), String::new()),
    }
}

/// "Use Firebox" as shown (red flag 18): on when Firebox is running now, or when the setting is on (no HEARTH_FIREBOX
/// line means on). Returns (shown on, what pressing it writes, the line under it). The owner, Dec 12, 2026: Firebox was
/// running and the switch said off. When Firebox runs but the setting says off, the switch shows on and pressing it
/// writes "on", so the next start stays on Firebox; nothing is written until it's pressed (red flag 9).
pub fn use_switch(d: &Value) -> (bool, bool, &'static str) {
    let pref_on = d["firebox"] == true;
    let running = d["wmNow"] == "firebox";
    if running && !pref_on {
        (true, true, "Running now, but your setting says off, so the next start uses stock labwc. Press to keep Firebox on.")
    } else if pref_on {
        (true, false, "Mantel runs on Firebox, Hearth's own compositor, with the blur behind windows. If it can't start, Mantel opens on stock labwc, the safe fallback, and says why.")
    } else {
        (false, true, "Off: Mantel runs on stock labwc. Turn it on to use Firebox from the next time Desktop Mode starts.")
    }
}

/// Try Firebox again is offered wherever it fell back for a reason trying again can fix.
pub fn can_retry(d: &Value) -> bool {
    let kind = d["fireboxFallback"]["kind"].as_str().unwrap_or("");
    d["firebox"] == true
        && d["fireboxHere"] == true
        && (d["fireboxPaused"] == true || (d["wmNow"] == "labwc" && ["failed", "twice", "crashed", "gpu", "software"].contains(&kind)))
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "firebox" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.firebox;
    let mut c = Column::new().spacing(10.0);
    c = c.push(head(&p, "Right now"));
    match &st.desk {
        None if !st.err.is_empty() => {
            c = c.push(srow(&p, G::Sync, "Couldn't check Firebox", format!("{} · Try again", st.err), button(&p, "Try again", Kind::Normal, Some(Msg::Again))));
            return Some(c.into());
        }
        None => {
            c = c.push(note(&p, "Checking…", false));
            return Some(c.into());
        }
        Some(_) => {}
    }
    let d = st.desk.as_ref().unwrap();
    let (title, why) = now_words(d);
    c = c.push(srow(&p, G::Display, title, why, iced::widget::Space::new().into()));
    if can_retry(d) {
        c = c.push(srow(&p, G::Update, "Try Firebox again", "From the next time Desktop Mode starts. Your settings aren't changed.", button(&p, "Try again", Kind::Primary, (!st.busy).then_some(Msg::Retry))));
    }
    if st.ask_now {
        c = c.push(srow(&p, G::Display, "Start Desktop Mode again now", "Your open windows close: save your work first", button(&p, "Start again", Kind::Normal, Some(Msg::Now))));
    }
    if setup(d) == "setup" {
        c = c.push(srow(&p, G::Store, "Set up sign-in", "Opens Session in the Hearth Store: your password once, used from your next sign-in", button(&p, "Set up sign-in…", Kind::Primary, Some(Msg::SetUp))));
    }
    if (d["wmNow"] == "labwc" && d["fireboxFallback"]["kind"] == "missing") || setup(d) == "get" {
        c = c.push(link_row(&p, G::Store, "Get the Session update", "Firebox comes with it, in the Hearth Store", Msg::Get));
    }

    c = c.push(head(&p, "Firebox"));
    let (on, press, sub) = use_switch(d);
    c = c.push(srow(&p, G::Display, "Use Firebox", sub, switch(&p, on, (!st.busy).then_some(Msg::Use(press)))));
    let q = match a.sh.d_str("fireboxQuality").as_str() {
        "full" => "full",
        "light" => "light",
        _ => "auto",
    };
    let qsub = match q {
        "light" => "Light: one blur pass, the least work for the graphics".to_string(),
        "full" => "Full: the softest blur, on any graphics".to_string(),
        _ => match d["fireboxLight"]["light"].as_bool() {
            Some(true) => format!("Automatic: light on this PC ({})", if d["fireboxLight"]["why"] == "battery" { "it has a battery" } else { "Intel graphics" }),
            Some(false) => "Automatic: full on this PC".to_string(),
            None => "Automatic: light on laptops, handhelds and Intel graphics, full on the rest".to_string(),
        },
    };
    c = c.push(srow(&p, G::Palette, "Blur quality", qsub, seg(&p, vec![
        ("Automatic".into(), q == "auto", Some(Msg::Quality("auto"))),
        ("Full".into(), q == "full", Some(Msg::Quality("full"))),
        ("Light".into(), q == "light", Some(Msg::Quality("light"))),
    ])));
    c = c.push(link_row(&p, G::Palette, "Blur and glass", "How blurred the glass is, and Solid glass on battery (Firebox blurs nothing while the glass is solid)", Msg::Glass));
    if !st.msg.is_empty() {
        c = c.push(note(&p, st.msg.clone(), st.bad));
    }

    c = c.push(head(&p, "About Firebox"));
    c = c.push(srow(&p, G::Info, "Based on labwc", "Firebox is labwc 0.20.3 with SceneFX (the blur) and Hearth's changes, under labwc's license (GPL-2.0). Thanks to the labwc authors. Its source is in the Hearth OS repository (hosts/firebox), and a copy of the license comes with the Session update.", iced::widget::Space::new().into()));
    c = c.push(srow(&p, G::Display, "Stock labwc stays installed", "It's the safe fallback: if Firebox is missing, can't run on this PC's graphics, doesn't start or keeps stopping, Mantel opens on labwc and tells you. Game Mode and the sign-in screen don't use either.", iced::widget::Space::new().into()));
    Some(c.into())
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    // live for a while after the page opens
    if st.live_until.is_some() {
        return iced::time::every(std::time::Duration::from_secs(5)).map(|_| Msg::Tick);
    }
    Subscription::none()
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(_st: &mut State) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_its_on_and_why_and_when_it_can_try_again() {
        let d = json!({"wmNow": "labwc", "firebox": true, "fireboxHere": true, "fireboxPaused": false,
                       "fireboxFallback": {"kind": "crashed", "why": "Firebox stopped twice within a few minutes"}});
        let (t, w) = now_words(&d);
        assert_eq!(t, "Mantel is on stock labwc (the safe fallback)");
        assert!(w.contains("stopped twice"), "{w}");
        assert!(can_retry(&d));
        let off = json!({"wmNow": "labwc", "firebox": false, "fireboxHere": true, "fireboxFallback": {"kind": "off", "why": ""}});
        assert!(now_words(&off).1.contains("turned Use Firebox off"));
        assert!(!can_retry(&off), "turned off: nothing to try again, the switch is right there");
        let on = json!({"wmNow": "firebox", "firebox": true, "fireboxHere": true, "fireboxLight": {"light": true, "why": "battery"}});
        assert!(now_words(&on).1.contains("light blur"));
        assert!(!can_retry(&on));
    }

    /// An HP Chromebook, Dec 24, 2026: Session 1.18.14 got from the Store, never used, and nothing said why.
    #[test]
    fn a_session_that_waits_for_set_up_says_so() {
        let mut d = json!({"wmNow": "labwc", "firebox": true, "fireboxHere": true, "fireboxFallback": null, "sessionSetup": "setup"});
        assert!(now_words(&d).1.contains("Set up sign-in"), "{}", now_words(&d).1);
        assert_eq!(setup(&d), "setup");
        d["sessionSetup"] = json!("get");
        assert!(now_words(&d).1.contains("comes with the Session update"));
        d["fireboxFallback"] = json!({"kind": "failed", "why": ""});
        assert_eq!(setup(&d), "", "this sign-in's own reason wins");
        let on = json!({"wmNow": "firebox", "firebox": true, "sessionSetup": "setup"});
        assert_eq!(setup(&on), "");
    }

    #[test]
    fn use_firebox_shows_the_live_state() {
        // The owner's PC, Dec 12, 2026: Firebox running, the switch off.
        let running_set_off = json!({"wmNow": "firebox", "firebox": false, "fireboxPref": "off", "fireboxHere": true});
        let (on, press, sub) = use_switch(&running_set_off);
        assert!(on, "Firebox is running: the switch is on");
        assert!(press, "pressing it keeps Firebox on (writes on), never off");
        assert!(sub.contains("Running now"), "{sub}");
        // No HEARTH_FIREBOX line (the helper says firebox: true, fireboxPref: default): on.
        let default = json!({"wmNow": "labwc", "firebox": true, "fireboxPref": "default", "fireboxHere": true});
        assert_eq!(use_switch(&default).0, true);
        assert_eq!(use_switch(&default).1, false, "pressing it turns it off");
        let off = json!({"wmNow": "labwc", "firebox": false, "fireboxPref": "off", "fireboxHere": true});
        assert_eq!((use_switch(&off).0, use_switch(&off).1), (false, true));
    }
}
