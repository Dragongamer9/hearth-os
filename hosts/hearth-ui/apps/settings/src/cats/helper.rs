//! Hearth › Hearth Helper (red flag 24: its own section; board 1 of docs/mockups/hearth-helper, checklist
//! docs/mockups/checklists/hearth-helper.md). Hearth Helper is a Hearth Store app (red flag 15): without it the page
//! says so, with Get it. With it, every row is what the helper itself says now (red flag 18), asked through its own
//! command (`hearth-helper allow | admin-without-asking | setup-claude status | changes`); the switches go through
//! the same command, and "Before it changes anything" is its own file (~/.config/nimbus/helper.json "ask") changed
//! through hearth_settings_io (merged, atomic, a .bak: red flag 9). Opening the page writes nothing.
//! The AIs that can't do the thinking yet are shown, not pressable, each saying why (red flag 17).
//! See cats/mod.rs for the shape.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{t, G};
use iced::widget::{row, Column, Space};
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["hearth-helper"];

/// What the helper says about itself, read now. `None` for a part it couldn't say.
#[derive(Debug, Clone, Default)]
pub struct Now {
    /// the helper is on this PC (the Hearth Store's copy, or one that came with it)
    pub have: bool,
    pub allowed: Option<bool>,
    pub admin_quiet: Option<bool>,
    /// (app, installed, connected, its state in words)
    pub claude: Vec<(String, bool, bool, String)>,
    /// ChatGPT and Grok Build (`hearth-helper setup-chatgpt | setup-grok status`): (the command's AI, app, installed,
    /// connected, its state in words, what to put right while connected); an AI the helper on this PC is too old to
    /// know is left out
    pub others: Vec<(&'static str, String, bool, bool, String, Option<String>)>,
    /// how many changes it has made; None: the list couldn't be read
    pub changes: Option<usize>,
    /// "pc": it asks in a window on this PC; anything else: in the chat of whichever AI is helping
    pub ask_pc: bool,
}

#[derive(Default)]
pub struct State {
    pub now: Option<Now>,
    pub said: String,
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Read(Now),
    Refresh,
    Allow(bool),
    AdminQuiet(bool),
    Claude(bool),
    /// ChatGPT or Grok Build: ("chatgpt" | "grok", connect or disconnect)
    Ai(&'static str, bool),
    AskPc(bool),
    Done(run::Output),
    Open,
    Get,
}

/// The helper's own command: the Store's copy first, then the one that came with Hearth (hearth-part path).
const FIND: &str = "h=\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-helper)\"; [ -x \"$h\" ] || exit 127; ";

fn helper_cmd(args: &[&str]) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), format!("{FIND}exec \"$h\" \"$@\""), "hearth-helper".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    v
}

fn file() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    base.join("nimbus/helper.json")
}

fn asked(args: &[&str]) -> Option<Value> {
    let o = run::blocking(&helper_cmd(args));
    if o.code == 127 {
        return None;
    }
    serde_json::from_str(o.out.trim()).ok()
}

/// What `hearth-helper setup-chatgpt | setup-grok status` printed: (app, installed, connected, its state in words,
/// what to put right). A newer helper says it in words ("words") and says what to put right ("fix": an entry that
/// works but names another AI, or lets the app give up on a tool too soon); an older one only a state.
pub fn other_row(v: &Value) -> Option<(String, bool, bool, String, Option<String>)> {
    let x = v.get("apps")?.as_array()?.first()?;
    let state = x.get("words").or_else(|| x.get("state")).and_then(|s| s.as_str()).unwrap_or("").to_string();
    Some((
        x.get("app").and_then(|s| s.as_str()).unwrap_or("This AI").to_string(),
        x.get("installed").and_then(|b| b.as_bool()).unwrap_or(false),
        x.get("connected").and_then(|b| b.as_bool()).unwrap_or(false),
        state,
        x.get("fix").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(String::from),
    ))
}

/// What `hearth-helper setup-claude status` printed, as rows.
pub fn claude_rows(v: &Value) -> Vec<(String, bool, bool, String)> {
    v.get("apps")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .map(|x| {
                    (
                        x.get("app").and_then(|s| s.as_str()).unwrap_or("Claude").to_string(),
                        x.get("installed").and_then(|b| b.as_bool()).unwrap_or(false),
                        x.get("connected").and_then(|b| b.as_bool()).unwrap_or(false),
                        x.get("state").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How many changes `hearth-helper changes` listed; None when it said the list couldn't be read.
pub fn change_count(v: &Value) -> Option<usize> {
    if v.get("readable").and_then(|b| b.as_bool()) != Some(true) {
        return None;
    }
    v.get("changes").and_then(|c| c.as_array()).map(|c| c.len())
}

fn read() -> Now {
    let have = run::blocking(&["sh".to_string(), "-c".into(), format!("{FIND}exit 0")]).ok;
    if !have {
        return Now::default();
    }
    let conf = run::read_json(&file());
    Now {
        have,
        allowed: asked(&["allow"]).and_then(|v| v.get("changes_allowed").and_then(|b| b.as_bool())),
        admin_quiet: asked(&["admin-without-asking"]).and_then(|v| v.get("admin_without_asking").and_then(|b| b.as_bool())),
        claude: asked(&["setup-claude", "status"]).map(|v| claude_rows(&v)).unwrap_or_default(),
        others: [("chatgpt", "setup-chatgpt"), ("grok", "setup-grok")]
            .into_iter()
            .filter_map(|(ai, cmd)| asked(&[cmd, "status"]).and_then(|v| other_row(&v)).map(|(app, inst, conn, state, fix)| (ai, app, inst, conn, state, fix)))
            .collect(),
        changes: asked(&["changes"]).and_then(|v| change_count(&v)),
        ask_pc: conf.get("ask").and_then(|a| a.as_str()) == Some("pc"),
    }
}

fn reread() -> Task<Msg> {
    Task::perform(async { read() }, Msg::Read)
}

pub fn open(_sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.now = None;
    st.said.clear();
    reread()
}

pub fn update(sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Read(n) => {
            st.now = Some(n);
            st.busy = false;
        }
        Msg::Refresh => return reread(),
        Msg::Allow(on) => {
            st.busy = true;
            return Task::perform(run::spawn(helper_cmd(&["allow", if on { "on" } else { "off" }])), Msg::Done);
        }
        Msg::AdminQuiet(on) => {
            st.busy = true;
            return Task::perform(run::spawn(helper_cmd(&["admin-without-asking", if on { "on" } else { "off" }])), Msg::Done);
        }
        Msg::Claude(on) => {
            st.busy = true;
            let args: &[&str] = if on { &["setup-claude"] } else { &["setup-claude", "off"] };
            return Task::perform(run::spawn(helper_cmd(args)), Msg::Done);
        }
        Msg::Ai(ai, on) => {
            st.busy = true;
            let cmd = if ai == "grok" { "setup-grok" } else { "setup-chatgpt" };
            let args: &[&str] = if on { &[cmd] } else { &[cmd, "off"] };
            return Task::perform(run::spawn(helper_cmd(args)), Msg::Done);
        }
        Msg::AskPc(pc) => {
            st.busy = true;
            return Task::perform(run::spawn(sh.json_cmd(&file(), json!({ "ask": if pc { "pc" } else { "chat" } }))), Msg::Done);
        }
        Msg::Done(o) => {
            // the helper says what went wrong as {"error": "..."} on its standard output
            let why = serde_json::from_str::<Value>(o.out.trim()).ok().and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from));
            st.said = match (o.ok, why) {
                (true, _) => String::new(),
                (false, Some(w)) => format!("That didn't happen: {w}"),
                (false, None) => format!("That didn't happen: {}", o.why()),
            };
            return reread();
        }
        Msg::Open => {
            let c = helper_cmd(&[]);
            let _ = std::process::Command::new(&c[0]).args(&c[1..]).spawn();
        }
        Msg::Get => run::detached(&["hearth-store-app", "--app", "part-hearth-helper"]),
    }
    Task::none()
}

/// The words under "What the helper changed".
pub fn changed_words(n: Option<usize>) -> String {
    match n {
        None => "The list couldn't be read. Nothing in it was changed".into(),
        Some(0) => "Nothing yet".into(),
        Some(1) => "1 change on this PC. It can be undone".into(),
        Some(n) => format!("{n} changes on this PC, each with Undo where it can be undone"),
    }
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if page != "hearth-helper" {
        return None;
    }
    let p = a.sh.p;
    let st = &a.helper;
    let mut c = Column::new().spacing(6.0);
    let Some(now) = &st.now else {
        return Some(c.push(note(&p, "Asking Hearth Helper…", false)).into());
    };
    if !now.have {
        c = c.push(srow(
            &p,
            G::Store,
            "Hearth Helper isn't on this PC",
            "Ask why something isn't working. The helper looks, fixes it and tries it again, and asks you first. Get it from the Hearth Store.",
            button(&p, "Get it", hearth_ui::ui::Kind::Primary, Some(Msg::Get)),
        ));
        return Some(c.into());
    }
    let free = !st.busy;
    c = c.push(note(&p, "Ask why something isn't working. The helper looks, fixes it and tries it again. You pick which AI does the thinking.", false));
    match now.allowed {
        Some(on) => c = c.push(srow(&p, G::Cog, "Let the helper change this PC", if on { "On: it may change things here, after asking you" } else { "Off: it can only look" }, switch(&p, on, free.then_some(Msg::Allow(!on))))),
        None => c = c.push(srow(&p, G::Cog, "Let the helper change this PC", "The helper didn't say. Try again", button(&p, "Try again", hearth_ui::ui::Kind::Normal, Some(Msg::Refresh)))),
    }

    c = c.push(head(&p, "Choose your AI"));
    if now.claude.is_empty() {
        c = c.push(srow(&p, G::User, "Claude", "The helper didn't say whether the Claude app is here", Space::new().into()));
    }
    let any_installed = now.claude.iter().any(|(_, inst, _, _)| *inst);
    let all_connected = any_installed && now.claude.iter().filter(|(_, inst, _, _)| *inst).all(|(_, _, conn, _)| *conn);
    for (app, _inst, _conn, state) in &now.claude {
        c = c.push(srow(&p, G::User, app.clone(), state.clone(), Space::new().into()));
    }
    if !now.claude.is_empty() {
        let (title, sub, btn) = if !any_installed {
            ("Claude isn't on this PC", "Install the Claude app or Claude Code, then come back here", None)
        } else if all_connected {
            ("Claude can use the helper", "Restart the Claude app if it was open, so it sees the helper's tools", Some(("Disconnect", Msg::Claude(false))))
        } else {
            ("Connect Claude", "Lets the Claude app and Claude Code on this PC use the helper's tools, on the plan you already have", Some(("Connect", Msg::Claude(true))))
        };
        let control = match btn {
            Some((label, m)) => button(&p, label, if all_connected { hearth_ui::ui::Kind::Normal } else { hearth_ui::ui::Kind::Primary }, free.then_some(m)),
            None => Space::new().into(),
        };
        c = c.push(srow(&p, G::Link, title, sub, control));
    }
    // ChatGPT and Grok Build connect the way Claude does (the owner, Dec 9, 2026): each says where it stands, read
    // from its own settings file by the helper; Connect is off, with why, when the app isn't on this PC.
    for (ai, app, inst, conn, state, fix) in &now.others {
        let (title, sub) = if !*inst {
            (format!("{app} isn't on this PC"), format!("Install {app} and open it once, then come back here"))
        } else if let (true, Some(f)) = (*conn, fix) {
            (format!("{app} can use the helper, with one thing to put right"), f.clone())
        } else if *conn {
            (format!("{app} can use the helper"), format!("Every tool Claude has, asked the same way. Restart {app} if it was open, so it sees the helper's tools"))
        } else {
            (format!("Connect {app}"), format!("Lets {app} on this PC use every one of the helper's tools, the same as Claude ({state})"))
        };
        let control: Element<'a, Msg> = if !*inst {
            Space::new().into()
        } else if *conn && fix.is_some() {
            row![
                button(&p, "Put it right", hearth_ui::ui::Kind::Primary, free.then_some(Msg::Ai(*ai, true))),
                button(&p, "Disconnect", hearth_ui::ui::Kind::Normal, free.then_some(Msg::Ai(*ai, false)))
            ]
            .spacing(8.0)
            .into()
        } else {
            button(&p, if *conn { "Disconnect" } else { "Connect" }, if *conn { hearth_ui::ui::Kind::Normal } else { hearth_ui::ui::Kind::Primary }, free.then_some(Msg::Ai(*ai, !*conn)))
        };
        c = c.push(srow(&p, G::Link, title, sub, control));
    }
    // The AIs that can't think for it yet: shown, not pressable, each with why (red flag 17).
    for (name, why) in [
        ("Ithil, on a PC of yours", "Not yet: the helper can't think with Ithil until its own window is built"),
        ("Another AI", "Not yet: adding a key or an address comes with the helper's own window"),
    ] {
        c = c.push(srow(&p, G::User, name, why, button(&p, "Use this", hearth_ui::ui::Kind::Normal, None::<Msg>)));
    }

    c = c.push(head(&p, "What it may do"));
    c = c.push(srow(
        &p,
        G::Shield,
        "Before it changes anything",
        if now.ask_pc { "It asks in a window on this PC and waits for your yes" } else { "It asks you in the chat you're in, in Claude, ChatGPT or Grok, and waits for your yes. Nothing pops up on this PC" },
        seg(&p, vec![("In the AI's chat".into(), !now.ask_pc, free.then_some(Msg::AskPc(false))), ("On this PC".into(), now.ask_pc, free.then_some(Msg::AskPc(true)))]),
    ));
    c = c.push(srow(&p, G::Display, "How much of this PC it may use", "The whole PC: every app, setting, file and the terminal, with the screen, mouse and keyboard", Space::new().into()));
    match now.admin_quiet {
        Some(on) => {
            c = c.push(srow(
                &p,
                G::Power,
                "Admin changes without the password",
                if on {
                    "On: after your yes in the AI's chat, the helper runs admin commands with no password. Anything else running as you on this PC can do the same"
                } else {
                    "Off: this PC asks for the admin password each time. On would let anything running as you on this PC run admin commands too"
                },
                switch(&p, on, free.then_some(Msg::AdminQuiet(!on))),
            ))
        }
        None => c = c.push(srow(&p, G::Power, "Admin changes without the password", "The helper didn't say whether this is on", Space::new().into())),
    }
    c = c.push(link_row(&p, G::List, "What the helper changed", changed_words(now.changes), Msg::Open));
    if !st.said.is_empty() {
        c = c.push(row![t(st.said.clone(), sz(13.0), p.danger)]);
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
    fn the_helpers_own_command_and_file() {
        let c = helper_cmd(&["allow", "on"]);
        assert!(c[2].contains("hearth-part path hearth-helper") && c[2].contains(".local/bin"));
        assert_eq!(&c[c.len() - 2..], ["allow".to_string(), "on".to_string()]);
        assert!(file().ends_with("nimbus/helper.json"));
    }
    #[test]
    fn what_the_helper_says_is_read_as_it_is() {
        let v = json!({"apps": [{"app": "The Claude app", "installed": true, "connected": false, "state": "Not connected"}, {"app": "Claude Code", "installed": false, "connected": false, "state": "Not on this PC"}]});
        let r = claude_rows(&v);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0], ("The Claude app".to_string(), true, false, "Not connected".to_string()));
        assert!(claude_rows(&json!({})).is_empty());
        // ChatGPT reformatted its file and still worked, but named Claude (the owner's PC, Dec 18, 2026): connected, with
        // what to put right said plainly (red flags 18, 23)
        let v = json!({"apps": [{"app": "ChatGPT", "ai": "ChatGPT", "installed": true, "connected": true, "state": "connected", "words": "Connected. It works, but it tells Hearth it's Claude", "named": "Claude", "fix": "It works, but it tells Hearth it's Claude. Connect again to put it right."}]});
        let (app, inst, conn, words, fix) = other_row(&v).unwrap();
        assert_eq!((app.as_str(), inst, conn), ("ChatGPT", true, true));
        assert!(words.starts_with("Connected."));
        assert!(fix.unwrap().contains("it's Claude"));
        // an older helper: only a state, nothing to put right
        let old = other_row(&json!({"apps": [{"app": "Grok", "installed": true, "connected": false, "state": "not connected"}]})).unwrap();
        assert_eq!(old, ("Grok".to_string(), true, false, "not connected".to_string(), None));
        assert!(other_row(&json!({})).is_none());
        // a list that couldn't be read is never shown as "nothing" (red flag 18)
        assert_eq!(change_count(&json!({"readable": false})), None);
        assert_eq!(change_count(&json!({"readable": true, "changes": [1, 2, 3]})), Some(3));
        assert!(changed_words(None).contains("couldn't be read"));
        assert_eq!(changed_words(Some(0)), "Nothing yet");
        assert!(changed_words(Some(3)).starts_with("3 changes"));
    }
}
