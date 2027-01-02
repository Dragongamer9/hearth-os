//! The installer's screens: one window in the middle and one question a page (the owner's boards 29 to 36, Dec 30, 2026). Its sizes are
//! the boards' (1920 x 1080), made smaller or bigger to fit the screen by `scale`.

use crate::draw::{self, Icon};
use crate::look::{self, Can, Sign};
use crate::looks::{a as alpha, Vars};
use crate::shade::shade;
use crate::stops::{self, Kind};
use crate::{gb, osk_rows, zones, App, At, Box_, Job, Msg, Start, Using, What, F, FIELDS, LAYOUTS};
use iced::font::Weight;
use iced::widget::{column, container, row, scrollable, space, stack, text, text_input, Column, Row, Space};
use iced::{Background, Border, Center, Color, Element, Fill, Font, Length, Padding, Shadow, Theme, Vector};
use serde_json::Value;

type E<'a> = Element<'a, Msg>;

// ------------------------------------------------------------------ small pieces

/// Barlow, the brand's own letters (they come with the installer).
fn face(w: Weight) -> Font {
    match w {
        Weight::Thin | Weight::ExtraLight | Weight::Light | Weight::Normal => Font::with_name("Barlow"),
        Weight::Medium => Font { weight: Weight::Medium, ..Font::with_name("Barlow Medium") },
        _ => Font { weight: Weight::Semibold, ..Font::with_name("Barlow SemiBold") },
    }
}
fn txt<'a>(s: impl Into<String>, size: f32, w: Weight, c: Color) -> iced::widget::Text<'a> {
    text(s.into()).size(size).color(c).font(face(w))
}
fn gap<'a>(w: f32, h: f32) -> Space {
    space().width(w).height(h)
}
fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}
fn style(bg: impl Into<Background> + Copy + 'static, r: f32, line: Option<(Color, f32)>, shadow: Shadow) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(bg.into()), border: Border { color: line.map_or(Color::TRANSPARENT, |l| l.0), width: line.map_or(0.0, |l| l.1), radius: r.into() }, shadow, ..Default::default() }
}
fn title_<'a>(s: impl Into<String>, size: f32, c: Color, line: f32, middle: bool) -> E<'a> {
    crate::tight::title(s, size, face(Weight::Semibold), c, line, 0.0, middle)
}

/// How big everything is drawn: the boards' own size on a full HD screen and up, a little smaller on a small laptop or a handheld (never
/// so small that it can't be read), and bigger when that was asked for.
pub fn scale(a: &App) -> f32 {
    let (w, h) = (a.size.width, a.size.height);
    let k = (w / 1600.0).min(h / 900.0).clamp(0.8, 1.0).max((w / 1920.0).min(h / 1080.0)).min(2.0);
    if a.big { k * 1.2 } else { k }
}
/// The window: how wide, how tall, and whether its left side fits.
fn room(a: &App) -> (f32, f32, bool) {
    let k = scale(a);
    let (w, h) = ((1400.0 * k).min(a.size.width - 32.0), (800.0 * k).min(a.size.height - CORNER * k - 20.0));
    (w, h, w - 520.0 * k > 600.0 * k)
}
/// The room under the window for the pictures in the corners.
const CORNER: f32 = 84.0;

/// Whether a control shows that it has the focus: with keys or a controller. A mouse or a finger is its own pointer.
fn seen(a: &App, name: &str) -> bool {
    !name.is_empty() && a.now() == name && matches!(a.using, Using::Keys | Using::Pad)
}

/// A box with a thin line, for the look at a PC before it moves.
fn panel<'a>(v: &Vars, bg: Color, line: Color, inner: container::Container<'a, Msg>) -> E<'a> {
    inner.style(style(bg, v.r, Some((line, 1.0)), Shadow::default())).into()
}

#[derive(Clone, Copy, PartialEq)]
enum B {
    Main,
    Plain,
}

fn btn<'a>(a: &App, k: f32, name: &str, label: &str, how: B, off: bool) -> E<'a> {
    let v = &a.v;
    let dim = if off { 0.45 } else { 1.0 };
    let ink = alpha(if how == B::Main { v.ink } else { v.text }, dim);
    let (r, line) = (12.0 * k, if seen(a, name) { (v.text, 3.0) } else if how == B::Main { (alpha(v.warm, dim), 1.0) } else { (v.line, 1.0) });
    let words = txt(label, 19.0 * k, Weight::Semibold, ink).wrapping(text::Wrapping::None);
    let c = container(words).center_y(52.0 * k).padding([0.0, 30.0 * k]);
    let c = if label.chars().count() < 9 { container(c).center_x(150.0 * k) } else { c };
    let c = match how {
        B::Main => c.style(style(draw::below(alpha(v.hot, dim), alpha(v.btn_hi, dim)), r, Some(line), Shadow::default())),
        B::Plain => c.style(style(v.panel, r, Some(line), Shadow::default())),
    };
    stops::stop(c, name, Kind::Press)
}
/// A few words that can be pressed.
fn link<'a>(a: &App, k: f32, name: &str, label: &str) -> E<'a> {
    let v = &a.v;
    let line = if seen(a, name) { v.text } else { Color::TRANSPARENT };
    stops::stop(container(txt(label, 18.0 * k, Weight::Semibold, v.accent).wrapping(text::Wrapping::None)).padding([8.0 * k, 12.0 * k]).style(style(Color::TRANSPARENT, 9.0 * k, Some((line, 3.0)), Shadow::default())), name, Kind::Press)
}
/// A picture that can be pressed.
fn press<'a>(a: &App, k: f32, name: &str, i: Icon, c: Color) -> E<'a> {
    let line = if seen(a, name) { a.v.text } else { Color::TRANSPARENT };
    stops::stop(container(draw::icon(i, c, 28.0 * k)).center_x(48.0 * k).center_y(48.0 * k).style(style(Color::TRANSPARENT, 12.0 * k, Some((line, 3.0)), Shadow::default())), name, Kind::Press)
}

/// Which one of a few is picked.
fn dot<'a>(v: &Vars, k: f32, on: bool) -> E<'a> {
    let s = 24.0 * k;
    let inner = container(space().width(10.0 * k).height(10.0 * k)).style(style(if on { v.bg2 } else { Color::TRANSPARENT }, 5.0 * k, None, Shadow::default()));
    container(inner).center_x(s).center_y(s).style(style(if on { v.accent } else { Color::TRANSPARENT }, s / 2.0, (!on).then_some((v.muted, 2.0)), Shadow::default())).into()
}
/// On or off.
fn tick<'a>(v: &Vars, k: f32, on: bool) -> E<'a> {
    let s = 26.0 * k;
    let inner: E = if on { draw::icon(draw::CHECK, v.ink, 20.0 * k) } else { space().into() };
    container(inner).center_x(s).center_y(s).style(style(if on { v.accent } else { Color::TRANSPARENT }, 7.0 * k, (!on).then_some((v.muted, 2.0)), Shadow::default())).into()
}

/// A line of a page: its picture, words, and what's at its end. `on`: it's the one that's picked. `name` empty: it can't be pressed.
fn line<'a>(a: &App, name: &str, i: Option<Icon>, title: impl Into<String>, sub: impl Into<String>, right: E<'a>, on: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let sub = sub.into();
    let mut words = Column::new().spacing(3.0 * k).push(txt(title, 20.0 * k, Weight::Semibold, v.text).line_height(1.2));
    if !sub.is_empty() {
        words = words.push(txt(sub, 17.0 * k, Weight::Normal, v.muted).line_height(1.25));
    }
    let mut r = Row::new().spacing(18.0 * k).align_y(Center);
    if let Some(i) = i {
        r = r.push(draw::icon(i, if on { v.accent } else { v.text }, 30.0 * k));
    }
    boxed(a, name, r.push(words.width(Fill)).push(right).into(), on)
}
fn boxed<'a>(a: &App, name: &str, inner: E<'a>, on: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let edge = if seen(a, name) { (v.text, 3.0) } else if on { (v.accent, 1.5) } else { (v.line, 1.0) };
    let el = container(inner).padding([15.0 * k, 20.0 * k]).width(Fill).style(style(if on { v.soft } else { v.panel }, v.r * k, Some(edge), Shadow::default()));
    if name.is_empty() { el.into() } else { stops::stop(el, name, Kind::Press) }
}
/// Two lines side by side (one over the other where there isn't room).
fn two<'a>(a: &App, x: E<'a>, y: E<'a>) -> E<'a> {
    let k = scale(a);
    if room(a).0 < 640.0 { column![x, y].spacing(10.0 * k).into() } else { row![container(x).width(Length::FillPortion(1)), container(y).width(Length::FillPortion(1))].spacing(12.0 * k).into() }
}
fn over_line<'a>(a: &App, s: &str) -> E<'a> {
    let k = scale(a);
    container(txt(s, 19.0 * k, Weight::Semibold, a.v.text)).padding(pad(12.0 * k, 0.0, 0.0, 4.0 * k)).into()
}
fn chip<'a>(a: &App, name: String, label: &str, on: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let edge = if seen(a, &name) { (v.text, 3.0) } else if on { (v.accent, 1.5) } else { (v.line, 1.0) };
    let c = container(txt(label, 17.0 * k, Weight::Medium, v.text)).center_y(42.0 * k).padding([0.0, 18.0 * k]).style(style(if on { v.soft } else { v.panel }, 21.0 * k, Some(edge), Shadow::default()));
    stops::stop(c, name, Kind::Press)
}
fn wrap<'a>(k: f32, v: Vec<E<'a>>) -> E<'a> {
    Row::with_children(v).spacing(8.0 * k).wrap().vertical_spacing(8.0 * k).into()
}
fn nothing<'a>() -> E<'a> {
    space().into()
}

/// Room at each side of a scrolling part, so its bar is beside what it scrolls and never on it.
const BAR: f32 = 12.0;

/// A part of the page that scrolls when it doesn't fit.
fn scroll<'a>(a: &App, inner: E<'a>, below: f32) -> E<'a> {
    let v = a.v;
    let s = scrollable(container(inner).padding(pad(4.0, BAR, below, BAR)).width(Fill)).id("page").height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8.0).scroller_width(8.0))).style(move |t: &Theme, s| {
        let mut st = scrollable::default(t, s);
        st.vertical_rail.background = None;
        // (plain to see: on a small laptop there's more under the fold)
        st.vertical_rail.scroller.background = alpha(v.muted, 0.6).into();
        st.vertical_rail.scroller.border.radius = 4.0.into();
        st
    });
    stops::area(s, "page")
}

// ------------------------------------------------------------------ the window

/// What's on a page: its picture, its words, the part that scrolls, and its buttons.
struct Page<'a> {
    art: E<'a>,
    title: String,
    lead: String,
    body: E<'a>,
    foot: Vec<E<'a>>,
    /// Which of the six steps it is.
    step: usize,
    back: bool,
}

/// How many steps the dots show.
const STEPS: usize = 6;

fn show<'a>(a: &'a App, p: Page<'a>) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let (w, h, wide) = room(a);
    let dots = Row::with_children((0..STEPS).map(|i| container(space().width(if i == p.step { 30.0 * k } else { 9.0 * k }).height(9.0 * k)).style(style(if i <= p.step { v.accent } else { alpha(v.text, 0.2) }, 4.5 * k, None, Shadow::default())).into())).spacing(9.0 * k);
    let mut right = Column::new();
    let mut left = None;
    let arrow = p.back.then(|| press(a, k, "back", draw::LEFT, v.text));
    let mut foot = Row::new().spacing(14.0 * k).align_y(Center);
    if wide {
        let side = 520.0 * k;
        let mut s = stack![draw::glow(v, side, h), container(p.art).center(Fill), container(dots).align_bottom(Fill).center_x(Fill).padding(pad(0.0, 0.0, 34.0 * k, 0.0))];
        if let Some(b) = arrow {
            s = s.push(container(b).padding(pad(16.0 * k, 0.0, 0.0, 18.0 * k)));
        }
        let (r, bg) = (22.0 * k - 1.0, draw::below(v.side, v.side2));
        left = Some(container(s).width(side).height(Fill).style(move |_: &Theme| container::Style { background: Some(bg), border: Border { radius: iced::border::Radius { top_left: r, bottom_left: r, top_right: 0.0, bottom_right: 0.0 }, ..Default::default() }, ..Default::default() }));
        foot = foot.push(space().width(Fill));
    } else {
        if let Some(b) = arrow {
            right = right.push(b);
        }
        foot = foot.push(dots).push(space().width(Fill));
    }
    for b in p.foot {
        foot = foot.push(b);
    }
    let small = !wide || h < 560.0;
    right = right
        .push(container(title_(p.title, if small { 36.0 } else { 44.0 } * k, v.text, 1.1, false)).padding([0.0, BAR]))
        .push(container(txt(p.lead, 21.0 * k, Weight::Normal, v.muted).line_height(1.35)).padding(pad(10.0 * k, BAR, 14.0 * k, BAR)))
        .push(container(scroll(a, p.body, 10.0)).height(Fill))
        .push(container(foot).padding(pad(14.0 * k, BAR, 0.0, BAR)));
    let sides = if wide { 58.0 * k - BAR } else { 24.0 * k - BAR / 2.0 };
    let right = container(right).padding(if small { pad(26.0 * k, sides, 24.0 * k, sides) } else { pad(56.0 * k, sides, 40.0 * k, sides) }).width(Fill).height(Fill);
    let inner: E = match left { Some(l) => row![l, right].into(), None => right.into() };
    let window = container(inner).padding(1.0).width(w).height(h).style(style(v.bg2, 22.0 * k, Some((v.line, 1.0)), Shadow::default()));
    let window = shade(window, 22.0 * k, Shadow { color: alpha(Color::BLACK, if v.light { 0.28 } else { 0.55 }), offset: Vector::new(0.0, 26.0 * k), blur_radius: 70.0 * k });
    column![container(window).center(Fill), corners(a)].into()
}

/// The pictures in the corners: turning off, and what helps with seeing, typing, the network and the sound.
fn corners<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    // (the picture behind them is dark down there in both)
    let c = if v.light { Color::from_rgb8(0xff, 0xf0, 0xe4) } else { v.text };
    let bars = match &a.wifi {
        Some(crate::Wifi::Nets(l)) => l.iter().find(|n| n.here).map_or(0, |n| bars(n.signal)),
        _ => 0,
    };
    let right = row![
        press(a, k, "access", draw::ACCESS, c), press(a, k, "board", draw::KEYS, c), press(a, k, "c-wifi", if a.wired_net { draw::WIRED } else { draw::wifi(bars) }, c), press(a, k, "c-vol", if a.vol.is_none_or(|x| x.1) { draw::MUTED } else { draw::VOLUME }, c),
    ].spacing(6.0 * k);
    container(row![press(a, k, "off", draw::POWER, c), space().width(Fill), right].align_y(Center)).center_y(CORNER * k).padding(pad(0.0, 30.0 * k, 10.0 * k, 30.0 * k)).into()
}

fn bars(signal: u32) -> u32 {
    match signal { 75.. => 4, 50.. => 3, 30.. => 2, _ => 1 }
}

/// The six-sided pictures' colours.
fn hexagon<'a>(a: &App, i: Icon, two: (&str, &str)) -> E<'a> {
    let c = |s: &str| crate::looks::hex(s).unwrap_or(Color::BLACK);
    draw::hexagon(i, c(two.0), c(two.1), 250.0 * scale(a))
}
const IRON: (&str, &str) = ("#8b8390", "#48414c");
const BLUE: (&str, &str) = ("#8fb4ea", "#3f63ad");
const RED: (&str, &str) = ("#ff8a72", "#c23524");
const GOLD: (&str, &str) = ("#ffd58a", "#d98a2e");

// ------------------------------------------------------------------ Welcome, the internet

fn welcome<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let kb = LAYOUTS.iter().find(|l| l.0 == a.layout).map_or("US", |l| l.1);
    let body = stops::inside("page", || {
        let one = |name: &str, i: Icon, t: &str, s: &str, w: What| line(a, name, Some(i), t, s, dot(v, k, a.what == w), a.what == w);
        column![
            one("w-install", draw::DRIVE, "Install Brackhorn", "Put it on this PC. About 10 minutes.", What::Install), one("w-try", draw::USB, "Try it first", "Runs from this USB stick. Nothing on the PC changes.", What::Try),
            one("w-repair", draw::FIX, "Repair this PC", "Fix a Brackhorn that won't start. Your files stay.", What::Repair), gap(1.0, 6.0 * k), line(a, "keys", Some(draw::KEYS), format!("Keyboard: {kb}"), "", draw::icon(draw::DOWN, v.muted, 22.0 * k), false),
        ].spacing(10.0 * k)
    });
    show(a, Page { art: draw::beast(400.0 * k), title: "Welcome to Brackhorn".into(), lead: "What would you like to do?".into(), body: body.into(), foot: vec![btn(a, k, "next", "Next", B::Main, false)], step: 0, back: false })
}

fn internet<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let mut online = a.wired_net;
    let mut first: Vec<E> = Vec::new();
    if a.wired_net {
        first.push(line(a, "", Some(draw::WIRED), "Network cable", "Connected", draw::icon(draw::CHECK, v.accent, 28.0 * k), true));
    }
    let again = |t: &str| line(a, "rescan", Some(draw::REFRESH), t, "", nothing(), false);
    let body = stops::inside("page", || {
        let c = Column::with_children(first).spacing(10.0 * k);
        match &a.wifi {
        None => c.push(line(a, "", None, "Looking for Wi-Fi…", "", nothing(), false)),
        Some(crate::Wifi::None) => c.push(line(a, "", Some(draw::WIRED), "No Wi-Fi on this PC", "A network cable works too, if you want the internet.", nothing(), false)).push(again(if a.scanning { "Looking…" } else { "Look again" })),
        Some(crate::Wifi::Off) => c.push(line(a, "wifion", Some(draw::wifi(0)), if a.scanning { "Turning Wi-Fi on…" } else { "Wi-Fi is off: turn it on" }, "Nothing happens? Use the switch or key for it on your PC.", nothing(), false)),
        Some(crate::Wifi::Nets(l)) => {
            let mut c = c;
            for n in l.iter().filter(|n| n.here) {
                online = true;
                c = c.push(line(a, "", Some(draw::wifi(bars(n.signal))), n.name.clone(), "Connected", draw::icon(draw::CHECK, v.accent, 28.0 * k), true));
            }
            for (i, n) in l.iter().filter(|n| !n.here).enumerate() {
                let sub = if a.joining.as_ref() == Some(&n.name) { "Connecting…" } else if n.locked { "Needs a password" } else { "Open" };
                let lock = if n.locked { draw::icon(draw::LOCK, v.text, 24.0 * k) } else { nothing() };
                c = c.push(line(a, &format!("net-{i}"), Some(draw::wifi(bars(n.signal))), n.name.clone(), sub, lock, false));
            }
            c.push(again(if a.scanning { "Looking for networks…" } else { "Look again" }))
        }
        }
    });
    let foot = if online { vec![btn(a, k, "skip", "Skip", B::Plain, false), btn(a, k, "next", "Next", B::Main, false)] } else { vec![btn(a, k, "next", "Skip", B::Main, false)] };
    show(a, Page { art: hexagon(a, draw::GLOBE, BLUE), title: "Connect to the internet".into(), lead: "You can skip this. Everything needed is on the USB stick.".into(), body: body.into(), foot, step: 1, back: true })
}

// ------------------------------------------------------------------ the drive

pub fn what_is_on(d: &Value) -> String {
    let v: Vec<String> = d["systems"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str().map(str::to_string)).collect();
    if !v.is_empty() { v.join(", ") } else if d["parts"].as_array().is_some_and(|p| !p.is_empty()) { "Files, no system found".into() } else { "Empty".into() }
}

/// What's on a drive in words: each system and its size, the rest of what's used, and what nothing uses.
fn told(d: &Value) -> String {
    let parts: Vec<&Value> = d["parts"].as_array().into_iter().flatten().collect();
    let systems: Vec<&Value> = d["systems"].as_array().into_iter().flatten().collect();
    let size = |p: &Value| p["size"].as_f64().unwrap_or(0.0);
    let mut v: Vec<String> = systems.iter().map(|s| {
        let z = parts.iter().find(|p| p["dev"] == s["part"]).map(|p| format!(", {}", gb(&p["size"]))).unwrap_or_default();
        format!("{}{z}", s["name"].as_str().unwrap_or("A system"))
    }).collect();
    let rest: f64 = parts.iter().filter(|p| !systems.iter().any(|s| s["part"] == p["dev"])).map(|p| size(p)).sum();
    if rest > 2e9 {
        v.push(format!("{}, {}", if systems.is_empty() { "Files" } else { "Other files" }, gb(&rest.into())));
    }
    if v.is_empty() {
        return if parts.is_empty() { "Empty".into() } else { "Nearly empty".into() };
    }
    if d["free"].as_f64().unwrap_or(0.0) > 2e9 {
        v.push(format!("Free, {}", gb(&d["free"])));
    }
    v.join("  ·  ")
}

fn drive_line<'a>(a: &App, d: &Value, i: usize) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let small = d["tooSmall"] == true;
    let on = !small && a.looked_at() == Some(i);
    let dim = if small { 0.5 } else { 1.0 };
    let systems = d["systems"].as_array().cloned().unwrap_or_default();
    let size = d["size"].as_f64().unwrap_or(1.0).max(1.0);
    let mut bar = Row::new().spacing(3.0 * k);
    let mut used = 0.0;
    for p in d["parts"].as_array().into_iter().flatten().filter(|p| p["size"].as_f64() > Some(0.0)) {
        let kind = systems.iter().find(|s| s["part"] == p["dev"]).and_then(|s| s["kind"].as_str());
        let c = match kind { Some("windows") => v.win, Some("linux") => v.warm, _ => Color::from_rgb8(0xc6, 0xa1, 0xea) };
        let share = (p["size"].as_f64().unwrap_or(0.0) / size).clamp(0.004, 1.0);
        used += share;
        bar = bar.push(container(space()).height(12.0 * k).width(Length::FillPortion((share * 1000.0) as u16 + 1)).style(style(alpha(c, dim), 3.0, None, Shadow::default())));
    }
    if used < 0.995 {
        bar = bar.push(space().width(Length::FillPortion(((1.0 - used) * 1000.0) as u16 + 1)));
    }
    let model = hearth_ui::ui::fit(d["model"].as_str().unwrap_or("Drive"), 40);
    let words = column![
        row![container(txt(model, 20.0 * k, Weight::Semibold, alpha(v.text, dim)).wrapping(text::Wrapping::None)).clip(true).width(Fill), txt(format!("{}{}", gb(&d["size"]), if d["tran"] == "usb" { ", USB" } else { "" }), 18.0 * k, Weight::Normal, alpha(v.muted, dim))].spacing(12.0 * k),
        gap(1.0, 11.0 * k), container(bar).height(12.0 * k).width(Fill).clip(true).style(style(alpha(v.text, 0.09), 6.0 * k, None, Shadow::default())), gap(1.0, 8.0 * k),
        txt(if small { "Too small: Brackhorn needs at least 31 GB".to_string() } else { told(d) }, 17.0 * k, Weight::Normal, if small { v.danger } else { v.muted }),
    ];
    let end: E = if small { gap(24.0 * k, 1.0).into() } else { dot(v, k, on) };
    let r = row![draw::icon(if d["tran"] == "usb" { draw::USB } else { draw::DRIVE }, if on { v.accent } else { alpha(v.text, dim) }, 30.0 * k), words.width(Fill), end].spacing(18.0 * k);
    boxed(a, if small { String::new() } else { format!("disk-{i}") }.as_str(), r.into(), on)
}

fn drive<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let list = a.list();
    let say = |i: Icon, t: &str, s: String| line(a, "", Some(i), t, s, nothing(), false);
    let mut foot: Vec<E> = Vec::new();
    let body: E = stops::inside("page", || match &a.drives {
        None => line(a, "", None, "Looking at the drives in this PC…", "", nothing(), false),
        Some(Err(e)) => say(draw::DRIVE, "The drives couldn't be read", e.clone()),
        Some(Ok(d)) if d["efi"] == false => say(draw::POWER, "The PC started the old way (BIOS)", "Brackhorn needs UEFI. Restart, open your PC's boot menu and pick the USB stick's UEFI entry.".into()),
        Some(Ok(_)) if list.is_empty() => say(draw::DRIVE, "No drive to install on", "Brackhorn needs a drive of at least 31 GB, inside the PC or on USB.".into()),
        Some(Ok(_)) => {
            let mut c = Column::with_children(list.iter().enumerate().map(|(i, d)| drive_line(a, d, i))).spacing(10.0 * k);
            if let Some(d) = a.looked_at().and_then(|i| list.get(i)) {
                let name = d["model"].as_str().unwrap_or("").split_whitespace().next().unwrap_or("this drive").to_string();
                if d["beside"] == true {
                    let keep = !a.whole;
                    c = c.push(over_line(a, &format!("On the {name}"))).push(two(a, line(a, "how-keep", None, "Keep what's there", format!("Use the free {}", gb(&d["free"])), dot(v, k, keep), keep), line(a, "how-whole", None, "Use the whole drive", "Erases everything on it", dot(v, k, !keep), !keep)));
                } else if d["parts"].as_array().is_some_and(|p| !p.is_empty()) {
                    c = c.push(container(txt(format!("Brackhorn would take this whole drive, and {} would be gone: there isn't enough free space on it to keep what's there. You're asked again before anything is erased.", match what_is_on(d).as_str() { "Files, no system found" | "Empty" => "every file on it".to_string(), s => format!("{s} and every file on it") }), 17.0 * k, Weight::Normal, v.muted).line_height(1.35)).padding([6.0 * k, 4.0 * k]));
                }
            }
            c.into()
        }
    });
    if a.looked_at().is_some() && !matches!(&a.drives, Some(Ok(d)) if d["efi"] == false) {
        foot.push(btn(a, k, "next", "Next", B::Main, false));
    } else if a.drives.is_some() {
        // (none, or all of them too small: another one can be plugged in)
        foot.push(btn(a, k, "redisks", "Look again", B::Main, false));
    }
    show(a, Page { art: hexagon(a, draw::MONITOR, IRON), title: "Where should it go?".into(), lead: "Nothing changes until the last step.".into(), body, foot, step: 2, back: true })
}

/// Only for a whole drive with something on it or not: asked once more, and held, not just pressed.
fn confirm<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let Some((d, _)) = a.drive() else { return drive(a) };
    let has = what_is_on(&d);
    let first = match has.as_str() {
        "Empty" => "Nothing was found on it.".to_string(),
        "Files, no system found" => "It has files on it. They will be gone.".into(),
        s => format!("It has {s} on it. That, and every file on this drive, will be gone."),
    };
    let body = stops::inside("page", || column![
        line(a, "", Some(draw::DRIVE), d["model"].as_str().unwrap_or("This drive"), told(&d), txt(gb(&d["size"]), 18.0 * k, Weight::Normal, v.muted).into(), false),
        container(txt("Nothing happens yet: you see everything once more before it starts.", 18.0 * k, Weight::Normal, v.muted).line_height(1.35)).padding([8.0 * k, 4.0 * k]),
    ].spacing(10.0 * k));
    show(a, Page { art: hexagon(a, draw::WARN, RED), title: "Erase this whole drive?".into(), lead: first, body: body.into(), foot: vec![hold(a)], step: 2, back: true })
}

/// Hold to erase: the bar in it fills while it's held.
fn hold<'a>(a: &App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let words = match a.using { Using::Pad => "Hold A to erase it", Using::Finger | Using::Mouse => "Press and hold to erase it", Using::Keys => "Hold Enter to erase it" };
    let (h, r) = (52.0 * k, 12.0 * k);
    let done = a.hold.map(|(t, _)| (t.elapsed().as_secs_f32() / 1.5).min(1.0)).unwrap_or(0.0);
    let red = Color::from_rgb8(0xb8, 0x33, 0x20);
    let label = container(txt(words, 19.0 * k, Weight::Semibold, Color::WHITE).wrapping(text::Wrapping::None)).center_y(h).padding([0.0, 34.0 * k]);
    let fill = row![container(space()).height(Fill).width(Length::FillPortion((done * 1000.0) as u16 + 1)).style(style(alpha(Color::WHITE, if done > 0.0 { 0.3 } else { 0.0 }), r, None, Shadow::default())), space().width(Length::FillPortion(((1.0 - done) * 1000.0) as u16 + 1))];
    let line = if seen(a, "erase") { (v.text, 3.0) } else { (alpha(Color::WHITE, 0.25), 1.0) };
    stops::stop(container(stack![label].push_under(fill)).style(style(red, r, Some(line), Shadow::default())).clip(true), "erase", Kind::Hold)
}

// ------------------------------------------------------------------ you, how it looks, the time zone

fn input<'a>(a: &'a App, f: F, label: &'a str, hint: &'a str) -> E<'a> {
    let (v, k) = (a.v, scale(a));
    let id = FIELDS.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or("");
    let on = a.now() == id || a.osk == Some(f);
    let secret = matches!(f, F::Pw | F::Pw2 | F::Wifi) && !a.peek;
    let e = text_input("", a.field(f)).id(id).secure(secret).size(20.0 * k).padding([14.0 * k, 18.0 * k]).font(face(Weight::Normal)).on_input(move |t| Msg::Set(f, t)).on_submit(Msg::Enter).style(move |_: &Theme, _| text_input::Style {
        background: Color::TRANSPARENT.into(), border: Border::default(), icon: v.text, placeholder: v.muted, value: v.text, selection: v.accent_line,
    });
    let mut r = Row::new().align_y(Center).push(e);
    match f {
        F::Pw => r = r.push(press(a, k, "eye", draw::EYE, if a.peek { v.accent } else { v.text })),
        F::Pw2 if !a.pw.is_empty() && a.pw == a.pw2 => r = r.push(container(draw::icon(draw::CHECK, v.ok, 26.0 * k)).center_x(48.0 * k)),
        _ => {}
    }
    let edge = if on { (v.accent, 2.0) } else { (v.line, 1.0) };
    let field = container(r).center_y(54.0 * k).width(Fill).style(style(v.panel2, 12.0 * k, Some(edge), Shadow::default()));
    let mut c = Column::new().spacing(7.0 * k).width(Fill);
    if !label.is_empty() {
        c = c.push(txt(label, 18.0 * k, Weight::Semibold, v.text));
    }
    c = c.push(stops::stop(field, id, Kind::Input));
    match a.complaint(f) {
        Some(w) => c = c.push(txt(w, 16.0 * k, Weight::Medium, v.danger)),
        None if !hint.is_empty() => c = c.push(txt(hint, 16.0 * k, Weight::Normal, v.muted)),
        None => {}
    }
    c.into()
}

/// A box to tick.
fn ticked<'a>(a: &App, name: &str, label: &str, on: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let line = if seen(a, name) { v.text } else { Color::TRANSPARENT };
    let r = row![tick(v, k, on), txt(label, 19.0 * k, Weight::Normal, v.text)].spacing(14.0 * k).align_y(Center);
    stops::stop(container(r).padding([8.0 * k, 8.0 * k]).style(style(Color::TRANSPARENT, 9.0 * k, Some((line, 3.0)), Shadow::default())), name, Kind::Press)
}

fn you<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let body = stops::inside("page", || {
        let mut c = column![input(a, F::Full, "Your name", "")].spacing(16.0 * k);
        if !a.none {
            c = c.push(input(a, F::Pw, "Password", "")).push(input(a, F::Pw2, "Type it again", "")).push(ticked(a, "sw-ask", "Ask for it every time the PC starts", a.ask));
        }
        if a.more {
            c = c.push(two(a, input(a, F::User, "Short name", "For your home folder"), input(a, F::Host, "PC name", "How the PC shows up on your network")));
            c = c.push(ticked(a, "sw-nopass", if a.none { "No password: anybody at this PC can sign in" } else { "No password" }, a.none));
        }
        c
    });
    let art = container(draw::icon(draw::PERSON, Color::WHITE, 150.0 * k)).center_x(270.0 * k).center_y(270.0 * k).style(style(draw::below(v.hot, v.btn_hi), 135.0 * k, None, Shadow::default()));
    let more = link(a, k, "more", if a.more { "Fewer choices" } else { "More choices" });
    show(a, Page { art: art.into(), title: "Who's using this PC?".into(), lead: "This makes your account. It stays on this PC.".into(), body: body.into(), foot: vec![more, btn(a, k, "next", "Next", B::Main, !a.you_ok())], step: 3, back: true })
}

fn make<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let body = stops::inside("page", || {
        let one = |name: &str, label: &str, light: bool| -> E<'a> {
            let on = a.light() == light;
            let edge = if seen(a, name) { (v.text, 3.0) } else if on { (v.accent, 1.5) } else { (v.line, 1.0) };
            let c = column![draw::preview(light, 150.0 * k), container(row![txt(label, 20.0 * k, Weight::Semibold, v.text).width(Fill), dot(v, k, on)].align_y(Center)).padding(pad(12.0 * k, 6.0 * k, 4.0 * k, 6.0 * k))];
            stops::stop(container(c).padding(12.0 * k).width(Fill).style(style(if on { v.soft } else { v.panel }, 16.0 * k, Some(edge), Shadow::default())), name, Kind::Press)
        };
        let desk = a.start == Start::Desktop;
        let when = if a.found { "Found from your internet".into() } else { format!("{}, {} there now", zones::city(&a.zone), zones::there(&a.zone).0) };
        column![
            two(a, one("md-dark", "Dark", false), one("md-light", "Light", true)), over_line(a, "When the PC starts, open"),
            two(a, line(a, "st-desktop", Some(draw::MONITOR), "The desktop", "", dot(v, k, desk), desk), line(a, "st-game", Some(draw::PAD), "Game Mode", "", dot(v, k, !desk), !desk)),
            line(a, "", Some(draw::CLOCK), zones::name(&a.zone), when, btn(a, k, "tzmore", "Change", B::Plain, false), false),
        ].spacing(10.0 * k)
    });
    show(a, Page { art: hexagon(a, draw::SLIDERS, IRON), title: "Make it yours".into(), lead: "You can change these any time in Settings.".into(), body: body.into(), foot: vec![btn(a, k, "next", "Next", B::Main, false)], step: 4, back: true })
}

fn time<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let body = stops::inside("page", || {
        let mut regions: Vec<&str> = a.zones.iter().map(|z| z.split('/').next().unwrap_or("")).collect();
        regions.dedup();
        let mut l = Column::new().spacing(6.0 * k);
        for z in a.zones.iter().filter(|z| z.split('/').next() == Some(&a.region)) {
            let name = format!("tz-{z}");
            let on = *z == a.zone;
            let edge = if seen(a, &name) { (v.text, 3.0) } else if on { (v.accent, 1.5) } else { (v.line, 1.0) };
            let r = row![txt(zones::city(z), 18.0 * k, Weight::Medium, v.text).width(Fill), txt(zones::there(z).0, 17.0 * k, Weight::Normal, v.muted)].align_y(Center);
            l = l.push(stops::stop(container(r).center_y(ZONE_ROW * k).padding([0.0, 18.0 * k]).width(Fill).style(style(if on { v.soft } else { v.panel }, 12.0 * k, Some(edge), Shadow::default())), name, Kind::Press));
        }
        column![wrap(k, regions.into_iter().map(|r| chip(a, format!("rg-{r}"), r, r == a.region)).collect()), l].spacing(12.0 * k)
    });
    show(a, Page { art: hexagon(a, draw::CLOCK, GOLD), title: "Time zone".into(), lead: format!("{}, {} there now.", zones::name(&a.zone), zones::there(&a.zone).0), body: body.into(), foot: vec![btn(a, k, "next", "Done", B::Main, false)], step: 4, back: true })
}
/// How tall a line of that list is (6 more are between two of them).
pub const ZONE_ROW: f32 = 50.0;

// ------------------------------------------------------------------ the last look, installing, the end

fn review<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let (d, free) = a.drive().unwrap_or((Value::Null, false));
    let body = stops::inside("page", || {
        let one = |name: &str, i: Icon, t: String, s: String| line(a, "", Some(i), t, s, link(a, k, name, "Change"), false);
        let where_ = if free { format!("In the free {}. {} and your files stay.", gb(&d["free"]), what_is_on(&d)).replace("Files, no system found and your files", "Your files") } else { "The whole drive. Everything on it is erased.".to_string() };
        let who = if a.none { "No password".to_string() } else if a.ask { "Password asked at every start".into() } else { "Starts without asking for the password".into() };
        let net = match &a.wifi { Some(crate::Wifi::Nets(l)) => l.iter().find(|n| n.here).map(|n| n.name.clone()), _ => None };
        let (net, sub) = match net { Some(n) => (n, "Comes along to Brackhorn"), None if a.wired_net => ("Network cable".into(), "Works by itself in Brackhorn"), None => ("No internet yet".into(), "You can connect after it's installed") };
        let kb = LAYOUTS.iter().find(|l| l.0 == a.layout).map_or("US", |l| l.1);
        column![
            one("ch-drive", draw::DRIVE, d["model"].as_str().unwrap_or("").into(), where_), one("ch-you", draw::PERSON, a.full.trim().into(), who), one("ch-wifi", draw::wifi(4), net, sub.into()),
            one("ch-make", draw::BRUSH, format!("{}, opens {}", if a.light() { "Light" } else { "Dark" }, if a.start == Start::Desktop { "the desktop" } else { "Game Mode" }), format!("{}. Keyboard: {kb}", zones::name(&a.zone))),
        ].spacing(10.0 * k)
    });
    let lead = if free { "One last look. After this it starts." } else { "One last look. After this it starts, and the drive is erased." };
    let _ = v;
    show(a, Page { art: draw::beast(400.0 * k), title: "Ready to install".into(), lead: lead.into(), body: body.into(), foot: vec![btn(a, k, "install", "Install", B::Main, false)], step: 5, back: true })
}

/// What's done, step by step, for each job: its name, and the engine's own words for it.
fn steps_of(j: Job) -> &'static [(&'static str, &'static str)] {
    match j {
        Job::Install => &[("Getting the drive ready", "disk format"), ("Copying Brackhorn", "download"), ("Setting up start-up", "boot"), ("Your account", "user finish done")],
        Job::Beside => &[("Keeping your files as they are", "snapshot server apps"), ("Making room", "room disk format"), ("Copying Brackhorn", "download"), ("Setting up start-up", "boot"), ("Your account and settings", "user own finish done")],
        Job::Step => &[("Checked the download", ""), ("Keeping how your files are now", "read snapshot server apps"), ("Making room", "room disk format"), ("Copying Brackhorn", "download boot user own finish"), ("Starting it", "done")],
        Job::TakeOut => &[("Taking Brackhorn out", "undo"), ("Giving its room back", "done")],
    }
}

/// How long it still takes, in words: worked out from how long the part that's done took. Nothing until that says something.
pub fn left(pct: f32, secs: f32) -> Option<String> {
    if pct < 6.0 || secs < 12.0 || pct >= 100.0 {
        return None;
    }
    let min = (secs * (100.0 - pct) / pct / 60.0).ceil() as u32;
    Some(match min { 0 | 1 => "About a minute left".into(), n if n > 90 => format!("About {} hours left", n.div_ceil(60)), n => format!("About {n} minutes left") })
}

/// A page without a window: what's happening in the middle of the screen.
fn whole_screen<'a>(a: &App, inner: Column<'a, Msg>) -> E<'a> {
    let c = if a.v.light { alpha(a.v.bg2, 0.86) } else { alpha(a.v.bg, 0.74) };
    container(inner.align_x(Center)).center(Fill).padding(20.0).style(style(c, 0.0, None, Shadow::default())).into()
}

fn install<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let steps = steps_of(a.job);
    let now = steps.iter().position(|s| s.1.split(' ').any(|x| x == a.stage && !x.is_empty())).unwrap_or((a.job == Job::Step) as usize);
    let pct = a.pct.clamp(0.0, 100.0);
    let list = wrap(k, steps.iter().enumerate().map(|(i, s)| {
        let mark: E = if i < now { draw::icon(draw::CHECK, v.ok, 22.0 * k) } else { container(container(space().width(12.0 * k).height(12.0 * k)).style(style(if i == now { v.accent } else { alpha(v.text, 0.35) }, 6.0 * k, None, Shadow::default()))).center_x(22.0 * k).center_y(22.0 * k).into() };
        container(row![mark, txt(s.0, 20.0 * k, if i == now { Weight::Semibold } else { Weight::Normal }, if i <= now { v.text } else { v.muted })].spacing(10.0 * k).align_y(Center)).padding([4.0 * k, 16.0 * k]).into()
    }).collect());
    let size = (380.0 * k).min(a.size.height * 0.4);
    let what = match a.job { Job::Install | Job::Beside => "Installing Brackhorn", Job::Step => "Setting up Brackhorn", Job::TakeOut => "Taking Brackhorn out" };
    let secs = a.began.map_or(0.0, |t| t.elapsed().as_secs_f32());
    let lead = format!("{}. Keep the PC plugged in and turned on.", left(pct, secs).unwrap_or(if a.text.is_empty() { "Starting".into() } else { a.text.trim_end_matches('.').to_string() }));
    let lead = if a.job == Job::Step { format!("{}. Your files aren’t touched.", left(pct, secs).unwrap_or("This takes about 10 minutes".into())) } else { lead };
    let ring = stack![draw::ring(v, pct, size), container(draw::beast(size * 0.66)).center_x(size).center_y(size)];
    whole_screen(a, column![ring, gap(1.0, 40.0 * k), title_(format!("{what}, {pct:.0}%"), 52.0 * k, v.text, 1.1, true), gap(1.0, 12.0 * k), txt(lead, 24.0 * k, Weight::Normal, v.muted).align_x(Center), gap(1.0, 48.0 * k), list, if a.job == Job::Step { column![gap(1.0, 40.0 * k), txt("If the power goes, turn the PC on again: Hearth OS starts, and the update can go on from there.", 19.0 * k, Weight::Normal, v.muted).align_x(Center)] } else { column![] }])
}

fn done<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let stays = a.drive().filter(|d| d.1).map(|d| what_is_on(&d.0)).filter(|s| s != "Empty" && s != "Files, no system found");
    let (title, words) = match a.job {
        Job::Install => ("Brackhorn is ready", match stays { Some(s) => format!("Take out the USB stick, then restart.\n{s} is still there: hold a key while the PC starts to pick it."), None => "Take out the USB stick, then restart.".into() }),
        Job::Beside => ("Brackhorn is ready", "Take out the USB stick, then restart. Brackhorn starts once, for you to look around.\nAfter that Hearth OS starts again, until you say \"Keep using this one\".".into()),
        Job::Step => ("Brackhorn is ready", "Starting it now, for you to look around.\nAfter that Hearth OS starts again, until you say \"Keep using this one\".".into()),
        Job::TakeOut => ("Everything is as it was", "Brackhorn is gone and the drive has its room back.\nTake out the USB stick, then restart into Hearth OS.".into()),
    };
    let c = column![
        draw::beast((330.0 * k).min(a.size.height * 0.36)), gap(1.0, 32.0 * k), title_(title, 60.0 * k, v.text, 1.1, true), gap(1.0, 14.0 * k), txt(words, 24.0 * k, Weight::Normal, v.muted).line_height(1.4).align_x(Center), gap(1.0, 42.0 * k),
        if a.job == Job::Step { row![] } else { row![btn(a, k, "off", "Turn off", B::Plain, false), btn(a, k, "restart", "Restart now", B::Main, false)].spacing(16.0 * k) },
    ];
    whole_screen(a, c)
}

fn failed<'a>(a: &'a App) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let title = match a.job { Job::Install => "The install stopped", Job::Beside => "It stopped partway", Job::Step => "Brackhorn couldn’t be set up", Job::TakeOut => "It couldn't all be taken out" };
    let body = container(txt(&a.error, 19.0 * k, Weight::Normal, v.text).line_height(1.45));
    show(a, Page { art: hexagon(a, draw::WARN, RED), title: title.into(), lead: if a.job == Job::Step { "Your files are as they were. Hearth OS starts again by itself in a minute.".into() } else { "This is what happened:".into() }, body: body.into(), foot: vec![btn(a, k, "again", if a.job == Job::Install { "Back to the drives" } else if a.job == Job::Step { "Start Hearth OS now" } else { "Look again" }, B::Main, false)], step: 5, back: false })
}

// ------------------------------------------------------------------ the look (docs/mockups/move-from-debian/2, 2b: approved, with Brackhorn's name)

/// Everything there is drawn for 1920 x 1080; smaller screens get it smaller, down to what can still be read.
fn look_size(a: &App) -> f32 {
    (a.size.width / 1920.0).min(a.size.height / 1080.0).clamp(0.62, 2.0)
}
fn spaced<'a>(s: &str, size: f32, c: Color) -> E<'a> {
    Row::with_children(s.chars().map(|x| if x == ' ' { gap(size * 0.42, 1.0).into() } else { txt(x, size, Weight::Bold, c).into() })).spacing(size * 0.16).into()
}
fn found<'a>(v: &Vars, k: f32, l: &look::Line, last: bool) -> E<'a> {
    let (i, c) = match l.sign { Sign::Yes => (draw::CHECK, v.ok), Sign::Mind => (draw::MIND, v.warm), Sign::No => (draw::CROSS, v.danger) };
    let dot = container(draw::icon(i, c, 20.0 * k)).center_x(36.0 * k).center_y(36.0 * k).style(style(alpha(c, 0.16), 18.0 * k, None, Shadow::default()));
    let mut words = Column::new().spacing(3.0 * k);
    if !l.title.is_empty() {
        words = words.push(txt(&l.title, 20.0 * k, Weight::Semibold, v.text).line_height(1.2));
    }
    words = words.push(txt(&l.text, 17.0 * k, Weight::Normal, v.muted).line_height(1.35));
    let r = container(row![dot, words.width(Fill)].spacing(18.0 * k).align_y(Center)).padding([13.0 * k, 0.0]);
    if last { r.into() } else { column![r, container(space()).height(1.0).width(Fill).style(style(alpha(v.text, 0.06), 0.0, None, Shadow::default()))].into() }
}
fn acts<'a>(v: Vec<E<'a>>) -> E<'a> {
    container(Row::with_children(v).spacing(8.0).align_y(Center)).align_right(Fill).into()
}
fn look_<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let k = look_size(a);
    let side = 70.0 * k;
    let pill = container(row![draw::icon(draw::USB, v.text, 25.0 * k), txt("From the USB stick", 19.0 * k, Weight::Normal, v.text)].spacing(10.0 * k).align_y(Center)).center_y(44.0 * k).padding([0.0, 20.0 * k]).style(style(alpha(v.text, 0.055), 24.0 * k, None, Shadow::default()));
    let head = container(row![draw::beast(46.0 * k), txt("Brackhorn", 25.0 * k, Weight::Bold, v.text), txt("On this PC, beside Hearth OS", 20.0 * k, Weight::Normal, v.muted), space().width(Fill), pill].spacing(16.0 * k).align_y(Center)).padding(pad(34.0 * k, side, 0.0, side));
    let Some(old) = a.old() else {
        let c = column![
            container(column![spaced("NOTHING HAS CHANGED YET", 17.0 * k, v.warm), gap(1.0, 12.0 * k), title_("Looking at this PC…", 52.0 * k, v.text, 1.12, false), txt("What's on its drives, and what would come along. This takes a few seconds.", 22.0 * k, Weight::Normal, v.muted)]).padding([42.0 * k, side]),
            space().height(Fill), container(acts(vec![btn(a, 1.25 * k, "notnow", "Not now", B::Plain, false)])).padding(pad(0.0, side, 82.0 * k, side)),
        ];
        return container(column![head, c]).width(Fill).height(Fill).style(style(alpha(v.bg2, 0.92), 0.0, None, Shadow::default())).into();
    };
    let p = look::page(old);
    let card = |t: &str, l: &[look::Line]| -> E<'a> {
        let mut c = Column::new().push(container(txt(t, 30.0 * k, Weight::Bold, v.text).line_height(1.2)).padding([6.0 * k, 0.0]));
        for (i, x) in l.iter().enumerate() {
            c = c.push(found(v, k, x, i + 1 == l.len()));
        }
        panel(v, v.panel, v.line, container(c).padding([18.0 * k, 32.0 * k]).width(Fill))
    };
    // The drive as it would be: used now, free after, and the new Hearth's part. (Portions of a thousand.)
    let all = (p.used + p.left + p.takes).max(1);
    let part = |n: u64| ((n as f64 / all as f64 * 1000.0) as u16).max(1);
    let round = 11.0 * k;
    let seg = |n: u64, bg: Background, first: bool, last: bool| {
        let (l, r) = (if first { round } else { 0.0 }, if last { round } else { 0.0 });
        let radius = iced::border::Radius { top_left: l, bottom_left: l, top_right: r, bottom_right: r };
        container(space()).height(22.0 * k).width(Length::FillPortion(part(n))).style(move |_: &Theme| container::Style { background: Some(bg), border: Border { radius, ..Default::default() }, ..Default::default() })
    };
    let blue = Color::from_rgb8(0x6f, 0xa3, 0xff);
    let mut bar = row![seg(p.used, blue.into(), true, false), seg(p.left, alpha(blue, 0.28).into(), false, p.takes == 0)];
    if p.takes > 0 {
        bar = bar.push(seg(p.takes, draw::across(v.accent, v.hot), false, true));
    }
    let key = |c: Color, t: String| row![container(space().width(12.0 * k).height(12.0 * k)).style(style(c, 1.0, None, Shadow::default())), txt(t, 17.0 * k, Weight::Normal, v.muted)].spacing(8.0 * k).align_y(Center);
    let room = column![
        row![txt(format!("Room on {}", p.model), 23.0 * k, Weight::Bold, v.text).width(Fill), txt(p.room(), 18.0 * k, Weight::Normal, v.muted)].spacing(16.0 * k).align_y(Center), gap(1.0, 18.0 * k),
        container(bar).style(style(alpha(v.text, 0.07), round, None, Shadow::default())), gap(1.0, 14.0 * k),
        row![key(blue, "Hearth OS now, and your files".into()), key(v.accent, p.new_room())].spacing(28.0 * k),
    ];
    let room = panel(v, v.panel, v.line, container(room).padding([28.0 * k, 32.0 * k]).width(Fill));
    let right: E = if p.used + p.free > 0 { column![card(p.side_title, &p.side), room].spacing(26.0 * k).into() } else { card(p.side_title, &p.side) };
    let tall = a.size.width < a.size.height * 1.15;
    let cards: E = match (p.comes.is_empty(), tall) {
        (true, _) => right,
        (_, true) => column![card("What comes along", &p.comes), right].spacing(26.0 * k).into(),
        _ => row![container(card("What comes along", &p.comes)).width(Length::FillPortion(1)), container(right).width(Length::FillPortion(1))].spacing(30.0 * k).into(),
    };
    let mut b: Vec<E> = Vec::new();
    if a.found_old.as_ref().is_some_and(|l| l.len() > 1) {
        b.push(btn(a, 1.25 * k, "nextold", "The other one", B::Plain, false));
    }
    match p.can {
        Can::Move => b.extend([btn(a, 1.25 * k, "notnow", "Not now", B::Plain, false), btn(a, 1.25 * k, "beside", "Put Brackhorn beside it", B::Main, false)]),
        Can::GoOn => b.extend([btn(a, 1.25 * k, "takeout", "Take Brackhorn out", B::Plain, false), btn(a, 1.25 * k, "beside", "Go on with it", B::Main, false)]),
        Can::There => b.extend([btn(a, 1.25 * k, "takeout", "Take Brackhorn out", B::Plain, false), btn(a, 1.25 * k, "beside", "Start it once more", B::Main, false)]),
        Can::Server => b.extend([btn(a, 1.25 * k, "beside", "Put Brackhorn beside it anyway", B::Plain, false), btn(a, 1.25 * k, "leave", "Leave this PC as it is", B::Main, false)]),
        Can::Not => b.extend([btn(a, 1.25 * k, "notnow", "Not now", B::Plain, false), btn(a, 1.25 * k, "lookagain", "Look again", B::Main, false)]),
    }
    let back = row![
        container(draw::icon(draw::BACK, v.warm, 27.0 * k)).center_x(52.0 * k).center_y(52.0 * k).style(style(v.soft, 11.0 * k, None, Shadow::default())),
        column![txt("How to go back", 18.0 * k, Weight::Bold, v.text), txt("Restart: Hearth OS starts. “Take Brackhorn out” gives its room back.", 18.0 * k, Weight::Normal, v.muted)].spacing(3.0 * k).width(Fill)
    ].spacing(16.0 * k).align_y(Center);
    let foot: E = if tall { column![back, acts(b)].spacing(14.0 * k).into() } else { row![container(back).width(Fill), Row::with_children(b).spacing(18.0 * k).align_y(Center)].spacing(24.0 * k).align_y(Center).into() };
    let top_ = column![spaced("NOTHING HAS CHANGED YET", 17.0 * k, v.warm), gap(1.0, 12.0 * k), title_(p.title.clone(), 52.0 * k, v.text, 1.12, false), gap(1.0, 12.0 * k), txt(p.lead.clone(), 22.0 * k, Weight::Normal, v.muted).line_height(1.5)];
    let ground = alpha(v.bg2, if v.light { 0.94 } else { 0.92 });
    let all = column![head, container(top_).padding(pad(42.0 * k, side, 28.0 * k - 6.0, side)), container(scroll(a, cards, 2.0)).height(Fill).padding([0.0, side - BAR]), container(foot).padding(pad(0.0, side, 60.0 * k, side))];
    container(all).width(Fill).height(Fill).style(style(ground, 0.0, None, Shadow::default())).into()
}

// ------------------------------------------------------------------ on top: boxes, the keyboard

fn modal<'a>(a: &'a App, b: &'a Box_) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let ask = |t: String, s: &str, more: Option<E<'a>>, foot: Vec<E<'a>>| -> Column<'a, Msg> {
        let mut c = column![txt(t, 28.0 * k, Weight::Semibold, v.text)].spacing(12.0 * k);
        if !s.is_empty() {
            c = c.push(txt(s.to_string(), 19.0 * k, Weight::Normal, v.muted).line_height(1.4));
        }
        if let Some(m) = more {
            c = c.push(m);
        }
        c.push(container(Row::with_children(foot).spacing(12.0 * k).align_y(Center)).align_right(Fill).padding(pad(10.0 * k, 0.0, 0.0, 0.0)))
    };
    let two = |does: &str| vec![btn(a, k, "m-cancel", "Cancel", B::Plain, false), btn(a, k, "m-ok", does, B::Main, false)];
    let close = || vec![btn(a, k, "m-cancel", "Close", B::Main, false)];
    let c = match b {
        Box_::TurnOff => ask("Turn off this PC?".into(), match a.at { At::Done => "Brackhorn is installed: it starts the next time you turn it on.", At::Failed => "Brackhorn isn't installed yet: start from this USB stick again to go on.", _ => "Nothing was changed on it." }, None, two("Turn off")),
        Box_::Leave => ask("Restart into Hearth OS?".into(), "Nothing was changed on this PC. Take out the USB stick when the screen goes dark.", None, two("Restart")),
        Box_::Beside => {
            let (asks, says, does) = match a.old().map(|o| look::page(o).can) {
                Some(Can::GoOn) => ("Go on putting Brackhorn in?", "It goes on from where it stopped. Hearth OS and your files stay as they are.", "Go on"),
                Some(Can::There) => ("Start Brackhorn once more?", "This PC starts it the next time. Hearth OS and your files stay as they are.", "Start it once more"),
                Some(Can::Server) => ("Put Brackhorn beside this home server?", "What the page says can't start yet stays off while Brackhorn is on. Hearth OS and your files stay as they are, and Brackhorn can be taken out again.", "Put it beside"),
                _ => ("Put Brackhorn beside Hearth OS?", "Room is made for it on this PC's drive. Hearth OS and your files stay as they are, and Brackhorn can be taken out again.", "Put it beside"),
            };
            ask(asks.into(), says, None, two(does))
        }
        Box_::TakeOut => ask("Take Brackhorn out?".into(), "Hearth OS gets its room back. Your files stay; what's only in Brackhorn goes: apps you got there, its browser's pages and passwords, and system settings made there.", None, two("Take it out")),
        Box_::Password(n) => {
            let mut foot = vec![press(a, k, "m-osk", draw::KEYS, v.text)];
            foot.extend(two("Connect"));
            ask(format!("Password for {}", n.name), "", Some(input(a, F::Wifi, "", "")), foot)
        }
        Box_::Keys => ask("Keyboard".into(), "The letters on your keys. It's used here and in Brackhorn.", Some(wrap(k, LAYOUTS.iter().map(|(l, n)| chip(a, format!("kb-{l}"), n, *l == a.layout)).collect())), close()),
        Box_::Access => {
            let turned = ["as it is", "a quarter", "upside down", "three quarters"][a.turn as usize % 4];
            let more = column![line(a, "ac-big", None, "Bigger words and buttons", "", tick(v, k, a.big), false), line(a, "rot", None, "Turn the picture", format!("For a handheld whose screen stands on its side. Now: {turned}"), draw::icon(draw::ROTATE, v.text, 26.0 * k), false)].spacing(10.0 * k);
            ask("Easier to use".into(), "", Some(more.into()), close())
        }
        Box_::Sound => match a.vol {
            None => ask("Sound".into(), "No sound was found on this PC. The install goes on without it.", None, close()),
            Some((n, off)) => {
                let full = (n.min(100) * 10) as u16;
                let bar = row![container(space()).height(12.0 * k).width(Length::FillPortion(full + 1)).style(style(if off { v.muted } else { v.accent }, 6.0 * k, None, Shadow::default())), space().width(Length::FillPortion(1001 - full))];
                let bar = container(bar).width(Fill).style(style(alpha(v.text, 0.14), 6.0 * k, None, Shadow::default()));
                let say = if off { "Off".to_string() } else { format!("{n}%") };
                let more = row![sign(a, "vol-down", "−"), bar, sign(a, "vol-up", "+"), container(txt(say, 19.0 * k, Weight::Semibold, v.text)).width(60.0 * k)].spacing(14.0 * k).align_y(Center);
                let mut foot = vec![btn(a, k, "vol-off", if off { "Turn on" } else { "Turn off" }, B::Plain, false)];
                foot.extend(close());
                ask("Sound".into(), "", Some(more.into()), foot)
            }
        },
    };
    let box_ = container(c).padding([30.0 * k, 32.0 * k]).width((680.0 * k).min(a.size.width * 0.92)).style(style(v.bg2, 20.0 * k, Some((v.line, 1.0)), Shadow::default()));
    let box_ = shade(box_, 20.0 * k, Shadow { color: alpha(Color::BLACK, 0.5), offset: Vector::new(0.0, 20.0), blur_radius: 60.0 });
    let place = if a.osk.is_some() { container(container(box_).center_x(Fill)).padding(pad(a.size.height * 0.04, 0.0, 0.0, 0.0)) } else { container(box_).center(Fill) };
    place.width(Fill).height(Fill).style(style(v.scrim, 0.0, None, Shadow::default())).into()
}
fn sign<'a>(a: &App, name: &str, s: &str) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let edge = if seen(a, name) { (v.text, 3.0) } else { (v.line, 1.0) };
    stops::stop(container(txt(s, 26.0 * k, Weight::Semibold, v.text)).center_x(52.0 * k).center_y(52.0 * k).style(style(v.panel, 12.0 * k, Some(edge), Shadow::default())), name, Kind::Press)
}

fn keyboard<'a>(a: &'a App, f: F) -> E<'a> {
    let v = &a.v;
    let label = match f { F::Full => "Your name", F::User => "Short name", F::Host => "PC name", F::Pw => "Password", F::Pw2 => "Type it again", F::Wifi => "Password" };
    let shown = if matches!(f, F::Pw | F::Pw2 | F::Wifi) && !a.peek { "•".repeat(a.field(f).chars().count()) } else { a.field(f).clone() };
    let top = container(row![txt(label, 16.0, Weight::Normal, v.muted), txt(shown + "|", 21.0, Weight::Normal, v.text)].spacing(14.0).align_y(Center)).center_y(48.0).padding([0.0, 16.0]).width(Fill).style(style(v.panel2, 10.0, Some((v.accent, 1.5)), Shadow::default()));
    let tall = if a.size.height < 700.0 { 46.0 } else { 56.0 };
    let mut c = column![top, gap(1.0, 4.0)].spacing(8.0);
    for (r, keys) in osk_rows(a.symbols).iter().enumerate() {
        let mut l = Row::new().spacing(8.0);
        for (i, k) in keys.iter().enumerate() {
            let name = format!("osk-{r}-{i}");
            let on = a.now() == name;
            let wide = match *k { "space" => 6, "shift" | "delete" | "Done" | "&123" | "abc" => 2, _ => 1 };
            let cap = match *k { "space" => "Space".to_string(), k if a.shift && k.len() == 1 => k.to_uppercase(), k => k.to_string() };
            let bg = if on { v.accent } else if *k == "shift" && a.shift { v.soft } else { v.panel3 };
            let ink = if on { v.ink } else { v.text };
            let face: E = match *k { "shift" => draw::icon(draw::SHIFT, ink, 24.0), "delete" => draw::icon(draw::DELETE, ink, 24.0), _ => txt(cap, 21.0, Weight::Semibold, ink).into() };
            let e = container(face).center_x(Fill).center_y(tall).style(style(bg, 9.0, None, Shadow::default()));
            l = l.push(container(stops::stop(e, name, Kind::Press)).width(Length::FillPortion(wide)));
        }
        c = c.push(l);
    }
    c = c.push(container(txt(if a.using == Using::Pad { "A type · X delete · Y shift · Menu done · B close" } else { "Type on your keyboard or press the keys" }, 15.0, Weight::Normal, v.muted)).center_x(Fill));
    let c = container(container(c).max_width(1000)).center_x(Fill).padding(pad(14.0, 18.0, 14.0, 18.0)).style(style(v.bg2, 0.0, None, Shadow::default()));
    // its shadow over what's behind (drawn as a fade: a shadow of its own darkened the keys too)
    let fade = container(space()).height(36.0).width(Fill).style(style(draw::below(alpha(Color::BLACK, 0.0), alpha(Color::BLACK, 0.45)), 0.0, None, Shadow::default()));
    let edge = container(space()).height(1.0).width(Fill).style(style(v.line, 0.0, None, Shadow::default()));
    column![space().height(Fill), fade, edge, c].into()
}

/// What's on the screen, with what's pressed on it told to the one log.
pub fn view(a: &App) -> E<'_> {
    hearth_ui::said::watch(whole(a))
}

fn whole(a: &App) -> E<'_> {
    let v = &a.v;
    stops::begin();
    let page = match a.at {
        At::Splash => container(draw::beast(260.0 * scale(a))).center(Fill).into(),
        At::Welcome => welcome(a),
        At::Look => look_(a),
        At::Wifi => internet(a),
        At::Drive => drive(a),
        At::Confirm => confirm(a),
        At::You => you(a),
        At::Make => make(a),
        At::Time => time(a),
        At::Review => review(a),
        At::Install => install(a),
        At::Done => done(a),
        At::Failed => failed(a),
    };
    let mut all = stack![draw::backdrop(v), page].width(Fill).height(Fill);
    if let Some(b) = &a.modal {
        stops::layer_up();
        all = all.push(modal(a, b));
    }
    if let Some(f) = a.osk {
        stops::layer_up();
        all = all.push(keyboard(a, f));
    }
    if let Some((_, t)) = &a.toast {
        let k = scale(a);
        let c = container(txt(t.clone(), 18.0 * k, Weight::Medium, v.text)).padding([14.0 * k, 22.0 * k]).style(style(v.panel3, 12.0 * k, Some((v.line, 1.0)), Shadow::default()));
        all = all.push(column![space().height(Fill), container(c).center_x(Fill), gap(1.0, 24.0 * k)]);
    }
    stops::made();
    iced::widget::sensor(stops::hands(all)).on_show(Msg::Size).on_resize(Msg::Size).into()
}
