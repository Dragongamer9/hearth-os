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

mod games;
mod link;
mod look;
mod pad;
mod system;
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
    Game(String, bool),
    Gamed(Result<(), String>),
    Pick(&'static str),
    Close,
    /// Hearth Memory's helper put on the system (once, with the administrator's password), or its newer copy
    Install,
    Installed(Result<(), String>),
    /// one of the helper's commands finished: what to say
    Applied(Result<String, String>),
    /// the card tier turned itself off; on again
    Resume,
    /// one of Hearth Link's memory commands (memory.send.now)
    LinkCall(&'static str),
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
    /// a controller was used: the item it's on is ringed (red flag 21); the mouse or touch hides the ring
    pub ring: bool,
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
            // the controller look was retired (the owner, Dec 5): --controller only rings the first item
            pad: false,
            pad_fixed: forced.is_some(),
            focus: 0,
            toast: false,
            ring: app::flag("--controller"),
        };
        // the last 10 minutes, kept in Hearth Memory's own notes (not a setting)
        if !fixture() {
            if let Some(v) = std::fs::read_to_string(look::state_dir().join("history.json")).ok().and_then(|t| serde_json::from_str::<Vec<(u64, f32, f32)>>(&t).ok()) {
                let since = look::now().saturating_sub(600);
                a.history = v.into_iter().filter(|x| x.0 >= since).map(|x| (x.1, x.2)).collect();
            }
        }
        pad::PAD_LOOK.store(a.pad, std::sync::atomic::Ordering::Relaxed);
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
        if let Some(hi) = self.look.as_ref().and_then(|l| l.sys["limit"]["hi"].as_u64()) {
            return hi + self.bios_gb();
        }
        let total = self.look.as_ref().map(|l| l.ram.total).unwrap_or(16 * GB);
        let keep = if total <= 8 * GB { 5 * GB } else { KEEP };
        (total.saturating_sub(keep) / GB).max(2)
    }
    /// The BIOS's slice (GB), which counts towards what graphics may use on shared memory.
    pub fn bios_gb(&self) -> u64 {
        self.look.as_ref().and_then(|l| l.shared.as_ref()).map(|s| (s.bios as f64 / GB as f64).round() as u64).unwrap_or(0)
    }
    /// The limit picked (GB, the BIOS's slice included): the slider, else what you picked, else what's in use now.
    pub fn limit_gb(&self) -> u64 {
        if let Some(d) = self.limit_drag {
            return d.round() as u64;
        }
        self.n("limitGb", self.limit_now()).min(self.limit_max())
    }
    /// What graphics may use in this start (GB, the BIOS's slice included), read live.
    pub fn limit_now(&self) -> u64 {
        self.look.as_ref().and_then(|l| l.shared.as_ref()).map(|s| (s.limit as f64 / GB as f64).round() as u64).unwrap_or(0)
    }
    /// A new limit (or the old one back) is set for the next start: the helper's saved limit isn't this start's.
    pub fn restart_due(&self) -> bool {
        let Some(l) = self.look.as_ref() else { return false };
        let set = l.sys["limit"]["gb"].as_u64().unwrap_or(0);
        let now = l.sys["limit"]["nowGb"].as_u64().unwrap_or(0);
        l.sys["limit"]["supported"] == true && set != now
    }
    /// The card is a Radeon card whose overflow in RAM Hearth can limit (Games may borrow RAM).
    pub fn games_limit_here(&self) -> bool {
        self.look.as_ref().map(|l| l.sys["limit"]["kind"] == "card" && l.sys["limit"]["supported"] == true).unwrap_or(false)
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
    }
    a.set = settings();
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
            if k == "on" && !a.on() {
                a.said = "Hearth Memory is off: everything goes back as it was (a graphics limit after a restart).".into();
            }
            return apply(a, k);
        }
        Msg::Install => {
            if fixture() {
                a.said = "(A picture: nothing is installed here.)".into();
                return Task::none();
            }
            a.said = "Putting Hearth Memory's helper on this device (the administrator's password, once)…".into();
            return Task::perform(work(system::install), Msg::Installed);
        }
        Msg::Installed(r) => {
            a.said = match r {
                Ok(()) => "Hearth Memory's helper is installed. Nothing is on until you turn it on.".into(),
                Err(e) => format!("The helper wasn't installed: {e}. Press Set up to try again."),
            };
            a.looking = true;
            return look_task();
        }
        Msg::Applied(r) => {
            match r {
                Ok(s) if s.is_empty() => {}
                Ok(s) => a.said = s,
                Err(e) => a.said = format!("Nothing changed: {e}"),
            }
            a.looking = true;
            return look_task();
        }
        Msg::Resume => return root(a, vec!["card".into(), "resume".into()], "RAM may borrow from the card again."),
        Msg::LinkCall(cmd) => {
            if fixture() {
                return Task::none();
            }
            return Task::perform(work(move || link::call(cmd).map(|_| "Sending this device's caches now.".to_string())), Msg::Applied);
        }
        Msg::Limit(v) => {
            a.limit_drag = Some(v);
            a.later = false;
        }
        Msg::LimitDone => {
            if let Some(v) = a.limit_drag.take() {
                save(a, "limitGb", json!(v.round() as u64));
                a.later = false;
                return apply(a, "limitGb");
            }
        }
        Msg::Later => a.later = true,
        Msg::Restart => {
            if fixture() {
                a.said = "(A picture: nothing restarts here.)".into();
                return Task::none();
            }
            if !a.restart_due() {
                a.said = "Nothing waits for a restart.".into();
                return Task::none();
            }
            a.said = "Restarting (you pressed Restart now)…".into();
            // pressed by you: only now does the PC restart (red flag 14: never by itself)
            return Task::perform(
                work(|| {
                    let r = hearth_ui::run::blocking_here(&["systemctl".into(), "reboot".into()]);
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
            a.ring = false;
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

/// One of the helper's commands as root, then the page read again.
fn root(a: &mut App, args: Vec<String>, ok: &'static str) -> Task<Msg> {
    if fixture() {
        return Task::none();
    }
    if !system::installed() {
        a.said = "That needs Hearth Memory's helper: press Set up (the administrator's password, once).".into();
        return Task::none();
    }
    Task::perform(
        work(move || {
            let r: Vec<&str> = args.iter().map(String::as_str).collect();
            system::run(&r).map(|_| ok.to_string())
        }),
        Msg::Applied,
    )
}

/// What a setting changes on the system (only while Hearth Memory is on, only what the device can do).
fn apply(a: &mut App, k: &str) -> Task<Msg> {
    let Some(l) = a.look.clone() else { return Task::none() };
    let mut ts: Vec<Task<Msg>> = Vec::new();
    for (args, ok) in plan(&a.set, &l.sys, k) {
        ts.push(root(a, args, ok));
    }
    if matches!(k, "on" | "ithilThere" | "sendTo") && !fixture() {
        let dev = ithil_to(&a.set);
        ts.push(Task::perform(work(move || set_heavy_work(&dev)), Msg::Applied));
    }
    Task::batch(ts)
}

/// Where Ithil's model work goes (Hearth's AI engines list, which her app reads): the picked device while Hearth
/// Memory is on and "Ithil's model too" is, else "" (her own device again).
pub fn ithil_to(set: &Value) -> String {
    let on = set.get("on").and_then(Value::as_bool).unwrap_or(false) && set.get("ithilThere").and_then(Value::as_bool).unwrap_or(false);
    if on { set.get("sendTo").and_then(Value::as_str).unwrap_or("").to_string() } else { String::new() }
}

fn set_heavy_work(dev: &str) -> Result<String, String> {
    // only a change is written (red flag 9: nothing saved for nothing, and no file made just to say "off")
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| hearth_ui::paths::home().join(".config"));
    let f = base.join("nimbus/ai-engines.json");
    let now = if f.exists() { hearth_ui::settings_file::read_json(&f)["heavyWork"]["device"].as_str().unwrap_or("").to_string() } else { String::new() };
    if now == dev {
        return Ok(String::new());
    }
    let o = hearth_ui::run::blocking_here(&["python3".into(), "-I".into(), hearth_ui::run::shell_helper("hearth_ai_engines.py"), "set".into(), "heavyWork".into(), dev.to_string()]);
    if o.ok && !o.out.starts_with("error") {
        Ok(if dev.is_empty() { "Ithil's model runs on her own device again.".into() } else { format!("Ithil's model work goes to {dev} now.") })
    } else {
        Err(format!("Hearth's AI engines list couldn't be changed ({}); it needs Mantel's update from the Hearth Store", o.why().trim_start_matches("error: ")))
    }
}

/// The helper's commands that put the settings `set` in place, given its live status `sys` (after `k` changed; "*" for
/// everything). Pure, so it's tested.
pub fn plan(set: &Value, sys: &Value, k: &str) -> Vec<(Vec<String>, &'static str)> {
    let b = |key: &str, d: bool| set.get(key).and_then(Value::as_bool).unwrap_or(d);
    let n = |key: &str, d: u64| set.get(key).and_then(Value::as_u64).unwrap_or(d);
    let on = b("on", false);
    let all = k == "*";
    let mut out = Vec::new();
    if (all || matches!(k, "on" | "ramFromCard" | "ramFromCardGb")) && sys["card"]["supported"] == true {
        let running_gb = sys["card"]["gb"].as_u64().unwrap_or(0);
        if on && b("ramFromCard", false) {
            let gb = n("ramFromCardGb", 4).clamp(2, 8);
            if !(all && sys["card"]["on"] == true && running_gb == gb) {
                out.push((vec!["card".to_string(), "on".into(), gb.to_string()], "RAM may borrow from the card now: only memory the card isn't using."));
            }
        } else if sys["card"]["on"] == true {
            out.push((vec!["card".to_string(), "off".into()], "RAM no longer borrows from the card: its memory was given back first."));
        }
    }
    if (all || matches!(k, "on" | "limitGb" | "gamesBorrow" | "gamesBorrowGb")) && sys["limit"]["supported"] == true {
        let cur = sys["limit"]["gb"].as_u64().unwrap_or(0);
        let bios = (sys["limit"]["bios"].as_u64().unwrap_or(0) as f64 / GB as f64).round() as u64;
        let want = if !on {
            0
        } else if sys["limit"]["kind"] == "apu" {
            match set.get("limitGb").and_then(Value::as_u64) {
                Some(total) => total.saturating_sub(bios),
                None => cur,
            }
        } else if b("gamesBorrow", false) {
            n("gamesBorrowGb", 8)
        } else {
            0
        };
        // the same as Linux's own (nothing set, and the picked limit is what this start has): nothing to change
        let live = (sys["limit"]["gttNow"].as_u64().unwrap_or(0) as f64 / GB as f64).round() as u64;
        if want != cur && !(cur == 0 && want == live) {
            if want == 0 {
                out.push((vec!["limit".to_string(), "off".into()], "The graphics limit goes back to Linux's own after a restart."));
            } else {
                out.push((vec!["limit".to_string(), want.to_string()], "Set for the next start: the old setting stays in the boot menu."));
            }
        }
    }
    out
}

/// `hearth-memory-app --apply` (Settings' pages, after they save): the saved settings put in place through the helper;
/// one JSON line.
fn apply_cli() {
    let set = settings();
    let sys = system::status();
    let mut said = Vec::new();
    for (args, ok) in plan(&set, &sys, "*") {
        let r: Vec<&str> = args.iter().map(String::as_str).collect();
        match system::run(&r) {
            Ok(_) => said.push(ok.to_string()),
            Err(e) => {
                println!("{}", json!({"ok": false, "error": e}));
                std::process::exit(1);
            }
        }
    }
    let _ = set_heavy_work(&ithil_to(&set));
    println!("{}", json!({"ok": true, "said": said.join(" ")}));
}

pub fn set_look(a: &mut App, pad_on: bool) -> Task<Msg> {
    // The owner, Dec 5, 2026: "remove the controller look from all the apps they just suck". A controller still moves
    // around the normal look (red flag 21); it never switches to the controller look any more.
    let _ = pad_on;
    let pad_on = false;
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

/// What it shows, with what's pressed in it told to the one log.
fn told(a: &App) -> Element<'_, Msg> {
    hearth_ui::said::watch(shown(a))
}

fn shown(a: &App) -> Element<'_, Msg> {
    view::view(a)
}

fn main() -> iced::Result {
    if app::flag("--apply") {
        apply_cli();
        return Ok(());
    }
    if app::handle_cli("hearth-memory-app", "Hearth Memory: the RAM and the graphics memory lending each other what they aren't using.\n  --page this|devices|settings\n  --controller / --mouse   the item a controller is on ringed, or not\n  --apply                  the saved settings put in place (Settings' pages); one JSON line") {
        return Ok(());
    }
    iced::application(App::new, update, told)
        .title(|_: &App| hearth_ui::words::shown("Hearth Memory".to_string().into()).into_owned())
        .subscription(subscription)
        .theme(|a: &App| app::iced_theme(&a.p))
        .window(app::window("hearth-memory", (1400.0, 900.0), (980.0, 640.0)))
        .default_font(app::INTER)
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_puts_only_what_changed_in_place() {
        let card = json!({"card": {"supported": true, "on": false}, "limit": {"supported": false}});
        // off: nothing turns on
        assert!(plan(&json!({"ramFromCard": true}), &card, "*").is_empty());
        let p = plan(&json!({"on": true, "ramFromCard": true, "ramFromCardGb": 6}), &card, "*");
        assert_eq!(p[0].0, vec!["card", "on", "6"]);
        // running as set already: nothing again
        let running = json!({"card": {"supported": true, "on": true, "gb": 6}, "limit": {"supported": false}});
        assert!(plan(&json!({"on": true, "ramFromCard": true, "ramFromCardGb": 6}), &running, "*").is_empty());
        // Hearth Memory turned off: the card gives its memory back
        assert_eq!(plan(&json!({"on": false, "ramFromCard": true}), &running, "on")[0].0, vec!["card", "off"]);
        // a device that can't: nothing asked of the helper
        let cant = json!({"card": {"supported": false}, "limit": {"supported": false}});
        assert!(plan(&json!({"on": true, "ramFromCard": true, "gamesBorrow": true}), &cant, "*").is_empty());
    }

    #[test]
    fn ithil_goes_only_where_you_said() {
        assert_eq!(ithil_to(&json!({"on": true, "ithilThere": true, "sendTo": "chris-hearth"})), "chris-hearth");
        assert_eq!(ithil_to(&json!({"on": false, "ithilThere": true, "sendTo": "chris-hearth"})), "");
        assert_eq!(ithil_to(&json!({"on": true, "ithilThere": false, "sendTo": "chris-hearth"})), "");
    }

    #[test]
    fn plan_for_the_graphics_limit() {
        let apu = json!({"card": {"supported": false}, "limit": {"supported": true, "kind": "apu", "gb": 0, "bios": 1073741824u64, "gttNow": 7516192768u64}});
        // 10 GB picked with a 1 GB BIOS slice: 9 GB of RAM for the graphics
        assert_eq!(plan(&json!({"on": true, "limitGb": 10}), &apu, "limitGb")[0].0, vec!["limit", "9"]);
        // the same as this start already has: nothing
        assert!(plan(&json!({"on": true, "limitGb": 8}), &apu, "limitGb").is_empty());
        // off puts it back
        let set = json!({"card": {"supported": false}, "limit": {"supported": true, "kind": "apu", "gb": 9, "bios": 1073741824u64}});
        assert_eq!(plan(&json!({"on": false, "limitGb": 10}), &set, "on")[0].0, vec!["limit", "off"]);
        // a Radeon card: games may borrow up to the picked amount
        let card = json!({"card": {"supported": false}, "limit": {"supported": true, "kind": "card", "gb": 0, "gttNow": 17179869184u64}});
        assert_eq!(plan(&json!({"on": true, "gamesBorrow": true, "gamesBorrowGb": 8}), &card, "gamesBorrow")[0].0, vec!["limit", "8"]);
    }
}
