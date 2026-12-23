//! Install Hearth OS: the approved installer (ui/installer.html) on the from-scratch system's USB stick, in the order it
//! has there: Welcome (the look) > Internet (optional) > the drive > erase it? > you > time zone (and keyboard) > a last
//! look > installing > done. What's different, and why: the drive screen also offers a drive's free space, next to
//! what's on it (the owner's brief for this system); erasing is asked for with two presses on the same button instead
//! of holding it (a controller's presses are read without how long they last).
//!
//! Mouse, touch, keyboard and controller: every control is a stop (hearth_ui::keynav); a text field opens the keyboard
//! on the screen from a controller (A) or with its button.

mod pc;

use hearth_ui::app::{self, win};
use hearth_ui::keynav;
use hearth_ui::pad::Button as Pad;
use hearth_ui::ui::{self, btn, gap, glyph, t, tb, tm, ts, Kind, G};
use hearth_ui::Pal;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::{column, container, mouse_area, operation, row, scrollable, text_input, Column, Row};
use iced::{Color, Element, Length, Padding, Subscription, Task};
use pc::{Net, Step, Wifi};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
enum At {
    Welcome,
    Internet,
    Drive,
    Erase,
    You,
    Time,
    Review,
    Installing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum F {
    Full,
    User,
    Host,
    Pw,
    Pw2,
    Wifi,
}
const FIELDS: [(F, &str); 6] = [(F::Full, "full"), (F::User, "user"), (F::Host, "host"), (F::Pw, "pw"), (F::Pw2, "pw2"), (F::Wifi, "wifi")];

#[derive(Debug, Clone)]
enum Msg {
    Theme,
    Go(At),
    Look(String),
    Mode(&'static str),
    Drives(Option<Result<Value, String>>),
    Pick(usize, bool),
    Erase,
    Nets(Option<Wifi>),
    Join(Net),
    Joined(Option<Result<(), String>>),
    Set(F, String),
    NoPassword,
    Ask,
    Zone(String),
    Guess(Option<Option<String>>),
    AllZones,
    Region(String),
    Layout(&'static str),
    Install,
    Step(Step),
    Restart(bool),
    Again,
    Osk(Option<F>),
    Type(char),
    Rub,
    Shift,
    Symbols,
    Key(KEvent),
    Pad(Pad),
    Tick,
}

const LAYOUTS: [(&str, &str); 14] = [
    ("us", "US"), ("gb", "UK"), ("de", "German"), ("fr", "French"), ("es", "Spanish"), ("latam", "Latin American"), ("it", "Italian"), ("pt", "Portuguese"), ("br", "Brazilian"), ("se", "Swedish"), ("no", "Norwegian"), ("dk", "Danish"), ("pl", "Polish"), ("jp", "Japanese"),
];
const QUICK: [(&str, &str); 9] = [
    ("America/New_York", "Eastern"), ("America/Chicago", "Central"), ("America/Denver", "Mountain"), ("America/Los_Angeles", "Pacific"), ("Europe/London", "UK"), ("Europe/Berlin", "Central Europe"), ("Asia/Kolkata", "India"), ("Asia/Tokyo", "Japan"), ("Australia/Sydney", "Sydney"),
];
const RESERVED: &str = " root bin daemon adm lp sync shutdown halt mail operator games ftp nobody liveuser admin system systemd dbus polkitd sddm gdm wheel users audio video input render kvm tty disk dialout plugdev sudo utmp sys cdrom sshd nogroup kmem mem floppy tape messagebus hearth ";

struct App {
    p: Pal,
    at: At,
    nav: Option<usize>,
    looks: Vec<(String, String)>,
    look: Option<String>,
    mode: Option<&'static str>,
    drives: Option<Result<Value, String>>,
    /// The drive picked, and whether its free space is used (else the whole drive).
    pick: Option<(usize, bool)>,
    sure: bool,
    wifi: Option<Wifi>,
    joining: Option<Net>,
    busy: bool,
    said: String,
    full: String,
    user: String,
    host: String,
    pw: String,
    pw2: String,
    wifi_pw: String,
    user_own: bool,
    host_own: bool,
    none: bool,
    ask: bool,
    zones: Vec<String>,
    zone: String,
    found: bool,
    all: bool,
    region: String,
    layout: &'static str,
    pct: f32,
    stage: String,
    text: String,
    error: String,
    pads: Vec<String>,
    osk: Option<F>,
    shift: bool,
    symbols: bool,
}

/// The look picked here, for the screens themselves (hearth-ui reads it) and for the plan.
fn look_file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("hearth-install-look.json")
}

fn gb(v: &Value) -> String {
    let b = v.as_f64().unwrap_or(0.0) / 1e9;
    if b >= 1000.0 { format!("{:.1} TB", b / 1000.0) } else { format!("{b:.0} GB") }
}

fn user_from(full: &str) -> String {
    let w: String = full.split_whitespace().next().unwrap_or("").to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
    let u: String = w.trim_start_matches(|c: char| !c.is_ascii_lowercase() && c != '_').chars().take(32).collect();
    if RESERVED.contains(&format!(" {u} ")) && !u.is_empty() { u + "1" } else { u }
}

impl App {
    fn new() -> (App, Task<Msg>) {
        std::env::set_var("HEARTH_DESKTOP_JSON", look_file());
        let _ = std::fs::remove_file(look_file());
        hearth_ui::theme::set_default_look("hearth");
        let looks = hearth_ui::theme::palette_map().iter().filter(|(k, v)| ["hearth", "steam", "gaming", "zen", "glass", "synthwave", "cabin", "console"].contains(&k.as_str()) && v.is_object()).map(|(k, v)| (k.clone(), v["label"].as_str().unwrap_or(k).to_string())).collect();
        let mut a = App {
            p: hearth_ui::theme::load(), at: At::Welcome, nav: None, looks, look: None, mode: None, drives: None, pick: None, sure: false, wifi: None, joining: None, busy: false,
            said: String::new(), full: String::new(), user: String::new(), host: String::new(), pw: String::new(), pw2: String::new(), wifi_pw: String::new(), user_own: false, host_own: false,
            none: false, ask: true, zones: pc::zones(), zone: "America/Chicago".into(), found: false, all: false, region: "America".into(), layout: "us", pct: 0.0, stage: String::new(),
            text: String::new(), error: String::new(), pads: pc::pads(), osk: None, shift: false, symbols: false,
        };
        // Pictures (CI): --show SCREEN with something filled in.
        if let Some(s) = app::arg("--show") {
            a.show(&s);
        }
        (a, Task::batch([Task::perform(pc::beside(pc::drives), Msg::Drives), Task::perform(pc::beside(pc::wifi), Msg::Nets)]))
    }

    fn show(&mut self, s: &str) {
        self.pick = Some((0, s == "erase-free"));
        self.full = "Sam Smith".into();
        self.user = "sam".into();
        self.host = "sam-hearth".into();
        (self.pw, self.pw2) = ("••••••".into(), "••••••".into());
        self.at = match s {
            "internet" => At::Internet,
            "drive" => At::Drive,
            "erase" | "erase-free" => At::Erase,
            "you" => At::You,
            "keyboard" => {
                self.osk = Some(F::Full);
                self.nav = Some(4);
                At::You
            }
            "time" => At::Time,
            "review" => At::Review,
            "installing" => {
                (self.pct, self.stage, self.text) = (42.0, "download".into(), "Copying Hearth OS".into());
                At::Installing
            }
            "done" => At::Done,
            "failed" => {
                self.error = "That drive isn't the one you picked any more (was something plugged in or taken out?). Nothing was changed: pick it again.".into();
                At::Failed
            }
            _ => At::Welcome,
        };
    }

    fn list(&self) -> Vec<Value> {
        // The stick Hearth is running from is never offered.
        self.drives.as_ref().and_then(|d| d.as_ref().ok()).and_then(|d| d["disks"].as_array()).map(|v| v.iter().filter(|d| d["live"] != true).cloned().collect()).unwrap_or_default()
    }
    fn drive(&self) -> Option<(Value, bool)> {
        let (i, free) = self.pick?;
        Some((self.list().get(i)?.clone(), free))
    }
    fn field(&self, f: F) -> &String {
        match f {
            F::Full => &self.full,
            F::User => &self.user,
            F::Host => &self.host,
            F::Pw => &self.pw,
            F::Pw2 => &self.pw2,
            F::Wifi => &self.wifi_pw,
        }
    }

    /// What's wrong with a field, or nothing.
    fn wrong(&self, f: F) -> Option<String> {
        let word = |s: &str, more: &str| s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || more.contains(c));
        match f {
            F::Full if self.full.trim().is_empty() => Some("Type your name".into()),
            F::User if self.user.len() > 32 || !word(&self.user, "_-") || !self.user.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') => Some("Small letters, numbers, - and _, starting with a letter".into()),
            F::User if RESERVED.contains(&format!(" {} ", self.user)) => Some(format!("\"{}\" is used by the system: pick another", self.user)),
            F::Host if self.host.is_empty() || self.host.len() > 63 || !word(&self.host, "-") || self.host.starts_with('-') || self.host.ends_with('-') => Some("Letters, numbers and -".into()),
            F::Pw if !self.none && self.pw.is_empty() => Some("Choose a password (or No password below)".into()),
            F::Pw2 if !self.none && self.pw != self.pw2 => Some("The passwords don't match".into()),
            _ => None,
        }
    }
    fn you_ok(&self) -> bool {
        [F::Full, F::User, F::Host, F::Pw, F::Pw2].iter().all(|f| self.wrong(*f).is_none())
    }

    fn set(&mut self, f: F, v: String) {
        match f {
            F::Full => {
                self.full = v;
                if !self.user_own {
                    self.user = user_from(&self.full);
                }
            }
            F::User => (self.user, self.user_own) = (v, true),
            F::Host => (self.host, self.host_own) = (v, true),
            F::Pw => self.pw = v,
            F::Pw2 => self.pw2 = v,
            F::Wifi => self.wifi_pw = v,
        }
        if !self.host_own {
            self.host = format!("{}-hearth", self.user.replace('_', "-").trim_matches('-')).trim_matches('-').to_string();
        }
    }

    fn plan(&self) -> Option<Value> {
        let (d, free) = self.drive()?;
        let mut user = json!({"name": self.user, "full": self.full.trim()});
        if self.none {
            user["nopassword"] = true.into();
        } else {
            user["password"] = self.pw.clone().into();
        }
        let mut look = json!({});
        if let Some(l) = &self.look {
            look["name"] = l.clone().into();
        }
        if let Some(m) = self.mode {
            look["mode"] = m.into();
        }
        Some(json!({"mode": if free { "beside" } else { "whole" }, "disk": d["dev"], "id": d["id"], "user": user, "hostname": self.host, "timezone": self.zone, "keyboard": {"layout": self.layout}, "signin": if self.ask { "start" } else { "auto" }, "look": look}))
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Go(at) => {
            a.at = at;
            a.sure = false;
            a.osk = None;
            a.joining = None;
            a.said.clear();
            a.nav = a.nav.map(|_| 0);
            if at == At::Drive {
                a.drives = None;
                return Task::perform(pc::beside(pc::drives), Msg::Drives);
            }
            if at == At::Time && !a.found {
                return Task::perform(pc::beside(pc::where_am_i), Msg::Guess);
            }
        }
        Msg::Look(_) | Msg::Mode(_) => {
            match m {
                Msg::Look(l) => a.look = Some(l),
                Msg::Mode(m) => a.mode = Some(m),
                _ => {}
            }
            let _ = std::fs::write(look_file(), json!({"look": a.look.as_deref().unwrap_or("hearth"), "mode": if a.mode == Some("light") { "light" } else { "dark" }}).to_string());
            a.p = hearth_ui::theme::load();
        }
        Msg::Drives(d) => {
            a.drives = Some(d.unwrap_or_else(|| Err("The drives in this PC couldn't be read.".into())));
        }
        Msg::Pick(i, free) => {
            a.pick = Some((i, free));
            return update(a, Msg::Go(At::Erase));
        }
        Msg::Erase => {
            if !a.sure && a.pick.is_some_and(|p| !p.1) {
                a.sure = true;
                return Task::none();
            }
            return update(a, Msg::Go(At::You));
        }
        Msg::Nets(w) => {
            a.wifi = Some(w.unwrap_or(Wifi::None));
            a.busy = false;
        }
        Msg::Join(n) => {
            if n.locked && a.joining.as_ref() != Some(&n) {
                a.wifi_pw.clear();
                a.joining = Some(n);
                a.said.clear();
                return operation::focus("wifi");
            }
            let pw = n.locked.then(|| a.wifi_pw.clone());
            a.busy = true;
            a.said = format!("Joining {}…", n.name);
            return Task::perform(pc::beside(move || pc::join(n.name, pw)), Msg::Joined);
        }
        Msg::Joined(r) => {
            a.busy = false;
            match r {
                Some(Ok(())) => {
                    a.joining = None;
                    a.osk = None;
                    a.said.clear();
                    return Task::perform(pc::beside(pc::wifi), Msg::Nets);
                }
                Some(Err(e)) => a.said = e,
                None => a.said = "Wi-Fi couldn't be used.".into(),
            }
        }
        Msg::Set(f, v) => a.set(f, v),
        Msg::NoPassword => a.none = !a.none,
        Msg::Ask => a.ask = !a.ask,
        Msg::Zone(z) => {
            a.zone = z;
            a.found = false;
        }
        Msg::Guess(z) => {
            if let Some(Some(z)) = z {
                a.region = z.split('/').next().unwrap_or("").into();
                a.zone = z;
                a.found = true;
            }
        }
        Msg::AllZones => a.all = !a.all,
        Msg::Region(r) => a.region = r,
        Msg::Layout(l) => a.layout = l,
        Msg::Install => {
            // Only once, and only from the last screen.
            if a.at != At::Review || !a.you_ok() {
                return Task::none();
            }
            let Some(plan) = a.plan() else { return update(a, Msg::Go(At::Drive)) };
            (a.at, a.pct, a.stage, a.text) = (At::Installing, 0.0, "disk".into(), "Starting".into());
            return Task::run(pc::install(plan), Msg::Step);
        }
        Msg::Step(Step::At(pct, stage, text)) => (a.pct, a.stage, a.text) = (pct, stage, text),
        Msg::Step(Step::Done) => {
            (a.at, a.nav) = (At::Done, a.nav.map(|_| 0));
            (a.pw, a.pw2) = (String::new(), String::new());
        }
        Msg::Step(Step::Failed(e)) => {
            let mut e = e;
            if let Some(c) = e.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            (a.at, a.error, a.nav) = (At::Failed, e, a.nav.map(|_| 0));
        }
        Msg::Restart(off) => return Task::future(async move { pc::beside(move || pc::restart(off)).await }).discard(),
        Msg::Again => {
            a.pick = None;
            return update(a, Msg::Go(At::Drive));
        }
        Msg::Osk(f) => {
            a.osk = f;
            a.nav = a.nav.map(|_| 0);
        }
        Msg::Type(c) => {
            if let Some(f) = a.osk {
                let mut v = a.field(f).clone();
                v.push(c);
                a.set(f, v);
                a.shift = false;
            }
        }
        Msg::Rub => {
            if let Some(f) = a.osk {
                let mut v = a.field(f).clone();
                v.pop();
                a.set(f, v);
            }
        }
        Msg::Shift => a.shift = !a.shift,
        Msg::Symbols => a.symbols = !a.symbols,
        Msg::Tick => a.pads = pc::pads(),
        Msg::Pad(b) => {
            return match b {
                Pad::A => press(a, true),
                Pad::B => back(a),
                Pad::Down | Pad::Right => step(a, 1),
                Pad::Up | Pad::Left => step(a, -1),
                Pad::X if a.osk.is_some() => update(a, Msg::Rub),
                _ => Task::none(),
            }
        }
        Msg::Key(KEvent::KeyPressed { key: Key::Named(k), modifiers, .. }) => {
            return match k {
                Named::Tab => step(a, if modifiers.shift() { -1 } else { 1 }),
                Named::ArrowDown => step(a, 1),
                Named::ArrowUp => step(a, -1),
                Named::Enter => press(a, false),
                Named::Escape => back(a),
                _ => Task::none(),
            }
        }
        Msg::Key(_) => {}
    }
    Task::none()
}

fn step(a: &mut App, by: i32) -> Task<Msg> {
    a.nav = keynav::next(a.nav, by);
    // the view that's built next has the ring; the panel follows it
    let follow = match keynav::in_group() {
        Some((g, y)) if !g.is_empty() => operation::snap_to(g, scrollable::RelativeOffset { x: 0.0, y }),
        _ => Task::none(),
    };
    // a text field that's left lets go of the keyboard: Enter is for the ring's control from here on
    Task::batch([operation::focus("none"), follow])
}

fn press(a: &mut App, pad: bool) -> Task<Msg> {
    if a.nav.is_none() {
        a.nav = Some(0);
        return Task::none();
    }
    if let Some(id) = keynav::input() {
        let f = FIELDS.iter().find(|f| f.1 == id).map(|f| f.0);
        return if pad { update(a, Msg::Osk(f)) } else { operation::focus(id) };
    }
    keynav::press::<Msg>().map(|m| update(a, m)).unwrap_or_else(Task::none)
}

fn before(at: At) -> Option<At> {
    Some(match at {
        At::Internet => At::Welcome,
        At::Drive => At::Internet,
        At::Erase => At::Drive,
        At::You => At::Drive,
        At::Time => At::You,
        At::Review => At::Time,
        _ => return None,
    })
}

fn back(a: &mut App) -> Task<Msg> {
    if a.osk.is_some() {
        return update(a, Msg::Osk(None));
    }
    if a.joining.take().is_some() {
        return Task::none();
    }
    before(a.at).map(|b| update(a, Msg::Go(b))).unwrap_or_else(Task::none)
}

// ------------------------------------------------------------------ drawing

type E<'a> = Element<'a, Msg>;

fn b<'a>(p: &Pal, label: impl Into<String>, kind: Kind, on: Option<Msg>) -> E<'a> {
    keynav::stop(btn(p, label.into(), kind, false, on.clone()), on, p.r(6.0))
}

/// A row that can be pressed, with its icon, title and second line.
fn pressable<'a>(p: &Pal, on: bool, g: G, title: String, sub: String, right: String, m: Option<Msg>) -> E<'a> {
    let inner = row![glyph(g, p.accent, 22.0, 2.0), column![tm(title, 15.0, p.text), t(sub, 12.5, p.muted)].spacing(2).width(Length::Fill), t(right, 13.0, p.muted)].spacing(14).align_y(iced::Center);
    let c = container(inner).padding([11, 16]).width(Length::Fill).style(ui::surface(*p, if on { Pal::mix(p.panel, p.accent, 0.22) } else { p.panel }, p.r(10.0), Some((if on { p.accent } else { p.line }, 1.0))));
    let e: E = match &m {
        Some(x) => mouse_area(c).on_press(x.clone()).interaction(iced::mouse::Interaction::Pointer).into(),
        None => c.into(),
    };
    keynav::stop(e, m, p.r(10.0))
}

fn chip<'a>(p: &Pal, label: String, on: bool, m: Msg) -> E<'a> {
    let c = container(tm(label, 13.0, if on { p.ink } else { p.text })).padding([7, 14]).style(ui::surface(*p, if on { p.accent } else { p.panel }, 16.0, Some((p.line, 1.0))));
    keynav::stop(mouse_area(c).on_press(m.clone()).interaction(iced::mouse::Interaction::Pointer).into(), Some(m), 16.0)
}

fn wrap<'a>(v: Vec<E<'a>>) -> E<'a> {
    Row::with_children(v).spacing(8).wrap().vertical_spacing(8).into()
}

fn scroll<'a>(id: &'static str, inner: impl Into<E<'a>>) -> E<'a> {
    scrollable(container(inner).padding(Padding { top: 4.0, right: 14.0, bottom: 8.0, left: 4.0 }).width(Length::Fill)).id(id).height(Length::Fill).into()
}

fn head<'a>(p: &Pal, title: String, lead: String) -> E<'a> {
    column![tb(title, 34.0, p.text), t(lead, 15.0, p.muted)].spacing(8).into()
}

fn acts<'a>(v: Vec<E<'a>>) -> E<'a> {
    container(Row::with_children(v).spacing(12).align_y(iced::Center)).align_right(Length::Fill).into()
}

fn input<'a>(a: &'a App, f: F, label: &'a str, hint: &'a str) -> E<'a> {
    let p = &a.p;
    let id = FIELDS.iter().find(|x| x.0 == f).unwrap().1;
    let wrong = a.wrong(f).filter(|_| !a.field(f).is_empty() || (f == F::Pw2 && !a.pw.is_empty()));
    let e = text_input("", a.field(f)).id(id).secure(matches!(f, F::Pw | F::Pw2 | F::Wifi)).size(16).padding(12).style(ui::field_style(*p)).on_input(move |v| Msg::Set(f, v)).on_submit(if f == F::Wifi { a.joining.clone().map(Msg::Join).unwrap_or(Msg::Tick) } else { Msg::Tick });
    let keys = b(p, "Keyboard", Kind::Normal, Some(Msg::Osk(Some(f))));
    let line = match wrong {
        Some(w) => t(w, 12.5, p.danger),
        None => t(hint, 12.5, p.muted),
    };
    column![tm(label, 13.0, p.muted), row![keynav::stop_input(e.into(), id, p.r(6.0)), keys].spacing(6).align_y(iced::Center), line].spacing(5).width(Length::Fill).into()
}

fn switch<'a>(p: &Pal, on: bool, title: &str, sub: &str, m: Msg) -> E<'a> {
    pressable(p, on, if on { G::Check } else { G::Close }, title.into(), sub.into(), if on { "On".into() } else { "Off".into() }, Some(m))
}

fn welcome<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let looks = a.looks.iter().map(|(id, name)| chip(p, name.clone(), a.look.as_deref().unwrap_or("hearth") == id, Msg::Look(id.clone()))).collect();
    let modes = [("dark", "Dark"), ("light", "Light"), ("auto", "Light by day")].into_iter().map(|(m, n)| chip(p, n.into(), a.mode.unwrap_or("dark") == m, Msg::Mode(m))).collect();
    let pads = if a.pads.is_empty() { "No controller connected: plug one in any time, or use a mouse, a keyboard or the touchscreen.".to_string() } else { format!("{} · connected", a.pads.join(", ")) };
    let go = b(p, "Let's go", Kind::Primary, Some(Msg::Go(At::Internet)));
    let off = b(p, "Turn off", Kind::Normal, Some(Msg::Restart(true)));
    let left = column![
        ts("HEARTH OS INSTALLER", 13.0, p.accent), tb("Your PC,\nready to play.", 52.0, p.text),
        t("Steam Game Mode on the couch, Mantel on the desk. A few minutes, and everything is on this USB stick.", 16.0, p.muted),
        gap(1.0, 10.0), row![glyph(G::Pad, p.accent, 22.0, 2.0), t(pads, 13.5, p.muted)].spacing(12).align_y(iced::Center),
        gap(1.0, 6.0), tm("Pick a look. Your desktop starts in it; change it any time in Settings.", 13.0, p.muted), wrap(looks), wrap(modes), gap(1.0, 14.0), row![go, off].spacing(12),
    ].spacing(12).max_width(640);
    row![container(scroll("page", left)).width(Length::Fill).height(Length::Fill), container(glyph(G::Flame, p.accent, 240.0, 1.2)).center(Length::Fixed(300.0)).height(Length::Fill)].into()
}

fn internet<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let mut c = Column::new().spacing(8);
    let mut online = false;
    match &a.wifi {
        None => c = c.push(t("Looking for Wi-Fi…", 15.0, p.muted)),
        Some(Wifi::None) => c = c.push(pressable(p, false, G::Link, "No Wi-Fi on this PC".into(), "A network cable works if you want the internet. You don't need it: everything to install Hearth OS is on this USB stick.".into(), String::new(), None)),
        Some(Wifi::Nets(v)) => {
            for n in v {
                online |= n.here;
                let open = a.joining.as_ref() == Some(n);
                let sub = if n.here { "Connected" } else if n.locked { "Needs a password" } else { "Open network" };
                let bars = match n.signal { 75.. => "Strong", 50.. => "Good", 30.. => "Fair", _ => "Weak" };
                c = c.push(pressable(p, n.here || open, G::Wifi, n.name.clone(), sub.into(), bars.into(), (!n.here && !a.busy && !open).then(|| Msg::Join(n.clone()))));
                if open {
                    let ok = a.wifi_pw.chars().count() >= 8 && !a.busy;
                    c = c.push(row![input(a, F::Wifi, "Its password", "8 letters or more"), b(p, "Join", Kind::Primary, ok.then(|| Msg::Join(n.clone())))].spacing(12).align_y(iced::Center));
                }
            }
            if !a.said.is_empty() {
                c = c.push(t(&a.said, 13.5, p.text));
            }
            c = c.push(b(p, "Look again", Kind::Normal, (!a.busy).then_some(Msg::Joined(Some(Ok(()))))));
        }
    }
    column![
        head(p, "Connect to the internet".into(), "Not needed: everything is on this USB stick. Online, your time zone is found for you and the Wi-Fi network comes along to Hearth OS.".into()),
        scroll("page", c), acts(vec![b(p, "Back", Kind::Normal, Some(Msg::Go(At::Welcome))), b(p, if online { "Next" } else { "Skip" }, Kind::Primary, Some(Msg::Go(At::Drive)))]),
    ].spacing(16).into()
}

fn what_is_on(d: &Value) -> String {
    let v: Vec<String> = d["systems"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str().map(str::to_string)).collect();
    if !v.is_empty() { v.join(", ") } else if d["parts"].as_array().is_some_and(|p| !p.is_empty()) { "Files, no system found".into() } else { "Empty".into() }
}

fn drive<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let mut c = Column::new().spacing(14);
    let again = || b(p, "Look again", Kind::Normal, Some(Msg::Go(At::Drive)));
    match &a.drives {
        None => c = c.push(t("Looking at the drives in this PC…", 15.0, p.muted)),
        Some(Err(e)) => c = c.push(t(e, 15.0, p.danger)).push(again()),
        Some(Ok(v)) if v["efi"] == false => c = c.push(pressable(p, false, G::Warn, "Started in legacy (BIOS) mode".into(), "Hearth OS needs UEFI. Restart, open your PC's boot menu and pick the USB stick's UEFI entry.".into(), String::new(), None)),
        Some(Ok(_)) => {
            let list = a.list();
            if list.is_empty() {
                c = c.push(pressable(p, false, G::Drive, "No drive to install on".into(), "Hearth OS needs an internal drive (or a second USB drive) of at least 69 GB.".into(), String::new(), None)).push(again());
            }
            for (i, d) in list.iter().enumerate() {
                let tran = match d["tran"].as_str().unwrap_or("") { "nvme" => "NVMe SSD", "usb" => "USB drive", "mmc" => "SD card / eMMC", "sata" => "SATA drive", _ => "Drive" };
                let small = d["tooSmall"] == true;
                let size = d["size"].as_f64().unwrap_or(1.0).max(1.0);
                let parts = d["parts"].as_array().cloned().unwrap_or_default();
                let bar = parts.iter().map(|q| (q["size"].as_f64().unwrap_or(0.0) / size) as f32).enumerate().map(|(n, f)| (f, if d["systems"].as_array().is_some_and(|s| s.iter().any(|s| s["part"] == parts[n]["dev"])) { p.accent } else { p.flame })).collect();
                let mut choice = vec![b(p, "Use the whole drive", if d["beside"] == true { Kind::Normal } else { Kind::Primary }, (!small).then_some(Msg::Pick(i, false)))];
                if d["beside"] == true {
                    choice.insert(0, b(p, format!("Use its {} of free space", gb(&d["free"])), Kind::Primary, Some(Msg::Pick(i, true))));
                }
                let note = if small { t("Too small: Hearth OS needs at least 69 GB", 13.5, p.danger) } else { t(what_is_on(d), 13.5, p.muted) };
                let card = column![
                    row![glyph(G::Drive, p.accent, 26.0, 2.0), column![tb(d["model"].as_str().unwrap_or("Drive").to_string(), 19.0, p.text), t(format!("{} · {tran} · {}", gb(&d["size"]), d["dev"].as_str().unwrap_or("")), 13.0, p.muted)].spacing(2)].spacing(14).align_y(iced::Center),
                    ui::bar(bar, p.panel3, 9.0, 4.5), note, Row::with_children(choice).spacing(10),
                ].spacing(12);
                c = c.push(ui::card(p, card).padding(18).width(Length::Fill));
            }
        }
    }
    column![
        head(p, "Where should Hearth OS go?".into(), "On a whole drive, or in a drive's free space next to what's on it. Nothing changes until the last step.".into()),
        scroll("page", c), acts(vec![b(p, "Back", Kind::Normal, Some(Msg::Go(At::Internet)))]),
    ].spacing(16).into()
}

fn erase<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let Some((d, free)) = a.drive() else { return drive(a) };
    let model = d["model"].as_str().unwrap_or("this drive").to_string();
    let has = what_is_on(&d);
    let (title, body, go) = if free {
        (format!("Use the free space on {model}?"), format!("{has} and everything else on this drive stays as it is. Hearth OS goes only into the {} nothing uses, and starts first; the start menu has the others (hold a key while the PC starts).", gb(&d["free"])), b(p, "Use the free space", Kind::Primary, Some(Msg::Erase)))
    } else {
        let on = match has.as_str() { "Empty" => String::new(), "Files, no system found" => "It has files on it. ".into(), s => format!("It has {s} on it. ") };
        (format!("Erase {model}?"), format!("{on}Everything on this {} drive will be erased when the install starts, and Hearth OS will be the only system on it.", gb(&d["size"])), b(p, if a.sure { "Yes, erase this drive" } else { "Erase this drive" }, Kind::Danger, Some(Msg::Erase)))
    };
    let mut c = column![glyph(if free { G::Drive } else { G::Warn }, if free { p.accent } else { p.danger }, 64.0, 2.0), tb(title, 32.0, p.text).align_x(iced::Center), t(body, 16.0, p.muted).align_x(iced::Center), t("Nothing happens yet: you'll see everything once more before it starts.", 14.0, p.muted)].spacing(16).align_x(iced::Center).max_width(720);
    if a.sure {
        c = c.push(ts("Are you sure? What's on it can't be brought back.", 15.0, p.danger));
    }
    c = c.push(gap(1.0, 8.0)).push(row![b(p, "Choose another", Kind::Normal, Some(Msg::Go(At::Drive))), go].spacing(14));
    container(c).center(Length::Fill).into()
}

fn you<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let mut c = column![
        row![input(a, F::Full, "Your name", ""), input(a, F::User, "User name", "Small letters and numbers: used for your home folder")].spacing(20),
        input(a, F::Host, "PC name", "How this PC shows up on your network"),
    ].spacing(12);
    if !a.none {
        c = c.push(row![input(a, F::Pw, "Password", "For signing in and system changes"), input(a, F::Pw2, "Password again", "")].spacing(20));
    }
    c = c.push(switch(p, a.none, "No password", if a.none { "Anyone at this PC can sign in and change system settings" } else { "For a PC only you use: nothing to type, ever" }, Msg::NoPassword));
    if !a.none {
        c = c.push(switch(p, a.ask, "Ask for my password when Hearth OS starts", if a.ask { "The sign-in screen shows at every start" } else { "Off: Hearth OS starts straight in" }, Msg::Ask));
    }
    column![
        head(p, "About you".into(), "Your account on this PC. You can change all of it later in Settings.".into()), scroll("page", c),
        acts(vec![b(p, "Back", Kind::Normal, Some(Msg::Go(At::Drive))), b(p, "Next", Kind::Primary, a.you_ok().then_some(Msg::Go(At::Time)))]),
    ].spacing(16).into()
}

fn city(z: &str) -> String {
    z.split_once('/').map(|x| x.1).unwrap_or(z).replace('_', " ")
}

fn time<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let mut c = Column::new().spacing(14);
    let now = QUICK.iter().find(|q| q.0 == a.zone).map(|q| format!("{} · {}", q.1, city(&a.zone))).unwrap_or_else(|| city(&a.zone));
    c = c.push(ui::card(p, row![glyph(G::Clock, p.accent, 34.0, 2.0), column![tb(now, 24.0, p.text), t(a.zone.replace('_', " "), 14.0, p.muted)].spacing(3).width(Length::Fill), b(p, if a.all { "Fewer" } else { "All time zones" }, Kind::Normal, Some(Msg::AllZones))].spacing(18).align_y(iced::Center)).padding(18));
    if a.all {
        let mut regions: Vec<String> = a.zones.iter().map(|z| z.split('/').next().unwrap_or("").to_string()).collect();
        regions.dedup();
        c = c.push(wrap(regions.into_iter().map(|r| chip(p, r.clone(), r == a.region, Msg::Region(r))).collect()));
        c = c.push(wrap(a.zones.iter().filter(|z| z.split('/').next() == Some(&a.region)).map(|z| chip(p, city(z), *z == a.zone, Msg::Zone(z.clone()))).collect()));
    } else {
        c = c.push(wrap(QUICK.iter().map(|(z, n)| chip(p, n.to_string(), *z == a.zone, Msg::Zone(z.to_string()))).collect()));
    }
    c = c.push(tb("Keyboard", 20.0, p.text)).push(wrap(LAYOUTS.iter().map(|(l, n)| chip(p, n.to_string(), *l == a.layout, Msg::Layout(l))).collect()));
    column![
        head(p, "Time zone and keyboard".into(), if a.found { "We found your time zone from your internet connection. Change it if it's wrong.".into() } else { "Pick where you are. (Online, Hearth OS finds it for you.)".into() }),
        scroll("page", c), acts(vec![b(p, "Back", Kind::Normal, Some(Msg::Go(At::You))), b(p, "Next", Kind::Primary, Some(Msg::Go(At::Review)))]),
    ].spacing(16).into()
}

fn review<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let (d, free) = a.drive().unwrap_or((Value::Null, false));
    let model = d["model"].as_str().unwrap_or("").to_string();
    let wifi = match &a.wifi { Some(Wifi::Nets(v)) => v.iter().find(|n| n.here).map(|n| format!("{} (comes along to Hearth OS)", n.name)), _ => None };
    let line = |k: &'a str, v: String, c: Color| row![t(k, 15.0, p.muted).width(Length::Fixed(170.0)), tm(v, 15.0, c).width(Length::Fill)].spacing(12);
    let drive = if free { format!("{model}: only its {} of free space. {} stays", gb(&d["free"]), what_is_on(&d)) } else { format!("Erased: {model} · {} · {}", gb(&d["size"]), what_is_on(&d)) };
    let sum = column![
        line("Drive", drive, if free { p.text } else { p.danger }),
        line("You", format!("{} ({}) · {} · {}", a.full.trim(), a.user, a.host, if a.none { "no password" } else if a.ask { "password set, asked at every start" } else { "password set" }), p.text),
        line("Time zone", format!("{} · {} keyboard", a.zone.replace('_', " "), LAYOUTS.iter().find(|l| l.0 == a.layout).map(|l| l.1).unwrap_or("US")), p.text),
        line("Controllers", if a.pads.is_empty() { "None connected: plug one in any time".into() } else { a.pads.join(", ") + " · connected" }, p.text),
        line("Internet", wifi.unwrap_or("Not needed".into()), p.text),
        line("Look", a.look.as_ref().and_then(|l| a.looks.iter().find(|x| x.0 == *l)).map(|x| x.1.clone()).unwrap_or("Hearth OS's own (change it any time in Settings)".into()), p.text),
    ].spacing(16);
    column![
        head(p, "Ready to install".into(), if free { "One last look. Hearth OS goes into the free space as soon as you start.".into() } else { "One last look. The drive is erased as soon as you start.".into() }),
        scroll("page", ui::card(p, sum).padding(22).width(Length::Fill)),
        acts(vec![b(p, "Back", Kind::Normal, Some(Msg::Go(At::Time))), b(p, "Install Hearth OS", Kind::Primary, (a.you_ok() && a.drive().is_some()).then_some(Msg::Install))]),
    ].spacing(16).into()
}

fn installing<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let steps = [("Preparing the drive", "disk format"), ("Copying Hearth OS", "download"), ("Setting up the boot menu", "boot"), ("Your account and settings", "user"), ("Finishing up", "finish done")];
    let now = steps.iter().position(|s| s.1.split(' ').any(|x| x == a.stage)).unwrap_or(0);
    let list = Column::with_children(steps.iter().enumerate().map(|(i, s)| {
        let (g, c) = if i < now { (G::Check, p.good) } else if i == now { (G::Flame, p.accent) } else { (G::Dots, p.muted) };
        row![glyph(g, c, 18.0, 2.2), tm(s.0, 16.0, if i == now { p.text } else { c })].spacing(12).align_y(iced::Center).into()
    })).spacing(13);
    let c = column![ts("INSTALLING", 13.0, p.accent), tb(format!("{:.0}%", a.pct), 96.0, p.text), t(&a.text, 17.0, p.muted), ui::bar(vec![(a.pct / 100.0, p.accent)], p.panel3, 6.0, 3.0), gap(1.0, 12.0), list, gap(1.0, 8.0), t("Leave the USB stick in and the PC on.", 14.0, p.muted)].spacing(10).max_width(560);
    row![container(c).center_y(Length::Fill).width(Length::Fill), container(glyph(G::Flame, p.accent, 240.0, 1.2)).center(Length::Fixed(300.0)).height(Length::Fill)].into()
}

fn end<'a>(a: &'a App) -> E<'a> {
    let p = &a.p;
    let c = if a.at == At::Done {
        column![
            glyph(G::Check, p.good, 72.0, 2.4), tb("Hearth OS is ready.", 42.0, p.text), t("Take out the USB stick, then restart.", 17.0, p.muted), gap(1.0, 8.0),
            row![b(p, "Restart now", Kind::Primary, Some(Msg::Restart(false))), b(p, "Turn off", Kind::Normal, Some(Msg::Restart(true)))].spacing(14),
        ]
    } else {
        column![
            glyph(G::Warn, p.danger, 72.0, 2.0), tb("The install stopped", 36.0, p.text), t(&a.error, 16.0, p.muted).align_x(iced::Center), gap(1.0, 8.0),
            row![b(p, "Turn off", Kind::Normal, Some(Msg::Restart(true))), b(p, "Back to the drives", Kind::Primary, Some(Msg::Again))].spacing(14),
        ]
    };
    container(c.spacing(14).align_x(iced::Center).max_width(720)).center(Length::Fill).into()
}

fn keyboard<'a>(a: &'a App, f: F) -> E<'a> {
    let p = &a.p;
    let rows: [&str; 4] = if a.symbols { ["1234567890", "!@#$%^&*()", "-_=+[]{};:", "'\"\\|/?.,<>~`"] } else { ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm-_."] };
    let key = |label: String, w: f32, on: bool, m: Msg| {
        let c = container(tm(label, 18.0, if on { p.ink } else { p.text })).center_x(Length::Fixed(w)).center_y(Length::Fixed(44.0)).style(ui::surface(*p, if on { p.accent } else { p.panel3 }, p.r(8.0), None));
        keynav::stop(mouse_area(c).on_press(m.clone()).into(), Some(m), p.r(8.0))
    };
    let shown = if matches!(f, F::Pw | F::Pw2 | F::Wifi) { "•".repeat(a.field(f).chars().count()) } else { a.field(f).clone() };
    let mut c = column![container(t(shown, 18.0, p.text)).padding([8, 16]).width(Length::Fixed(620.0)).style(ui::surface(*p, p.panel, p.r(8.0), Some((p.accent, 1.0))))].spacing(7).align_x(iced::Center);
    for r in rows {
        c = c.push(Row::with_children(r.chars().map(|ch| {
            let ch = if a.shift { ch.to_ascii_uppercase() } else { ch };
            key(ch.to_string(), 56.0, false, Msg::Type(ch))
        })).spacing(6));
    }
    c = c.push(row![key("Shift".into(), 90.0, a.shift, Msg::Shift), key(if a.symbols { "abc" } else { "#+=" }.into(), 90.0, a.symbols, Msg::Symbols), key("Space".into(), 240.0, false, Msg::Type(' ')), key("Delete".into(), 100.0, false, Msg::Rub), key("Done".into(), 100.0, true, Msg::Osk(None))].spacing(6));
    container(c).padding(16).center_x(Length::Fill).style(ui::surface(*p, p.bg2, 0.0, Some((p.line, 1.0)))).into()
}

fn view(a: &App) -> E<'_> {
    let p = &a.p;
    keynav::begin(a.nav, p.accent);
    keynav::group(if a.osk.is_some() { "" } else { "page" });
    // with the keyboard open, only its keys are stops
    keynav::hidden(a.osk.is_some());
    let page = match a.at {
        At::Welcome => welcome(a),
        At::Internet => internet(a),
        At::Drive => drive(a),
        At::Erase => erase(a),
        At::You => you(a),
        At::Time => time(a),
        At::Review => review(a),
        At::Installing => installing(a),
        At::Done | At::Failed => end(a),
    };
    keynav::hidden(false);
    let mut all = Column::new();
    let names = ["Internet", "Drive", "You", "Time", "Review"];
    let n = match a.at { At::Internet => Some(0), At::Drive | At::Erase => Some(1), At::You => Some(2), At::Time => Some(3), At::Review => Some(4), _ => None };
    if let Some(n) = n {
        let dots = names.iter().enumerate().map(|(i, s)| ui::chip(*s, if i == n { p.accent } else { p.panel }, if i == n { p.ink } else if i < n { p.accent } else { p.muted })).collect::<Vec<_>>();
        all = all.push(container(row![glyph(G::Flame, p.accent, 26.0, 2.0), tb("Hearth OS", 16.0, p.text), t("Install", 14.0, p.muted), ui::fill(), Row::with_children(dots).spacing(6)].spacing(12).align_y(iced::Center)).padding([16, 40]));
    }
    all = all.push(container(container(page).max_width(1000).height(Length::Fill)).center_x(Length::Fill).height(Length::Fill).padding(Padding { top: 16.0, right: 40.0, bottom: 24.0, left: 40.0 }));
    if let Some(f) = a.osk {
        all = all.push(keyboard(a, f));
    }
    keynav::end();
    container(all).width(Length::Fill).height(Length::Fill).style(ui::boxed(p.bg, 0.0, None)).into()
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut v = vec![Subscription::run(hearth_ui::pad::presses).map(Msg::Pad), iced::keyboard::listen().map(Msg::Key)];
    if a.at == At::Welcome {
        v.push(iced::time::every(std::time::Duration::from_secs(2)).map(|_| Msg::Tick));
    }
    Subscription::batch(v)
}

fn main() -> iced::Result {
    if app::handle_cli("hearth-install-app", "Install Hearth OS (from the Hearth USB stick).\n  --show SCREEN  open on a screen (pictures)") {
        return Ok(());
    }
    let mut w = app::window("hearth-install", (1280.0, 800.0), (640.0, 480.0));
    // the only thing on the installer's screen
    w.fullscreen = !app::flag("--window");
    let _ = win::close::<Msg>;
    iced::application(App::new, update, view).title("Install Hearth OS").subscription(subscription).theme(|a: &App| app::iced_theme(&a.p)).window(w).default_font(app::INTER).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_user_names() {
        assert_eq!(user_from("Sam Smith"), "sam");
        assert_eq!(user_from("3PO"), "po");
        assert_eq!(user_from("Root"), "root1");
        assert_eq!(user_from(""), "");
    }

    #[test]
    fn the_plan_is_the_drive_that_was_shown_and_never_the_stick() {
        let (mut a, _) = App::new();
        a.drives = Some(Ok(json!({"efi": true, "disks": [{"dev": "/dev/sda", "id": "stick", "live": true}, {"dev": "/dev/nvme0n1", "id": "M|S|9", "live": false, "size": 9}]})));
        a.show("review");
        a.pw = "pw".into();
        a.pw2 = "pw".into();
        let p = a.plan().unwrap();
        assert_eq!((p["disk"].as_str(), p["id"].as_str(), p["mode"].as_str()), (Some("/dev/nvme0n1"), Some("M|S|9"), Some("whole")));
        assert_eq!(p["user"]["password"], "pw");
        a.none = true;
        assert_eq!(a.plan().unwrap()["user"], json!({"name": "sam", "full": "Sam Smith", "nopassword": true}));
        a.pick = Some((7, false));
        assert!(a.plan().is_none());
    }

    #[test]
    fn erasing_is_asked_twice() {
        let (mut a, _) = App::new();
        a.pick = Some((0, false));
        a.at = At::Erase;
        let _ = update(&mut a, Msg::Erase);
        assert!(a.sure && a.at == At::Erase);
        let _ = update(&mut a, Msg::Erase);
        assert_eq!(a.at, At::You);
        // and installing only starts from the last screen
        let _ = update(&mut a, Msg::Install);
        assert_eq!(a.at, At::You);
    }
}
