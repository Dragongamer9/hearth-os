//! hearth-memory-app: Hearth Memory, a Hearth Store app (the approved boards docs/mockups/hearth-memory, checklist
//! docs/mockups/checklists/hearth-memory.md). The RAM and the graphics card's memory as one pool, each lending the
//! other what it isn't using (board 01); on a handheld or built-in graphics, how much of the shared memory the graphics
//! may use, with games told the real amount (board 02); your devices helping each other (board 03); and a controller
//! view it switches to by itself when a controller is used (board 04), back with the mouse or touch.
//!
//! Off until you turn it on. Opening it writes none of your settings; only what you press is saved (merged, atomic,
//! with a .bak, never over a file that failed to read). It never restarts the PC by itself, never sends a running
//! program's memory over the network, and the processor always keeps 4 GB.
//!
//!   --page this|devices|settings   that page
//!   --controller / --mouse         the controller view, or the other, whatever is used (pictures)

#[path = "../../oss-kit/debs.rs"]
mod debs;
mod card;
mod games;
mod layer;
mod look;
mod pad;
mod view;

use hearth_ui::app::{self, win};
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::{Element, Subscription, Task};
use look::{Look, GB};
use serde_json::{json, Value};
use std::collections::VecDeque;

pub const APP: &str = "memory";
/// The processor always keeps this much (the boards: "the processor always keeps 4 GB").
pub const KEEP: u64 = 4 * GB;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    This,
    Devices,
    Settings,
}
pub const PAGES: [(Page, &str); 3] = [(Page::This, "This PC"), (Page::Devices, "Your devices"), (Page::Settings, "Settings")];

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Tick,
    Looked(Box<Look>),
    Go(Page),
    Set(&'static str, Value),
    Limit(f32),
    LimitDone,
    Later,
    Restart,
    Restarted(Result<(), String>),
    /// the system-wide graphics layer put on the PC (layer::install_system)
    LayerDone(Result<String, String>),
    Game(String, bool),
    Gamed(Result<(), String>),
    Pick(&'static str),
    Close,
    Pad(pad::Button),
    Key(KEvent),
    Pointer,
    ToastOff,
    Drag,
    Max,
    Min,
    WClose,
    Resize(iced::window::Direction),
}

pub struct App {
    pub describe: hearth_ui::describe::Describe,
    pub p: hearth_ui::Pal,
    pub page: Page,
    pub look: Option<Look>,
    pub looking: bool,
    pub set: Value,
    pub said: String,
    /// the slider while it's being dragged (GB)
    pub limit_drag: Option<f32>,
    /// "Later" pressed: the restart card stays hidden until the limit changes again
    pub later: bool,
    pub history: VecDeque<(f32, f32)>,
    pub pick: Option<&'static str>,
    pub pad: bool,
    pub pad_fixed: bool,
    pub focus: usize,
    pub toast: bool,
}

pub fn fixture() -> bool {
    std::env::var_os("HEARTH_MEMORY_FIXTURE").is_some()
}

pub fn settings() -> Value {
    hearth_oss_kit_a::read_settings(APP)
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let page = match app::arg("--page").as_deref() {
            Some("devices") => Page::Devices,
            Some("settings") => Page::Settings,
            _ => Page::This,
        };
        let forced = if app::flag("--controller") { Some(true) } else if app::flag("--mouse") { Some(false) } else { None };
        let mut a = App {
            describe: hearth_ui::describe::Describe::new(APP, "Hearth Memory").with_pages(view::BLOCKS).with_kit(&view::KIT),
            p: hearth_ui::theme::load(),
            page,
            look: None,
            looking: true,
            set: settings(),
            said: String::new(),
            limit_drag: None,
            later: false,
            history: VecDeque::new(),
            pick: None,
            pad: forced.unwrap_or(false),
            pad_fixed: forced.is_some(),
            focus: 0,
            toast: false,
        };
        // the last 10 minutes, kept in Hearth Memory's own notes (not a setting)
        if !fixture() {
            if let Some(v) = std::fs::read_to_string(look::state_dir().join("history.json")).ok().and_then(|t| serde_json::from_str::<Vec<(u64, f32, f32)>>(&t).ok()) {
                let since = look::now().saturating_sub(600);
                a.history = v.into_iter().filter(|x| x.0 >= since).map(|x| (x.1, x.2)).collect();
            }
        }
        // a Store update brought a new graphics layer: the home-folder copy brought up to it (not a setting); the
        // system-wide one needs the admin password, so you're told and it's put in when you next press its switch
        if !fixture() && layer::is_on() {
            if layer::manifest().is_file() {
                let _ = layer::refresh();
            }
            if layer::system_outdated() && a.b("gamesBorrow", true) && a.on() {
                a.said = "Hearth Memory's graphics layer has an update: turn \"Games may borrow RAM\" off and on to put it in (asks for your admin password).".into();
            }
        }
        pad::PAD_LOOK.store(a.pad, std::sync::atomic::Ordering::Relaxed);
        if app::flag("--controller") && std::env::var_os("HEARTH_MEMORY_TOAST").is_some() {
            a.toast = true;
        }
        (a, look_task())
    }

    pub fn on(&self) -> bool {
        self.b("on", false)
    }
    pub fn b(&self, k: &str, d: bool) -> bool {
        self.set.get(k).and_then(Value::as_bool).unwrap_or(d)
    }
    pub fn n(&self, k: &str, d: u64) -> u64 {
        self.set.get(k).and_then(Value::as_u64).unwrap_or(d)
    }
    pub fn s(&self, k: &str, d: &str) -> String {
        self.set.get(k).and_then(Value::as_str).unwrap_or(d).to_string()
    }

    /// The most graphics may use on shared memory: everything but the processor's 4 GB (more kept on 8 GB devices).
    pub fn limit_max(&self) -> u64 {
        let total = self.look.as_ref().map(|l| l.ram.total).unwrap_or(16 * GB);
        let keep = if total <= 8 * GB { 5 * GB } else { KEEP };
        (total.saturating_sub(keep) / GB).max(2)
    }
    /// The limit picked (GB): the slider, else the saved one, else what's in use now.
    pub fn limit_gb(&self) -> u64 {
        if let Some(d) = self.limit_drag {
            return d.round() as u64;
        }
        let now = self.look.as_ref().and_then(|l| l.shared.as_ref()).map(|s| (s.limit as f64 / GB as f64).round() as u64).unwrap_or(8);
        self.n("limitGb", now).min(self.limit_max())
    }
    pub fn limit_now(&self) -> u64 {
        self.look.as_ref().and_then(|l| l.shared.as_ref()).map(|s| (s.limit as f64 / GB as f64).round() as u64).unwrap_or(0)
    }
    /// A new limit is waiting for a restart.
    pub fn restart_due(&self) -> bool {
        self.look.as_ref().map(|l| l.kind == look::Kind::Shared).unwrap_or(false) && self.set.get("limitGb").is_some() && self.limit_gb() != self.limit_now()
    }
}

/// Any work off the window's thread.
pub fn work<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = T> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("memory-work".into()).spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.expect("Hearth Memory's work stopped") }
}

fn look_task() -> Task<Msg> {
    Task::perform(work(look::look), |l| Msg::Looked(Box::new(l)))
}

fn after(secs: u64, m: Msg) -> Task<Msg> {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let _ = tx.send(());
    });
    Task::perform(async move { rx.await.ok() }, move |_| m.clone())
}

pub fn save(a: &mut App, k: &'static str, v: Value) {
    if fixture() {
        // the pictures: shown, never saved
        if !a.set.is_object() {
            a.set = Value::Object(serde_json::Map::new());
        }
        if let Some(o) = a.set.as_object_mut() {
            o.insert(k.into(), v);
        }
        return;
    }
    let mut m = serde_json::Map::new();
    m.insert(k.to_string(), v);
    if let Err(e) = hearth_oss_kit_a::save_settings(APP, m) {
        a.said = format!("Couldn't save that: {e}");
        return;
    }
    a.set = settings();
}

/// RAM may borrow from the card: hearth-memory-card turned on or off (card.rs; put on the PC with the admin password
/// the first time), off the window's thread. Only when you change one of its settings.
fn card_task(a: &mut App) -> Task<Msg> {
    if fixture() {
        return Task::none();
    }
    let on = a.on() && a.b("ramFromCard", false);
    let gb = a.n("ramFromCardGb", 4).clamp(1, 64);
    let was = a.look.as_ref().map(|l| l.helper.installed).unwrap_or(false);
    if !on && !was {
        return Task::none();
    }
    a.said = if on && !card::installed() { "Putting Hearth Memory's helper on the PC (asks for your admin password once)…".into() } else if on { "Lending the card's spare memory to the RAM…".into() } else { "Giving the card its memory back…".into() };
    Task::perform(work(move || card::turn(on, gb)), Msg::LayerDone)
}

/// Games may borrow RAM: the graphics layer turned on or off for you (layer.rs), and put on the PC when it isn't yet
/// (the administrator's password, off the window's thread). Only when you change one of its settings.
fn layer_task(a: &mut App) -> Task<Msg> {
    if fixture() {
        return Task::none();
    }
    match layer::apply(&a.set) {
        Ok(layer::Next::Done(t)) => a.said = t,
        Ok(layer::Next::Install) => {
            a.said = "Putting Hearth Memory's graphics layer on the PC for every program (asks for your admin password once)…".into();
            let set = a.set.clone();
            return Task::perform(work(move || layer::install_system(&set)), Msg::LayerDone);
        }
        Err(e) => a.said = format!("Programs couldn't be set to borrow RAM: {e}"),
    }
    Task::none()
}

fn keep_history(a: &App) {
    if fixture() {
        return;
    }
    let n = look::now();
    let len = a.history.len() as u64;
    let v: Vec<(u64, f32, f32)> = a.history.iter().enumerate().map(|(i, x)| (n.saturating_sub((len - i as u64) * 5), x.0, x.1)).collect();
    let _ = std::fs::create_dir_all(look::state_dir());
    let _ = hearth_ui::settings_file::write_text(&look::state_dir().join("history.json"), &serde_json::to_string(&v).unwrap_or_default());
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => {
            if let Some(m) = hearth_ui::studio::act(&dm).and_then(view::block_action) {
                return update(a, m);
            }
            return a.describe.update(dm).map(Msg::Describe);
        }
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Tick => {
            if !a.looking && !fixture() {
                a.looking = true;
                return look_task();
            }
        }
        Msg::Looked(l) => {
            a.looking = false;
            if !l.history.is_empty() {
                a.history = l.history.iter().copied().collect();
            } else {
                a.history.push_back(look::point(&l));
                while a.history.len() > 120 {
                    a.history.pop_front();
                }
                if a.history.len() % 6 == 0 {
                    keep_history(a);
                }
            }
            a.look = Some(*l);
        }
        Msg::Go(p) => {
            a.page = p;
            a.focus = 0;
            a.pick = None;
        }
        Msg::Set(k, v) => {
            a.pick = None;
            save(a, k, v);
            let mut t = if matches!(k, "on" | "gamesBorrow" | "gamesBorrowGb") { layer_task(a) } else { Task::none() };
            if matches!(k, "on" | "ramFromCard" | "ramFromCardGb") {
                t = Task::batch([t, card_task(a)]);
            }
            if k == "on" && !a.on() {
                a.said = "Hearth Memory is off: everything is as it was (a new graphics limit goes back after a restart).".into();
            }
            return t;
        }
        Msg::Limit(v) => {
            a.limit_drag = Some(v);
            a.later = false;
        }
        Msg::LimitDone => {
            if let Some(v) = a.limit_drag.take() {
                save(a, "limitGb", json!(v.round() as u64));
                a.later = false;
            }
        }
        Msg::Later => a.later = true,
        Msg::Restart => {
            let Some(l) = a.look.as_ref() else { return Task::none() };
            if fixture() {
                a.said = "(A picture: nothing restarts here.)".into();
                return Task::none();
            }
            if !l.limit_support {
                a.said = "This Hearth OS can't set the graphics limit yet: it comes with the next Hearth OS update (the boot menu is Hearth OS's own). Your choice is saved for then.".into();
                return Task::none();
            }
            let gb = a.limit_gb();
            a.said = "Setting it for the next start (the old one stays in the boot menu)…".into();
            return Task::perform(
                work(move || {
                    let o = hearth_ui::run::blocking(&["pkexec".into(), "/usr/libexec/nimbus/hearth-admin".into(), "memory-limit".into(), gb.to_string()]);
                    if !o.ok {
                        return Err(o.why());
                    }
                    // pressed by you: only now does the PC restart
                    let r = hearth_ui::run::blocking(&["systemctl".into(), "reboot".into()]);
                    if r.ok {
                        Ok(())
                    } else {
                        Err(r.why())
                    }
                }),
                Msg::Restarted,
            );
        }
        Msg::Restarted(r) => {
            if let Err(e) = r {
                a.said = format!("Nothing changed: {e}");
            }
        }
        Msg::LayerDone(r) => {
            a.said = match r {
                Ok(t) => t,
                Err(e) => format!("Programs couldn't be set to borrow RAM: {e}"),
            };
        }
        Msg::Game(exe, on) => {
            if fixture() {
                if let Some(g) = a.look.as_mut().and_then(|l| l.games.iter_mut().find(|g| g.exe == exe)) {
                    g.fixed = on;
                }
                return Task::none();
            }
            let name = a.look.as_ref().and_then(|l| l.games.iter().find(|g| g.exe == exe)).map(|g| g.name.clone()).unwrap_or_default();
            return Task::perform(work(move || games::set(&exe, &name, on)), Msg::Gamed);
        }
        Msg::Gamed(r) => {
            a.said = match r {
                Ok(()) => "Done: the game sees it the next time it starts.".into(),
                Err(e) => e,
            };
            a.looking = true;
            return look_task();
        }
        Msg::Pick(k) => a.pick = if a.pick == Some(k) { None } else { Some(k) },
        Msg::Close => a.pick = None,
        Msg::Pad(b) => return view::pad_press(a, b),
        Msg::Key(ev) => return key(a, ev),
        Msg::Pointer => {
            if a.pad && !a.pad_fixed && pad::desk_in_use() {
                return set_look(a, false);
            }
        }
        Msg::ToastOff => a.toast = false,
        Msg::Drag => return win::drag(),
        Msg::Max => return win::toggle_maximize(),
        Msg::Min => return win::minimize(),
        Msg::WClose => {
            keep_history(a);
            return win::close();
        }
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

pub fn set_look(a: &mut App, pad_on: bool) -> Task<Msg> {
    if a.pad == pad_on {
        return Task::none();
    }
    a.pad = pad_on;
    pad::PAD_LOOK.store(pad_on, std::sync::atomic::Ordering::Relaxed);
    if pad_on {
        a.focus = 0;
        a.toast = true;
        return after(6, Msg::ToastOff);
    }
    a.toast = false;
    Task::none()
}

fn key(a: &mut App, ev: KEvent) -> Task<Msg> {
    let KEvent::KeyPressed { key, modifiers, .. } = ev else { return Task::none() };
    if let Some(dm) = hearth_ui::arrange::arrange_key(&a.describe, &key, modifiers) {
        return a.describe.update(dm).map(Msg::Describe);
    }
    let mut t = Task::none();
    if a.pad && !a.pad_fixed && pad::desk_in_use() {
        t = set_look(a, false);
    }
    match key.as_ref() {
        Key::Named(Named::Escape) => a.pick = None,
        Key::Named(Named::F5) => return update(a, Msg::Tick),
        _ => {}
    }
    t
}

fn subscription(_a: &App) -> Subscription<Msg> {
    Subscription::batch([
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        iced::keyboard::listen().map(Msg::Key),
        Subscription::run(pad::presses).map(Msg::Pad),
        hearth_ui::focus::watch(),
        iced::time::every(std::time::Duration::from_secs(5)).map(|_| Msg::Tick),
        iced::event::listen_with(|e, _, _| match e {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { .. }) | iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) | iced::Event::Touch(_) => Some(Msg::Pointer),
            _ => None,
        }),
    ])
}

fn shown(a: &App) -> Element<'_, Msg> {
    view::view(a)
}

fn main() -> iced::Result {
    // hearth-memory-card (this same program, put on the PC): its own commands, no window
    if let Some(code) = card::cli() {
        std::process::exit(code);
    }
    if app::handle_cli("hearth-memory-app", "Hearth Memory: the RAM and the graphics memory lending each other what they aren't using.\n  --page this|devices|settings\n  --controller / --mouse   the controller view, or the other, whatever is used") {
        return Ok(());
    }
    iced::application(App::new, update, shown)
        .title(|_: &App| "Hearth Memory".to_string())
        .subscription(subscription)
        .theme(|a: &App| app::iced_theme(&a.p))
        .window(app::window("hearth-memory", (1400.0, 900.0), (980.0, 640.0)))
        .default_font(app::INTER)
        .run()
}
