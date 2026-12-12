//! Hearth › Trivet (red flag 24: its own section; board 5 of docs/mockups/trivet): Trivet's settings, read from its own
//! file (~/.config/nimbus/trivet.json) and changed through hearth_settings_io (merged, atomic, a .bak: red flag 9),
//! the same keys Trivet's own Settings tab writes. Who's signed in and whether each site's page reader works are what
//! Trivet last saw (~/.local/state/hearth-trivet/sites.json, with its time: red flag 18). Things only Trivet's window
//! can do (check the sites, sign in, Show me the box, read CLAUDE.md, clear sign-ins) go through the app itself
//! (`hearth-trivet --check`, `--signin`, `--show-box <ai>`, `--read-rules`, `--clear`). Without the app it says so, with
//! Get it from the Hearth Store. Opening the page writes nothing. Same as SetTrivet.qml.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{t, G};
use iced::widget::{row, Column};
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["trivet"];
const AIS: [(&str, &str, &str); 3] = [("claude", "Claude", "claude.ai"), ("chatgpt", "ChatGPT", "chatgpt.com"), ("grok", "Grok", "grok.com")];
/// The six the mockups show (hearth-os CLAUDE.md), until Trivet reads CLAUDE.md again: the same as Trivet's rules.rs.
const DEFAULT_RULES: [&str; 6] = [
    "Commit only as Dragongamer9 <Dragongamer9@users.noreply.github.com>",
    "No Co-authored-by, Claude-Session, “Generated with” or other attribution lines",
    "Build and test in GitHub Actions only; don't run cargo, npm or dotnet locally",
    "Never release, tag or merge to main; Dragon says when",
    "Never pick or bump a version number; ask Dragon",
    "Settings never change by themselves; every bug found gets a test",
];
const MAX_STEPS: [i64; 8] = [4, 6, 8, 10, 12, 16, 20, 30];

#[derive(Default)]
pub struct State {
    pub conf: Value,
    pub have: Option<bool>,
    pub sites: Value,
    pub said: String,
    pub new_rule: String,
    pub adding: bool,
    pub clearing: bool,
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Value, Option<bool>, Value),
    Set(&'static str, Value),
    Saved(run::Output),
    App(Vec<String>),
    Ran(run::Output),
    NewRule(String),
    AddRule,
    Adding(bool),
    Clearing(bool),
    Get,
    Store,
    Copy(String),
}

fn path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    base.join("nimbus/trivet.json")
}

fn sites_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".local/state"));
    base.join("hearth-trivet/sites.json")
}

/// The app's command (the Store puts it in ~/.local/bin).
fn app_cmd(args: &[&str]) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-trivet \"$@\"".into(), "hearth-trivet".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

fn read() -> (Value, Option<bool>, Value) {
    let conf = run::read_json(&path());
    let have = run::blocking(&["sh".to_string(), "-c".into(), "PATH=\"$HOME/.local/bin:$PATH\"; command -v hearth-trivet".into()]).ok;
    let sites = run::read_json(&sites_path());
    (conf, Some(have), sites)
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.have = None;
    st.clearing = false;
    Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s))
}

fn reread() -> Task<Msg> {
    Task::perform(async { read() }, |(c, h, s)| Msg::Read(c, h, s))
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Read(c, h, s) => {
            st.conf = c;
            st.have = h;
            st.sites = s;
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
            return reread();
        }
        Msg::App(args) => {
            st.busy = true;
            let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            return Task::perform(run::spawn(app_cmd(&a)), Msg::Ran);
        }
        Msg::Ran(o) => {
            st.busy = false;
            st.clearing = false;
            st.said = if o.ok { String::new() } else { o.why() };
            return reread();
        }
        Msg::NewRule(s) => st.new_rule = s,
        Msg::AddRule => {
            let r = st.new_rule.trim().to_string();
            if !r.is_empty() {
                let mut rules = rules_of(&st.conf);
                rules.push(r);
                st.new_rule.clear();
                st.adding = false;
                return update(sh, st, Msg::Set("rules", json!(rules)));
            }
        }
        Msg::Adding(on) => st.adding = on,
        Msg::Clearing(on) => st.clearing = on,
        Msg::Get => run::detached(&["hearth-store-app", "--app", "trivet"]),
        Msg::Store => run::detached(&["sh", "-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --app trivet"]),
        Msg::Copy(s) => {
            if let Ok(mut c) = std::process::Command::new("wl-copy").stdin(std::process::Stdio::piped()).spawn() {
                use std::io::Write;
                if let Some(mut i) = c.stdin.take() {
                    let _ = i.write_all(s.as_bytes());
                }
                let _ = c.wait();
            } else {
                st.said = "Couldn't copy it (wl-copy isn't on this PC)".into();
            }
        }
    }
    Task::none()
}

fn rules_of(c: &Value) -> Vec<String> {
    match c.get("rules").and_then(|r| r.as_array()) {
        Some(a) if !a.is_empty() => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => DEFAULT_RULES.iter().map(|s| s.to_string()).collect(),
    }
}
fn s<'a>(c: &'a Value, k: &str, d: &'a str) -> &'a str {
    c.get(k).and_then(|x| x.as_str()).unwrap_or(d)
}
fn b(c: &Value, k: &str, d: bool) -> bool {
    c.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn spots(c: &Value) -> Vec<String> {
    let v: Vec<String> = c.get("spots").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|y| y.as_str().map(String::from)).collect()).unwrap_or_default();
    if v.len() == 3 { v } else { vec!["claude".into(), "chatgpt".into(), "grok".into()] }
}
fn name(id: &str) -> &'static str {
    AIS.iter().find(|a| a.0 == id).map(|a| a.1).unwrap_or("?")
}
/// "checked 2 min ago" from milliseconds since 1970
fn ago(ms: i64) -> String {
    if ms <= 0 {
        return "not checked yet".into();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let m = (now - ms) / 60000;
    if m < 1 { "checked just now".into() } else if m == 1 { "checked 1 min ago".into() } else if m < 60 { format!("checked {m} min ago") } else { format!("checked {} h ago", m / 60) }
}

/// The Accounts line: what Trivet last saw signed in, said with when when it's old.
fn accounts(sites: &Value) -> String {
    let at = sites.get("at").and_then(|x| x.as_i64()).unwrap_or(0);
    if at == 0 {
        return "Open Trivet to sign in to each".into();
    }
    let sig: Vec<&str> = AIS.iter().filter(|a| sites["sites"][a.0]["signedIn"] == true).map(|a| a.2).collect();
    let out: Vec<&str> = AIS.iter().filter(|a| sites["sites"][a.0]["signedIn"] == false).map(|a| a.2).collect();
    let line = match (sig.len(), out.len()) {
        (3, _) => "claude.ai, chatgpt.com and grok.com signed in".to_string(),
        (0, 0) => "Not known yet".to_string(),
        (0, _) => "None signed in yet".to_string(),
        _ => format!("{} signed in{}", sig.join(" and "), if out.is_empty() { String::new() } else { format!("; {} not", out.join(" and ")) }),
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    if now - at > 10 * 60_000 { format!("{line} (when Trivet was last open)") } else { line }
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "trivet" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.trivet;
    let mut c = Column::new().spacing(6.0);
    match st.have {
        None => return Some(c.push(note(&p, "Looking for Trivet…", false)).into()),
        Some(false) => {
            c = c.push(srow(&p, G::Store, "Trivet isn't on this PC", "Claude, ChatGPT and Grok working together in their own chats, on your own accounts. Get it from the Hearth Store.", button(&p, "Get it", hearth_ui::ui::Kind::Primary, Some(Msg::Get))));
            return Some(c.into());
        }
        Some(true) => {}
    }
    let cf = &st.conf;
    let order = spots(cf);
    let stacked = s(cf, "layout", "side") == "stacked";
    // Spots
    c = c.push(head(&p, if stacked { "Spots, top to bottom" } else { "Spots, left to right" }));
    let labels = if stacked { ["Top spot", "Middle spot", "Bottom spot"] } else { ["Left spot", "Middle spot", "Right spot"] };
    let subs = ["Leads: plans the job and reviews", "Gets the code jobs first", "Gets the tests and checks"];
    for i in 0..3 {
        let items: Vec<(String, bool, Option<Msg>)> = AIS
            .iter()
            .map(|(id, nm, _)| {
                let mut o = order.clone();
                let j = o.iter().position(|x| x == id).unwrap_or(i);
                o.swap(i, j);
                (nm.to_string(), order[i] == *id, Some(Msg::Set("spots", json!(o))))
            })
            .collect();
        c = c.push(srow(&p, G::Users, labels[i], subs[i], seg(&p, items)));
    }
    c = c.push(srow(&p, G::User, "Accounts", accounts(&st.sites), button(&p, "Sign in or out…", hearth_ui::ui::Kind::Normal, (!st.busy).then(|| Msg::App(vec!["--signin".into()])))));
    // Working together
    c = c.push(head(&p, "Working together"));
    let auto = b(cf, "autoHandOff", true);
    c = c.push(srow(&p, G::Arrow, "Hand off by itself", "When one AI finishes, the next gets its part without asking you", switch(&p, auto, Some(Msg::Set("autoHandOff", json!(!auto))))));
    let ask = s(cf, "askBefore", "nobody");
    let asks: Vec<(String, bool, Option<Msg>)> = [("nobody", "Nobody"), ("claude", "Claude"), ("chatgpt", "ChatGPT"), ("grok", "Grok"), ("everyone", "Everyone")].iter().map(|(k, l)| (l.to_string(), ask == *k, Some(Msg::Set("askBefore", json!(k))))).collect();
    c = c.push(srow(&p, G::Bell, "Ask me before hand-offs to", "Pauses first and shows you the message", seg(&p, asks)));
    let max = cf.get("maxHandOffs").and_then(|x| x.as_i64()).unwrap_or(12);
    let i = MAX_STEPS.iter().position(|x| *x == max).unwrap_or(4);
    let prev = (i > 0).then(|| Msg::Set("maxHandOffs", json!(MAX_STEPS[i - 1])));
    let next = MAX_STEPS.get(i + 1).map(|n| Msg::Set("maxHandOffs", json!(n)));
    c = c.push(srow(&p, G::Stop, "Most hand-offs per job", "Then it stops and asks you", stepper(&p, max.to_string(), prev, next)));
    let wait = b(cf, "waitWhileTyping", true);
    c = c.push(srow(&p, G::Keyboard, "When I type in a chat", "Trivet waits for that spot until I give it back", switch(&p, wait, Some(Msg::Set("waitWhileTyping", json!(!wait))))));
    // Spots and chats
    c = c.push(head(&p, "Spots and chats"));
    c = c.push(srow(&p, G::Grid, "Layout", "How the three chats sit", seg(&p, vec![("Side by side".into(), !stacked, Some(Msg::Set("layout", json!("side")))), ("Stacked".into(), stacked, Some(Msg::Set("layout", json!("stacked"))))])));
    let mut even = cf.get("sizes").cloned().filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
    even[if stacked { "stacked" } else { "side" }] = json!([1.0, 1.0, 1.0]);
    c = c.push(srow(&p, G::Maximize, "Spot sizes", "Remembered as you drag the dividers", button(&p, "Make them even", hearth_ui::ui::Kind::Normal, Some(Msg::Set("sizes", even)))));
    let pop = s(cf, "popOut", "remember");
    c = c.push(srow(&p, G::Restore, "Popped-out spots", "Open as their own window, on the screen you left them", seg(&p, vec![("Remember where".into(), pop != "beside", Some(Msg::Set("popOut", json!("remember")))), ("Next to Trivet".into(), pop == "beside", Some(Msg::Set("popOut", json!("beside"))))])));
    let fresh = b(cf, "newChatPerJob", true);
    c = c.push(srow(&p, G::Plus, "Each job gets a new chat", "Starts a fresh conversation in each AI so old jobs don't mix in", switch(&p, fresh, Some(Msg::Set("newChatPerJob", json!(!fresh))))));
    let clear: Element<'a, Msg> = if st.clearing {
        row![button(&p, "Keep them", hearth_ui::ui::Kind::Normal, Some(Msg::Clearing(false))), button(&p, "Clear all three", hearth_ui::ui::Kind::Danger, (!st.busy).then(|| Msg::App(vec!["--clear".into()])))].spacing(6.0).into()
    } else {
        button(&p, "Clear…", hearth_ui::ui::Kind::Danger, Some(Msg::Clearing(true)))
    };
    c = c.push(srow(&p, G::Close, "Clear sign-ins and chats on this PC", "Signs all three out of Trivet. Your chats stay on each AI's site", clear));
    // House rules
    let rules = rules_of(cf);
    let from = s(cf, "rulesFrom", "");
    c = c.push(head(&p, &format!("House rules, sent with every job · from {}", if from.is_empty() { "hearth-os CLAUDE.md".to_string() } else { from.rsplit('/').nth(1).map(|d| format!("{d} CLAUDE.md")).unwrap_or_else(|| from.to_string()) })));
    for (i, r) in rules.iter().enumerate() {
        let mut rest = rules.clone();
        rest.remove(i);
        let up = (i > 0).then(|| { let mut o = rules.clone(); o.swap(i, i - 1); Msg::Set("rules", json!(o)) });
        let rm = (rules.len() > 1).then(|| Msg::Set("rules", json!(rest)));
        c = c.push(srow(&p, G::List, r.clone(), "", row![button(&p, "Up", hearth_ui::ui::Kind::Normal, up), button(&p, "Remove", hearth_ui::ui::Kind::Normal, rm)].spacing(6.0).into()));
    }
    if st.adding {
        c = c.push(row![field(&p, "A new rule, in plain words", &st.new_rule, Msg::NewRule).on_submit(Msg::AddRule), button(&p, "Add", hearth_ui::ui::Kind::Primary, Some(Msg::AddRule)), button(&p, "Cancel", hearth_ui::ui::Kind::Normal, Some(Msg::Adding(false)))].spacing(6.0).align_y(iced::Center));
    }
    let updated = cf.get("rulesUpdated").and_then(|x| x.as_i64()).filter(|x| *x > 0).map(|t| format!("Updated {}", ago(t).replace("checked ", ""))).unwrap_or_else(|| "As the mockups had them".into());
    c = c.push(srow(&p, G::Doc, "Add a rule, or read CLAUDE.md again", updated, row![button(&p, "Add a rule", hearth_ui::ui::Kind::Normal, Some(Msg::Adding(true))), button(&p, "Read CLAUDE.md again", hearth_ui::ui::Kind::Normal, (!st.busy).then(|| Msg::App(vec!["--read-rules".into()])))].spacing(6.0).into()));
    // When a site changes
    c = c.push(head(&p, "When a site changes"));
    c = c.push(note(&p, "If Trivet can't find a chat's message box or read its answer, it stops that hand-off, keeps the job paused and tells you plainly. Nothing typed is lost.", false));
    let prob = st.sites.get("problem").filter(|x| x.is_object());
    match prob {
        Some(pr) => {
            let spot = pr["spot"].as_str().unwrap_or("").to_string();
            let msg = pr["message"].as_str().unwrap_or("").to_string();
            c = c.push(srow(&p, G::Info, format!("{} changed", AIS.iter().find(|a| a.0 == spot).map(|a| a.2).unwrap_or("A site")), pr["what"].as_str().unwrap_or("").to_string(),
                row![button(&p, "Get the new page reader", hearth_ui::ui::Kind::Primary, Some(Msg::Store)), button(&p, "Show me the box", hearth_ui::ui::Kind::Normal, Some(Msg::App(vec!["--show-box".into(), spot.clone()]))), button(&p, "Copy the message", hearth_ui::ui::Kind::Normal, (!msg.is_empty()).then(|| Msg::Copy(msg.clone())))].spacing(6.0).into()));
        }
        None => {
            c = c.push(srow(&p, G::Info, "Example: chatgpt.com changed", "Trivet can't find ChatGPT's message box, so the hand-off to it waits and your message is saved. A new page reader comes as a Hearth Store update of Trivet; Show me the box lets you point at it once instead. Nothing has changed now.",
                row![button(&p, "Get the new page reader", hearth_ui::ui::Kind::Primary, Some(Msg::Store)), button(&p, "Show me the box", hearth_ui::ui::Kind::Normal, None), button(&p, "Copy the message", hearth_ui::ui::Kind::Normal, None)].spacing(6.0).into()));
        }
    }
    for (id, _, host) in AIS {
        let x = &st.sites["sites"][id];
        let (what, when) = if x["checked"].as_i64().unwrap_or(0) > 0 {
            (x["why"].as_str().unwrap_or("").to_string(), ago(x["checked"].as_i64().unwrap_or(0)))
        } else if x["signedIn"] == false {
            ("signed out".to_string(), "when Trivet was last open".to_string())
        } else if x["box"] == true {
            ("works".to_string(), "when Trivet was last open".to_string())
        } else {
            ("not checked yet".to_string(), String::new())
        };
        c = c.push(srow(&p, G::Globe, host, format!("{what}{}", if when.is_empty() { String::new() } else { format!(" · {when}") }), Column::<Msg>::new().into()));
    }
    c = c.push(srow(&p, G::Update, "Check all three now", "Opens Trivet and looks for each site's message box", button(&p, "Check all three now", hearth_ui::ui::Kind::Normal, (!st.busy).then(|| Msg::App(vec!["--check".into()])))));
    let _ = name;
    if !st.said.is_empty() {
        c = c.push(row![t(st.said.clone(), sz(13.0), p.danger)]);
    }
    Some(c.into())
}

pub fn dialog<'a>(_a: &'a App) -> Option<(Element<'a, Msg>, Option<Msg>)> {
    None
}

pub fn back(st: &mut State) -> bool {
    if st.clearing || st.adding {
        st.clearing = false;
        st.adding = false;
        return true;
    }
    false
}

pub fn subscription(_st: &State) -> Subscription<Msg> {
    Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_apps_own_command_and_files() {
        let c = app_cmd(&["--check"]);
        assert!(c[2].contains(".local/bin") && c.last().map(|s| s.as_str()) == Some("--check"));
        assert!(path().ends_with("nimbus/trivet.json"));
        assert!(sites_path().ends_with("hearth-trivet/sites.json"));
        assert_eq!(rules_of(&json!({})).len(), 6);
        assert_eq!(spots(&json!({"spots": ["grok", "claude", "chatgpt"]}))[0], "grok");
        assert_eq!(accounts(&json!({})), "Open Trivet to sign in to each");
    }
}
