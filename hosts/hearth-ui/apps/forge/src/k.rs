//! Hearth Forge's controls, each one a stop for the keys and the controller (hearth_ui::keynav; red flag 21): the
//! same buttons, choices, switches and lists as before (hearth_oss::w's), drawn in the Liquid Glass look where the
//! boards changed them (docs/mockups/forge-liquid-glass), and reachable with Tab, the arrows and Enter, or the
//! controller's D-pad and A. A control that can't work now has no message: it looks disabled and the focus skips it.

use crate::Msg;
use hearth_oss::w::{self, Sz};
use hearth_ui::keynav;
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{container, mouse_area, text_input, Column, Row};
use iced::{mouse, Background, Border, Color, Element, Length, Padding, Theme};

pub type E<'a> = Element<'a, Msg>;

fn rad(sz: Sz) -> f32 {
    match sz {
        Sz::Sm => 8.0,
        Sz::Md => 10.0,
        Sz::Lg => 12.0,
    }
}

/// w::chip as a stop.
pub fn chip<'a>(p: &Pal, label: impl Into<String>, acc: bool, sz: Sz, msg: Option<Msg>) -> E<'a> {
    keynav::stop(w::chip(p, label, acc, sz, msg.clone()), msg, p.r(rad(sz)))
}
/// w::chip_x as a stop.
pub fn chip_x<'a>(p: &Pal, label: impl Into<String>, acc: bool, ghost: bool, sz: Sz, msg: Option<Msg>) -> E<'a> {
    keynav::stop(w::chip_x(p, label, acc, ghost, sz, msg.clone()), msg, p.r(rad(sz)))
}
/// w::wide (the page's big button) as a stop.
pub fn wide<'a>(p: &Pal, label: impl Into<String>, msg: Option<Msg>) -> E<'a> {
    keynav::stop(w::wide(p, label, msg.clone()), msg, p.r(12.0))
}
/// w::sw (a switch) as a stop.
pub fn sw<'a>(p: &Pal, on: bool, msg: Option<Msg>) -> E<'a> {
    keynav::stop(w::sw(p, on, msg.clone()), msg, 10.0)
}
/// w::field (a value in a box) as a stop.
pub fn field<'a>(p: &Pal, label: impl Into<String>, width: f32, msg: Option<Msg>) -> E<'a> {
    keynav::stop(w::field(p, label, width, msg.clone()), msg, p.r(8.0))
}
/// Anything clickable (a row, a tile, a link) as a stop.
pub fn click<'a>(el: impl Into<E<'a>>, msg: Msg, r: f32) -> E<'a> {
    keynav::stop(mouse_area(el).on_press(msg.clone()).interaction(mouse::Interaction::Pointer).into(), Some(msg), r)
}
/// A link in the accent (All 22 models ›, Edit layout).
pub fn link<'a>(p: &Pal, s: impl Into<String>, size: f32, msg: Msg) -> E<'a> {
    click(t(s.into(), size, p.accent), msg, 4.0)
}
/// A text field with its id: Enter (or A) on it puts the typing there.
pub fn input<'a>(ti: text_input::TextInput<'a, Msg>, id: &'static str) -> E<'a> {
    keynav::stop_input(ti.id(id).into(), id, 8.0)
}
/// A slider: Left and Right move it a step, Enter a step up.
pub fn adjust<'a>(el: impl Into<E<'a>>, less: Msg, more: Msg) -> E<'a> {
    keynav::stop_adjust(el.into(), less, more, 8.0)
}

/// The boards' segmented choice: a glass track with the choices side by side (wrapping when the panel is narrow), the
/// picked one a light pill (shared look: hearth_ui::ui::float_panel's glass). Every choice is a stop.
pub fn seg<'a>(p: &Pal, items: Vec<(String, bool, Option<Msg>)>) -> E<'a> {
    seg_k(p, items, 12.0)
}
pub fn seg_k<'a>(p: &Pal, items: Vec<(String, bool, Option<Msg>)>, size: f32) -> E<'a> {
    let p = *p;
    let mut r = Row::new().spacing(2.0);
    for (label, on, msg) in items {
        let txt = if on { tb(label, size, pill_ink(&p)) } else { t(label, size, if msg.is_some() { p.text } else { p.muted }) };
        let cell = container(txt.wrapping(Wrapping::None)).padding(Padding { top: size * 0.45, right: size * 0.8, bottom: size * 0.45, left: size * 0.8 }).style(move |_: &Theme| pill(&p, on));
        let el: E<'a> = match msg.clone() {
            Some(m) if !on => mouse_area(cell).on_press(m).interaction(mouse::Interaction::Pointer).into(),
            _ => cell.into(),
        };
        r = r.push(keynav::stop(el, msg, 8.0));
    }
    let p2 = p;
    container(r.wrap()).padding(3.0).style(move |_: &Theme| track(&p2)).into()
}

/// The page switch and the kind tabs (the boards' larger pills): every one a stop, the open one lit.
pub fn pills<'a>(p: &Pal, items: Vec<(String, bool, Msg)>, size: f32) -> E<'a> {
    let p = *p;
    let mut r = Row::new().spacing(2.0);
    for (label, on, msg) in items {
        let txt = if on { tb(label, size, pill_ink(&p)) } else { t(label, size, p.text) };
        let cell = container(txt.wrapping(Wrapping::None)).padding(Padding { top: size * 0.5, right: size * 1.1, bottom: size * 0.5, left: size * 1.1 }).style(move |_: &Theme| ui::glass_pill(&p, on, 999.0));
        r = r.push(click(cell, msg, 18.0));
    }
    r.wrap().into()
}

/// w::menu (a list that opened under its field), each line a stop.
pub fn menu<'a>(p: &Pal, items: Vec<(String, bool, Msg)>, width: f32) -> E<'a> {
    let p = *p;
    let mut c = Column::new().spacing(2.0);
    for (label, on, m) in items {
        let r = container(t(label, 12.0, if on { p.ink } else { p.text }).wrapping(Wrapping::None))
            .padding(Padding { top: 6.0, right: 10.0, bottom: 6.0, left: 10.0 })
            .width(Length::Fill)
            .style(w::glass_box(&p, p.ink, if on { p.accent } else { Color::TRANSPARENT }, p.r(6.0), None));
        c = c.push(click(r, m, p.r(6.0)));
    }
    container(c).padding(4.0).width(if width > 0.0 { Length::Fixed(width) } else { Length::Shrink }).style(w::glass_box(&p, p.text, p.panel2, p.r(8.0), Some((p.line, 1.0)))).into()
}

/// A "Send it to" row as the boards draw it: its name in bold, what it makes after it, and ›.
pub fn target<'a>(p: &Pal, name: &str, what: &str, m: Msg) -> E<'a> {
    let p = *p;
    let r = Row::new()
        .push(tb(name.to_string(), 14.0, p.text))
        .push(iced::widget::Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .push(t(format!("{what} ›"), 13.0, p.muted))
        .spacing(8.0)
        .align_y(iced::Center);
    let c = container(r).padding(Padding { top: 10.0, right: 14.0, bottom: 10.0, left: 14.0 }).width(Length::Fill).style(move |_: &Theme| container::Style {
        background: Some(Background::Color(Pal::a(p.text, if p.dark { 0.05 } else { 0.06 }))),
        border: Border { color: Pal::a(p.text, 0.12), width: 1.0, radius: p.r(12.0).into() },
        ..container::Style::default()
    });
    click(c, m, p.r(12.0))
}

fn pill_ink(p: &Pal) -> Color {
    ui::glass_pill_ink(p)
}
fn pill(p: &Pal, on: bool) -> container::Style {
    ui::glass_pill(p, on, p.r(8.0))
}
fn track(p: &Pal) -> container::Style {
    ui::glass_track(p)
}
