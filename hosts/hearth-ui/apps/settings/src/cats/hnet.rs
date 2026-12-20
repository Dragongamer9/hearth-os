//! Hearth › Hearth network (docs/mockups/hearth-network, approved Dec 5 and 6, 2026; checklist
//! docs/mockups/checklists/hearth-network.md): a private address and a .hearth name for each of your own Hearth
//! devices, carried by Hearth Link (hosts/hearth-link/src/net.rs). Its own section (red flag 24).
//!
//! Everything shown is asked from Hearth Link when the page opens and after each thing you do (`net.status`), never
//! remembered (red flag 18): off / on and running / on but not running, whether this PC is set up, each device
//! connected (direct or through a relay) or not. "Check now" asks every device (`net.check`).
//!
//! The switch is the only setting, and Hearth Link keeps it (`net.set`, saved only once the network really started).
//! Turning it on for the first time runs the one-time setup here, in your session, so the password box can show:
//! `net.setup.script` gives the command (pkexec) and the script it reads; nothing is asked again after that.
//! With another PC picked (Pick a PC), the page shows and switches that PC's network through Hearth Link like every
//! other page; only the one-time setup and taking its part off again must be done at that PC (its admin password is
//! asked on its own screen), and the page says so instead of trying.
//!
//! "Your home internet, anywhere" (hosts/hearth-link/src/exit.rs; docs/TAILSCALE-MOVE.md, "Exit node on the Hearth
//! network"): "Let my devices use this PC's internet" (`net.exit.offer`) and "Use <PC>'s internet" (`net.exit.use`),
//! both off unless turned on; the first time either is turned on, its one-time setup runs here like the network's
//! (`net.exit.setup.script`, the admin password once). What it shows is `net.exit.status` now, asked again every 5
//! seconds only while one of them is on, so the fail-safe ("went back to normal by itself") shows as it happens. The
//! same section is in Mantel's page (SetHearthNet.qml).
//!
//! Secure addresses (https; docs/TAILSCALE-MOVE.md "HTTPS on the Hearth network", hosts/hearth-link/src/cert.rs): your
//! own Hearth certificate authority signs each PC's .hearth name. Whether this PC trusts it, this PC's own certificate
//! and which device keeps the certificate authority are asked from Hearth Link each time (`net.cert.status`), never
//! remembered. "Make it trusted" runs the short root script Hearth Link gives (`net.cert.trust.script`) here, with the
//! admin password once (polkit's own box), like the network's own setup.

use crate::shared::Shared;
use crate::widgets::*;
use crate::App;
use hearth_ui::run;
use hearth_ui::ui::{self, glyph, t, tb, tm, Kind as BtnKind, G};
use hearth_ui::Pal;
use iced::widget::{column, container, row, Column, Space};
use iced::{Element, Length, Padding, Subscription, Task};
use serde_json::{json, Value};

pub const PAGES: &[&str] = &["hearth-network"];

/// Where turning it on is: nothing going on, the password (step 1), the network being added (2), your devices
/// being found (3).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Step {
    #[default]
    Idle,
    Password,
    Adding,
    Finding,
}

#[derive(Default)]
pub struct State {
    /// Hearth Link's answer to net.status (None until it answered; Some(Null) when it couldn't be asked).
    pub status: Option<Value>,
    /// Your devices and the family's, for the "not on your network" rows.
    pub link: Option<Value>,
    /// The last Check now.
    pub check: Option<Value>,
    pub checking: bool,
    pub step: Step,
    /// Turning it off or removing its setup is under way.
    pub busy: bool,
    /// Why the last thing didn't work, in words.
    pub error: String,
    /// A line that says what just happened (Copied, Logs sent).
    pub said: String,
    /// Asks again a few times after a change (your devices connect a moment after it starts).
    pub settle: u8,
    /// The screen is small for this scale (a handheld, or 150 % and up on a laptop): a device's state and its Copy
    /// name go under its name and address instead of beside them (red flag 16). Looked up when the page opens.
    pub narrow: bool,
    /// Your home internet, anywhere: Hearth Link's net.exit.status (None until it answered; Some(Null): it can't say).
    pub ex: Option<Value>,
    /// net.exit.find: which of your devices share their internet.
    pub found: Option<Value>,
    pub finding: bool,
    pub ex_busy: bool,
    pub ex_error: String,
    /// What to do once the one-time setup has run (the command and its arguments).
    pub ex_then: Option<(&'static str, Value)>,
    /// `--page hearth-network:end`: scrolls to the end once your PCs were asked (CI's pictures of this section).
    pub want_end: bool,
    /// Hearth Link's answer to net.cert.status (None until it answered; Some(Null) when it couldn't be asked).
    pub cert: Option<Value>,
    /// What's being done about https right now ("trust", "make", "renew", "save"), or "".
    pub cert_busy: &'static str,
    pub cert_error: String,
    /// Hearth Link's files.status: "Receive files from my devices" and what was sent and received lately.
    pub files: Option<Value>,
    /// A device being woken from here (its id), or "".
    pub waking: String,
    /// `--page hearth-network:files`: scrolls down to "Send files to your devices" (CI's pictures of it).
    pub want_files: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Status(run::Output),
    Link(run::Output),
    Toggle(bool),
    /// The setup script arrived (step 1), was run (step 2), the network was turned on (step 3).
    Script(run::Output),
    SetUp(run::Output),
    Turned(run::Output),
    Cancel,
    Check,
    Checked(run::Output),
    Copy(String),
    Files,
    Retry,
    Logs,
    Sent(run::Output),
    /// Board 4's "Turn the network off on this laptop": off, and its part taken off again (the script arrived, it ran).
    Remove,
    RmScript(run::Output),
    Removed(run::Output),
    Tick,
    /// Your home internet, anywhere.
    ExStatus(run::Output),
    ExFind,
    ExFound(run::Output),
    ExOffer(bool),
    ExUse(Option<String>),
    ExScript(run::Output),
    ExSetUp(run::Output),
    ExDone(run::Output),
    ExTick,
    Store,
    End,
    Cert(run::Output),
    /// Make it trusted: the script arrived, then it ran (polkit's own password box).
    Trust,
    TrustScript(run::Output),
    Trusted(run::Output),
    /// Make it now (a certificate authority on this PC when none of yours has one) / Renew now.
    Issue(bool),
    Issued(run::Output),
    /// The certificate authority into Downloads, for a phone.
    Save,
    Saved(run::Output),
    /// "Turn on by itself" (net.auto).
    Auto(bool),
    AutoDone(run::Output),
    /// Send a file to that device of yours (picked in Hearth Files' Open window), its answer.
    Send(String),
    SendDone(run::Output),
    /// "Receive files from my devices" (files.receive), files.status.
    Receive(bool),
    Files2(run::Output),
    /// Wake that device of yours from here (net.wake: your devices at home send the wake-up).
    Wake(String),
    Woke(run::Output),
    FilesShow,
}

fn call(cmd: &str, a: Value) -> Vec<String> {
    let mut v = vec!["timeout".to_string(), "200".into()];
    v.extend(run::link_call(cmd, &a));
    v
}

fn ask() -> Task<Msg> {
    Task::batch([
        Task::perform(run::spawn(call("net.status", json!({}))), Msg::Status),
        Task::perform(run::spawn(call("status", json!({}))), Msg::Link),
        Task::perform(run::spawn(call("net.exit.status", json!({}))), Msg::ExStatus),
        Task::perform(run::spawn(call("net.cert.status", json!({}))), Msg::Cert),
        Task::perform(run::spawn(call("files.status", json!({}))), Msg::Files2),
    ])
}

/// Turning on one half of "Your home internet, anywhere": its one-time setup first when this PC doesn't have it.
fn ex_on(st: &mut State, cmd: &'static str, a: Value) -> Task<Msg> {
    if st.ex_busy {
        return Task::none();
    }
    st.ex_error.clear();
    let ready = st.ex.as_ref().and_then(|v| v.get("setup")).and_then(Value::as_str) == Some("ready");
    st.ex_busy = true;
    if ready {
        return Task::perform(run::spawn(call(cmd, a)), Msg::ExDone);
    }
    if let Some(t) = run::target() {
        st.ex_busy = false;
        st.ex_error = format!("{} isn't set up for this yet. Turn it on once at that PC (Settings › Hearth network): it asks for its admin password there", t.name);
        return Task::none();
    }
    st.ex_then = Some((cmd, a));
    Task::perform(run::spawn(call("net.exit.setup.script", json!({}))), Msg::ExScript)
}

/// Turning one half off: straight to Hearth Link (no setup, no password).
fn ex_off(st: &mut State, cmd: &'static str, a: Value) -> Task<Msg> {
    if st.ex_busy {
        return Task::none();
    }
    st.ex_error.clear();
    st.ex_busy = true;
    Task::perform(run::spawn(call(cmd, a)), Msg::ExDone)
}

/// The part of a name that's shown: its .hearth name, else its name.
fn shown(v: &Value) -> String {
    let h = text_of(v, "host");
    if h.is_empty() { text_of(v, "name") } else { h }
}

/// What a failed call said, in its own words (Hearth Link prints {"error": "…"} or a plain line).
fn why(o: &run::Output, fallback: &str) -> String {
    let said = o.json().and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string)).or_else(|| o.err.lines().chain(o.out.lines()).map(str::trim).rfind(|l| !l.is_empty()).map(str::to_string));
    match said {
        Some(s) if !s.is_empty() => s.trim_start_matches("error: ").to_string(),
        _ => fallback.to_string(),
    }
}

pub fn open(sh: &mut Shared, st: &mut State, _page: &'static str) -> Task<Msg> {
    st.want_end = sh.part == "end";
    st.want_files = sh.part == "files";
    st.found = None;
    st.ex_error.clear();
    st.error.clear();
    st.said.clear();
    st.check = None;
    st.narrow = hearth_ui::app::screen_points().map(|(w, _)| w < 1000.0).unwrap_or(false);
    // For CI's pictures of the boards only (settings-hearth-network.sh), like pcs.rs's HEARTH_PCS_*: the board that
    // shows while it's being turned on, and the on board with a check already made. Nothing is changed by either.
    match std::env::var("HEARTH_NET_STEP").ok().as_deref() {
        Some("1") => st.step = Step::Password,
        Some("2") => st.step = Step::Adding,
        Some("3") => st.step = Step::Finding,
        _ => {}
    }
    if std::env::var_os("HEARTH_NET_CHECKED").is_some() {
        st.checking = true;
        return Task::batch([ask(), Task::perform(run::spawn(call("net.check", json!({}))), Msg::Checked)]);
    }
    ask()
}

pub fn update(_sh: &mut Shared, st: &mut State, m: Msg) -> Task<Msg> {
    match m {
        Msg::Status(o) => {
            st.status = Some(if o.ok { o.json().unwrap_or(Value::Null) } else { Value::Null });
            if st.step == Step::Finding && st.settle == 0 {
                st.step = Step::Idle;
            }
        }
        Msg::Link(o) => st.link = o.json(),
        Msg::Toggle(true) => {
            if st.step != Step::Idle || st.busy {
                return Task::none();
            }
            st.error.clear();
            st.said.clear();
            let ready = s(st).get("setup").and_then(Value::as_str) == Some("ready");
            if ready {
                st.step = Step::Adding;
                return Task::perform(run::spawn(call("net.set", json!({"on": true}))), Msg::Turned);
            }
            if let Some(t) = run::target() {
                st.error = format!("{} isn't set up for the Hearth network yet. Turn it on once at that PC (Settings › Hearth network): it asks for its admin password there", t.name);
                return Task::none();
            }
            st.step = Step::Password;
            return Task::perform(run::spawn(call("net.setup.script", json!({}))), Msg::Script);
        }
        Msg::Toggle(false) => {
            if st.step != Step::Idle || st.busy {
                return Task::none();
            }
            st.error.clear();
            st.busy = true;
            return Task::perform(run::spawn(call("net.set", json!({"on": false}))), Msg::Turned);
        }
        Msg::Script(o) => {
            if st.step != Step::Password {
                return Task::none();
            }
            let v = o.json().unwrap_or(Value::Null);
            let cmd: Vec<String> = v.get("run").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let script = v.get("script").and_then(Value::as_str).unwrap_or("").to_string();
            if !o.ok || cmd.is_empty() || script.is_empty() {
                st.step = Step::Idle;
                st.error = why(&o, "Hearth Link didn't answer, so the network can't be set up right now. Update Hearth Link in the Hearth Store, then try again");
                return Task::none();
            }
            // The password box is polkit's own; the script goes in on standard input, never on a command line.
            return Task::perform(crate::cats::system::job(vec![cmd], script, 180), Msg::SetUp);
        }
        Msg::SetUp(o) => {
            if st.step != Step::Password {
                return Task::none();
            }
            if !o.ok {
                st.step = Step::Idle;
                st.error = match o.code {
                    126 => "The admin password wasn't given, so nothing was changed".into(),
                    127 => "There was no way to ask for the admin password here, so nothing was changed".into(),
                    _ => format!("Setting up the Hearth network didn't work: {}", why(&o, "the setup stopped")),
                };
                return ask();
            }
            st.step = Step::Adding;
            return Task::perform(run::spawn(call("net.set", json!({"on": true}))), Msg::Turned);
        }
        Msg::Turned(o) => {
            let was_on = st.step == Step::Adding;
            st.busy = false;
            if o.ok {
                st.step = if was_on { Step::Finding } else { Step::Idle };
                st.settle = if was_on { 5 } else { 0 };
            } else {
                st.step = Step::Idle;
                st.error = why(&o, "Hearth Link didn't answer");
            }
            return ask();
        }
        Msg::Cancel => {
            // Only before anything was changed (the password step): after that it's quicker to let it finish.
            if st.step == Step::Password {
                st.step = Step::Idle;
            }
        }
        Msg::Check => {
            if st.checking {
                return Task::none();
            }
            st.checking = true;
            st.said.clear();
            return Task::perform(run::spawn(call("net.check", json!({}))), Msg::Checked);
        }
        Msg::Checked(o) => {
            st.checking = false;
            if o.ok {
                st.check = o.json();
                if let Some(me) = st.check.as_ref().and_then(|c| c.get("me")).cloned() {
                    st.status = Some(me);
                }
            } else {
                st.error = format!("The check couldn't run: {}", why(&o, "Hearth Link didn't answer"));
            }
        }
        Msg::Copy(name) => {
            st.said = format!("Copied {name}");
            return iced::clipboard::write(name);
        }
        // (Hearth Files opens here, whichever PC is picked: it's this PC's window.)
        Msg::Files => run::detached(&["hearth-files-app"]),
        Msg::Retry => {
            st.error.clear();
            st.step = Step::Adding;
            return Task::perform(run::spawn(call("net.set", json!({"on": true}))), Msg::Turned);
        }
        Msg::Logs => {
            st.said = "Sending the logs…".into();
            return Task::perform(run::spawn_here(vec!["nimbus".into(), "--send-logs".into(), "Sent from Settings › Hearth network".into()]), Msg::Sent);
        }
        Msg::Sent(o) => st.said = if o.ok { "The logs were sent".into() } else { format!("The logs couldn't be sent: {}", why(&o, "try again when this PC is online")) },
        Msg::Remove => {
            if st.busy || st.step != Step::Idle {
                return Task::none();
            }
            st.error.clear();
            if let Some(t) = run::target() {
                // Its part is taken off at that PC; from here it's turned off (and stays set up).
                let _ = t;
                st.busy = true;
                return Task::perform(run::spawn(call("net.set", json!({"on": false}))), Msg::Turned);
            }
            st.busy = true;
            return Task::perform(run::spawn(call("net.setup.script", json!({}))), Msg::RmScript);
        }
        Msg::RmScript(o) => {
            let v = o.json().unwrap_or(Value::Null);
            let cmd: Vec<String> = v.get("run").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let script = v.get("remove").and_then(Value::as_str).unwrap_or("").to_string();
            if !o.ok || cmd.is_empty() || script.is_empty() {
                st.busy = false;
                st.error = why(&o, "Hearth Link didn't answer, so its part couldn't be taken off. The switch still turns the network off");
                return Task::none();
            }
            // Its part is root's, so taking it off asks for the admin password (polkit's own box).
            return Task::perform(crate::cats::system::job(vec![cmd], script, 120), Msg::Removed);
        }
        Msg::Removed(o) => {
            if !o.ok {
                st.busy = false;
                st.error = match o.code {
                    126 => "The admin password wasn't given, so nothing was changed".into(),
                    _ => format!("Its part couldn't be taken off: {}", why(&o, "it stopped")),
                };
                return ask();
            }
            // Off, and remembered as off (st.busy until Hearth Link answered).
            return Task::perform(run::spawn(call("net.set", json!({"on": false}))), Msg::Turned);
        }
        Msg::Tick => {
            st.settle = st.settle.saturating_sub(1);
            return ask();
        }
        Msg::ExStatus(o) => {
            st.ex = Some(if o.ok { o.json().unwrap_or(Value::Null) } else { Value::Null });
            // Your PCs that share their internet: asked once the network is on here.
            let running = s(st).get("running").and_then(Value::as_bool).unwrap_or(false);
            if running && st.found.is_none() && !st.finding && st.ex.as_ref().map(|v| !v.is_null()).unwrap_or(false) {
                st.finding = true;
                return Task::perform(run::spawn(call("net.exit.find", json!({}))), Msg::ExFound);
            }
        }
        Msg::ExFind => {
            if st.finding {
                return Task::none();
            }
            st.finding = true;
            return Task::perform(run::spawn(call("net.exit.find", json!({}))), Msg::ExFound);
        }
        Msg::ExFound(o) => {
            st.finding = false;
            st.found = Some(o.json().filter(|_| o.ok).unwrap_or_else(|| json!({"devices": []})));
            if std::mem::take(&mut st.want_end) {
                return Task::perform(run::after(400), |_| Msg::End);
            }
        }
        Msg::End => {
            return iced::widget::operation::scroll_to(iced::widget::Id::new(crate::nav::PAGE), iced::widget::operation::AbsoluteOffset { x: None, y: Some(1.0e6) });
        }
        Msg::ExOffer(true) => return ex_on(st, "net.exit.offer", json!({"on": true})),
        Msg::ExUse(Some(id)) => return ex_on(st, "net.exit.use", json!({"peer": id})),
        // Off never needs the setup or a password.
        Msg::ExOffer(false) => return ex_off(st, "net.exit.offer", json!({"on": false})),
        Msg::ExUse(None) => return ex_off(st, "net.exit.use", json!({"peer": null})),
        Msg::ExScript(o) => {
            let v = o.json().unwrap_or(Value::Null);
            let cmd: Vec<String> = v.get("run").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let script = v.get("script").and_then(Value::as_str).unwrap_or("").to_string();
            if !o.ok || cmd.is_empty() || script.is_empty() {
                st.ex_busy = false;
                st.ex_then = None;
                st.ex_error = why(&o, "Hearth Link didn't answer, so this can't be set up right now. Update Hearth Link in the Hearth Store, then try again");
                return Task::none();
            }
            if v.get("setup").and_then(Value::as_str) == Some("ready") {
                return update(_sh, st, Msg::ExSetUp(run::Output { ok: true, code: 0, out: String::new(), err: String::new() }));
            }
            // The password box is polkit's own; the script goes in on standard input, never on a command line.
            return Task::perform(crate::cats::system::job(vec![cmd], script, 180), Msg::ExSetUp);
        }
        Msg::ExSetUp(o) => {
            let Some((cmd, a)) = st.ex_then.take() else {
                st.ex_busy = false;
                return Task::none();
            };
            if !o.ok {
                st.ex_busy = false;
                st.ex_error = match o.code {
                    126 => "The admin password wasn't given, so nothing was changed".into(),
                    127 => "There was no way to ask for the admin password here, so nothing was changed".into(),
                    _ => format!("Setting it up didn't work: {}", why(&o, "the setup stopped")),
                };
                return ask();
            }
            return Task::perform(run::spawn(call(cmd, a)), Msg::ExDone);
        }
        Msg::ExDone(o) => {
            st.ex_busy = false;
            if o.ok {
                if let Some(v) = o.json() {
                    st.ex = Some(v);
                }
            } else {
                st.ex_error = why(&o, "Hearth Link didn't answer");
            }
            st.found = None;
            return ask();
        }
        Msg::Store => run::detached(&["hearth-store-app"]),
        Msg::ExTick => return Task::perform(run::spawn(call("net.exit.status", json!({}))), Msg::ExStatus),
        Msg::Cert(o) => {
            if st.cert_busy.is_empty() {
                st.cert = Some(if o.ok { o.json().unwrap_or(Value::Null) } else { Value::Null });
            }
        }
        Msg::Trust => {
            if !st.cert_busy.is_empty() {
                return Task::none();
            }
            st.cert_error.clear();
            if let Some(t) = run::target() {
                st.cert_error = format!("Making {} trust it is done at that PC (Settings › Hearth network there): it asks for its admin password on its own screen", t.name);
                return Task::none();
            }
            st.cert_busy = "trust";
            return Task::perform(run::spawn(call("net.cert.trust.script", json!({}))), Msg::TrustScript);
        }
        Msg::TrustScript(o) => {
            let v = o.json().unwrap_or(Value::Null);
            let cmd: Vec<String> = v.get("run").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let script = v.get("script").and_then(Value::as_str).unwrap_or("").to_string();
            if !o.ok || cmd.is_empty() || script.is_empty() {
                st.cert_busy = "";
                st.cert_error = why(&o, "Hearth Link didn't answer, so it couldn't be made trusted. Update Hearth Link in the Hearth Store, then try again");
                return ask();
            }
            return Task::perform(crate::cats::system::job(vec![cmd], script, 180), Msg::Trusted);
        }
        Msg::Trusted(o) => {
            st.cert_busy = "";
            if o.ok {
                st.said = "This PC trusts your Hearth certificate authority".into();
            } else {
                st.cert_error = match o.code {
                    126 => "The admin password wasn't given, so nothing was changed".into(),
                    127 => "There was no way to ask for the admin password here, so nothing was changed".into(),
                    _ => format!("It couldn't be made trusted: {}", why(&o, "it stopped")),
                };
            }
            return ask();
        }
        Msg::Issue(make) => {
            if !st.cert_busy.is_empty() {
                return Task::none();
            }
            st.cert_error.clear();
            st.cert_busy = if make { "make" } else { "renew" };
            return Task::perform(run::spawn(call("net.cert.issue", json!({"make": make}))), Msg::Issued);
        }
        Msg::Issued(o) => {
            st.cert_busy = "";
            if o.ok {
                st.cert = o.json();
                st.said = "This PC's certificate is ready".into();
            } else {
                st.cert_error = why(&o, "Hearth Link didn't answer");
            }
            return ask();
        }
        Msg::Save => {
            if !st.cert_busy.is_empty() {
                return Task::none();
            }
            st.cert_error.clear();
            st.cert_busy = "save";
            return Task::perform(run::spawn(call("net.cert.ca.save", json!({}))), Msg::Saved);
        }
        Msg::Auto(on) => {
            st.error.clear();
            return Task::perform(run::spawn(call("net.auto", json!({"on": on}))), Msg::AutoDone);
        }
        Msg::AutoDone(o) => {
            if o.ok {
                st.status = Some(o.json().unwrap_or(Value::Null));
            } else {
                st.error = format!("That didn't change: {}", why(&o, "Hearth Link didn't answer"));
            }
        }
        Msg::Send(id) => {
            st.said = "Pick the file to send…".into();
            let helper = run::shell_helper("hearth-link-settings");
            return Task::perform(run::spawn_here(vec!["python3".into(), helper, "files-send".into(), id]), Msg::SendDone);
        }
        Msg::SendDone(o) => {
            let v = o.json().unwrap_or(Value::Null);
            st.said = if v.get("cancelled").and_then(Value::as_bool) == Some(true) {
                String::new()
            } else if o.ok && v.get("error").is_none() {
                format!("Sending it to {}: it lands in Downloads › Hearth Link there", text_of(&v, "to"))
            } else {
                st.error = format!("It couldn't be sent: {}", why(&o, "Hearth Link didn't answer"));
                String::new()
            };
            return Task::perform(run::spawn(call("files.status", json!({}))), Msg::Files2);
        }
        Msg::Receive(on) => return Task::perform(run::spawn(call("files.receive", json!({"on": on}))), |_| Msg::Tick),
        Msg::Files2(o) => {
            st.files = if o.ok { o.json() } else { None };
            if std::mem::take(&mut st.want_files) {
                return Task::perform(run::after(900), |_| Msg::FilesShow);
            }
        }
        Msg::FilesShow => {
            return iced::widget::operation::scroll_to(iced::widget::Id::new(crate::nav::PAGE), iced::widget::operation::AbsoluteOffset { x: None, y: Some(sz(430.0)) });
        }
        Msg::Wake(id) => {
            st.waking = id.clone();
            st.error.clear();
            return Task::perform(run::spawn(call("net.wake", json!({"peer": id}))), Msg::Woke);
        }
        Msg::Woke(o) => {
            st.waking.clear();
            let v = o.json().unwrap_or(Value::Null);
            if o.ok && v.get("error").is_none() {
                let helpers: Vec<String> = v.get("helpers").and_then(Value::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                st.said = if helpers.is_empty() { format!("Wake-up sent to {} from here", text_of(&v, "name")) } else { format!("Wake-up sent to {} (also by {}, at home). It takes a minute", text_of(&v, "name"), helpers.join(", ")) };
                st.settle = 6;
            } else {
                st.error = format!("It couldn't be woken: {}", why(&o, "Hearth Link didn't answer"));
            }
        }
        Msg::Saved(o) => {
            st.cert_busy = "";
            match o.json().filter(|_| o.ok).and_then(|v| v.get("file").and_then(Value::as_str).map(str::to_string)) {
                Some(f) => st.said = format!("Saved to {f}"),
                None => st.cert_error = why(&o, "It couldn't be saved"),
            }
        }
    }
    Task::none()
}

/// The secure addresses rows (board 3): trusted here, this PC's own certificate, and your phone.
fn cert_rows<'a>(p: &Pal, st: &'a State, pc: &str, mut col: Column<'a, Msg>) -> Column<'a, Msg> {
    col = col.push(head(p, "Secure addresses (https)"));
    if !st.cert_error.is_empty() {
        col = col.push(note(p, st.cert_error.clone(), true));
    }
    let Some(c) = st.cert.as_ref() else {
        return col.push(note(p, "Asking Hearth Link…", false));
    };
    if c.is_null() {
        return col.push(srow(p, G::Shield, "Secure addresses", "Hearth Link couldn't say how they are right now", btn(p, "Try again", BtnKind::Normal, false, Some(Msg::Tick))));
    }
    let busy = st.cert_busy;
    let known = c.pointer("/ca/known").and_then(Value::as_bool) == Some(true);
    let trusted = c.get("trusted").and_then(Value::as_bool);
    let holder = c.pointer("/ca/holder").and_then(Value::as_str).unwrap_or("").to_string();
    let (sub, right): (String, E<'a, Msg>) = if !known {
        (
            "None of your devices has a Hearth certificate authority yet. It's made the first time one of them serves https (like Vaultwarden), or now".into(),
            btn(p, if busy == "make" { "Making it…" } else { "Make it now" }, BtnKind::Normal, false, if busy.is_empty() { Some(Msg::Issue(true)) } else { None }),
        )
    } else if trusted == Some(true) {
        (
            format!("Yes: browsers and apps here trust your Hearth certificate authority{}", if holder.is_empty() { String::new() } else { format!(" (it's kept on {holder})") }),
            chip(p, "Yes".into(), true),
        )
    } else {
        (
            "No: https addresses of your PCs show a warning here. Making it trusted asks for your admin password once".into(),
            row![chip(p, "No".into(), false), btn(p, if busy == "trust" { "Asking…" } else { "Make it trusted" }, BtnKind::Primary, false, if busy.is_empty() { Some(Msg::Trust) } else { None })].spacing(10.0).align_y(iced::Center).into(),
        )
    };
    col = col.push(srow(p, G::Shield, format!("Trusted on this {pc}"), sub, right));
    let leaf = c.get("cert").cloned().unwrap_or(Value::Null);
    let there = leaf.get("there").and_then(Value::as_bool) == Some(true);
    let valid = leaf.get("valid").and_then(Value::as_bool) == Some(true);
    let (sub, right): (String, E<'a, Msg>) = if !there {
        ("None: only a PC that serves https (like Vaultwarden) needs one, and it's made then".into(), Space::new().into())
    } else if valid {
        let mut names: Vec<String> = leaf.get("names").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
        names.extend(leaf.get("ips").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default());
        let left = leaf.get("daysLeft").and_then(Value::as_i64).unwrap_or(0);
        (format!("{} · renews by itself, {left} days left", names.join(" and ")), chip(p, "Good".into(), true))
    } else {
        (
            format!("It needs making again ({}). It's tried by itself; Renew now does it at once", text_of(&leaf, "why")),
            btn(p, if busy == "renew" { "Renewing…" } else { "Renew now" }, BtnKind::Normal, false, if busy.is_empty() { Some(Msg::Issue(false)) } else { None }),
        )
    };
    col = col.push(srow(p, G::Shield, format!("This {pc}'s certificate"), sub, right));
    if known {
        col = col.push(srow(
            p,
            G::Down,
            "Your phone",
            "Save the certificate authority to Downloads and copy it to your phone. Android: Settings › Security › Encryption & credentials › Install a certificate › CA certificate. iPhone: open it, install it, then turn it on in General › About › Certificate Trust Settings",
            btn(p, if busy == "save" { "Saving…" } else { "Save it" }, BtnKind::Normal, false, if busy.is_empty() { Some(Msg::Save) } else { None }),
        ));
    }
    col
}

fn s(st: &State) -> &Value {
    static NULL: Value = Value::Null;
    st.status.as_ref().unwrap_or(&NULL)
}

fn text_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// A small label on the right of a row (Connected · direct, 4 ms / Asleep / Not on it).
fn chip<'a>(p: &Pal, label: String, good: bool) -> E<'a, Msg> {
    let c = if good { p.good } else { p.muted };
    container(t(label, sz(13.0), c)).padding(Padding { top: 4.0, right: 10.0, bottom: 4.0, left: 10.0 }).style(crate::widgets::surface(p.to_owned(), Pal::mix(p.panel, c, 0.14), p.r(6.0), None)).into()
}

/// One of the three steps (boards 2 and 4): done (a tick), now (the accent), next (empty), bad (!).
fn step_row<'a>(p: &Pal, kind: &str, title: &str, sub: String) -> E<'a, Msg> {
    let (c, mark): (iced::Color, E<'a, Msg>) = match kind {
        "ok" => (p.good, glyph(G::Check, p.good, sz(14.0), 2.4)),
        "bad" => (p.danger, tb("!", sz(15.0), p.danger).into()),
        "now" => (p.accent, Space::new().width(Length::Fixed(sz(8.0))).height(Length::Fixed(sz(8.0))).into()),
        _ => (p.muted, Space::new().width(Length::Fixed(sz(8.0))).height(Length::Fixed(sz(8.0))).into()),
    };
    let dot = container(mark).center_x(Length::Fixed(sz(26.0))).center_y(Length::Fixed(sz(26.0))).style(crate::widgets::surface(p.to_owned(), Pal::mix(p.panel, c, 0.22), sz(13.0), Some((c, if kind == "now" { 2.0 } else { 0.0 }))));
    row![dot, column![tm(title.to_string(), sz(15.0), p.text), t(sub, sz(13.0), p.muted)].spacing(3.0).width(Length::Fill)].spacing(14.0).align_y(iced::Center).padding(Padding { top: 10.0, right: 4.0, bottom: 10.0, left: 4.0 }).into()
}

/// What a device offers over the network, as the mockup's " · Files, Remote desktop, Home server".
fn offers_of(o: &Value) -> String {
    let mut v = Vec::new();
    for (k, label) in [("files", "Files"), ("remote", "Remote desktop"), ("homeServer", "Home server")] {
        if o.get(k).and_then(Value::as_bool) == Some(true) {
            v.push(label);
        }
    }
    v.join(", ")
}

pub fn view<'a>(a: &'a App, page: &'static str) -> Option<Element<'a, Msg>> {
    if !PAGES.contains(&page) {
        return None;
    }
    let p = a.sh.p;
    let st = &a.hnet;
    let v = s(st);
    // "this laptop", as the boards say it, for what this device is (Hearth Link knows; a PC when it doesn't say).
    let pc = match v.get("kind").and_then(Value::as_str) {
        Some("laptop") => "laptop",
        Some("handheld") => "handheld",
        Some("tablet") => "tablet",
        Some("tv") => "TV",
        _ => "PC",
    };
    let mut col = Column::new().spacing(10.0);
    let Some(status) = st.status.as_ref() else {
        return Some(col.push(note(&p, "Asking Hearth Link…", false)).into());
    };
    let on = v.get("on").and_then(Value::as_bool).unwrap_or(false);
    let running = v.get("running").and_then(Value::as_bool).unwrap_or(false);
    let host = text_of(v, "host");
    let addr = text_of(v, "address");
    let busy = st.busy || st.step != Step::Idle;
    if !st.error.is_empty() && !(on && !running) {
        col = col.push(note(&p, st.error.clone(), true));
    }
    if !st.said.is_empty() {
        col = col.push(note(&p, st.said.clone(), false));
    }
    // Hearth Link itself couldn't be asked: say so, with what to do (red flags 20 and 22).
    if status.is_null() {
        col = col.push(srow(&p, G::Globe, "Hearth network", "Hearth Link isn't answering on this PC, so the network's state can't be read. Everything else works as before", btn(&p, "Try again", BtnKind::Primary, false, Some(Msg::Tick))));
        col = col.push(note(&p, "If it stays like this: Hearth Store › Updates › Hearth Link, or Help & logs › Send logs.", false));
        return Some(col.into());
    }

    // ---- board 2: turning it on
    if st.step != Step::Idle {
        let cancel = btn(&p, "Cancel", BtnKind::Normal, false, if st.step == Step::Password { Some(Msg::Cancel) } else { None });
        col = col.push(srow(&p, G::Globe, "Turning on the Hearth network", "Three steps, about ten seconds. Nothing restarts", cancel));
        let k = |me: Step| -> &'static str {
            let order = |x: Step| match x { Step::Password => 1, Step::Adding => 2, Step::Finding => 3, Step::Idle => 0 };
            if order(st.step) > order(me) { "ok" } else if st.step == me { "now" } else { "next" }
        };
        let steps = column![
            step_row(&p, k(Step::Password), "Your admin password", format!("Asked once: Hearth adds two small files to this {pc} that only an administrator can change. You won't be asked again")),
            step_row(&p, k(Step::Adding), &format!("Adding the network to this {pc}"), "Its own address range only (10.77). Your internet, home network and DNS are left as they are".into()),
            step_row(&p, k(Step::Finding), "Finding your devices", "Each of your PCs that has the network on answers by its .hearth name".into()),
        ];
        col = col.push(card(&p, steps));
        col = col.push(note(&p, "Turn it on on your other PCs too: Your devices › pick a PC › Settings › Hearth network. A PC with it off simply isn't on the network.", false));
        return Some(col.into());
    }

    // ---- board 4: on, but it couldn't start
    if on && !running {
        let top = row![
            glyph(G::Info, p.warn, sz(18.0), 2.0),
            column![tm(format!("The Hearth network couldn't start on this {pc}."), sz(15.0), p.text), t("Everything else works as before; your switch is still on and it tries again by itself.", sz(13.0), p.muted)].spacing(3.0).width(Length::Fill),
            btn(&p, "Try again", BtnKind::Primary, false, if busy { None } else { Some(Msg::Retry) }),
            btn(&p, "Send logs", BtnKind::Normal, false, Some(Msg::Logs)),
        ]
        .spacing(12.0)
        .align_y(iced::Center);
        col = col.push(container(top).padding(Padding { top: 12.0, right: 16.0, bottom: 12.0, left: 16.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), Pal::mix(p.panel, p.warn, 0.16), p.r(10.0), None)));
        col = col.push(srow(&p, G::Globe, "Hearth network", "On, but not running right now", switch(&p, true, if busy { None } else { Some(Msg::Toggle(false)) })));
        col = col.push(head(&p, "What Hearth checked"));
        let setup = text_of(v, "setup");
        let device = v.get("device").and_then(Value::as_bool).unwrap_or(false);
        let n = v.get("peers").and_then(Value::as_array).map(|l| l.len()).unwrap_or(0);
        // The step that failed, with what to do: what Hearth Link itself said when asked to start, when there is one.
        let failed = if !st.error.is_empty() {
            st.error.clone()
        } else if setup == "needed" {
            format!("The network isn't set up on this {pc} yet. Turn the switch off and on again: it asks for your admin password once")
        } else if setup == "old" {
            format!("Its part on this {pc} is from another version. Turn the switch off and on again to set it up again (your admin password once)")
        } else if !device {
            "Its network device isn't there yet. Press Try again; if another network (a VPN, your home router) already uses 10.77, turn that one off first".into()
        } else {
            "Press Try again. If it stays like this, Send logs says why".into()
        };
        // Another network already on 10.77 (looked up by Hearth Link just now): the board's own words.
        let clash = v.get("clash").and_then(Value::as_str).map(str::to_string);
        let (bad_title, failed) = match clash {
            Some(other) => (format!("Another network on this {pc} already uses 10.77"), format!("A VPN or your home router uses the same range ({other}), so Hearth left it alone. Turn that one off, then press Try again")),
            None => (format!("The network on this {pc}"), failed),
        };
        let steps = column![
            step_row(&p, "ok", "Hearth Link is running", "It carries the network between your devices".into()),
            step_row(&p, "bad", &bad_title, failed),
            step_row(&p, if n > 0 { "ok" } else { "next" }, "Your devices", if n == 1 { format!("1 of yours is paired with this {pc}") } else { format!("{n} of yours are paired with this {pc}") }),
        ];
        col = col.push(card(&p, steps));
        col = col.push(srow(&p, G::Power, format!("Turn the network off on this {pc}"), format!("Takes its part off this {pc} again. Your other devices keep theirs"), btn(&p, "Turn it off", BtnKind::Normal, false, if busy { None } else { Some(Msg::Remove) })));
        return Some(col.into());
    }

    // ---- board 1: off
    if !on {
        col = col.push(t("A private address for each of your own Hearth devices, so file shares, remote desktop and any other program work between them at home and away. It runs over Hearth Link: no Tailscale, no router settings.", sz(15.0), p.muted));
        let sub = if text_of(v, "setup") == "ready" { "Off. This PC is already set up for it: turning it on asks for nothing".to_string() } else { format!("Off. Turning it on asks for your admin password once, to add the network to this {pc}") };
        col = col.push(srow(&p, G::Globe, "Hearth network", sub, switch(&p, false, if busy { None } else { Some(Msg::Toggle(true)) })));
        col = col.push(auto_row(&p, v, pc, busy));
        col = col.push(head(&p, "What turning it on does"));
        col = col.push(srow(&p, G::Info, "Every PC of yours gets a name and an address", format!("Like {}: the same from any of your devices, and it never changes", if host.is_empty() { "chris-hearth.hearth".to_string() } else { host.clone() }), Space::new().into()));
        col = col.push(srow(&p, G::Shield, "Only your own devices are on it", "Devices paired as Mine in Your devices. Family and friends are not, and nothing is passed on to anyone else", Space::new().into()));
        col = col.push(srow(&p, G::Wifi, "Your internet stays as it is", "Only traffic between your own PCs goes through it. Websites, downloads and your home network are untouched", Space::new().into()));
        col = col.push(srow(&p, G::Power, format!("This {pc} never needs it to start"), "If it can't start, everything else works as before and this page says why", Space::new().into()));
        return Some(col.into());
    }

    // ---- board 3: on
    col = col.push(srow(&p, G::Globe, "Hearth network", format!("On · this {pc} is {host} · {addr}"), switch(&p, true, if busy { None } else { Some(Msg::Toggle(false)) })));
    col = col.push(auto_row(&p, v, pc, busy));
    col = col.push(head(&p, "Your devices on it"));
    let checked: Vec<Value> = st.check.as_ref().and_then(|c| c.get("devices")).and_then(Value::as_array).cloned().unwrap_or_default();
    let online = |id: &str| -> Option<bool> { st.link.as_ref()?.get("peers")?.as_array()?.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id))?.get("online")?.as_bool() };
    let peers: Vec<Value> = v.get("peers").and_then(Value::as_array).cloned().unwrap_or_default();
    if peers.is_empty() {
        col = col.push(note(&p, "No other device of yours is paired with this one yet. Pair one in Your devices, as Mine.", false));
    }
    for d in &peers {
        let id = text_of(d, "id");
        let c = checked.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id.as_str()));
        let connected = d.get("connected").and_then(Value::as_bool).unwrap_or(false);
        let relay = c.and_then(|c| c.get("relay")).and_then(Value::as_bool).or_else(|| d.get("relay").and_then(Value::as_bool));
        let ms = c.and_then(|c| c.get("ms")).and_then(Value::as_f64);
        let how = match relay {
            Some(true) => "relay",
            Some(false) => "direct",
            None => "",
        };
        // Connected (how, how fast once checked); answering but its network off; asleep; or not reachable right now.
        let (label, good) = if connected {
            (match (how, ms) { ("", _) => "Connected".to_string(), (h, Some(m)) => format!("Connected · {h}, {} ms", m.round() as i64), (h, None) => format!("Connected · {h}") }, true)
        } else if c.and_then(|c| c.get("answers")).and_then(Value::as_bool) == Some(true) {
            (if c.and_then(|c| c.get("network")).and_then(Value::as_bool) == Some(false) { "Its network is off".to_string() } else { "Not connected yet".to_string() }, false)
        } else if online(id.as_str()) == Some(false) || c.and_then(|c| c.get("answers")).and_then(Value::as_bool) == Some(false) {
            ("Asleep".to_string(), false)
        } else {
            ("Not connected yet".to_string(), false)
        };
        let offers = c.and_then(|c| c.get("offers")).map(offers_of).unwrap_or_default();
        let sub = if offers.is_empty() { text_of(d, "address") } else { format!("{} · {offers}", text_of(d, "address")) };
        let name = text_of(d, "host");
        // A handheld's own icon (what Hearth Link says each device is).
        let kind = st.link.as_ref().and_then(|l| l.get("peers")).and_then(Value::as_array).and_then(|l| l.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id.as_str()))).map(|x| text_of(x, "kind")).unwrap_or_default();
        let g = if matches!(kind.as_str(), "handheld" | "deck" | "tablet") { G::Pad } else { G::Display };
        let copy = btn(&p, "Copy name", BtnKind::Normal, false, Some(Msg::Copy(name.clone())));
        // Send a file (Hearth Link file sending), or Wake one that's asleep (from anywhere: your devices at home send
        // the wake-up). Wake can't work until this PC has seen that one on: it says why instead (red flag 17).
        let asleep = label == "Asleep";
        let can_wake = d.get("canWake").and_then(Value::as_bool).unwrap_or(false);
        let act = if asleep {
            if st.waking == id { btn(&p, "Waking…", BtnKind::Normal, false, None) } else { btn(&p, if can_wake { "Wake" } else { "Wake (learns how once it's on)" }, BtnKind::Normal, false, if can_wake && st.waking.is_empty() { Some(Msg::Wake(id.clone())) } else { None }) }
        } else {
            btn(&p, "Send a file", BtnKind::Normal, false, Some(Msg::Send(id.clone())))
        };
        if st.narrow {
            // Its state and Copy name under its name and address: nothing is squeezed or cut at 150 % and up.
            let words = column![tm(name, sz(15.0), p.text), t(sub, sz(13.0), p.muted)].spacing(3.0).width(Length::Fill);
            let card = column![row![icon_box(&p, g), words].spacing(16.0).align_y(iced::Center), row![Space::new().width(Length::Fill), chip(&p, label, good), act, copy].spacing(10.0).align_y(iced::Center)].spacing(10.0);
            col = col.push(container(card).padding(Padding { top: 14.0, right: 20.0, bottom: 14.0, left: 20.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), p.panel, p.r(10.0), None)));
        } else {
            let right: E<'a, Msg> = row![chip(&p, label, good), act, copy].spacing(10.0).align_y(iced::Center).into();
            col = col.push(srow(&p, g, name, sub, right));
        }
    }
    // The family's and friends' devices: named, and plainly not on it.
    if let Some(list) = st.link.as_ref().and_then(|l| l.get("peers")).and_then(Value::as_array) {
        for d in list.iter().filter(|d| matches!(d.get("relation").and_then(Value::as_str), Some("family") | Some("friend"))) {
            let fam = d.get("relation").and_then(Value::as_str) == Some("family");
            col = col.push(srow(&p, G::Home, text_of(d, "name"), if fam { "A family member's PC: not on your network" } else { "A friend's device: not on your network" }, chip(&p, "Not on it".into(), false)));
        }
    }
    col = files_rows(&p, st, col);
    col = cert_rows(&p, st, pc, col);
    col = col.push(head(&p, "Use it"));
    col = col.push(srow(&p, G::Folder, "Open another PC's files", "Hearth Files › Network shows each of your PCs by its .hearth name", btn(&p, "Open Hearth Files", BtnKind::Normal, false, Some(Msg::Files))));
    let checked_line = if st.checking {
        "Asking each of your devices…".to_string()
    } else if st.check.is_some() {
        let yes = checked.iter().filter(|c| c.get("answers").and_then(Value::as_bool) == Some(true)).count();
        format!("{yes} of {} answered just now; each one's line above says how fast and whether it's direct or through a relay", checked.len())
    } else {
        "Asks each of your devices and says which answer, how fast, and whether it's direct or through a relay".to_string()
    };
    col = col.push(srow(&p, G::Pulse, "Check the network", checked_line, btn(&p, if st.checking { "Checking…" } else { "Check now" }, BtnKind::Normal, false, if st.checking { None } else { Some(Msg::Check) })));
    col = exit_view(a, col, pc);
    Some(col.into())
}

/// "Turn on by itself": the network starts by itself on this device once it's set up here (net.status `auto`).
fn auto_row<'a>(p: &Pal, v: &Value, pc: &str, busy: bool) -> E<'a, Msg> {
    let auto = v.get("auto").and_then(Value::as_bool).unwrap_or(false);
    let sub = if v.get("auto").is_none() {
        "Needs a newer Hearth Link (Hearth Store › Updates)".to_string()
    } else if !auto {
        format!("Off: it only runs on this {pc} when you turn it on above")
    } else if text_of(v, "setup") == "ready" {
        format!("On: it starts by itself every time this {pc} starts, and your devices find each other by name")
    } else {
        format!("On: as soon as it's set up on this {pc} (turn it on once above; your admin password once) it starts by itself from then on")
    };
    srow(p, G::Power, "Turn on by itself", sub, switch(p, auto, if busy || v.get("auto").is_none() { None } else { Some(Msg::Auto(!auto)) }))
}

/// Send files between your devices (Hearth Link file sending, Taildrop's replacement): receiving, and the last few.
fn files_rows<'a>(p: &Pal, st: &'a State, mut col: Column<'a, Msg>) -> Column<'a, Msg> {
    col = col.push(head(p, "Send files to your devices"));
    let Some(f) = st.files.as_ref() else {
        return col.push(note(p, "Sending files between your devices needs a newer Hearth Link (Hearth Store › Updates).", false));
    };
    let on = f.get("receive").and_then(Value::as_bool).unwrap_or(true);
    let sub = if on { "Files your devices send land in Downloads › Hearth Link. Only your own devices can send; a name that's taken gets a number" } else { "Off: your devices can't send files to this one" };
    col = col.push(srow(p, G::Folder, "Receive files from my devices", sub, switch(p, on, Some(Msg::Receive(!on)))));
    let mut last: Vec<String> = Vec::new();
    for g in f.get("got").and_then(Value::as_array).into_iter().flatten().take(2) {
        last.push(format!("{} from {}", text_of(g, "name"), text_of(g, "from")));
    }
    for x in f.get("sent").and_then(Value::as_array).into_iter().flatten().take(2) {
        let state = match x.get("state").and_then(Value::as_str) { Some("sent") => "sent", Some("failed") => "didn't go", _ => "sending" };
        last.push(format!("{} to {}: {state}", text_of(x, "name"), text_of(x, "to")));
    }
    if !last.is_empty() {
        col = col.push(note(p, format!("Lately: {}", last.join(" · ")), false));
    }
    col
}

/// "Your home internet, anywhere" (exit.rs), under the network's own rows while it's on.
fn exit_view<'a>(a: &'a App, mut col: Column<'a, Msg>, pc: &'static str) -> Column<'a, Msg> {
    let p = a.sh.p;
    let st = &a.hnet;
    col = col.push(head(&p, "Your home internet, anywhere"));
    let Some(ex) = st.ex.as_ref() else {
        return col.push(note(&p, "Asking Hearth Link…", false));
    };
    if ex.get("offer").is_none() {
        col = col.push(note(&p, "Using your home PC's internet while you're away needs a newer Hearth Link.", false));
        return col.push(srow(&p, G::Update, "Update Hearth Link", "Hearth Store › Updates › Hearth Link", btn(&p, "Open the Hearth Store", BtnKind::Normal, false, Some(Msg::Store))));
    }
    if !st.ex_error.is_empty() {
        col = col.push(note(&p, st.ex_error.clone(), true));
    }
    let busy = st.ex_busy;
    let offer = &ex["offer"];
    let offer_on = offer.get("on").and_then(Value::as_bool).unwrap_or(false);
    let offer_running = offer.get("running").and_then(Value::as_bool).unwrap_or(false);
    let clients: Vec<String> = offer.get("clients").and_then(Value::as_array).map(|l| l.iter().map(shown).collect()).unwrap_or_default();
    let sub = if !offer_on {
        format!("Off. Your own devices away from home can send their internet through this {pc}, as if they were at home. Only yours: never family or friends")
    } else if !offer_running {
        let e = text_of(offer, "error");
        format!("On, but it isn't in place right now{}. It tries again by itself", if e.is_empty() { String::new() } else { format!(": {e}") })
    } else if clients.is_empty() {
        "On · none of your devices is using it right now".to_string()
    } else {
        format!("On · used now by {}", clients.join(", "))
    };
    col = col.push(srow(&p, G::Wifi, format!("Let my devices use this {pc}'s internet"), sub, switch(&p, offer_on, if busy { None } else { Some(Msg::ExOffer(!offer_on)) })));
    if offer_on && !offer_running {
        col = col.push(srow(&p, G::Info, "Try again now", format!("Puts this {pc}'s part back in place"), btn(&p, if busy { "Trying…" } else { "Try again" }, BtnKind::Normal, false, if busy { None } else { Some(Msg::ExOffer(true)) })));
    }
    if offer_on {
        return col.push(note(&p, format!("This {pc} shares its own internet, so it doesn't use another PC's."), false));
    }
    // Using one of your PCs: on, waiting for it, or back to normal by itself (the fail-safe), with why.
    let u = &ex["use"];
    let peer = text_of(u, "peer");
    let name = { let n = shown(u); if n.is_empty() { "that PC".to_string() } else { n } };
    let stop = |label: &'static str| btn(&p, if busy { "Stopping…" } else { label }, BtnKind::Normal, false, if busy { None } else { Some(Msg::ExUse(None)) });
    if !peer.is_empty() {
        match u.get("state").and_then(Value::as_str).unwrap_or("") {
            "on" => {
                let dns = if u.get("dns").and_then(Value::as_bool) == Some(true) { ", and so do the names it looks up" } else { ". Names are still looked up on the network you're on" };
                let secs = u.get("failsafeSeconds").and_then(Value::as_u64).unwrap_or(20);
                let right: E<'a, Msg> = row![chip(&p, "On".into(), true), stop("Stop")].spacing(10.0).align_y(iced::Center).into();
                col = col.push(srow(&p, G::Globe, format!("Your internet goes through {name}"), format!("Everything this {pc} sends to the internet goes, encrypted, through {name}{dns}. If it stops answering, your own internet comes back by itself within {secs} seconds"), right));
            }
            "fallback" => {
                let reason = text_of(u, "reason");
                let mut why_ = String::new();
                if let Some(c) = reason.chars().next() {
                    why_ = format!("{}{}. ", c.to_uppercase(), &reason[c.len_utf8()..]);
                }
                let err = text_of(u, "error");
                let top = row![
                    glyph(G::Info, p.warn, sz(18.0), 2.0),
                    column![tm("Your internet went back to normal by itself".to_string(), sz(15.0), p.text), t(format!("{why_}Hearth goes back to {name} when it answers again.{}", if err.is_empty() { String::new() } else { format!(" {err}") }), sz(13.0), p.muted)].spacing(3.0).width(Length::Fill),
                    stop("Stop using it"),
                ]
                .spacing(12.0)
                .align_y(iced::Center);
                col = col.push(container(top).padding(Padding { top: 12.0, right: 16.0, bottom: 12.0, left: 16.0 }).width(Length::Fill).style(crate::widgets::surface(p.to_owned(), Pal::mix(p.panel, p.warn, 0.16), p.r(10.0), None)));
            }
            _ => {
                let right: E<'a, Msg> = row![chip(&p, "Waiting".into(), false), stop("Stop")].spacing(10.0).align_y(iced::Center).into();
                col = col.push(srow(&p, G::Globe, format!("Waiting for {name}"), format!("Your internet stays as it is until {name} answers"), right));
            }
        }
    }
    let sharing: Vec<Value> = st.found.as_ref().and_then(|f| f.get("devices")).and_then(Value::as_array).map(|l| l.iter().filter(|d| d.get("offering").and_then(Value::as_bool) == Some(true) && text_of(d, "id") != peer).cloned().collect()).unwrap_or_default();
    for d in &sharing {
        let id = text_of(d, "id");
        col = col.push(srow(&p, G::Display, shown(d), "Shares its internet with your devices", btn(&p, "Use its internet", BtnKind::Primary, false, if busy { None } else { Some(Msg::ExUse(Some(id))) })));
    }
    if peer.is_empty() {
        let (title, sub) = if st.finding {
            ("Looking for your PCs that share their internet…".to_string(), "Asks each of your devices".to_string())
        } else if !sharing.is_empty() {
            ("Your PCs that share their internet".to_string(), "Asks each of your devices again".to_string())
        } else {
            ("None of your PCs shares its internet right now".to_string(), "On the PC at home: Settings › Hearth network › Let my devices use this PC's internet. Then press Look again".to_string())
        };
        col = col.push(srow(&p, G::Pulse, title, sub, btn(&p, if st.finding { "Looking…" } else { "Look again" }, BtnKind::Normal, false, if st.finding { None } else { Some(Msg::ExFind) })));
    }
    col
}

pub fn subscription(st: &State) -> Subscription<Msg> {
    // Only for a few seconds after it was turned on (your devices connect a moment later); nothing at rest.
    if st.settle > 0 {
        return iced::time::every(std::time::Duration::from_secs(2)).map(|_| Msg::Tick);
    }
    // While this PC shares its internet or uses another's: its state every 5 seconds (the fail-safe shows as it happens).
    let ex = st.ex.as_ref();
    let live = ex.and_then(|v| v.get("offer")).and_then(|o| o.get("on")).and_then(Value::as_bool).unwrap_or(false)
        || !ex.and_then(|v| v.get("use")).map(|u| text_of(u, "peer")).unwrap_or_default().is_empty();
    if live {
        iced::time::every(std::time::Duration::from_secs(5)).map(|_| Msg::ExTick)
    } else {
        Subscription::none()
    }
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
    fn what_a_pc_offers_is_only_what_it_said_it_has_on() {
        assert_eq!(offers_of(&json!({"files": true, "remote": null, "homeServer": true})), "Files, Home server");
        assert_eq!(offers_of(&json!({"files": false, "remote": false, "homeServer": false})), "");
        assert_eq!(offers_of(&Value::Null), "");
    }

    #[test]
    fn a_failed_call_says_what_hearth_link_said() {
        let o = run::Output { ok: false, code: 1, out: String::new(), err: "error: The Hearth network isn't set up on this PC yet\n".into() };
        assert_eq!(why(&o, "x"), "The Hearth network isn't set up on this PC yet");
        let o = run::Output { ok: false, code: 1, out: "{\"error\": \"It took too long\"}".into(), err: String::new() };
        assert_eq!(why(&o, "x"), "It took too long");
        let o = run::Output { ok: false, code: 1, out: String::new(), err: String::new() };
        assert_eq!(why(&o, "Hearth Link didn't answer"), "Hearth Link didn't answer");
    }
}
