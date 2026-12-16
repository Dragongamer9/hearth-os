//! The voice bar (boards "Talk", "See", "Ask" and "Playing"): layer-shell overlays that sit over everything while
//! Hearth Pilot listens and works. The bar along the bottom (the mic, the live words, the wave), the steps panel on
//! the right, the orange frame while it has the mouse and keyboard, the green numbers over what it can press, the
//! card that asks before anything risky, and the game panel while it plays. They draw only when the engine's view
//! changes (and a clock while it works), so they use no CPU at rest. Only the ask card takes the keyboard (Enter /
//! Esc), and the bar while you're talking (to see Super+Space let go, or Esc).

use crate::engine::{self, Mark, Phase, View};
use crate::game;
use crate::link::{self, Cmd};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag};
use hearth_ui::app;
use hearth_ui::ui::{self, t, tb, tm};
use hearth_ui::Pal;
use iced::keyboard::{key::Named, Event as KEvent, Key};
use iced::widget::{column, container, row, stack, text_input, Column, Row, Space};
use iced::{window, Color, Element, Event, Length, Size, Subscription, Task};
use iced_layershell::daemon;
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The orange of "it has control" (the boards' --flame).
pub const ORANGE: Color = Color { r: 1.0, g: 0.553, b: 0.243, a: 1.0 };
pub const GREEN_BOX: Color = Color { r: 0.42, g: 0.86, b: 0.48, a: 1.0 };
pub const AMBER_BOX: Color = Color { r: 1.0, g: 0.78, b: 0.3, a: 1.0 };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Bar,
    Panel,
    Frame,
    Numbers,
    /// "What Hearth Pilot gets" beside the numbers (board "See")
    Gets,
    Ask,
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Msg {
    View(View),
    Theme,
    Tick,
    Resized(window::Id, Size),
    Key(KEvent),
    /// a button: what it sends the engine ("stop", "yes", "no", "talk", "settings", "again")
    Do(String),
    Words(String),
    WordsOn,
    WordsSend,
}

pub struct App {
    p: Pal,
    v: View,
    ids: HashMap<Kind, window::Id>,
    scr: Size,
    waves: Vec<f32>,
    /// when listening started (to tell a held key from a tap)
    listen_at: Option<Instant>,
    words: Option<String>,
}

fn new() -> (App, Task<Msg>) {
    let a = App { p: hearth_ui::theme::load(), v: View::default(), ids: HashMap::new(), scr: Size::new(1280.0, 800.0), waves: vec![0.0; 28], listen_at: None, words: None };
    (a, Task::none())
}

fn settings(kind: Kind, listening: bool) -> NewLayerShellSettings {
    let all = Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right;
    let base = NewLayerShellSettings { layer: Layer::Overlay, keyboard_interactivity: KeyboardInteractivity::None, output_option: OutputOption::Active, ..NewLayerShellSettings::default() };
    match kind {
        Kind::Bar => NewLayerShellSettings {
            anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
            size: Some((0, 96)),
            exclusive_zone: Some(-1),
            keyboard_interactivity: if listening { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None },
            namespace: Some("hearth-pilot-bar".into()),
            ..base
        },
        Kind::Panel => NewLayerShellSettings { anchor: Anchor::Top | Anchor::Right | Anchor::Bottom, size: Some((380, 0)), exclusive_zone: Some(-1), margin: Some((48, 16, 112, 0)), namespace: Some("hearth-pilot-steps".into()), ..base },
        Kind::Frame => NewLayerShellSettings { anchor: all, size: Some((0, 0)), exclusive_zone: Some(-1), events_transparent: true, namespace: Some("hearth-pilot-frame".into()), ..base },
        Kind::Numbers => NewLayerShellSettings { anchor: all, size: Some((0, 0)), exclusive_zone: Some(-1), events_transparent: true, namespace: Some("hearth-pilot-numbers".into()), ..base },
        Kind::Gets => NewLayerShellSettings { anchor: Anchor::Top | Anchor::Right | Anchor::Bottom, size: Some((400, 0)), exclusive_zone: Some(-1), margin: Some((48, 16, 112, 0)), namespace: Some("hearth-pilot-gets".into()), ..base },
        Kind::Ask => NewLayerShellSettings { anchor: Anchor::empty(), size: Some((560, 360)), exclusive_zone: Some(-1), keyboard_interactivity: KeyboardInteractivity::Exclusive, namespace: Some("hearth-pilot-ask".into()), ..base },
    }
}

impl App {
    fn wanted(&self) -> Vec<Kind> {
        let v = &self.v;
        let mut w = Vec::new();
        if v.phase != Phase::Hidden {
            w.push(Kind::Bar);
        }
        if matches!(v.phase, Phase::Thinking | Phase::Acting | Phase::Asking | Phase::Done | Phase::Problem | Phase::Playing) && (!v.steps.is_empty() || v.game.is_some() || v.phase == Phase::Problem) {
            w.push(Kind::Panel);
        }
        if v.in_control {
            w.push(Kind::Frame);
        }
        if !v.numbers.is_empty() {
            w.push(Kind::Numbers);
            // beside the numbers, unless the steps panel already has that side of the screen
            if !w.contains(&Kind::Panel) && v.ask.is_none() {
                w.push(Kind::Gets);
            }
        }
        if v.ask.is_some() {
            w.push(Kind::Ask);
        }
        w
    }

    /// Opens what the view needs and closes the rest.
    fn sync(&mut self, was_listening: bool) -> Task<Msg> {
        let want = self.wanted();
        let listening = self.v.phase == Phase::Listening;
        let mut tasks = Vec::new();
        // the bar takes the keyboard only while you talk: it's opened again when that changes
        if was_listening != listening {
            if let Some(id) = self.ids.remove(&Kind::Bar) {
                tasks.push(Task::done(Msg::RemoveWindow(id)));
            }
        }
        for k in [Kind::Bar, Kind::Panel, Kind::Frame, Kind::Numbers, Kind::Gets, Kind::Ask] {
            match (want.contains(&k), self.ids.get(&k).copied()) {
                (true, None) => {
                    let id = window::Id::unique();
                    self.ids.insert(k, id);
                    tasks.push(Task::done(Msg::NewLayerShell { settings: settings(k, listening), id }));
                }
                (false, Some(id)) => {
                    self.ids.remove(&k);
                    tasks.push(Task::done(Msg::RemoveWindow(id)));
                }
                _ => {}
            }
        }
        Task::batch(tasks)
    }

    fn kind(&self, id: window::Id) -> Option<Kind> {
        self.ids.iter().find(|(_, v)| **v == id).map(|(k, _)| *k)
    }
}

fn send(c: Cmd) {
    let e = engine::get();
    std::thread::spawn(move || e.handle(c));
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::View(v) => {
            let was = a.v.phase == Phase::Listening;
            if v.phase == Phase::Listening && !was {
                a.listen_at = Some(Instant::now());
                a.waves = vec![0.0; 28];
            }
            if v.phase == Phase::Listening {
                a.waves.remove(0);
                a.waves.push(v.level);
            }
            if v.ask.is_none() {
                a.words = None;
            }
            a.v = v;
            return a.sync(was);
        }
        Msg::Theme => a.p = hearth_ui::theme::load(),
        Msg::Tick => {}
        Msg::Resized(id, s) => {
            if matches!(a.kind(id), Some(Kind::Frame | Kind::Numbers)) {
                a.scr = s;
            }
        }
        Msg::Key(KEvent::KeyReleased { key, .. }) => {
            let talk_key = matches!(key.as_ref(), Key::Named(Named::Space | Named::Super | Named::Meta));
            if talk_key && a.v.phase == Phase::Listening {
                let held = a.listen_at.map(|t| t.elapsed().as_millis()).unwrap_or(0);
                let e = engine::get();
                std::thread::spawn(move || e.key_up(held));
            }
        }
        Msg::Key(KEvent::KeyPressed { key, .. }) => match key.as_ref() {
            Key::Named(Named::Escape) => send(if a.v.ask.is_some() { Cmd::Answer(false) } else { Cmd::Stop }),
            Key::Named(Named::Enter) if a.v.ask.is_some() => {
                if let Some(w) = a.words.take() {
                    send(Cmd::Words(w));
                } else {
                    send(Cmd::Answer(true));
                }
            }
            _ => {}
        },
        Msg::Key(_) => {}
        Msg::Do(what) => match what.as_str() {
            "stop" => send(Cmd::Stop),
            "yes" => send(Cmd::Answer(true)),
            "no" => send(Cmd::Answer(false)),
            "talk" => send(Cmd::Talk),
            "again" => {
                let heard = a.v.heard.clone();
                send(Cmd::Stop);
                if !heard.is_empty() {
                    send(Cmd::Do(heard));
                }
            }
            "settings" => {
                send(Cmd::Stop);
                if let Ok(me) = std::env::current_exe() {
                    let _ = std::process::Command::new(me).arg("settings").spawn();
                }
            }
            "hide-numbers" => send(Cmd::Numbers(false)),
            _ => {}
        },
        Msg::WordsOn => a.words = Some(a.v.ask.as_ref().map(|r| r.detail.clone()).unwrap_or_default()),
        Msg::Words(w) => a.words = Some(w),
        Msg::WordsSend => {
            if let Some(w) = a.words.take() {
                send(Cmd::Words(w));
            }
        }
        _ => {}
    }
    Task::none()
}

fn bx<'a>(c: Color, r: f32, line: Option<(Color, f32)>) -> impl Fn(&iced::Theme) -> container::Style + 'a {
    ui::boxed(c, r, line)
}

/// A key drawn as a small white cap (the boards' Super, Space and Esc).
fn keycap<'a>(p: &Pal, key: &'static str) -> Element<'a, Msg> {
    let _ = p;
    container(tb(key, 10.0, Color::BLACK)).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(bx(Color::WHITE, 9.0, None)).into()
}

/// A button with its key drawn as a white cap beside the words (board "Ask": Send [Enter], Don't send [Esc]).
fn key_chip<'a>(p: &Pal, label: String, key: &'static str, acc: bool, on: Msg) -> Element<'a, Msg> {
    let (bg, fg, line) = if acc { (p.accent, p.ink, p.accent) } else { (p.panel2, p.text, p.line) };
    let words = if acc { tb(label, 14.0, fg) } else { t(label, 14.0, fg) };
    let c = container(row![words, keycap(p, key)].spacing(8.0).align_y(iced::Center)).center_y(Length::Fixed(34.0)).padding(k::pad(0.0, 14.0, 0.0, 16.0)).style(bx(bg, 17.0, Some((line, 1.0))));
    k::click(c, Some(on))
}

/// One of the things it always stops before, as a rounded label in its own words (board "Ask"); it is not a button.
fn pill<'a>(p: &Pal, words: &'static str) -> Element<'a, Msg> {
    container(t(words, 11.0, p.text)).padding(k::pad(4.0, 10.0, 4.0, 10.0)).style(bx(p.panel2, 12.0, Some((p.line, 1.0)))).into()
}

/// The panels' own colour: see-through with the Glass look on Firebox (the boards' glass, blurred behind by Firebox),
/// otherwise wholly solid, so nothing behind shows through without a blur (the CI pictures showed text behind it).
fn panel_bg(p: &Pal) -> Color {
    let tint = solid_bg(p);
    match p.glass_alpha() {
        Some(a) => Pal::a(tint, (a + 0.05).min(0.95)),
        None => tint,
    }
}

/// The bar along the bottom stays solid: its surface is wider than the bar, so Firebox doesn't put glass behind it.
fn solid_bg(p: &Pal) -> Color {
    Pal::mix(Color { a: 1.0, ..p.bg }, Color::BLACK, 0.25)
}

/// The bar along the bottom (board "Talk").
fn bar(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let v = &a.v;
    let listening = v.phase == Phase::Listening;
    let mic_bg = if listening { ORANGE } else { p.panel2 };
    let mic = k::click(container(ui::glyph(ui::G::Sound, if listening { Color::BLACK } else { p.text }, 22.0, 2.0)).center_x(Length::Fixed(52.0)).center_y(Length::Fixed(52.0)).style(bx(mic_bg, 26.0, None)), Some(Msg::Do(if listening { "stop".into() } else { "talk".into() })));
    let state = match v.phase {
        Phase::Listening => "Listening…".to_string(),
        Phase::Thinking => "Thinking…".into(),
        Phase::Acting => "Working…".into(),
        Phase::Asking => "Waiting for you".into(),
        Phase::Playing => "Playing".into(),
        Phase::Done => "Done".into(),
        Phase::Problem => "Couldn't finish".into(),
        Phase::Hidden => String::new(),
    };
    let quote = if v.heard.is_empty() { if listening { "Say what you want done…".to_string() } else { String::new() } } else { format!("\u{201c}{}\u{201d}", v.heard) };
    let mut words = Column::new().spacing(2.0).push(tb(state, 12.0, if listening { ORANGE } else { p.muted })).push(tm(quote, 17.0, p.text));
    if matches!(v.phase, Phase::Done | Phase::Problem) && !v.said.is_empty() {
        words = words.push(t(v.said.clone(), 13.0, if v.phase == Phase::Problem { k::RED } else { p.muted }));
    }
    let wave: Element<'_, Msg> = if listening {
        let mut r = Row::new().spacing(3.0).align_y(iced::Center);
        for l in &a.waves {
            let h = (4.0 + l.min(1.0) * 34.0).round();
            r = r.push(container(Space::new()).width(Length::Fixed(3.0)).height(Length::Fixed(h)).style(bx(ORANGE, 1.5, None)));
        }
        r.into()
    } else {
        Space::new().into()
    };
    let hint: Element<'_, Msg> = match v.phase {
        Phase::Listening => row![t("Let go of", 12.0, p.muted), keycap(p, "Super"), keycap(p, "Space"), t("when you're done", 12.0, p.muted)].spacing(5.0).align_y(iced::Center).into(),
        Phase::Thinking | Phase::Acting | Phase::Playing => k::chip(p, "Stop", Ch::Plain, Sz::Md, Some(Msg::Do("stop".into()))),
        Phase::Problem => match &v.fix {
            Some((label, cmd)) => k::chip(p, label.clone(), Ch::Acc, Sz::Md, Some(Msg::Do(cmd.clone()))),
            None => Space::new().into(),
        },
        _ => Space::new().into(),
    };
    let inner = row![mic, container(words).width(Length::Fill), wave, hint].spacing(16.0).align_y(iced::Center);
    container(container(inner).padding(k::pad(10.0, 18.0, 10.0, 12.0)).width(Length::Fixed(a.scr.width.clamp(420.0, 880.0))).style(bx(solid_bg(p), 20.0, Some((if listening { ORANGE } else { p.line }, 1.0)))))
        .center_x(Length::Fill)
        .align_bottom(Length::Fill)
        .padding(k::pad(0.0, 0.0, 14.0, 0.0))
        .into()
}

fn mark<'a>(p: &Pal, m: Mark) -> Element<'a, Msg> {
    match m {
        Mark::Ok => ui::glyph(ui::G::Check, k::GREEN, 14.0, 2.0),
        Mark::Now => container(Space::new()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).style(bx(ORANGE, 5.0, None)).into(),
        Mark::Wait => container(Space::new()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).style(bx(Color::TRANSPARENT, 5.0, Some((p.muted, 1.0)))).into(),
        Mark::Bad => ui::glyph(ui::G::Close, k::RED, 14.0, 2.0),
    }
}

/// The steps panel on the right (board "Talk"), or the game's panel (board "Playing").
fn panel(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let v = &a.v;
    if let Some(g) = &v.game {
        return game_panel(a, g);
    }
    let head = row![
        ui::glyph(ui::G::Rocket, p.flame, 18.0, 1.8),
        column![tb("Hearth Pilot", 15.0, p.text), t(v.brain.clone(), 11.0, p.muted)].spacing(1.0),
        k::fill(),
        k::chip(p, format!("\u{23f1} {:.1} s", v.secs), Ch::Plain, Sz::Sm, None::<Msg>),
    ]
    .spacing(8.0)
    .align_y(iced::Center);
    let said = container(column![k::cap(p, "YOU SAID"), tm(format!("\u{201c}{}\u{201d}", v.heard), 13.0, p.text)].spacing(4.0)).padding(10.0).width(Length::Fill).style(bx(p.panel2, 10.0, Some((p.line, 1.0))));
    let mut steps = Column::new().spacing(8.0);
    for l in &v.steps {
        let mut c = Column::new().spacing(1.0).push(tm(l.text.clone(), 13.0, if l.mark == Mark::Wait { p.muted } else { p.text }));
        if !l.sub.is_empty() {
            c = c.push(t(l.sub.clone(), 11.0, if l.mark == Mark::Bad { k::RED } else { p.muted }));
        }
        steps = steps.push(row![container(mark(p, l.mark)).center_x(Length::Fixed(16.0)).padding(k::pad(2.0, 0.0, 0.0, 0.0)), c].spacing(8.0));
    }
    if v.phase == Phase::Problem {
        steps = steps.push(t(v.said.clone(), 13.0, k::RED));
    }
    let counts = row![
        k::chip(p, format!("{} action{}", v.actions, if v.actions == 1 { "" } else { "s" }), Ch::Plain, Sz::Sm, None::<Msg>),
        k::chip(p, format!("{} plan{}, {} picture{}", v.plans, if v.plans == 1 { "" } else { "s" }, v.pictures, if v.pictures == 1 { "" } else { "s" }), Ch::Plain, Sz::Sm, None::<Msg>),
    ]
    .spacing(6.0);
    let mut body = column![head, said, k::cap(p, "STEPS"), steps, k::fill(), counts].spacing(12.0).height(Length::Fill);
    if v.heard_here {
        body = body.push(t("\u{1f5e3} heard on this PC", 11.0, p.muted));
    }
    body = body.push(row![t("Stop:", 11.0, p.muted), keycap(p, "Esc"), keycap(p, "Esc"), t("or say \u{201c}stop\u{201d}", 11.0, p.muted)].spacing(5.0).align_y(iced::Center));
    container(body).padding(16.0).width(Length::Fill).height(Length::Fill).style(bx(panel_bg(p), 16.0, Some((p.line, 1.0)))).into()
}

/// The pad as it's held right now (board "Playing", "What it's pressing").
fn pad_view<'a>(p: &Pal, s: &crate::pad::State) -> Element<'a, Msg> {
    use crate::pad::*;
    let b = |label: &'static str, on: bool| -> Element<'a, Msg> { container(tb(label, 11.0, if on { Color::BLACK } else { p.muted })).center_x(Length::Fixed(26.0)).center_y(Length::Fixed(26.0)).style(bx(if on { ORANGE } else { p.panel2 }, 13.0, Some((p.line, 1.0)))).into() };
    let stick = |x: f32, y: f32| -> Element<'a, Msg> {
        let dot = container(Space::new()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).style(bx(if x.abs() + y.abs() > 0.2 { ORANGE } else { p.muted }, 5.0, None));
        container(dot).padding(k::pad(12.0 + y * 10.0, 12.0 - x * 10.0, 12.0 - y * 10.0, 12.0 + x * 10.0)).style(bx(p.panel2, 17.0, Some((p.line, 1.0)))).into()
    };
    let face = column![row![Space::new().width(Length::Fixed(26.0)), b("Y", s.is(BTN_Y))], row![b("X", s.is(BTN_X)), Space::new().width(Length::Fixed(26.0)), b("B", s.is(BTN_B))], row![Space::new().width(Length::Fixed(26.0)), b("A", s.is(BTN_A))]];
    let shoulders = row![b("LB", s.is(BTN_LB)), b("LT", s.lt > 0.5), k::fill(), b("RT", s.rt > 0.5), b("RB", s.is(BTN_RB))].spacing(4.0);
    column![shoulders, row![stick(s.lx, s.ly), k::fill(), stick(s.rx, s.ry), k::fill(), face].align_y(iced::Center), tm(s.words(), 12.0, p.text)].spacing(10.0).into()
}

fn game_panel<'a>(a: &'a App, g: &'a game::Live) -> Element<'a, Msg> {
    let p = &a.p;
    let mins = ((hearth_ui::time::now() - g.started).max(0) / 60) as i64;
    let started = if mins < 1 { "started just now".to_string() } else { format!("started {mins} min ago") };
    let head = row![ui::glyph(ui::G::Pad, p.flame, 18.0, 1.8), column![tb("Hearth Pilot is playing", 15.0, p.text), t(format!("{} · {started}", g.mode), 11.0, p.muted)].spacing(1.0), k::fill(), k::tag(p, g.level.clone(), Tag::Ok)].spacing(8.0).align_y(iced::Center);
    let goal = container(column![k::cap(p, "GOAL YOU GAVE IT"), tm(format!("\u{201c}{}\u{201d}", g.goal), 13.0, p.text), t(g.game.clone(), 11.0, p.muted)].spacing(4.0)).padding(10.0).width(Length::Fill).style(bx(p.panel2, 10.0, Some((p.line, 1.0))));
    let rows = column![
        k::kv(p, "Game brain", t(if g.brain.is_empty() { "Not used for this game".to_string() } else { g.brain.clone() }, 12.0, if g.mode == "Real time" { p.text } else { p.muted })),
        k::kv(p, "Coach", t(format!("Claude Haiku · {} looks", g.turns), 12.0, p.text)),
        k::kv(p, "Controller", t("Virtual Xbox controller", 12.0, p.text)),
    ]
    .spacing(6.0);
    let modes = row![
        k::chip(p, "Turn by turn", if g.mode == "Turn by turn" { Ch::Acc } else { Ch::Plain }, Sz::Sm, None::<Msg>),
        k::chip(p, "Real time", if g.mode == "Real time" { Ch::Acc } else { Ch::Plain }, Sz::Sm, None::<Msg>),
        k::chip(p, "Repeat a move", if g.mode == "Repeat a move" { Ch::Acc } else { Ch::Plain }, Sz::Sm, None::<Msg>),
    ]
    .spacing(6.0);
    let now = container(column![k::cap(p, "WHAT IT'S PRESSING"), pad_view(p, &g.pad), t(g.say.clone(), 12.0, p.muted)].spacing(8.0)).padding(10.0).width(Length::Fill).style(bx(p.panel2, 10.0, Some((p.line, 1.0))));
    let body = column![head, goal, rows, modes, now, k::fill(), k::chip(p, "Stop", Ch::Plain, Sz::Md, Some(Msg::Do("stop".into()))), t("Take over: touch your controller, or Guide+B", 11.0, p.muted)].spacing(12.0).height(Length::Fill);
    container(body).padding(16.0).width(Length::Fill).height(Length::Fill).style(bx(panel_bg(p), 16.0, Some((p.line, 1.0)))).into()
}

/// The orange frame and its chip while it has the mouse and keyboard.
fn frame(a: &App) -> Element<'_, Msg> {
    let chip = container(row![dot(ORANGE), tb(if a.v.game.is_some() { "\u{1f3ae} Hearth Pilot is playing" } else { "\u{1f399} Hearth Pilot is working" }, 12.0, Color::BLACK)].spacing(6.0).align_y(iced::Center)).padding(k::pad(5.0, 12.0, 5.0, 12.0)).style(bx(ORANGE, 12.0, None));
    let edge = container(Space::new()).width(Length::Fill).height(Length::Fill).style(bx(Color::TRANSPARENT, 10.0, Some((ORANGE, 3.0))));
    stack![edge, container(chip).center_x(Length::Fill).padding(k::pad(8.0, 0.0, 0.0, 0.0))].into()
}

fn dot<'a>(c: Color) -> Element<'a, Msg> {
    container(Space::new()).width(Length::Fixed(8.0)).height(Length::Fixed(8.0)).style(bx(Color::BLACK, 4.0, Some((c, 0.0)))).into()
}

/// The numbered boxes (board "See"): green, read from the app; amber, found in a picture.
fn numbers(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let mut layers: Vec<Element<'_, Msg>> = vec![Space::new().width(Length::Fill).height(Length::Fill).into()];
    for n in &a.v.numbers {
        let (x, y, w, h) = n.place;
        if w <= 0 || h <= 0 || x as f32 > a.scr.width || y as f32 > a.scr.height {
            continue;
        }
        let c = if n.from_picture { AMBER_BOX } else { GREEN_BOX };
        let label = container(tb(n.n.to_string(), 11.0, Color::BLACK)).padding(k::pad(1.0, 5.0, 1.0, 5.0)).style(bx(c, 4.0, None));
        let b = container(label).width(Length::Fixed(w as f32)).height(Length::Fixed(h as f32)).style(bx(Pal::a(c, 0.08), 4.0, Some((c, 1.5))));
        layers.push(container(b).padding(k::pad(y.max(0) as f32, 0.0, 0.0, x.max(0) as f32)).into());
    }
    let _ = p;
    iced::widget::Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
}

/// "What Hearth Pilot gets" (board "See"): the short list of text the AI is sent instead of a picture, with how many
/// came straight from the app and how many from a picture, and the switch that hides the numbers.
fn gets(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let mono = |s: String, size: f32, c: Color| t(s, size, c).font(iced::Font::MONOSPACE);
    let from_app = a.v.numbers.iter().filter(|n| !n.from_picture).count();
    let from_pic = a.v.numbers.len() - from_app;
    let pill = |s: String, c: Color| container(tb(s, 12.0, Color::BLACK)).padding(k::pad(3.0, 10.0, 3.0, 10.0)).style(bx(c, 10.0, None));
    let line = |n: &engine::Num| {
        let mut s = format!("[{}] {}", n.n, n.role);
        if !n.name.is_empty() {
            s.push_str(&format!(" \u{201c}{}\u{201d}", n.name.chars().take(40).collect::<String>()));
        }
        mono(s, 12.0, if n.from_picture { AMBER_BOX } else { p.text })
    };
    let mut list = Column::new().spacing(4.0);
    let (read, pic): (Vec<_>, Vec<_>) = a.v.numbers.iter().partition(|n| !n.from_picture);
    for n in read.iter().take(9) {
        list = list.push(line(*n));
    }
    if read.len() > 9 {
        list = list.push(mono(format!("\u{2026} {} more", read.len() - 9), 12.0, p.muted));
    }
    for n in pic.iter().take(4) {
        list = list.push(line(*n));
    }
    if !a.v.app.is_empty() {
        list = list.push(mono(format!("app in front: {}", a.v.app), 12.0, p.muted));
    }
    let key = |c: Color, head: &str, rest: &str| row![container(Space::new()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).style(bx(c, 5.0, None)), column![tb(head.to_string(), 12.0, p.text), t(rest.to_string(), 12.0, p.muted)].spacing(1.0)].spacing(8.0);
    let example = read.iter().find(|n| !n.name.is_empty() && n.role == "button").map(|n| format!("Say \u{201c}press {}\u{201d} or \u{201c}press {}\u{201d}: one step, no AI, straight from this list", n.name, n.n)).unwrap_or_else(|| "Say \u{201c}press\u{201d} and a number: one step, no AI".into());
    let body = column![
        tb("What Hearth Pilot gets", 20.0, p.text),
        t("Sent to the AI as a short list of text, not a picture", 12.0, p.muted),
        row![pill(format!("{from_app} read from the app"), GREEN_BOX), pill(format!("{from_pic} from a picture"), AMBER_BOX)].spacing(8.0),
        container(list).padding(14.0).width(Length::Fill).style(bx(Pal::a(Color::BLACK, 0.25), 10.0, Some((p.line, 1.0)))),
        key(GREEN_BOX, "Read from the app", "Mantel, Qt and GTK apps, Firefox, Chrome, Steam's desktop app"),
        key(AMBER_BOX, "From a picture", "games, drawings, video, a few web pages. Takes longer"),
        row![tb("\u{26a1}", 12.0, ORANGE), t(example, 12.0, p.muted)].spacing(8.0),
        k::fill(),
        row![t("Show these numbers on screen", 13.0, p.muted), k::fill(), k::switch(p, true, Some(Msg::Do("hide-numbers".into())))].align_y(iced::Center),
    ]
    .spacing(12.0)
    .height(Length::Fill);
    container(body).padding(20.0).width(Length::Fill).height(Length::Fill).style(bx(panel_bg(p), 18.0, Some((p.line, 1.0)))).into()
}

/// The card that asks before anything risky (board "Ask").
fn ask(a: &App) -> Element<'_, Msg> {
    let p = &a.p;
    let Some(r) = &a.v.ask else { return Space::new().into() };
    let mut c = Column::new().spacing(12.0).push(row![ui::glyph(ui::G::Shield, ORANGE, 18.0, 1.8), tb(r.question.clone(), 18.0, p.text)].spacing(8.0).align_y(iced::Center));
    c = c.push(t("Hearth Pilot stopped before doing it. Nothing has gone yet.", 13.0, p.muted));
    match &a.words {
        Some(w) => {
            c = c.push(text_input("New words", w).on_input(Msg::Words).on_submit(Msg::WordsSend).padding(10.0).size(14.0));
            c = c.push(row![k::chip(p, "Use these words", Ch::Acc, Sz::Lg, Some(Msg::WordsSend)), key_chip(p, "Don't send".into(), "Esc", false, Msg::Do("no".into()))].spacing(8.0).align_y(iced::Center));
        }
        None => {
            if !r.detail.is_empty() {
                c = c.push(container(t(format!("\u{201c}{}\u{201d}", r.detail), 14.0, p.text)).padding(12.0).width(Length::Fill).style(bx(p.panel2, 10.0, Some((p.line, 1.0)))));
            }
            let mut b = Row::new().spacing(8.0).align_y(iced::Center).push(key_chip(p, r.yes.clone(), "Enter", true, Msg::Do("yes".into())));
            if r.words {
                b = b.push(k::chip(p, "Change the words", Ch::Plain, Sz::Lg, Some(Msg::WordsOn)));
            }
            b = b.push(key_chip(p, r.no.clone(), "Esc", false, Msg::Do("no".into())));
            c = c.push(b).push(t("or just say \u{201c}yes\u{201d}", 12.0, p.muted));
        }
    }
    let mut always = Row::new().spacing(4.0);
    for w in crate::act::ALWAYS.iter().take(3) {
        always = always.push(pill(p, *w));
    }
    c = c.push(k::cap(p, "IT ALWAYS STOPS LIKE THIS BEFORE IT")).push(always);
    let mut more = Row::new().spacing(4.0);
    for w in crate::act::ALWAYS.iter().skip(3) {
        more = more.push(pill(p, *w));
    }
    c = c.push(more);
    container(c).padding(20.0).width(Length::Fill).height(Length::Fill).style(bx(panel_bg(p), 18.0, Some((ORANGE, 1.5)))).into()
}

fn view(a: &App, id: window::Id) -> Element<'_, Msg> {
    match a.kind(id) {
        Some(Kind::Bar) => bar(a),
        Some(Kind::Panel) => panel(a),
        Some(Kind::Frame) => frame(a),
        Some(Kind::Numbers) => numbers(a),
        Some(Kind::Gets) => gets(a),
        Some(Kind::Ask) => ask(a),
        None => Space::new().into(),
    }
}

fn window_events(e: Event, _s: iced::event::Status, id: window::Id) -> Option<Msg> {
    match e {
        Event::Window(window::Event::Opened { size, .. }) => Some(Msg::Resized(id, size)),
        Event::Window(window::Event::Resized(s)) => Some(Msg::Resized(id, s)),
        _ => None,
    }
}

fn views() -> futures::channel::mpsc::UnboundedReceiver<View> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    engine::get().watch(tx);
    rx
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut subs = vec![Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme), Subscription::run(views).map(Msg::View), iced::event::listen_with(window_events), iced::keyboard::listen().map(Msg::Key)];
    // the clock and the game's "started … ago" while it works; nothing at rest
    if matches!(a.v.phase, Phase::Thinking | Phase::Acting | Phase::Playing) {
        subs.push(iced::time::every(Duration::from_millis(250)).map(|_| Msg::Tick));
    }
    Subscription::batch(subs)
}

/// Does this desktop have layer-shell? Asked before anything is drawn (as hearth-pad-host does).
fn has_layer_shell() -> bool {
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, QueueHandle};
    struct S(bool);
    impl Dispatch<wl_registry::WlRegistry, ()> for S {
        fn event(st: &mut S, _: &wl_registry::WlRegistry, ev: wl_registry::Event, _: &(), _: &Connection, _: &QueueHandle<S>) {
            if let wl_registry::Event::Global { interface, .. } = ev {
                if interface == "zwlr_layer_shell_v1" {
                    st.0 = true;
                }
            }
        }
    }
    let Ok(conn) = Connection::connect_to_env() else { return false };
    let mut q = conn.new_event_queue();
    let qh = q.handle();
    let _reg = conn.display().get_registry(&qh, ());
    let mut s = S(false);
    q.roundtrip(&mut s).is_ok() && s.0
}

/// `hearth-pilot bar`: the overlays and the engine, serving the link until signed out.
/// `show`: one board's sample for CI's pictures (nothing is served, heard or pressed).
pub fn run(show: Option<&str>) -> i32 {
    // its surfaces always have alpha: with the Glass look on Firebox the panels are see-through, and Firebox puts the
    // glass behind them (background-effect.c, background_effect_auto_layer)
    hearth_ui::theme::mark_see_through_window();
    if !has_layer_shell() {
        if show.is_some() {
            eprintln!("hearth-pilot: this desktop has no layer-shell (or no Wayland), so the voice bar can't be drawn");
            return 4;
        }
        return headless();
    }
    if let Some(what) = show {
        engine::get().show(what);
    } else {
        let e = engine::get();
        if let Err(why) = link::serve(move |c| e.handle(c)) {
            eprintln!("hearth-pilot: {why}");
            return 0;
        }
        if prefs_numbers() {
            engine::get().numbers(true);
        }
        watch_talk_chord();
        crate::wake::watch();
        let _ = crate::wake::sync_autostart(crate::prefs::load().wake_word);
    }
    iced_layershell::disable_clipboard();
    std::env::set_var("HEARTH_SOFTBUFFER_ALPHA", "1");
    std::env::set_var("ICED_BACKEND", "tiny-skia");
    app::renderer("hearth-pilot");
    let r = daemon(new, || "hearth-pilot".to_string(), update, view)
        .subscription(subscription)
        .theme(|a: &App, _id: window::Id| app::iced_theme(&a.p))
        .style(|a: &App, _t: &iced::Theme| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: a.p.text })
        .settings(Settings { layer_settings: LayerShellSettings { start_mode: StartMode::Background, ..LayerShellSettings::default() }, default_font: app::INTER, ..Settings::default() })
        .run();
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("hearth-pilot: {e}");
            1
        }
    }
}

/// Steam Game Mode (gamescope draws no overlays of other apps): the engine works the same without the bar, talked to
/// by View + Guide, the wake word and Hearth Pilot's Game Mode panel (hosts/decky-hearth-pilot), which shows what's
/// happening from engine::now_file(). Serves until signed out.
fn headless() -> i32 {
    let e = engine::get();
    e.go_headless();
    let served = e.clone();
    if let Err(why) = link::serve(move |c| served.handle(c)) {
        eprintln!("hearth-pilot: {why}");
        return 0;
    }
    watch_talk_chord();
    crate::wake::watch();
    eprintln!("hearth-pilot: no overlay can be drawn here, so it works without the bar ({})", engine::now_file().display());
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }
}

/// View + Guide on the person's own controller: held, it talks like Super+Space; let go, it stops listening
/// (Settings › Hearth Pilot › On a controller, read each time the chord is pressed, so a change counts at once).
fn watch_talk_chord() {
    let pads: std::sync::Arc<std::sync::Mutex<HashMap<usize, (crate::pad::State, Option<Instant>)>>> = Default::default();
    crate::pad::watch(
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        std::sync::Arc::new(move |n, touch| {
            let crate::pad::Touch::Button(code, down) = touch else { return };
            let mut m = pads.lock().unwrap_or_else(|e| e.into_inner());
            let (s, since) = m.entry(n).or_default();
            let was = crate::pad::is_talk_chord(s);
            s.set(code, down);
            let now = crate::pad::is_talk_chord(s);
            if now && !was && crate::prefs::load().pad_chord {
                *since = Some(Instant::now());
                let e = engine::get();
                std::thread::spawn(move || e.handle(Cmd::Talk));
            } else if was && !now {
                if let Some(t0) = since.take() {
                    let (e, held) = (engine::get(), t0.elapsed().as_millis());
                    std::thread::spawn(move || e.key_up(held));
                }
            }
        }),
    );
}

fn prefs_numbers() -> bool {
    crate::prefs::load().show_numbers
}
