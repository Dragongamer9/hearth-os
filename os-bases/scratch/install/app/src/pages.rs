//! The screens, as ui/installer.html draws them (its sizes are in the comments' px: iced's points are the same).

use crate::draw::{self, Icon};
use crate::looks::{a as alpha, Frame, Vars};
use crate::stops::{self, Kind};
use crate::look::{self, Can, Sign};
use crate::{bt, gb, osk_rows, zones, App, At, Box_, Job, Msg, Using, F, FIELDS, LAYOUTS};
use bt::{News, PadState};
use iced::font::Weight;
use iced::widget::{column, container, row, scrollable, space, stack, text, text_input, Column, Row, Space};
use iced::{Background, Border, Center, Color, Element, Fill, Length, Padding, Shadow, Theme, Vector};
use serde_json::Value;

type E<'a> = Element<'a, Msg>;

// ------------------------------------------------------------------ small pieces

fn txt<'a>(s: impl Into<String>, size: f32, w: Weight, c: Color) -> iced::widget::Text<'a> {
    text(s.into()).size(size).color(c).font(hearth_ui::ui::weight(w))
}
fn gap<'a>(w: f32, h: f32) -> Space {
    space().width(w).height(h)
}
fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}
fn over(c: Color, on: Color) -> Color {
    let t = c.a;
    Color::from_rgb(on.r + (c.r - on.r) * t, on.g + (c.g - on.g) * t, on.b + (c.b - on.b) * t)
}
fn style(bg: impl Into<Background> + Copy + 'static, r: f32, line: Option<(Color, f32)>, shadow: Shadow) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(bg.into()), border: Border { color: line.map_or(Color::TRANSPARENT, |l| l.0), width: line.map_or(0.0, |l| l.1), radius: r.into() }, shadow, ..Default::default() }
}

/// The small capitals over a heading (.eyebrow), their letters spread out as the page's are.
/// How much closer a title's letters are (the page's h1, and its biggest one).
const H1: f32 = -0.015;
const XL: f32 = -0.025;
fn title_<'a>(s: impl Into<String>, size: f32, c: Color, line: f32, space: f32, middle: bool) -> E<'a> {
    crate::tight::title(s, size, hearth_ui::ui::weight(Weight::ExtraBold), c, line, space, middle)
}

use crate::shade::shade;

fn eyebrow<'a>(s: &str, c: Color) -> E<'a> {
    Row::with_children(s.chars().map(|x| if x == ' ' { gap(5.0, 1.0).into() } else { txt(x, 13.0, Weight::Bold, c).into() })).spacing(2.3).into()
}

/// A panel (.panel, .tile, .dcard): its colour, thin line and corners; with the corners cut in the Gaming look.
fn panel<'a>(v: &Vars, bg: Color, line: Color, inner: container::Container<'a, Msg>, seen: bool) -> E<'a> {
    let ring = seen.then_some((v.accent, 3.0));
    if v.frame == Frame::Chamfer {
        return stack![inner].push_under(draw::cut((bg, bg), Some(if seen { (v.accent, 3.0) } else { (v.accent_line, 1.0) }), 12.0)).into();
    }
    let l = if seen { ring } else { Some((line, 1.0)) };
    inner.style(style(bg, v.r, l, Shadow::default())).into()
}

#[derive(Clone, Copy, PartialEq)]
enum B {
    Main,
    Plain,
    Ghost,
}

/// A button (.btn): the words, a picture before them, its size (54 high, or 62 for .lg).
fn btn<'a>(a: &App, name: &str, label: &str, pic: Option<Icon>, how: B, lg: bool, off: bool) -> E<'a> {
    let v = &a.v;
    let (h, size) = match (lg, v.big) { (true, false) => (62.0, 19.0), (false, false) => (54.0, 17.0), (true, true) => (66.0, 20.0), (false, true) => (60.0, 18.0) };
    btn_sized(a, name, label, pic, how, h, size, if lg { v.r * 1.9 } else { v.r * 1.7 }, if lg { 38.0 } else { 30.0 }, off)
}
/// A button of the page that's drawn as its board is, in the board's own measure (`look_size`).
fn btn_k<'a>(a: &App, k: f32, name: &str, label: &str, pic: Option<Icon>, how: B, _lg: bool, off: bool) -> E<'a> {
    btn_sized(a, name, label, pic, how, 66.0 * k, 23.0 * k, a.v.r * 2.5 * k, 38.0 * k, off)
}
#[allow(clippy::too_many_arguments)]
fn btn_sized<'a>(a: &App, name: &str, label: &str, pic: Option<Icon>, how: B, h: f32, size: f32, round: f32, side: f32, off: bool) -> E<'a> {
    let v = &a.v;
    let dim = if off { 0.55 } else { 1.0 };
    let on = a.now() == name;
    let ink = match how {
        B::Main => v.ink,
        B::Plain => v.text,
        B::Ghost => if on { v.text } else { v.muted },
    };
    let ink = alpha(ink, dim);
    let mut r = Row::new().spacing(10.0).align_y(Center);
    if let Some(i) = pic {
        r = r.push(draw::icon(i, ink, 20.0));
    }
    if !label.is_empty() {
        r = r.push(txt(label, size, Weight::Bold, ink).wrapping(text::Wrapping::None));
    }
    let round = round.min(h / 2.0);
    let mut c = container(r).center_y(h).padding([0.0, side]);
    c = if label.is_empty() { container(draw::icon(pic.unwrap_or(draw::POWER), ink, 20.0)).center_x(h).center_y(h) } else if label.chars().count() < 6 { container(c).center_x(120.0) } else { c };
    let el: E = match how {
        _ if v.frame == Frame::Chamfer => {
            let fill = match how {
                B::Main => (alpha(v.accent, dim), alpha(v.btn_hi, dim)),
                B::Plain => (v.panel2, v.panel2),
                B::Ghost => (Color::TRANSPARENT, Color::TRANSPARENT),
            };
            stack![c].push_under(draw::cut(fill, on.then_some((v.text, 3.0)), 10.0)).into()
        }
        B::Main => {
            let bg = draw::across(alpha(v.accent, dim), alpha(v.btn_hi, dim));
            let sh = Shadow { color: v.glow, offset: Vector::new(0.0, 10.0), blur_radius: 30.0 };
            shade(c.style(style(bg, round, None, Shadow::default())), round, sh)
        }
        B::Plain => c.style(style(v.panel2, round, None, Shadow::default())).into(),
        B::Ghost => c.into(),
    };
    // the main button always has its soft ring; the one with the focus the bright one
    let ring = if v.frame == Frame::Chamfer { Color::TRANSPARENT } else if on { v.accent } else if how == B::Main && !off { v.accent_line } else { Color::TRANSPARENT };
    let (space, width) = if on { (3.0, 3.0) } else { (3.0, 3.0) };
    let corner = round + space;
    let el = container(el).padding(space + if on { width } else { 0.0 }).style(move |_: &Theme| container::Style { border: Border { color: ring, width, radius: corner.into() }, ..Default::default() });
    let el: E = if on { el.into() } else { container(el).padding(3.0).into() };
    stops::grows(el, name, Kind::Press, on, 1.04)
}

fn acts<'a>(v: Vec<E<'a>>) -> E<'a> {
    container(Row::with_children(v).spacing(8.0).align_y(Center)).align_right(Fill).padding(pad(10.0, 0.0, 0.0, 0.0)).into()
}

/// The square behind a row's picture (.ic).
fn pic<'a>(v: &Vars, i: Icon, box_: f32, size: f32) -> E<'a> {
    let r = v.r * 0.7;
    container(draw::icon(i, v.warm, size)).center_x(box_).center_y(box_).style(style(v.soft, r, None, Shadow::default())).into()
}

/// A line of a list (.row): its picture, words, and what's at its end. `name` empty: it can't be pressed.
fn line<'a>(a: &App, name: &str, i: Option<Icon>, title: String, sub: String, right: E<'a>) -> E<'a> {
    let v = &a.v;
    let on = !name.is_empty() && a.now() == name;
    let mut words = Column::new().spacing(3.0).push(txt(title, if v.big { 20.0 } else { 18.0 }, Weight::Bold, v.text));
    if !sub.is_empty() {
        words = words.push(txt(sub, 14.0, Weight::Normal, v.muted));
    }
    let mut r = Row::new().spacing(16.0).align_y(Center);
    if let Some(i) = i {
        r = r.push(pic(v, i, 44.0, 24.0));
    }
    let r = r.push(words.width(Fill)).push(right);
    let round = v.r * 0.75;
    let el = container(r).padding([12.0, 18.0]).width(Fill).center_y(Length::Shrink).style(style(if on { v.soft } else { v.panel2 }, round, on.then_some((v.accent, 2.0)), Shadow::default()));
    if name.is_empty() { el.into() } else { stops::stop(el, name, Kind::Press) }
}

fn chip<'a>(a: &App, name: String, label: &str, on: bool) -> E<'a> {
    let v = &a.v;
    let seen = a.now() == name;
    let c = container(txt(label, 14.0, Weight::Semibold, if on { v.warm } else { v.text })).center_y(40.0).padding([0.0, 16.0]).style(style(if on { v.soft } else { v.panel2 }, 20.0, None, Shadow::default()));
    stops::stop(ringed_close(v, seen, 20.0, c), name, Kind::Press)
}
fn ringed_close<'a>(v: &Vars, on: bool, r: f32, el: impl Into<E<'a>>) -> E<'a> {
    let c = if on { v.accent } else { Color::TRANSPARENT };
    container(el).padding(3.0).style(move |_: &Theme| container::Style { border: Border { color: c, width: 3.0, radius: (r + 3.0).into() }, ..Default::default() }).into()
}

fn wrap<'a>(v: Vec<E<'a>>) -> E<'a> {
    Row::with_children(v).spacing(4.0).wrap().vertical_spacing(4.0).into()
}

/// Room at each side of a scrolling part, so its bar is beside what it scrolls and never on it.
const BAR: f32 = 10.0;

/// A part of the page that scrolls when it doesn't fit.
fn scroll<'a>(a: &App, inner: E<'a>) -> E<'a> {
    scroll_(a, inner, 16.0)
}
fn scroll_<'a>(a: &App, inner: E<'a>, below: f32) -> E<'a> {
    let v = a.v;
    let s = scrollable(container(inner).padding(pad(6.0, BAR, below, BAR)).width(Fill)).id("page").height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8.0).scroller_width(8.0))).style(move |t: &Theme, s| {
        let mut st = scrollable::default(t, s);
        st.vertical_rail.background = None;
        // (plain to see: on a small laptop there's more under the fold)
        st.vertical_rail.scroller.background = alpha(v.muted, 0.6).into();
        st.vertical_rail.scroller.border.radius = 4.0.into();
        st
    });
    stops::area(s, "page")
}

fn head<'a>(a: &App, title: &str, lead: String) -> E<'a> {
    let v = &a.v;
    let big = if v.big { 52.0 } else { 46.0 };
    let size = if a.size.width < 860.0 { 34.0 } else { big };
    column![title_(title, size, v.text, 1.05, H1, false), txt(lead, if v.big { 20.0 } else { 18.0 }, Weight::Normal, v.muted).line_height(1.45)].spacing(10.0).max_width(780.0 + BAR).padding([0.0, BAR]).into()
}

/// A middle screen (.screen): 1000 wide (1140 for the drives), under the bar at the top, over the hints.
fn screen<'a>(inner: Column<'a, Msg>, width: f32) -> E<'a> {
    // (the page's widths have its 40 on each side in them)
    container(container(inner).max_width(width - 80.0 + 2.0 * BAR).height(Fill)).center_x(Fill).height(Fill).padding(pad(105.0, 40.0 - BAR, 63.0, 40.0 - BAR)).into()
}

// ------------------------------------------------------------------ Welcome

fn tile<'a>(a: &App, i: Icon, ic: Color, name: String, state: E<'a>) -> E<'a> {
    let v = &a.v;
    let (w, h) = if v.big { (180.0, 148.0) } else { (156.0, 135.0) };
    let c = container(column![draw::icon(i, ic, 28.0), space().height(Fill), txt(name, 15.5, Weight::Bold, v.text).line_height(1.2), gap(1.0, 3.0), state]).padding([15.0, 16.0]).width(w).height(h);
    panel(v, v.panel, v.line, c, false)
}

fn pads<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let same = |x: &str, y: &str| {
        let (x, y) = (x.to_lowercase(), y.to_lowercase());
        x == y || x.contains(&y) || y.contains(&x)
    };
    let mut list: Vec<(String, PadState)> = a.wired.iter().map(|n| (n.clone(), PadState::Paired)).collect();
    for d in &a.devs {
        if !(d.1 == PadState::Paired && list.iter().any(|x| same(&x.0, &d.0))) {
            list.push(d.clone());
        }
    }
    let none = match a.bt {
        Some(News::Off(w)) => Some(w),
        _ => None,
    };
    let looking = matches!(a.bt, Some(News::Looking));
    let dots = ".".repeat((a.t / 5 % 3 + 1) as usize);
    let st = if none.is_some() {
        if list.is_empty() { String::new() } else { "Ready to use".into() }
    } else if list.iter().any(|d| d.1 == PadState::Pairing) {
        format!("Connecting a controller{dots}")
    } else if looking {
        format!("{}{dots}", if list.is_empty() { "Looking for controllers" } else { "Looking for more controllers" })
    } else if list.is_empty() {
        "Plug one in, or put a Bluetooth one in pairing mode".into()
    } else {
        "Ready to use".into()
    };
    let mut tiles: Vec<E> = Vec::new();
    for (i, (n, s)) in list.into_iter().enumerate() {
        tiles.push(match s {
            PadState::Paired => {
                let dot = shade(container(space().width(8.0).height(8.0)).style(style(v.ok, 4.0, None, Shadow::default())), 4.0, Shadow { color: v.ok, offset: Vector::ZERO, blur_radius: 8.0 });
                tile(a, draw::PAD, v.accent, n, row![dot, txt("Connected", 14.0, Weight::Normal, v.ok)].spacing(6.0).align_y(Center).into())
            }
            PadState::Pairing => tile(a, draw::PAD, v.text, n, txt("Pairing…", 14.0, Weight::Normal, v.warm).into()),
            PadState::Failed => {
                let name = format!("pad-retry-{i}");
                let t = tile(a, draw::PAD, v.text, n, column![txt("Couldn't connect", 14.0, Weight::Normal, v.danger), txt("Try again", 14.0, Weight::Bold, v.warm)].into());
                let on = a.now() == name;
                stops::grows(ringed_close(v, on, v.r, t), name, Kind::Press, on, 1.04)
            }
        });
    }
    let (w, h) = if v.big { (180.0, 148.0) } else { (156.0, 135.0) };
    let tip = container(column![draw::icon(draw::BT, v.muted, 22.0), space().height(Fill), txt(none.unwrap_or("Hold the pair button on a Bluetooth controller"), 13.0, Weight::Normal, if none.is_some() { v.warm } else { v.muted }).line_height(1.35)]).padding(pad(15.0, 24.0, 15.0, 16.0)).width(w).height(h);
    tiles.push(stack![tip].push_under(draw::dashed(v.accent_line, v.r)).into());
    let top = row![container(draw::ping(v, (looking && none.is_none()).then_some(a.t))).center_x(18.0).center_y(20.0), txt("Controllers", 15.0, Weight::Bold, v.text), txt(st, 14.5, Weight::Normal, v.muted)].spacing(12.0).align_y(Center);
    let mut c = column![top, gap(1.0, 14.0), Row::with_children(tiles).spacing(14.0).wrap().vertical_spacing(14.0)];
    if none.is_none() {
        c = c.push(gap(1.0, 12.0)).push(txt("Put a Bluetooth controller in pairing mode (Xbox: hold the pair button until the logo flashes fast; PlayStation: hold Share + PS; Switch Pro: hold the sync button)", 13.0, Weight::Normal, v.muted).line_height(1.4).width(Length::Fixed(520.0)));
    }
    c.into()
}

fn welcome<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    // the look chips, top right
    let mut bar = Row::new().spacing(4.0);
    if !a.looks.is_empty() {
        let look = a.looks.iter().find(|l| l.id == a.look).map(|l| l.label.clone()).unwrap_or("Hearth".into());
        let dots = Row::with_children([v.bg2, v.accent, v.accent2].map(|c| container(space().width(14.0).height(14.0)).style(style(c, 7.0, Some((v.bg, 2.0)), Shadow::default())).into())).spacing(-4.0);
        let one = |name: &'static str, inner: Row<'a, Msg>| {
            let c = container(inner.spacing(9.0).align_y(Center)).center_y(42.0).padding([0.0, 16.0]).style(style(v.panel, 21.0, Some((v.accent_line, 1.0)), Shadow::default()));
            stops::stop(ringed_close(v, a.now() == name, 21.0, c), name, Kind::Press)
        };
        bar = bar.push(one("look", row![draw::icon(draw::BRUSH, v.text, 18.0), txt(format!("Look: {look}"), 14.0, Weight::Semibold, v.text), dots]));
        let (i, m) = match a.mode { "light" => (draw::SUN, "Light"), "auto" => (draw::AUTO, "Auto"), _ => (draw::MOON, "Dark") };
        bar = bar.push(one("mode", row![draw::icon(i, v.text, 18.0), txt(m, 14.0, Weight::Semibold, v.text)]));
    }
    let short = a.size.height <= 740.0;
    let narrow = a.size.width <= 860.0;
    let h1 = if narrow { 48.0 } else if a.size.height < 700.0 { 50.0 } else if v.big { 70.0 } else { 62.0 };
    let turned = ["", "90°", "180°", "270°"][a.turn as usize % 4];
    let rot = if turned.is_empty() { btn(a, "rot", "", Some(draw::ROTATE), B::Plain, false, false) } else { btn(a, "rot", turned, None, B::Plain, false, false) };
    let buttons = Row::with_children([
        btn(a, "next", "Let's go →", None, B::Main, true, false), btn(a, "lang", "English (US)", Some(draw::GLOBE), B::Plain, false, false), rot, btn(a, "off", "", Some(draw::POWER), B::Ghost, false, false),
    ]).spacing(6.0).align_y(Center);
    let top = column![
        eyebrow("HEARTH OS INSTALLER", v.accent), gap(1.0, 14.0), title_("Your PC,\nready to play.", h1, v.text, 1.0, XL, false), gap(1.0, 16.0),
        txt("Steam Game Mode on the couch, Mantel on the desk. A few minutes, and everything is on this USB stick.", if v.big { 20.0 } else { 18.0 }, Weight::Normal, v.muted).line_height(1.45).width(Length::Fixed(520.0)),
        gap(1.0, if short { 18.0 } else { 30.0 }), stops::inside("page", || pads(a)),
    ];
    let side = if narrow { 28.0 } else { 70.0 };
    let left = container(column![scroll_plain(top.into()), gap(1.0, 12.0), buttons]).width(if narrow { Fill } else { Length::Fixed(700.0) }).height(Fill).padding(pad(if short { 50.0 } else { 78.0 }, 10.0, 74.0, side));
    let bar = container(bar).align_right(Fill).padding(pad(23.0, 41.0, 0.0, 0.0));
    let fl = big_flame(a, false);
    stack![fl, left, bar].into()
}

/// A column that scrolls only on a screen too small for it.
fn scroll_plain<'a>(inner: E<'a>) -> E<'a> {
    stops::area(scrollable(inner).id("page").height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(0.0).scroller_width(0.0))), "page")
}

/// The big flame, off the right edge (right -30, top 120, 620 across).
fn big_flame<'a>(a: &App, hot: bool) -> E<'a> {
    let (w, h) = (a.size.width, a.size.height);
    let size = if w <= 860.0 { 340.0 } else if w <= 1100.0 { 480.0 } else { 620.0 };
    let breath = if hot { (1.0 - (a.t as f32 / 26.0 * std::f32::consts::TAU).cos()) / 2.0 } else { 0.0 };
    let top = if w <= 860.0 { h - size - 40.0 } else if w <= 1100.0 { 170.0 } else { 120.0 }.max(0.0);
    let left = (w - size + if w <= 860.0 { 80.0 } else if w <= 1100.0 { 60.0 } else { 30.0 }).max(0.0);
    let glow = draw::glow(&a.v, a.size, iced::Point::new(left + size * 0.5, top + size * 0.46), size, breath);
    let flame = container(row![gap(left, 1.0), column![gap(1.0, top.max(0.0)), draw::flame(&a.v, size)]]).width(Fill).height(Fill).clip(true);
    stack![glow, flame].into()
}

/// A look's few words in two short lines, cut with "…" when there are more.
fn two_lines(s: &str) -> String {
    if s.chars().count() <= 36 {
        return s.into();
    }
    let mut o = String::new();
    for w in s.split(' ') {
        if o.chars().count() + w.chars().count() > 24 {
            break;
        }
        o += if o.is_empty() { "" } else { " " };
        o += w;
    }
    o + "…"
}

fn picker<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let mut seg = Row::new().spacing(4.0);
    for (m, n) in [("dark", "Dark"), ("light", "Light"), ("auto", "Auto")] {
        let on = a.mode == m;
        let name = format!("pm-{m}");
        let c = container(txt(n, 13.0, Weight::Semibold, if on { v.ink } else { v.text })).padding([7.0, 14.0]).style(style(if on { v.accent } else { Color::TRANSPARENT }, 16.0, (a.now() == name).then_some((v.text, 2.0)), Shadow::default()));
        seg = seg.push(stops::stop(c, name, Kind::Press));
    }
    let seg = container(seg).padding(4.0).style(style(v.panel2, 20.0, None, Shadow::default()));
    let head = row![column![txt("Pick a look", 17.0, Weight::Bold, v.text), txt("Your desktop starts in this look. Change it any time in Settings.", 13.0, Weight::Normal, v.muted).line_height(1.35)].spacing(3.0).width(Fill), seg].spacing(14.0);
    let across = if a.size.width <= 860.0 { 2 } else { 4 };
    let mut grid = Column::new().spacing(10.0);
    for four in a.looks.chunks(across) {
        let mut r = Row::new().spacing(10.0);
        for l in four {
            let Some(lv) = crate::looks::vars(l, a.light()) else { continue };
            let name = format!("lk-{}", l.id);
            let (seen, on) = (a.now() == name, a.look == l.id);
            let edge = if seen { Some((v.accent, 3.0)) } else if on { Some((v.accent_line, 2.0)) } else { None };
            let c = container(column![draw::preview(&lv), gap(1.0, 7.0), txt(l.label.clone(), 13.0, Weight::Semibold, v.text), gap(1.0, 2.0), txt(two_lines(&l.desc), 11.0, Weight::Medium, v.muted).line_height(1.3)]).padding(8.0).width(Fill).height(126.0).style(style(v.panel2, 12.0, edge, Shadow::default()));
            r = r.push(container(stops::grows(c, name, Kind::Press, seen, 1.04)).width(Fill));
        }
        grid = grid.push(r);
    }
    let w = 560.0_f32.min(a.size.width - 32.0);
    let c = shade(container(column![head, gap(1.0, 14.0), grid]).padding(18.0).width(w).style(style(v.bg2, v.r, Some((v.line, 1.0)), Shadow::default())), v.r, Shadow { color: alpha(Color::BLACK, 0.55), offset: Vector::new(0.0, 30.0), blur_radius: 80.0 });
    let place = container(container(c).align_right(Fill)).padding(pad(80.0, if a.size.width <= 860.0 { 16.0 } else { 44.0 }, 0.0, 0.0)).width(Fill).height(Fill);
    place.style(style(alpha(Color::BLACK, 0.28), 0.0, None, Shadow::default())).into()
}

// ------------------------------------------------------------------ Internet, the drive

fn internet<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let words = |s: &str| -> E<'a> { txt(s, 15.0, Weight::Normal, v.muted).into() };
    let mut c = Column::new().spacing(8.0);
    let mut online = false;
    match &a.wifi {
        None => c = c.push(line(a, "", None, "Looking for Wi-Fi…".into(), String::new(), words(""))),
        Some(crate::Wifi::None) => c = c.push(line(a, "", Some(draw::WIRED), "No Wi-Fi on this PC".into(), "A network cable works if you want the internet. You don't need it: everything to install Hearth OS is on this USB stick.".into(), words(""))),
        Some(crate::Wifi::Off) => c = c.push(line(a, "wifion", Some(draw::wifi(0)), if a.scanning { "Turning Wi-Fi on…" } else { "Wi-Fi is off" }.into(), "Turn on Wi-Fi with the switch or keys on your PC, then look again".into(), draw::icon(draw::REFRESH, v.muted, 18.0))),
        Some(crate::Wifi::Nets(l)) => {
            let bars = |s: u32| match s { 75.. => 4, 50.. => 3, 30.. => 2, _ => 1 };
            for n in l.iter().filter(|n| n.here) {
                online = true;
                c = c.push(line(a, "", Some(draw::wifi(bars(n.signal))), n.name.clone(), "Connected".into(), draw::icon(draw::CHECK, v.ok, 18.0)));
            }
            for (i, n) in l.iter().filter(|n| !n.here).enumerate() {
                let sub = if a.joining.as_ref() == Some(&n.name) { "Connecting…" } else if n.locked { "Needs a password" } else { "Open network" };
                let how = ["Weak", "Fair", "Good", "Strong"][bars(n.signal) as usize - 1];
                let mut r = Row::new().spacing(8.0).align_y(Center);
                if n.locked {
                    r = r.push(draw::icon(draw::LOCK, v.muted, 18.0));
                }
                c = c.push(line(a, &format!("net-{i}"), Some(draw::wifi(bars(n.signal))), n.name.clone(), sub.into(), r.push(words(how)).into()));
            }
            c = c.push(line(a, "rescan", Some(draw::REFRESH), if a.scanning { "Looking for networks…" } else { "Look again" }.into(), "Find networks that have just come in range".into(), words("")));
        }
    }
    let list = panel(v, v.panel, v.line, container(c).padding(12.0).width(Fill), false);
    let list = stops::inside("page", || list);
    screen(
        column![
            container(eyebrow("OPTIONAL", v.accent)).padding([0.0, BAR]), gap(1.0, 6.0), head(a, "Connect to the internet", "Not needed: everything is on this USB stick. Online, your time zone is found for you and the Wi-Fi network comes along to Hearth OS.".into()), gap(1.0, 24.0),
            scroll(a, list), container(acts(vec![btn(a, "back", "Back", None, B::Ghost, false, false), btn(a, "next", if online { "Next" } else { "Skip" }, None, B::Main, false, false)])).padding([0.0, BAR]),
        ],
        1000.0,
    )
}

pub fn what_is_on(d: &Value) -> String {
    let v: Vec<String> = d["systems"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str().map(str::to_string)).collect();
    if !v.is_empty() { v.join(", ") } else if d["parts"].as_array().is_some_and(|p| !p.is_empty()) { "Files, no system found".into() } else { "Empty".into() }
}

fn drive_card<'a>(a: &App, d: &Value, i: usize, many: usize) -> E<'a> {
    let v = &a.v;
    let small = d["tooSmall"] == true;
    let name = format!("disk-{i}");
    let seen = a.now() == name;
    let tran = match d["tran"].as_str().unwrap_or("") { "nvme" => "NVMe SSD".into(), "usb" => "USB drive".into(), "mmc" => "SD card / eMMC".into(), "" | "virtio" => "Drive".into(), t => t.to_uppercase() + " drive" };
    let systems = d["systems"].as_array().cloned().unwrap_or_default();
    let parts: Vec<Value> = d["parts"].as_array().into_iter().flatten().filter(|p| p["size"].as_f64() > Some(0.0)).cloned().collect();
    let colour = |k: Option<&str>| match k { Some("windows") => v.win, Some("linux") => v.accent2, _ => v.panel3 };
    let size = d["size"].as_f64().unwrap_or(1.0).max(1.0);
    let dim = if small { 0.45 } else { 1.0 };
    let words = |s: String, z: f32, w: Weight, c: Color| txt(s, z, w, alpha(c, c.a * dim)).wrapping(text::Wrapping::None);
    let mut c = column![
        pic(v, if d["tran"] == "usb" { draw::USB } else { draw::DRIVE }, 44.0, 24.0), gap(1.0, 18.0), container(words(hearth_ui::ui::fit(d["model"].as_str().unwrap_or("Drive"), if many == 1 { 28 } else { 19 }), 24.0, Weight::Bold, v.text)).clip(true), gap(1.0, 5.0),
        container(words(format!("{} · {tran} · {}", gb(&d["size"]), d["dev"].as_str().unwrap_or("")), 15.0, Weight::Normal, v.muted)).clip(true), space().height(Fill),
    ];
    if small {
        c = c.push(txt("Too small: Hearth OS needs at least 31 GB", 14.0, Weight::Normal, alpha(v.danger, 0.8)));
    } else {
        // what's on it, to scale
        let mut bar = Row::new().spacing(2.0);
        let mut used = 0.0;
        for p in &parts {
            let k = systems.iter().find(|s| s["part"] == p["dev"]).and_then(|s| s["kind"].as_str());
            let share = (p["size"].as_f64().unwrap_or(0.0) / size).max(0.006);
            used += share;
            bar = bar.push(container(space()).height(10.0).width(Length::FillPortion((share * 1000.0) as u16 + 1)).style(style(colour(k), 2.0, None, Shadow::default())));
        }
        if used < 0.99 {
            bar = bar.push(space().width(Length::FillPortion(((1.0 - used) * 1000.0) as u16 + 1)));
        }
        c = c.push(container(bar).height(10.0).width(Fill).clip(true).style(style(v.panel2, 5.0, None, Shadow::default()))).push(gap(1.0, 12.0));
        let key = |c: Color, s: String| -> E<'a> { row![container(space().width(10.0).height(10.0)).style(style(c, 2.0, None, Shadow::default())), txt(s, 14.0, Weight::Normal, v.text)].spacing(7.0).align_y(Center).into() };
        let mut keys: Vec<E> = systems.iter().map(|s| {
            let z = parts.iter().find(|p| p["dev"] == s["part"]).map(|p| format!(" · {}", gb(&p["size"]))).unwrap_or_default();
            key(colour(s["kind"].as_str()), format!("{}{z}", s["name"].as_str().unwrap_or("")))
        }).collect();
        if keys.is_empty() {
            keys.push(key(v.muted, what_is_on(d)));
        }
        if d["beside"] == true {
            keys.push(key(v.panel2, format!("Free · {}", gb(&d["free"]))));
        }
        c = c.push(Row::with_children(keys).spacing(14.0).wrap().vertical_spacing(4.0));
    }
    let w = if many == 1 { 440.0 } else { ((a.size.width.min(1140.0) - 80.0 - 52.0) / 3.0).max(290.0) };
    let line_ = if a.pick.is_some_and(|p| p.0 == i) || a.cur == i { v.accent_line } else { v.line };
    let el = panel(v, if seen { over(v.soft, over(v.panel, v.bg)) } else { v.panel }, line_, container(c).padding(26.0).width(w).height(258.0), seen);
    if small { el } else { stops::grows(el, name, Kind::Press, seen, 1.03) }
}

fn drive<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let list = a.list();
    let none = || -> E<'a> { space().into() };
    let one = |l: E<'a>| panel(v, v.panel, v.line, container(l).padding(12.0).width(Fill), false);
    let mut usable = false;
    let body: E = match &a.drives {
        None => one(line(a, "", None, "Looking at the drives in this PC…".into(), String::new(), none())),
        Some(Err(e)) => one(line(a, "redisks", Some(draw::DRIVE), "The drives couldn't be read".into(), e.clone(), draw::icon(draw::REFRESH, v.muted, 18.0))),
        Some(Ok(d)) if d["efi"] == false => one(line(a, "", Some(draw::POWER), "Started in legacy (BIOS) mode".into(), "Hearth OS needs UEFI. Restart, open your PC's boot menu and pick the USB stick's UEFI entry.".into(), none())),
        Some(Ok(_)) if list.is_empty() => one(line(a, "redisks", Some(draw::DRIVE), "No drive to install on".into(), "Hearth OS needs an internal drive (or a second USB drive) of at least 31 GB.".into(), draw::icon(draw::REFRESH, v.muted, 18.0))),
        Some(Ok(_)) => {
            usable = a.looked_at().is_some();
            let cards = stops::inside("drives", || Row::with_children(list.iter().enumerate().map(|(i, d)| drive_card(a, d, i, list.len()))).spacing(20.0));
            let s = scrollable(container(cards).padding(pad(6.0, 6.0, 14.0, 6.0))).id("drives").direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0.0).scroller_width(0.0))).width(Fill);
            stops::area(s, "drives")
        }
    };
    let lead = format!("{}Hearth OS takes the whole drive you pick, or only its free space. Nothing changes until the last step.", if list.len() < 2 { "" } else if a.using == Using::Finger { "Slide to look through your drives. " } else { "Use ◀ ▶ to look through your drives. " });
    let mut b = vec![btn(a, "back", "Back", None, B::Ghost, false, false)];
    if usable {
        if let Some(d) = a.looked_at().and_then(|i| list.get(i)).filter(|d| d["beside"] == true) {
            b.push(btn(a, "free", &format!("Use only its {} of free space", gb(&d["free"])), None, B::Plain, false, false));
        }
        b.push(btn(a, "use", "Use this drive", None, B::Main, false, false));
    } else if !list.is_empty() {
        // (all of them too small: another one can be plugged in)
        b.push(btn(a, "redisks", "Look again", None, B::Plain, false, false));
    }
    screen(column![head(a, "Where should Hearth OS go?", lead), gap(1.0, 18.0), container(body).padding([0.0, BAR]).height(Fill), container(acts(b)).padding([0.0, BAR])], 1140.0)
}

/// The red (or, for free space, the accent's) round picture over a question (.warnbig).
fn sign<'a>(i: Icon, c: Color) -> E<'a> {
    container(draw::icon(i, c, 48.0)).center_x(96.0).center_y(96.0).style(style(alpha(c, 0.14), 48.0, None, Shadow::default())).into()
}

fn confirm<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let Some((d, free)) = a.drive() else { return drive(a) };
    let model = d["model"].as_str().unwrap_or("this drive").to_string();
    let has = what_is_on(&d);
    let mid = |s: String, z: f32, c: Color| txt(s, z, Weight::Normal, c).line_height(1.45).align_x(Center);
    let size = if v.big { 52.0 } else { 46.0 };
    let h1 = |s: String| title_(s, size, v.text, 1.05, H1, true);
    let lead = if v.big { 20.0 } else { 18.0 };
    let last = mid("Nothing happens yet: you'll see everything once more before it starts.".into(), 16.0, v.muted);
    let c = if free {
        column![
            sign(draw::DRIVE, v.accent), gap(1.0, 22.0), h1(format!("Use the free space on {model}?")), gap(1.0, 12.0),
            mid(format!("{has} and everything else on it stays as it is. Hearth OS goes only into the {} nothing uses, and starts first; to start something else, hold a key while the PC starts.", gb(&d["free"])), lead, v.muted).width(Length::Fixed(720.0)),
            gap(1.0, 10.0), last, gap(1.0, 34.0), row![btn(a, "back", "Choose another", None, B::Plain, false, false), stops_named(a, "use-free", "Use the free space")].spacing(8.0).align_y(Center),
        ]
    } else {
        let rest = format!("Everything on this {} drive will be erased when the install starts, and Hearth OS will be the only system on it.", gb(&d["size"]));
        let sp = |s: String, c: Color, w: Weight| iced::widget::text::Span::<'a, (), iced::Font>::new(s).color(c).font(hearth_ui::ui::weight(w));
        let say = match has.as_str() {
            "Empty" => vec![sp(rest, v.muted, Weight::Normal)],
            "Files, no system found" => vec![sp(format!("It has files on it. {rest}"), v.muted, Weight::Normal)],
            s => vec![sp("It has ".into(), v.muted, Weight::Normal), sp(s.into(), v.win, Weight::Bold), sp(format!(" on it. {rest}"), v.muted, Weight::Normal)],
        };
        let say = iced::widget::rich_text(say).size(lead).line_height(1.45).align_x(Center).width(Length::Fixed(720.0));
        column![
            sign(draw::WARN, v.danger), gap(1.0, 22.0), h1(format!("Erase {model}?")), gap(1.0, 8.0), say,
            gap(1.0, 10.0), last, gap(1.0, 34.0), row![btn(a, "back", "Choose another", None, B::Plain, false, false), hold(a)].spacing(8.0).align_y(Center),
        ]
    };
    container(c.align_x(Center).max_width(900)).center(Fill).padding(pad(40.0, 40.0, 58.0, 40.0)).into()
}
fn stops_named<'a>(a: &App, name: &str, label: &str) -> E<'a> {
    btn(a, name, label, None, B::Main, true, false)
}

/// Hold to erase (.btn.d.lg.hold): the bar in it fills while it's held.
fn hold<'a>(a: &App) -> E<'a> {
    let v = &a.v;
    let on = a.now() == "erase";
    let words = match a.using { Using::Pad => "Hold A to erase this drive", Using::Finger | Using::Mouse => "Press and hold to erase this drive", Using::Keys => "Hold Enter to erase this drive" };
    let h = if v.big { 66.0 } else { 62.0 };
    let r = (v.r * 1.9).min(h / 2.0);
    let done = a.hold.map(|(t, _)| (t.elapsed().as_secs_f32() / 1.5).min(1.0)).unwrap_or(0.0);
    let label = container(txt(words, 19.0, Weight::Bold, Color::WHITE).wrapping(text::Wrapping::None)).center_y(h).padding([0.0, 38.0]);
    let fill = row![container(space()).height(Fill).width(Length::FillPortion((done * 1000.0) as u16 + 1)).style(style(alpha(Color::WHITE, if done > 0.0 { 0.28 } else { 0.0 }), r, None, Shadow::default())), space().width(Length::FillPortion(((1.0 - done) * 1000.0) as u16 + 1))];
    let el = stack![label].push_under(fill);
    let el = container(el).style(style(v.danger, r, None, Shadow::default())).clip(true);
    let c = if on { v.accent } else { alpha(v.danger, 0.3) };
    let el = container(el).padding(if on { 6.0 } else { 3.0 }).style(move |_: &Theme| container::Style { border: Border { color: c, width: 3.0, radius: (r + 5.0).into() }, ..Default::default() });
    stops::grows(el, "erase", Kind::Hold, on, 1.04)
}

// ------------------------------------------------------------------ you, the time

fn input<'a>(a: &'a App, f: F, label: &'a str, hint: &'a str) -> E<'a> {
    let v = a.v;
    let id = FIELDS.iter().find(|x| x.0 == f).map(|x| x.1).unwrap_or("");
    let on = a.now() == id || a.osk == Some(f);
    let r = v.r * 0.75;
    let e = text_input("", a.field(f)).id(id).secure(matches!(f, F::Pw | F::Pw2 | F::Wifi)).size(18.0).padding([16.0, 16.0]).font(hearth_ui::ui::weight(Weight::Normal)).on_input(move |t| Msg::Set(f, t)).on_submit(Msg::Enter).style(move |_: &Theme, _| text_input::Style {
        background: v.panel2.into(), border: Border { color: if on { v.accent } else { Color::TRANSPARENT }, width: 2.0, radius: r.into() }, icon: v.text, placeholder: v.muted, value: v.text, selection: v.accent_line,
    });
    let soft = if on { v.soft } else { Color::TRANSPARENT };
    let e = container(e).padding(4.0).style(move |_: &Theme| container::Style { border: Border { color: soft, width: 4.0, radius: (r + 4.0).into() }, ..Default::default() });
    let e = stops::stop(e, id, Kind::Input);
    let mut c = Column::new().spacing(3.0).width(Fill);
    if !label.is_empty() {
        c = c.push(container(txt(label, 13.5, Weight::Semibold, v.muted)).padding(pad(0.0, 0.0, 0.0, 4.0)));
    }
    c = c.push(e);
    if f != F::Wifi {
        let (s, k) = match a.complaint(f) { Some(w) => (w, v.danger), None => (hint.to_string(), v.muted) };
        c = c.push(container(txt(s, 13.0, Weight::Normal, k)).padding(pad(0.0, 0.0, 0.0, 4.0)).height(17.0));
    }
    c.into()
}

fn switch<'a>(a: &App, name: &str, title: &str, sub: &str, on: bool) -> E<'a> {
    let v = &a.v;
    let knob = container(space().width(22.0).height(22.0)).style(style(if on { v.ink } else { v.text }, 11.0, None, Shadow::default()));
    let k = container(row![gap(if on { 22.0 } else { 0.0 }, 1.0), knob]).padding(4.0).width(52.0).height(30.0).style(style(if on { v.accent } else { v.panel3 }, 15.0, None, Shadow::default()));
    container(line(a, name, None, title.into(), sub.into(), k.into())).padding([0.0, 4.0]).into()
}

fn you<'a>(a: &'a App) -> E<'a> {
    let two = |x: E<'a>, y: E<'a>| -> E<'a> { if a.size.width <= 860.0 { column![x, y].spacing(12.0).into() } else { row![x, y].spacing(12.0).into() } };
    let c = stops::inside("page", || {
        let mut c = column![two(input(a, F::Full, "Your name", ""), input(a, F::User, "User name", "Small letters and numbers: used for your home folder")), input(a, F::Host, "PC name", "How this PC shows up on your network")].spacing(8.0);
        if !a.none {
            c = c.push(two(input(a, F::Pw, "Password", "For signing in and system changes"), input(a, F::Pw2, "Password again", "")));
        }
        c = c.push(switch(a, "sw-nopass", "No password", if a.none { "Anyone at this PC can sign in and change system settings" } else { "For a PC only you use: nothing to type, ever" }, a.none));
        if !a.none {
            c = c.push(switch(a, "sw-ask", "Ask for my password when Hearth OS starts", if a.ask { "The sign-in screen shows at every start" } else { "Off: Hearth OS starts straight in" }, a.ask));
        }
        c
    });
    screen(
        column![
            head(a, "About you", "Your account on this PC. You can change all of it later in Settings.".into()), gap(1.0, 18.0), scroll(a, c.into()),
            container(acts(vec![btn(a, "back", "Back", None, B::Ghost, false, false), btn(a, "next", "Next", None, B::Main, false, !a.you_ok())])).padding([0.0, BAR]),
        ],
        1000.0,
    )
}

const QUICK: [(&str, &str); 9] = [
    ("America/New_York", "Eastern"), ("America/Chicago", "Central"), ("America/Denver", "Mountain"), ("America/Los_Angeles", "Pacific"), ("Europe/London", "UK"), ("Europe/Berlin", "Central Europe"), ("Asia/Kolkata", "India"), ("Asia/Tokyo", "Japan"), ("Australia/Sydney", "Sydney"),
];

fn time<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let c = stops::inside("page", || {
        let now = container(row![
            pic(v, draw::CLOCK, 64.0, 34.0), column![txt(zones::name(&a.zone), 32.0, Weight::ExtraBold, v.text).line_height(1.1), txt(format!("{} · {}", a.zone.replace('_', " "), zones::there(&a.zone).0), 16.0, Weight::Normal, v.muted)].spacing(4.0).width(Fill),
            btn(a, "tzmore", if a.all { "Fewer" } else { "All time zones" }, None, B::Plain, false, false)
        ].spacing(22.0).align_y(Center)).padding([20.0, 28.0]).width(Fill);
        let mut c = column![panel(v, v.panel, v.line, now, false)].spacing(12.0);
        if a.all {
            let mut regions: Vec<&str> = a.zones.iter().map(|z| z.split('/').next().unwrap_or("")).collect();
            regions.dedup();
            c = c.push(wrap(regions.into_iter().map(|r| chip(a, format!("rg-{r}"), r, r == a.region)).collect()));
            let mut l = Column::new().spacing(6.0);
            for z in a.zones.iter().filter(|z| z.split('/').next() == Some(&a.region)) {
                let name = format!("tz-{z}");
                let (seen, on) = (a.now() == name, *z == a.zone);
                let r = row![txt(zones::city(z), 16.5, Weight::Semibold, v.text).width(Fill), txt(zones::there(z).0, 15.0, Weight::Normal, v.muted)].align_y(Center);
                let e = container(r).center_y(52.0).padding([0.0, 18.0]).width(Fill).style(style(if on || seen { v.soft } else { v.panel2 }, v.r * 0.75, seen.then_some((v.accent, 2.0)), Shadow::default()));
                l = l.push(stops::stop(e, name, Kind::Press));
            }
            c = c.push(l);
        } else {
            let mut q: Vec<(String, String)> = QUICK.iter().map(|(z, n)| (z.to_string(), n.to_string())).collect();
            if !q.iter().any(|x| x.0 == a.zone) {
                q.insert(0, (a.zone.clone(), zones::city(&a.zone)));
            }
            c = c.push(wrap(q.into_iter().map(|(z, n)| chip(a, format!("q-{z}"), &n, z == a.zone)).collect()));
        }
        c = c.push(gap(1.0, 4.0)).push(row![draw::icon(draw::KEYS, v.warm, 24.0), txt("Keyboard", 20.0, Weight::Bold, v.text)].spacing(12.0).align_y(Center));
        c.push(wrap(LAYOUTS.iter().map(|(l, n)| chip(a, format!("kb-{l}"), n, *l == a.layout)).collect()))
    });
    screen(
        column![
            head(a, "Time zone", if a.found { "We found it from your internet connection. Change it if it's wrong.".into() } else { "Pick where you are. (Online, Hearth OS finds it for you.)".into() }), gap(1.0, 18.0), scroll(a, c.into()),
            container(acts(vec![btn(a, "back", "Back", None, B::Ghost, false, false), btn(a, "next", "Next", None, B::Main, false, false)])).padding([0.0, BAR]),
        ],
        1000.0,
    )
}

// ------------------------------------------------------------------ the last look, installing, the end

fn review<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let (d, free) = a.drive().unwrap_or((Value::Null, false));
    let model = d["model"].as_str().unwrap_or("").to_string();
    let t = |s: String, c: Color| -> E<'a> { txt(s, 17.0, Weight::Semibold, c).into() };
    let two = |x: String, xc: Color, y: String, yc: Color| -> E<'a> { row![txt(x, 17.0, Weight::Semibold, xc), txt(y, 17.0, if yc == v.muted { Weight::Medium } else { Weight::Semibold }, yc)].spacing(6.0).into() };
    let mut names: Vec<String> = a.wired.clone();
    names.extend(a.devs.iter().filter(|d| d.1 == PadState::Paired && !a.wired.iter().any(|w| w.contains(&d.0) || d.0.contains(w.as_str()))).map(|d| d.0.clone()));
    let here = match &a.wifi { Some(crate::Wifi::Nets(l)) => l.iter().find(|n| n.here).map(|n| n.name.clone()), _ => None };
    let look = a.looks.iter().find(|l| l.id == a.look).map(|l| l.label.clone()).unwrap_or_default();
    let rows: Vec<(&str, E)> = vec![
        ("Drive", if free { two("Free space only:".into(), v.ok, format!("{model} · {} · {} stays", gb(&d["free"]), what_is_on(&d)), v.text) } else { two("Erased:".into(), v.danger, format!("{model} · {}", gb(&d["size"])), v.text) }),
        ("You", t(format!("{} ({}) · {} · {}", a.full.trim(), a.user, a.host, if a.none { "no password".into() } else { format!("password set{}", if a.ask { ", asked at every start" } else { "" }) }), v.text)),
        ("Time zone", two(zones::name(&a.zone), v.text, format!("· {}", a.zone.replace('_', " ")), v.muted)),
        ("Keyboard", t(LAYOUTS.iter().find(|l| l.0 == a.layout).map(|l| l.1).unwrap_or("US").into(), v.text)),
        ("Controllers", if names.is_empty() { two(String::new(), v.text, "None connected: plug one in or pair it any time".into(), v.muted) } else { t(names.join(", ") + " · connected", v.text) }),
        ("Internet", t(here.map(|n| format!("{n} (comes along to Hearth OS)")).unwrap_or("Not needed".into()), v.text)),
        ("Look", t(if a.look_picked || a.mode_picked { format!("{look}, {}", a.mode) } else { "Hearth OS's own (change it any time in Settings)".into() }, v.text)),
        ("First start", t(format!("{} · copied from this USB stick", if a.ask && !a.none { "Your sign-in screen" } else { "Your desktop" }), v.text)),
    ];
    let mut c = Column::new();
    for (i, (k, e)) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.push(container(space()).height(1.0).width(Fill).style(style(v.line, 0.0, None, Shadow::default())));
        }
        c = c.push(row![txt(k, 17.0, Weight::Normal, v.muted).width(if a.size.width <= 860.0 { 130.0 } else { 200.0 }), container(e).width(Fill)].padding([if a.size.height <= 740.0 { 8.5 } else { 12.5 }, 0.0]));
    }
    let sum = panel(v, v.panel, v.line, container(c).padding([6.0, 26.0]).width(Fill), false);
    screen(
        column![
            head(a, "Ready to install", if free { "One last look. Hearth OS goes into the free space as soon as you start.".into() } else { "One last look. The drive is erased as soon as you start.".into() }), gap(1.0, 18.0), scroll(a, sum),
            container(acts(vec![btn(a, "back", "Back", None, B::Ghost, false, false), btn(a, "install", "Install Hearth OS", None, B::Main, true, false)])).padding([0.0, BAR]),
        ],
        1000.0,
    )
}

// ------------------------------------------------------------------ the look (docs/mockups/move-from-debian/2, 2b)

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
fn look_<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let k = look_size(a);
    let side = 70.0 * k;
    let pill = container(row![draw::icon(draw::USB, v.text, 25.0 * k), txt("From the USB stick", 19.0 * k, Weight::Normal, v.text)].spacing(10.0 * k).align_y(Center)).center_y(44.0 * k).padding([0.0, 20.0 * k]).style(style(alpha(v.text, 0.055), 24.0 * k, None, Shadow::default()));
    let head = container(row![draw::mark(46.0 * k), txt("Hearth OS", 25.0 * k, Weight::Bold, v.text), txt("The new Hearth on this PC", 20.0 * k, Weight::Normal, v.muted), space().width(Fill), pill].spacing(16.0 * k).align_y(Center)).padding(pad(34.0 * k, side, 0.0, side));
    let Some(old) = a.old() else {
        let c = column![
            container(column![spaced("NOTHING HAS CHANGED YET", 17.0 * k, v.warm), gap(1.0, 12.0 * k), title_("Looking at this PC…", 52.0 * k, v.text, 1.12, XL, false), txt("What's on its drives, and what would come along. This takes a few seconds.", 22.0 * k, Weight::Normal, v.muted)]).padding([42.0 * k, side]),
            space().height(Fill), container(acts(vec![btn_k(a, k, "notnow", "Not now", None, B::Plain, true, false)])).padding(pad(0.0, side, 82.0 * k, side)),
        ];
        return column![head, c].into();
    };
    let p = look::page(old);
    let card = |t: &str, l: &[look::Line]| -> E<'a> {
        let mut c = Column::new().push(container(txt(t, 30.0 * k, Weight::Bold, v.text).line_height(1.2)).padding([6.0 * k, 0.0]));
        for (i, x) in l.iter().enumerate() {
            c = c.push(found(v, k, x, i + 1 == l.len()));
        }
        panel(v, v.panel, v.line, container(c).padding([18.0 * k, 32.0 * k]).width(Fill), false)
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
        bar = bar.push(seg(p.takes, draw::across(v.accent, v.btn_hi), false, true));
    }
    let key = |c: Color, t: String| row![container(space().width(12.0 * k).height(12.0 * k)).style(style(c, 1.0, None, Shadow::default())), txt(t, 17.0 * k, Weight::Normal, v.muted)].spacing(8.0 * k).align_y(Center);
    let room = column![
        row![txt(format!("Room on {}", p.model), 23.0 * k, Weight::Bold, v.text).width(Fill), txt(p.room(), 18.0 * k, Weight::Normal, v.muted)].spacing(16.0 * k).align_y(Center), gap(1.0, 18.0 * k),
        container(bar).style(style(alpha(v.text, 0.07), round, None, Shadow::default())), gap(1.0, 14.0 * k),
        row![key(blue, "Hearth OS now, and your files".into()), key(v.accent, p.new_room())].spacing(28.0 * k),
    ];
    let room = panel(v, v.panel, v.line, container(room).padding([28.0 * k, 32.0 * k]).width(Fill), false);
    let right: E = if p.used + p.free > 0 { column![card(p.side_title, &p.side), room].spacing(26.0 * k).into() } else { card(p.side_title, &p.side) };
    let tall = a.size.width < a.size.height * 1.15;
    let cards: E = match (p.comes.is_empty(), tall) {
        (true, _) => right,
        (_, true) => column![card("What comes along", &p.comes), right].spacing(26.0 * k).into(),
        _ => row![container(card("What comes along", &p.comes)).width(Length::FillPortion(1)), container(right).width(Length::FillPortion(1))].spacing(30.0 * k).into(),
    };
    let mut b: Vec<E> = Vec::new();
    if a.found_old.as_ref().is_some_and(|l| l.len() > 1) {
        b.push(btn_k(a, k, "nextold", "The other one", None, B::Ghost, false, false));
    }
    match p.can {
        Can::Move => b.extend([btn_k(a, k, "notnow", "Not now", None, B::Plain, true, false), btn_k(a, k, "beside", "Put the new Hearth beside it", None, B::Main, true, false)]),
        Can::GoOn => b.extend([btn_k(a, k, "takeout", "Take the new Hearth out", None, B::Plain, true, false), btn_k(a, k, "beside", "Go on with it", None, B::Main, true, false)]),
        Can::There => b.extend([btn_k(a, k, "takeout", "Take the new Hearth out", None, B::Plain, true, false), btn_k(a, k, "beside", "Start it once more", None, B::Main, true, false)]),
        // ("Put the new Hearth beside it anyway" waits for the owner: 2c-home-server-anyway-undecided.png)
        Can::Server => b.push(btn_k(a, k, "leave", "Leave this PC as it is", None, B::Main, true, false)),
        Can::Not => b.extend([btn_k(a, k, "notnow", "Not now", None, B::Plain, true, false), btn_k(a, k, "lookagain", "Look again", None, B::Main, true, false)]),
    }
    let back = row![
        pic(v, draw::BACK, 52.0 * k, 27.0 * k),
        column![txt("How to go back", 18.0 * k, Weight::Bold, v.text), txt("Restart: the Hearth you have now starts. “Take the new Hearth out” gives its room back.", 18.0 * k, Weight::Normal, v.muted)].spacing(3.0 * k).width(Fill)
    ].spacing(16.0 * k).align_y(Center);
    let foot: E = if tall { column![back, acts(b)].spacing(14.0 * k).into() } else { row![container(back).width(Fill), Row::with_children(b).spacing(18.0 * k).align_y(Center)].spacing(24.0 * k).align_y(Center).into() };
    let top_ = column![spaced("NOTHING HAS CHANGED YET", 17.0 * k, v.warm), gap(1.0, 12.0 * k), title_(p.title.clone(), 52.0 * k, v.text, 1.12, XL, false), gap(1.0, 12.0 * k), txt(p.lead.clone(), 22.0 * k, Weight::Normal, v.muted).line_height(1.5)];
    column![head, container(top_).padding(pad(42.0 * k, side, 28.0 * k - 6.0, side)), container(scroll_(a, cards, 2.0)).height(Fill).padding([0.0, side - BAR]), container(foot).padding(pad(0.0, side, 80.0 * k, side))].into()
}

/// What's done, step by step, for each job: its name, and the engine's own words for it.
fn steps_of(j: Job) -> &'static [(&'static str, &'static str)] {
    match j {
        Job::Install => &[("Preparing the drive", "disk format"), ("Copying Hearth OS", "download"), ("Setting up the boot menu", "boot"), ("Your account and settings", "user"), ("Finishing up", "finish done")],
        Job::Beside => &[("Keeping your files as they are now", "snapshot server apps"), ("Making room beside Hearth OS", "room disk format"), ("Copying the new Hearth", "download"), ("Setting up starting up", "boot"), ("Your account and settings", "user own"), ("Finishing up", "finish done")],
        Job::TakeOut => &[("Taking the new Hearth out", "undo"), ("Giving its room back", "done")],
    }
}

fn install<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let steps = steps_of(a.job);
    let now = steps.iter().position(|s| s.1.split(' ').any(|x| x == a.stage)).unwrap_or(0);
    let mut list = Column::new().spacing(13.0);
    for (i, s) in steps.iter().enumerate() {
        let (mark, c, w): (E, Color, Weight) = if i < now {
            (draw::icon(draw::CHECK, v.ok, 15.0), v.ok, Weight::Normal)
        } else if i == now {
            (container(container(space().width(12.0).height(12.0)).style(style(v.accent, 6.0, None, Shadow::default()))).padding(4.0).style(style(v.soft, 9.0, None, Shadow::default())).into(), v.text, Weight::Semibold)
        } else {
            (container(space().width(13.0).height(13.0)).style(style(Color::TRANSPARENT, 6.5, Some((v.muted, 2.0)), Shadow::default())).into(), v.muted, Weight::Normal)
        };
        list = list.push(row![container(mark).center_x(18.0).center_y(20.0), txt(s.0, 16.0, w, c)].spacing(12.0).align_y(Center));
    }
    let pct = a.pct.clamp(0.0, 100.0);
    let big = if a.size.width <= 860.0 { 96.0 } else { 124.0 };
    let left = column![
        eyebrow(match a.job { Job::Install => "INSTALLING", Job::Beside => "PUTTING THE NEW HEARTH BESIDE IT", Job::TakeOut => "TAKING IT OUT" }, v.accent), gap(1.0, 10.0), row![crate::tight::title(format!("{pct:.0}"), big, hearth_ui::ui::weight(Weight::Black), v.text, 1.0, -0.04, false), container(txt("%", big / 2.0, Weight::Black, v.warm).line_height(1.0)).padding(pad(0.0, 0.0, big * 0.08, 0.0))].align_y(iced::Bottom), gap(1.0, 8.0),
        txt(&a.text, 18.0, Weight::Normal, v.muted), gap(1.0, 30.0), list,
    ];
    let bar = row![container(space()).height(4.0).width(Length::FillPortion((pct * 10.0) as u16 + 1)).style(style(draw::across(v.accent, v.btn_hi), 0.0, None, Shadow::default())), container(space()).height(4.0).width(Length::FillPortion(((100.0 - pct) * 10.0) as u16 + 1)).style(style(v.panel2, 0.0, None, Shadow::default()))];
    stack![big_flame(a, true), draw::embers(v, a.t), container(container(left).width(660.0)).center_y(Fill).padding(pad(0.0, 0.0, 40.0, if a.size.width <= 860.0 { 28.0 } else { 70.0 })), bar].into()
}

fn done<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let tip = container(line(a, "", Some(draw::USB), "Take out the USB stick".into(), "Then choose Restart now".into(), space().into())).width(520.0);
    let (eye, title, words) = match a.job {
        Job::Install => ("INSTALLED", "Hearth OS\nis ready.", "Take out the USB stick, then restart. Sign in to Steam in Hearth OS and your games are waiting."),
        Job::Beside => ("IT'S BESIDE IT", "The new Hearth\nis ready.", "Take out the USB stick, then restart. The new Hearth starts once, for you to look around. After that the Hearth you have now starts again, until you say “Keep using this one”."),
        Job::TakeOut => ("TAKEN OUT", "Everything is\nas it was.", "The new Hearth is gone and the drive has its room back. Take out the USB stick, then restart into the Hearth you have."),
    };
    let left = column![
        eyebrow(eye, v.ok), gap(1.0, 14.0), title_(title, if a.size.width <= 860.0 { 48.0 } else if v.big { 70.0 } else { 62.0 }, v.text, 1.0, XL, false), gap(1.0, 16.0),
        txt(words, if v.big { 20.0 } else { 18.0 }, Weight::Normal, v.muted).line_height(1.45).width(Length::Fixed(520.0)), gap(1.0, 28.0), tip, gap(1.0, 22.0),
        row![btn(a, "restart", "Restart now", None, B::Main, true, false), btn(a, "off", "Turn off", None, B::Plain, false, false)].spacing(8.0).align_y(Center),
    ];
    stack![big_flame(a, true), container(left).center_y(Fill).padding(pad(0.0, 0.0, 40.0, if a.size.width <= 860.0 { 28.0 } else { 70.0 }))].into()
}

fn failed<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    let c = column![
        sign(draw::WARN, v.danger), gap(1.0, 22.0), title_(match a.job { Job::Install => "The install stopped", Job::Beside => "It stopped partway", Job::TakeOut => "It couldn't all be taken out" }, if v.big { 52.0 } else { 46.0 }, v.text, 1.05, H1, false), gap(1.0, 10.0),
        txt(&a.error, 18.0, Weight::Normal, v.muted).line_height(1.45).align_x(Center), gap(1.0, 24.0), row![btn(a, "off", "Turn off", None, B::Ghost, false, false), btn(a, "again", if a.job == Job::Install { "Back to the drives" } else { "Look again" }, None, B::Main, false, false)].spacing(8.0),
    ];
    container(c.align_x(Center).max_width(780)).center(Fill).padding(pad(40.0, 40.0, 66.0, 40.0)).into()
}

// ------------------------------------------------------------------ on top: boxes, the keyboard, hints

fn modal<'a>(a: &'a App, b: &'a Box_) -> E<'a> {
    let v = &a.v;
    let h2 = |s: String| txt(s, 24.0, Weight::Bold, v.text);
    let c = match b {
        Box_::TurnOff => column![
            h2("Turn off this PC?".into()), gap(1.0, 6.0), txt(match a.at { At::Done => "Hearth OS is installed: it starts the next time you turn it on.", At::Failed => "Hearth OS isn't installed yet: start from this USB stick again to go on.", _ => "Nothing was changed on it." }, 16.0, Weight::Normal, v.muted), gap(1.0, 16.0),
            acts(vec![btn(a, "m-cancel", "Cancel", None, B::Ghost, false, false), btn(a, "m-ok", "Turn off", None, B::Main, false, false)]),
        ],
        Box_::Leave => column![
            h2("Restart into the Hearth you have?".into()), gap(1.0, 6.0), txt("Nothing was changed on this PC. Take out the USB stick when the screen goes dark.", 15.0, Weight::Normal, v.muted),
            acts(vec![btn(a, "m-cancel", "Cancel", None, B::Ghost, false, false), btn(a, "m-ok", "Restart", None, B::Main, false, false)]),
        ],
        Box_::Beside => {
            let (asks, says, does) = match a.old().map(|o| look::page(o).can) {
                Some(Can::GoOn) => ("Go on putting the new Hearth in?", "It goes on from where it stopped. The Hearth OS you have and your files stay as they are.", "Go on"),
                Some(Can::There) => ("Start the new Hearth once more?", "This PC starts it the next time. The Hearth OS you have and your files stay as they are.", "Start it once more"),
                _ => ("Put the new Hearth beside the one you have?", "Room is made for it on this PC's drive. The Hearth OS you have and your files stay as they are, and it can be taken out again.", "Put it beside"),
            };
            column![
                h2(asks.into()), gap(1.0, 6.0), txt(says, 15.0, Weight::Normal, v.muted).line_height(1.4),
                acts(vec![btn(a, "m-cancel", "Cancel", None, B::Ghost, false, false), btn(a, "m-ok", does, None, B::Main, false, false)]),
            ]
        }
        Box_::TakeOut => column![
            h2("Take the new Hearth out?".into()), gap(1.0, 6.0), txt("The Hearth OS you had gets its room back. Your files stay; what's only in the new Hearth goes: apps you got there, its browser's pages and passwords, and system settings made there.", 15.0, Weight::Normal, v.muted).line_height(1.4),
            acts(vec![btn(a, "m-cancel", "Cancel", None, B::Ghost, false, false), btn(a, "m-ok", "Take it out", None, B::Main, false, false)]),
        ],
        Box_::Password(n) => column![
            h2(format!("Password for {}", n.name)), gap(1.0, 6.0), txt("The network's Wi-Fi password.", 15.0, Weight::Normal, v.muted), gap(1.0, 14.0), input(a, F::Wifi, "", ""),
            acts(vec![btn(a, "m-osk", "", Some(draw::KEYS), B::Ghost, false, false), btn(a, "m-cancel", "Cancel", None, B::Ghost, false, false), btn(a, "m-ok", "Connect", None, B::Main, false, false)]),
        ],
    };
    let box_ = shade(container(c).padding([26.0, 28.0]).width(640.0_f32.min(a.size.width * 0.9)).style(style(over(v.bg2, v.bg), v.r, Some((v.line, 1.0)), Shadow::default())), v.r, Shadow { color: alpha(Color::BLACK, 0.6), offset: Vector::new(0.0, 20.0), blur_radius: 60.0 });
    let top = if a.osk.is_some() { 0.04 } else { 0.12 };
    container(container(box_).center_x(Fill)).padding(pad(a.size.height * top, 0.0, 0.0, 0.0)).width(Fill).height(Fill).style(style(v.scrim, 0.0, None, Shadow::default())).into()
}

fn keyboard<'a>(a: &'a App, f: F) -> E<'a> {
    let v = &a.v;
    let label = match f { F::Full => "Your name", F::User => "User name", F::Host => "PC name", F::Pw => "Password", F::Pw2 => "Password again", F::Wifi => "Password" };
    let shown = if matches!(f, F::Pw | F::Pw2 | F::Wifi) { "•".repeat(a.field(f).chars().count()) } else { a.field(f).clone() };
    let top = container(row![txt(label, 14.0, Weight::Normal, v.muted), txt(shown + "|", 20.0, Weight::Normal, v.text)].spacing(14.0).align_y(Center)).center_y(48.0).padding([0.0, 16.0]).width(Fill).style(style(v.panel2, v.r * 0.6, None, Shadow::default()));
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
            let face: E = match *k { "shift" => draw::icon(draw::SHIFT, ink, 24.0), "delete" => draw::icon(draw::DELETE, ink, 24.0), _ => txt(cap, 20.0, Weight::Semibold, ink).into() };
            let e = container(face).center_x(Fill).center_y(tall).style(style(bg, v.r * 0.5, None, Shadow::default()));
            l = l.push(container(stops::stop(e, name, Kind::Press)).width(Length::FillPortion(wide)));
        }
        c = c.push(l);
    }
    c = c.push(container(txt(if a.using == Using::Pad { "A type · X delete · Y shift · Menu done · B close" } else { "Type on your keyboard or tap the keys" }, 13.5, Weight::Normal, v.muted)).center_x(Fill));
    let c = container(container(c).max_width(1000)).center_x(Fill).padding(pad(14.0, 18.0, 14.0, 18.0)).style(style(v.bg, 0.0, None, Shadow::default()));
    // its shadow over what's behind (drawn as a fade: a shadow of its own darkened the keys too)
    let fade = iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI)).add_stop(0.0, alpha(Color::BLACK, 0.0)).add_stop(1.0, alpha(Color::BLACK, 0.45));
    let fade = container(space()).height(36.0).width(Fill).style(style(Background::Gradient(iced::Gradient::Linear(fade)), 0.0, None, Shadow::default()));
    let edge = container(space()).height(1.0).width(Fill).style(style(v.line, 0.0, None, Shadow::default()));
    column![space().height(Fill), fade, edge, c].into()
}

/// The line at the bottom: what the keys do now.
fn hints<'a>(a: &'a App) -> E<'a> {
    let v = &a.v;
    // (the look's page is drawn in its board's measure, and so are the keys under it)
    let f = if a.at == At::Look && a.osk.is_none() && !a.picker { look_size(a) * 1.34 } else { 1.0 };
    let size = (if v.big { 15.5 } else { 14.0 }) * f;
    let pad_ = a.using == Using::Pad;
    let k = |key: &str, what: &str| -> E<'a> {
        let cap = container(txt(key, 12.0 * f, Weight::Bold, v.text)).center_x(if key.chars().count() == 1 { Length::Fixed(26.0 * f) } else { Length::Shrink }).center_y(26.0 * f).padding([0.0, 6.0 * f]).style(style(v.panel3, 13.0, None, Shadow::default()));
        row![cap, txt(what, size, Weight::Normal, v.muted)].spacing(7.0 * f).align_y(Center).into()
    };
    let offline = matches!(&a.drives, Some(Ok(d)) if d["offline"] == true);
    let mut left = if a.at == At::Look { "" } else if offline { "Everything is on this USB stick: no internet needed" } else { "" };
    let h: Vec<E> = if a.osk.is_some() {
        if pad_ { vec![k("Ⓐ", "Type"), k("Ⓧ", "Delete"), k("Ⓨ", "Shift"), k("☰", "Done"), k("Ⓑ", "Close")] } else { vec![k("Enter", "Type"), k("Esc", "Close")] }
    } else if a.picker {
        if pad_ { vec![k("✥", "Move"), k("Ⓐ", "Pick"), k("Ⓑ", "Close")] } else { vec![k("Enter", "Pick"), k("Esc", "Close")] }
    } else {
        match a.at {
            At::Install => {
                left = "Keep the USB stick in and the PC plugged in";
                vec![]
            }
            At::Welcome => {
                left = "Mouse, keyboard and touch work too";
                if pad_ { vec![k("Ⓐ", "Select"), k("Ⓧ", "Look"), k("Ⓨ", "Language"), k("☰", "Turn off")] } else { vec![k("Enter", "Select")] }
            }
            at => {
                let mut h = Vec::new();
                if at == At::You {
                    left = match a.using { Using::Pad => "Ⓨ opens the on-screen keyboard", Using::Finger => "Tap a box to type in it", _ => "F2 opens the on-screen keyboard" };
                }
                if at == At::Drive && a.list().len() > 1 {
                    h.push(k(if pad_ { "◀ ▶" } else { "← →" }, "Browse"));
                }
                let erase = at == At::Confirm && a.pick.is_some_and(|p| !p.1);
                h.push(k(if pad_ { "Ⓐ" } else { "Enter" }, if erase { "Hold to erase" } else if at == At::You && pad_ { "Type" } else { "Select" }));
                if at == At::You {
                    // (pressed with the mouse it opens too: there may be no keyboard at all)
                    let board = k(if pad_ { "Ⓨ" } else { "F2" }, "Keyboard");
                    h.push(stops::noted(iced::widget::mouse_area(board).on_press(Msg::Board).interaction(iced::mouse::Interaction::Pointer), "board"));
                }
                if at.before().is_some() {
                    h.push(k(if pad_ { "Ⓑ" } else { "Esc" }, "Back"));
                }
                h
            }
        }
    };
    // A finger has no keys to be told about.
    let h = if a.using == Using::Finger { Vec::new() } else { h };
    let mut r = Row::new().spacing(22.0 * f).align_y(Center).push(txt(left, size, Weight::Normal, v.muted).width(Fill));
    for x in h {
        r = r.push(x);
    }
    column![space().height(Fill), container(r).center_y(if a.at == At::Look { 70.0 * f } else { 58.0 }).padding([0.0, if a.at == At::Look { 70.0 * look_size(a) } else { 44.0 }]).width(Fill)].into()
}

/// The bar at the top of the middle screens: the flame, the name, and the steps.
fn top<'a>(a: &'a App, n: usize) -> E<'a> {
    let v = &a.v;
    let mut dots = Row::new().spacing(6.0);
    for (i, s) in ["Welcome", "Internet", "Drive", "You", "Install"].iter().enumerate() {
        if a.size.width <= 860.0 && i != n {
            continue;
        }
        let (bg, c, w) = if i == n { (v.accent, v.ink, Weight::Bold) } else if i < n { (v.panel2, v.warm, Weight::Normal) } else { (v.panel2, v.muted, Weight::Normal) };
        dots = dots.push(container(txt(*s, 13.0, w, c)).padding([6.0, 13.0]).style(style(bg, 14.0, None, Shadow::default())));
    }
    container(row![draw::flame(v, 30.0), txt("Hearth OS", 17.0, Weight::Bold, v.text), txt("Install", 14.0, Weight::Normal, v.muted), space().width(Fill), dots].spacing(12.0).align_y(Center)).center_y(72.0).padding([0.0, 44.0]).width(Fill).into()
}

fn splash<'a>() -> E<'a> {
    let v = crate::looks::plain();
    container(column![draw::mark(170.0), gap(1.0, 22.0), txt("H E A R T H   O S", 26.0, Weight::Semibold, v.text)].align_x(Center)).center(Fill).into()
}

/// What's on the screen, with what's pressed on it told to the one log.
pub fn view(a: &App) -> E<'_> {
    hearth_ui::said::watch(whole(a))
}

fn whole(a: &App) -> E<'_> {
    let v = &a.v;
    stops::begin();
    let page = match a.at {
        At::Splash => splash(),
        At::Welcome => welcome(a),
        At::Look => look_(a),
        At::Wifi => internet(a),
        At::Drive => drive(a),
        At::Confirm => confirm(a),
        At::You => you(a),
        At::Time => time(a),
        At::Review => review(a),
        At::Install => install(a),
        At::Done => done(a),
        At::Failed => failed(a),
    };
    let mut all = stack![draw::backdrop(v, a.size), page].width(Fill).height(Fill);
    let n = match a.at { At::Wifi => Some(1), At::Drive | At::Confirm => Some(2), At::You | At::Time => Some(3), At::Review => Some(4), _ => None };
    if let Some(n) = n {
        all = all.push(top(a, n));
    }
    if a.at != At::Splash {
        all = all.push(hints(a));
    }
    if a.picker {
        stops::layer_up();
        all = all.push(picker(a));
    }
    if let Some(b) = &a.modal {
        stops::layer_up();
        all = all.push(modal(a, b));
    }
    if let Some(f) = a.osk {
        stops::layer_up();
        all = all.push(keyboard(a, f));
    }
    if v.scanlines {
        all = all.push(draw::scanlines(v.light));
    }
    if let Some((_, t)) = &a.toast {
        let c = shade(container(txt(t.clone(), 15.0, Weight::Medium, v.text)).padding([14.0, 22.0]).style(style(v.panel3, v.r * 0.75, None, Shadow::default())), v.r * 0.75, Shadow { color: alpha(Color::BLACK, 0.45), offset: Vector::new(0.0, 10.0), blur_radius: 30.0 });
        all = all.push(column![space().height(Fill), container(c).center_x(Fill), gap(1.0, 76.0)]);
    }
    stops::made();
    iced::widget::sensor(stops::hands(all)).on_show(Msg::Size).on_resize(Msg::Size).into()
}
