//! What Hearth Cooler Screen draws (the approved boards docs/mockups/cooler-screen): the side with the pages, the
//! cooler's screen as it shows now, and each page's rows. Every page is a list of rows ([`rows`]) that the mouse,
//! touch, the keys and a controller all use the same way: Up/Down move, A presses, Left/Right change, B goes back.

use crate::{preview_face, App, Chooser, Msg, Page, PAGES};
use hearth_cooler_screen::conf::{self, hour_words};
use hearth_cooler_screen::temp_in;
use hearth_oss_kit_a as k;
use hearth_ui::ui::{self, t, tb, tm, TitleMsgs, G};
use hearth_ui::Pal;
use iced::widget::{column, container, image, mouse_area, responsive, row, scrollable, Column, Row, Space};
use iced::{Color, Element, Length};
use serde_json::{json, Value};

type E<'a> = Element<'a, Msg>;

#[derive(Clone)]
pub enum Right {
    None,
    Switch(bool),
    /// a switch and a › (its own page)
    SwitchChev(bool),
    Select(String),
    Check(bool),
    Words(String),
    Chev,
    Button(String),
    /// key, the value shown, low, high, unit
    Slider(&'static str, f32, f32, f32, &'static str),
    /// side-by-side choices (Orange | Black), each with its own click, and which one is on
    Seg(Vec<(String, Msg)>, usize),
    /// a live state's dot: green when on
    Dot(bool),
}

#[derive(Clone)]
pub struct R {
    pub icon: Option<G>,
    /// a face's small picture, and its place in the turns (it can be dragged)
    pub mini: Option<String>,
    pub grip: Option<usize>,
    pub title: String,
    pub sub: String,
    pub right: Right,
    /// A (or a click on the row)
    pub act: Option<Msg>,
    /// the switch's own click (when the row's click opens a page)
    pub flip: Option<Msg>,
    pub left: Option<Msg>,
    pub right_msg: Option<Msg>,
    /// a heading before it
    pub group: Option<&'static str>,
    pub big: bool,
    pub error: bool,
}

fn r(icon: Option<G>, title: impl Into<String>, sub: impl Into<String>, right: Right, act: Option<Msg>) -> R {
    R { icon, mini: None, grip: None, title: title.into(), sub: sub.into(), right, act, flip: None, left: None, right_msg: None, group: None, big: false, error: false }
}
impl R {
    fn group(mut self, g: &'static str) -> R {
        self.group = Some(g);
        self
    }
    fn lr(mut self, l: Option<Msg>, rm: Option<Msg>) -> R {
        self.left = l;
        self.right_msg = rm;
        self
    }
    fn big(mut self) -> R {
        self.big = true;
        self
    }
}

/// A ▾'s list, and Left/Right's previous and next choice.
fn select(title: &str, key: &'static str, opts: Vec<(String, Value)>, now: Value) -> (String, Msg, Option<Msg>, Option<Msg>) {
    let i = opts.iter().position(|o| o.1 == now);
    let shown = i.map(|i| opts[i].0.clone()).unwrap_or_else(|| opts.first().map(|o| o.0.clone()).unwrap_or_default());
    let prev = i.and_then(|i| i.checked_sub(1)).map(|j| Msg::Set(key, opts[j].1.clone()));
    let next = i.map(|i| i + 1).filter(|j| *j < opts.len()).map(|j| Msg::Set(key, opts[j].1.clone())).or_else(|| i.is_none().then(|| Msg::Set(key, opts[0].1.clone())));
    (shown, Msg::Choose(Chooser { title: title.into(), key, opts, now }), prev, next)
}
fn sel_row(icon: G, title: &str, sub: &str, chooser_title: &str, key: &'static str, opts: Vec<(String, Value)>, now: Value) -> R {
    let (shown, open, prev, next) = select(chooser_title, key, opts, now);
    r(Some(icon), title, sub, Right::Select(shown), Some(open)).lr(prev, next)
}

fn deg(a: &App) -> &'static str {
    if a.conf.unit_f {
        "°F"
    } else {
        "°C"
    }
}

/// A limit row: the slider shows the person's unit; Left/Right step it by about 2°F (1 °C).
fn limit(a: &App, icon: G, title: &str, key: &'static str, c: f64, lo_c: f64, hi_c: f64) -> R {
    let f = a.conf.unit_f;
    let shown = a.slide.filter(|s| s.0 == key).map(|s| s.1).unwrap_or(temp_in(c, f).round() as f32);
    let step = |d: f64| Msg::Set(key, json!((c + d).clamp(lo_c, hi_c)));
    r(Some(icon), title, "", Right::Slider(key, shown, temp_in(lo_c, f) as f32, temp_in(hi_c, f) as f32, deg(a)), None).lr(Some(step(-1.0)), Some(step(1.0)))
}

pub fn status_error(a: &App) -> Option<String> {
    let e = a.status.get("error").and_then(|e| e.as_str()).unwrap_or("").to_string();
    if !e.is_empty() {
        return Some(e);
    }
    if a.conf.on && hearth_cooler_screen::screen::cooler(&a.outs).is_none() && !a.outs.is_empty() {
        return Some("The cooler's screen isn't connected".into());
    }
    None
}

/// Every row of the page open now, in order (the controller's focus moves through these).
pub fn rows(a: &App) -> Vec<R> {
    let c = &a.conf;
    let mut v: Vec<R> = Vec::new();
    match (a.page, a.detail.as_deref()) {
        (Page::Faces, None) => {
            if !c.on {
                v.push(r(Some(G::Power), "Show these on the cooler's screen", "Off: the cooler's screen stays dark until you turn it on", Right::Switch(false), Some(Msg::Power(true))).big());
            }
            for (i, id) in c.order.iter().enumerate() {
                let (_, name, sub) = conf::FACES.iter().find(|f| f.0 == id.as_str()).copied().unwrap_or(("", "", ""));
                let sub = if id == "picture" && !c.picture.is_empty() { std::path::Path::new(&c.picture).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { sub.to_string() };
                let on = c.face_on(id);
                let mut row = r(None, name, sub, Right::SwitchChev(on), Some(Msg::Open(id.clone()))).lr(Some(Msg::FaceOn(id.clone())), Some(Msg::FaceOn(id.clone())));
                row.flip = Some(Msg::FaceOn(id.clone()));
                row.mini = Some(id.clone());
                row.grip = Some(i);
                if i == 0 {
                    row = row.group("Taking turns");
                }
                v.push(row);
            }
            let mut g = r(None, "While you play", "Takes over while a game runs", Right::Words("On its own page".into()), Some(Msg::Go(Page::Playing)));
            g.mini = Some("game".into());
            v.push(g);
            v.push(sel_row(G::Clock, "Each one stays", "", "Each one stays", "stay", conf::STAYS.iter().map(|s| (if *s < 60 { format!("{s} seconds") } else { "1 minute".into() }, json!(s))).collect(), json!(c.stay)));
        }
        (Page::Faces, Some("temps")) => {
            let rings: Vec<(String, Value)> = conf::RINGS.iter().map(|x| (x.1.to_string(), json!(x.0))).collect();
            v.push(sel_row(G::RingLeft, "Left ring", "", "Left ring", "ringLeft", rings.clone(), json!(c.ring_left)).group("The two big rings"));
            v.push(sel_row(G::RingRight, "Right ring", "", "Right ring", "ringRight", rings, json!(c.ring_right)));
            for (i, (id, t1, s)) in conf::BOTTOM.iter().enumerate() {
                let on = c.bottom.iter().any(|b| b == *id);
                let note = match *id {
                    "coolant" if a.data.coolant_t.is_none() => "This PC doesn't report the coolant's temperature (a cooler on the motherboard's fan headers only)",
                    "pump" if a.data.pump.is_none() => "This PC doesn't say which fan header is the pump",
                    _ => s,
                };
                let row = r(None, *t1, note, Right::Check(on), Some(Msg::ListItem("bottom", id.to_string())));
                v.push(if i == 0 { row.group("Along the bottom") } else { row });
            }
            v.push(sel_row(G::Thermo, "Temperatures in", "", "Temperatures in", "unit", vec![("°F".into(), json!("F")), ("°C".into(), json!("C"))], json!(if c.unit_f { "F" } else { "C" })));
        }
        (Page::Faces, Some("picture")) => {
            let sub = if !a.pic_err.is_empty() { a.pic_err.clone() } else if c.picture.is_empty() { "A picture (PNG, JPEG, WebP) or a GIF, which plays on its own".into() } else { c.picture.clone() };
            v.push(r(Some(G::Folder), "Your picture or GIF", sub, Right::Button(if c.picture.is_empty() { "Pick one…".into() } else { "Pick another…".into() }), Some(Msg::PickPicture)));
            if !c.picture.is_empty() {
                v.push(r(Some(G::Close), "Take it away", "The face shows how to pick one instead", Right::Button("Take it away".into()), Some(Msg::Set("picture", json!("")))));
            }
            v.push(r(Some(G::Play), "Taking turns", "", Right::Switch(c.face_on("picture")), Some(Msg::FaceOn("picture".into()))));
        }
        (Page::Faces, Some("ithil")) => {
            // the Ithil room boards' Faces › Ithil (board 4)
            let seg = |key: &'static str, opts: &[(&str, &str)], now: &str| -> (Right, Option<Msg>, Option<Msg>, Option<Msg>) {
                let i = opts.iter().position(|o| o.0 == now).unwrap_or(0);
                let msg = |j: usize| Msg::Set(key, json!(opts[j].0));
                let pills = opts.iter().enumerate().map(|(j, o)| (o.1.to_string(), msg(j))).collect();
                (Right::Seg(pills, i), Some(msg((i + 1) % opts.len())), i.checked_sub(1).map(msg), (i + 1 < opts.len()).then(|| msg(i + 1)))
            };
            let (rt, act, l, rm) = seg("ithilLook", &[("orange", "Orange"), ("black", "Black")], c.ithil_look.as_str());
            v.push(r(None, "Her look", "Long orange hair and red eyes, or long black hair", rt, act).lr(l, rm).big());
            let (rt, act, l, rm) = seg("ithilStyle", &[("real", "Realistic"), ("anime", "Anime")], c.ithil_style.as_str());
            v.push(r(None, "Style", "Drawn like real life, or like an anime show", rt, act).lr(l, rm).big());
            v.push(r(None, "Show her room", "She's always there, not just when she has news", Right::Switch(c.ithil_room), Some(Msg::Set("ithilRoom", json!(!c.ithil_room)))));
            let doing_sub = match conf::DOINGS.iter().find(|d| d.0 == c.ithil_doing && d.0 != "auto") {
                Some(d) => format!("Always: {}", d.1.to_lowercase()),
                None => "Desk, easel, reading, tea, sleeping at night".into(),
            };
            let doings: Vec<(String, Value)> = conf::DOINGS.iter().map(|d| (d.1.to_string(), json!(d.0))).collect();
            v.push(r(None, "What she does there", doing_sub, Right::Chev, Some(Msg::Choose(Chooser { title: "What she does there".into(), key: "ithilDoing", opts: doings, now: json!(c.ithil_doing) }))));
            let secs = |s: u64| if s == 0 { "Never".to_string() } else if s < 60 { format!("For {s} seconds") } else { "For 1 minute".into() };
            let bubble_sub = if c.ithil_bubble == 0 { "Never: her words stay in Hearth AI".to_string() } else { format!("In a bubble over her room for {}", secs(c.ithil_bubble).trim_start_matches("For ")) };
            let bubbles: Vec<(String, Value)> = conf::BUBBLES.iter().map(|s| (secs(*s), json!(s))).collect();
            v.push(r(None, "Show what she says", bubble_sub, Right::Chev, Some(Msg::Choose(Chooser { title: "Show what she says".into(), key: "ithilBubble", opts: bubbles, now: json!(c.ithil_bubble) }))));
            // checked live (red flag 18): her app running, asleep, and what it says she's doing
            let (ai, up) = match (a.data.ithil_state.as_deref(), &a.data.ithil_doing) {
                (None, _) => ("Not on this PC: she goes by the time of day".to_string(), false),
                (Some("off"), _) => ("Not running: she goes by the time of day".to_string(), false),
                (Some("asleep"), _) => ("Running: she's asleep".to_string(), true),
                (_, Some(job)) => (format!("Running: she's doing \"{job}\""), true),
                _ => ("Running".to_string(), true),
            };
            v.push(r(None, "Hearth AI", ai, Right::Dot(up), None));
        }
        (Page::Faces, Some(f)) => {
            let what = match f {
                "clock" => ("The weather outside", if a.data.weather.is_some() { "From your Weather widget's last look" } else { "Add the Weather widget to your desktop to see it here" }),
                "music" => ("Shows while music plays", if a.data.song.is_some() { "Playing now" } else { "Any player that tells the desktop what's playing (Hearth Listen, Spotify, a browser)" }),
                "ithil" => ("Shows when Ithil has something to say", if a.data.ithil.is_some() { "She's said something in the last 2 minutes" } else { "Hearth AI tells it what she says for the cooler's screen" }),
                _ => ("", ""),
            };
            v.push(r(Some(G::Info), what.0, what.1, Right::None, None));
            v.push(r(Some(G::Play), "Taking turns", "", Right::Switch(c.face_on(f)), Some(Msg::FaceOn(f.to_string()))));
        }
        (Page::Playing, _) => {
            v.push(r(Some(G::Pad), "Show game stats while a game runs", "Steam, Game Mode, Beacon and Hearth games. Goes back to taking turns when you quit.", Right::Switch(c.game), Some(Msg::Set("game", json!(!c.game)))).big());
            for (i, (id, t1)) in conf::GAME.iter().enumerate() {
                let on = c.game_show.iter().any(|g| g == *id);
                let row = r(None, *t1, "", Right::Check(on), Some(Msg::ListItem("gameShow", id.to_string())));
                v.push(if i == 0 { row.group("What it shows") } else { row });
            }
        }
        (Page::Warnings, _) => {
            v.push(r(Some(G::Flame), "Show temperatures when something gets hot", "Whatever face is on, the screen switches to temperatures with an orange line", Right::Switch(c.warn), Some(Msg::Set("warn", json!(!c.warn)))).big());
            v.push(limit(a, G::Display, "CPU hot at", "cpuHot", c.cpu_hot, 60.0, 100.0));
            v.push(limit(a, G::Pad, "GPU hot at", "gpuHot", c.gpu_hot, 60.0, 95.0));
            v.push(limit(a, G::Drop, "Coolant hot at", "coolantHot", c.coolant_hot, 30.0, 55.0));
            v.push(r(Some(G::Bell), "Also tell me on the desktop", "A notification with what's hot and which app is using the most", Right::Switch(c.notify), Some(Msg::Set("notify", json!(!c.notify)))));
            v.push(r(Some(G::Cog), "The pump stopped", if a.data.pump.is_some() { "Always shown, and always on the desktop too: it can't be turned off" } else { "Always shown when the PC reports the pump; this PC doesn't say which fan header is the pump" }, Right::Words("Always".into()), None));
        }
        (Page::Screen, _) => {
            if let Some(e) = status_error(a) {
                let mut row = r(Some(G::Warn), e, "Its DisplayPort cable may be loose, or it's plugged into the motherboard (a PC without built-in graphics). Plug it into the graphics card.", Right::Button("Look again".into()), Some(Msg::LookAgain));
                if a.status.get("gameMode").and_then(|g| g.as_bool()).unwrap_or(false) {
                    // Steam's Game Mode: why it's dark, and the way out (red flag 20)
                    if a.status.get("gamescopeFailed").and_then(|g| g.as_bool()).unwrap_or(false) {
                        row.sub = "Try again uses Hearth's gamescope the next time Game Mode starts; if it stops Game Mode again, Game Mode goes on with the regular one at once.".into();
                        row.right = Right::Button("Try again".into());
                        row.act = Some(Msg::GamescopeAgain);
                    } else if !c.game_mode {
                        row.sub = "Turn it on below; it shows from the next time Game Mode starts.".into();
                        row.right = Right::Button("Turn on".into());
                        row.act = Some(Msg::Set("gameMode", json!(true)));
                    } else {
                        row.sub = "Get the newest Session (Game Mode and Desktop Mode) in Hearth Store › Hearth parts.".into();
                        row.right = Right::Button("Hearth Store".into());
                        row.act = Some(Msg::OpenStoreParts);
                    }
                }
                row.error = true;
                v.push(row);
            }
            let b = a.slide.filter(|s| s.0 == "brightness").map(|s| s.1).unwrap_or(c.brightness as f32);
            let step = |d: i32| Msg::Set("brightness", json!((c.brightness as i32 + d).clamp(10, 100)));
            v.push(r(Some(G::Sun), "Brightness", "", Right::Slider("brightness", b, 10.0, 100.0, "%"), None).lr(Some(step(-10)), Some(step(10))).big());
            v.push(sel_row(G::Update, "Turn the picture", "To match how the pump is mounted", "Turn the picture", "rotate", vec![("Upright".into(), json!("upright")), ("Upside down".into(), json!("upside-down"))], json!(c.rotate)));
            let windows: Vec<(String, Value)> = [(22, 7, 20), (21, 7, 20), (23, 6, 20), (22, 7, 40), (22, 7, 10)].iter().map(|(f, to, p)| (format!("{} to {}, down to {p}%", hour_words(*f), hour_words(*to)), json!([f, to, p]))).collect();
            let mut night = r(Some(G::Moon), "Dim at night", format!("{} to {}, down to {}%", hour_words(c.night_from), hour_words(c.night_to), c.night_pct), Right::SwitchChev(c.night), Some(Msg::Choose(Chooser { title: "Dim at night".into(), key: "nightWindow", opts: windows, now: json!([c.night_from, c.night_to, c.night_pct]) })));
            night.flip = Some(Msg::Set("night", json!(!c.night)));
            night = night.lr(Some(Msg::Set("night", json!(false))), Some(Msg::Set("night", json!(true))));
            v.push(night);
            v.push(r(Some(G::Sleep), "Turn off when the PC sleeps or locks", "", Right::Switch(c.off_locked), Some(Msg::Set("offLocked", json!(!c.off_locked)))));
            v.push(r(Some(G::Power), "Turn off with the other screens when the PC is idle", if c.off_idle { "On: it goes dark with them" } else { "Off: it keeps showing while the others are off" }, Right::Switch(c.off_idle), Some(Msg::Set("offIdle", json!(!c.off_idle)))));
            // Steam's Game Mode (the owner, Dec 18): Hearth's gamescope leases the cooler's screen to its helper. Read by the
            // session when Game Mode starts, so the words say when it takes effect, and what's true now (red flag 18).
            let in_gm = a.status.get("gameMode").and_then(|g| g.as_bool()).unwrap_or(false);
            let gm_sub = match (c.game_mode, in_gm, a.status.get("error").is_none()) {
                (false, _, _) => "Off: it's dark while Steam's Game Mode runs",
                (true, true, true) => "On: showing in Game Mode now",
                (true, true, false) => "On: from the next time Game Mode starts",
                (true, false, _) => "On: the faces stay on it in Steam's Game Mode too",
            };
            v.push(r(Some(G::Pad), "Show the cooler screen in Game Mode", gm_sub, Right::Switch(c.game_mode), Some(Msg::Set("gameMode", json!(!c.game_mode)))));
            v.push(r(Some(G::Display), "Never use it as a desktop screen", "Hearth keeps windows, Game Mode and the main screen off it", Right::Words("Always".into()), None));
            v.push(r(Some(G::Gear), "Cooler screen settings", "The same choices in a window of their own; Settings › Apps opens it too", Right::Chev, Some(Msg::OpenSettings)).group("In Settings"));
        }
        (Page::About, _) => {
            // on or off (board 6's Screen page has no switch of its own; Faces offers it while it's off)
            v.push(r(Some(G::Power), "Show faces on the cooler's screen", if c.on { "On, and from every sign-in" } else { "Off: the cooler's screen stays dark" }, Right::Switch(c.on), (!a.busy).then_some(Msg::Power(!c.on))).big());
            let cooler = hearth_cooler_screen::screen::cooler(&a.outs);
            v.push(r(Some(G::Display), "The cooler's screen", cooler.as_ref().map(|o| format!("{} on {}{}", o.model, o.name, if o.enabled { "" } else { " (off)" })).unwrap_or_else(|| "Not found: is its cable in the graphics card?".into()), Right::Button("Look again".into()), Some(Msg::LookAgain)));
            v.push(r(Some(G::Pulse), "What it reads", "The CPU's and graphics card's sensors, the cooler's when the PC reports them, Steam and MangoHud for games, the song from your player. Nothing leaves this PC.", Right::None, None));
            v.push(r(Some(G::Store), "Updates", "From the Hearth Store, like every Hearth app", Right::None, None));
        }
    }
    v
}

// ------------------------------------------------------------------ drawing

fn lcd<'a>(a: &App, scale: f32, caption: String) -> E<'a> {
    let (w, h) = (640.0 * scale, 480.0 * scale);
    let pic: E<'a> = match &a.preview {
        Some(hd) => image(hd.clone()).width(Length::Fixed(w)).height(Length::Fixed(h)).into(),
        None => container(Space::new()).width(Length::Fixed(w)).height(Length::Fixed(h)).into(),
    };
    let frame = container(container(pic).clip(true).style(ui::boxed(Color::BLACK, 4.0, None))).padding(12.0).style(ui::boxed(Color::from_rgb8(5, 5, 6), 14.0, Some((a.p.line, 1.0))));
    column![frame, container(t(caption, 12.5, a.p.muted)).width(Length::Fixed(w + 24.0)).center_x(Length::Fixed(w + 24.0))].spacing(8.0).into()
}

fn caption(a: &App) -> String {
    let name = |id: &str| conf::FACES.iter().find(|f| f.0 == id).map(|f| f.1.to_string()).unwrap_or_default();
    match (a.page, a.detail.as_deref()) {
        (Page::Faces, Some("temps")) => "How it looks with these choices".into(),
        (Page::Faces, Some("ithil")) => String::new(),
        (Page::Faces, Some(f)) => format!("{} on the cooler's screen", name(f)),
        (Page::Playing, _) => match &a.data.game {
            Some(g) => format!("{} is running: this face takes over", g.name),
            None => "What shows while a game runs".into(),
        },
        (Page::Warnings, _) => "What it shows when the CPU gets too hot".into(),
        _ => {
            if !a.conf.on {
                return "Off: turn it on to show these on the cooler".into();
            }
            if let Some(e) = status_error(a) {
                return e;
            }
            if a.status.is_null() {
                return "Starting on the cooler's screen…".into();
            }
            let now = a.status.get("face").and_then(|f| f.as_str()).map(name).unwrap_or_default();
            match (a.status.get("next").and_then(|n| n.as_str()), a.status.get("nextIn").and_then(|n| n.as_u64())) {
                (Some(n), Some(s)) => format!("On the cooler now · next: {} in {s} s", name(n)),
                _ => format!("On the cooler now: {now}"),
            }
        }
    }
}

fn right<'a>(a: &App, row: &R) -> E<'a> {
    let p = a.p;
    match &row.right {
        Right::None => Space::new().width(Length::Fixed(1.0)).into(),
        Right::Switch(on) => k::switch(&p, *on, row.flip.clone().or(row.act.clone())),
        Right::SwitchChev(on) => row![k::switch(&p, *on, row.flip.clone()), ui::glyph(G::Chevron, p.muted, 16.0, 2.0)].spacing(12.0).align_y(iced::Center).into(),
        Right::Select(s) => k::click(container(row![t(s.clone(), 13.0, p.text), Space::new().width(Length::Fill), ui::glyph(G::Down, p.muted, 12.0, 2.0)].spacing(10.0).align_y(iced::Center)).padding(k::pad(7.0, 12.0, 7.0, 12.0)).width(Length::Fixed(190.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))), row.act.clone()),
        Right::Check(_) => Space::new().width(Length::Fixed(1.0)).into(),
        Right::Seg(opts, on) => {
            let mut pills = Row::new().spacing(0.0);
            for (j, (w, m)) in opts.iter().enumerate() {
                let sel = j == *on;
                let pill = container(t(w.clone(), 13.5, if sel { Color::from_rgb8(0x1c, 0x10, 0x06) } else { p.text })).padding(k::pad(5.0, 0.0, 5.0, 0.0)).width(Length::Fixed(96.0)).center_x(Length::Fixed(96.0));
                let pill = if sel { pill.style(ui::boxed(p.accent, 7.0, None)) } else { pill };
                pills = pills.push(k::click(pill, Some(m.clone())));
            }
            container(pills).padding(4.0).style(ui::boxed(Pal::mix(p.panel, Color::BLACK, 0.3), 9.0, None)).into()
        }
        Right::Dot(up) => container(Space::new().width(Length::Fixed(10.0)).height(Length::Fixed(10.0))).style(ui::boxed(if *up { Color::from_rgb8(0x5c, 0xd0, 0x8a) } else { p.muted }, 5.0, None)).into(),
        Right::Words(w) => row![t(w.clone(), 13.0, p.muted), if row.act.is_some() { ui::glyph(G::Chevron, p.muted, 16.0, 2.0) } else { Space::new().width(Length::Fixed(1.0)).into() }].spacing(10.0).align_y(iced::Center).into(),
        Right::Chev => ui::glyph(G::Chevron, p.muted, 16.0, 2.0),
        Right::Button(b) => ui::btn(&p, b.clone(), if row.error { ui::Kind::Primary } else { ui::Kind::Normal }, false, row.act.clone()),
        Right::Slider(key, v, lo, hi, unit) => {
            let key = *key;
            row![k::slider(&p, *lo..=*hi, *v, 190.0, move |x| Msg::Slide(key, x), Some(Msg::SlideDone)), container(t(format!("{v:.0}{unit}"), 13.0, p.text)).width(Length::Fixed(56.0)).align_right(Length::Fixed(56.0))].spacing(12.0).align_y(iced::Center).into()
        }
    }
}

fn row_el<'a>(a: &'a App, i: usize, row: &R) -> E<'a> {
    let p = a.p;
    let focused = a.focus == i && a.chooser.is_none();
    let mut line = Row::new().spacing(14.0).align_y(iced::Center);
    if row.grip.is_some() {
        let g = mouse_area(container(t("⋮⋮", 15.0, p.muted)).padding(k::pad(4.0, 2.0, 4.0, 2.0))).on_press(Msg::Grab(row.grip.unwrap_or(0))).interaction(iced::mouse::Interaction::Grab);
        line = line.push(g);
    }
    if let Right::Check(on) = row.right {
        line = line.push(ui::check(&p, on, "", false, row.act.clone().unwrap_or(Msg::Close)));
    }
    if let Some(id) = &row.mini {
        let pic: E<'a> = match a.minis.iter().find(|m| &m.0 == id) {
            Some((_, h)) => image(h.clone()).width(Length::Fixed(64.0)).height(Length::Fixed(48.0)).into(),
            None => Space::new().width(Length::Fixed(64.0)).height(Length::Fixed(48.0)).into(),
        };
        line = line.push(container(pic).clip(true).style(ui::boxed(Color::BLACK, 5.0, None)));
    } else if let Some(g) = row.icon {
        line = line.push(container(ui::glyph(g, if row.error { Color::from_rgb8(0xff, 0xd6, 0xd0) } else { p.text }, 18.0, 1.8)).width(Length::Fixed(26.0)).center_x(Length::Fixed(26.0)));
    }
    let tc = if row.error { Color::WHITE } else { p.text };
    let mut words = Column::new().spacing(3.0).push(tm(row.title.clone(), 15.0, tc));
    if !row.sub.is_empty() {
        words = words.push(t(row.sub.clone(), 12.5, if row.error { Color::from_rgb8(0xff, 0xd6, 0xd0) } else { p.muted }));
    }
    line = line.push(container(words).width(Length::Fill)).push(right(a, row));
    let bg = if row.error { Color::from_rgb8(0x3a, 0x1f, 0x1f) } else if focused { Pal::mix(p.panel, p.accent, 0.06) } else { p.panel };
    let edge = if focused { Some((p.accent, 2.0)) } else { None };
    let card = container(line).padding(k::pad(if row.big { 16.0 } else { 11.0 }, 16.0, if row.big { 16.0 } else { 11.0 }, 16.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, bg, p.r(10.0), edge));
    let enter = match (a.drag, row.grip) {
        (Some(_), Some(j)) => Msg::Over(j),
        _ => Msg::Focus(i),
    };
    let mut m = mouse_area(card).on_enter(enter);
    if let Some(act) = row.act.clone() {
        if !matches!(row.right, Right::Slider(..) | Right::Seg(..)) {
            m = m.on_press(act);
        }
    }
    m.into()
}

fn list<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let mut c = Column::new().spacing(5.0);
    for (i, row) in rows(a).iter().enumerate() {
        if let Some(g) = row.group {
            c = c.push(container(tb(g, 15.0, p.text)).padding(k::pad(if i == 0 { 0.0 } else { 14.0 }, 0.0, 6.0, 2.0)));
        }
        c = c.push(row_el(a, i, row));
    }
    let note = match (a.page, a.detail.as_deref()) {
        (Page::Faces, None) => "Drag to change the order (or hold A on a controller). Open one to change what it shows.",
        (Page::Playing, _) => "Frames a second come from the game's own counter (MangoHud); a game without one shows the rest.",
        (Page::Faces, Some("ithil")) => "Her cabin is drawn from its 3D scene at the cooler's 640 x 480, and pauses while a game runs full screen (the Warnings and While you play faces take over then). Without Hearth AI she goes by the time of day.",
        _ => "",
    };
    if !note.is_empty() {
        c = c.push(container(t(note, 12.5, p.muted)).padding(k::pad(8.0, 2.0, 0.0, 2.0)));
    }
    if !a.said.is_empty() {
        c = c.push(k::gap(1.0, 6.0)).push(k::said(&p, &a.said));
    }
    scrollable(c.padding(k::pad(0.0, 6.0, 8.0, 0.0))).height(Length::Fill).into()
}

fn side<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let model = hearth_cooler_screen::screen::cooler(&a.outs).map(|o| o.model).unwrap_or_else(|| if a.outs.is_empty() { "Looking for the cooler's screen…".into() } else { "No cooler screen found".into() });
    let head = row![k::mark("❄", k::rgb("#ff9a52"), k::rgb("#d9531e"), 44.0), column![tb("Cooler Screen", 15.0, p.text), t(model, 12.0, p.muted)].spacing(2.0)].spacing(12.0).align_y(iced::Center);
    let mut c = Column::new().spacing(4.0).push(container(head).padding(k::pad(6.0, 6.0, 16.0, 6.0)));
    let icon = |pg: Page| match pg {
        Page::Faces => G::Picture,
        Page::Playing => G::Pad,
        Page::Warnings => G::Thermo,
        Page::Screen => G::Sun,
        Page::About => G::Info,
    };
    for (pg, n) in PAGES {
        let on = pg == a.page;
        c = c.push(k::side_row(&p, row![ui::glyph(icon(pg), if on { p.text } else { p.muted }, 16.0, 1.8), t(n, 14.0, p.text)].spacing(12.0).align_y(iced::Center), on, 22.0, Msg::Go(pg)));
    }
    k::side(&p, c, 250.0)
}

fn hints<'a>(a: &App) -> E<'a> {
    let p = a.p;
    let key = |k_: &str, w: &str| -> E<'a> { row![container(tb(k_.to_string(), 10.5, p.text)).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(ui::boxed(Color::TRANSPARENT, 10.0, Some((p.muted, 1.2)))), t(w.to_string(), 13.0, p.muted)].spacing(8.0).align_y(iced::Center).into() };
    let mut r = Row::new().spacing(26.0).align_y(iced::Center).push(key("A", "Select")).push(key("B", "Back"));
    // on every page, as on the boards (a page with no face of its own starts the faces again: main.rs ShowNow)
    r = r.push(key("X", "Show on the cooler now"));
    r = r.push(Space::new().width(Length::Fill)).push(row![key("LB", ""), key("RB", "Previous / next page")].spacing(6.0).align_y(iced::Center));
    container(r).padding(k::pad(9.0, 20.0, 9.0, 20.0)).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.bg, Color::BLACK, 0.25), 0.0, None)).into()
}

use hearth_ui::blocks::{bl, PageDef};
use hearth_ui::studio::{tile, Kit};
/// Edit layout: the window's three parts.
pub const BLOCKS: &[PageDef] = &[PageDef { id: "window", title: "Hearth Cooler Screen", blocks: &[bl("side", "The pages", 0, 0, 3, 11), bl("page", "The page you're on", 3, 0, 9, 11), bl("hints", "Controller hints", 0, 11, 12, 1)] }];
pub const KIT: Kit = Kit {
    name: "Cooler Screen",
    buttons: &[tile("show-now", "Show on the cooler now", G::Sun), tile("faces", "Faces", G::Picture), tile("warnings", "Warnings", G::Thermo), tile("screen", "Screen", G::Sun)],
    panes: &[],
    info: &[tile("cpu", "Processor", G::Thermo), tile("coolant", "Coolant", G::Thermo)],
    pane_page: "window",
    bars: &[],
    menus: &[],
};
/// What a button dragged into the window does.
pub fn block_action(id: &str) -> Option<Msg> {
    Some(match id {
        "show-now" => Msg::ShowNow,
        "faces" => Msg::Go(Page::Faces),
        "warnings" => Msg::Go(Page::Warnings),
        "screen" => Msg::Go(Page::Screen),
        _ => return None,
    })
}

pub fn view<'a>(a: &'a App) -> E<'a> {
    let p = a.p;
    let title = match (a.page, a.detail.as_deref()) {
        (Page::Faces, Some(f)) => row![k::click(t("Faces ›", 26.0, p.muted), Some(Msg::Back)), tm(conf::FACES.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or(""), 26.0, p.text)].spacing(12.0).align_y(iced::Center),
        _ => row![tm(PAGES.iter().find(|x| x.0 == a.page).map(|x| x.1).unwrap_or(""), 26.0, p.text)],
    };
    let body: E<'a> = match preview_face(a) {
        Some(_) => responsive(move |size: iced::Size| body_at(a, size.width, size.height)).into(),
        None => list(a),
    };
    let main = column![container(title).padding(k::pad(0.0, 0.0, 14.0, 0.0)), body].padding(k::pad(20.0, 28.0, 10.0, 28.0)).width(Length::Fill).height(Length::Fill);
    let deg = |v: Option<f64>| v.map(|v| format!("{}°", v.round())).unwrap_or_else(|| "–".into());
    a.describe.values(vec![("cpu", deg(a.data.cpu_t.map(f64::from))), ("coolant", deg(a.data.coolant_t.map(f64::from)))]);
    let items: Vec<(&'static str, E<'a>)> = vec![("side", side(a)), ("page", main.into()), ("hints", hints(a))];
    let inner = hearth_ui::arrange::parts(&a.describe, &p, "window", items, |ps| column![row![ps.take("side"), ps.take("page")].height(Length::Fill), ps.take("hints")].into(), Msg::Describe);
    let mut base: E<'_> = mouse_area(inner).on_release(Msg::Drop).into();
    if let Some(c) = &a.chooser {
        let opts: Vec<(String, bool, Msg)> = c.opts.iter().map(|(l, v)| (l.clone(), *v == c.now, set_msg(c.key, v.clone()))).collect();
        base = ui::dialog(base, k::chooser(&p, c.title.clone(), opts, Msg::Close), Some(Msg::Close));
    }
    let bar = k::Bar {
        letters: "❄",
        from: k::rgb("#ff9a52"),
        to: k::rgb("#d9531e"),
        title: "Hearth Cooler Screen",
        line: "· your cooler's own screen".into(),
        middle: None,
        right: vec![k::edit_layout(&p, Msg::Describe(hearth_ui::arrange::edit_layout()))],
        msgs: TitleMsgs { drag: Msg::Drag, maximize: Msg::Max, minimize: Some(Msg::Min), close: Msg::WClose },
        open: Msg::Describe(hearth_ui::describe::DMsg::Open),
    };
    k::window(&p, &a.describe, bar, base, ("", ""), Msg::Resize, Msg::Describe)
}

/// A page with the cooler's picture, fitted to the room there is (red flag 16: nothing cut off at any scale): the
/// picture beside the rows when there's room for both, else a smaller one above them. Faces › Ithil's four small
/// pictures go under hers (scrolling with it when the window is short), and only beside the rows.
fn body_at<'a>(a: &'a App, w: f32, h: f32) -> E<'a> {
    const ROWS_MIN: f32 = 380.0;
    let ithil = a.detail.as_deref() == Some("ithil");
    let side = ((w - 22.0 - ROWS_MIN - 24.0) / 640.0).min((h - 40.0) / 480.0).min(if ithil { 0.6 } else { 0.62 });
    if side >= 0.3 {
        let left: E<'a> = if ithil {
            let mw = ((640.0 * side + 24.0 - 14.0) / 2.0).floor();
            let mini = |i: usize| -> E<'a> {
                match a.looks.get(i) {
                    Some(hd) => container(image(hd.clone()).width(Length::Fixed(mw)).height(Length::Fixed(mw * 0.75))).clip(true).style(ui::boxed(Color::BLACK, 6.0, None)).into(),
                    None => Space::new().width(Length::Fixed(mw)).height(Length::Fixed(mw * 0.75)).into(),
                }
            };
            let looks = column![tb("Both looks, both styles", 15.0, a.p.text), row![mini(0), mini(1)].spacing(14.0), row![mini(2), mini(3)].spacing(14.0)].spacing(10.0);
            scrollable(column![lcd(a, side, caption(a)), looks].spacing(12.0).padding(k::pad(0.0, 10.0, 8.0, 0.0))).width(Length::Shrink).height(Length::Fill).into()
        } else {
            lcd(a, side, caption(a))
        };
        return row![container(left).width(Length::Shrink), container(list(a)).width(Length::Fill)].spacing(22.0).into();
    }
    // narrow or short: the picture above the rows, at most 40 % of the height
    let s = ((w - 24.0) / 640.0).min((h * 0.4 - 34.0) / 480.0).clamp(0.12, 0.62);
    column![container(lcd(a, s, caption(a))).width(Length::Fill).center_x(Length::Fill), container(list(a)).height(Length::Fill)].spacing(12.0).into()
}

/// A choice in a list: most set their key; Dim at night's sets its three.
pub fn set_msg(key: &'static str, v: Value) -> Msg {
    if key == "nightWindow" {
        if let Some(a) = v.as_array() {
            return Msg::SetMany(json!({"nightFrom": a.first().cloned().unwrap_or(json!(22)), "nightTo": a.get(1).cloned().unwrap_or(json!(7)), "nightPct": a.get(2).cloned().unwrap_or(json!(20)), "night": true}));
        }
    }
    Msg::Set(key, v)
}

#[test]
fn cooler_screen_card_stays_solid_when_glass_is_off() {
    let mut p = hearth_ui::theme::load();
    p.bg.a = 1.0;
    p.panel.a = 1.0;
    let style = hearth_oss_kit_a::glass_box(&p, p.text, p.panel, 10.0, None)(&iced::Theme::Dark);
    assert_eq!(style.background, Some(iced::Background::Color(p.panel)));
    assert_eq!(style.border.width, 0.0);
}
