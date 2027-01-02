//! Update to Brackhorn (the owner's boards 100 to 104 and 106, Jan 1, 2027; 105 is the setup's own screen, ../../install/app): a PC with Hearth OS gets Brackhorn
//! beside it without a USB stick. What it is > is this PC ready > it downloads, also without this window > restart. And after: how it went.
//!
//! Nothing starts by itself. The admin password is asked for once, when the PC is looked at; all that's done as root is hearth-move's (root.rs).

#[path = "../../install/app/src/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../../install/app/src/looks.rs"]
#[allow(dead_code)]
mod looks;
mod root;
mod view;
mod words;

use hearth_ui::app;
use hearth_ui::pad::Button as Pad;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::{event, window, Event, Size, Subscription, Task};
use root::Said;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    Offer,
    /// The password was asked for, or the PC is being looked at.
    Looking,
    Check,
    /// Read more: what doesn't come along.
    Stays,
    SecureBoot,
    /// Something else is in the way.
    Not,
    Getting,
    Ready,
    /// The PC is about to restart.
    Going,
    After,
    /// Something didn't work: why, and again.
    Wrong,
}

pub struct App {
    pub at: At,
    pub v: looks::Vars,
    pub size: Size,
    /// What was found on this PC (root.rs, "look").
    pub pc: Value,
    pub cards: Vec<String>,
    pub after: Value,
    pub progress: Value,
    /// Where the download was when this began to look, and since when.
    pub from: Option<(u64, Instant)>,
    pub why: String,
    /// What to do once the password was given.
    pub then: Option<&'static str>,
    pub root: bool,
    pub focus: usize,
    /// The focus shows when it's moved with keys or a controller.
    pub shown: bool,
    pub open: Vec<String>,
    pub note: String,
    pub sending: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Act(&'static str),
    /// The window is moved by any part of it that isn't a control.
    Drag,
    Root(Said),
    Tick,
    Heard(Event),
    Pad(Pad),
    Size(Size),
    Cards(Vec<String>),
    Open(Vec<String>),
    Sent(String),
}

/// The names of this PC's graphics cards, as lspci says them ("Radeon RX 6750 XT").
fn cards() -> Vec<String> {
    let o = hearth_ui::run::blocking(&hearth_ui::run::args(&["lspci"])).out;
    o.lines().filter(|l| ["VGA", "3D controller", "Display controller"].iter().any(|k| l.contains(k))).filter_map(|l| {
        let n = l.split_once(": ")?.1.split(" (rev").next()?;
        // (the last name in brackets is the one people know: "[Radeon RX 6700 XT / 6750 XT]")
        let inside = n.rfind('[').and_then(|i| n[i + 1..].split(']').next());
        Some(inside.map_or_else(|| n.to_string(), |s| s.split(" / ").next().unwrap_or(s).to_string()))
    }).collect()
}

/// The windows that are open, by their apps' names: what's unsaved in them would be lost.
fn open_windows() -> Vec<String> {
    let o = hearth_ui::run::blocking(&hearth_ui::run::args(&["wlrctl", "toplevel", "list"])).out;
    let mut v: Vec<String> = o.lines().filter_map(|l| l.split_once(": ").map(|x| x.1.trim().to_string())).filter(|n| !n.is_empty() && !n.contains("Update to Brackhorn")).collect();
    v.dedup();
    v
}

fn off<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> + Send {
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    async { rx.await.ok() }
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let light = app::flag("--light");
        let mut a = App {
            at: At::Offer, v: looks::vars(light), size: Size::new(1400.0, 800.0), pc: Value::Null, cards: Vec::new(), after: Value::Null, progress: Value::Null, from: None, why: String::new(), then: None, root: false, focus: 99, shown: false, open: Vec::new(), note: String::new(), sending: false,
        };
        if let Some(s) = app::arg("--show") {
            a.show(&s);
            return (a, Task::none());
        }
        root::open_next_time(false);
        a.after = root::after();
        a.progress = root::progress();
        match a.progress["state"].as_str() {
            Some("getting") => a.at = At::Getting,
            Some("ready") => a.at = At::Ready,
            _ if words::after(&a.after, &[]).is_some() => a.at = At::After,
            _ => {}
        }
        (a, Task::batch([Task::perform(off(cards), |c| Msg::Cards(c.unwrap_or_default())), Task::perform(off(open_windows), |c| Msg::Open(c.unwrap_or_default()))]))
    }

    /// For the pictures (CI): the boards' own example.
    fn show(&mut self, s: &str) {
        self.cards = vec!["Radeon RX 6750 XT".into()];
        self.pc = json!({"secureBoot": s == "secure-boot", "firmware": true, "offer": {"version": "1.0", "size": 4_400_000_000u64}, "parts": {"cpu": "AMD Ryzen 7 5700 8-Core Processor", "cards": [{"vendor": "1002", "known": true}], "sound": true, "network": true},
            "look": {"disk": "/dev/nvme0n1", "free": 310_000_000_000u64, "take": 37_000_000_000u64, "stops": [], "stays": [{"kind": "no", "title": "2 packages you added (.deb)", "text": "htop, vlc"}, {"kind": "mid", "title": "6 apps from the Store", "text": "Get them again: Bottles, OBS, Hearth Forge, Hearth Notes, Hearth Retro, Hearth Studio. Their settings are there."}]}});
        self.open = vec!["Trainz".into(), "Files".into()];
        self.at = match s {
            "looking" => At::Looking,
            "check" => At::Check,
            "stays" => At::Stays,
            "secure-boot" => At::SecureBoot,
            "not" => {
                self.pc["look"]["stops"] = json!(["There isn't enough room: 12 GB more has to be free on it."]);
                At::Not
            }
            "getting" => {
                self.progress = json!({"state": "getting", "done": 2_800_000_000u64, "all": 4_400_000_000u64});
                self.from = Instant::now().checked_sub(Duration::from_secs(420)).map(|t| (0, t));
                At::Getting
            }
            "ready" => At::Ready,
            "going" => At::Going,
            "after" => {
                self.after = json!({"state": "beside", "up": false, "result": {"ok": true}});
                At::After
            }
            "after-failed" => {
                self.after = json!({"state": "new", "result": {"ok": false, "why": "the download isn't what it should be: it was damaged or changed"}});
                At::After
            }
            "after-there" => {
                self.after = json!({"state": "beside", "up": true, "result": {"ok": true}});
                At::After
            }
            "wrong" => {
                self.why = "The connection isn't secure: on a hotel's Wi-Fi, sign in to it in a browser first.".into();
                At::Wrong
            }
            _ => At::Offer,
        };
        self.focus = 99;
    }

    fn go(&mut self, at: At) {
        (self.at, self.focus, self.note) = (at, 99, String::new());
    }

    /// The page for what was found.
    fn found(&mut self) {
        let at = if self.pc["asked"]["state"] == "beside" && words::after(&json!({"state": "beside", "up": self.after["up"]}), &[]).is_some() {
            self.after = json!({"state": "beside", "up": self.after["up"].as_bool().unwrap_or(true), "result": {"ok": true}});
            At::After
        } else if self.pc["getting"] == true {
            At::Getting
        } else if self.pc["secureBoot"] == true {
            At::SecureBoot
        } else if !words::stops(&self.pc).is_empty() {
            At::Not
        } else if self.pc["have"] == true {
            At::Ready
        } else {
            At::Check
        };
        self.go(at);
    }

    /// As root, now, or as soon as the password was given.
    fn root(&mut self, what: &'static str) -> Task<Msg> {
        if self.root && root::ask(what) {
            return Task::none();
        }
        self.then = Some(what);
        Task::run(root::start(), Msg::Root)
    }

    fn act(&mut self, what: &str) -> Task<Msg> {
        match what {
            "check" | "again" => {
                self.go(At::Looking);
                return self.root("look");
            }
            "close" => {
                if self.at == At::Getting {
                    root::wait_for_it();
                }
                return iced::exit();
            }
            "more" => self.go(At::Stays),
            "back" => self.go(At::Check),
            "download" => {
                self.go(At::Getting);
                (self.progress, self.from) = (json!({"state": "getting", "done": 0, "all": 0}), None);
                return self.root("download");
            }
            "stop" => return self.root("stop"),
            "restart" => {
                root::open_next_time(true);
                self.go(At::Going);
                return self.root("restart");
            }
            "settings" => {
                root::open_next_time(true);
                return self.root("settings");
            }
            "once" if self.after["state"] == "beside" => {
                root::open_next_time(true);
                self.go(At::Going);
                return self.root("once");
            }
            // it never got onto the drive: the PC is looked at again, and it goes on from what's there
            "once" => {
                self.after = Value::Null;
                return self.act("check");
            }
            "takeoff" => {
                let what = if self.after["state"] == "beside" || self.after["state"] == "stopped" { "takeoff" } else { "forget" };
                self.note = "Taking it off…".into();
                return self.root(what);
            }
            "log" if !self.sending => {
                (self.sending, self.note) = (true, "Sending the log…".into());
                if self.after["state"] == "beside" {
                    return self.root("log");
                }
                return Task::perform(off(|| hearth_ui::run::blocking(&hearth_ui::run::args(&["hearth-send-logs", "Update to Brackhorn stopped"])).out), |o| Msg::Sent(o.unwrap_or_default()));
            }
            _ => {}
        }
        Task::none()
    }

    fn heard(&mut self, v: Value) -> Task<Msg> {
        let what = v["re"].as_str().unwrap_or("").to_string();
        if !self.root {
            // it starts with a look, which is its sign that the password was right
            self.root = true;
            let then = self.then.take();
            if let Some(t) = then.filter(|t| *t != "look") {
                root::ask(t);
                self.pc = v;
                return Task::none();
            }
        }
        if let Some(e) = v["error"].as_str() {
            let mut c = e.chars();
            let said = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + ".";
            if what == "log" {
                (self.sending, self.note) = (false, said);
            } else {
                root::open_next_time(false);
                self.why = said;
                self.go(At::Wrong);
            }
            return Task::none();
        }
        match what.as_str() {
            "look" => {
                self.pc = v;
                self.found();
            }
            "stop" => self.go(At::Check),
            "takeoff" | "forget" => {
                self.after = Value::Null;
                self.go(At::Offer);
                self.note = "It’s off this PC.".into();
            }
            "log" => (self.sending, self.note) = (false, format!("Sent. Its code is {}.", v["code"].as_str().unwrap_or("?"))),
            _ => {}
        }
        Task::none()
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Act(w) => {
            a.shown = false;
            return a.act(w);
        }
        Msg::Drag => return window::latest().and_then(window::drag),
        Msg::Root(Said::Line(v)) => return a.heard(v),
        Msg::Root(Said::Gone) => {
            let asked = std::mem::take(&mut a.then).is_some() && !a.root;
            a.root = false;
            if asked || a.at == At::Looking {
                root::open_next_time(false);
                a.why = "The admin password wasn’t given, so nothing was looked at or changed.".into();
                a.go(At::Wrong);
            }
        }
        Msg::Tick => {
            a.progress = root::progress();
            let done = a.progress["done"].as_u64().unwrap_or(0);
            match a.progress["state"].as_str() {
                Some("getting") if a.from.is_none() && done > 0 => a.from = Some((done, Instant::now())),
                Some("ready") => a.go(At::Ready),
                Some("failed") => {
                    a.why = a.progress["why"].as_str().map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + "." }).unwrap_or_default();
                    a.go(At::Wrong);
                }
                _ => {}
            }
        }
        Msg::Cards(c) => a.cards = c,
        Msg::Open(o) => a.open = o,
        Msg::Size(s) => a.size = s,
        Msg::Sent(o) => {
            let code = o.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-')).find(|w| w.len() == 12 && w.matches('-').count() == 2).map(str::to_string);
            (a.sending, a.note) = (false, code.map_or("The log couldn’t be sent. Is the internet on?".into(), |c| format!("Sent. Its code is {c}.")));
        }
        Msg::Heard(Event::Keyboard(KEvent::KeyPressed { key, modifiers, .. })) => match key {
            Key::Named(Named::Tab) => step(a, if modifiers.shift() { -1 } else { 1 }),
            Key::Named(Named::ArrowRight | Named::ArrowDown) => step(a, 1),
            Key::Named(Named::ArrowLeft | Named::ArrowUp) => step(a, -1),
            Key::Named(Named::Enter | Named::Space) => return press(a),
            Key::Named(Named::Escape) => return leave(a),
            _ => {}
        },
        Msg::Heard(Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size))) => a.size = size,
        Msg::Heard(_) => {}
        Msg::Pad(p) => match p {
            Pad::Right | Pad::Down | Pad::Rb => step(a, 1),
            Pad::Left | Pad::Up | Pad::Lb => step(a, -1),
            Pad::A => return press(a),
            Pad::B => return leave(a),
            _ => {}
        },
    }
    Task::none()
}

/// The controls of this page, in order; the main one is the last.
pub fn controls(a: &App) -> Vec<&'static str> {
    match a.at {
        At::Offer => vec!["close", "check"],
        At::Looking | At::Going => vec![],
        At::Check => if words::stays(&a.pc).is_empty() { vec!["close", "download"] } else { vec!["more", "close", "download"] },
        At::Stays => vec!["back"],
        At::SecureBoot => if a.pc["firmware"] == true { vec!["close", "again", "settings"] } else { vec!["close", "again"] },
        At::Not => vec!["close", "again"],
        At::Getting => vec!["stop", "close"],
        At::Ready => vec!["close", "restart"],
        At::After => vec!["log", "takeoff", "once"],
        At::Wrong => vec!["close", "again"],
    }
}

/// Which one has the focus: the main one until it's moved.
pub fn now(a: &App) -> Option<&'static str> {
    let c = controls(a);
    c.get(a.focus.min(c.len().saturating_sub(1))).copied()
}
fn step(a: &mut App, by: i32) {
    let n = controls(a).len() as i32;
    if n > 0 {
        let at = (a.focus as i32).min(n - 1);
        // (the first press only shows where it is)
        a.focus = if a.shown { (at + by).rem_euclid(n) } else { at } as usize;
        a.shown = true;
    }
}
fn press(a: &mut App) -> Task<Msg> {
    a.shown = true;
    now(a).map_or(Task::none(), |w| a.act(w))
}
fn leave(a: &mut App) -> Task<Msg> {
    match a.at {
        At::Stays => a.act("back"),
        At::Going => Task::none(),
        _ => a.act("close"),
    }
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut v = vec![event::listen().map(Msg::Heard), Subscription::run(hearth_ui::pad::presses).map(Msg::Pad)];
    if a.at == At::Getting && app::arg("--show").is_none() {
        v.push(iced::time::every(Duration::from_millis(700)).map(|_| Msg::Tick));
    }
    Subscription::batch(v)
}

fn main() -> iced::Result {
    if app::handle_cli("brackhorn-update", "Update to Brackhorn: this PC gets Brackhorn beside Hearth OS, without a USB stick.\n  --show PAGE  open on a page with an example (pictures); --light with it") {
        return Ok(());
    }
    if app::flag("--wait") {
        root::waiting();
        return Ok(());
    }
    // (after the setup: only when there's something to say)
    if app::flag("--after") && words::after(&root::after(), &[]).is_none() && !root::progress().is_object() && root::after().is_object() {
        root::open_next_time(false);
        return Ok(());
    }
    let w = app::window("brackhorn-update", (1400.0, 800.0), (640.0, 480.0));
    iced::application(App::new, update, view::view)
        .title("Update to Brackhorn")
        .subscription(subscription)
        .theme(|a: &App| iced::Theme::custom("Brackhorn", iced::theme::Palette { background: a.v.bg2, text: a.v.text, primary: a.v.accent, success: a.v.ok, warning: a.v.warm, danger: a.v.danger }))
        .window(w)
        .font(&include_bytes!("../../install/app/assets/barlow-400.ttf")[..])
        .font(&include_bytes!("../../install/app/assets/barlow-500.ttf")[..])
        .font(&include_bytes!("../../install/app/assets/barlow-600.ttf")[..])
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [&str; 13] = ["offer", "looking", "check", "stays", "secure-boot", "not", "getting", "ready", "going", "after", "after-failed", "after-there", "wrong"];

    fn app(s: &str) -> App {
        let mut a = App::new().0;
        a.show(s);
        a
    }

    #[test]
    fn every_page_is_drawn_at_every_size() {
        for s in PAGES {
            let mut a = app(s);
            for (w, h) in [(1400.0, 800.0), (1280.0, 760.0), (960.0, 540.0), (640.0, 480.0), (2560.0, 1440.0)] {
                a.size = Size::new(w, h);
                let _ = view::view(&a);
            }
        }
    }

    #[test]
    fn every_page_has_a_way_on_with_a_controller_alone() {
        for s in PAGES {
            let a = app(s);
            if !matches!(a.at, At::Looking | At::Going) {
                assert!(now(&a).is_some(), "{s}");
            }
        }
        let mut a = app("check");
        assert_eq!(now(&a), Some("download"));
        let _ = update(&mut a, Msg::Pad(Pad::Right));
        assert_eq!(now(&a), Some("download"), "the first press shows where it is");
        let _ = update(&mut a, Msg::Pad(Pad::Right));
        assert_eq!(now(&a), Some("more"));
        let _ = update(&mut a, Msg::Pad(Pad::A));
        assert_eq!(a.at, At::Stays);
        let _ = update(&mut a, Msg::Pad(Pad::B));
        assert_eq!(a.at, At::Check);
    }

    #[test]
    fn what_was_found_opens_its_page() {
        let mut a = app("check");
        a.root = true;
        let mut look = a.pc.clone();
        look["re"] = "look".into();
        for (k, v, at) in [("secureBoot", json!(true), At::SecureBoot), ("have", json!(true), At::Ready), ("offer", Value::Null, At::Not), ("getting", json!(true), At::Getting)] {
            let mut l = look.clone();
            l[k] = v;
            let _ = update(&mut a, Msg::Root(Said::Line(l)));
            assert_eq!(a.at, at, "{k}");
        }
        let _ = update(&mut a, Msg::Root(Said::Line(json!({"re": "restart", "error": "the start-up partition is full"}))));
        assert_eq!((a.at, a.why.as_str()), (At::Wrong, "The start-up partition is full."));
    }

    #[test]
    fn without_the_password_it_says_so() {
        let mut a = app("looking");
        a.then = Some("look");
        let _ = update(&mut a, Msg::Root(Said::Gone));
        assert_eq!(a.at, At::Wrong);
    }
}
