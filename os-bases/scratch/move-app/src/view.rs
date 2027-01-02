//! The pages (boards 100 to 104, 106), with the boards' own sizes, smaller on a smaller window.

use crate::draw::{self, Icon};
use crate::looks::{self, a as alpha, Vars};
use crate::words::{self, Line, Pic, Sign};
use crate::{now, App, At, Msg};
use iced::font::Weight;
use iced::widget::{button, column, container, row, scrollable, space, stack, text, Column, Row};
use iced::{Background, Border, Center, Color, Element, Fill, Font, Padding, Shadow, Theme};

type E<'a> = Element<'a, Msg>;

fn face(w: Weight) -> Font {
    match w {
        Weight::Normal => Font::with_name("Barlow"),
        _ => Font { weight: Weight::Semibold, ..Font::with_name("Barlow SemiBold") },
    }
}
fn txt<'a>(s: impl Into<String>, size: f32, w: Weight, c: Color) -> iced::widget::Text<'a> {
    text(s.into()).size(size).color(c).font(face(w))
}
fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}
fn boxed(bg: impl Into<Background> + Copy + 'static, r: f32, line: (Color, f32)) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(bg.into()), border: Border { color: line.0, width: line.1, radius: r.into() }, ..Default::default() }
}

pub fn scale(a: &App) -> f32 {
    (a.size.width / 1400.0).min(a.size.height / 800.0).clamp(0.74, 2.0)
}

fn pressed<'a>(a: &App, name: &'static str, r: f32, bg: Background, line: Color, inner: E<'a>) -> E<'a> {
    let seen = a.shown && now(a) == Some(name);
    let text = a.v.text;
    button(inner).padding(0).on_press(Msg::Act(name)).style(move |_, s| {
        let over = matches!(s, button::Status::Hovered | button::Status::Pressed);
        let edge = if seen { (text, 3.0) } else if over { (alpha(text, 0.5), 1.0) } else { (line, 1.0) };
        button::Style { background: Some(bg), border: Border { color: edge.0, width: edge.1, radius: r.into() }, text_color: text, shadow: Shadow::default(), ..Default::default() }
    }).into()
}
fn btn<'a>(a: &App, name: &'static str, label: &str, main: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let words = container(txt(label, 19.0 * k, Weight::Semibold, if main { v.ink } else { v.text }).wrapping(text::Wrapping::None)).center_y(52.0 * k).padding([0.0, 30.0 * k]);
    let words = if label.chars().count() < 9 { words.center_x(150.0 * k) } else { words };
    pressed(a, name, 12.0 * k, if main { draw::below(v.hot, v.btn_hi) } else { v.panel.into() }, if main { v.warm } else { v.line }, words.into())
}
fn link<'a>(a: &App, name: &'static str, label: &str) -> E<'a> {
    let k = scale(a);
    pressed(a, name, 9.0 * k, Color::TRANSPARENT.into(), Color::TRANSPARENT, container(txt(label, 19.0 * k, Weight::Semibold, a.v.warm).wrapping(text::Wrapping::None)).padding([8.0 * k, 12.0 * k]).into())
}

fn pic(p: Pic) -> Icon {
    match p {
        Pic::Drive => draw::DRIVE,
        Pic::Pc => draw::MONITOR,
        Pic::Lock => draw::LOCK,
        Pic::Set => draw::SLIDERS,
        Pic::Back => draw::LEFT,
        Pic::Down => draw::DOWN,
        Pic::Power => draw::POWER,
        Pic::Person => draw::PERSON,
        Pic::Ok => draw::CHECK,
        Pic::Web => draw::GLOBE,
    }
}
fn one<'a>(a: &App, l: &Line, right: Option<E<'a>>, on: bool) -> E<'a> {
    let (v, k) = (&a.v, scale(a));
    let mut w = Column::new().spacing(3.0 * k).push(txt(&l.title, 20.0 * k, Weight::Semibold, v.text).line_height(1.2));
    if !l.text.is_empty() {
        w = w.push(txt(&l.text, 17.0 * k, Weight::Normal, v.muted).line_height(1.25));
    }
    let mut r = Row::new().spacing(18.0 * k).align_y(Center).push(draw::icon(pic(l.pic), if on { v.accent } else { v.text }, 30.0 * k)).push(w.width(Fill));
    if let Some(s) = l.sign {
        let (i, c) = match s { Sign::Yes => (draw::CHECK, v.ok), Sign::Mind => (draw::MIND, v.warm), Sign::No => (draw::CROSS, v.danger) };
        r = r.push(draw::icon(i, c, 26.0 * k));
    }
    if let Some(e) = right {
        r = r.push(e);
    }
    container(r).padding([15.0 * k, 20.0 * k]).width(Fill).style(boxed(if on { v.soft } else { v.panel }, 14.0 * k, if on { (v.accent, 1.5) } else { (v.line, 1.0) })).into()
}
fn lines<'a>(a: &App, l: &[Line]) -> E<'a> {
    Column::with_children(l.iter().map(|l| one(a, l, None, false))).spacing(10.0 * scale(a)).into()
}

fn hexagon<'a>(a: &App, i: Icon, two: (&str, &str)) -> E<'a> {
    let c = |s: &str| looks::hex(s).unwrap_or(Color::BLACK);
    draw::hexagon(i, c(two.0), c(two.1), 210.0 * scale(a))
}
const IRON: (&str, &str) = ("#8b8390", "#48414c");
const BLUE: (&str, &str) = ("#8fb4ea", "#3f63ad");

fn page<'a>(a: &'a App, art: E<'a>, title: &str, lead: String, body: E<'a>, note: String, foot: Vec<E<'a>>) -> E<'a> {
    let (v, k): (&Vars, f32) = (&a.v, scale(a));
    let wide = a.size.width > 1000.0 * k;
    let note = if a.note.is_empty() { note } else { a.note.clone() };
    let bar: E = if wide || note.is_empty() {
        row![txt(note, 17.0 * k, Weight::Normal, v.muted).line_height(1.3).width(Fill), Row::with_children(foot).spacing(14.0 * k)].spacing(20.0 * k).align_y(Center).into()
    } else {
        column![txt(note, 17.0 * k, Weight::Normal, v.muted), container(Row::with_children(foot).spacing(14.0 * k)).align_right(Fill)].spacing(12.0 * k).into()
    };
    let v2 = *v;
    let scroll = scrollable(container(body).padding(pad(4.0, 12.0, 8.0, 0.0)).width(Fill)).height(Fill).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8.0).scroller_width(8.0))).style(move |t: &Theme, s| {
        let mut st = scrollable::default(t, s);
        st.vertical_rail.background = None;
        st.vertical_rail.scroller.background = alpha(v2.muted, 0.6).into();
        st.vertical_rail.scroller.border.radius = 4.0.into();
        st
    });
    let right = container(column![
        txt(title, 44.0 * k, Weight::Semibold, v.text).line_height(1.1),
        container(txt(lead, 21.0 * k, Weight::Normal, v.muted).line_height(1.35)).padding(pad(10.0 * k, 0.0, 14.0 * k, 0.0)),
        scroll,
        container(bar).padding(pad(14.0 * k, 12.0, 0.0, 0.0)),
    ]).padding(pad(50.0 * k, 54.0 * k - 12.0, 36.0 * k, 54.0 * k)).width(Fill).height(Fill);
    if !wide {
        return right.style(boxed(v.bg2, 0.0, (Color::TRANSPARENT, 0.0))).into();
    }
    let side = 440.0 * k;
    let left = container(stack![draw::glow(v, side, a.size.height), container(art).center(Fill)]).width(side).height(Fill).style(boxed(draw::below(v.side, v.side2), 0.0, (Color::TRANSPARENT, 0.0)));
    container(row![left, right]).width(Fill).height(Fill).style(boxed(v.bg2, 0.0, (Color::TRANSPARENT, 0.0))).into()
}

pub fn view(a: &App) -> E<'_> {
    iced::widget::mouse_area(pages(a)).on_press(Msg::Drag).into()
}

fn pages(a: &App) -> E<'_> {
    let (v, k) = (&a.v, scale(a));
    let beast = || draw::beast(330.0 * k);
    let l = |p, t: &str, s: &str| words::line(p, t, s, None);
    match a.at {
        At::Offer => page(a, beast(), "Brackhorn is here", "Hearth OS has a new name and a new system. Move this PC over when you like.".into(), lines(a, &[
            l(Pic::Drive, "Your files stay where they are", "Pictures, games, saves and settings. Nothing is copied or moved."),
            l(Pic::Back, "You can go back", "Hearth OS stays on this PC until you choose to remove it."),
            l(Pic::Down, "No USB stick needed", "It downloads here, then restarts once."),
        ]), "Checking changes nothing.".into(), vec![btn(a, "close", "Not now", false), btn(a, "check", "Check this PC", true)]),
        At::Looking => page(a, hexagon(a, draw::MONITOR, IRON), "Looking at this PC", "Its drive, its parts, and what would come along. Nothing is changed.".into(), lines(a, &[l(Pic::Lock, "Your admin password", "It’s asked for once, so the drive can be looked at.")]), String::new(), vec![]),
        At::Check => {
            let mut c = Column::new().spacing(10.0 * k);
            for x in words::check(&a.pc, &a.cards) {
                let more = (x.sign.is_none()).then(|| link(a, "more", "Read more"));
                c = c.push(one(a, &x, more, false));
            }
            let size = a.pc["offer"]["size"].as_u64().map(words::size).unwrap_or_default();
            page(a, hexagon(a, draw::MONITOR, IRON), "This PC is ready", "Checked just now. Nothing has been changed.".into(), c.into(), format!("{size}. You can keep using the PC while it downloads."), vec![btn(a, "close", "Not now", false), btn(a, "download", "Download Brackhorn", true)])
        }
        At::Stays => page(a, hexagon(a, draw::SLIDERS, IRON), "What doesn’t come along", "It all stays in Hearth OS, as it is.".into(), lines(a, &words::stays(&a.pc)), String::new(), vec![btn(a, "back", "Back", true)]),
        At::SecureBoot => {
            let can = a.pc["firmware"] == true;
            let needed: E = txt("Needed", 19.0 * k, Weight::Semibold, v.warm).into();
            let first = if can { "1. Press the button below. The PC restarts into its own settings." } else { "1. Restart the PC and open its own settings: often F2 or Delete as it starts, on a handheld volume down and power." };
            let how = container(column![
                txt("How", 20.0 * k, Weight::Semibold, v.text),
                column![
                    txt(first, 18.0 * k, Weight::Normal, v.muted).line_height(1.45),
                    row![txt("2. Find ", 18.0 * k, Weight::Normal, v.muted), txt("Secure Boot", 18.0 * k, Weight::Semibold, v.text), txt(", often under Boot or Security, and set it to Off.", 18.0 * k, Weight::Normal, v.muted).line_height(1.45)],
                    txt(format!("3. Save and leave. Hearth OS starts again{}", if can { ", and this page opens by itself." } else { ": then open this again." }), 18.0 * k, Weight::Normal, v.muted).line_height(1.45),
                ],
            ].spacing(6.0 * k)).padding([15.0 * k, 20.0 * k]).width(Fill).style(boxed(v.panel, 14.0 * k, (v.line, 1.0)));
            let mut foot = vec![btn(a, "close", "Not now", false), btn(a, "again", "Check again", !can)];
            if can {
                foot.push(btn(a, "settings", "Open the PC’s settings", true));
            }
            let rest = words::stops(&a.pc);
            page(a, hexagon(a, draw::LOCK, IRON), "One thing first", if rest.is_empty() { "Everything else on this PC is ready.".into() } else { format!("Also: {}", rest.join(" ")) },
                column![one(a, &l(Pic::Lock, "Secure Boot is on", "Brackhorn can’t start while it is. Somebody at this PC has to switch it off once."), Some(needed), true), how].spacing(10.0 * k).into(), "Hearth OS works the same with it off.".into(), foot)
        }
        At::Not => {
            let s: Vec<Line> = words::stops(&a.pc).into_iter().map(|s| words::line(Pic::Set, s, "", Some(Sign::No))).collect();
            page(a, hexagon(a, draw::WARN, IRON), "This PC isn’t ready yet", "Nothing was changed. When this is out of the way, check again.".into(), lines(a, &s), String::new(), vec![btn(a, "close", "Not now", false), btn(a, "again", "Check again", true)])
        }
        At::Getting => {
            let (done, all) = (a.progress["done"].as_u64().unwrap_or(0), a.progress["all"].as_u64().unwrap_or(0));
            let pct = if all > 0 { done as f32 * 100.0 / all as f32 } else { 0.0 };
            let size = 330.0 * k;
            let ring = stack![draw::ring(v, pct, size), container(txt(format!("{pct:.0}%"), 64.0 * k, Weight::Semibold, v.text)).center_x(size).center_y(size)];
            let lead = if all == 0 { "Starting".to_string() } else { format!("{} of {}{}", words::size(done), words::size(all), a.from.map_or(String::new(), |(n, t)| words::left(n, done, all, t.elapsed().as_secs_f32()))) };
            page(a, ring.into(), "Downloading Brackhorn", lead, lines(a, &[
                l(Pic::Ok, "Keep using the PC", "You can close this window. It goes on, and tells you when it’s ready."),
                l(Pic::Back, "Turned off or no internet?", "Open this again: it goes on from where it was."),
                l(Pic::Lock, "Checked before it’s used", "Only a file signed by Brackhorn is ever started."),
            ]), String::new(), vec![btn(a, "stop", "Stop", false), btn(a, "close", "Close", true)])
        }
        At::Ready => {
            let n = a.open.len();
            let open = match n { 0 => String::new(), 1 => format!("One program is open: {}", a.open[0]), 2..=4 => format!("{} programs are open: {}", ["Two", "Three", "Four"][n - 2], a.open.join(", ")), _ => format!("{n} programs are open") };
            page(a, beast(), "Ready to restart", "Save what’s open first. The screen shows what’s happening the whole time.".into(), lines(a, &[
                l(Pic::Power, "About 10 minutes", "The PC restarts into the setup, then into Brackhorn. Leave it plugged in."),
                l(Pic::Back, "If anything goes wrong", "The next start is Hearth OS, as it is now. It stays first until you say otherwise."),
                l(Pic::Person, "Sign in as you do now", "The same name and password"),
            ]), open, vec![btn(a, "close", "Later", false), btn(a, "restart", "Restart and set up", true)])
        }
        At::Going => page(a, beast(), "Restarting", "Everything is being made ready. The PC restarts in a moment.".into(), space().into(), String::new(), vec![]),
        At::After => {
            let Some((title, lead, l, there)) = words::after(&a.after, &a.cards) else { return page(a, beast(), "Brackhorn", String::new(), space().into(), String::new(), vec![btn(a, "close", "Close", true)]) };
            let mut c = Column::new().spacing(10.0 * k);
            for x in &l {
                let send = (x.pic == Pic::Web).then(|| link(a, "log", if a.sending { "Sending" } else { "Send" }));
                c = c.push(one(a, x, send, false));
            }
            let up = a.after["up"] == true;
            page(a, hexagon(a, draw::LEFT, BLUE), title, lead.into(), c.into(), if there { "Taking it off gives its room back.".into() } else { String::new() }, vec![btn(a, "takeoff", "Take Brackhorn off", false), btn(a, "once", if up { "Start Brackhorn" } else { "Try once more" }, true)])
        }
        At::Wrong => page(a, hexagon(a, draw::WARN, IRON), "That didn’t work", "Nothing on this PC was changed.".into(), lines(a, &[words::line(Pic::Set, "What happened", a.why.clone(), Some(Sign::No))]), String::new(), vec![btn(a, "close", "Close", false), btn(a, "again", "Try again", true)]),
    }
}
