//! The controller view every Hearth app shares (the owner's approved boards of Dec 1, 2026: hearth-os
//! docs/mockups/controller-views, checklist docs/mockups/checklists/controller-views.md; in the style of the approved
//! Memory, Cleanup and Mod Manager views):
//!
//!  - the head: the app's mark, name and subtitle, then LB, the pages, RB (the page's own lit);
//!  - big rows and tiles; the selected one lit in the accent with a ring, and the page scrolls to it
//!    (hearth_ui::follow);
//!  - the button hints along the bottom (the app's own, then B Back, LB RB Pages) and ⧉ Close at the right;
//!  - the credit line at the bottom right;
//!  - colours from the person's theme (Pal).
//!
//! `Look` switches to it by itself when a controller is used and back with the mouse, touch or keys (pad.rs);
//! `--controller` / `--mouse` fix it (the pictures in CI). Only the app in front reacts (hearth_ui::focus::watch in
//! the app's subscription). It fits a handheld: the ROG Ally and Legion Go S run 1920 × 1080 at 150 %, 1280 × 720
//! for the app, so below 1400 × 800 everything is a little smaller and fewer pages show around the one you're on.

use crate::pad::{self, Button};
use crate::{fill, mark, pad as padding, rgb, E};
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, responsive, row, scrollable, Column, Row, Space};
use iced::{Color, Length};

/// The page's scrollable, which follows the selection.
pub const PAGE: &str = "hearth-tv-page";

/// Which look shows, and what the controller is on.
#[derive(Debug, Clone, Default)]
pub struct Look {
    /// The controller view shows.
    pub on: bool,
    /// `--controller` or `--mouse` fixed it.
    pub fixed: bool,
    /// "A controller was found" shows for a few seconds.
    pub toast: bool,
    /// The row, card or button the controller is on.
    pub focus: usize,
}

impl Look {
    /// The look the app opens in: `--controller` / `--mouse`, otherwise the keyboard-and-mouse one until a controller
    /// is used.
    pub fn start() -> Look {
        let forced = if hearth_ui::app::flag("--controller") { Some(true) } else if hearth_ui::app::flag("--mouse") { Some(false) } else { None };
        let l = Look { on: forced.unwrap_or(false), fixed: forced.is_some(), toast: false, focus: 0 };
        pad::PAD_LOOK.store(l.on, std::sync::atomic::Ordering::Relaxed);
        if l.on {
            pad::claim(true);
        }
        l
    }

    fn set(&mut self, on: bool) -> bool {
        if self.on == on {
            return false;
        }
        self.on = on;
        pad::PAD_LOOK.store(on, std::sync::atomic::Ordering::Relaxed);
        pad::claim(on);
        self.toast = on;
        if on {
            self.focus = 0;
        }
        true
    }

    /// A controller press: true when the controller view just came (show the toast, then `toast_off` after a few
    /// seconds).
    pub fn pressed(&mut self) -> bool {
        pad::ctrl_used();
        !self.fixed && self.set(true)
    }

    /// The mouse moved or clicked, the screen was touched or a key typed: back to the keyboard-and-mouse look when a
    /// real one is what's used (pad.rs desk_in_use).
    pub fn pointer(&mut self) -> bool {
        self.on && !self.fixed && pad::desk_in_use() && self.set(false)
    }

    /// Up and Down between `n` rows (and the page follows).
    pub fn step<M: Send + 'static>(&mut self, b: Button, n: usize) -> iced::Task<M> {
        match b {
            Button::Up => self.focus = self.focus.saturating_sub(1),
            Button::Down if n > 0 => self.focus = (self.focus + 1).min(n - 1),
            _ => return iced::Task::none(),
        }
        hearth_ui::follow::follow()
    }
}

/// The next or the one before, going round (LB / RB between pages, ◀ ▶ between choices).
pub fn turn(i: usize, n: usize, next: bool) -> usize {
    if n == 0 {
        return 0;
    }
    ((i as i64 + if next { 1 } else { -1 }).rem_euclid(n as i64)) as usize
}

/// How big the window is: a handheld or a small window is `compact`.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub w: f32,
    pub h: f32,
    pub compact: bool,
}

impl Fit {
    /// A text size, a little smaller on a handheld.
    pub fn s(&self, size: f32) -> f32 {
        if self.compact {
            (size * 0.86).round()
        } else {
            size
        }
    }
}

/// One board of the controller view.
pub struct Frame<'a, M> {
    /// The mark's letters and its two colours.
    pub mark: (&'a str, Color, Color),
    pub name: &'a str,
    pub sub: String,
    pub pages: Vec<String>,
    pub page: usize,
    /// The list on the left (it scrolls with the selection: `list`).
    pub left: E<'a, M>,
    /// The tiles on the right, if any.
    pub right: Option<E<'a, M>>,
    /// The app's own hints first (the first lit in the accent); B Back, LB RB Pages and ⧉ Close are added.
    pub hints: Vec<(&'a str, &'a str)>,
    pub toast: bool,
    /// What the app just said (a line above the hints), if anything.
    pub said: String,
}

/// The pages' names for a Frame.
pub fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| s.to_string()).collect()
}

/// The whole view: `f` draws the board for the window's size.
pub fn view<'a, M: 'a, F>(p: Pal, f: F) -> E<'a, M>
where
    F: Fn(Fit) -> Frame<'a, M> + 'a,
{
    responsive(move |sz| {
        let fit = Fit { w: sz.width, h: sz.height, compact: sz.width < 1400.0 || sz.height < 800.0 };
        board(&p, fit, f(fit))
    })
    .into()
}

fn board<'a, M: 'a>(p: &Pal, fit: Fit, fr: Frame<'a, M>) -> E<'a, M> {
    let side = if fit.compact { 24.0 } else { 48.0 };
    // the pages around the one you're on: all of them when they fit
    let room = if fit.w >= 1700.0 { 9 } else if fit.w >= 1200.0 { 6 } else { 4 };
    let n = fr.pages.len();
    let (from, to) = if n <= room {
        (0, n)
    } else {
        let from = fr.page.saturating_sub(room / 2).min(n - room);
        (from, from + room)
    };
    let mut tabs = Row::new().spacing(4.0).align_y(iced::Center).push(hint(p, fit, "LB", "", false));
    for (i, name) in fr.pages.iter().enumerate().take(to).skip(from) {
        let on = i == fr.page;
        let label: E<'a, M> = if on { tb(name.to_string(), fit.s(17.0), p.ink).wrapping(Wrapping::None).into() } else { t(name.to_string(), fit.s(17.0), p.muted).wrapping(Wrapping::None).into() };
        tabs = tabs.push(container(label).padding(padding(9.0, if fit.compact { 12.0 } else { 18.0 }, 9.0, if fit.compact { 12.0 } else { 18.0 })).style(ui::boxed(if on { p.accent } else { Color::TRANSPARENT }, p.r(12.0), None)));
    }
    tabs = tabs.push(hint(p, fit, "RB", "", false));
    let (letters, c1, c2) = fr.mark;
    let head = row![
        mark::<M>(letters, c1, c2, if fit.compact { 38.0 } else { 44.0 }),
        column![tb(fr.name.to_string(), fit.s(30.0), p.text).wrapping(Wrapping::None), t(fr.sub, fit.s(15.0), p.muted).wrapping(Wrapping::None)].spacing(2.0).width(Length::Shrink),
        fill(),
        tabs,
    ]
    .spacing(16.0)
    .align_y(iced::Center);
    let toast: E<'a, M> = if fr.toast {
        container(row![hint(p, fit, "A", "", true), t(format!("A controller was found: {} switched to its controller view · the mouse or touch switches back", fr.name), fit.s(15.0), p.text)].spacing(4.0).align_y(iced::Center))
            .padding(padding(10.0, 18.0, 10.0, 18.0))
            .style(ui::boxed(Pal::mix(p.panel, p.accent, 0.12), p.r(14.0), Some((Pal::mix(p.line, p.accent, 0.4), 1.0))))
            .into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    };
    let middle: E<'a, M> = match fr.right {
        Some(r) => row![container(fr.left).width(Length::FillPortion(11)).height(Length::Fill), container(r).width(Length::FillPortion(if fit.compact { 8 } else { 7 })).height(Length::Fill)].spacing(if fit.compact { 20.0 } else { 32.0 }).into(),
        None => container(fr.left).width(Length::Fill).height(Length::Fill).into(),
    };
    let mut hints = Row::new().spacing(if fit.compact { 16.0 } else { 22.0 }).align_y(iced::Center);
    for (i, (b, w)) in fr.hints.iter().enumerate() {
        hints = hints.push(hint(p, fit, b, w, i == 0));
    }
    for (b, w) in [("B", "Back"), ("LB RB", "Pages")] {
        if !fr.hints.iter().any(|h| h.0 == b) {
            hints = hints.push(hint(p, fit, b, w, false));
        }
    }
    let foot = container(row![hints, fill(), hint(p, fit, "⧉", "Close", false)].align_y(iced::Center))
        .padding(padding(0.0, side, 0.0, side))
        .center_y(Length::Fixed(if fit.compact { 54.0 } else { 64.0 }))
        .width(Length::Fill)
        .style(ui::boxed(Pal::mix(p.bg, Color::BLACK, 0.5), 0.0, None));
    let credit = container(row![fill(), t(format!("{} · ", fr.name), 10.0, p.muted), tb("the controller view, on a handheld or a TV: switches by itself when a controller is used", 10.0, p.muted), t(" · in Game Mode too", 10.0, p.muted)]).padding(padding(0.0, 24.0, 4.0, 24.0));
    let said: E<'a, M> = if fr.said.is_empty() { Space::new().height(Length::Fixed(0.0)).into() } else { container(crate::said(p, &fr.said)).padding(padding(0.0, side, 8.0, side)).into() };
    let top = if fit.compact { 18.0 } else { 30.0 };
    container(column![
        container(head).padding(padding(top, side, 0.0, side)),
        container(row![fill(), toast]).padding(padding(10.0, side, 0.0, side)),
        container(middle).padding(padding(if fit.compact { 10.0 } else { 16.0 }, side, 10.0, side)).height(Length::Fill),
        said,
        credit,
        foot,
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(ui::boxed(p.bg, 0.0, None))
    .into()
}

/// The list on the left, which scrolls with the selection.
pub fn list<'a, M: 'a>(c: Column<'a, M>) -> E<'a, M> {
    scrollable(c.spacing(6.0)).id(iced::widget::Id::new(PAGE)).height(Length::Fill).into()
}

/// A button hint: the button (round for one letter) and what it does.
pub fn hint<'a, M: 'a>(p: &Pal, fit: Fit, b: &str, w: &str, lit: bool) -> E<'a, M> {
    let bg = if lit { p.accent } else { rgb("#f1e9e2") };
    let d = if b.chars().count() > 1 {
        container(tb(b.to_string(), fit.s(12.0), p.ink).wrapping(Wrapping::None)).padding(padding(4.0, 8.0, 4.0, 8.0)).style(ui::boxed(bg, 7.0, None))
    } else {
        container(tb(b.to_string(), fit.s(13.0), p.ink)).center_x(Length::Fixed(28.0)).center_y(Length::Fixed(28.0)).style(ui::boxed(bg, 14.0, None))
    };
    if w.is_empty() {
        return d.into();
    }
    row![d, t(w.to_string(), fit.s(15.0), p.text).wrapping(Wrapping::None)].spacing(8.0).align_y(iced::Center).into()
}

/// A big row; the selected one lit in the accent with a ring, and the page scrolls to it.
pub fn item<'a, M: 'a>(p: &Pal, fit: Fit, sel: bool, inner: impl Into<E<'a, M>>) -> E<'a, M> {
    let bg = if sel { Pal::mix(p.panel, p.accent, 0.16) } else { Pal::mix(p.panel, Color::BLACK, 0.12) };
    let line = if sel { Some((p.accent, 2.5)) } else { None };
    let r: E<'a, M> = container(inner).padding(padding(0.0, 20.0, 0.0, 20.0)).center_y(Length::Fixed(if fit.compact { 52.0 } else { 58.0 })).width(Length::Fill).style(ui::boxed(bg, p.r(12.0), line)).into();
    if sel {
        hearth_ui::follow::focused(r)
    } else {
        r
    }
}

/// A row with a name on the left and something on the right (a value, a switch).
pub fn line<'a, M: 'a>(p: &Pal, fit: Fit, sel: bool, name: impl Into<String>, right: impl Into<E<'a, M>>) -> E<'a, M> {
    item(p, fit, sel, row![t(name.into(), fit.s(19.0), p.text).wrapping(Wrapping::None), fill(), right.into()].spacing(16.0).align_y(iced::Center))
}

/// A row with a name and a second line under it, and something on the right.
pub fn line2<'a, M: 'a>(p: &Pal, fit: Fit, sel: bool, name: impl Into<String>, sub: impl Into<String>, right: impl Into<E<'a, M>>) -> E<'a, M> {
    let bg = if sel { Pal::mix(p.panel, p.accent, 0.16) } else { Pal::mix(p.panel, Color::BLACK, 0.12) };
    let ring = if sel { Some((p.accent, 2.5)) } else { None };
    let r: E<'a, M> = container(row![column![t(name.into(), fit.s(19.0), p.text).wrapping(Wrapping::None), t(sub.into(), fit.s(14.0), p.muted)].spacing(3.0), fill(), right.into()].spacing(16.0).align_y(iced::Center))
        .padding(padding(10.0, 20.0, 10.0, 20.0))
        .width(Length::Fill)
        .style(ui::boxed(bg, p.r(12.0), ring))
        .into();
    if sel {
        hearth_ui::follow::focused(r)
    } else {
        r
    }
}

/// A value you change with ◀ ▶ (or A), shown in the accent.
pub fn choice<'a, M: 'a>(p: &Pal, fit: Fit, v: impl Into<String>) -> E<'a, M> {
    t(format!("◀ {} ▶", v.into()), fit.s(17.0), p.accent).wrapping(Wrapping::None).into()
}

/// A value in muted text.
pub fn value<'a, M: 'a>(p: &Pal, fit: Fit, v: impl Into<String>) -> E<'a, M> {
    t(v.into(), fit.s(16.0), p.muted).wrapping(Wrapping::None).into()
}

/// An on / off switch (A changes it).
pub fn on_off<'a, M: Clone + 'a>(p: &Pal, on: bool) -> E<'a, M> {
    crate::switch::<M>(p, on, None)
}

/// A heading between rows, in the accent.
pub fn sep<'a, M: 'a>(p: &Pal, fit: Fit, s: impl Into<String>) -> E<'a, M> {
    container(tb(s.into().to_uppercase(), fit.s(13.0), p.accent)).padding(padding(10.0, 4.0, 4.0, 4.0)).into()
}

/// A tile on the right; the one that matters most lit.
pub fn tile<'a, M: 'a>(p: &Pal, fit: Fit, lit: bool, inner: impl Into<E<'a, M>>) -> E<'a, M> {
    let bg = if lit { Pal::mix(p.panel, p.accent, 0.14) } else { p.panel };
    container(inner).padding(if fit.compact { 16.0 } else { 22.0 }).width(Length::Fill).style(ui::boxed(bg, p.r(18.0), Some((if lit { p.accent } else { p.line }, 1.0)))).into()
}

/// A tile's label.
pub fn label<'a, M: 'a>(p: &Pal, fit: Fit, s: &str) -> E<'a, M> {
    tb(s.to_uppercase(), fit.s(13.0), p.muted).into()
}

/// A big number or word in a tile.
pub fn big<'a, M: 'a>(p: &Pal, fit: Fit, s: impl Into<String>) -> E<'a, M> {
    tb(s.into(), fit.s(40.0), p.text).wrapping(Wrapping::None).into()
}

/// A tile's text.
pub fn words<'a, M: 'a>(p: &Pal, fit: Fit, s: impl Into<String>) -> E<'a, M> {
    t(s.into(), fit.s(16.0), p.muted).into()
}

/// A line in a tile: a name and something on the right.
pub fn kv<'a, M: 'a>(p: &Pal, fit: Fit, name: impl Into<String>, v: impl Into<String>) -> E<'a, M> {
    row![t(name.into(), fit.s(17.0), p.text).wrapping(Wrapping::None), fill(), tb(v.into(), fit.s(17.0), p.text).wrapping(Wrapping::None)].spacing(10.0).into()
}

/// A tile's big button, with the button that does it (A, X, Y).
pub fn button<'a, M: 'a>(p: &Pal, fit: Fit, b: &str, label: &str, lit: bool) -> E<'a, M> {
    let (bg, fg) = if lit { (p.accent, p.ink) } else { (Pal::mix(p.panel, Color::WHITE, 0.08), p.text) };
    container(row![hint(p, fit, b, "", false), tb(label.to_string(), fit.s(18.0), fg).wrapping(Wrapping::None)].spacing(8.0).align_y(iced::Center))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(if fit.compact { 48.0 } else { 54.0 }))
        .style(ui::boxed(bg, p.r(12.0), None))
        .into()
}

/// Buttons side by side (a tile's A / X / Y).
pub fn buttons<'a, M: 'a>(p: &Pal, fit: Fit, bs: &[(&str, &str)], lit: Option<usize>) -> E<'a, M> {
    let mut r = Row::new().spacing(10.0);
    for (i, (b, l)) in bs.iter().enumerate() {
        r = r.push(container(button(p, fit, b, l, lit == Some(i))).width(Length::FillPortion(1)));
    }
    r.into()
}

/// Cards in a row (a model, a recording, a game): the selected one ringed.
pub fn cards<'a, M: 'a>(p: &Pal, fit: Fit, items: Vec<(String, String)>, sel: Option<usize>) -> E<'a, M> {
    let mut r = Row::new().spacing(12.0);
    for (i, (a, b)) in items.into_iter().enumerate() {
        let on = sel == Some(i);
        let c: E<'a, M> = container(column![
            container(Space::new()).width(Length::Fill).height(Length::Fixed(if fit.compact { 54.0 } else { 70.0 })).style(ui::boxed(Pal::mix(p.panel, p.accent, if on { 0.3 } else { 0.1 }), p.r(10.0), None)),
            tb(a, fit.s(15.0), p.text).wrapping(Wrapping::None),
            t(b, fit.s(12.0), p.muted).wrapping(Wrapping::None),
        ]
        .spacing(6.0))
        .padding(10.0)
        .width(Length::FillPortion(1))
        .style(ui::boxed(if on { Pal::mix(p.panel, p.accent, 0.16) } else { p.panel }, p.r(14.0), Some((if on { p.accent } else { p.line }, if on { 2.5 } else { 1.0 }))))
        .into();
        r = r.push(if on { hearth_ui::follow::focused(c) } else { c });
    }
    r.into()
}

/// A bar of how far something is (0..1).
pub fn meter<'a, M: 'a>(p: &Pal, frac: f32) -> E<'a, M> {
    crate::bar(p, frac.clamp(0.0, 1.0), 10.0, Length::Fill)
}

/// Lines with a green dot (what's kept safe, what's done).
pub fn ticks<'a, M: 'a>(p: &Pal, fit: Fit, lines: &[&str]) -> E<'a, M> {
    let mut c = Column::new().spacing(8.0);
    for l in lines {
        c = c.push(row![crate::dot(crate::GREEN, 10.0), t(l.to_string(), fit.s(17.0), p.text)].spacing(10.0).align_y(iced::Center));
    }
    c.into()
}

/// The tiles on the right, top to bottom.
pub fn tiles<'a, M: 'a>(ts: Vec<E<'a, M>>) -> E<'a, M> {
    let mut c = Column::new().spacing(16.0);
    for x in ts {
        c = c.push(x);
    }
    scrollable(c).height(Length::Fill).into()
}

/// What a press does in every controller view; the app handles the rest.
pub enum Did {
    /// LB / RB: go to this page.
    Page(usize),
    /// ⧉: close the app.
    Close,
    /// Up / Down moved the selection: return `hearth_ui::follow::follow()` so the page follows.
    Moved,
    /// Something for the app: A, B, X, Y, ◀ ▶, ☰.
    Press(Button),
}

/// The presses every view handles the same way: LB / RB between `pages`, Up / Down between `rows`, ⧉ closes.
pub fn press(look: &mut Look, b: Button, page: usize, pages: usize, rows: usize) -> Did {
    match b {
        Button::Lb | Button::Rb => {
            look.focus = 0;
            Did::Page(turn(page, pages, b == Button::Rb))
        }
        Button::View => Did::Close,
        Button::Up => {
            look.focus = look.focus.saturating_sub(1);
            Did::Moved
        }
        Button::Down => {
            if rows > 0 {
                look.focus = (look.focus + 1).min(rows - 1);
            }
            Did::Moved
        }
        _ => Did::Press(b),
    }
}

/// `m` after `secs` seconds (the notice going), without holding up the app.
pub fn after<M: Clone + Send + 'static>(secs: u64, m: M) -> iced::Task<M> {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        let _ = tx.send(());
    });
    iced::Task::perform(async move { rx.await.ok() }, move |_| m.clone())
}
