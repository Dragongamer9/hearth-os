//! Hearth › Memory › Hearth Memory (red flag 24: in Hearth's own Memory section, findable by searching "unified memory",
//! "vram" or "gtt"; checklist docs/mockups/checklists/hearth-memory.md): Hearth Memory's main switches, read from its
//! own file (~/.config/nimbus/memory.json) and changed through hearth_settings_io (merged, atomic, a .bak: red flag
//! 9), then put in place by the app itself (`hearth-memory-app --apply`: the card tier and the graphics limit, through
//! its helper). What's shown is the helper's live status (red flag 18). Without the app it says so, with Get it from the
//! Hearth Store; without its helper, Set up opens the app. Opening the page writes nothing.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{t, G};
use iced::widget::{row, Column};
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["hearth-memory"];
const ROOT_BIN: &str = "/usr/libexec/hearth-memory/hearth-memory-root";

#[derive(Default)]
pub struct State {
    pub conf: Value,
    /// Some(true): the app is on this PC (the Hearth Store's copy)
    pub have: Option<bool>,
    /// the helper's status (Null: the helper isn't installed)
    pub status: Value,
    pub said: String,
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Value, Option<bool>, Value),
    Set(&'static str, Value),
    Saved(run::Output),
    Applied(run::Output),
    Open(&'static str),
    Get,
}

pub fn path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    base.join("nimbus/memory.json")
}

/// The app's command (the Store puts it in ~/.local/bin).
pub fn app_cmd(args: &[&str]) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-memory-app \"$@\"".into(), "hearth-memory-app".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

fn read() -> (Value, Option<bool>, Value) {
    let conf = run::read_json(&path());
    let have = run::blocking(&["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-memory-app".into()]).ok;
    let status = if std::path::Path::new(ROOT_BIN).is_file() { run::blocking(&["python3".into(), "-I".into(), ROOT_BIN.into(), "status".into()]).json().unwrap_or(Value::Null) } else { Value::Null };
    (conf, Some(have), status)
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
            st.busy = true;
            return Task::perform(run::spawn(sh.json_cmd(&path(), json!({ k: v }))), Msg::Saved);
        }
        Msg::Saved(o) => {
            if !o.ok {
                st.busy = false;
                st.said = format!("Couldn't save that: {}", o.why());
                return Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s));
            }
            // the app puts it in place (the card tier, the graphics limit) through its helper
            return Task::perform(run::spawn(app_cmd(&["--apply"])), Msg::Applied);
        }
        Msg::Applied(o) => {
            st.busy = false;
            st.said = match o.json() {
                Some(v) if v["ok"] == true => v["said"].as_str().unwrap_or("").to_string(),
                Some(v) => format!("Saved, but not put in place: {}", v["error"].as_str().unwrap_or("Hearth Memory's helper didn't answer")),
                None => format!("Saved, but not put in place: {}", o.why()),
            };
            return Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s));
        }
        Msg::Open(page) => {
            let _ = std::process::Command::new("sh").args(["-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-memory-app --page \"$1\"", "sh", page]).spawn();
        }
        Msg::Get => run::detached(&["hearth-store-app", "--app", "memory"]),
    }
    Task::none()
}

fn b(c: &Value, k: &str, d: bool) -> bool {
    c.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}

pub fn gb(b: u64) -> String {
    let g = b as f64 / 1073741824.0;
    if g >= 10.0 || (g - g.round()).abs() < 0.05 { format!("{:.0} GB", g.round()) } else { format!("{g:.1} GB") }
}

/// The card tier's line, live: what it's doing, or why it can't.
pub fn card_line(s: &Value, on: bool) -> String {
    let c = &s["card"];
    if s.is_null() {
        return "Needs Hearth Memory's helper: Set up in Hearth Memory (the administrator's password, once)".into();
    }
    if c["supported"] != true {
        return c["why"].as_str().unwrap_or("This device can't").to_string();
    }
    if let Some(p) = c["paused"].as_str().filter(|p| !p.is_empty()) {
        return format!("Turned itself off: {p} Turn it back on in Hearth Memory.");
    }
    if c["running"] == true {
        return format!("On: {} of the RAM's overflow on the card (up to {} GB, never more than half its spare memory)", gb(c["used"].as_u64().unwrap_or(0)), c["gb"].as_u64().unwrap_or(4));
    }
    if on && c["on"] == true {
        return c["waiting"].as_str().filter(|w| !w.is_empty()).map(|w| format!("Waiting: {w}")).unwrap_or_else(|| "Starting".into());
    }
    "Off".into()
}

/// The graphics limit's line, live.
pub fn limit_line(s: &Value) -> String {
    let l = &s["limit"];
    if s.is_null() {
        return "Needs Hearth Memory's helper".into();
    }
    if l["supported"] != true {
        return l["why"].as_str().unwrap_or("Nothing to set on this device").to_string();
    }
    let (set, now) = (l["gb"].as_u64().unwrap_or(0), l["nowGb"].as_u64().unwrap_or(0));
    let what = if l["kind"] == "apu" { "Graphics may use" } else { "Games may borrow" };
    match (set, now) {
        (0, 0) => format!("Linux's own limit ({} now)", gb(l["gttNow"].as_u64().unwrap_or(0))),
        (s, n) if s == n => format!("{what} up to {s} GB of RAM; the old setting is in the boot menu as \"Hearth OS (memory as before)\""),
        (0, _) => "Linux's own limit again after a restart".into(),
        (s, _) => format!("{what} up to {s} GB after a restart (Hearth never restarts by itself)"),
    }
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "hearth-memory" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.hmem;
    let mut c = Column::new().spacing(6.0);
    match st.have {
        None => return Some(c.push(note(&p, "Looking for Hearth Memory…", false)).into()),
        Some(false) => {
            c = c.push(srow(&p, G::Store, "Hearth Memory isn't on this PC", "The RAM and the graphics memory lending each other what they aren't using, the graphics limit on handhelds, and your devices helping each other. Get it from the Hearth Store.", button(&p, "Get it", hearth_ui::ui::Kind::Primary, Some(Msg::Get))));
            return Some(c.into());
        }
        Some(true) => {}
    }
    let cf = &st.conf;
    let s = &st.status;
    let on = b(cf, "on", false);
    let busy = st.busy;
    c = c.push(srow(&p, G::Pulse, "Hearth Memory", if on { "On" } else { "Off until you turn it on; off puts everything back (a graphics limit after a restart)" }, switch(&p, on, (!busy).then_some(Msg::Set("on", json!(!on))))));
    if s.is_null() {
        c = c.push(link_row(&p, G::Lock, "Set up Hearth Memory's helper", "Borrowing between the card and the RAM and the graphics limit run as the system: installed once with the administrator's password, in Hearth Memory", Msg::Open("this")));
    }
    c = c.push(head(&p, "Borrowing"));
    let card_ok = s["card"]["supported"] == true;
    let rc = b(cf, "ramFromCard", false);
    c = c.push(srow(&p, G::Drive, "RAM may borrow from the card", card_line(s, on), if card_ok { switch(&p, rc, (!busy).then_some(Msg::Set("ramFromCard", json!(!rc)))) } else { switch(&p, false, None) }));
    if card_ok {
        let cur = cf.get("ramFromCardGb").and_then(Value::as_u64).unwrap_or(4);
        c = c.push(srow(&p, G::Drive, "Up to", "Only memory the card isn't using", seg(&p, [2u64, 4, 6, 8].iter().map(|x| (format!("{x} GB"), cur == *x, (!busy).then_some(Msg::Set("ramFromCardGb", json!(x))))).collect())));
    }
    let kind = s["limit"]["kind"].as_str().unwrap_or("");
    if kind == "apu" {
        c = c.push(link_row(&p, G::Pad, "Graphics may use up to", limit_line(s), Msg::Open("this")));
    } else {
        let gm = b(cf, "gamesBorrow", false);
        let ok = s["limit"]["supported"] == true;
        c = c.push(srow(&p, G::Pad, "Games may borrow RAM", limit_line(s), if ok { switch(&p, gm, (!busy).then_some(Msg::Set("gamesBorrow", json!(!gm)))) } else { switch(&p, false, None) }));
        if ok {
            let cur = cf.get("gamesBorrowGb").and_then(Value::as_u64).unwrap_or(8);
            c = c.push(srow(&p, G::Pad, "Up to", "Used from the next start", seg(&p, [4u64, 8, 12].iter().map(|x| (format!("{x} GB"), cur == *x, (!busy).then_some(Msg::Set("gamesBorrowGb", json!(x))))).collect())));
        }
    }
    let ai = b(cf, "aiBoth", true);
    c = c.push(srow(&p, G::Chat, "AI models may use both", "Ithil, Forge and Colibri split models too big for the card; off keeps Forge's whole on the card", switch(&p, ai, (!busy).then_some(Msg::Set("aiBoth", json!(!ai))))));
    c = c.push(head(&p, "Your devices"));
    c = c.push(link_row(&p, G::Link, "Send heavy work to", cf.get("sendTo").and_then(Value::as_str).filter(|x| !x.is_empty()).map(|x| format!("{x}: Hearth Forge makes its models there")).unwrap_or_else(|| "Nowhere: done on this device".into()), Msg::Open("devices")));
    c = c.push(link_row(&p, G::Grid, "Everything else", "The last 10 minutes, what happened, games told the real amount: in Hearth Memory", Msg::Open("this")));
    if !st.said.is_empty() {
        c = c.push(row![t(st.said.clone(), sz(13.0), if st.said.starts_with("Saved, but") || st.said.starts_with("Couldn't") { p.danger } else { p.text })]);
    }
    Some(c.into())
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
    fn lines_say_the_real_state() {
        assert!(card_line(&Value::Null, true).contains("helper"));
        let s = json!({"card": {"supported": false, "why": "This device has no graphics card of its own"}, "limit": {"supported": true, "kind": "apu", "gb": 9, "nowGb": 7, "gttNow": 7516192768u64}});
        assert!(card_line(&s, true).starts_with("This device has no"));
        assert!(limit_line(&s).contains("after a restart"));
        let s = json!({"card": {"supported": true, "running": true, "used": 3006477107u64, "gb": 4}, "limit": {"supported": false, "why": "Nvidia's driver decides"}});
        assert!(card_line(&s, true).starts_with("On: 2.8 GB"));
        assert_eq!(limit_line(&s), "Nvidia's driver decides");
        assert!(app_cmd(&["--apply"]).last().map(|x| x == "--apply").unwrap_or(false));
        assert!(path().ends_with("nimbus/memory.json"));
    }
}
