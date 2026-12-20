//! Hearth › Firebox (red flag 24: its own section; Mantel's SetFirebox.qml and FireboxStatus.qml are the same page).
//! Firebox is THE compositor Mantel runs on: Hearth's own labwc with SceneFX (the owner, Dec 18, 2026: "firebox needs
//! to replace Labwc", "all firebox is is just labwc"). No switch: the old "Use Firebox" setting no longer applies.
//!
//! Right now (live, red flag 18): what Desktop Mode is on (`hearth-your-desktop status`: wmNow, checked from the
//! compositor's own process; fireboxMode full, safe or the emergency fallback) and, when it isn't Firebox with its
//! effects, why (this sign-in's reason from nimbus-session: fireboxFallback), read when the page opens and every 5 s for
//! two minutes. Wherever it fell back there's a way on (red flag 20): Try Firebox again (`firebox retry`: the safe
//! start's counts forgotten, no setting written), then Start Desktop Mode again now (it says open windows close); Set up
//! sign-in… when this sign-in used the session built into Hearth OS (no Firebox) because sign-in isn't set up for the
//! Store's Session (chris-hearth, Dec 18, 2026); Get the Session update when Firebox isn't on this PC.
//! Blur quality: desktop.json's fireboxQuality (auto | full | light; Automatic is the light blur on laptops, handhelds and
//! Intel graphics), through hearth_settings_io. Opening the page writes nothing.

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
    Retry,
    Signin,
    Now,
    Get,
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
        Msg::Retry => {
            st.busy = true;
            return Task::perform(kit::run_in(kit::job("hearth-your-desktop", &["firebox", "retry"]), String::new()), |o| Msg::Did(o, "Firebox is tried with its effects the next time Desktop Mode starts ✓"));
        }
        Msg::Did(o, said) => {
            st.busy = false;
            match kit::answer(&o) {
                Ok(v) if v.is_object() => {
                    st.ask_now = said.starts_with("Firebox is tried") && v["wmNow"].as_str().is_some_and(|w| !w.is_empty());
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
        // the Store's own Session › Set up sign-in, asked on its page (hearth-admin through Hearth's password prompt)
        Msg::Signin => run::detached(&["hearth-store-app", "--app", "part-hearth-session", "--show", "signin"]),
        Msg::Quality(q) => {
            let cmd = sh.desktop_cmd(json!({ "fireboxQuality": q }));
            return Task::perform(run::spawn(cmd), Msg::Saved);
        }
        Msg::Saved(o) => sh.result("Blur quality wasn't saved", &o),
        Msg::Glass => sh.go("glass"),
    }
    Task::none()
}

/// This sign-in used the session built into Hearth OS (it has no Firebox): on the fallback compositor with no reason
/// from a Firebox session, and not started from the Store's Session.
pub fn builtin_session(d: &Value) -> bool {
    d["wmNow"] == "labwc" && d["fireboxFallback"].is_null() && d["signin"]["fromStore"] != true
}

/// What Desktop Mode is on right now, and why, in the same words as FireboxStatus.qml.
pub fn now_words(d: &Value) -> (String, String) {
    let now = d["wmNow"].as_str().unwrap_or("");
    let mode = d["fireboxMode"].as_str().unwrap_or("");
    let kind = d["fireboxFallback"]["kind"].as_str().unwrap_or("");
    let why = d["fireboxFallback"]["why"].as_str().unwrap_or("");
    let light = d["fireboxLight"]["light"] == true;
    if now == "firebox" && mode != "safe" {
        return ("Mantel is on Firebox".into(), format!("Running now, with the blur behind windows{}.", if light { " (the light blur for this PC's graphics)" } else { "" }));
    }
    if now == "firebox" {
        let because: String = match kind {
            "safe" => "Because this sign-in uses safe graphics.".into(),
            "gpu" | "software" => format!("Because this PC's graphics can't run its effects well: {why}."),
            "crashed" => "Because Firebox stopped twice within a few minutes this sign-in. Next time it starts with its effects again.".into(),
            "twice" => "Because its effects didn't start twice in a row. It stays in safe mode until you try again.".into(),
            _ => "Because its effects didn't start this sign-in. Next time Hearth tries them again.".into(),
        };
        return ("Firebox is in safe mode (effects off)".into(), format!("{because} The glass shows your wallpaper."));
    }
    match now {
        "labwc" if builtin_session(d) => (
            "This sign-in didn't start Firebox".into(),
            if d["signin"]["needed"] == true {
                "This PC still signs in with the session built into Hearth OS, which doesn't have Firebox. The Store's Session (with Firebox) is used only once sign-in is set up for it; signing out alone won't change it.".into()
            } else {
                "Sign-in is set up for the Store's Session, but this sign-in used the built-in one. Sign out and back in once to start Firebox.".into()
            },
        ),
        "labwc" => (
            "Desktop Mode is on its emergency fallback".into(),
            match kind {
                "missing" => "Because Firebox isn't on this PC yet: it comes with the Session update in the Hearth Store.".into(),
                "nogl" => format!("Because this PC's graphics driver can't run Firebox at all: {why}."),
                _ => "Because Firebox didn't start, even with its effects off. Try it again, or send logs so it can be fixed.".into(),
            },
        ),
        "" => ("Not in Desktop Mode right now".into(), "Desktop Mode starts on Firebox, and in safe mode if its effects can't run.".into()),
        other => (format!("Mantel is on {other}"), String::new()),
    }
}

/// Try Firebox again is offered wherever it fell back for a reason trying again can fix.
pub fn can_retry(d: &Value) -> bool {
    let kind = d["fireboxFallback"]["kind"].as_str().unwrap_or("");
    let safe = d["fireboxMode"] == "safe" && kind != "safe";
    let fallback = d["wmNow"] == "labwc" && ["failed", "twice", "crashed", "gpu", "software", "nogl", "lastresort"].contains(&kind);
    d["fireboxHere"] == true && !builtin_session(d) && (d["fireboxPaused"] == true || safe || fallback)
}

/// Set up sign-in… is offered when this sign-in used the built-in session because sign-in isn't set up yet.
pub fn needs_signin(d: &Value) -> bool {
    builtin_session(d) && d["signin"]["needed"] == true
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
        c = c.push(srow(&p, G::Update, "Try Firebox again", "With its effects, from the next time Desktop Mode starts. Your settings aren't changed.", button(&p, "Try again", Kind::Primary, (!st.busy).then_some(Msg::Retry))));
    }
    if needs_signin(d) {
        let can = d["signin"]["canSetUp"] == true;
        let mut sub = if can { "On the Session page in the Hearth Store: asks for your password once, then sign out and back in".to_string() } else { "Get the Session update in the Hearth Store first, then set up sign-in on its page".to_string() };
        if d["signin"]["state"] == "refused" {
            if let Some(m) = d["signin"]["message"].as_str().filter(|m| !m.is_empty()) {
                sub = format!("{sub}. Last time: {m}");
            }
        }
        c = c.push(link_row(&p, G::Store, "Set up sign-in…", sub, if can { Msg::Signin } else { Msg::Get }));
    }
    if st.ask_now {
        c = c.push(srow(&p, G::Display, "Start Desktop Mode again now", "Your open windows close: save your work first", button(&p, "Start again", Kind::Normal, Some(Msg::Now))));
    }
    if d["wmNow"] == "labwc" && d["fireboxFallback"]["kind"] == "missing" {
        c = c.push(link_row(&p, G::Store, "Get the Session update", "Firebox comes with it, in the Hearth Store", Msg::Get));
    }

    c = c.push(head(&p, "Firebox"));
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
    c = c.push(srow(&p, G::Display, "If Firebox can't start", "Firebox starts in safe mode (no blur, shadows or rounded corners) when its effects can't run, and only if even that fails does Hearth use an emergency fallback, so you always get a desktop. Each time it tells you why, with Try Firebox again.", iced::widget::Space::new().into()));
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
        let d = json!({"wmNow": "firebox", "fireboxMode": "safe", "fireboxHere": true, "fireboxPaused": false,
                       "fireboxFallback": {"kind": "crashed", "why": "Firebox stopped twice within a few minutes"}, "signin": {"fromStore": true}});
        let (t, w) = now_words(&d);
        assert_eq!(t, "Firebox is in safe mode (effects off)");
        assert!(w.contains("stopped twice") && w.contains("wallpaper"), "{w}");
        assert!(can_retry(&d));
        let last = json!({"wmNow": "labwc", "fireboxMode": "labwc", "fireboxHere": true, "fireboxFallback": {"kind": "lastresort", "why": ""}, "signin": {"fromStore": true}});
        assert_eq!(now_words(&last).0, "Desktop Mode is on its emergency fallback");
        assert!(can_retry(&last));
        let on = json!({"wmNow": "firebox", "fireboxMode": "full", "fireboxHere": true, "fireboxLight": {"light": true, "why": "battery"}});
        assert!(now_words(&on).1.contains("light blur"));
        assert!(!can_retry(&on));
        // no "labwc" anywhere the person reads (Dec 18, 2026: "firebox needs to replace Labwc")
        for d in [&d, &last, &on] {
            let (t, w) = now_words(d);
            assert!(!t.contains("labwc") && !w.contains("labwc"), "{t} {w}");
        }
    }

    #[test]
    fn the_built_in_session_says_set_up_sign_in_not_sign_out() {
        // chris-hearth, Dec 18, 2026: signed in after the Session update and still got the built-in session (no
        // Firebox): sign-in wasn't set up, and "sign out and back in" alone couldn't help.
        let d = json!({"wmNow": "labwc", "fireboxMode": "labwc", "fireboxHere": true, "fireboxFallback": null,
                       "signin": {"fromStore": false, "needed": true, "canSetUp": true, "setUp": false}});
        assert!(needs_signin(&d));
        assert!(!can_retry(&d), "trying Firebox again can't help: the built-in session has no Firebox");
        let (t, w) = now_words(&d);
        assert_eq!(t, "This sign-in didn't start Firebox");
        assert!(w.contains("signing out alone won't change it"), "{w}");
        let set_up = json!({"wmNow": "labwc", "fireboxFallback": null, "signin": {"fromStore": false, "needed": false, "setUp": true}});
        assert!(!needs_signin(&set_up));
        assert!(now_words(&set_up).1.contains("Sign out and back in once"));
    }
}
