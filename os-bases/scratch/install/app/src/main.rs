//! Install Brackhorn: what the USB stick opens with. One window in the middle, one question a page (the owner's boards 29 to 36, Dec 30,
//! 2026): Welcome (install, try, repair; the keyboard) > the internet > the drive (and hold to erase, for a whole one) > you > how it
//! looks and what it opens with > a last look > installing > done.
//!
//! Every control has the page's own name (stops.rs) and does the same whether it's a key, a controller, the mouse or a
//! finger (`act`). Where the focus is goes to the app's output, one line each time it changes ("at drive focus disk-0"),
//! so a test can steer by names.

mod bt;
mod draw;
mod held;
mod look;
mod looks;
mod pages;
mod pc;
mod shade;
mod sound;
mod stops;
mod tight;
mod zones;

use bt::{News, PadState};
use hearth_ui::app;
use hearth_ui::pad::Button as Pad;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::operation;
use iced::{event, mouse, touch, window, Event, Size, Subscription, Task};
use pc::{Net, Step, Wifi};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use stops::{Dir, Kind, Touch};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    Splash,
    Welcome,
    /// Hearth OS on Debian is on this PC: Brackhorn can go beside it.
    Look,
    Wifi,
    Drive,
    Confirm,
    You,
    Make,
    Time,
    Review,
    Install,
    Done,
    Failed,
}

impl At {
    fn name(self) -> &'static str {
        match self {
            At::Splash => "splash",
            At::Welcome => "welcome",
            At::Look => "look",
            At::Wifi => "wifi",
            At::Drive => "drive",
            At::Confirm => "confirm",
            At::You => "you",
            At::Make => "make",
            At::Time => "time",
            At::Review => "review",
            At::Install => "install",
            At::Done => "done",
            At::Failed => "failed",
        }
    }
    fn before(self) -> Option<At> {
        Some(match self {
            At::Wifi | At::Look => At::Welcome,
            At::Drive => At::Wifi,
            At::Confirm | At::You => At::Drive,
            At::Make => At::You,
            At::Time | At::Review => At::Make,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum F {
    Full,
    User,
    Host,
    Pw,
    Pw2,
    Wifi,
}
pub const FIELDS: [(F, &str); 6] = [(F::Full, "in-full"), (F::User, "in-user"), (F::Host, "in-host"), (F::Pw, "in-pw"), (F::Pw2, "in-pw2"), (F::Wifi, "in-wifipw")];
fn field_of(name: &str) -> Option<F> {
    FIELDS.iter().find(|f| f.1 == name).map(|f| f.0)
}

/// What the person is using.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Using {
    Keys,
    Mouse,
    Pad,
    Finger,
}

/// What Welcome is asked for: put it on this PC, only try it, or mend what's there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Install,
    Try,
    Repair,
}

/// What the PC opens when it starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    Desktop,
    Game,
}

/// What's on top of the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Box_ {
    TurnOff,
    /// A home server stays as it is: this PC restarts into Hearth OS.
    Leave,
    /// Brackhorn goes beside Hearth OS on this PC (or on with it, or starts once more): nothing on a drive changes before this is answered.
    Beside,
    /// Brackhorn is taken out again.
    TakeOut,
    Password(Net),
    /// Which letters are on the keys; what makes it easier to see and use; how loud it is.
    Keys,
    Access,
    Sound,
}

/// What's being done, for the steps, the end and what to say when it stops.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Job {
    Install,
    /// Hearth OS asked for it, without a USB stick: nothing is asked here, and the PC restarts by itself at the end.
    Step,
    Beside,
    TakeOut,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Looked(Option<Result<Value, String>>),
    /// How big the page really is (the window's own word for it doesn't always come).
    Size(Size),
    Touch(Touch),
    /// Everything the window hears, and whether a control used it already.
    Heard(Event, bool),
    Set(F, String),
    Enter,
    /// The keyboard on the screen, asked for with the mouse (F2 with a real keyboard).
    Board,
    Pad(Pad),
    PadStill,
    Begin,
    /// The PC restarts now.
    Leave,
    Anim,
    ToZone,
    HoldOn,
    ToastOff(u32),
    Bt(News),
    Pads(Vec<String>),
    Drives(Option<Result<Value, String>>),
    Nets(Option<Wifi>),
    Joined(Option<Result<(), String>>),
    Guess(Option<Option<String>>),
    Turned(Option<Result<(), String>>),
    Volume(Option<(u32, bool)>),
    /// Whether the picked letters are the ones the keys type now.
    Keys(bool),
    Cable(bool),
    Step(Step),
    Nothing,
}

pub const LAYOUTS: [(&str, &str); 14] = [
    ("us", "US"), ("gb", "UK"), ("de", "German"), ("fr", "French"), ("es", "Spanish"), ("latam", "Latin American"), ("it", "Italian"), ("pt", "Portuguese"), ("br", "Brazilian"), ("se", "Swedish"), ("no", "Norwegian"), ("dk", "Danish"), ("pl", "Polish"), ("jp", "Japanese"),
];
const RESERVED: &str = " root bin daemon adm lp sync shutdown halt mail operator games ftp nobody liveuser admin system systemd dbus polkitd sddm gdm wheel users audio video input render kvm tty disk dialout plugdev sudo utmp sys cdrom sshd nogroup kmem mem floppy tape messagebus hearth greeter ";
/// How long a hold is.
const HOLD: f32 = 1.5;

pub struct App {
    pub v: looks::Vars,
    pub what: What,
    pub start: Start,
    pub at: At,
    /// Where the focus is: on the page, and on what's on top of it.
    pub focus: String,
    pub over: String,
    /// The field that was typed in last: what the keyboard on the screen is for when it's asked for by its button.
    pub field: F,
    pub using: Using,
    pub size: Size,
    pub modal: Option<Box_>,
    pub osk: Option<F>,
    pub shift: bool,
    pub symbols: bool,
    pub toast: Option<(u32, String)>,
    pub turn: u32,
    pub t: u32,
    pub hold: Option<(Instant, Using)>,
    /// When that was last looked at: what a PC that's stuck for a moment takes isn't holding.
    hold_seen: Option<Instant>,
    pad_since: Option<(Instant, Dir)>,
    pub bt: Option<News>,
    pub wired: Vec<String>,
    /// How loud it is and whether it's switched off (None: no sound here), and whether a network cable is in and works.
    pub vol: Option<(u32, bool)>,
    pub wired_net: bool,
    /// Bigger words and buttons, the password shown, and the choices few people need.
    pub big: bool,
    pub peek: bool,
    pub more: bool,
    /// The whole of the drive, though there's room beside what's on it.
    pub whole: bool,
    /// Where to go back to from the internet page, when its picture in the corner was pressed.
    from: Option<At>,
    pub began: Option<Instant>,
    pub devs: Vec<(String, PadState)>,
    pub drives: Option<Result<Value, String>>,
    /// What's on this PC to go beside (None: still looking), which one is shown, and whether the person said "not now".
    pub found_old: Option<Vec<Value>>,
    pub nth: usize,
    skip: bool,
    pub job: Job,
    /// The drive being looked at, and the one picked (with only its free space, or the whole of it).
    pub cur: usize,
    pub pick: Option<(usize, bool)>,
    /// Which drive that was (its id): the list may be looked at again while it's on the screen, and be another one.
    picked: String,
    pub wifi: Option<Wifi>,
    pub scanning: bool,
    pub joining: Option<String>,
    pub full: String,
    pub user: String,
    pub host: String,
    pub pw: String,
    pub pw2: String,
    pub wifi_pw: String,
    user_own: bool,
    host_own: bool,
    touched: Vec<F>,
    pub none: bool,
    pub ask: bool,
    pub zones: Vec<String>,
    pub zone: String,
    pub found: bool,
    zone_picked: bool,
    pub region: String,
    pub layout: &'static str,
    pub pct: f32,
    pub stage: String,
    pub text: String,
    pub error: String,
    told: String,
    still: bool,
}

pub fn gb(v: &Value) -> String {
    let b = v.as_f64().unwrap_or(0.0) / 1e9;
    if b >= 999.5 { format!("{:.1} TB", b / 1000.0).replace(".0 TB", " TB") } else { format!("{b:.0} GB") }
}

fn user_from(full: &str) -> String {
    // José -> jose: the plain letter under an accent
    let plain = |c: char| match c {
        'à'..='å' => 'a', 'ç' => 'c', 'è'..='ë' => 'e', 'ì'..='ï' => 'i', 'ñ' => 'n', 'ò'..='ö' | 'ø' => 'o', 'ù'..='ü' => 'u', 'ý' | 'ÿ' => 'y', c => c,
    };
    let w: String = full.split_whitespace().next().unwrap_or("").to_lowercase().chars().map(plain).filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-').collect();
    let u: String = w.trim_start_matches(|c: char| !c.is_ascii_lowercase() && c != '_').chars().take(32).collect();
    if RESERVED.contains(&format!(" {u} ")) && !u.is_empty() { u + "1" } else { u }
}

fn after(ms: u64, m: Msg) -> Task<Msg> {
    Task::perform(hearth_ui::run::after(ms), move |_| m.clone())
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let mut a = App {
            v: looks::vars(false), what: What::Install, start: Start::Desktop, vol: None, wired_net: false, big: false, peek: false, more: false, whole: false, from: None, began: None, at: At::Splash, focus: String::new(), over: String::new(), field: F::Full, using: Using::Keys, size: Size::new(1280.0, 800.0),
            modal: None, osk: None, shift: false, symbols: false, toast: None, turn: 0, t: 0, hold: None, hold_seen: None, pad_since: None, bt: None, wired: Vec::new(), devs: Vec::new(), found_old: None, nth: 0, skip: false, job: Job::Install, drives: None, cur: 0, pick: None, picked: String::new(),
            wifi: None, scanning: false, joining: None, full: String::new(), user: String::new(), host: String::new(), pw: String::new(), pw2: String::new(), wifi_pw: String::new(), user_own: false, host_own: false,
            touched: Vec::new(), none: false, ask: true, zones: pc::zones(), zone: "America/Chicago".into(), found: false, zone_picked: false, region: "America".into(), layout: "us", pct: 0.0, stage: String::new(),
            text: String::new(), error: String::new(), told: String::new(), still: hearth_ui::motion::reduced(),
        };
        let mut first = vec![Task::perform(pc::beside(pc::drives), Msg::Drives)];
        // (a picture's PC is a pretend one)
        if app::arg("--show").is_none() {
            first.push(Task::perform(pc::beside(pc::look), Msg::Looked));
        }
        if app::arg("--show").as_deref() == Some("time") {
            first.push(after(900, Msg::ToZone));
        }
        // Pictures (CI): --show SCREEN with something filled in, held still.
        match app::arg("--show") {
            Some(s) => a.show(&s),
            None => first.push(after(1600, Msg::Begin)),
        }
        (a, Task::batch(first))
    }

    fn show(&mut self, s: &str) {
        self.still = true;
        self.using = match app::arg("--using").as_deref() {
            Some("pad") => Using::Pad,
            Some("mouse") => Using::Mouse,
            Some("finger") => Using::Finger,
            _ => Using::Keys,
        };
        (self.full, self.user, self.host, self.pw, self.pw2) = ("Sam Smith".into(), "sam".into(), "sam-brackhorn".into(), "correct".into(), "correct".into());
        self.pick = Some((0, false));
        self.wifi = Some(Wifi::Nets(vec![
            Net { name: "Casa Wifi 5G".into(), signal: 90, locked: true, here: s == "review" },
            Net { name: "Workshop".into(), signal: 62, locked: true, here: false },
            Net { name: "Coffee Shop Guest".into(), signal: 40, locked: false, here: false },
        ]));
        self.bt = Some(News::Looking);
        self.devs = vec![("Xbox Wireless Controller".into(), PadState::Paired)];
        self.vol = Some((60, false));
        self.big = app::flag("--big");
        if app::flag("--light") {
            self.v = looks::vars(true);
        }
        let at = match s {
            "splash" => At::Splash,
            "look" | "look-server" | "look-leave" | "look-there" | "look-sure" => At::Look,
            "beside" => At::Install,
            "beside-done" | "step-done" => At::Done,
            "step" => At::Install,
            "step-failed" => At::Failed,
            "wifi" | "wifi-password" => At::Wifi,
            "drive" => At::Drive,
            "erase" | "erase-hold" => At::Confirm,
            "you" | "you-more" | "keyboard" => At::You,
            "make" => At::Make,
            "time" => At::Time,
            "review" | "review-free" => At::Review,
            "install" => At::Install,
            "done" => At::Done,
            "failed" => At::Failed,
            _ => At::Welcome,
        };
        if s.starts_with("look") || s.starts_with("beside") {
            let mut v = look::example(s == "look-server" || s == "look-leave");
            if s == "look-there" {
                v["state"] = "beside".into();
            }
            self.found_old = Some(vec![v]);
            self.job = Job::Beside;
        }
        if s.starts_with("step") {
            self.job = Job::Step;
        }
        self.go(at);
        match s {
            "step" => (self.pct, self.stage, self.text) = (38.0, "room".into(), "Making room".into()),
            "step-failed" => self.error = "The download is damaged or was changed.".into(),
            "look-leave" => self.open_modal(Box_::Leave),
            "look-sure" => self.open_modal(Box_::Beside),
            "beside" => (self.pct, self.stage, self.text) = (42.0, "download".into(), "Copying Brackhorn".into()),
            "keys" => self.open_modal(Box_::Keys),
            "access" => self.open_modal(Box_::Access),
            "sound" => self.open_modal(Box_::Sound),
            "you-more" => self.more = true,
            "pairing" => self.devs.push(("8BitDo Pro 2".into(), PadState::Pairing)),
            "pad-failed" => self.devs = vec![("Xbox Wireless Controller".into(), PadState::Failed)],
            "no-bluetooth" => (self.bt, self.devs) = (Some(News::Off(bt::NONE)), Vec::new()),
            "turn-off" => self.open_modal(Box_::TurnOff),
            "wifi-password" => {
                self.wifi_pw = "12345678".into();
                self.open_modal(Box_::Password(Net { name: "Casa Wifi 5G".into(), signal: 90, locked: true, here: false }));
            }
            "review-free" => self.pick = Some((0, true)),
            "erase-hold" => (self.hold, self.hold_seen) = (Some((Instant::now() - Duration::from_millis(900), self.using)), Some(Instant::now())),
            "keyboard" => self.open_osk(F::Full),
            "install" => (self.pct, self.stage, self.text) = (42.0, "download".into(), "Copying Brackhorn".into()),
            "failed" => self.error = "That drive isn't the one you picked any more (was something plugged in or taken out?). Nothing was changed: pick it again.".into(),
            _ => {}
        }
    }

    pub fn list(&self) -> Vec<Value> {
        // The stick this is running from is never offered.
        self.drives.as_ref().and_then(|d| d.as_ref().ok()).and_then(|d| d["disks"].as_array()).map(|v| v.iter().filter(|d| d["live"] != true).cloned().collect()).unwrap_or_default()
    }
    pub fn drive(&self) -> Option<(Value, bool)> {
        let (i, free) = self.pick?;
        Some((self.list().get(i)?.clone(), free))
    }
    /// The drive "Use this drive" is about: the one last looked at that's big enough, else the first that is.
    pub fn looked_at(&self) -> Option<usize> {
        let l = self.list();
        let ok = |i: &usize| l.get(*i).is_some_and(|d| d["tooSmall"] != true);
        Some(self.cur).filter(ok).or_else(|| (0..l.len()).find(ok))
    }

    pub fn field(&self, f: F) -> &String {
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
            F::Pw if !self.none && self.pw.is_empty() => Some("Choose a password (or No password, in More choices)".into()),
            F::Pw2 if !self.none && self.pw != self.pw2 => Some("The passwords don't match".into()),
            _ => None,
        }
    }
    /// What to say under a field: what's wrong, once it's been touched.
    pub fn complaint(&self, f: F) -> Option<String> {
        self.wrong(f).filter(|_| self.touched.contains(&f))
    }
    pub fn you_ok(&self) -> bool {
        [F::Full, F::User, F::Host, F::Pw, F::Pw2].iter().all(|f| self.wrong(*f).is_none())
    }

    fn set(&mut self, f: F, v: String) {
        if !self.touched.contains(&f) {
            self.touched.push(f);
        }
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
            let u = if self.user.is_empty() { "my" } else { &self.user };
            self.host = format!("{}-brackhorn", u.replace('_', "-").trim_matches('-')).trim_matches('-').to_string();
        }
    }

    fn plan(&self) -> Option<Value> {
        let (d, free) = self.drive()?;
        if !self.picked.is_empty() && d["id"] != self.picked.as_str() {
            return None;
        }
        let mut user = json!({"name": self.user, "full": self.full.trim()});
        if self.none {
            user["nopassword"] = true.into();
        } else {
            user["password"] = self.pw.clone().into();
        }
        let look = json!({"mode": if self.light() { "light" } else { "dark" }});
        Some(json!({"mode": if free { "beside" } else { "whole" }, "disk": d["dev"], "id": d["id"], "user": user, "hostname": self.host, "timezone": self.zone, "keyboard": {"layout": self.layout}, "signin": if self.ask && !self.none { "start" } else { "auto" }, "start": if self.start == Start::Game { "game" } else { "desktop" }, "look": look}))
    }

    pub fn light(&self) -> bool {
        self.v.light
    }

    /// The focus where it counts now.
    pub fn now(&self) -> &str {
        if self.on_top() { &self.over } else { &self.focus }
    }
    pub fn on_top(&self) -> bool {
        self.modal.is_some() || self.osk.is_some()
    }

    fn go(&mut self, at: At) {
        (self.at, self.modal, self.osk, self.hold) = (at, None, None, None);
        self.focus = match at {
            At::Splash | At::Install => "",
            At::Welcome | At::Wifi | At::Make | At::Time | At::Drive => "next",
            At::Look => self.look_main(),
            At::Confirm => "erase",
            At::You => "in-full",
            At::Review => "install",
            At::Done => "restart",
            At::Failed => "again",
        }
        .into();
        if at == At::Drive {
            self.focus = self.drive_main().into();
        }
    }

    /// The drives' own marked button: on, looking again, or back while they're looked for.
    fn drive_main(&self) -> &'static str {
        match &self.drives {
            None => "back",
            Some(Ok(d)) if d["efi"] != false && self.looked_at().is_some() => "next",
            _ => "redisks",
        }
    }

    /// The Hearth OS on Debian that's shown.
    pub fn old(&self) -> Option<&Value> {
        self.found_old.as_ref()?.get(self.nth)
    }
    /// Only a PC that's ready for it, or has it already.
    fn can_go_beside(&self) -> bool {
        self.at == At::Look && self.old().is_some_and(|o| matches!(look::page(o).can, look::Can::Move | look::Can::GoOn | look::Can::There | look::Can::Server))
    }
    /// The marked button of the look: never one that changes anything on a home server.
    pub fn look_main(&self) -> &'static str {
        match self.old().map(|o| look::page(o).can) {
            None => "notnow",
            Some(look::Can::Server) => "leave",
            Some(look::Can::Not) => "lookagain",
            Some(_) => "beside",
        }
    }

    fn open_modal(&mut self, b: Box_) {
        self.over = match &b {
            Box_::Password(_) => "in-wifipw".into(),
            Box_::Keys => format!("kb-{}", self.layout),
            Box_::Access => "ac-big".into(),
            Box_::Sound if self.vol.is_some() => "vol-up".into(),
            _ => "m-cancel".to_string(),
        };
        self.modal = Some(b);
    }
    fn open_osk(&mut self, f: F) {
        (self.osk, self.symbols) = (Some(f), false);
        self.shift = f == F::Full && self.full.is_empty();
        self.over = "osk-1-0".into();
    }
}

/// The keys of the page's own keyboard on the screen.
pub fn osk_rows(symbols: bool) -> [&'static [&'static str]; 5] {
    if symbols {
        [&["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"], &["!", "@", "#", "$", "%", "^", "&", "*", "(", ")"], &["~", "`", "+", "=", "[", "]", "{", "}", "\\", "|"], &["shift", ";", ":", "'", "\"", ",", "<", ">", "/", "delete"], &["abc", "space", "?", "Done"]]
    } else {
        [&["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"], &["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"], &["a", "s", "d", "f", "g", "h", "j", "k", "l", "-"], &["shift", "z", "x", "c", "v", "b", "n", "m", ".", "delete"], &["&123", "space", "_", "Done"]]
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    let was = a.now().to_string();
    let t = handle(a, m);
    let now = a.now().to_string();
    if let Some(f) = field_of(&a.focus) {
        a.field = f;
    }
    // Where the focus is, for tests (and Send logs): no names of networks or what was typed.
    let line = format!("at {}{} focus {}", a.at.name(), if a.osk.is_some() { "+keyboard" } else if a.modal.is_some() { "+box" } else { "" }, if now.is_empty() { "-" } else { &now });
    if a.told != line {
        println!("{line}");
        a.told = line;
    }
    if was == now {
        return t;
    }
    // A text field with the focus takes the typing; anything else takes it away again.
    let typing = if a.osk.is_none() && field_of(&now).is_some() { now.clone() } else { "nothing".into() };
    let mut all = vec![t, operation::focus(typing)];
    if let Some((id, x, y)) = stops::out_of_sight(&now) {
        all.push(operation::scroll_by(id, iced::widget::scrollable::AbsoluteOffset { x, y }));
    }
    Task::batch(all)
}

fn toast(a: &mut App, text: impl Into<String>) -> Task<Msg> {
    let n = a.toast.as_ref().map(|t| t.0).unwrap_or(0) + 1;
    a.toast = Some((n, text.into()));
    after(3200, Msg::ToastOff(n))
}

/// Puts the focus somewhere.
fn focus(a: &mut App, name: &str) {
    if let Some(i) = name.strip_prefix("disk-").and_then(|n| n.parse().ok()) {
        a.cur = i;
    }
    if a.on_top() { a.over = name.into() } else { a.focus = name.into() }
}

fn step(a: &mut App, d: Dir) {
    let names = stops::names();
    let now = a.now().to_string();
    if !names.contains(&now) {
        // what had the focus is gone (a list that changed): the first there is
        if let Some(n) = names.first() {
            focus(a, &n.clone());
        }
        return;
    }
    if let Some(n) = stops::next(&now, d) {
        focus(a, &n);
        sound::play(sound::Sound::Move);
    }
}

fn using(a: &mut App, u: Using) {
    a.using = u;
}

fn handle(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Nothing => {}
        Msg::Begin if pc::from_memory() && a.job != Job::Step => {
            a.job = Job::Step;
            a.go(At::Install);
            (a.pct, a.stage, a.text, a.began) = (0.0, String::new(), "Starting".into(), Some(Instant::now()));
            let full = window::latest().and_then(|id| window::set_mode(id, window::Mode::Fullscreen));
            return Task::batch([full, Task::run(pc::step(), Msg::Step)]);
        }
        Msg::Leave => return Task::perform(pc::beside(|| pc::restart(false)), |_| Msg::Nothing),
        Msg::Begin => {
            a.go(At::Welcome);
            let full = if app::flag("--window") { Task::none() } else { window::latest().and_then(|id| window::set_mode(id, window::Mode::Fullscreen)) };
            return Task::batch([full, welcome(a)]);
        }
        // The full list opens at the zone that's picked.
        Msg::ToZone => {
            if let Some(i) = a.zones.iter().filter(|z| z.split('/').next() == Some(&a.region)).position(|z| *z == a.zone) {
                let k = pages::scale(a);
                let y = (100.0 * k + i as f32 * (pages::ZONE_ROW + 6.0) * k - 200.0 * k).max(0.0);
                return operation::scroll_to("page", iced::widget::scrollable::AbsoluteOffset { x: 0.0, y });
            }
        }
        Msg::Anim => a.t = a.t.wrapping_add(1),
        Msg::ToastOff(n) => {
            if a.toast.as_ref().is_some_and(|t| t.0 == n) {
                a.toast = None;
            }
        }
        Msg::Set(f, v) => a.set(f, v),
        Msg::Enter => return press(a),
        Msg::Board => {
            if a.osk.is_none() && a.at == At::You && a.modal.is_none() {
                a.open_osk(match a.field {
                    F::User | F::Host if a.more => a.field,
                    F::Pw | F::Pw2 if !a.none => a.field,
                    _ => F::Full,
                });
            }
        }
        Msg::Touch(Touch::Down(n, finger)) => {
            using(a, if finger { Using::Finger } else { Using::Mouse });
            focus(a, &n);
            if stops::kind(&n) == Some(Kind::Hold) {
                (a.hold, a.hold_seen) = (Some((Instant::now(), a.using)), None);
            }
        }
        Msg::Touch(Touch::Click(n, finger)) => {
            match stops::kind(&n) {
                Some(Kind::Press) => return act(a, &n),
                Some(Kind::Input) if finger => {
                    if let Some(f) = field_of(&n) {
                        a.open_osk(f);
                    }
                }
                _ => {}
            }
        }
        Msg::Heard(e, used) => return heard(a, e, used),
        Msg::Pad(b) => return pad(a, b),
        Msg::PadStill => {
            let Some((since, d)) = a.pad_since else { return Task::none() };
            let h = held::now();
            let on = match d {
                Dir::Up => h.y < 0,
                Dir::Down => h.y > 0,
                Dir::Left => h.x < 0,
                Dir::Right => h.x > 0,
            };
            if !on {
                a.pad_since = None;
            } else if since.elapsed() > Duration::from_millis(380) {
                step(a, d);
            }
        }
        Msg::HoldOn => {
            let Some((since, how)) = a.hold else { return Task::none() };
            if a.still {
                return Task::none();
            }
            if how == Using::Pad && !held::now().a {
                return let_go(a);
            }
            // (it's looked at every 30 ms; after a longer gap the finger may have gone long ago, and that's only heard now)
            let now = Instant::now();
            let since = since + now.duration_since(a.hold_seen.unwrap_or(since)).saturating_sub(Duration::from_millis(100));
            (a.hold, a.hold_seen) = (Some((since, how)), Some(now));
            if now.duration_since(since).as_secs_f32() >= HOLD {
                a.hold = None;
                return act(a, "erase");
            }
        }
        Msg::Bt(n) => match n {
            News::Pad { name, state } => {
                match a.devs.iter_mut().find(|d| d.0 == name) {
                    Some(d) => d.1 = state,
                    None => a.devs.push((name.clone(), state)),
                }
                if state == PadState::Paired {
                    return toast(a, format!("{name} connected"));
                }
            }
            n => a.bt = Some(n),
        },
        Msg::Pads(v) => a.wired = v,
        Msg::Size(s) => a.size = s,
        Msg::Looked(d) => {
            let was = a.found_old.is_none();
            // (never on to the ordinary install without a word, as if nothing was there)
            if let Some(Err(e)) = &d {
                let t = format!("{e}. If Hearth OS is on it, don't erase it: start again from the stick.");
                let _ = toast(a, t);
            }
            a.found_old = Some(d.and_then(Result::ok).and_then(|v| v["systems"].as_array().cloned()).unwrap_or_default());
            a.nth = 0;
            if a.at == At::Look && was && !a.on_top() {
                // Nothing to go beside after all: the ordinary install.
                if a.old().is_none() {
                    return internet(a);
                }
                a.focus = a.look_main().into();
            }
        }
        Msg::Drives(d) => {
            a.drives = Some(d.unwrap_or_else(|| Err("The drives in this PC couldn't be read.".into())));
            // The one that was picked, wherever it is in the list now. Gone: nothing is picked, and the drives are shown again.
            if let (Some((i, free)), false) = (a.pick, a.picked.is_empty() || matches!(a.at, At::Install | At::Done | At::Failed)) {
                match a.list().iter().position(|d| d["id"] == a.picked.as_str() && d["tooSmall"] != true) {
                    Some(n) if n == i => {}
                    Some(n) => (a.pick, a.cur) = (Some((n, free)), n),
                    None => {
                        (a.pick, a.picked) = (None, String::new());
                        if matches!(a.at, At::Confirm | At::You | At::Make | At::Time | At::Review) {
                            a.go(At::Drive);
                            return toast(a, "The drives in this PC changed: pick one again");
                        }
                    }
                }
            }
            if a.at == At::Drive && !a.on_top() && !a.focus.starts_with("disk-") && !a.focus.starts_with("how-") {
                a.focus = a.drive_main().into();
            }
        }
        Msg::Volume(v) => a.vol = v,
        Msg::Keys(true) => {}
        Msg::Keys(false) => return toast(a, "The keys stay US while installing. Brackhorn itself uses the ones you picked."),
        Msg::Cable(on) => a.wired_net = on,
        Msg::Nets(w) => (a.wifi, a.scanning) = (Some(w.unwrap_or(Wifi::None)), false),
        Msg::Joined(r) => {
            let name = a.joining.take().unwrap_or_default();
            let said = match r {
                Some(Ok(())) => format!("Connected to {name}"),
                Some(Err(e)) => e,
                None => "Couldn't connect".into(),
            };
            let t = toast(a, said);
            return Task::batch([t, scan(a), Task::perform(pc::beside(pc::where_am_i), Msg::Guess)]);
        }
        Msg::Guess(z) => {
            if let (Some(Some(z)), false) = (z, a.zone_picked) {
                // (Somebody already looking through the whole list stays where they are in it.)
                if a.at != At::Time {
                    a.region = z.split('/').next().unwrap_or("").into();
                }
                (a.zone, a.found) = (z, true);
            }
        }
        Msg::Turned(r) => {
            if let Some(Err(e)) = r {
                a.turn = 0;
                return toast(a, e);
            }
        }
        Msg::Step(Step::At(pct, stage, text)) => (a.pct, a.stage, a.text) = (pct, stage, text),
        Msg::Step(Step::Done) => {
            (a.pw, a.pw2) = (String::new(), String::new());
            a.go(At::Done);
            if a.job == Job::Step {
                return after(4000, Msg::Leave);
            }
        }
        Msg::Step(Step::Failed(e)) => {
            let mut c = e.chars();
            a.error = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or("It stopped.".into());
            a.go(At::Failed);
            if a.job == Job::Step {
                return after(60_000, Msg::Leave);
            }
        }
    }
    Task::none()
}

/// The Welcome screen looks for controllers for as long as it shows.
fn welcome(_: &mut App) -> Task<Msg> {
    Task::batch([Task::run(bt::start(), Msg::Bt), Task::perform(pc::beside(pc::pads), |p| Msg::Pads(p.unwrap_or_default())), Task::perform(pc::beside(pc::volume), |v| Msg::Volume(v.flatten())), Task::perform(pc::beside(pc::cable), |c| Msg::Cable(c.unwrap_or(false)))])
}

fn scan(a: &mut App) -> Task<Msg> {
    a.scanning = true;
    Task::perform(pc::beside(pc::wifi), Msg::Nets)
}

fn heard(a: &mut App, e: Event, used: bool) -> Task<Msg> {
    match e {
        Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size)) => {
            a.size = size;
            if stops::telling() {
                println!("size {:.0} {:.0}", size.width, size.height);
            }
        }
        Event::Keyboard(KEvent::KeyPressed { key, modifiers, repeat, text, .. }) => {
            a.using = Using::Keys;
            if a.at == At::Splash {
                return Task::none();
            }
            let typing = a.osk.is_none() && field_of(a.now()).is_some();
            match key.as_ref() {
                Key::Named(Named::ArrowUp) => step(a, Dir::Up),
                Key::Named(Named::ArrowDown) => step(a, Dir::Down),
                Key::Named(Named::ArrowLeft) if !typing => step(a, Dir::Left),
                Key::Named(Named::ArrowRight) if !typing => step(a, Dir::Right),
                Key::Named(Named::Tab) => along(a, if modifiers.shift() { -1 } else { 1 }),
                Key::Named(Named::Enter) if !repeat && !(used && typing) => return press(a),
                Key::Named(Named::Space) if !repeat && !typing => return press(a),
                Key::Named(Named::F2) => {
                    if let (Some(f), None) = (field_of(a.now()), a.osk) {
                        a.open_osk(f);
                    }
                }
                Key::Named(Named::Escape) => return back(a),
                Key::Named(Named::Backspace) if a.osk.is_some() => rub(a),
                Key::Named(Named::Backspace) if !typing && !used => return back(a),
                Key::Character(_) => {
                    // a real keyboard while the one on the screen is up types into the field as usual
                    if let (Some(_), Some(t)) = (a.osk, text) {
                        t.chars().filter(|c| !c.is_control()).for_each(|c| put(a, c));
                    }
                }
                _ => {}
            }
        }
        Event::Keyboard(KEvent::KeyReleased { key: Key::Named(Named::Enter | Named::Space), .. }) if a.hold.is_some_and(|h| h.1 == Using::Keys) => return let_go(a),
        Event::Mouse(mouse::Event::ButtonReleased(_)) if a.hold.is_some_and(|h| h.1 == Using::Mouse) => return let_go(a),
        Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) if a.hold.is_some_and(|h| h.1 == Using::Finger) => return let_go(a),
        _ => {}
    }
    Task::none()
}

/// Tab: the next one in reading order, round and round.
fn along(a: &mut App, by: i32) {
    let v = stops::names();
    if v.is_empty() {
        return;
    }
    let i = v.iter().position(|n| n == a.now()).map(|i| (i as i32 + by).rem_euclid(v.len() as i32) as usize).unwrap_or(0);
    focus(a, &v[i].clone());
}

/// A hold that ended too soon.
fn let_go(a: &mut App) -> Task<Msg> {
    a.hold = None;
    let t = if a.using == Using::Pad { "Keep holding A until the bar fills" } else { "Keep holding until the bar fills" };
    toast(a, t)
}

fn pad(a: &mut App, b: Pad) -> Task<Msg> {
    a.using = Using::Pad;
    if a.at == At::Splash {
        return Task::none();
    }
    let page = !a.on_top();
    match b {
        Pad::Up | Pad::Down | Pad::Left | Pad::Right => {
            let d = match b {
                Pad::Up => Dir::Up,
                Pad::Down => Dir::Down,
                Pad::Left => Dir::Left,
                _ => Dir::Right,
            };
            step(a, d);
            a.pad_since = Some((Instant::now(), d));
        }
        Pad::A => return press(a),
        Pad::B => return back(a),
        Pad::X if a.osk.is_some() => rub(a),
        Pad::Y if a.osk.is_some() => a.shift = !a.shift,
        Pad::Y => match field_of(a.now()) {
            Some(f) => a.open_osk(f),
            None => {}
        },
        Pad::Menu if a.osk.is_some() => finish_typing(a),
        Pad::Menu if page && !matches!(a.at, At::Install | At::Look) => return act(a, "off"),
        _ => {}
    }
    Task::none()
}

/// Enter, Space or A on what has the focus.
fn press(a: &mut App) -> Task<Msg> {
    let n = a.now().to_string();
    match stops::kind(&n) {
        Some(Kind::Hold) => {
            if a.hold.is_none() {
                (a.hold, a.hold_seen) = (Some((Instant::now(), a.using)), None);
            }
        }
        Some(Kind::Input) => match field_of(&n) {
            Some(f) if a.using == Using::Pad => a.open_osk(f),
            Some(F::Wifi) => return act(a, "m-ok"),
            _ => next_field(a),
        },
        Some(Kind::Press) => return act(a, &n),
        None => along(a, 0),
    }
    Task::none()
}

/// The next text field, or Next after the last one.
fn next_field(a: &mut App) {
    let v = stops::names();
    let i = v.iter().position(|n| n == a.now()).unwrap_or(0) + 1;
    let n = v[i.min(v.len())..].iter().find(|n| field_of(n).is_some()).or_else(|| v.iter().find(|n| *n == "next")).cloned();
    if let Some(n) = n {
        focus(a, &n);
    }
}

fn put(a: &mut App, c: char) {
    if let Some(f) = a.osk {
        let mut v = a.field(f).clone();
        v.push(c);
        // the first letter of a name is a big one, the rest aren't
        if a.shift && f == F::Full && v.chars().count() == 1 {
            a.shift = false;
        }
        a.set(f, v);
    }
}
fn rub(a: &mut App) {
    if let Some(f) = a.osk {
        let mut v = a.field(f).clone();
        v.pop();
        a.set(f, v);
    }
}
/// The keyboard on the screen goes away, back on its field (or on the next one: Done).
fn close_osk(a: &mut App) {
    if let Some(f) = a.osk.take() {
        let n = FIELDS.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or("next");
        if a.modal.is_some() { a.over = n.into() } else { a.focus = n.into() }
    }
}
fn finish_typing(a: &mut App) {
    let f = a.osk;
    close_osk(a);
    let order = [F::Full, F::Pw, F::Pw2, F::User, F::Host];
    if let Some(i) = f.and_then(|f| order.iter().position(|o| *o == f)) {
        // (the next one that's on the page)
        let next = order[i + 1..].iter().find(|n| if matches!(n, F::Pw | F::Pw2) { !a.none } else { a.more });
        a.focus = next.and_then(|n| FIELDS.iter().find(|x| x.0 == *n)).map(|x| x.1).unwrap_or("next").into();
    } else if a.modal.is_some() {
        a.over = "m-ok".into();
    }
}

fn back(a: &mut App) -> Task<Msg> {
    a.hold = None;
    // (from a home server's page back and on again: somebody may want to erase it after all)
    if a.at == At::Look && !a.on_top() && matches!(a.old().map(|o| look::page(o).can), Some(look::Can::Server | look::Can::Not)) {
        a.skip = true;
    }
    if a.osk.is_some() {
        close_osk(a);
    } else if a.modal.take().is_some() {
    } else if let Some(b) = a.from.take().filter(|_| a.at == At::Wifi) {
        return to(a, b);
    } else if let Some(b) = a.at.before() {
        return to(a, b);
    }
    Task::none()
}

/// Goes to a screen, and gets what it needs.
fn to(a: &mut App, at: At) -> Task<Msg> {
    let was = a.at;
    a.go(at);
    if was == At::Welcome && at != At::Welcome {
        bt::stop();
    }
    match at {
        At::Welcome => {
            // ("Not now" isn't for good: from Welcome on it's asked again)
            a.skip = false;
            welcome(a)
        }
        At::Time => {
            a.region = a.zone.split('/').next().unwrap_or("").into();
            after(80, Msg::ToZone)
        }
        At::Drive => Task::perform(pc::beside(pc::drives), Msg::Drives),
        _ => Task::none(),
    }
}

/// What each control does, by its name.
fn act(a: &mut App, n: &str) -> Task<Msg> {
    sound::play(sound::Sound::Choose);
    if let Some(k) = n.strip_prefix("osk-") {
        let Some((r, c)) = k.split_once('-').and_then(|(r, c)| Some((r.parse::<usize>().ok()?, c.parse::<usize>().ok()?))) else { return Task::none() };
        match osk_rows(a.symbols).get(r).and_then(|x| x.get(c)).copied() {
            Some("shift") => a.shift = !a.shift,
            Some("delete") => rub(a),
            Some("space") => put(a, ' '),
            Some("&123" | "abc") => a.symbols = !a.symbols,
            Some("Done") => finish_typing(a),
            Some(k) => {
                let c = k.chars().next().unwrap_or(' ');
                put(a, if a.shift { c.to_ascii_uppercase() } else { c });
            }
            None => {}
        }
        return Task::none();
    }
    if let Some(i) = n.strip_prefix("net-").and_then(|i| i.parse::<usize>().ok()) {
        let Some(Wifi::Nets(v)) = &a.wifi else { return Task::none() };
        let Some(net) = v.iter().filter(|x| !x.here).nth(i).cloned() else { return Task::none() };
        if a.joining.is_some() {
            return Task::none();
        }
        if net.locked {
            a.wifi_pw.clear();
            a.open_modal(Box_::Password(net));
            return Task::none();
        }
        return join(a, net, None);
    }
    if let Some(i) = n.strip_prefix("disk-").and_then(|i| i.parse::<usize>().ok()) {
        if a.list().get(i).is_some_and(|d| d["tooSmall"] != true) {
            (a.cur, a.whole) = (i, false);
        }
        return Task::none();
    }
    if let Some(z) = n.strip_prefix("tz-") {
        (a.zone, a.zone_picked, a.found) = (z.into(), true, false);
        a.region = z.split('/').next().unwrap_or("").into();
        a.focus = "next".into();
        return Task::none();
    }
    if let Some(r) = n.strip_prefix("rg-") {
        a.region = r.into();
        return Task::none();
    }
    if let Some(k) = n.strip_prefix("kb-") {
        a.layout = LAYOUTS.iter().map(|l| l.0).find(|l| *l == k).unwrap_or("us");
        let l = a.layout;
        // (what's typed here, a password first of all, comes from the same keys as later)
        return Task::perform(pc::beside(move || pc::keys(l)), |r| Msg::Keys(r.unwrap_or(false)));
    }
    match n {
        "next" => match a.at {
            At::Welcome if a.what != What::Install => {
                bt::stop();
                if pc::hand_over(if a.what == What::Try { "try" } else { "repair" }) {
                    return iced::exit();
                }
                return toast(a, "That's in the list when the PC starts: restart, and pick it there.");
            }
            At::Welcome if !a.skip && a.found_old.as_ref().is_none_or(|v| !v.is_empty()) => return to(a, At::Look),
            At::Welcome => return internet(a),
            At::Wifi => {
                let on = a.from.take().unwrap_or(At::Drive);
                return to(a, on);
            }
            At::Drive => {
                if let Some(i) = a.looked_at() {
                    let free = !a.whole && a.list().get(i).is_some_and(|d| d["beside"] == true);
                    return choose(a, i, free);
                }
            }
            At::You => {
                if !a.you_ok() {
                    a.touched = FIELDS.iter().map(|f| f.0).collect();
                    if let Some(f) = FIELDS.iter().find(|f| f.0 != F::Wifi && a.wrong(f.0).is_some()) {
                        a.more |= matches!(f.0, F::User | F::Host);
                        a.focus = f.1.into();
                    }
                    return Task::none();
                }
                return to(a, At::Make);
            }
            At::Make => return to(a, At::Review),
            At::Time => return to(a, At::Make),
            _ => {}
        },
        "back" => return back(a),
        "skip" => return act(a, "next"),
        "w-install" => a.what = What::Install,
        "w-try" => a.what = What::Try,
        "w-repair" => a.what = What::Repair,
        "keys" => a.open_modal(Box_::Keys),
        "access" => a.open_modal(Box_::Access),
        "ac-big" => a.big = !a.big,
        "board" if a.at == At::You => return update(a, Msg::Board),
        "board" => a.open_modal(Box_::Keys),
        "c-wifi" if a.at == At::Wifi => return scan(a),
        "c-wifi" => {
            let from = a.at;
            let t = internet(a);
            a.from = Some(from);
            return t;
        }
        "c-vol" => {
            a.open_modal(Box_::Sound);
            return Task::perform(pc::beside(pc::volume), |v| Msg::Volume(v.flatten()));
        }
        "vol-up" | "vol-down" | "vol-off" => {
            let how = ["vol-up", "vol-down", "vol-off"].iter().position(|x| *x == n).and_then(|i| ["5%+", "5%-", "toggle"].get(i)).copied().unwrap_or("toggle");
            return Task::perform(pc::beside(move || pc::louder(how)), |v| Msg::Volume(v.flatten()));
        }
        "how-keep" => a.whole = false,
        "how-whole" => a.whole = true,
        "eye" => a.peek = !a.peek,
        "more" => a.more = !a.more,
        "md-dark" | "md-light" => a.v = looks::vars(n == "md-light"),
        "st-desktop" => a.start = Start::Desktop,
        "st-game" => a.start = Start::Game,
        "ch-drive" => return to(a, At::Drive),
        "ch-you" => return to(a, At::You),
        "ch-wifi" => return act(a, "c-wifi"),
        "ch-make" => return to(a, At::Make),
        "rot" => {
            a.turn = (a.turn + 1) % 4;
            let t = a.turn;
            return Task::perform(pc::beside(move || pc::rotate(t)), Msg::Turned);
        }
        "off" => a.open_modal(Box_::TurnOff),
        "m-osk" => a.open_osk(F::Wifi),
        "m-cancel" => a.modal = None,
        "m-ok" => match a.modal.take() {
            Some(Box_::Leave) => return Task::perform(pc::beside(|| pc::restart(false)), |_| Msg::Nothing),
            Some(Box_::Beside) => return go_beside(a, false),
            Some(Box_::TakeOut) => return go_beside(a, true),
            Some(Box_::TurnOff) => return Task::perform(pc::beside(|| pc::restart(true)), |_| Msg::Nothing),
            Some(Box_::Password(net)) => {
                let pw = std::mem::take(&mut a.wifi_pw);
                return join(a, net, Some(pw));
            }
            Some(Box_::Keys | Box_::Access | Box_::Sound) | None => {}
        },
        "rescan" => return scan(a),
        "wifion" => {
            a.scanning = true;
            return Task::perform(pc::beside(pc::wifi_on), Msg::Nets);
        }
        "redisks" => {
            a.drives = None;
            return to(a, At::Drive);
        }
        "erase" => return to(a, At::You),
        "sw-nopass" => {
            a.none = !a.none;
        }
        "sw-ask" => a.ask = !a.ask,
        "tzmore" => return to(a, At::Time),
        "notnow" => {
            a.skip = true;
            return internet(a);
        }
        "leave" => a.open_modal(Box_::Leave),
        "takeout" => a.open_modal(Box_::TakeOut),
        // (asked once more, "Cancel" marked: Enter on Welcome and Enter here would have changed the drive)
        "beside" if a.can_go_beside() => a.open_modal(Box_::Beside),
        "lookagain" => return look_again(a),
        "nextold" => {
            a.nth = (a.nth + 1) % a.found_old.as_ref().map_or(1, |v| v.len().max(1));
            // (the button may not be on this one's page)
            if a.found_old.as_ref().is_none_or(|v| v.len() < 2) {
                a.focus = a.look_main().into();
            }
        }
        "install" => return begin_install(a),
        "restart" => return Task::perform(pc::beside(|| pc::restart(false)), |_| Msg::Nothing),
        "again" if a.job == Job::Step => return Task::done(Msg::Leave),
        "again" if a.job != Job::Install => return look_again(a),
        "again" => {
            a.pick = None;
            return to(a, At::Drive);
        }
        _ => {}
    }
    Task::none()
}

/// A drive (or only its free space) is picked: which one it is stays the same whatever the list does.
fn choose(a: &mut App, i: usize, free: bool) -> Task<Msg> {
    let Some(id) = a.list().get(i).map(|d| d["id"].as_str().unwrap_or("").to_string()) else { return Task::none() };
    (a.pick, a.picked) = (Some((i, free)), id);
    // Only the free space: nothing is erased, so there's nothing to ask twice.
    to(a, if free { At::You } else { At::Confirm })
}

fn join(a: &mut App, net: Net, pw: Option<String>) -> Task<Msg> {
    a.joining = Some(net.name.clone());
    Task::perform(pc::beside(move || pc::join(net.name, pw)), Msg::Joined)
}

/// On to the ordinary install.
fn internet(a: &mut App) -> Task<Msg> {
    (a.job, a.from) = (Job::Install, None);
    let t = to(a, At::Wifi);
    Task::batch([t, scan(a), Task::perform(pc::beside(pc::cable), |c| Msg::Cable(c.unwrap_or(false))), Task::perform(pc::beside(pc::where_am_i), Msg::Guess)])
}

fn look_again(a: &mut App) -> Task<Msg> {
    a.found_old = None;
    let t = to(a, At::Look);
    Task::batch([t, Task::perform(pc::beside(pc::look), Msg::Looked)])
}

/// Brackhorn beside the Hearth OS that was looked at, or out again: exactly that one, by its drive's and its own number.
fn go_beside(a: &mut App, out: bool) -> Task<Msg> {
    let Some(o) = a.old().filter(|_| a.at == At::Look) else { return Task::none() };
    let can = look::page(o).can;
    if can == look::Can::Not || (out && matches!(can, look::Can::Move | look::Can::Server)) {
        return Task::none();
    }
    let mut plan = json!({"disk": o["disk"], "id": o["id"], "uuid": o["uuid"]});
    // (a home server: picked on the page that says what starts and what doesn't, and once more in the question)
    if can == look::Can::Server {
        plan["homeServer"] = "anyway".into();
    }
    a.job = if out { Job::TakeOut } else { Job::Beside };
    a.go(At::Install);
    (a.pct, a.stage, a.text, a.began) = (0.0, String::new(), "Starting".into(), Some(Instant::now()));
    Task::run(pc::beside_it(plan, out), Msg::Step)
}

/// Only from the last screen, with everything filled in, and only once.
fn begin_install(a: &mut App) -> Task<Msg> {
    if a.at != At::Review || !a.you_ok() {
        return Task::none();
    }
    let Some(plan) = a.plan() else { return to(a, At::Drive) };
    a.go(At::Install);
    a.job = Job::Install;
    (a.pct, a.stage, a.text, a.began) = (0.0, "disk".into(), "Starting".into(), Some(Instant::now()));
    Task::run(pc::install(plan), Msg::Step)
}

fn subscription(a: &App) -> Subscription<Msg> {
    let every = |ms: u64| iced::time::every(Duration::from_millis(ms));
    let mut v = vec![
        Subscription::run(hearth_ui::pad::presses).map(Msg::Pad),
        event::listen_with(|e, s, _| match e {
            // (a test's virtual PC only: where a finger went, and whether anything took it)
            Event::Touch(t) if stops::telling() && !matches!(t, touch::Event::FingerMoved { .. }) => {
                println!("finger {t:?} {s:?}");
                Some(Msg::Heard(e, s == event::Status::Captured))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if stops::telling() => {
                println!("wheel {delta:?} {s:?}");
                None
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) if stops::telling() => {
                println!("mouse released");
                Some(Msg::Heard(e, s == event::Status::Captured))
            }
            Event::Keyboard(_) | Event::Window(window::Event::Opened { .. } | window::Event::Resized(_)) | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) | Event::Mouse(mouse::Event::ButtonReleased(_)) => Some(Msg::Heard(e, s == event::Status::Captured)),
            _ => None,
        }),
    ];
    // (the time that's left goes down between the engine's own words)
    if !a.still && a.at == At::Install {
        v.push(every(5000).map(|_| Msg::Anim));
    }
    if a.hold.is_some() && !a.still {
        v.push(every(30).map(|_| Msg::HoldOn));
    }
    if a.pad_since.is_some() {
        v.push(every(110).map(|_| Msg::PadStill));
    }
    if a.at == At::Welcome && !a.still {
        v.push(iced::time::every(Duration::from_secs(1)).map(|_| Msg::Pads(pc::pads())));
    }
    Subscription::batch(v)
}

fn theme(a: &App) -> iced::Theme {
    let v = &a.v;
    iced::Theme::custom("Brackhorn", iced::theme::Palette { background: v.bg, text: v.text, primary: v.accent, success: v.ok, warning: v.warm, danger: v.danger })
}

fn main() -> iced::Result {
    if app::handle_cli("hearth-install-app", "Install Brackhorn (from its USB stick).\n  --show SCREEN  open on a screen (pictures); --light, --big, --using pad|mouse|finger with it") {
        return Ok(());
    }
    let mut w = app::window("hearth-install", (1280.0, 800.0), (640.0, 480.0));
    // The only thing on the installer's screen. There the window manager's own rule fills the screen by switching: a window that
    // asked for it itself before was switched back to a small one. So it's asked for once it's up (Msg::Begin), which can only
    // turn it on. Pictures ask at once.
    w.fullscreen = app::arg("--show").is_some() && !app::flag("--window");
    iced::application(App::new, update, pages::view).title("Install Brackhorn").subscription(subscription).theme(theme).window(w).font(&include_bytes!("../assets/barlow-400.ttf")[..]).font(&include_bytes!("../assets/barlow-500.ttf")[..]).font(&include_bytes!("../assets/barlow-600.ttf")[..]).default_font(app::INTER).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let (mut a, _) = App::new();
        a.drives = Some(Ok(json!({"efi": true, "disks": [{"dev": "/dev/sda", "id": "stick", "live": true}, {"dev": "/dev/nvme0n1", "id": "M|S|9", "live": false, "size": 1e12, "model": "Drive", "tran": "nvme", "beside": true, "free": 3e11}]})));
        a.show("review");
        a
    }
    /// The page is built, as before any press.
    fn see(a: &App) {
        let _ = pages::view(a);
    }
    fn key(a: &mut App, k: Named, down: bool) {
        see(a);
        let e = if down {
            KEvent::KeyPressed { key: Key::Named(k), modified_key: Key::Named(k), physical_key: iced::keyboard::key::Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified), location: iced::keyboard::Location::Standard, modifiers: Default::default(), text: None, repeat: false }
        } else {
            KEvent::KeyReleased { key: Key::Named(k), modified_key: Key::Named(k), physical_key: iced::keyboard::key::Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified), location: iced::keyboard::Location::Standard, modifiers: Default::default() }
        };
        let _ = update(a, Msg::Heard(Event::Keyboard(e), false));
    }

    #[test]
    fn a_late_answer_doesnt_turn_the_time_zones_page() {
        let (mut a, _) = App::new();
        (a.at, a.region) = (At::Time, "Europe".into());
        let _ = update(&mut a, Msg::Guess(Some(Some("America/Chicago".into()))));
        assert_eq!((a.region.as_str(), a.zone.as_str(), a.found), ("Europe", "America/Chicago", true));
        a.at = At::Make;
        let _ = update(&mut a, Msg::Guess(Some(Some("Asia/Tokyo".into()))));
        assert_eq!(a.region, "Asia");
    }

    #[test]
    fn names_become_user_names() {
        assert_eq!(user_from("Sam Smith"), "sam");
        assert_eq!(user_from("José"), "jose");
        assert_eq!(user_from("3PO"), "po");
        assert_eq!(user_from("Root"), "root1");
        assert_eq!(user_from(""), "");
    }

    #[test]
    fn the_plan_is_the_drive_that_was_shown_and_never_the_stick() {
        let mut a = app();
        let p = a.plan().unwrap();
        assert_eq!((p["disk"].as_str(), p["id"].as_str(), p["mode"].as_str()), (Some("/dev/nvme0n1"), Some("M|S|9"), Some("whole")));
        assert_eq!((p["user"]["password"].as_str(), p["look"].clone(), p["signin"].as_str()), (Some("correct"), json!({"mode": "dark"}), Some("start")));
        assert_eq!(p["start"], "desktop");
        let _ = act(&mut a, "md-light");
        let _ = act(&mut a, "st-game");
        (a.none, a.ask) = (true, false);
        let p = a.plan().unwrap();
        assert_eq!((p["user"].clone(), p["look"].clone()), (json!({"name": "sam", "full": "Sam Smith", "nopassword": true}), json!({"mode": "light"})));
        a.pick = Some((7, false));
        assert!(a.plan().is_none());
    }

    #[test]
    fn a_drive_that_comes_or_goes_never_changes_which_one_is_picked() {
        let d = |n: &str| json!({"dev": format!("/dev/{n}"), "id": n, "size": 500e9, "model": n, "tooSmall": false, "live": false});
        let list = |v: &[&str]| Msg::Drives(Some(Ok(json!({"disks": v.iter().map(|n| d(n)).collect::<Vec<_>>()}))));
        let mut a = app();
        a.go(At::Drive);
        let _ = update(&mut a, list(&["sda", "sdb"]));
        let _ = act(&mut a, "disk-1");
        assert_eq!(a.at, At::Drive, "looking at one doesn't pick it yet");
        let _ = act(&mut a, "next");
        assert_eq!((a.at, a.drive().unwrap().0["id"].as_str()), (At::Confirm, Some("sdb")));
        // the list is looked at again and there's a new one before it (a stick was plugged in): it used to be the other drive now
        let _ = update(&mut a, list(&["nvme0n1", "sda", "sdb"]));
        assert_eq!((a.at, a.drive().unwrap().0["id"].as_str(), a.plan().unwrap()["disk"].as_str()), (At::Confirm, Some("sdb"), Some("/dev/sdb")));
        // it's taken out: nothing is picked any more
        let _ = update(&mut a, list(&["nvme0n1", "sda"]));
        assert!(a.at == At::Drive && a.pick.is_none() && a.plan().is_none() && a.toast.is_some());
    }

    #[test]
    fn what_is_on_a_drive_stays_unless_the_whole_of_it_is_asked_for() {
        let mut a = app();
        a.go(At::Drive);
        let _ = act(&mut a, "next");
        assert_eq!((a.at, a.plan().unwrap()["mode"].as_str()), (At::You, Some("beside")), "only the free space: nothing to ask twice");
        a.go(At::Drive);
        let _ = act(&mut a, "how-whole");
        let _ = act(&mut a, "next");
        assert_eq!((a.at, a.plan().unwrap()["mode"].as_str()), (At::Confirm, Some("whole")));
        // looked at again: what's on it stays, as on any drive
        a.go(At::Drive);
        let _ = act(&mut a, "disk-0");
        assert!(!a.whole);
        // no room beside what's on it: the whole of it, and that's asked
        a.drives = Some(Ok(json!({"efi": true, "disks": [{"dev": "/dev/sda", "id": "full", "size": 5e11, "model": "Full", "beside": false}]})));
        a.cur = 0;
        let _ = act(&mut a, "next");
        assert_eq!((a.at, a.plan().unwrap()["mode"].as_str()), (At::Confirm, Some("whole")));
    }

    #[test]
    fn how_long_it_still_takes() {
        assert_eq!(pages::left(3.0, 60.0), None, "too early to say");
        assert_eq!(pages::left(50.0, 5.0), None);
        assert_eq!(pages::left(42.0, 250.0).as_deref(), Some("About 6 minutes left"));
        assert_eq!(pages::left(95.0, 300.0).as_deref(), Some("About a minute left"));
        assert_eq!(pages::left(100.0, 300.0), None);
    }

    #[test]
    fn the_corners_come_back_to_where_you_were() {
        let mut a = app();
        a.go(At::Make);
        let _ = act(&mut a, "c-wifi");
        assert_eq!(a.at, At::Wifi);
        let _ = act(&mut a, "next");
        assert_eq!(a.at, At::Make);
        let _ = act(&mut a, "c-wifi");
        let _ = back(&mut a);
        assert_eq!(a.at, At::Make);
        for (n, b) in [("access", Box_::Access), ("board", Box_::Keys), ("c-vol", Box_::Sound), ("off", Box_::TurnOff)] {
            let _ = act(&mut a, n);
            assert_eq!(a.modal, Some(b), "{n}");
            see(&a);
            assert!(stops::names().contains(&a.over), "{n}: {} isn't in {:?}", a.over, stops::names());
            let _ = act(&mut a, "m-cancel");
            assert!(a.modal.is_none());
        }
        let _ = act(&mut a, "ac-big");
        assert!(a.big);
    }

    #[test]
    fn trying_and_repairing_install_nothing() {
        let mut a = app();
        a.found_old = Some(Vec::new());
        for w in ["w-try", "w-repair"] {
            a.go(At::Welcome);
            let _ = act(&mut a, w);
            let _ = act(&mut a, "next");
            // (not on the stick here: it says where else to find it, and stays)
            assert!(a.at == At::Welcome && a.toast.is_some() && a.pct == 0.0, "{w}");
        }
        let _ = act(&mut a, "w-install");
        let _ = act(&mut a, "next");
        assert_eq!(a.at, At::Wifi);
    }

    #[test]
    fn erasing_has_to_be_held() {
        let mut a = app();
        a.go(At::Confirm);
        a.still = false;
        key(&mut a, Named::Enter, true);
        assert!(a.hold.is_some() && a.at == At::Confirm);
        key(&mut a, Named::Enter, false);
        assert!(a.hold.is_none() && a.at == At::Confirm && a.toast.is_some(), "let go too soon: it says to keep holding");
        // Enter pressed again and again is never a hold
        for _ in 0..20 {
            key(&mut a, Named::Enter, true);
            key(&mut a, Named::Enter, false);
        }
        assert_eq!(a.at, At::Confirm);
        key(&mut a, Named::Enter, true);
        // a PC that was stuck since the press: that isn't holding
        a.hold = Some((Instant::now() - Duration::from_millis(1600), Using::Keys));
        let _ = update(&mut a, Msg::HoldOn);
        assert!(a.at == At::Confirm && a.hold.is_some());
        (a.hold, a.hold_seen) = (Some((Instant::now() - Duration::from_millis(1600), Using::Keys)), Some(Instant::now()));
        let _ = update(&mut a, Msg::HoldOn);
        assert_eq!(a.at, At::You);
        // and installing only starts from the last screen
        let _ = begin_install(&mut a);
        assert_eq!(a.at, At::You);
    }

    #[test]
    fn a_wrong_field_is_said_and_gets_the_focus() {
        let mut a = app();
        a.go(At::You);
        a.pw2 = "other".into();
        see(&a);
        let _ = act(&mut a, "next");
        assert_eq!((a.at, a.focus.as_str(), a.complaint(F::Pw2).as_deref()), (At::You, "in-pw2", Some("The passwords don't match")));
        a.pw2 = a.pw.clone();
        // one of the few-need-it ones is wrong: it comes into sight
        (a.host, a.host_own) = ("-".into(), true);
        let _ = act(&mut a, "next");
        assert!(a.more && a.focus == "in-host");
        a.host = "sams-pc".into();
        let _ = act(&mut a, "next");
        assert_eq!(a.at, At::Make);
    }

    #[test]
    fn the_keyboard_on_the_screen_types_and_goes_on_to_the_next_field() {
        let mut a = app();
        a.go(At::You);
        (a.full, a.user_own, a.host_own) = (String::new(), false, false);
        a.open_osk(F::Full);
        for k in ["osk-2-1", "osk-2-0", "osk-3-7"] {
            let _ = act(&mut a, k);
        }
        assert_eq!((a.full.as_str(), a.user.as_str(), a.host.as_str()), ("Sam", "sam", "sam-brackhorn"), "a big first letter, then small ones");
        let _ = act(&mut a, "osk-4-3");
        assert_eq!((a.osk, a.focus.as_str()), (None, "in-pw"));
    }

    #[test]
    fn every_screen_has_something_with_the_focus() {
        let mut a = app();
        for at in [At::Welcome, At::Wifi, At::Drive, At::Confirm, At::You, At::Make, At::Time, At::Review, At::Done, At::Failed] {
            a.go(at);
            see(&a);
            assert!(stops::names().contains(&a.focus), "{at:?}: {} isn't in {:?}", a.focus, stops::names());
        }
        // the look: a home server's marked button leaves it as it is; Brackhorn goes beside it only when that's picked, and picked again
        for (server, main) in [(false, "beside"), (true, "leave")] {
            a.found_old = Some(vec![look::example(server)]);
            a.go(At::Look);
            see(&a);
            assert_eq!(a.focus, main);
            assert!(stops::names().contains(&a.focus), "{:?}", stops::names());
            assert!(stops::names().iter().any(|n| n == "beside"));
            if server {
                let _ = act(&mut a, "beside");
                assert_eq!((a.at, &a.modal), (At::Look, &Some(Box_::Beside)), "it asks first");
                see(&a);
                assert_eq!(a.over, "m-cancel");
                a.modal = None;
                let _ = act(&mut a, "leave");
                assert_eq!(a.modal, Some(Box_::Leave));
                a.modal = None;
            }
        }
        // whatever the look says, and however often Enter is pressed: nothing on a drive is begun without picking it in the question
        for state in ["new", "stopped", "beside"] {
            let mut old = look::example(false);
            old["state"] = state.into();
            a.found_old = Some(vec![old]);
            a.skip = false;
            a.go(At::Welcome);
            for n in 0..9 {
                see(&a);
                key(&mut a, Named::Enter, true);
                key(&mut a, Named::Enter, false);
                assert!(a.at == At::Look, "{state}: Enter number {} went to {:?}", n + 1, a.at);
                assert_eq!(a.modal, (n % 2 == 1).then_some(Box_::Beside), "{state}: Enter number {}", n + 1);
                if a.modal.is_some() {
                    see(&a);
                    assert!(a.over == "m-cancel" && ["m-cancel", "m-ok"].iter().all(|b| stops::names().iter().any(|n| n == b)), "{state}: {} of {:?}", a.over, stops::names());
                }
            }
            assert!(a.pct == 0.0 && a.stage.is_empty());
            // picked in the question it begins
            a.modal = None;
            let _ = act(&mut a, "beside");
            let _ = act(&mut a, "m-ok");
            assert_eq!((a.at, a.job), (At::Install, Job::Beside), "{state}");
            (a.pct, a.text) = (0.0, String::new());
        }
        // "Not now", and back: the look is there again
        a.found_old = Some(vec![look::example(false)]);
        a.go(At::Look);
        see(&a);
        let _ = act(&mut a, "notnow");
        assert_eq!(a.at, At::Wifi);
        let _ = to(&mut a, At::Welcome);
        let _ = act(&mut a, "next");
        assert_eq!(a.at, At::Look);
        a.found_old = Some(Vec::new());
    }

    // ---- the real page, laid out and used without a screen
    use iced::advanced::renderer::Headless;
    use iced::{Point, Rectangle};
    use iced_runtime::user_interface::{Cache, UserInterface};

    struct Hand {
        a: App,
        cache: Option<Cache>,
        r: iced::Renderer,
    }
    impl Hand {
        fn new(at: At, w: f32, h: f32) -> Hand {
            let mut a = app();
            a.go(at);
            a.size = Size::new(w, h);
            let r = futures::executor::block_on(<iced::Renderer as Headless>::new(app::INTER, iced::Pixels(16.0), Some("tiny-skia"))).expect("a renderer");
            let mut s = Hand { a, cache: Some(Cache::new()), r };
            s.look();
            s
        }
        /// What came in while one picture was drawn, all handed on at once, with the mouse's or finger's place at the end of it.
        fn came(&mut self, events: &[Event], last: Point) {
            let mut said = Vec::new();
            let mut ui = UserInterface::build(pages::view(&self.a), self.a.size, self.cache.take().unwrap_or_default(), &mut self.r);
            let _ = ui.update(events, mouse::Cursor::Available(last), &mut self.r, &mut iced::advanced::clipboard::Null, &mut said);
            self.cache = Some(ui.into_cache());
            for m in said {
                let _ = update(&mut self.a, m);
            }
        }
        /// Where everything is now is noted.
        fn look(&mut self) {
            for _ in 0..2 {
                self.came(&[Event::Window(window::Event::RedrawRequested(Instant::now()))], Point::ORIGIN);
            }
        }
        fn slide(&mut self, from: Point, to: Point) {
            let id = touch::Finger(0);
            let mid = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
            self.came(&[Event::Touch(touch::Event::FingerPressed { id, position: from }), Event::Touch(touch::Event::FingerMoved { id, position: mid }), Event::Touch(touch::Event::FingerMoved { id, position: to }), Event::Touch(touch::Event::FingerLifted { id, position: to })], to);
            self.look();
        }
        fn tap(&mut self, p: Point) {
            let id = touch::Finger(0);
            self.came(&[Event::Touch(touch::Event::FingerPressed { id, position: p }), Event::Touch(touch::Event::FingerLifted { id, position: p })], p);
            self.look();
        }
        /// A finger alone on a control, slid into sight first.
        fn finger(&mut self, name: &str) -> bool {
            for _ in 0..80 {
                let Some((s, Some(b))) = stops::place(name) else { return false };
                let c = s.center();
                if c.y > b.y + 10.0 && c.y < b.y + b.height - 10.0 {
                    self.tap(c);
                    return true;
                }
                let by = (b.height * 0.7).min((c.y - b.center().y).abs().max(30.0)) / 2.0 * if c.y > b.center().y { 1.0 } else { -1.0 };
                self.slide(Point::new(b.center().x, b.center().y + by), Point::new(b.center().x, b.center().y - by));
            }
            false
        }
    }

    #[test]
    fn every_region_and_city_is_reached_by_a_finger_on_a_slow_screen() {
        let mut h = Hand::new(At::Time, 1366.0, 768.0);
        h.a.zones = ["America", "Europe", "Pacific"].iter().flat_map(|r| (0..60).map(move |i| format!("{r}/City_{i}"))).chain(["UTC".to_string()]).collect();
        (h.a.zone, h.a.region) = ("America/City_30".into(), "America".into());
        h.look();
        for z in ["Europe/City_0", "Europe/City_31", "Europe/City_59", "Pacific/City_59", "America/City_45", "UTC"] {
            let r = z.split('/').next().unwrap();
            assert!(h.finger(&format!("rg-{r}")), "{r}");
            assert_eq!(h.a.region, r);
            assert!(h.finger(&format!("tz-{z}")), "{z}");
            assert_eq!((h.a.zone.as_str(), h.a.focus.as_str()), (z, "next"));
        }
    }

    /// Dec 30, 2026: the eye in the password's field was pressed together with the field, and a finger got the keyboard instead.
    #[test]
    fn the_eye_is_pressed_alone_by_mouse_and_finger() {
        for finger in [false, true] {
            let mut h = Hand::new(At::You, 1366.0, 768.0);
            for shown in [true, false, true] {
                let p = stops::place("eye").unwrap().0.center();
                if finger {
                    h.tap(p);
                } else {
                    h.came(&[Event::Mouse(mouse::Event::CursorMoved { position: p }), Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))], p);
                    h.look();
                }
                assert_eq!((h.a.peek, h.a.osk, h.a.focus.as_str()), (shown, None, "eye"), "finger: {finger}");
            }
        }
    }

    /// Dec 30, 2026: Tab after the name went to the eye, so the password was typed into nothing.
    #[test]
    fn tab_goes_from_the_name_to_the_password_and_no_password_changes_nothing_else() {
        let mut h = Hand::new(At::You, 1366.0, 768.0);
        h.a.focus = "in-full".into();
        let mut went = Vec::new();
        for _ in 0..4 {
            along(&mut h.a, 1);
            went.push(h.a.focus.clone());
        }
        assert_eq!(went, ["in-pw", "in-pw2", "eye", "sw-ask"]);
        assert!(h.a.ask);
        for _ in 0..2 {
            let _ = act(&mut h.a, "sw-nopass");
        }
        assert!(h.a.ask && !h.a.none);
    }

    /// Dec 30, 2026: the keyboard's own button always typed into the name.
    #[test]
    fn the_keyboards_button_types_where_somebody_was() {
        let mut h = Hand::new(At::You, 1366.0, 768.0);
        for (field, f) in [("in-pw", F::Pw), ("in-pw2", F::Pw2), ("in-full", F::Full)] {
            let _ = update(&mut h.a, Msg::Touch(Touch::Down(field.into(), false)));
            let _ = update(&mut h.a, Msg::Touch(Touch::Click(field.into(), false)));
            let _ = update(&mut h.a, Msg::Touch(Touch::Down("board".into(), false)));
            let _ = update(&mut h.a, Msg::Touch(Touch::Click("board".into(), false)));
            assert_eq!(h.a.osk, Some(f), "{field}");
            h.a.osk = None;
            h.look();
        }
    }

    #[test]
    fn a_click_counts_where_it_was_not_where_the_mouse_is_by_now() {
        let mut h = Hand::new(At::Welcome, 1366.0, 768.0);
        h.a.open_modal(Box_::Keys);
        h.look();
        let p = stops::place("kb-de").unwrap().0.center();
        let far = Point::new(5.0, 5.0);
        let button = |e| Event::Mouse(e);
        h.came(&[button(mouse::Event::CursorMoved { position: p }), button(mouse::Event::ButtonPressed(mouse::Button::Left)), button(mouse::Event::ButtonReleased(mouse::Button::Left)), button(mouse::Event::CursorMoved { position: far })], far);
        assert_eq!((h.a.layout, h.a.using), ("de", Using::Mouse));
    }

    #[test]
    fn everything_fits_or_slides_into_sight() {
        for (w, ht) in [(1366.0, 768.0), (1280.0, 800.0), (1280.0, 720.0), (1920.0, 1080.0), (800.0, 1280.0), (960.0, 540.0), (3840.0, 2160.0)] {
            let all = Rectangle::with_size(Size::new(w, ht));
            for at in [At::Welcome, At::Look, At::Wifi, At::Drive, At::Confirm, At::You, At::Make, At::Time, At::Review, At::Done, At::Failed] {
                let mut h = Hand::new(at, w, ht);
                h.a.found_old = Some(vec![look::example(w > 1300.0), look::example(false)]);
                for over in ["", "big", "box", "keys", "access", "sound", "more", "keyboard"] {
                    match over {
                        "box" => h.a.open_modal(if at == At::Wifi { Box_::Password(Net { name: "Casa".into(), signal: 90, locked: true, here: false }) } else { Box_::TurnOff }),
                        "keyboard" if at == At::You => h.a.open_osk(F::Pw),
                        "big" => h.a.big = true,
                        "keys" if at == At::Welcome => h.a.open_modal(Box_::Keys),
                        "access" if at == At::Welcome => h.a.open_modal(Box_::Access),
                        "sound" if at == At::Welcome => h.a.open_modal(Box_::Sound),
                        "more" if at == At::You => h.a.more = true,
                        "" => {}
                        _ => continue,
                    }
                    h.look();
                    for n in stops::names() {
                        let (s, b) = stops::place(&n).unwrap_or_else(|| panic!("{at:?} {over} at {w}x{ht}: {n} is nowhere"));
                        let inside = |b: &Rectangle, tall: bool| s.x >= b.x - 1.0 && s.x + s.width <= b.x + b.width + 1.0 && (!tall || (s.y >= b.y - 1.0 && s.y + s.height <= b.y + b.height + 1.0));
                        assert!(s.width > 1.0 && s.height > 1.0, "{at:?} {over} at {w}x{ht}: {n} has no size: {s:?}");
                        match b {
                            Some(b) => assert!(b.height > 60.0 && inside(&b, false), "{at:?} {over} at {w}x{ht}: {n} {s:?} in {b:?}"),
                            None => assert!(inside(&all, true), "{at:?} {over} at {w}x{ht}: {n} is cut off: {s:?}"),
                        }
                    }
                    (h.a.modal, h.a.osk, h.a.big, h.a.more) = (None, None, false, false);
                }
            }
        }
    }

    #[test]
    fn no_page_leaves_you_stuck() {
        // only a drive that's too small: another one can be looked for
        let mut h = Hand::new(At::Drive, 1366.0, 768.0);
        h.a.drives = Some(Ok(json!({"efi": true, "disks": [{"dev": "/dev/sdb", "id": "x", "size": 8e9, "model": "Stick", "tran": "usb", "tooSmall": true}]})));
        h.look();
        assert!(stops::names().contains(&"redisks".to_string()));
        let _ = act(&mut h.a, "redisks");
        assert!(h.a.drives.is_none(), "it says it's looking");
        // the mouse alone can type: on the page, and a network's password
        h.a.go(At::You);
        let _ = update(&mut h.a, Msg::Board);
        assert_eq!(h.a.osk, Some(F::Full));
        h.a.go(At::Wifi);
        h.a.open_modal(Box_::Password(Net { name: "Casa".into(), signal: 90, locked: true, here: false }));
        let _ = act(&mut h.a, "m-osk");
        assert_eq!(h.a.osk, Some(F::Wifi));
        let _ = act(&mut h.a, "osk-1-0");
        assert_eq!(h.a.wifi_pw, "q");
    }

    #[test]
    fn the_wheel_goes_through_the_page() {
        let mut h = Hand::new(At::Time, 1366.0, 768.0);
        h.a.zones = (0..60).map(|i| format!("Europe/City_{i:02}")).collect();
        h.a.region = "Europe".into();
        h.look();
        let (was, b) = stops::place("tz-Europe/City_40").map(|p| (p.0, p.1.unwrap())).unwrap();
        let p = b.center();
        h.came(&[Event::Mouse(mouse::Event::CursorMoved { position: p }), Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -4.0 } })], p);
        h.look();
        assert!((was.y - stops::place("tz-Europe/City_40").unwrap().0.y - 240.0).abs() < 2.0);
    }
}
