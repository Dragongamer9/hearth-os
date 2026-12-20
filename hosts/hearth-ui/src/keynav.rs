//! Keys and the controller through every control of a page (red flag 21: "Controller, mouse, keyboard and touch all
//! work everywhere"; first used by Hearth Forge's Liquid Glass look, Dec 20, 2026).
//!
//! While an app builds its view it marks each control it draws as a *stop* ([`stop`], [`stop_input`],
//! [`stop_adjust`]), in the order they are read (top bar, then the left panel top to bottom, the middle, the right
//! panel). The one with the focus gets a ring ([`crate::ui::focus_ring`]) and its message is kept, so the app's update
//! can act on Enter, Space or the controller's A ([`press`]), focus a text field ([`input`]), or move a slider or a
//! choice ([`adjust`]). [`next`] moves the focus along: Tab and Down forward, Shift+Tab and Up back.
//!
//! A disabled control (no message) is no stop: the focus never lands on something that does nothing (red flag 17).
//! [`group`] names the panel the stops after it sit in, so the app can scroll that panel to keep the focus in sight
//! ([`in_group`]). Nothing here runs at rest: it's only read while the view is built.

use iced::{Color, Element};
use std::any::Any;
use std::cell::RefCell;

struct Stop {
    group: &'static str,
}

#[derive(Default)]
struct Nav {
    at: Option<usize>,
    ring: Option<Color>,
    stops: Vec<Stop>,
    group: &'static str,
    press: Option<Box<dyn Any>>,
    less: Option<Box<dyn Any>>,
    more: Option<Box<dyn Any>>,
    input: Option<&'static str>,
    // what the last finished view had: how many stops, and the focused one's group with its place in it (0..1)
    count: usize,
    where_: Option<(&'static str, f32)>,
    // drawing what isn't shown now (a narrow window's other panels): its controls are no stops
    hidden: bool,
}

thread_local! {
    static NAV: RefCell<Nav> = RefCell::new(Nav::default());
}

/// A new view begins: the stop with the focus (None: nobody uses the keys now, no ring) and the ring's colour.
pub fn begin(at: Option<usize>, ring: Color) {
    NAV.with(|n| {
        let mut n = n.borrow_mut();
        n.at = at;
        n.ring = Some(ring);
        n.stops.clear();
        n.group = "";
        n.press = None;
        n.less = None;
        n.more = None;
        n.input = None;
        n.hidden = false;
    });
}

/// What's made from now on isn't shown (true) or is again (false): its controls are no stops.
pub fn hidden(on: bool) {
    NAV.with(|n| n.borrow_mut().hidden = on);
}

/// The view is built: what it had is kept for the update (the number of stops, where the focus is).
pub fn end() {
    NAV.with(|n| {
        let mut n = n.borrow_mut();
        let count = n.stops.len();
        let mut where_ = None;
        if let Some(i) = n.at.filter(|i| *i < count) {
            let g = n.stops[i].group;
            let all: Vec<usize> = n.stops.iter().enumerate().filter(|(_, s)| s.group == g).map(|(k, _)| k).collect();
            let place = all.iter().position(|k| *k == i).unwrap_or(0);
            where_ = Some((g, if all.len() > 1 { place as f32 / (all.len() - 1) as f32 } else { 0.0 }));
        }
        n.count = count;
        n.where_ = where_;
    });
}

/// The stops after this sit in the panel named `g` (its scrollable's id, to keep the focus in sight).
pub fn group(g: &'static str) {
    NAV.with(|n| n.borrow_mut().group = g);
}

fn add(radius: f32) -> Option<(Color, f32)> {
    NAV.with(|n| {
        let mut n = n.borrow_mut();
        if n.hidden {
            return None;
        }
        let i = n.stops.len();
        let g = n.group;
        n.stops.push(Stop { group: g });
        (n.at == Some(i)).then(|| (n.ring.unwrap_or(Color::WHITE), radius))
    })
}

fn ringed<'a, M: 'a>(el: Element<'a, M>, focus: Option<(Color, f32)>) -> Element<'a, M> {
    match focus {
        Some((c, r)) => crate::ui::focus_ring(c, r, el),
        None => el,
    }
}

/// A control that does `press` (None: it can't now, so it's no stop). Its ring is rounded by `radius`.
pub fn stop<'a, M: Clone + 'static>(el: Element<'a, M>, press: Option<M>, radius: f32) -> Element<'a, M> {
    let Some(m) = press else { return el };
    let f = add(radius);
    if f.is_some() {
        NAV.with(|n| n.borrow_mut().press = Some(Box::new(m)));
    }
    ringed(el, f)
}

/// A text field: Enter (or A) puts the typing in it (the app focuses the field with this id).
pub fn stop_input<'a, M: 'a>(el: Element<'a, M>, id: &'static str, radius: f32) -> Element<'a, M> {
    let f = add(radius);
    if f.is_some() {
        NAV.with(|n| n.borrow_mut().input = Some(id));
    }
    ringed(el, f)
}

/// A slider or a value that goes down and up: Left and Right send `less` and `more`; Enter sends `more`.
pub fn stop_adjust<'a, M: Clone + 'static>(el: Element<'a, M>, less: M, more: M, radius: f32) -> Element<'a, M> {
    let f = add(radius);
    if f.is_some() {
        NAV.with(|n| {
            let mut n = n.borrow_mut();
            n.press = Some(Box::new(more.clone()));
            n.less = Some(Box::new(less));
            n.more = Some(Box::new(more));
        });
    }
    ringed(el, f)
}

/// How many stops the last view had.
pub fn count() -> usize {
    NAV.with(|n| n.borrow().count)
}

/// The focus moved by `by` stops from `at` (None: the first, or the last going back), wrapping round.
pub fn next(at: Option<usize>, by: i32) -> Option<usize> {
    let c = count();
    if c == 0 {
        return None;
    }
    Some(match at {
        None if by >= 0 => 0,
        None => c - 1,
        Some(i) => (i.min(c - 1) as i64 + by as i64).rem_euclid(c as i64) as usize,
    })
}

/// What the focused control does on Enter, Space or A.
pub fn press<M: Clone + 'static>() -> Option<M> {
    NAV.with(|n| n.borrow().press.as_ref().and_then(|b| b.downcast_ref::<M>()).cloned())
}

/// The focused control goes down (false) or up (true), if it's one that does (a slider, a value).
pub fn adjust<M: Clone + 'static>(up: bool) -> Option<M> {
    NAV.with(|n| {
        let n = n.borrow();
        let b = if up { n.more.as_ref() } else { n.less.as_ref() };
        b.and_then(|b| b.downcast_ref::<M>()).cloned()
    })
}

/// The focused text field's id, if the focus is on one.
pub fn input() -> Option<&'static str> {
    NAV.with(|n| n.borrow().input)
}

/// The focused stop's panel and how far down it is in that panel (0 the first, 1 the last).
pub fn in_group() -> Option<(&'static str, f32)> {
    NAV.with(|n| n.borrow().where_)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::text;

    #[derive(Debug, Clone, PartialEq)]
    enum M {
        A,
        B,
        Less,
        More,
    }

    fn build(at: Option<usize>) {
        begin(at, Color::WHITE);
        group("left");
        let _: Element<'_, M> = stop(text("a").into(), Some(M::A), 4.0);
        let _: Element<'_, M> = stop(text("off").into(), None, 4.0);
        let _: Element<'_, M> = stop_input(text("field").into(), "forge-words", 4.0);
        group("right");
        let _: Element<'_, M> = stop_adjust(text("slider").into(), M::Less, M::More, 4.0);
        let _: Element<'_, M> = stop(text("b").into(), Some(M::B), 4.0);
        end();
    }

    #[test]
    fn what_isnt_shown_has_no_stops() {
        begin(None, Color::WHITE);
        let _: Element<'_, M> = stop(text("a").into(), Some(M::A), 4.0);
        hidden(true);
        let _: Element<'_, M> = stop(text("hidden").into(), Some(M::B), 4.0);
        hidden(false);
        let _: Element<'_, M> = stop(text("b").into(), Some(M::B), 4.0);
        end();
        assert_eq!(count(), 2);
    }

    #[test]
    fn stops_in_order_and_what_the_focused_one_does() {
        build(None);
        assert_eq!(count(), 4, "a disabled control is no stop");
        assert_eq!(press::<M>(), None, "no focus: nothing to press");
        assert_eq!(next(None, 1), Some(0));
        assert_eq!(next(None, -1), Some(3));
        assert_eq!(next(Some(3), 1), Some(0), "wraps round");
        assert_eq!(next(Some(0), -1), Some(3));
        build(Some(0));
        assert_eq!(press::<M>(), Some(M::A));
        assert_eq!(in_group(), Some(("left", 0.0)));
        build(Some(1));
        assert_eq!(input(), Some("forge-words"));
        assert_eq!(press::<M>(), None);
        assert_eq!(in_group(), Some(("left", 1.0)));
        build(Some(2));
        assert_eq!(adjust::<M>(false), Some(M::Less));
        assert_eq!(adjust::<M>(true), Some(M::More));
        assert_eq!(in_group(), Some(("right", 0.0)));
        build(Some(3));
        assert_eq!(press::<M>(), Some(M::B));
        assert_eq!(adjust::<M>(true), None, "a button doesn't go up and down");
    }
}
