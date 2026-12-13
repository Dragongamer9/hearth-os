//! Hearth › Your devices › Saves (red flag 24: in Hearth's own section; Mantel's SetSaveSync.qml is the same page).
//! Game saves between your own devices (hosts/hearth-link savesync.rs): one PC keeps them, every other device of yours
//! sends its saves there and gets the newest, after each game, at sign-in, after sleep and every 15 minutes.
//!
//! Live (red flag 18): everything comes from `hearth-link-settings saves-status` (Hearth Link asks the PC that keeps
//! the saves right then), read when the page opens and every 10 s for two minutes. Every problem says what's wrong
//! with Try again (red flag 20); two different saves of a game have Keep this device's, Keep the other one and Keep
//! both. The switch (`saves-set on|off`) goes into Changed lately with Undo; opening the page writes nothing.

use crate::cats::pers::kit;
use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{Kind, G};
use iced::widget::{Column, Row, Space};
use iced::{Element, Subscription, Task};
use serde_json::Value;

pub const PAGES: &[&str] = &["saves-sync"];

#[derive(Default)]
pub struct State {
    pub st: Option<Value>,
    pub err: String,
    pub msg: String,
    pub bad: bool,
    pub busy: bool,
    pub live_until: Option<std::time::Instant>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Status(run::Output),
    Did(run::Output, String),
    Tick,
    Again,
    On(bool),
    Holder(String),
    Now,
    Keep(String, &'static str),
}

fn helper(args: &[&str], secs: u32) -> Vec<String> { kit::job_t("hearth-link-settings", args, secs) }

fn status() -> Task<Msg> { Task::perform(kit::run_in(helper(&["saves-status"], 60), String::new()), Msg::Status) }

fn act(st: &mut State, args: Vec<String>, said: String) -> Task<Msg> {
    st.busy = true;
    st.msg.clear();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    Task::perform(kit::run_in(helper(&a, 330), String::new()), move |o| Msg::Did(o, said.clone()))
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.err.clear();
    st.msg.clear();
    st.live_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(120));
    status()
}

pub fn update(_sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Status(o) => match kit::answer(&o) {
            Ok(v) if v.is_object() => { st.st = Some(v); st.err.clear(); }
            Ok(_) => st.err = "Hearth Link didn't answer".into(),
            Err(e) => st.err = e,
        },
        Msg::Tick => {
            if st.live_until.is_some_and(|u| std::time::Instant::now() > u) { st.live_until = None; } else if !st.busy { return status(); }
        }
        Msg::Again => { st.err.clear(); return status(); }
        Msg::On(on) => return act(st, vec!["saves-set".into(), if on { "on" } else { "off" }.into()], if on { "Save sync is on ✓".into() } else { "Save sync is off on this device ✓".into() }),
        Msg::Holder(id) => {
            let name = st.st.as_ref().and_then(|s| s["candidates"].as_array().and_then(|c| c.iter().find(|x| x["id"] == id.as_str()).and_then(|x| x["name"].as_str().map(str::to_string)))).unwrap_or_else(|| "that PC".into());
            return act(st, vec!["saves-holder".into(), id], format!("Your saves sync with {name} ✓"));
        }
        Msg::Now => return act(st, vec!["saves-now".into()], "Synced ✓".into()),
        Msg::Keep(game, keep) => {
            let said = match keep {
                "local" => "Kept this device's save ✓ (the other one is kept on the PC that keeps your saves)",
                "server" => "Took the other save ✓ (this device's is backed up)",
                _ => "Kept both ✓ (the other one is in Saved Games › Hearth save copies)",
            };
            return act(st, vec!["saves-keep".into(), game, keep.into()], said.into());
        }
        Msg::Did(o, said) => {
            st.busy = false;
            match kit::answer(&o) {
                Ok(v) if v.is_object() => { st.st = Some(v); st.msg = said; st.bad = false; }
                Ok(_) => { st.msg = "Hearth Link didn't answer. Try again.".into(); st.bad = true; }
                Err(e) => { st.msg = format!("{e}. Try again."); st.bad = true; }
            }
        }
    }
    Task::none()
}

/// "just now", "5 min ago", "3 h ago", "4 days ago", "never".
pub fn ago(ms: Option<u64>, now: u64) -> String {
    let Some(ms) = ms.filter(|m| *m > 0) else { return "never".into() };
    let s = now.saturating_sub(ms) / 1000;
    if s < 60 { "just now".into() } else if s < 3600 { format!("{} min ago", s / 60) } else if s < 86400 { format!("{} h ago", s / 3600) } else { format!("{} days ago", s / 86400) }
}

fn size(b: u64) -> String { if b >= 1_048_576 { format!("{:.1} MB", b as f64 / 1_048_576.0) } else { format!("{} KB", (b / 1024).max(1)) } }

/// A game's line, in the same words as SetSaveSync.qml.
pub fn game_words(g: &Value, now: u64) -> (String, String) {
    let title = g["title"].as_str().or(g["id"].as_str()).unwrap_or("A game").to_string();
    let why = g["why"].as_str().unwrap_or("").to_string();
    let sub = match g["state"].as_str().unwrap_or("") {
        "conflict" => {
            let (l, s) = (&g["conflict"]["local"], &g["conflict"]["server"]);
            format!("Two different saves: this device's ({}, {}) and {}'s ({}, {}). Both are kept until you pick",
                    ago(l["at"].as_u64(), now), size(l["size"].as_u64().unwrap_or(0)), s["fromName"].as_str().unwrap_or("the other one"),
                    ago(s["at"].as_u64(), now), size(s["size"].as_u64().unwrap_or(0)))
        }
        "pending" => if why.is_empty() { "Not sent yet: it goes when the PC that keeps your saves answers".into() } else { why },
        "sending" => "Sending…".into(),
        "waiting" | "error" => why,
        _ => format!("Synced {}{}", ago(g["at"].as_u64(), now), g["from"].as_str().map(|f| format!(" · from {f}")).unwrap_or_default()),
    };
    (title, sub)
}

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "saves-sync" { return None; }
    let p = a.sh.p;
    let st = &a.savesync;
    let now = now_ms();
    let mut c = Column::new().spacing(10.0);
    c = c.push(head(&p, "This device"));
    let Some(s) = &st.st else {
        if st.err.is_empty() {
            c = c.push(note(&p, "Checking…", false));
        } else {
            c = c.push(srow(&p, G::Sync, "Couldn't check your saves", format!("{} · Try again", st.err), button(&p, "Try again", Kind::Normal, Some(Msg::Again))));
        }
        return Some(c.into());
    };
    let on = s["on"] == true;
    let sub = if s["readable"] == false { s["problem"].as_str().unwrap_or("").to_string() }
        else if on { "Your saves go to the PC that keeps them after each game, at sign-in, after sleep and every 15 minutes, and the newest come back. Never while a game runs.".into() }
        else if s["looking"] == true { "Looking for the PC that keeps your saves… or pick it below.".into() }
        else { "Off on this device: its saves stay here.".into() };
    c = c.push(srow(&p, G::Sync, "Sync my game saves", sub, switch(&p, on, (!st.busy).then_some(Msg::On(!on)))));
    let cands = s["candidates"].as_array().cloned().unwrap_or_default();
    if !cands.is_empty() {
        let cur = s["holderId"].as_str().unwrap_or("");
        let items = cands.iter().map(|x| {
            let id = x["id"].as_str().unwrap_or("").to_string();
            (x["name"].as_str().unwrap_or("A PC").to_string(), id == cur, (!st.busy).then_some(Msg::Holder(id)))
        }).collect();
        let hs = if cur.is_empty() { "Not picked yet" } else { "One of your desktops keeps every device's saves; it's woken when there's a save to send" };
        c = c.push(srow(&p, G::Display, "The PC that keeps your saves", hs, seg(&p, items)));
    }
    let holder = &s["holder"];
    if on && holder.is_object() {
        let online = holder["online"] == true;
        let title = if holder["me"] == true { "This PC keeps your saves".to_string() } else if online { format!("{} is answering", holder["name"].as_str().unwrap_or("")) } else { format!("{} isn't answering", holder["name"].as_str().unwrap_or("")) };
        let err = s["liveError"].as_str().or(s["last"]["error"].as_str()).map(str::to_string).unwrap_or_else(|| format!("Last synced {}", ago(s["last"]["at"].as_u64(), now)));
        c = c.push(srow(&p, if online { G::Check } else { G::Info }, title, err, button(&p, if online { "Sync now" } else { "Try again" }, if online { Kind::Normal } else { Kind::Primary }, (!st.busy).then_some(Msg::Now))));
    } else if on {
        if let Some(pr) = s["problem"].as_str() { c = c.push(srow(&p, G::Info, pr.to_string(), "Pick it above, then Sync now", Space::new().into())); }
    }
    if st.busy { c = c.push(note(&p, "Working… (waking the PC that keeps your saves can take a minute)", false)); }
    if !st.msg.is_empty() { c = c.push(note(&p, st.msg.clone(), st.bad)); }

    if on && holder.is_object() {
        c = c.push(head(&p, "Your devices"));
        match s["devices"].as_array() {
            Some(ds) => for d in ds {
                let me = d["me"] == true;
                let name = format!("{}{}", d["name"].as_str().unwrap_or("A device"), if me { " (keeps the saves)" } else { "" });
                let mut sub = d["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("Last synced {}", ago(d["at"].as_u64(), now)));
                if d["pending"].as_u64().unwrap_or(0) > 0 { sub.push_str(&format!(" · {} waiting to be sent", d["pending"])); }
                if d["conflicts"].as_u64().unwrap_or(0) > 0 { sub.push_str(&format!(" · {} to pick", d["conflicts"])); }
                c = c.push(srow(&p, if me { G::Server } else { G::Pad }, name, sub, Space::new().into()));
            },
            None => c = c.push(srow(&p, G::Info, "Your other devices can't be shown right now", "The PC that keeps your saves isn't answering: they show here once it does", Space::new().into())),
        }
    }

    if on {
        c = c.push(head(&p, "Games"));
        let games = s["games"].as_array().cloned().unwrap_or_default();
        if games.is_empty() { c = c.push(srow(&p, G::Info, "No saves synced yet", "Games with saves on this device show here after the first sync", Space::new().into())); }
        for g in games {
            let (t, sub) = game_words(&g, now);
            let state = g["state"].as_str().unwrap_or("").to_string();
            let id = g["id"].as_str().unwrap_or("").to_string();
            c = c.push(srow(&p, if state == "conflict" || state == "error" { G::Info } else { G::Pad }, t, sub, Space::new().into()));
            if state == "conflict" {
                let free = !st.busy;
                c = c.push(Row::new().spacing(8.0).push(Space::new().width(48.0))
                    .push(button(&p, "Keep this device's", Kind::Primary, free.then_some(Msg::Keep(id.clone(), "local"))))
                    .push(button(&p, "Keep the other one", Kind::Normal, free.then_some(Msg::Keep(id.clone(), "server"))))
                    .push(button(&p, "Keep both", Kind::Normal, free.then_some(Msg::Keep(id, "both")))));
            } else if state == "error" {
                c = c.push(Row::new().spacing(8.0).push(Space::new().width(48.0)).push(button(&p, "Try again", Kind::Normal, (!st.busy).then_some(Msg::Now))));
            }
        }
        let n = s["elsewhere"].as_u64().unwrap_or(0);
        if n > 0 { c = c.push(srow(&p, G::Info, format!("{n} more on your other devices"), "Their saves come here once they're installed and started on this device", Space::new().into())); }
    }

    c = c.push(head(&p, "How it works"));
    c = c.push(srow(&p, G::Info, "What's synced", "Every game Hearth finds saves for: Steam, Epic and GOG (with or without their own cloud saves), native Linux games and emulators. Only saves at rest: never while a game runs, while Steam syncs its cloud, or while a save is being written. When Steam asks which save to keep, Steam's answer wins.", Space::new().into()));
    c = c.push(srow(&p, G::Info, "Nothing is overwritten", "When a save changed on two devices, both are kept and you pick. What's replaced is kept too: the last 5 versions on the PC that keeps your saves, the last 3 here.", Space::new().into()));
    Some(c.into())
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    if st.live_until.is_some() { return iced::time::every(std::time::Duration::from_secs(10)).map(|_| Msg::Tick); }
    Subscription::none()
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> { None }

pub fn back(_st: &mut State) -> bool { false }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn says_each_games_state_in_plain_words() {
        let now = 10_000_000u64;
        let c = json!({"id": "steam:620", "title": "Portal 2", "state": "conflict", "conflict": {"local": {"at": now - 120_000, "size": 4096}, "server": {"at": now - 7_200_000, "size": 2_097_152, "fromName": "chris-hearth"}}});
        let (t, s) = game_words(&c, now);
        assert_eq!(t, "Portal 2");
        assert!(s.contains("this device's (2 min ago, 4 KB)") && s.contains("chris-hearth's (2 h ago, 2.0 MB)") && s.contains("Both are kept"), "{s}");
        let p = json!({"id": "emu:retroarch", "title": "RetroArch", "state": "pending"});
        assert!(game_words(&p, now).1.starts_with("Not sent yet"));
        let ok = json!({"id": "gog:1", "title": "Celeste", "state": "synced", "at": now - 30_000, "from": "chris-hearth-legiongo"});
        assert_eq!(game_words(&ok, now).1, "Synced just now · from chris-hearth-legiongo");
        assert_eq!(ago(None, now), "never");
    }
}
