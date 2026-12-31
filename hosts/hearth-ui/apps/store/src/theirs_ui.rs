//! What theirs.rs knows, drawn as Brackhorn Desktop's own apps are (its Settings: apps/settings/src/page.rs in that repo; boards 49 to 56): a
//! left side, one page beside it, cards with rows, round buttons, one color. Every width: the side shrinks to its icons, rows put their buttons
//! under their words, and the lists go from four side by side to one.

use crate::look::{self, bx, pad, E};
use crate::one::{self, FIND_ID};
use crate::theirs::{self, Act, Of, M};
use crate::view;
use crate::{App, Msg, Page};
use hearth_store::flathub as fh;
use hearth_ui::ui::{self, gap, t, tb, tm, ts, G};
use hearth_ui::Pal;
use iced::font::Weight;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, image, mouse_area, pick_list, row, scrollable, stack, text_input, Column, Row, Space};
use iced::{Border, Color, Length, Theme};

const FILL: Length = Length::Fill;
fn px(v: f32) -> Length { Length::Fixed(v) }
/// The left side, whole or only its icons; below this width it's only its icons.
const SIDE: f32 = 258.0;
const SMALL: f32 = 60.0;
const NARROW: f32 = 860.0;

fn bars(p: Pal) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |th, s| {
        let mut y = scrollable::default(th, s);
        for r in [&mut y.vertical_rail, &mut y.horizontal_rail] {
            r.background = None;
            r.border = iced::border::rounded(4.0);
            r.scroller.background = if matches!(s, scrollable::Status::Active { .. }) { p.panel3 } else { Pal::mix(p.panel3, p.text, 0.2) }.into();
            r.scroller.border = iced::border::rounded(4.0);
        }
        y
    }
}
fn chosen(p: &Pal) -> Color { Pal::mix(p.bg, p.accent, 0.30) }
fn chosen_ink(p: &Pal) -> Color { Pal::mix(p.accent, if p.dark { Color::WHITE } else { Color::BLACK }, 0.72) }
fn good(p: &Pal) -> Color { if p.dark { Color::from_rgb8(0x6f, 0xd4, 0x9a) } else { Color::from_rgb8(0x1c, 0x7a, 0x45) } }

// ------------------------------------------------------------------ the pieces

/// `s` cut with "…" where it no longer fits in `w`.
fn cut(s: &str, size: f32, weight: Weight, w: f32) -> String {
    let wide = |x: &str| ui::text_width(x, size, ui::weight(weight));
    if w <= 0.0 || wide(s) <= w {
        return s.to_string();
    }
    let c: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0, c.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if wide(&format!("{}…", c[..mid].iter().collect::<String>())) <= w { lo = mid } else { hi = mid - 1 }
    }
    format!("{}…", c[..lo].iter().collect::<String>().trim_end())
}

/// Its first letter a capital.
fn big(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The ring round what the keys or a controller are on. Its room is always there, so nothing moves.
fn at<'a>(a: &App, id: &str, r: f32, e: E<'a, Msg>) -> E<'a, Msg> {
    let on = (a.pad || a.one.keyed) && a.focus == id && a.dlg.is_none() && !a.menu;
    let c = a.p.text;
    let b: E<'a, Msg> = container(e).padding(2.0).style(move |_: &Theme| container::Style { border: Border { color: if on { c } else { Color::TRANSPARENT }, width: 2.0, radius: (r + 2.0).into() }, ..Default::default() }).into();
    if on { hearth_ui::follow::focused(b) } else { b }
}

/// A round button; `main`: in the desktop's color. Without a message it's grey and does nothing.
fn push<'a>(p: &Pal, label: impl Into<String>, main: bool, m: Option<Msg>) -> E<'a, Msg> {
    let p = *p;
    let on = m.is_some();
    let ink = if main { p.ink } else { p.text };
    let label: String = label.into();
    button(tm(label, 14.0, if on { ink } else { Pal::a(p.text, 0.42) }).wrapping(Wrapping::None))
        .padding(pad(8.0, 16.0, 8.0, 16.0))
        .style(move |_: &Theme, s| {
            let back = if main { p.accent } else { p.panel3 };
            let back = match s {
                button::Status::Hovered => Pal::mix(back, p.text, 0.10),
                button::Status::Pressed => Pal::mix(back, p.bg, 0.18),
                button::Status::Disabled => Pal::mix(p.bg, p.text, 0.11),
                button::Status::Active => back,
            };
            button::Style { background: Some(back.into()), text_color: ink, border: iced::border::rounded(18.0), ..Default::default() }
        })
        .on_press_maybe(m)
        .into()
}

/// One of several to pick from, as a button with a list under it.
fn choose<'a>(p: &Pal, all: Vec<String>, now: Option<String>, word: &str, m: impl Fn(String) -> Msg + 'a) -> E<'a, Msg> {
    let p = *p;
    pick_list(all, now, m)
        .placeholder(word.to_string())
        .text_size(14.0)
        .font(ui::weight(Weight::Medium))
        .padding(pad(8.0, 14.0, 8.0, 16.0))
        .style(move |th: &Theme, s| {
            let mut y = pick_list::default(th, s);
            y.background = if matches!(s, pick_list::Status::Active) { p.panel3 } else { Pal::mix(p.panel3, p.text, 0.10) }.into();
            y.text_color = p.text;
            y.placeholder_color = p.text;
            y.handle_color = p.muted;
            y.border = iced::border::rounded(18.0);
            y
        })
        .menu_style(move |th: &Theme| {
            let mut y = iced::overlay::menu::default(th);
            y.background = p.panel2.into();
            y.text_color = p.text;
            y.selected_background = chosen(&p).into();
            y.selected_text_color = chosen_ink(&p);
            y.border = Border { color: p.panel3, width: 1.0, radius: 10.0.into() };
            y
        })
        .into()
}

/// Two choices beside each other, the chosen one in the desktop's color.
fn either<'a>(p: &Pal, l: Vec<(&str, bool, Msg)>) -> E<'a, Msg> {
    let mut r = Row::new();
    for (w, on, m) in l {
        r = r.push(look::click(container(tm(w.to_string(), 14.0, if on { p.ink } else { p.text }).wrapping(Wrapping::None)).padding(pad(8.0, 15.0, 8.0, 15.0)).style(bx(if on { p.accent } else { Color::TRANSPARENT }, 18.0, None)), Some(m)));
    }
    container(r).style(bx(p.panel3, 18.0, None)).into()
}

fn switch<'a>(p: &Pal, on: bool, m: Option<Msg>) -> E<'a, Msg> {
    let k = container(Space::new()).width(px(18.0)).height(px(18.0)).style(bx(if on { p.ink } else { p.muted }, 9.0, None));
    let r: E<Msg> = if on { row![Space::new().width(FILL), k].into() } else { row![k, Space::new().width(FILL)].into() };
    look::click(container(r).padding(4.0).width(px(48.0)).height(px(26.0)).style(bx(if on { p.accent } else { p.panel3 }, 13.0, None)), m)
}

fn tag<'a>(p: &Pal, s: impl Into<String>, c: Option<Color>) -> E<'a, Msg> {
    let s: String = s.into();
    container(tm(s, 12.5, c.unwrap_or(p.muted)).wrapping(Wrapping::None)).padding(pad(2.0, 9.0, 3.0, 9.0)).style(bx(Pal::a(p.text, 0.06), 10.0, None)).into()
}

fn pills<'a>(a: &App, id: &str, l: Vec<(&str, String)>, now: &str, m: fn(String) -> M) -> E<'a, Msg> {
    let p = a.p;
    let mut r = Row::new().spacing(4.0);
    for (k, w) in l {
        let on = k == now;
        let c = container(tm(w, 14.0, if on { p.ink } else { p.text }).wrapping(Wrapping::None)).padding(pad(7.0, 15.0, 7.0, 15.0)).style(bx(if on { p.accent } else { Pal::mix(p.bg, p.text, 0.13) }, 17.0, None));
        r = r.push(at(a, &format!("{id}:{k}"), 17.0, look::click(c, Some(Msg::Th(m(k.to_string()))))));
    }
    container(r.wrap().vertical_spacing(4.0)).padding(pad(0.0, 0.0, 12.0, 0.0)).into()
}

fn card<'a>(p: &Pal, rows: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let mut c = Column::new();
    let n = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        c = c.push(r);
        if i + 1 < n {
            c = c.push(ui::hline(p.line));
        }
    }
    container(c).padding(pad(0.0, 20.0, 0.0, 20.0)).width(FILL).style(bx(p.panel, 12.0, None)).into()
}

/// The words over a card, with something at the right.
fn head<'a>(p: &Pal, s: &str, more: Option<E<'a, Msg>>) -> E<'a, Msg> {
    let mut r = row![ts(s.to_string(), 17.0, p.text).width(FILL)].align_y(iced::Center);
    if let Some(m) = more {
        r = r.push(m);
    }
    container(r).padding(pad(18.0, 0.0, 9.0, 0.0)).width(FILL).into()
}

/// The page's own title, a line under it, and what goes with the whole page at the right (under it, when it's narrow).
fn title<'a>(p: &Pal, w: f32, s: &str, sub: String, more: Vec<E<'a, Msg>>) -> E<'a, Msg> {
    let mut c = column![ts(s.to_string(), 27.0, p.text)].spacing(3.0).width(FILL);
    if !sub.is_empty() {
        c = c.push(t(sub, 14.5, p.muted));
    }
    let r = Row::with_children(more).spacing(6.0).align_y(iced::Center);
    let e: E<Msg> = if w < 620.0 { column![c, r].spacing(10.0).into() } else { row![c, r].spacing(12.0).align_y(iced::Center).into() };
    container(e).padding(pad(0.0, 0.0, 14.0, 0.0)).into()
}

/// A row with a picture, words, and what's at its right (under it, when it's narrow); `more` goes under the words.
fn line<'a>(p: &Pal, w: f32, icon: Option<E<'a, Msg>>, name: String, sub: String, from: Option<String>, end: Vec<E<'a, Msg>>, more: Option<E<'a, Msg>>) -> E<'a, Msg> {
    let mut words = column![ts(name, 15.5, p.text)].spacing(1.0).width(FILL);
    if !sub.is_empty() {
        words = words.push(t(sub, 13.5, p.muted));
    }
    if let Some(m) = more {
        words = words.push(m);
    }
    let mut r = Row::new().spacing(14.0).align_y(iced::Center);
    if let Some(i) = icon {
        r = r.push(i);
    }
    r = r.push(words);
    if let Some(f) = from {
        r = r.push(tag(p, f, None));
    }
    if end.is_empty() {
        return container(r).padding(pad(11.0, 0.0, 11.0, 0.0)).width(FILL).into();
    }
    let end_ = Row::with_children(end).spacing(4.0).align_y(iced::Center);
    let e: E<Msg> = if w < 640.0 { column![r, end_].spacing(8.0).into() } else { r.push(end_).into() };
    container(e).padding(pad(11.0, 0.0, 11.0, 0.0)).width(FILL).into()
}

/// A setting's row: its sign, its words, and what changes it.
fn set<'a>(p: &Pal, w: f32, g: Option<G>, name: &str, sub: impl Into<String>, end: E<'a, Msg>) -> E<'a, Msg> {
    let icon = g.map(|g| ui::glyph(g, p.text, 20.0, 1.6));
    let sub: String = sub.into();
    let mut words = column![tm(name.to_string(), 15.0, p.text)].spacing(1.0).width(FILL);
    if !sub.is_empty() {
        words = words.push(t(big(&sub), 13.0, p.muted));
    }
    let mut r = Row::new().spacing(14.0).align_y(iced::Center);
    if let Some(i) = icon {
        r = r.push(i);
    }
    r = r.push(words);
    let e: E<Msg> = if w < 400.0 { column![r, end].spacing(8.0).into() } else { r.push(end).into() };
    container(e).padding(pad(10.0, 0.0, 10.0, 0.0)).width(FILL).height(Length::Shrink).into()
}

const COLORS: [(u8, u8, u8); 8] = [(0x3b, 0x82, 0xf6), (0xe2, 0x60, 0x3b), (0x8b, 0x5c, 0xf6), (0x2f, 0xa8, 0x66), (0xd9, 0xa5, 0x14), (0xd6, 0x4f, 0x8c), (0x4b, 0x55, 0x63), (0x0e, 0xa5, 0xa4)];
fn letters<'a>(name: &str, size: f32) -> E<'a, Msg> {
    let (r, g, b) = COLORS[name.chars().map(|c| c as usize).sum::<usize>() % COLORS.len()];
    let l: String = name.split_whitespace().take(2).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase();
    container(tb(l, size * 0.36, Color::WHITE).wrapping(Wrapping::None)).center_x(px(size)).center_y(px(size)).style(bx(Color::from_rgb8(r, g, b), size * 0.24, None)).into()
}

fn picture<'a>(a: &App, url: &str, name: &str, size: f32) -> E<'a, Msg> {
    match a.pics.get(url) {
        Some(h) => image(h.clone()).width(px(size)).height(px(size)).into(),
        None => letters(name, size),
    }
}

fn icon<'a>(a: &App, x: Of, size: f32) -> E<'a, Msg> {
    match x {
        Of::Ours(e) => look::app_icon(e, size),
        Of::Flat(f) => picture(a, &f.icon, &f.name, size),
        Of::Hub(h) => picture(a, &h.icon, &h.name, size),
    }
}

/// The icon of something known by its key.
fn icon_of<'a>(a: &App, key: &str, name: &str, size: f32) -> E<'a, Msg> {
    match key.split_once(':') {
        Some(("h", id)) => a.entry(id).map(|e| look::app_icon(e, size)).unwrap_or_else(|| letters(name, size)),
        Some(("f", id)) => {
            let url = one::all_flat(a).into_iter().find(|x| x.id == id).map(|x| x.icon.clone()).unwrap_or_default();
            picture(a, &url, name, size)
        }
        Some(("i", s)) => {
            let url = a.one.hub.iter().find(|x| x.slug() == s).map(|x| x.icon.clone()).unwrap_or_default();
            picture(a, &url, name, size)
        }
        _ => container(ui::glyph(G::Update, Color::WHITE, size * 0.5, 1.8)).center_x(px(size)).center_y(px(size)).style(bx(a.p.accent, size * 0.24, None)).into(),
    }
}

/// How far something is: a bar, moving on its own when nobody can say.
fn far<'a>(a: &App, f: Option<f32>, w: f32) -> E<'a, Msg> {
    let p = a.p;
    match f {
        Some(f) => {
            let on = container(Space::new()).width(px(w * f.clamp(0.02, 1.0))).height(px(5.0)).style(bx(p.accent, 3.0, None));
            container(on).width(px(w)).height(px(5.0)).style(bx(p.panel3, 3.0, None)).into()
        }
        None => look::sweep(&p, a.spin, 5.0, px(w)),
    }
}

fn act_button<'a>(a: &App, x: Of) -> E<'a, Msg> {
    let p = a.p;
    match theirs::act(a, x) {
        Act::Do(w, main, m) => push(&p, w, main, m),
        Act::Word(w) => tag(&p, w, None),
        Act::Busy(f) => container(column![t(f.map(|f| format!("{:.0} %", f * 100.0)).unwrap_or_else(|| "Working".into()), 12.5, p.muted), far(a, f, 64.0)].spacing(5.0)).padding(pad(3.0, 0.0, 3.0, 0.0)).into(),
    }
}

/// How wide an app's button is, so its words get the rest.
fn act_width(a: &App, x: Of) -> f32 {
    let m = ui::weight(Weight::Medium);
    match theirs::act(a, x) {
        Act::Do(w, ..) => ui::text_width(&w, 14.0, m) + 32.0,
        Act::Word(w) => ui::text_width(&w, 12.5, m) + 18.0,
        Act::Busy(_) => 64.0,
    }
}

const CELL_GAP: f32 = 8.0;
fn columns(w: f32) -> usize {
    ((w / 300.0) as usize).clamp(1, 4)
}

/// One app in a list. The whole of it opens its page; its button does its own.
fn cell<'a>(a: &App, x: Of, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let room = w - 4.0 - 28.0 - 44.0 - 24.0 - act_width(a, x);
    let tick = x.checked();
    let name = cut(x.name(), 15.5, Weight::Semibold, room - if tick { 18.0 } else { 0.0 });
    let mut n = row![ts(name, 15.5, p.text).wrapping(Wrapping::None)].spacing(5.0).align_y(iced::Center);
    if tick {
        n = n.push(ui::glyph(G::Check, good(&p), 13.0, 2.4));
    }
    let words = column![n, t(cut(&big(x.line()), 13.0, Weight::Normal, room), 13.0, p.muted).wrapping(Wrapping::None), t(x.tag(), 12.0, Pal::a(p.muted, 0.8)).wrapping(Wrapping::None)].spacing(1.0).width(FILL).clip(true);
    let left = mouse_area(row![icon(a, x, 44.0), words].spacing(12.0).align_y(iced::Center)).on_press(x.page()).interaction(iced::mouse::Interaction::Pointer);
    let c = container(row![left, act_button(a, x)].spacing(12.0).align_y(iced::Center)).padding(pad(12.0, 14.0, 12.0, 14.0)).width(FILL).style(bx(p.panel, 10.0, None));
    at(a, &format!("app:{}", x.key()), 10.0, c.into())
}

fn grid<'a>(a: &App, v: &[Of], w: f32) -> E<'a, Msg> {
    let n = columns(w);
    a.th.cols.set(n);
    let each = (w - CELL_GAP * (n - 1) as f32) / n as f32;
    let mut c = Column::new().spacing(CELL_GAP);
    for r in v.chunks(n) {
        let mut line = Row::new().spacing(CELL_GAP);
        for x in r {
            line = line.push(container(cell(a, *x, each)).width(px(each)));
        }
        c = c.push(line);
    }
    c.into()
}

/// Nothing to show: why, and what to press.
fn none<'a>(p: &Pal, why: &str, word: &str, m: Option<Msg>) -> E<'a, Msg> {
    let mut r = row![t(why.to_string(), 14.5, p.muted).width(FILL)].align_y(iced::Center).spacing(12.0);
    if m.is_some() {
        r = r.push(push(p, word.to_string(), false, m));
    }
    card(p, vec![container(r).padding(pad(16.0, 0.0, 16.0, 0.0)).into()])
}

fn two<'a>(w: f32, l: E<'a, Msg>, r: E<'a, Msg>, a: u16, b: u16) -> E<'a, Msg> {
    if w < 760.0 { column![l, r].into() } else { row![container(l).width(Length::FillPortion(a)), container(r).width(Length::FillPortion(b))].spacing(20.0).into() }
}

fn looked(a: &App) -> String {
    if a.checking {
        return "Looking now.".into();
    }
    let at = a.seen.checked.max(a.one.last_check);
    if at <= 0 { "Not looked yet.".into() } else if a.offline() { "You're offline.".into() } else { format!("Looked {}.", view::ago_long(a, at)) }
}

// ------------------------------------------------------------------ the window

pub fn view<'a>(a: &'a App) -> E<'a, Msg> {
    let body = iced::widget::responsive(move |s| frame(a, s.width));
    ui::edges(view::overlays(a, body.into()), Msg::Resize)
}

fn frame<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let small = w < NARROW;
    a.one.find_icon.set(small);
    let edge = if w < 620.0 { 18.0 } else { 30.0 };
    let inner = (w - if small { SMALL } else { SIDE } - 2.0 * edge).max(200.0);
    let mut c = Column::new().width(FILL);
    if small && (a.one.find_open || matches!(a.page, Page::Find(_))) {
        c = c.push(container(find_box(a)).padding(pad(0.0, 0.0, 12.0, 0.0)));
    }
    if !a.note.is_empty() {
        let r = row![t(a.note.clone(), 14.5, if a.note_bad { p.danger } else { p.text }).width(FILL)].align_y(iced::Center);
        c = c.push(container(container(r).padding(pad(12.0, 18.0, 12.0, 18.0)).width(FILL).style(bx(p.panel2, 12.0, None))).padding(pad(0.0, 0.0, 12.0, 0.0)));
    }
    if let Some(f) = &a.one.local {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        c = c.push(container(card(&p, vec![line(&p, inner, None, format!("Keep {name}?"), "It's copied to your Applications folder and put in the menu. It can reach everything on this PC.".into(), None, vec![push(&p, "Not now", false, Some(Msg::One(one::M::LocalNo))), push(&p, "Keep it", true, Some(Msg::One(one::M::LocalKeep)))], None)])).padding(pad(0.0, 0.0, 12.0, 0.0)));
    }
    c = c.push(view::with_signin_strip(a, page(a, inner)));
    let page_ = scrollable(container(c).padding(pad(4.0, edge, 32.0, edge)).width(FILL)).id(iced::widget::Id::new(theirs::PAGE_ID)).width(FILL).height(FILL).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(6.0).scroller_width(6.0).margin(2.0))).style(bars(p));
    let close = button(ui::glyph(G::Close, p.text, 11.0, 1.6)).padding(pad(11.0, 14.0, 11.0, 14.0)).on_press(Msg::Close).style(move |_: &Theme, s| button::Style {
        background: matches!(s, button::Status::Hovered | button::Status::Pressed).then(|| p.panel3.into()), border: iced::border::rounded(16.0), ..Default::default()
    });
    let top = ui::drag_band(container(row![Space::new().width(FILL), close].align_y(iced::Center)).padding(pad(4.0, 6.0, 0.0, 0.0)).height(px(38.0)).width(FILL), Msg::Drag, Msg::Maximize);
    container(row![side(a, small), column![top, page_].width(FILL)]).width(FILL).height(FILL).style(bx(p.bg, 0.0, None)).into()
}

fn find_box<'a>(a: &'a App) -> E<'a, Msg> {
    let p = a.p;
    let on = matches!(a.page, Page::Find(_)) || !a.one.find.is_empty();
    let field = text_input("Find an app", &a.one.find).id(FIND_ID).on_input(|s| Msg::One(one::M::Find(s))).on_submit(Msg::One(one::M::FindGo)).size(15.0).padding(0.0).style(move |_: &Theme, _| text_input::Style {
        background: Color::TRANSPARENT.into(), border: Border::default(), icon: p.muted, placeholder: p.muted, value: p.text, selection: Pal::a(p.accent, 0.4),
    });
    container(row![ui::glyph(G::Search, p.muted, 16.0, 1.7), field].spacing(10.0).align_y(iced::Center)).padding(pad(0.0, 14.0, 0.0, 14.0)).height(px(38.0)).align_y(iced::Center).width(FILL)
        .style(bx(Pal::mix(p.bg, Color::BLACK, if p.dark { 0.18 } else { 0.05 }), 19.0, Some(if on { (p.accent, 2.0) } else { (p.line, 1.0) }))).into()
}

fn side<'a>(a: &'a App, small: bool) -> E<'a, Msg> {
    let p = a.p;
    let here = theirs::side_of(a);
    let ups = theirs::waiting(a).len();
    let mut c = Column::new();
    let item = |pg: Page, g: G, word: &str| -> E<'a, Msg> {
        let on = here.as_ref() == Some(&pg) && !matches!(a.page, Page::Find(_));
        let ink = if on { chosen_ink(&p) } else { p.text };
        let count = (pg == Page::Updates && ups > 0).then(|| container(tb(ups.to_string(), 12.0, p.ink)).padding(pad(0.0, 7.0, 1.0, 7.0)).style(bx(p.accent, 9.0, None)));
        let e: E<Msg> = if small {
            let g = container(ui::glyph(g, ink, 20.0, 1.6)).center_x(FILL).center_y(px(36.0));
            match count {
                Some(n) => stack![g, container(n).width(FILL).align_x(iced::Right)].into(),
                None => g.into(),
            }
        } else {
            let mut r = row![ui::glyph(g, ink, 20.0, 1.6), if on { ts(word.to_string(), 15.0, ink) } else { t(word.to_string(), 15.0, ink) }.width(FILL).wrapping(Wrapping::None)].spacing(13.0).align_y(iced::Center);
            if let Some(n) = count {
                r = r.push(n);
            }
            container(r).padding(pad(0.0, 12.0, 0.0, 14.0)).height(px(35.0)).align_y(iced::Center).into()
        };
        let id = theirs::side_id(&pg);
        at(a, &id, 18.0, look::click(container(e).width(FILL).style(bx(if on { chosen(&p) } else { Color::TRANSPARENT }, 18.0, None)), Some(Msg::Th(M::Side(pg)))))
    };
    let of = |s: &str| -> E<'a, Msg> { if small { container(ui::hline(p.line)).padding(pad(8.0, 8.0, 8.0, 8.0)).into() } else { container(ts(s.to_string(), 13.0, p.muted)).padding(pad(12.0, 0.0, 5.0, 16.0)).into() } };
    if small {
        c = c.push(look::click(container(ui::glyph(G::Search, if a.one.find_open { p.accent } else { p.text }, 19.0, 1.7)).center_x(FILL).center_y(px(38.0)), Some(if a.one.find_open { Msg::One(one::M::FindOpen) } else { Msg::SearchFocus })));
    } else {
        c = c.push(container(t(format!("{} Store", hearth_store::called::name()), 13.0, p.muted)).padding(pad(2.0, 0.0, 12.0, 14.0))).push(container(find_box(a)).padding(pad(0.0, 0.0, 10.0, 0.0)));
    }
    let signs = [G::Store, G::Pad, G::Palette, G::Doc, G::Globe, G::Music, G::Books, G::Columns, G::Wrench];
    for (pg, g) in theirs::side().into_iter().zip(signs) {
        let w = match &pg {
            Page::Cat(n) => n.clone(),
            _ => "Home".into(),
        };
        c = c.push(item(pg, g, &w));
    }
    c = c.push(of("Brackhorn")).push(item(Page::Apps, G::Star, "Our own apps")).push(item(Page::Tests, G::Flask, "Test versions"));
    c = c.push(of("Yours")).push(item(Page::Updates, G::Update, "Updates")).push(item(Page::Yours, G::Grid, "On this PC")).push(item(Page::Settings, G::Cog, "Store settings"));
    let list = scrollable(c.width(FILL)).height(FILL).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(3.0).scroller_width(3.0))).style(bars(p));
    ui::drag_band(container(list).padding(pad(12.0, 8.0, 10.0, 8.0)).width(px(if small { SMALL } else { SIDE })).height(FILL).style(bx(p.bg2, 0.0, None)), Msg::Drag, Msg::Maximize)
}

fn page<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    match &a.page {
        Page::Home => home(a, w),
        Page::Cat(c) => category(a, w, c),
        Page::Flatpak | Page::AppImage => category(a, w, ""),
        Page::Apps | Page::BuiltIn => our_own(a, w, true),
        Page::Tests => tests(a, w),
        Page::Updates | Page::Library | Page::System => updates(a, w),
        Page::Yours => on_this_pc(a, w),
        Page::Settings => settings(a, w),
        Page::Find(word) => find(a, w, word),
        Page::App(id) if theirs::special(a, id) => view::page_body(a),
        Page::App(_) | Page::FlatApp(_) | Page::HubApp(_) => match theirs::page_app(a) {
            Some(x) => app(a, w, x),
            None => column![back(a), none(&a.p, "It isn't in any of the lists now.", "Look again", Some(Msg::One(one::M::Load)))].spacing(12.0).into(),
        },
        Page::Work | Page::Repair(_) => column![back(a), view::page_body(a)].spacing(12.0).into(),
    }
}

fn back<'a>(a: &App) -> E<'a, Msg> {
    let p = a.p;
    let r = row![t("‹", 20.0, p.muted), t("Back", 14.5, p.muted)].spacing(8.0).align_y(iced::Center);
    row![at(a, "back", 14.0, look::click(container(r).padding(pad(4.0, 12.0, 4.0, 4.0)), Some(Msg::Back)))].into()
}

// ------------------------------------------------------------------ Home (board 49)

fn feature<'a>(a: &App, x: Of, sub: &str, w: f32, main: bool) -> E<'a, Msg> {
    let what = match x {
        Of::Ours(e) if !e.hero.is_empty() => e.hero.clone(),
        Of::Ours(e) if !e.about.is_empty() && main => e.about.split_inclusive(". ").next().unwrap_or("").trim().to_string(),
        _ => big(x.line()),
    };
    let (c1, c2) = match x {
        Of::Ours(e) => (Pal::mix(look::hex(&e.from, a.p.accent), Color::BLACK, 0.62), Pal::mix(look::hex(&e.to, Color::from_rgb8(0x2b, 0x14, 0x40)), Color::BLACK, 0.74)),
        _ => (Color::from_rgb8(0x14, 0x30, 0x4f), Color::from_rgb8(0x17, 0x1a, 0x2c)),
    };
    let soft = |k: f32| Pal::a(Color::WHITE, k);
    let mut go = Row::new().spacing(8.0).align_y(iced::Center).push(act_button(a, x));
    if main && w > 520.0 {
        go = go.push(push(&a.p, "More about it", false, Some(x.page())));
    }
    go = go.push(container(tm(x.tag(), 12.5, Color::WHITE).wrapping(Wrapping::None)).padding(pad(2.0, 9.0, 3.0, 9.0)).style(bx(soft(0.10), 10.0, None)));
    let size = if w > 460.0 { if main { 118.0 } else { 84.0 } } else { 60.0 };
    let words = column![ts(sub.to_string(), 13.0, soft(0.8)), tb(x.name().to_string(), if main { 30.0 } else { 26.0 }, Color::WHITE), container(t(what, 15.0, soft(0.88))).max_width(520.0), gap(1.0, 8.0), go].spacing(3.0).width(FILL);
    let r = row![look::click(words, Some(x.page())), icon(a, x, size)].spacing(18.0).align_y(iced::Bottom);
    let c = container(r).padding(pad(22.0, 24.0, 22.0, 26.0)).width(FILL).height(px(220.0)).align_y(iced::Bottom).clip(true).style(look::grad(110.0, c1, c2, 12.0, None));
    at(a, &format!("feature:{}", x.key()), 12.0, c.into())
}

fn home<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let mut c = Column::new();
    let tops: Vec<E<Msg>> = match theirs::features(a) {
        (Some(x), Some(y)) if w >= 760.0 => {
            let k = (w - 8.0) / 2.75;
            vec![row![container(feature(a, x, "One of ours", k * 1.75, true)).width(Length::FillPortion(175)), container(feature(a, y, "Pick of the week", k, false)).width(Length::FillPortion(100))].spacing(8.0).into()]
        }
        (x, y) => x.map(|x| (x, "One of ours")).into_iter().chain(y.map(|y| (y, "Pick of the week"))).map(|(x, s)| feature(a, x, s, w, true)).collect(),
    };
    for e in tops {
        c = c.push(e).push(gap(1.0, 8.0));
    }
    let ups = theirs::waiting(a);
    let all = at(a, "see-updates", 18.0, push(&p, if ups.len() > 2 { format!("See all {}", ups.len()) } else { "See them".into() }, false, Some(Msg::Th(M::Side(Page::Updates)))));
    c = c.push(head(&p, "Your updates", Some(all)));
    c = c.push(if ups.is_empty() {
        none(&p, &format!("Everything is up to date. {}", looked(a)), "Look again", (!a.checking).then_some(Msg::One(one::M::CheckNow)))
    } else {
        card(&p, ups.iter().take(2).map(|u| waiting_line(a, w, u, false)).collect())
    });
    c = c.push(head(&p, "Most wanted", Some(at(a, "see-more", 18.0, push(&p, "See more", false, Some(Msg::Th(M::Side(Page::Cat(String::new())))))))));
    let v = theirs::wanted(a);
    c.push(grid(a, &v, w)).into()
}

// ------------------------------------------------------------------ a category (board 50)

fn category<'a>(a: &'a App, w: f32, cat: &str) -> E<'a, Msg> {
    let p = a.p;
    let v = theirs::listed(a, cat);
    let n = theirs::how_many(a, cat);
    let sort = at(a, "sort", 18.0, choose(&p, vec![theirs::BY_WANTED.into(), theirs::BY_NAME.into()], Some(if a.th.sort == theirs::BY_NAME { theirs::BY_NAME } else { theirs::BY_WANTED }.into()), "", |s| Msg::Th(M::Sort(s))));
    let count = if n == 1 { "1 app.".to_string() } else if n >= 1000 { format!("{},{:03} apps.", n / 1000, n % 1000) } else { format!("{n} apps.") };
    let mut c = column![title(&p, w, if cat.is_empty() { "Every app" } else { cat }, format!("{count} ✓ means the makers themselves were checked."), vec![sort])];
    c = c.push(pills(a, "pill", vec![("", "All".into()), ("ours", "Made by us".into()), ("flat", "Flatpak".into()), ("image", "AppImage".into()), ("checked", "Checked makers only".into())], &a.th.pill, M::Pill));
    let busy = a.th.getting.iter().any(|k| k.starts_with(cat)) || (a.one.hub_loading && a.one.hub.is_empty());
    if v.is_empty() {
        return c.push(if busy {
            none(&p, "Looking them up…", "", None)
        } else if a.offline() || (a.one.prefs.flathub && !a.th.pages.contains_key(cat)) {
            none(&p, "Flathub couldn't be reached.", "Try again", Some(Msg::Th(M::Side(a.page.clone()))))
        } else {
            none(&p, "There are none here.", "Show all", Some(Msg::Th(M::Pill(String::new()))))
        }).into();
    }
    let most = a.th.most.max(theirs::STEP);
    c = c.push(grid(a, &v[..v.len().min(most)], w));
    if v.len() > most || (n as usize) > v.len() {
        c = c.push(container(at(a, "more", 18.0, push(&p, if busy { "Looking them up…" } else { "Show more" }, false, (!busy).then_some(Msg::Th(M::More))))).center_x(FILL).padding(pad(14.0, 0.0, 0.0, 0.0)));
    }
    c.into()
}

// ------------------------------------------------------------------ one app (board 51)

fn app<'a>(a: &'a App, w: f32, x: Of<'a>) -> E<'a, Msg> {
    let p = a.p;
    let soft = Pal::mix(p.text, p.muted, 0.35);
    let key = x.key();
    let mine = theirs::mine(a).iter().any(|m| m.key == key);
    let words = |s: String| -> E<'a, Msg> { t(s, 15.0, soft).line_height(1.5).into() };
    // its head
    let by = match x {
        Of::Ours(e) if theirs::ours(e) => "Made by us".to_string(),
        Of::Ours(e) => format!("By {}", e.author),
        Of::Flat(f) => match (f.developer.as_str(), f.verified) {
            ("", true) => "Its makers were checked by Flathub".into(),
            ("", false) => "From Flathub".into(),
            (d, true) => format!("By {d}, checked by Flathub"),
            (d, false) => format!("By {d}. Flathub hasn't checked that it's really them."),
        },
        Of::Hub(h) => h.authors.first().map(|m| format!("By {m}")).unwrap_or_else(|| "From AppImageHub".into()),
    };
    let mb = |n: u64| if n >= 1_000_000_000 { format!("{:.1} GB", n as f64 / 1e9) } else { hearth_store::mb(n, false) };
    let mut tags: Vec<String> = Vec::new();
    match x {
        Of::Ours(e) => {
            let st = a.state(e);
            let rel = a.seen.rel_of(e);
            tags.push(if e.test { "TEST".into() } else if view::whole_pc(e) { "For everyone on this PC".into() } else { x.tag() });
            let v = a.part_version(e);
            let v = a.inst.get(&e.id).map(|i| i.version.clone()).or(rel.as_ref().map(|r| r.version.clone())).or(e.part.as_ref().map(|p| p.version.clone())).unwrap_or(v);
            if !v.is_empty() {
                tags.push(format!("Version {}", hearth_store::short_version(&v)));
            }
            let size = rel.map(|r| r.size).or(e.part.as_ref().map(|p| p.size)).unwrap_or(0);
            if size > 0 && matches!(st, crate::State::Get(_)) {
                tags.push(format!("{} to download", mb(size)));
            }
            if e.self_updates {
                tags.push("Updates itself".into());
            }
            if e.private {
                tags.push("Only on your devices".into());
            }
        }
        Of::Flat(f) => {
            tags.push("Flatpak".into());
            if f.free { tags.push("Free and open source".into()) } else if !f.license.is_empty() { tags.push(f.license.clone()) }
            if f.categories.iter().any(|c| c == "Game") {
                tags.push("Works with a controller".into());
            }
            if let Some(d) = a.one.flat_details.get(&f.id).filter(|d| d.download_size > 0) {
                tags.push(if d.installed_size > 0 { format!("{} to download, {} here", mb(d.download_size), mb(d.installed_size)) } else { format!("{} to download", mb(d.download_size)) });
            }
        }
        Of::Hub(h) => {
            tags.push("AppImage".into());
            if !h.license.is_empty() {
                tags.push(h.license.clone());
            }
            if let Some(k) = a.one.hub_new.get(&h.slug()).and_then(|k| k.as_ref()) {
                tags.push(format!("Version {}", k.version));
                if k.size > 0 {
                    tags.push(format!("{} to download", mb(k.size)));
                }
            }
        }
    }
    let mut name = row![ts(x.name().to_string(), 28.0, p.text)].spacing(8.0).align_y(iced::Center);
    if x.checked() {
        name = name.push(ui::glyph(G::Check, good(&p), 17.0, 2.4));
    }
    let tags = Row::with_children(tags.into_iter().map(|s| tag(&p, s, None)).collect::<Vec<_>>()).spacing(7.0).wrap().vertical_spacing(5.0);
    let who = row![icon(a, x, 92.0), column![name, t(by, 14.5, p.muted), gap(1.0, 4.0), tags].spacing(2.0).width(FILL)].spacing(20.0).align_y(iced::Center).width(FILL);
    let mut go: Vec<E<Msg>> = Vec::new();
    if let Of::Flat(f) = x {
        if !a.one.flat_have.iter().any(|h| h.id == f.id) {
            let now = if a.one.scope == Some(fh::Scope::Everyone) { theirs::FOR_ALL } else { theirs::FOR_ME };
            go.push(at(a, "scope", 18.0, choose(&p, vec![theirs::FOR_ME.into(), theirs::FOR_ALL.into()], Some(now.into()), "", |s| Msg::Th(M::Scope(s)))));
        }
    }
    if mine {
        go.push(more_button(a, &key));
        go.push(at(a, &format!("rm:{key}"), 18.0, push(&p, "Remove", false, theirs::remove(a, &key))));
    }
    go.push(at(a, &format!("act:{key}"), 18.0, act_button(a, x)));
    let go = Row::with_children(go).spacing(4.0).align_y(iced::Center);
    let top: E<Msg> = if w < 780.0 { column![who, go].spacing(14.0).into() } else { row![who, go].spacing(14.0).align_y(iced::Center).into() };
    let mut c = column![back(a), gap(1.0, 6.0), top].width(FILL);
    if let Some(m) = more_row(a, &key, false).filter(|_| mine) {
        c = c.push(m);
    }
    if let Some(r) = theirs::running(a).into_iter().find(|r| r.key == key) {
        c = c.push(gap(1.0, 14.0)).push(card(&p, vec![running_line(a, w, &r)]));
    }
    // what went wrong the last time, and trying again
    let (k, id) = key.split_once(':').unwrap_or(("", ""));
    let work = if k == "f" { format!("flat:{id}") } else { format!("hub:{id}") };
    if let Some(Err(e)) = a.one.done.get(&work).filter(|_| k != "h") {
        let again = if k == "f" { Msg::One(one::M::FlatGet(id.into())) } else { Msg::Th(M::HubGet(id.into())) };
        c = c.push(gap(1.0, 14.0)).push(none(&p, e, "Try again", Some(again)));
    }
    if let Of::Hub(h) = x {
        if a.one.ask.as_deref() == Some(h.slug().as_str()) {
            c = c.push(gap(1.0, 14.0)).push(card(&p, vec![line(&p, w, None, "Get it unchecked?".into(), "Its makers didn't publish a checksum, so nobody can tell whether the file is really what they made.".into(), None, vec![push(&p, "Not now", false, Some(Msg::Back)), at(a, "anyway", 18.0, push(&p, "Get it anyway", true, Some(Msg::One(one::M::HubGetAnyway(h.slug())))))], None)]));
        }
    }
    if matches!(x, Of::Flat(f) if a.one.flat_unknown && !a.one.flat_have.iter().any(|h| h.id == f.id)) {
        c = c.push(gap(1.0, 14.0)).push(none(&p, one::FLAT_UNKNOWN, "Look again", Some(Msg::One(one::M::CheckNow))));
    }
    let shots = match x {
        Of::Ours(e) => e.pictures.clone(),
        Of::Flat(f) => a.one.flat_details.get(&f.id).map(|d| d.screenshots.clone()).unwrap_or_default(),
        Of::Hub(h) => h.screenshots.clone(),
    };
    let n = if w < 620.0 { 1 } else if w < 900.0 { 2 } else { 3 };
    if let Some(s) = crate::w11::pictures(a, &shots, n, 190.0 / 0.64, 10.0 / 0.64) {
        c = c.push(gap(1.0, 18.0)).push(s);
    }
    // the left half: about it, what's new, the other way it comes
    let about = match x {
        Of::Ours(e) => if e.about.is_empty() { e.card.clone() } else { e.about.clone() },
        Of::Flat(f) => a.one.flat_details.get(&f.id).map(|d| d.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| f.summary.clone()),
        Of::Hub(h) => h.summary.clone(),
    };
    let mut l = column![head(&p, "About it", None), words(if about.is_empty() { "Its makers haven't written anything about it.".into() } else { about })];
    let news = theirs::news(a, &key);
    if !news.is_empty() {
        let when = match x {
            Of::Flat(f) => a.one.flat_details.get(&f.id).map(|d| d.released as i64).filter(|r| *r > 0).map(|r| days_ago(a.now, r)).unwrap_or_default(),
            _ => String::new(),
        };
        l = l.push(head(&p, &if when.is_empty() { "What’s new".to_string() } else { format!("What’s new, {when}") }, None)).push(words(news.join("\n")));
    }
    if let Of::Ours(e) = x {
        let missing = e.part.as_ref().map(|p| p.missing.clone()).unwrap_or_default();
        if e.test && !missing.is_empty() {
            l = l.push(head(&p, "Not in it yet", None)).push(words(missing.join("\n")));
        }
    }
    if let Some(o) = theirs::other_way(a, x) {
        let sub = match o {
            Of::Hub(h) => format!("{}It can reach everything on this PC.", a.one.hub_new.get(&h.slug()).and_then(|k| k.as_ref()).filter(|k| k.size > 0).map(|k| format!("{}. ", mb(k.size))).unwrap_or_default()),
            _ => "It only reaches what you allow.".into(),
        };
        l = l.push(head(&p, "Other ways to get it", None)).push(card(&p, vec![line(&p, if w < 900.0 { w / 2.0 } else { w }, Some(icon(a, o, 38.0)), o.name().to_string(), sub, Some(o.tag()), vec![at(a, "other", 18.0, push(&p, "See it", false, Some(o.page())))], None)]));
    }
    // the right half: what it can reach, and what there's to know
    let half = if w < 760.0 { w } else { w * 0.42 };
    let mut r = Column::new();
    match x {
        Of::Flat(f) => {
            let have = a.one.flat_have.iter().any(|h| h.id == f.id);
            let change = have.then(|| at(a, "reach", 18.0, push(&p, if a.one.reach_edit { "Done" } else { "Change" }, false, Some(Msg::One(one::M::ReachEdit)))));
            r = r.push(head(&p, "What it can reach", change));
            let off = a.one.flat_off.get(&f.id).cloned().unwrap_or_default();
            let rows: Vec<E<Msg>> = a.one.flat_reach.get(&f.id).map(|v| v.iter().map(|x| {
                let yes = x.allowed && !off.contains(&x.off);
                let end = if a.one.reach_edit && have && !x.off.is_empty() {
                    switch(&p, yes, Some(Msg::One(one::M::Reach(f.id.clone(), x.off.clone(), !yes))))
                } else if yes && x.what == "Sound and microphone" {
                    tag(&p, "Asks first", None)
                } else if yes {
                    tag(&p, "Allowed", Some(good(&p)))
                } else {
                    tag(&p, "No", None)
                };
                set(&p, half, Some(one::reach_glyph(x.what)), x.what, x.why.clone(), end)
            }).collect()).unwrap_or_default();
            r = r.push(if rows.is_empty() { none(&p, if a.one.flat_reach.contains_key(&f.id) { "Flathub doesn't say. It's kept apart from the rest of the PC." } else { "Looking it up…" }, "", None) } else { card(&p, rows) });
            if !have {
                r = r.push(container(t("Once it's here you can change it.", 13.0, p.muted)).padding(pad(8.0, 0.0, 0.0, 2.0)));
            }
        }
        Of::Hub(h) => {
            let sums = a.one.hub_new.get(&h.slug()).and_then(|k| k.as_ref()).map(|k| !k.sums_url.is_empty());
            r = r.push(head(&p, "What it can reach", None)).push(card(&p, vec![
                set(&p, half, Some(G::Warn), "Everything you can", "An AppImage isn't kept apart from the rest", tag(&p, "Everything", None)),
                set(&p, half, Some(G::Shield), "Checked before it's kept", "Against the checksum its makers published", match sums { Some(true) => tag(&p, "Yes", Some(good(&p))), Some(false) => tag(&p, "They have none", None), None => tag(&p, "Not known yet", None) }),
            ]));
        }
        Of::Ours(e) => {
            r = r.push(head(&p, "What it can reach", None)).push(card(&p, vec![
                set(&p, half, Some(G::Warn), "Everything you can", "It isn't kept apart from the rest", tag(&p, "Everything", None)),
                set(&p, half, Some(G::Shield), "Checked before it's kept", if e.part.is_some() || e.pin.is_some() { "Against our own signed list" } else { "Against its release's checksums" }, tag(&p, "Yes", Some(good(&p)))),
            ]));
        }
    }
    r = r.push(head(&p, "Good to know", None)).push(card(&p, facts(a, half, x)));
    c = c.push(two(w, l.into(), r.into(), 125, 100));
    c.into()
}

fn facts<'a>(a: &App, w: f32, x: Of) -> Vec<E<'a, Msg>> {
    let p = a.p;
    let v = |s: String| -> E<'a, Msg> { container(t(if s.is_empty() { "Not known".into() } else { s }, 14.0, p.muted)).max_width(w * 0.55).into() };
    let mut l = Vec::new();
    match x {
        Of::Ours(e) => {
            l.push(set(&p, w, None, "How it's kept", "", v(if e.kind == hearth_store::catalog::Kind::BuiltIn { "Part of the system".into() } else { view::installs_as(e).into() })));
            l.push(set(&p, w, None, "It asks for", "", v(view::asks(e).split(',').next().unwrap_or("").to_string())));
            l.push(set(&p, w, None, "Its updates", "", v(if e.self_updates { "It gets them itself".into() } else { "Under Updates, here".into() })));
            if let Some(r) = a.seen.rel_of(e).filter(|r| !r.date.is_empty()) {
                l.push(set(&p, w, None, "This version", "", v(view::released(&r.date))));
            }
            if let Some(h) = a.have_of(e).filter(|h| h.gave_up() || h.failed_now) {
                l.push(set(&p, w, Some(G::Warn), &format!("{} didn't start", h.version), "The one before is used", push(&p, "Try it again", false, Some(Msg::PartRetry(e.id.clone())))));
            }
            if !e.cant.is_empty() {
                l.push(container(t(e.cant.clone(), 14.0, p.muted)).padding(pad(12.0, 0.0, 12.0, 0.0)).into());
            }
        }
        Of::Flat(f) => {
            let d = a.one.flat_details.get(&f.id);
            l.push(set(&p, w, None, "Version", "", v(d.map(|d| d.version.clone()).unwrap_or_default())));
            l.push(set(&p, w, None, "License", "", v(f.license.clone())));
            l.push(set(&p, w, None, "On Flathub", "", v(f.id.clone())));
            if a.one.prefs.flathub_test && !a.one.flat_have.iter().any(|h| h.id == f.id) {
                l.push(set(&p, w, None, "Test version", "May change from week to week", push(&p, "Get that one", false, Some(Msg::One(one::M::FlatGetTest(f.id.clone()))))));
            }
            if let Some(d) = d.filter(|d| d.homepage.starts_with("https://")) {
                l.push(set(&p, w, None, "Its website", "", push(&p, "Open", false, Some(Msg::One(one::M::OpenUrl(d.homepage.clone()))))));
            }
        }
        Of::Hub(h) => {
            let k = a.one.hub_new.get(&h.slug()).and_then(|k| k.as_ref());
            l.push(set(&p, w, None, "It goes in", "", v(hearth_store::paths::tilde(&hearth_store::appimagehub::folder()))));
            l.push(set(&p, w, None, "Its updates", "", v(if h.github.is_empty() { "From its website".into() } else { "Under Updates, here".into() })));
            if let Some(g) = a.one.game_mode.get(&h.slug()) {
                l.push(set(&p, w, None, "Game Mode", "", v(g.clone())));
            }
            if let Some(tv) = k.and_then(|k| k.test.as_ref()) {
                l.push(set(&p, w, None, "Test version", tv.version.clone(), push(&p, "Get that one", false, Some(Msg::One(one::M::HubGetTest(h.slug()))))));
            }
            if !h.github.is_empty() {
                l.push(set(&p, w, None, "Its page", "", push(&p, "Open", false, Some(Msg::One(one::M::OpenUrl(format!("https://github.com/{}/releases", h.github)))))));
            }
        }
    }
    l
}

/// "today", "yesterday", "five days ago", "three months ago".
fn days_ago(now: i64, at: i64) -> String {
    const W: [&str; 13] = ["", "a", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let d = ((now - at).max(0) / 86_400) as usize;
    let say = |n: usize, one: &str, many: &str| if n == 1 { one.to_string() } else if n < W.len() { format!("{} {many} ago", W[n]) } else { format!("{n} {many} ago") };
    match d {
        0 => "today".into(),
        1 => "yesterday".into(),
        d if d < 14 => say(d, "", "days"),
        d if d < 60 => say(d / 7, "a week ago", "weeks"),
        d if d < 730 => say(d / 30, "a month ago", "months"),
        d => say(d / 365, "a year ago", "years"),
    }
}

/// "More", and what it opens under its row.
fn more_button<'a>(a: &App, key: &str) -> E<'a, Msg> {
    let k = format!("more:{key}");
    let open = a.th.news.contains(&k);
    at(a, &k, 18.0, push(&a.p, if open { "Less ▴" } else { "More ▾" }, false, Some(Msg::Th(M::News(k.clone())))))
}
fn more_row<'a>(a: &App, key: &str, page: bool) -> Option<E<'a, Msg>> {
    a.th.news.contains(&format!("more:{key}")).then(|| {
        let r = Row::with_children(theirs::more(a, key, page).into_iter().map(|(id, w, m)| at(a, &id, 18.0, push(&a.p, w, false, Some(m)))).collect::<Vec<_>>()).spacing(4.0).wrap().vertical_spacing(4.0);
        container(r).padding(pad(8.0, 0.0, 2.0, 0.0)).into()
    })
}

// ------------------------------------------------------------------ searching (board 52)

fn find<'a>(a: &'a App, w: f32, word: &str) -> E<'a, Msg> {
    let p = a.p;
    let all = theirs::found(a, word);
    let n = |f: &str| all.iter().filter(|x| kind(**x, f)).count();
    let v: Vec<Of> = all.iter().copied().filter(|x| kind(*x, &a.th.find_pill)).collect();
    let mut c = column![title(&p, w, word, format!("{} in every place we look", if all.len() == 1 { "1 app,".into() } else { format!("{} apps,", all.len()) }), vec![])];
    c = c.push(pills(a, "find", vec![("", format!("All {}", all.len())), ("ours", format!("Made by us {}", n("ours"))), ("flat", format!("Flatpak {}", n("flat"))), ("image", format!("AppImage {}", n("image")))], &a.th.find_pill, M::FindPill));
    match v.first() {
        None => c = c.push(none(&p, if a.offline() { "You're offline, so only what's already known was looked through." } else { "Nothing is called that. Try fewer letters, or another word." }, "", None)),
        Some(b) => {
            let other = theirs::other_way(a, *b);
            let why = match (*b, other) {
                (Of::Flat(_), Some(_)) => " The Flatpak is picked because it only reaches what you allow.",
                _ => "",
            };
            let mut go = Vec::new();
            if let Some(o) = other {
                go.push(push(&p, if matches!(o, Of::Hub(_)) { "AppImage instead" } else { "Flatpak instead" }, false, Some(o.page())));
            }
            go.push(at(a, &format!("feature:{}", b.key()), 18.0, act_button(a, *b)));
            let mut name = row![ts(b.name().to_string(), 21.0, p.text)].spacing(7.0).align_y(iced::Center);
            if b.checked() {
                name = name.push(ui::glyph(G::Check, good(&p), 15.0, 2.4));
            }
            let words = column![t("Best match", 13.0, p.muted), name, t(format!("{}.{why}", b.line().trim_end_matches('.')), 14.5, p.muted)].spacing(1.0).width(FILL);
            let left = row![icon(a, *b, 72.0), look::click(words, Some(b.page()))].spacing(18.0).align_y(iced::Center).width(FILL);
            let go = Row::with_children(go).spacing(4.0).align_y(iced::Center);
            let e: E<Msg> = if w < 700.0 { column![left, go].spacing(12.0).into() } else { row![left, go].spacing(18.0).align_y(iced::Center).into() };
            c = c.push(container(e).padding(pad(20.0, 22.0, 20.0, 22.0)).width(FILL).style(bx(p.panel, 12.0, None)));
            if v.len() > 1 {
                c = c.push(head(&p, "Also found", None)).push(grid(a, &v[1..], w));
            }
        }
    }
    c = c.push(head(&p, "Not what you meant?", None));
    c.push(card(&p, vec![set(&p, w, Some(G::Folder), "Have a file or a link instead?", ".AppImage and .flatpakref files open here, and so do links to an app on Flathub or AppImageHub: put them in the box where you search", at(a, "pick-file", 18.0, push(&p, "Pick a file", false, Some(Msg::Th(M::PickFile)))))])).into()
}

fn kind(x: Of, pill: &str) -> bool {
    match pill {
        "ours" => matches!(x, Of::Ours(_)),
        "flat" => matches!(x, Of::Flat(_)),
        "image" => matches!(x, Of::Hub(_)),
        _ => true,
    }
}

// ------------------------------------------------------------------ updates (board 53)

fn running_line<'a>(a: &App, w: f32, r: &theirs::Running) -> E<'a, Msg> {
    let p = a.p;
    let mut end = Vec::new();
    if let Some(m) = &r.pause {
        end.push(at(a, &format!("pause:{}", r.key), 18.0, push(&p, "Pause", false, Some(m.clone()))));
    }
    if let Some(m) = &r.stop {
        end.push(at(a, &format!("stop:{}", r.key), 18.0, push(&p, "Stop", false, Some(m.clone()))));
    }
    let bar = container(far(a, r.far, (w * 0.4).clamp(140.0, 420.0))).padding(pad(6.0, 0.0, 2.0, 0.0));
    let from = match r.key.split_once(':') {
        Some(("f", _)) => "Flatpak".to_string(),
        Some(("i", _)) => "AppImage".into(),
        Some(("h", id)) => a.entry(id).map(|e| Of::Ours(e).tag()).unwrap_or_default(),
        _ => "The system".into(),
    };
    line(&p, w, Some(icon_of(a, &r.key, &r.name, 38.0)), r.name.clone(), r.what.clone(), Some(from), end, Some(bar.into()))
}

fn waiting_line<'a>(a: &App, w: f32, u: &theirs::Waiting, news: bool) -> E<'a, Msg> {
    let p = a.p;
    let mut end = Vec::new();
    let open = a.th.news.contains(&u.key);
    if news && u.news {
        end.push(at(a, &format!("news:{}", u.key), 18.0, push(&p, if open { "Close" } else { "What’s new" }, false, Some(Msg::Th(M::News(u.key.clone()))))));
    }
    end.push(at(a, &format!("up:{}", u.key), 18.0, push(&p, u.word, true, u.go.clone())));
    let more = (news && open).then(|| {
        let l = theirs::news(a, &u.key);
        let known = !u.key.starts_with("f:") || a.one.flat_details.contains_key(&u.key[2..]);
        let l = if !l.is_empty() { l } else if known { vec!["Its makers didn't write what changed.".to_string()] } else { vec!["Looking it up…".to_string()] };
        container(column(l.into_iter().map(|x| t(x, 14.0, Pal::mix(p.text, p.muted, 0.35)).into())).spacing(4.0)).padding(pad(8.0, 0.0, 4.0, 0.0)).into()
    });
    line(&p, w, Some(icon_of(a, &u.key, &u.name, 38.0)), u.name.clone(), u.sub.clone(), Some(u.tag.clone()), end, more)
}

fn updates<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let run = theirs::running(a);
    let wait = theirs::waiting(a);
    let restart = wait.iter().filter(|u| u.restart).count();
    let n = wait.len();
    let sub = match n {
        0 if run.is_empty() => format!("Everything is up to date. {}", looked(a)),
        0 => looked(a),
        _ => format!("{} {} {}", if n == 1 { "1 is ready.".to_string() } else { format!("{n} are ready.") }, match restart { 0 => "None needs a restart.".to_string(), 1 => "One needs a restart.".into(), r => format!("{r} need a restart.") }, looked(a)),
    };
    let mut c = column![title(&p, w, "Updates", sub, vec![
        at(a, "look-again", 18.0, push(&p, if a.checking { "Looking…" } else { "Look again" }, false, (!a.checking).then_some(Msg::One(one::M::CheckNow)))),
        at(a, "update-all", 18.0, push(&p, "Update all", true, (n > 0).then_some(Msg::One(one::M::UpdateEverything)))),
    ])];
    if !run.is_empty() {
        c = c.push(card(&p, run.iter().map(|r| running_line(a, w, r)).collect()));
    }
    let mut stopped: Vec<E<Msg>> = Vec::new();
    if let Some(j) = a.job.as_ref().filter(|j| !j.error.is_empty()) {
        let name = a.entry(&j.id).map(|e| e.name.clone()).unwrap_or_default();
        stopped.push(line(&p, w, Some(icon_of(a, &format!("h:{}", j.id), &name, 38.0)), name, j.error.clone(), None, vec![push(&p, "Try again", true, Some(Msg::Start(j.id.clone(), j.kind)))], None));
    }
    for (k, e) in a.one.done.iter().filter_map(|(k, r)| r.as_ref().err().map(|e| (k, e))).filter(|(k, _)| k.starts_with("flat-up:") || k.starts_with("hub:")) {
        let id = k.split(':').nth(1).unwrap_or("").to_string();
        let (key, name, again) = if k.starts_with("hub:") {
            (format!("i:{id}"), theirs::hub_name(a, &id), Msg::Th(M::HubGet(id.clone())))
        } else if fh::valid_id(&id) {
            (format!("f:{id}"), one::flat_name(a, &id), Msg::One(one::M::FlatUpdate(Some(id.clone()))))
        } else {
            ("f:all".into(), "Your Flatpaks".into(), Msg::One(one::M::FlatUpdate(None)))
        };
        stopped.push(line(&p, w, Some(icon_of(a, &key, &name, 38.0)), name, e.clone(), None, vec![push(&p, "Try again", true, Some(again))], None));
    }
    for e in a.cat.apps.iter().filter(|e| !e.test && a.have_of(e).is_some_and(|h| h.gave_up())) {
        stopped.push(line(&p, w, Some(look::app_icon(e, 38.0)), e.short.clone(), "The newest one didn't start twice, so the one before is used.".into(), None, vec![push(&p, "Keep that", false, Some(Msg::PartRemove(e.id.clone()))), push(&p, "Try it again", true, Some(Msg::PartRetry(e.id.clone())))], None));
    }
    if !stopped.is_empty() {
        c = c.push(head(&p, "Didn’t work", None)).push(card(&p, stopped));
    }
    let mut rows: Vec<E<Msg>> = Vec::new();
    if a.one.flat_unknown {
        rows.push(line(&p, w, Some(letters("Flatpak", 38.0)), "Flatpaks".into(), one::FLAT_UNKNOWN.into(), None, vec![push(&p, "Look again", false, Some(Msg::One(one::M::CheckNow)))], None));
    }
    if let Some((what, why)) = fh::held_words(&a.one.flat_held) {
        rows.push(line(&p, w, Some(letters("Flatpak", 38.0)), what, why.into(), None, vec![at(a, "held", 18.0, push(&p, "Choose", false, Some(Msg::OpenHearthUpdates)))], None));
    }
    rows.extend(wait.iter().map(|u| waiting_line(a, w, u, true)));
    if !rows.is_empty() {
        c = c.push(head(&p, "Waiting", None)).push(card(&p, rows));
    }
    let done: Vec<E<Msg>> = a.th.look.lately.iter().take(5).map(|d| {
        let mut end = Vec::new();
        if a.th.look.before.contains_key(&d.key) {
            end.push(at(a, &format!("back:{}", d.key), 18.0, push(&p, "Put the one before back", false, Some(Msg::Th(M::PutBack(d.key.clone()))))));
        }
        let from = match d.key.split_once(':') {
            Some(("f", _)) => "Flatpak".to_string(),
            Some(("i", _)) => "AppImage".into(),
            Some((_, id)) => a.entry(id).map(|e| Of::Ours(e).tag()).unwrap_or_else(|| "Made by us".into()),
            None => String::new(),
        };
        line(&p, w, Some(icon_of(a, &d.key, &d.name, 38.0)), d.name.clone(), when(d.at), Some(from), end, None)
    }).collect();
    if !done.is_empty() {
        c = c.push(head(&p, "Done lately", None)).push(card(&p, done));
    }
    c.into()
}

/// "Today, 5:10 PM", "Dec 28, 5:10 PM".
fn when(at: i64) -> String {
    let s = view::day_time_pub(at).replacen(" at ", ", ", 1);
    big(&s)
}

// ------------------------------------------------------------------ on this PC (board 54)

fn size_of(b: f64) -> String {
    if b <= 0.0 { String::new() } else if b >= 1e9 { format!("{:.1} GB", b / 1e9) } else { format!("{} MB", (b / 1e6).round().max(1.0)) }
}

fn on_this_pc<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let all = theirs::mine(a);
    let sum = |f: theirs::From| all.iter().filter(|m| m.from == f).map(|m| m.bytes).sum::<f64>();
    let shared: f64 = a.th.look.shared.iter().map(|(_, s)| one::parse_size(s)).sum();
    let total = all.iter().map(|m| m.bytes).sum::<f64>() + shared;
    let now = if a.th.mine_sort.is_empty() { theirs::BIGGEST } else { &a.th.mine_sort };
    let sort = at(a, "mine-sort", 18.0, choose(&p, vec![theirs::BIGGEST.into(), theirs::BY_NAME.into(), theirs::LATEST.into()], Some(now.to_string()), "", |s| Msg::Th(M::MineSort(s))));
    let mut c = column![title(&p, w, "On this PC", format!("{}{}", if all.len() == 1 { "1 app".into() } else { format!("{} apps", all.len()) }, if total > 0.0 { format!(", {}", size_of(total)) } else { String::new() }), vec![sort])];
    let n = |k: &str| all.iter().filter(|m| theirs::mine_pill(m, k)).count();
    c = c.push(pills(a, "mine", vec![("", format!("All {}", all.len())), ("ours", format!("Made by us {}", n("ours"))), ("flat", format!("Flatpak {}", n("flat"))), ("image", format!("AppImage {}", n("image"))), ("others", format!("Others {}", n("others")))], &a.th.mine_pill, M::MinePill));
    let rows: Vec<E<Msg>> = all.iter().filter(|m| theirs::mine_pill(m, &a.th.mine_pill)).map(|m| {
        let used = if m.used > 0 { format!("Used {}.", days_ago(a.now, m.used)) } else { String::new() };
        let size = size_of(m.bytes);
        let sub: Vec<String> = [if size.is_empty() { size } else { format!("{size}.") }, if m.wrong.is_empty() { used } else { m.wrong.to_string() }].into_iter().filter(|s| !s.is_empty()).collect();
        let main = if m.wrong.is_empty() { push(&p, "Open", false, theirs::open(a, &m.key)) } else { push(&p, "Mend it", true, Some(Msg::Th(M::Mend(m.key.clone())))) };
        let pic = if m.key.starts_with("h:") { icon_of(a, &m.key, &m.name, 38.0) } else { picture(a, &m.icon, &m.name, 38.0) };
        line(&p, w, Some(pic), m.name.clone(), sub.join(" "), Some(m.tag.clone()), vec![at(a, &format!("open:{}", m.key), 18.0, main), more_button(a, &m.key), at(a, &format!("rm:{}", m.key), 18.0, push(&p, "Remove", false, theirs::remove(a, &m.key)))], more_row(a, &m.key, true))
    }).collect();
    c = c.push(if rows.is_empty() { none(&p, "None of these yet.", "Find some", Some(Msg::Th(M::Side(Page::Home)))) } else { card(&p, rows) });
    // room, and mending
    let parts = [(p.accent, sum(theirs::From::Ours) + sum(theirs::From::Other)), (Color::from_rgb8(0x3b, 0x82, 0xf6), sum(theirs::From::Flat)), (Color::from_rgb8(0x2f, 0xa8, 0x66), sum(theirs::From::Image)), (p.panel3, shared)];
    let mut bar = Row::new().spacing(3.0);
    for (col, b) in parts.iter().filter(|(_, b)| *b > 0.0) {
        bar = bar.push(container(Space::new()).width(Length::FillPortion(((b / total.max(1.0)) * 1000.0).round().max(4.0) as u16)).height(px(12.0)).style(bx(*col, 5.0, None)));
    }
    if total <= 0.0 {
        bar = bar.push(container(Space::new()).width(FILL).height(px(12.0)).style(bx(p.panel3, 5.0, None)));
    }
    let words: Vec<String> = [("Ours and others", parts[0].1), ("Flatpak", parts[1].1), ("AppImage", parts[2].1), ("shared parts", shared)].into_iter().filter(|(_, b)| *b > 0.0).map(|(n, b)| format!("{n} {}", size_of(b))).collect();
    let free: f64 = a.th.look.unused.iter().filter_map(|u| a.th.look.shared.iter().find(|(i, _)| i == u)).map(|(_, s)| one::parse_size(s)).sum();
    let k = a.th.look.unused.len();
    let half = if w < 760.0 { w } else { w / 2.0 };
    let clear = if k == 0 { set(&p, half, None, "No shared parts are left over", "Flatpaks use them together", tag(&p, "✓", Some(good(&p)))) } else {
        set(&p, half, None, &format!("{} no app uses", if k == 1 { "1 shared part".into() } else { format!("{k} shared parts") }), size_of(free), at(a, "clear", 18.0, push(&p, "Clear them out", false, (!a.one.work.contains_key("unused:user")).then_some(Msg::One(one::M::Unused)))))
    };
    let room = column![head(&p, "Room", None), card(&p, vec![container(column![bar, t(if words.is_empty() { "Nothing here takes any room yet.".into() } else { words.join(", ") }, 13.5, p.muted)].spacing(10.0)).padding(pad(18.0, 0.0, 16.0, 0.0)).into(), clear])];
    let names: Vec<(String, String)> = all.iter().map(|m| (m.key.clone(), m.name.clone())).collect();
    let olds = theirs::can_go_back(a);
    let pick = |l: Vec<(String, String)>, m: fn(String) -> M| -> E<'a, Msg> {
        let words: Vec<String> = l.iter().map(|(_, n)| n.clone()).collect();
        choose(&p, words, None, "Pick one", move |w| l.iter().find(|(_, n)| *n == w).map(|(k, _)| Msg::Th(m(k.clone()))).unwrap_or(Msg::Noop))
    };
    let wrong = column![head(&p, "Something wrong?", None), card(&p, vec![
        set(&p, half, None, "Check an app and mend it", "Your files and settings in it stay", if names.is_empty() { tag(&p, "None here yet", None) } else { pick(names, M::Mend) }),
        set(&p, half, None, "Put an older version back", "The last one is kept", if olds.is_empty() { tag(&p, "None kept yet", None) } else { pick(olds.into_iter().map(|(k, n, v)| (k, format!("{n} {v}"))).collect(), M::PutBack) }),
    ])];
    c.push(two(w, room.into(), wrong.into(), 1, 1)).into()
}

// ------------------------------------------------------------------ its settings (board 55)

fn settings<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let s = &a.one.prefs;
    let half = if w < 760.0 { w } else { w / 2.0 - 10.0 };
    let sw = |id: &str, on: bool, m: Msg| at(a, &format!("set:{id}"), 13.0, switch(&p, on, Some(m)));
    let src = |k: &'static str, on: bool| sw(k, on, Msg::One(one::M::SetSource(k, serde_json::Value::Bool(!on))));
    let row_ = |g: Option<G>, n: &str, sub: &str, e: E<'a, Msg>| set(&p, half, g, n, sub, e);
    let ours = if a.cat.signed_at > 0 { format!("Looked at {}, all right", days_ago(a.now, a.cat.signed_at)) } else { "The one that came with the system".into() };
    let l = column![
        head(&p, "Where apps come from", None),
        card(&p, vec![
            row_(Some(G::Star), "Made by us", "The system updates from here too", tag(&p, "Always on", None)),
            row_(Some(G::Store), "Flathub", "Over 3,000 apps", src("flathub", s.flathub)),
            row_(None, "Flathub test versions", "Offered on an app's own page", src("flathubTest", s.flathub_test)),
            row_(Some(G::Search), "AppImageHub", "Asked when you search", src("appimagehub", s.appimagehub)),
            row_(None, "Checked makers only", "Flatpaks whose makers Flathub has checked", src("verifiedOnly", s.verified_only)),
        ]),
        head(&p, "Test versions", None),
        card(&p, vec![row_(Some(G::Flask), "Show test versions", "Marked TEST. The usual one stays.", sw("test", a.prefs.test, Msg::SetFlag("test", !a.prefs.test)))]),
        head(&p, "About", None),
        card(&p, vec![
            row_(Some(G::Lock), "The list is signed", &ours, tag(&p, "✓ Ours", Some(good(&p)))),
            row_(None, "What opens here", ".AppImage and .flatpakref files, and links to an app on Flathub or AppImageHub", tag(&p, "Here", None)),
        ]),
    ];
    let every = theirs::EVERY.iter().find(|(h, _)| *h == s.check_hours).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("Every {} hours", s.check_hours));
    let auto = theirs::by_themselves(a);
    let dir = if s.appimage_dir.is_empty() { "Applications, in your home".to_string() } else { hearth_store::paths::tilde(std::path::Path::new(&s.appimage_dir)) };
    let scope = |all: bool| Msg::One(one::M::SetSource("installForEveryone", serde_json::Value::Bool(all)));
    let r = column![
        head(&p, "Updates", None),
        card(&p, vec![
            row_(Some(G::Update), "Look for updates", "", at(a, "set:every", 18.0, choose(&p, theirs::EVERY.iter().map(|(_, n)| n.to_string()).collect(), Some(every), "", |s| Msg::Th(M::Every(s))))),
            row_(None, "Update by themselves", "Never while you play", sw("auto", auto, Msg::Th(M::ByThemselves(!auto)))),
            row_(None, "The system by itself too", "Downloads it, and it's used after a restart", sw("system", a.sys_auto, Msg::SysAuto(!a.sys_auto))),
            row_(None, "Clear out unused parts", "After each update", src("clearUnused", s.clear_unused)),
            row_(None, "Tell me when some are ready", "", sw("notify", a.prefs.notify, Msg::SetFlag("notify", !a.prefs.notify))),
            row_(None, "On a phone's internet too", "Downloads can cost money there", sw("metered", a.prefs.metered, Msg::SetFlag("metered", !a.prefs.metered))),
        ]),
        head(&p, "New apps", None),
        card(&p, vec![
            row_(None, "Install for", "Everyone asks for the password", at(a, "set:installForEveryone", 18.0, either(&p, vec![("Only me", !s.everyone, scope(false)), ("Everyone", s.everyone, scope(true))]))),
            row_(None, "Put them in Game Mode too", "", src("appimageGameMode", s.appimage_game_mode)),
            row_(None, "AppImages go in", &dir, at(a, "set:dir", 18.0, push(&p, "Change", false, Some(Msg::One(one::M::HubDir))))),
            row_(None, "Ours go in", &hearth_store::paths::tilde(&hearth_store::paths::apps()), at(a, "set:apps", 18.0, push(&p, if a.moving { "Moving…" } else { "Change" }, false, (!a.moving).then_some(Msg::AppsDir)))),
            row_(None, "Ask when one isn’t signed", "", src("askUnchecked", s.ask_unchecked)),
        ]),
    ];
    let mut c = column![title(&p, w, "Store settings", String::new(), vec![])];
    if s.unreadable || a.prefs.unreadable {
        c = c.push(none(&p, "The Store's settings file couldn't be read, so nothing is written over it.", "", None));
    }
    c.push(two(w, l.into(), r.into(), 1, 1)).into()
}

// ------------------------------------------------------------------ test versions and our own apps (board 56)

fn tests<'a>(a: &'a App, w: f32) -> E<'a, Msg> {
    let p = a.p;
    let on = a.prefs.test;
    let mut c = column![title(&p, w, "Test versions", "What we’re still working on. The usual version stays one click away, and comes back by itself if a test one doesn’t start.".into(), vec![
        t("Show them", 14.0, p.muted).into(), at(a, "tests", 13.0, switch(&p, on, Some(Msg::SetFlag("test", !on)))),
    ])];
    let rows: Vec<E<Msg>> = a.cat.apps.iter().filter(|e| e.test && on && theirs::a_test(e)).map(|e| {
        let key = format!("h:{}", e.id);
        let have = a.have_of(e).is_some();
        let name = e.short.trim_end_matches(" (test)").to_string();
        let news = theirs::news(a, &key);
        let sub = if have { "You have this one".to_string() } else { news.first().cloned().unwrap_or_else(|| e.card.clone()) };
        let open = a.th.news.contains(&key);
        let first = if have { push(&p, "Send what’s wrong", false, Some(Msg::Th(M::Report(name.clone())))) } else { at(a, &format!("news:{key}"), 18.0, push(&p, if open { "Close" } else { "What’s in it" }, false, Some(Msg::Th(M::News(key.clone()))))) };
        let more = (open && !have).then(|| {
            let l = if news.is_empty() { vec!["Nothing is written about it yet.".to_string()] } else { news };
            container(column(l.into_iter().map(|x| t(x, 14.0, p.muted).into())).spacing(4.0)).padding(pad(8.0, 0.0, 4.0, 0.0)).into()
        });
        line(&p, w, Some(look::app_icon(e, 38.0)), name, sub, Some("TEST".into()), vec![first, at(a, &format!("act:{key}"), 18.0, act_button(a, Of::Ours(e)))], more)
    }).collect();
    c = c.push(if !on { none(&p, "They're hidden. Switch them on to try one.", "", None) } else if rows.is_empty() { none(&p, "There are none right now.", "", None) } else { card(&p, rows) });
    c.push(head(&p, "Our own apps", None)).push(our_own(a, w, false)).into()
}

fn our_own<'a>(a: &'a App, w: f32, whole: bool) -> E<'a, Msg> {
    let v = theirs::our_own(a);
    let g = grid(a, &v, w);
    if !whole {
        return g;
    }
    column![title(&a.p, w, "Our own apps", format!("{} apps, made for {}.", v.len(), hearth_store::called::name()), vec![]), g].into()
}

#[cfg(test)]
mod tests_ {
    use super::*;

    #[test]
    fn days_are_said_as_people_say_them() {
        let d = |n: i64| days_ago(1_000_000_000, 1_000_000_000 - n * 86_400);
        assert_eq!([d(0), d(1), d(2), d(20), d(65), d(400)], ["today", "yesterday", "two days ago", "two weeks ago", "two months ago", "13 months ago"]);
    }

    #[test]
    fn words_are_cut_where_they_no_longer_fit() {
        let whole = "Every Minecraft version, mod pack and account";
        assert_eq!(cut(whole, 13.0, Weight::Normal, 2000.0), whole);
        let c = cut(whole, 13.0, Weight::Normal, 120.0);
        assert!(c.ends_with('…') && ui::text_width(&c, 13.0, ui::weight(Weight::Normal)) <= 120.0, "{c}");
    }

    #[test]
    fn the_lists_go_from_one_to_four_side_by_side() {
        assert_eq!([280.0, 640.0, 958.0, 1118.0, 1700.0].map(columns), [1, 2, 3, 3, 4]);
    }
}
