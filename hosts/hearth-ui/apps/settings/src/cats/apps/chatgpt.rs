//! Hearth › AI › ChatGPT: "Let ChatGPT control this PC" (the owner, Dec 20, 2026: "get Hearth OS setup to were GPT can
//! Control and do everything you can do as well"; Mantel's SetChatGPT.qml is the same page). One switch gives the
//! ChatGPT app and Codex everything Claude has here: Hearth Helper's tools, Claude's other connectors on this PC (the
//! o3de-bridge, Hearth Engine), internet for Codex's own commands, and Let the helper change this PC. Every row is what
//! Hearth Helper says now (`hearth-helper chatgpt-control status`, read from ChatGPT's own files: red flag 18); the
//! switch, Test and Remove go through the same command, which only ever adds or takes out Hearth's own part of
//! ChatGPT's settings (red flag 9). Without Hearth Helper (a Store app, red flag 15) the page says so, with Get it.

use super::kit::{self, *};
use crate::shared::Shared;
use crate::widgets::*;
use hearth_ui::ui::{t, G};
use iced::Task;
use serde_json::Value;

/// Hearth Helper's own command: the Store's copy first, then the one that came with Hearth (Settings › Hearth Helper's).
pub const FIND: &str = "h=\"$(/usr/libexec/hearth/hearth-part path hearth-helper /usr/libexec/hearth/apps/hearth-helper 2>/dev/null)\"; [ -x \"$h\" ] || h=\"$(PATH=\"$HOME/.local/bin:$PATH\" command -v hearth-helper)\"; [ -x \"$h\" ] || exit 127; exec \"$h\" \"$@\"";

pub fn helper(args: &[&str], secs: u32) -> Vec<String> {
    let mut v = vec!["sh".to_string(), "-c".into(), FIND.into(), "hearth-helper".into()];
    v.extend(args.iter().map(|s| s.to_string()));
    prog(v, secs)
}

#[derive(Default)]
pub struct St {
    /// what `chatgpt-control status` said; Null while asking
    pub st: Value,
    /// Hearth Helper isn't on this PC (or is too old to know this page)
    pub missing: Option<String>,
    pub busy: String,
    /// what the last switch, Test or Remove did, line by line
    pub did: Vec<String>,
    pub test: Option<(bool, String)>,
    pub error: String,
}

#[derive(Debug, Clone)]
pub enum M {
    Got(Res),
    Set(bool),
    Done(Res),
    Test,
    Tested(Res),
    Refresh,
    Get,
}

/// CI's pictures: $HEARTH_SETTINGS_FIXTURES/chatgpt-control.json stands for the helper's answer.
fn fixture() -> Option<Value> {
    let d = std::env::var_os("HEARTH_SETTINGS_FIXTURES")?;
    serde_json::from_str(&hearth_ui::run::read_text(&std::path::Path::new(&d).join("chatgpt-control.json"))?).ok()
}

fn status() -> Task<M> {
    if let Some(v) = fixture() {
        return Task::done(M::Got(Res { ok: true, v, err: String::new(), out: String::new() }));
    }
    read(helper(&["chatgpt-control", "status"], 30), M::Got)
}

pub fn open(_sh: &mut Shared, st: &mut St) -> Task<M> {
    st.error.clear();
    st.did.clear();
    st.test = None;
    status()
}

/// Why the helper's answer can't be shown: it isn't here, or it's older than this page.
pub fn missing(r: &Res) -> Option<String> {
    if r.ok && r.v.get("installed").is_some() {
        return None;
    }
    if r.err.contains("isn't on this system") || (r.out.trim().is_empty() && !r.ok) {
        return Some("Hearth Helper isn't on this PC. Get it from the Hearth Store: ChatGPT uses its tools, the same as Claude".into());
    }
    if r.v.get("error").and_then(Value::as_str).map(|e| e.contains("hearth-helper tools")).unwrap_or(false) {
        return Some("This PC's Hearth Helper is older than this page. Update it in the Hearth Store, then come back".into());
    }
    None
}

pub fn update(_sh: &mut Shared, st: &mut St, m: M) -> Task<M> {
    match m {
        M::Got(r) => {
            st.missing = missing(&r);
            if st.missing.is_none() {
                if r.ok {
                    st.st = r.v;
                } else {
                    st.error = if r.err.is_empty() { "Hearth Helper didn't say where ChatGPT stands".into() } else { r.err };
                }
            }
        }
        M::Refresh => {
            st.error.clear();
            return status();
        }
        M::Set(on) => {
            if !st.busy.is_empty() {
                return Task::none();
            }
            st.busy = if on { "on".into() } else { "off".into() };
            st.error.clear();
            st.test = None;
            return read(helper(&["chatgpt-control", if on { "on" } else { "off" }], 60), M::Done);
        }
        M::Done(r) => {
            st.busy.clear();
            st.did = ga(&r.v, "did").iter().filter_map(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from).collect();
            if let Some(s) = r.v.get("status").filter(|s| s.is_object()) {
                st.st = s.clone();
            }
            if !r.ok {
                st.error = r.v.get("error").and_then(Value::as_str).map(String::from).unwrap_or(r.err);
            }
            return status();
        }
        M::Test => {
            if !st.busy.is_empty() {
                return Task::none();
            }
            st.busy = "test".into();
            st.test = None;
            return read(helper(&["chatgpt-control", "test"], 90), M::Tested);
        }
        M::Tested(r) => {
            st.busy.clear();
            let ok = gb(&r.v, "ok");
            let words = gs(&r.v, "words");
            st.test = Some((ok, if words.is_empty() { format!("The test didn't finish: {}", r.err) } else { words }));
        }
        M::Get => kit::open(&["hearth-store-app", "--app", "part-hearth-helper"]),
    }
    Task::none()
}

/// The chip for one of Claude's other connectors.
pub fn other_chip(state: &str) -> (&'static str, Chip) {
    match state {
        "copied" => ("ChatGPT has it", Chip::Ok),
        "already" => ("ChatGPT's own", Chip::Ok),
        "not copied" => ("Not yet", Chip::Warn),
        _ => ("Add it in ChatGPT", Chip::Warn),
    }
}

pub fn view<'a>(sh: &'a Shared, st: &'a St) -> E<'a, M> {
    let p = sh.p;
    let s = &st.st;
    let idle = st.busy.is_empty();
    let mut v = crate::secs::SecVec::new();
    if let Some(why) = &st.missing {
        v.push(r(G::Store, "Hearth Helper", why.clone()).chev().on(M::Get).view(&p));
        return page(v);
    }
    if s.is_null() {
        v.push(r(G::Info, "Let ChatGPT control this PC", if st.error.is_empty() { "Asking Hearth Helper…".to_string() } else { st.error.clone() }).view(&p));
        if !st.error.is_empty() {
            v.push(r(G::Update, "Try again", "").on(M::Refresh).view(&p));
        }
        return page(v);
    }
    let installed = gb(s, "installed");
    let on = gb(s, "on");
    v.push(head(&p, "ChatGPT"));
    let sub = gs(s, "words");
    let msg = (installed && idle).then_some(M::Set(!on));
    v.push(sw(&p, G::Link, "Let ChatGPT control this PC", sub, on, msg));
    if !installed {
        v.push(r(G::Info, "Get ChatGPT first", "Install the ChatGPT app or Codex and open it once (signing in is yours to do), then come back here").view(&p));
    }
    if !idle {
        v.push(small(&p, match st.busy.as_str() {
            "on" => "Giving ChatGPT what Claude has…",
            "off" => "Taking Hearth's part out of ChatGPT's settings…",
            _ => "Starting Hearth Helper the way ChatGPT does…",
        }));
    }
    for d in &st.did {
        v.push(small(&p, d.clone()));
    }

    v.push(head(&p, "What ChatGPT gets"));
    let helper = go(s, "helper");
    v.push(r(G::Cog, "Hearth Helper's tools", gs(helper, "words")).chip(if on { "Connected" } else { "Not connected" }, if on { Chip::Ok } else { Chip::Warn }).view(&p));
    let allowed = gb(s, "changes_allowed");
    v.push(
        r(G::Shield, "Changing this PC", if allowed { "Allowed: it asks you before each change, and every change can be undone" } else { "Off: it can only look. Turning the switch on allows it" })
            .chip(if allowed { "On" } else { "Off" }, if allowed { Chip::Ok } else { Chip::Warn })
            .view(&p),
    );
    let quiet = gb(s, "admin_without_asking");
    v.push(r(G::Power, "Admin commands", if quiet { "After your yes in the chat, with no password (Settings › Hearth Helper)" } else { "Always ask first: in the chat with a code, then this PC's password window" }).view(&p));
    let net = go(s, "network");
    v.push(r(G::Wifi, "Internet for Codex's own commands", gs(net, "words")).view(&p));
    let others = ga(s, "others");
    if others.is_empty() {
        v.push(r(G::Grid, "Claude's other connectors", "Claude has none on this PC besides Hearth Helper").view(&p));
    }
    for o in others {
        let (label, k) = other_chip(&gs(o, "state"));
        v.push(r(G::Grid, gs(o, "name"), gs(o, "words")).chip(label, k).view(&p));
    }

    v.push(head(&p, "Check it"));
    let test_sub = match &st.test {
        Some((_, w)) => w.clone(),
        None if on => "Starts Hearth Helper exactly as ChatGPT does and reads this PC's facts".into(),
        None => "Turn the switch on first".into(),
    };
    let tmsg = (on && idle).then_some(M::Test);
    let mut tr = r(G::Check, "Test it", test_sub).on_maybe(tmsg);
    if let Some((ok, _)) = &st.test {
        tr = tr.chip(if *ok { "Works" } else { "Didn't work" }, if *ok { Chip::Ok } else { Chip::Warn });
    }
    v.push(tr.view(&p));
    let rmsg = (on && idle).then_some(M::Set(false));
    v.push(r(G::Close, "Remove it from ChatGPT", if on { "Takes out only what Hearth added. Your own ChatGPT settings stay" } else { "Nothing of Hearth's is in ChatGPT's settings" }).danger_if(on).on_maybe(rmsg).view(&p));
    v.push(r(G::Update, "Check again", "").on_maybe(idle.then_some(M::Refresh)).view(&p));
    if !st.error.is_empty() {
        v.push(t(st.error.clone(), sz(13.0), p.danger).into());
    }
    page(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn it_asks_the_helper_found_the_way_the_helper_page_finds_it() {
        let c = helper(&["chatgpt-control", "status"], 30);
        assert_eq!(&c[..2], ["timeout".to_string(), "30".to_string()]);
        assert!(c[4].contains("hearth-part path hearth-helper") && c[4].contains(".local/bin"));
        assert_eq!(&c[c.len() - 2..], ["chatgpt-control".to_string(), "status".to_string()]);
    }

    #[test]
    fn a_missing_or_older_helper_is_said_plainly() {
        let gone = Res { ok: false, v: Value::Null, err: "sh isn't on this system".into(), out: String::new() };
        assert!(missing(&gone).unwrap().contains("isn't on this PC"));
        let old = Res { ok: false, v: json!({"error": "hearth-helper tools | run NAME [JSON] | changes"}), err: String::new(), out: "{\"error\": \"x\"}".into() };
        assert!(missing(&old).unwrap().contains("older"));
        let fine = Res { ok: true, v: json!({"installed": true, "on": false}), err: String::new(), out: "{}".into() };
        assert_eq!(missing(&fine), None);
        assert_eq!(other_chip("copied").0, "ChatGPT has it");
        assert_eq!(other_chip("can't copy").0, "Add it in ChatGPT");
    }
}
