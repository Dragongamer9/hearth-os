//! Moving through the Mod Manager with a controller (the owner, Nov 30: "is it still fully operable with a
//! controller"): every button and link a page draws through nav::chip / nav::click / nav::chooser is a place the
//! focus can be, in the order the page draws them. While the page is drawn each one says what A does on it; the
//! focused one is drawn with the accent outline, and main.rs moves the focus (D-pad), presses it (A) and goes back (B).
//! LB / RB go through every page. A game's mod list keeps its own Up / Down / A / X (pages::pad), as on board 1.
//!
//! The focus only shows once a controller has been used; the mouse and touch work as before.

use crate::Msg;
use hearth_oss_kit_a::{self as k, Ch, Sz, E};
use hearth_ui::Pal;
use iced::widget::container;
use std::cell::RefCell;

#[derive(Default)]
struct Nav {
    on: bool,
    focus: usize,
    acts: Vec<(String, Msg)>,
    /// Where an open list to pick from starts (its places are the only ones then).
    dialog: Option<usize>,
    accent: Option<iced::Color>,
}

thread_local! {
    static NAV: RefCell<Nav> = RefCell::new(Nav::default());
}

/// At the start of each frame: whether the controller is in use, and which place is focused.
pub fn begin(on: bool, focus: usize, p: &Pal) {
    NAV.with(|n| {
        let mut n = n.borrow_mut();
        n.on = on;
        n.focus = focus;
        n.acts.clear();
        n.dialog = None;
        n.accent = Some(p.accent);
    });
}

/// The places drawn in the last frame (what it says, what A does), and where an open list's own start.
pub fn places() -> (Vec<(String, Msg)>, Option<usize>) {
    NAV.with(|n| { let n = n.borrow(); (n.acts.clone(), n.dialog) })
}

/// The range the focus moves in: an open list's places only, else every place.
pub fn range(n: usize, dialog: Option<usize>) -> (usize, usize) {
    match dialog { Some(d) if d < n => (d, n), _ => (0, n) }
}

fn place<'a>(label: String, m: &Msg, e: E<'a, Msg>) -> E<'a, Msg> {
    NAV.with(|n| {
        let mut n = n.borrow_mut();
        let i = n.acts.len();
        n.acts.push((label, m.clone()));
        if !n.on {
            return e;
        }
        let ring = if i == n.focus { n.accent.unwrap_or(iced::Color::WHITE) } else { iced::Color::TRANSPARENT };
        let e: E<'a, Msg> = container(e).padding(2.0).style(move |_: &iced::Theme| container::Style { border: iced::Border { color: ring, width: 2.0, radius: 9.0.into() }, ..container::Style::default() }).into();
        // the page scrolls to the place the controller is on (hearth_ui::follow)
        if i == n.focus { hearth_ui::follow::focused(e) } else { e }
    })
}

pub fn chip<'a>(p: &Pal, label: impl Into<String>, kind: Ch, size: Sz, on: Option<Msg>) -> E<'a, Msg> {
    let label = label.into();
    match on {
        Some(m) => {
            let e = k::chip(p, label.clone(), kind, size, Some(m.clone()));
            place(label, &m, e)
        }
        None => k::chip(p, label, kind, size, None),
    }
}

/// A segmented choice (k::seg's look) whose every choice is a place the controller can reach.
pub fn seg<'a>(p: &Pal, items: Vec<(String, bool, Msg)>) -> E<'a, Msg> {
    let mut r = iced::widget::Row::new().spacing(4.0).align_y(iced::Center);
    for (l, on, m) in items {
        r = r.push(chip(p, l, if on { Ch::Acc } else { Ch::Plain }, Sz::Sm, Some(m)));
    }
    r.into()
}

pub fn click<'a>(el: impl Into<E<'a, Msg>>, on: Option<Msg>) -> E<'a, Msg> {
    match on {
        Some(m) => {
            let e = k::click(el, Some(m.clone()));
            place(String::new(), &m, e)
        }
        None => el.into(),
    }
}

/// A text field: A puts the typing there (the on-screen keyboard comes up with it, as in every Hearth app).
pub fn field<'a>(input: iced::widget::TextInput<'a, Msg>, id: &'static str, label: &str) -> E<'a, Msg> {
    let e: E<'a, Msg> = input.id(id).into();
    place(label.to_string(), &Msg::FocusField(id), e)
}

/// A list to pick from (k::chooser's look), each choice a place.
pub fn chooser<'a>(p: &Pal, title: impl Into<String>, opts: Vec<(String, bool, Msg)>, close: Msg) -> E<'a, Msg> {
    use iced::widget::{row, Column};
    NAV.with(|n| { let mut n = n.borrow_mut(); n.dialog = Some(n.acts.len()); });
    let mut c = Column::new().spacing(2.0).push(row![k::h2::<Msg>(p, title.into()), k::fill(), chip(p, "Close", Ch::Plain, Sz::Sm, Some(close))].align_y(iced::Center)).push(k::gap(1.0, 8.0));
    if opts.is_empty() {
        c = c.push(k::mu(p, "Nothing to pick from here yet.", 12.0));
    }
    for (l, on, m) in opts {
        let mark: E<'a, Msg> = if on { hearth_ui::ui::glyph(hearth_ui::ui::G::Check, p.accent, 12.0, 2.2) } else { k::gap(12.0, 12.0) };
        let line = container(row![mark, hearth_ui::ui::t(l.clone(), 13.0, p.text)].spacing(10.0).align_y(iced::Center)).padding(k::pad(7.0, 10.0, 7.0, 8.0)).width(iced::Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, if on { p.sel() } else { iced::Color::TRANSPARENT }, p.r(6.0), None));
        let e = k::click(line, Some(m.clone()));
        c = c.push(place(l, &m, e));
    }
    hearth_ui::ui::dialog_box(p, 380.0, iced::widget::scrollable(c).height(iced::Length::Shrink))
}

/// The next place from `at` going `d` (wrapping round).
pub fn step(at: usize, d: i64, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    ((at as i64 + d).rem_euclid(n as i64)) as usize
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_focus_wraps_round() {
        assert_eq!(super::step(0, -1, 5), 4);
        assert_eq!(super::step(4, 1, 5), 0);
        assert_eq!(super::step(2, 1, 5), 3);
        assert_eq!(super::step(3, 1, 0), 0);
    }
}
