//! hearth-cooler-screen-app: Hearth Cooler Screen, a Hearth Store app for a cooler's own little screen (the approved
//! boards docs/mockups/cooler-screen, checklist docs/mockups/checklists/cooler-screen.md): the faces taking turns
//! (board 2), the Temperatures face's choices (board 3), game stats while you play (board 4), warnings when something
//! gets hot (board 5) and the screen's own settings (board 6). Off until you turn it on; opening it writes nothing.
//! Every row works with a controller alone (Up/Down, A, Left/Right, B, LB/RB, X), the mouse, keys and touch.
//!
//!   --page faces|temps|picture|ithil|playing|warnings|screen|about   that page
//!   --show                                                      the user service: the faces on the cooler's screen

mod pad;
mod view;

use hearth_cooler_screen::conf::{self, Conf};
use hearth_cooler_screen::data::{Data, Reader};
use hearth_cooler_screen::face;
use hearth_cooler_screen::warn::{Hot, Watch};
use hearth_cooler_screen::{screen, show};
use hearth_ui::app::{self, win};
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::{Element, Subscription, Task};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Faces,
    Playing,
    Warnings,
    Screen,
    About,
}
pub const PAGES: [(Page, &str); 5] = [(Page::Faces, "Faces"), (Page::Playing, "While you play"), (Page::Warnings, "Warnings"), (Page::Screen, "Screen"), (Page::About, "About")];

/// A list to pick from (a ▾'s choices).
#[derive(Debug, Clone)]
pub struct Chooser {
    pub title: String,
    pub key: &'static str,
    pub opts: Vec<(String, Value)>,
    pub now: Value,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Describe(hearth_ui::describe::DMsg),
    Theme,
    Tick,
    Go(Page),
    /// a face's own page (Faces › Temperatures)
    Open(String),
    Back,
    Set(&'static str, Value),
    /// several keys at once (Dim at night's times)
    SetMany(Value),
    /// a face taking turns or not
    FaceOn(String),
    /// a list's item in or out (along the bottom, what While you play shows)
    ListItem(&'static str, String),
    Grab(usize),
    Over(usize),
    Drop,
    Choose(Chooser),
    Close,
    Slide(&'static str, f32),
    SlideDone,
    PickPicture,
    Picked(Option<String>),
    Power(bool),
    Powered(bool, Result<(), String>),
    LookAgain,
    /// Try Hearth's gamescope again in Game Mode (the session's failure mark goes)
    GamescopeAgain,
    /// Hearth Store › Hearth parts (the Session part carries Hearth's gamescope)
    OpenStoreParts,
    Looked(Vec<screen::Out>),
    ShowNow,
    OpenSettings,
    Pad(pad::Button),
    Key(KEvent),
    Focus(usize),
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
    /// a face's own page, open over Faces
    pub detail: Option<String>,
    pub conf: Conf,
    pub reader: Reader,
    pub watch: Watch,
    pub data: Data,
    pub hot: Option<Hot>,
    /// what the service says it shows ($XDG_RUNTIME_DIR/hearth/cooler-screen.json), when it's 5 s old or newer
    pub status: Value,
    pub preview: Option<iced::widget::image::Handle>,
    pub minis: Vec<(String, iced::widget::image::Handle)>,
    /// Faces › Ithil's "Both looks, both styles": her room in each look and style (made once)
    pub looks: Vec<iced::widget::image::Handle>,
    minis_at: u64,
    pub outs: Vec<screen::Out>,
    pub chooser: Option<Chooser>,
    pub drag: Option<usize>,
    pub slide: Option<(&'static str, f32)>,
    pub focus: usize,
    pub said: String,
    pub busy: bool,
    pic_path: String,
    pic: Vec<(Vec<u8>, u32)>,
    pub pic_err: String,
    ticks: u64,
    /// what the preview was last drawn from
    drawn: String,
}

/// Runs it on its own thread (it may wait on a helper), then answers.
fn off<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = T> + Send + 'static {
    let (tx, rx) = futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("cooler-screen".into()).spawn(move || {
        let _ = tx.send(f());
    });
    async move { rx.await.expect("the helper thread answers") }
}

impl App {
    fn new() -> (App, Task<Msg>) {
        let (page, detail) = match app::arg("--page").as_deref() {
            Some("temps") => (Page::Faces, Some("temps".to_string())),
            Some("picture") => (Page::Faces, Some("picture".to_string())),
            Some("ithil") => (Page::Faces, Some("ithil".to_string())),
            Some("playing") => (Page::Playing, None),
            Some("warnings") => (Page::Warnings, None),
            Some("screen") => (Page::Screen, None),
            Some("about") => (Page::About, None),
            _ => (Page::Faces, None),
        };
        let mut a = App {
            describe: hearth_ui::describe::Describe::new("cooler-screen", "Hearth Cooler Screen").with_pages(view::BLOCKS).with_kit(&view::KIT),
            p: hearth_ui::theme::load(),
            page,
            detail,
            conf: Conf::load(),
            reader: Reader::new(),
            watch: Watch::default(),
            data: Data::default(),
            hot: None,
            status: Value::Null,
            preview: None,
            minis: Vec::new(),
            looks: Vec::new(),
            minis_at: 0,
            outs: Vec::new(),
            chooser: None,
            drag: None,
            slide: None,
            focus: 0,
            said: String::new(),
            busy: false,
            pic_path: String::new(),
            pic: Vec::new(),
            pic_err: String::new(),
            ticks: 0,
            drawn: String::new(),
        };
        refresh(&mut a);
        (a, Task::perform(off(screen::outputs), Msg::Looked))
    }
}

/// The service's word on what shows (only when it's fresh: red flag 18, never an old guess).
fn read_status() -> Value {
    if let Some(f) = std::env::var_os("HEARTH_COOLER_STATUS") {
        return std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    }
    let v: Value = std::fs::read_to_string(show::status_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let at = v.get("at").and_then(|x| x.as_i64()).unwrap_or(0);
    if hearth_cooler_screen::data::now_secs() * 1000 - at > 6000 {
        return Value::Null;
    }
    v
}

/// Which face the preview shows on this page.
pub fn preview_face(a: &App) -> Option<String> {
    match (a.page, &a.detail) {
        (Page::Faces, Some(f)) => Some(f.clone()),
        (Page::Faces, None) => Some(a.status.get("face").and_then(|f| f.as_str()).map(str::to_string).unwrap_or_else(|| show::pick(&a.conf, &a.data, a.hot.is_some(), a.ticks).0)),
        (Page::Playing, _) => Some("game".into()),
        (Page::Warnings, _) => Some("temps".into()),
        _ => None,
    }
}

fn handle(pm: &tiny_skia::Pixmap) -> iced::widget::image::Handle {
    iced::widget::image::Handle::from_rgba(pm.width(), pm.height(), pm.data().to_vec())
}

/// Reads the PC again and draws the preview (and, every 5 s, the faces' small pictures).
fn refresh(a: &mut App) {
    if a.conf.picture != a.pic_path {
        a.pic_path = a.conf.picture.clone();
        (a.pic, a.pic_err) = if a.pic_path.is_empty() { (Vec::new(), String::new()) } else { match face::load_picture(&a.pic_path) { Ok(p) => (p, String::new()), Err(e) => (Vec::new(), e) } };
    }
    // what this page shows (every face only when the small pictures are drawn again, every 5 s)
    let minis_due = a.minis.is_empty() || a.ticks >= a.minis_at + 30;
    let shown = preview_face(a).unwrap_or_default();
    let want: Vec<&str> = if minis_due { conf::FACES.iter().map(|f| f.0).collect() } else { vec![shown.as_str(), "clock"] };
    a.data = a.reader.read(&want);
    a.hot = a.watch.check(&a.conf, &a.data).0;
    a.status = read_status();
    let accent = face::accent_of(&a.p);
    let name = std::path::Path::new(&a.conf.picture).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let pic = a.pic.first().map(|p| p.0.as_slice());
    let moves = a.pic.len() > 1;
    // drawn again only when something it shows changed (red flag 19: nothing redrawn at rest)
    let mut same = a.data.clone();
    same.now /= 60;
    // (Ithil's bubble and what she's doing change within a minute)
    let key = format!("{:?}{:?}{:?}{:?}{:?}{}{}{}", same, preview_face(a), a.hot, a.page, a.conf, a.p.accent.r, hearth_cooler_screen::room::says_now(&a.conf, &a.data), hearth_cooler_screen::room::art_name(&a.conf, &a.data));
    // Faces › Ithil's four small pictures, made the first time it opens (nothing held for them until then)
    if a.detail.as_deref() == Some("ithil") && a.looks.is_empty() {
        a.looks = ["real-orange-say", "real-black-say", "anime-orange-evening", "anime-black-evening"].iter().filter_map(|n| hearth_cooler_screen::room::art(n)).map(|px| iced::widget::image::Handle::from_rgba(hearth_cooler_screen::W, hearth_cooler_screen::H, px.to_vec())).collect();
    }
    // nothing changed: nothing drawn again, the small pictures neither (red flag 19: no CPU at rest)
    if key == a.drawn && !a.minis.is_empty() {
        if minis_due {
            a.minis_at = a.ticks;
        }
        return;
    }
    a.drawn = key;
    if let Some(f) = preview_face(a) {
        // Warnings' picture: what shows when the CPU passes its limit (5 °C over it)
        let (data, sample) = if a.page == Page::Warnings {
            let mut d = a.data.clone();
            d.cpu_t = Some(a.conf.cpu_hot + 5.0);
            d.coolant_t = d.coolant_t.map(|c| c.max(a.conf.coolant_hot));
            (d, Some(Hot::Part("CPU", a.conf.cpu_hot + 5.0)))
        } else {
            (a.data.clone(), None)
        };
        let hot = if a.page == Page::Warnings { sample.as_ref() } else { a.hot.as_ref() };
        let ctx = face::Ctx { conf: &a.conf, data: &data, accent, hot, picture: pic, picture_name: &name, picture_moves: moves };
        a.preview = Some(handle(&face::draw(&f, &ctx, 100, false)));
    }
    if minis_due {
        a.minis_at = a.ticks;
        let ctx = face::Ctx { conf: &a.conf, data: &a.data, accent, hot: None, picture: pic, picture_name: "", picture_moves: false };
        a.minis = conf::FACES.iter().map(|(id, _, _)| (id.to_string(), handle(&face::draw(id, &ctx, 100, false)))).collect();
    }
}

fn save(a: &mut App, keys: Value) {
    match conf::save(keys) {
        Ok(()) => a.said.clear(),
        Err(e) => a.said = format!("Couldn't save that: {e}"),
    }
    a.conf = Conf::load();
    a.minis.clear();
    refresh(a);
}

fn open_chooser(a: &mut App, c: Chooser) {
    a.chooser = Some(c);
}

fn pick_from(a: &mut App, dir: i32) {
    // Left/Right on a ▾: the next choice without opening the list
    let rows = view::rows(a);
    if let Some(r) = rows.get(a.focus) {
        if let Some(m) = if dir < 0 { r.left.clone() } else { r.right_msg.clone() } {
            let _ = update(a, m);
        }
    }
}

pub fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Describe(dm) => {
            if let Some(m) = hearth_ui::studio::act(&dm).and_then(view::block_action) {
                return update(a, m);
            }
            return a.describe.update(dm).map(Msg::Describe);
        }
        Msg::Theme => {
            a.p = hearth_ui::theme::load();
            a.minis.clear();
            refresh(a);
        }
        Msg::Tick => {
            a.ticks += every_secs(a);
            let at = a.conf.clone();
            a.conf = Conf::load();
            if a.conf != at {
                a.minis.clear();
            }
            refresh(a);
        }
        Msg::Go(p) => {
            a.page = p;
            a.detail = None;
            a.focus = 0;
            a.chooser = None;
            refresh(a);
        }
        Msg::Open(f) => {
            if f == "game" {
                return update(a, Msg::Go(Page::Playing));
            }
            a.detail = Some(f);
            a.focus = 0;
            refresh(a);
        }
        Msg::Back => {
            if a.chooser.is_some() {
                a.chooser = None;
            } else if a.detail.is_some() {
                a.detail = None;
                a.focus = 0;
                refresh(a);
            }
        }
        Msg::Set(k, v) => {
            a.chooser = None;
            save(a, json!({ k: v }));
        }
        Msg::SetMany(v) => {
            a.chooser = None;
            save(a, v);
        }
        Msg::FaceOn(f) => {
            let v = conf::toggled(&a.conf.off, &f);
            save(a, json!({ "off": v }));
        }
        Msg::ListItem(k, id) => {
            let list = if k == "bottom" { a.conf.bottom.clone() } else { a.conf.game_show.clone() };
            // keep the boards' order whatever order they were ticked in
            let mut v: Vec<String> = conf::toggled(&list, &id).as_array().map(|x| x.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let order: Vec<&str> = if k == "bottom" { conf::BOTTOM.iter().map(|b| b.0).collect() } else { conf::GAME.iter().map(|g| g.0).collect() };
            v.sort_by_key(|x| order.iter().position(|o| o == x).unwrap_or(99));
            save(a, json!({ k: v }));
        }
        Msg::Grab(i) => a.drag = Some(i),
        Msg::Over(j) => {
            if let Some(i) = a.drag {
                if i != j && i < a.conf.order.len() && j < a.conf.order.len() {
                    let f = a.conf.order.remove(i);
                    a.conf.order.insert(j, f);
                    a.drag = Some(j);
                }
            }
        }
        Msg::Drop => {
            if a.drag.take().is_some() {
                let order = a.conf.order.clone();
                save(a, json!({ "faces": order }));
            }
        }
        Msg::Choose(c) => open_chooser(a, c),
        Msg::Close => {
            a.chooser = None;
            a.drag = None;
        }
        Msg::Slide(k, v) => a.slide = Some((k, v)),
        Msg::SlideDone => {
            if let Some((k, v)) = a.slide.take() {
                // sliders show the person's unit; the file keeps °C (brightness is a %)
                let stored = if k == "brightness" { v.round() as f64 } else if a.conf.unit_f { ((v as f64 - 32.0) * 5.0 / 9.0 * 10.0).round() / 10.0 } else { v.round() as f64 };
                save(a, json!({ k: stored }));
            }
        }
        Msg::PickPicture => return Task::perform(hearth_oss_kit_a::pick_file("A picture or GIF for the cooler's screen", &["*.png", "*.jpg", "*.jpeg", "*.gif", "*.webp"]), Msg::Picked),
        Msg::Picked(p) => {
            if let Some(p) = p {
                match face::load_picture(&p) {
                    Ok(_) => save(a, json!({ "picture": p })),
                    Err(e) => a.said = e,
                }
            }
        }
        Msg::Power(on) => {
            a.busy = true;
            if let Err(e) = conf::save(json!({ "on": on })) {
                a.busy = false;
                a.said = format!("Couldn't save that: {e}");
                return Task::none();
            }
            a.conf = Conf::load();
            return Task::perform(off(move || show::set_service(on)), move |r| Msg::Powered(on, r));
        }
        Msg::Powered(on, r) => {
            a.busy = false;
            match r {
                Ok(()) => a.said = if on { "On: your faces show on the cooler's screen".into() } else { "Off: the cooler's screen is off".into() },
                Err(e) => {
                    // not left saying On when it isn't (red flag 18): the switch goes back, and says why
                    let _ = conf::save(json!({ "on": !on }));
                    a.conf = Conf::load();
                    a.said = e;
                }
            }
        }
        Msg::LookAgain => {
            a.said.clear();
            let on = a.conf.on;
            return Task::perform(
                off(move || {
                    if on {
                        let _ = show::set_service(true);
                    }
                    screen::outputs()
                }),
                Msg::Looked,
            );
        }
        Msg::Looked(o) => {
            a.outs = o;
            a.status = read_status();
        }
        Msg::ShowNow => {
            // X: the face on this page goes on the cooler now (the faces taking turns start from it)
            if let Some(f) = preview_face(a) {
                if f != "game" && a.conf.order.iter().any(|x| *x == f) {
                    let mut order = a.conf.order.clone();
                    order.retain(|x| *x != f);
                    order.insert(0, f.clone());
                    let mut off = a.conf.off.clone();
                    off.retain(|x| *x != f);
                    save(a, json!({ "faces": order, "off": off }));
                    a.said = format!("{} shows on the cooler now", conf::FACES.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or("It"));
                    // the service starts its turns again from the first face
                    let _ = std::process::Command::new("systemctl").args(["--user", "restart", show::UNIT]).spawn().map(hearth_ui::run::reap);
                    return Task::none();
                }
            }
            // a page with no face of its own (While you play with no game running, Screen, About): the faces start
            // again on the cooler from the first one (what While you play shows comes back by itself with a game)
            if let Some(first) = a.conf.order.iter().find(|f| !a.conf.off.contains(f) && f.as_str() != "game") {
                a.said = format!("{} shows on the cooler now", conf::FACES.iter().find(|x| x.0 == first.as_str()).map(|x| x.1).unwrap_or("Your first face"));
                let _ = std::process::Command::new("systemctl").args(["--user", "restart", show::UNIT]).spawn().map(hearth_ui::run::reap);
            } else {
                a.said = "Every face is off: turn one on in Faces to show it on the cooler".into();
            }
        }
        Msg::GamescopeAgain => {
            a.said.clear();
            if let Err(e) = show::gamescope_try_again() {
                a.status["error"] = serde_json::json!(e);
            } else if let Some(o) = a.status.as_object_mut() {
                o.remove("gamescopeFailed");
                o.insert("error".into(), serde_json::json!("Dark in Game Mode until it starts again: Hearth's gamescope is tried the next time Game Mode starts"));
            }
        }
        Msg::OpenStoreParts => {
            let _ = std::process::Command::new("sh").args(["-c", "PATH=\"$HOME/.local/bin:$PATH\"; exec hearth-store-app --page parts"]).spawn().map(hearth_ui::run::reap);
        }
        Msg::OpenSettings => {
            let _ = std::process::Command::new("hearth-settings-app").args(["--page", "cooler-screen"]).spawn().map(hearth_ui::run::reap);
        }
        Msg::Focus(i) => a.focus = i,
        Msg::Pad(b) => {
            if !hearth_ui::focus::in_front() {
                return Task::none();
            }
            return press(a, b);
        }
        Msg::Key(KEvent::KeyPressed { key, modifiers, .. }) => {
            let b = match key.as_ref() {
                Key::Named(Named::ArrowUp) => Some(pad::Button::Up),
                Key::Named(Named::ArrowDown) => Some(pad::Button::Down),
                Key::Named(Named::ArrowLeft) => Some(pad::Button::Left),
                Key::Named(Named::ArrowRight) => Some(pad::Button::Right),
                Key::Named(Named::Enter) | Key::Named(Named::Space) => Some(pad::Button::A),
                Key::Named(Named::Escape) | Key::Named(Named::Backspace) => Some(pad::Button::B),
                Key::Named(Named::PageUp) => Some(pad::Button::Lb),
                Key::Named(Named::PageDown) => Some(pad::Button::Rb),
                Key::Named(Named::Tab) if modifiers.shift() => Some(pad::Button::Up),
                Key::Named(Named::Tab) => Some(pad::Button::Down),
                _ => None,
            };
            if let Some(b) = b {
                return press(a, b);
            }
        }
        Msg::Key(_) => {}
        Msg::Drag => return win::drag(),
        Msg::Max => return win::toggle_maximize(),
        Msg::Min => return win::minimize(),
        Msg::WClose => return win::close(),
        Msg::Resize(d) => return win::resize(d),
    }
    Task::none()
}

/// A controller button (or its key): move the focus, press, change, go back, change pages.
fn press(a: &mut App, b: pad::Button) -> Task<Msg> {
    use pad::Button as B;
    // while its layout is edited the controller (and the keys) are the editor's
    let name = match b {
        B::Up => "up",
        B::Down => "down",
        B::Left => "left",
        B::Right => "right",
        B::A => "a",
        B::B => "b",
        B::X => "x",
        B::Y => "y",
        B::Lb => "lb",
        B::Rb => "rb",
        B::Menu => "menu",
        _ => "",
    };
    if let Some(t) = hearth_ui::arrange::pad(&mut a.describe, name) {
        return t.map(Msg::Describe);
    }
    // letting A go after a hold is A everywhere (it puts a face down, or acts on a row that isn't a face)
    let b = if b == B::AUp { B::A } else { b };
    if let Some(c) = a.chooser.clone() {
        let i = c.opts.iter().position(|o| o.1 == c.now).unwrap_or(0);
        match b {
            B::Up | B::Left => {
                let j = i.saturating_sub(1);
                if let Some(ch) = a.chooser.as_mut() {
                    ch.now = c.opts[j].1.clone();
                }
            }
            B::Down | B::Right => {
                let j = (i + 1).min(c.opts.len().saturating_sub(1));
                if let Some(ch) = a.chooser.as_mut() {
                    ch.now = c.opts[j].1.clone();
                }
            }
            B::A => return update(a, view::set_msg(c.key, c.now)),
            B::B => a.chooser = None,
            _ => {}
        }
        return Task::none();
    }
    let n = view::rows(a).len();
    // holding A (or ☰) picks a face up; Up and Down move it; letting A go, ☰, A or B puts it down (the controller's
    // way to drag). A long press on a row that isn't a face is just A.
    if let Some(i) = a.drag {
        match b {
            B::Up | B::Down => {
                let j = if b == B::Up { i.saturating_sub(1) } else { (i + 1).min(a.conf.order.len().saturating_sub(1)) };
                if j != i {
                    let f = a.conf.order.remove(i);
                    a.conf.order.insert(j, f);
                    a.drag = Some(j);
                    a.focus = if b == B::Up { a.focus.saturating_sub(1) } else { a.focus + 1 };
                }
            }
            B::Menu | B::A | B::B => return update(a, Msg::Drop),
            _ => {}
        }
        return Task::none();
    }
    if b == B::Menu || b == B::AHold {
        if let Some(g) = view::rows(a).get(a.focus).and_then(|r| r.grip) {
            a.drag = Some(g);
        }
        return Task::none();
    }
    match b {
        B::Up => a.focus = a.focus.saturating_sub(1),
        B::Down => a.focus = (a.focus + 1).min(n.saturating_sub(1)),
        B::Left => pick_from(a, -1),
        B::Right => pick_from(a, 1),
        B::A => {
            if let Some(m) = view::rows(a).get(a.focus).and_then(|r| r.act.clone()) {
                return update(a, m);
            }
        }
        B::B => return update(a, Msg::Back),
        B::X => return update(a, Msg::ShowNow),
        B::Lb | B::Rb => {
            let i = PAGES.iter().position(|p| p.0 == a.page).unwrap_or(0) as i32;
            let j = (i + if b == B::Lb { -1 } else { 1 }).rem_euclid(PAGES.len() as i32) as usize;
            return update(a, Msg::Go(PAGES[j].0));
        }
        _ => {}
    }
    Task::none()
}

/// How often the preview is read again: every second on Playing, every two elsewhere (temperatures barely move, and each
/// one draws the window again: 0.5 % of a core with nothing happening, over the limit of 0.3).
fn every_secs(a: &App) -> u64 {
    if a.page == Page::Playing { 1 } else { 2 }
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut s = vec![
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        iced::keyboard::listen().map(Msg::Key),
        Subscription::run(pad::presses).map(Msg::Pad),
        hearth_ui::focus::watch(),
    ];
    // the preview follows the PC while a page with one is open (nothing at all on Screen and About)
    if preview_face(a).is_some() || a.page == Page::Screen {
        s.push(iced::time::every(std::time::Duration::from_secs(every_secs(a))).map(|_| Msg::Tick));
    }
    Subscription::batch(s)
}

/// One face drawn with what this PC (or HEARTH_COOLER_FIXTURE) reads now, written as a 640 x 480 PNG.
fn face_png(f: &str, out: &str) -> i32 {
    let c = Conf::load();
    let all: Vec<&str> = conf::FACES.iter().map(|x| x.0).collect();
    let d = Reader::new().read(&all);
    let hot = app::flag("--hot").then(|| Hot::Part("CPU", d.cpu_t.unwrap_or(c.cpu_hot)));
    let pic = if c.picture.is_empty() { Vec::new() } else { face::load_picture(&c.picture).unwrap_or_default() };
    let name = std::path::Path::new(&c.picture).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let ctx = face::Ctx { conf: &c, data: &d, accent: face::accent_of(&hearth_ui::theme::load()), hot: hot.as_ref(), picture: pic.first().map(|p| p.0.as_slice()), picture_name: &name, picture_moves: pic.len() > 1 };
    let pm = face::draw(f, &ctx, 100, false);
    match image::RgbaImage::from_raw(pm.width(), pm.height(), pm.data().to_vec()).map(|i| i.save(out)) {
        Some(Ok(())) => 0,
        Some(Err(e)) => {
            eprintln!("Couldn't write {out}: {e}");
            1
        }
        None => 1,
    }
}

/// What it shows, with what's pressed in it told to the one log.
fn told(a: &App) -> Element<'_, Msg> {
    hearth_ui::said::watch(shown(a))
}

fn shown(a: &App) -> Element<'_, Msg> {
    view::view(a)
}

fn main() -> iced::Result {
    if app::flag("--show") {
        std::process::exit(show::run());
    }
    // CI's pictures and checking a face by eye: one face as the cooler's screen shows it, as a PNG
    if let Some(f) = app::arg("--face-png") {
        let out = app::arg("--out").unwrap_or_else(|| format!("{f}.png"));
        std::process::exit(face_png(&f, &out));
    }
    // Settings' switch (both Settings apps): on or off, the service made or removed, the cooler's screen with it
    if app::flag("--on") || app::flag("--off") {
        let on = app::flag("--on");
        if let Err(e) = conf::save(json!({ "on": on })) {
            eprintln!("Couldn't save that: {e}");
            std::process::exit(1);
        }
        if let Err(e) = show::set_service(on) {
            let _ = conf::save(json!({ "on": !on }));
            eprintln!("{e}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }
    if app::handle_cli("hearth-cooler-screen-app", "Hearth Cooler Screen: temperatures, the clock, game stats, a picture, music and Ithil on your cooler's screen.\n  --page faces|temps|picture|ithil|playing|warnings|screen|about\n  --show   the faces on the cooler's screen (the user service hearth-cooler-screen.service)\n  --on / --off   turn it on or off (Settings › Hearth › Cooler screen)") {
        return Ok(());
    }
    iced::application(App::new, update, told)
        .title(|_: &App| hearth_ui::words::shown("Hearth Cooler Screen".to_string().into()).into_owned())
        .subscription(subscription)
        .theme(|a: &App| app::iced_theme(&a.p))
        .window(app::window("hearth-cooler-screen", (1280.0, 800.0), (900.0, 600.0)))
        .default_font(app::INTER)
        .run()
}
