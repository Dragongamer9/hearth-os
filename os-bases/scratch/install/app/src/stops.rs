//! Every control has a name (the approved page's own: next, in-full, disk-0...) and is a *stop*: the keyboard, the
//! controller, the mouse and a finger all reach it the same way. Moving goes the way you press, to the nearest control
//! there (the page's own rule), so where each one is drawn is noted as it's drawn.

use crate::Msg;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{overlay, renderer, Clipboard, Shell};
use iced::{mouse, touch, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Press,
    /// Has to be held (erasing).
    Hold,
    /// A text field.
    Input,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone)]
struct Stop {
    name: String,
    kind: Kind,
    layer: u8,
    scroll: Option<&'static str>,
}

#[derive(Default)]
struct Reg {
    list: Vec<Stop>,
    layer: u8,
    scroll: Option<&'static str>,
    /// Where each was drawn, on the screen.
    at: HashMap<String, Rectangle>,
    boxes: HashMap<&'static str, Rectangle>,
}

thread_local! {
    static R: RefCell<Reg> = RefCell::new(Reg::default());
}

/// In a test's virtual PC (its start line has a test's shell) the app also says what can be reached and where it is, for the
/// test's pretend controller and finger. Nowhere else.
pub fn telling() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::fs::read_to_string("/proc/cmdline").is_ok_and(|c| c.contains("hearth.test.shell=")))
}

thread_local! {
    /// A control inside this one has taken the press (the eye in the password's field): it's that one's alone.
    static TAKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The view is made: which stops there are (told when it's another list than before).
pub fn made() {
    thread_local!(static TOLD: RefCell<String> = const { RefCell::new(String::new()) });
    if telling() {
        let now = names().join(" ");
        TOLD.with_borrow_mut(|t| {
            if *t != now {
                println!("here {now}");
                *t = now;
            }
        });
    }
}

/// Where a stop (or a scrolling area) is on the screen. Noted at every layout and drawing: what's scrolled out of sight is
/// never drawn, and has to be found all the same.
fn note(name: &str, area: bool, scroll: Option<&'static str>, b: Rectangle, viewport: &Rectangle) {
    R.with_borrow_mut(|r| {
        let (id, b) = match (area, scroll) {
            (true, Some(id)) => (id, b),
            // Inside a scrolling area the content's own places are given, and the part of it that shows.
            _ => (name, b - scroll.and_then(|id| r.boxes.get(id)).map(|a| Vector::new(viewport.x - a.x, viewport.y - a.y)).unwrap_or(Vector::ZERO)),
        };
        let was = if area { r.boxes.insert(scroll.unwrap_or(""), b) } else { r.at.insert(name.to_string(), b) };
        if telling() && was.is_none_or(|w| (w.x - b.x).abs() + (w.y - b.y).abs() + (w.width - b.width).abs() + (w.height - b.height).abs() > 0.5) {
            println!("stop {}{id} {:.0} {:.0} {:.0} {:.0} {}", if area { "=" } else { "" }, b.x, b.y, b.width, b.height, scroll.unwrap_or("-"));
        }
    });
}

/// A new view begins.
pub fn begin() {
    R.with_borrow_mut(|r| {
        r.list.clear();
        r.layer = 0;
        r.scroll = None;
    });
}

/// What's made from now on is on top of everything before: only the topmost layer's stops can be reached.
pub fn layer_up() {
    R.with_borrow_mut(|r| {
        r.layer += 1;
        r.scroll = None;
    });
}

/// The stops made by `f` are in the scrolling area `id`.
pub fn inside<T>(id: &'static str, f: impl FnOnce() -> T) -> T {
    let was = R.with_borrow_mut(|r| r.scroll.replace(id));
    let t = f();
    R.with_borrow_mut(|r| r.scroll = was);
    t
}

/// The names that can be reached now, in the order they're read.
pub fn names() -> Vec<String> {
    let mut v: Vec<String> = R.with_borrow(|r| r.list.iter().filter(|s| s.layer == r.layer).map(|s| s.name.clone()).collect());
    // Name, Tab, password, Tab, again: the eye comes after what's typed.
    if let (Some(e), Some(_)) = (v.iter().position(|n| n == "eye"), v.iter().position(|n| n == "in-pw2")) {
        let eye = v.remove(e);
        let i = v.iter().position(|n| n == "in-pw2").map_or(v.len(), |i| i + 1);
        v.insert(i, eye);
    }
    v
}

pub fn kind(name: &str) -> Option<Kind> {
    R.with_borrow(|r| r.list.iter().find(|s| s.name == name && s.layer == r.layer).map(|s| s.kind))
}

/// Where a stop is, and the scrolling area it's in.
#[cfg(test)]
pub fn place(name: &str) -> Option<(Rectangle, Option<Rectangle>)> {
    R.with_borrow(|r| {
        let s = r.list.iter().find(|s| s.name == name && s.layer == r.layer)?;
        Some((*r.at.get(name)?, s.scroll.and_then(|id| r.boxes.get(id).copied())))
    })
}

/// The nearest stop that way from `from` (the page's rule: how far along, and twice how far aside).
pub fn next(from: &str, dir: Dir) -> Option<String> {
    R.with_borrow(|r| {
        let c = r.at.get(from)?.center();
        let mut best: Option<(f32, &str)> = None;
        for s in r.list.iter().filter(|s| s.layer == r.layer && s.name != from) {
            let Some(q) = r.at.get(&s.name).map(|q| q.center()) else { continue };
            let (dx, dy) = (q.x - c.x, q.y - c.y);
            let (along, aside) = match dir {
                Dir::Up => (-dy, dx.abs()),
                Dir::Down => (dy, dx.abs()),
                Dir::Left => (-dx, dy.abs()),
                Dir::Right => (dx, dy.abs()),
            };
            let score = along + aside * 2.2;
            if along > 4.0 && best.is_none_or(|b| score < b.0) {
                best = Some((score, &s.name));
            }
        }
        best.map(|b| b.1.to_string())
    })
}

/// How far the scrolling area has to move for `name` to be seen: (area, across, down).
pub fn out_of_sight(name: &str) -> Option<(&'static str, f32, f32)> {
    R.with_borrow(|r| {
        let id = r.list.iter().find(|s| s.name == name)?.scroll?;
        let (b, s) = (r.boxes.get(id)?, r.at.get(name)?);
        let off = |from: f32, len: f32, lo: f32, size: f32| {
            if from < lo + 8.0 { from - lo - 8.0 } else if from + len > lo + size - 8.0 { (from + len - lo - size + 8.0).min(from - lo - 8.0) } else { 0.0 }
        };
        let (dx, dy) = (off(s.x, s.width, b.x, b.width), off(s.y, s.height, b.y, b.height));
        (dx.abs() > 0.5 || dy.abs() > 0.5).then_some((id, dx, dy))
    })
}

/// What one of the page's controls is told about.
#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    /// Pressed with a finger (true) or the mouse, not let go yet.
    Down(String, bool),
    /// Pressed and let go on it.
    Click(String, bool),
}

/// Makes `el` a stop. Every way of pressing it is one message with its name; what it does is the app's business.
pub fn stop<'a>(el: impl Into<Element<'a, Msg>>, name: impl Into<String>, kind: Kind) -> Element<'a, Msg> {
    let name = name.into();
    R.with_borrow_mut(|r| {
        let (layer, scroll) = (r.layer, r.scroll);
        r.list.push(Stop { name: name.clone(), kind, layer, scroll });
    });
    let (scroll, layer) = R.with_borrow(|r| (r.scroll, r.layer));
    Element::new(Mark { inner: el.into(), name, scroll, area: false, layer, grows: None })
}

/// A stop that's a little bigger while it has the focus (`on`), the page's way: 1.04 is 4 %. Only how it's drawn: what's around
/// it stays where it is.
pub fn grows<'a>(el: impl Into<Element<'a, Msg>>, name: impl Into<String>, kind: Kind, on: bool, to: f32) -> Element<'a, Msg> {
    let name = name.into();
    R.with_borrow_mut(|r| {
        let (layer, scroll) = (r.layer, r.scroll);
        r.list.push(Stop { name: name.clone(), kind, layer, scroll });
    });
    let (scroll, layer) = R.with_borrow(|r| (r.scroll, r.layer));
    Element::new(Mark { inner: el.into(), name, scroll, area: false, layer, grows: Some((on, to)) })
}

/// How long it takes (the page's .18s).
const GROW: f32 = 0.18;

/// Notes where something is that only the mouse uses (a test finds it by its name); no key or controller goes to it.
pub fn noted<'a>(el: impl Into<Element<'a, Msg>>, name: &str) -> Element<'a, Msg> {
    Element::new(Mark { inner: el.into(), name: name.into(), scroll: None, area: false, layer: u8::MAX, grows: None })
}

/// Notes where a scrolling area is.
pub fn area<'a>(el: impl Into<Element<'a, Msg>>, id: &'static str) -> Element<'a, Msg> {
    Element::new(Mark { inner: el.into(), name: String::new(), scroll: Some(id), area: true, layer: 0, grows: None })
}

/// Goes around everything: each event is handled where the mouse or the finger was when it happened. iced hands on what came in
/// while a picture was drawn all at once, with the place of the last of it: on a PC that draws slowly a whole slide of a
/// finger came as one, all of it where the finger ended, and nothing moved.
pub fn hands<'a>(el: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    Element::new(Hands(el.into()))
}

struct Hands<'a>(Element<'a, Msg>);

/// Where the mouse went last.
#[derive(Default)]
struct Mouse(Option<Point>);

impl Widget<Msg, Theme, Renderer> for Hands<'_> {
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.0.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Mouse>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Mouse::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.0));
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.0.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.0.as_widget_mut().operate(&mut tree.children[0], layout, renderer, op);
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.0.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Msg>, viewport: &Rectangle) {
        let last = tree.state.downcast_mut::<Mouse>();
        let at = match event {
            Event::Touch(touch::Event::FingerPressed { position, .. } | touch::Event::FingerMoved { position, .. } | touch::Event::FingerLifted { position, .. } | touch::Event::FingerLost { position, .. }) => Some(*position),
            Event::Mouse(e) => {
                match e {
                    mouse::Event::CursorMoved { position } => last.0 = Some(*position),
                    mouse::Event::CursorLeft => last.0 = None,
                    _ => {}
                }
                last.0
            }
            _ => None,
        };
        let cursor = at.map_or(cursor, mouse::Cursor::Available);
        self.0.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.0.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Msg, Theme, Renderer>> {
        self.0.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

struct Mark<'a> {
    inner: Element<'a, Msg>,
    name: String,
    scroll: Option<&'static str>,
    area: bool,
    layer: u8,
    grows: Option<(bool, f32)>,
}

/// What's pressed on it, and how far it has grown (0 to 1) and when that was last looked at.
#[derive(Default)]
struct Held(Option<(Point, bool)>, f32, Option<std::time::Instant>);

impl Held {
    /// Goes on growing (or back), up to `now`. Whether it isn't there yet.
    fn grow(&mut self, on: bool, now: std::time::Instant, reduced: bool) -> bool {
        let to = if on { 1.0 } else { 0.0 };
        if self.1 == to {
            self.2 = None;
            return false;
        }
        let gone = self.2.map(|t| now.saturating_duration_since(t).as_secs_f32()).unwrap_or(0.0);
        self.2 = Some(now);
        self.1 = if reduced { to } else if on { (self.1 + gone / GROW).min(1.0) } else { (self.1 - gone / GROW).max(0.0) };
        self.1 != to
    }
}

impl Widget<Msg, Theme, Renderer> for Mark<'_> {
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Held>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Held::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inner));
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.inner.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.inner.as_widget_mut().operate(&mut tree.children[0], layout, renderer, op);
    }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let b = layout.bounds();
        note(&self.name, self.area, self.scroll, b, viewport);
        let grown = self.grows.map_or(0.0, |g| hearth_ui::motion::ease(tree.state.downcast_ref::<Held>().1) * (g.1 - 1.0));
        if grown > 0.0 {
            use iced::advanced::Renderer as _;
            let c = b.center();
            let t = iced::Transformation::translate(c.x, c.y) * iced::Transformation::scale(1.0 + grown) * iced::Transformation::translate(-c.x, -c.y);
            renderer.with_transformation(t, |r| self.inner.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport));
        } else {
            self.inner.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        }
    }
    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Msg>, viewport: &Rectangle) {
        note(&self.name, self.area, self.scroll, layout.bounds(), viewport);
        // The drives are beside each other: an ordinary mouse's wheel goes through them too.
        let across = match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.area && self.scroll == Some("drives") => match *delta {
                mouse::ScrollDelta::Lines { x: 0.0, y } => Some(mouse::ScrollDelta::Lines { x: y, y: 0.0 }),
                mouse::ScrollDelta::Pixels { x: 0.0, y } => Some(mouse::ScrollDelta::Pixels { x: y, y: 0.0 }),
                _ => None,
            },
            _ => None,
        }
        .map(|delta| Event::Mouse(mouse::Event::WheelScrolled { delta }));
        let event = across.as_ref().unwrap_or(event);
        let before = TAKEN.replace(false);
        self.inner.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        let inside = TAKEN.replace(before || TAKEN.get());
        if let (Some((on, _)), Event::Window(iced::window::Event::RedrawRequested(now))) = (self.grows, event) {
            if tree.state.downcast_mut::<Held>().grow(on, *now, hearth_ui::motion::reduced()) {
                shell.request_redraw();
            }
        }
        if self.area || R.with_borrow(|r| r.layer != self.layer) {
            return;
        }
        let held = tree.state.downcast_mut::<Held>();
        // A finger's place is on the screen; inside a scrolling area everything else is counted in what's scrolled.
        let moved = self.scroll.and_then(|id| R.with_borrow(|r| r.boxes.get(id).copied())).map(|a| Vector::new(viewport.x - a.x, viewport.y - a.y)).unwrap_or(Vector::ZERO);
        let over = |p: &Point| layout.bounds().contains(*p) && viewport.contains(*p);
        let touched = |p: &Point| over(&(*p + moved));
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if !inside => {
                if let Some(p) = cursor.position().filter(over) {
                    TAKEN.set(true);
                    held.0 = Some((p, false));
                    shell.publish(Msg::Touch(Touch::Down(self.name.clone(), false)));
                }
            }
            Event::Touch(touch::Event::FingerPressed { position, .. }) if !inside && touched(position) => {
                TAKEN.set(true);
                held.0 = Some((*position, true));
                shell.publish(Msg::Touch(Touch::Down(self.name.clone(), true)));
            }
            Event::Touch(touch::Event::FingerMoved { position, .. }) => {
                // a finger that moves is scrolling, not pressing
                if held.0.is_some_and(|(p, _)| p.distance(*position) > 14.0) {
                    held.0 = None;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if held.0.take().is_some_and(|h| !h.1) && cursor.position().filter(over).is_some() {
                    shell.publish(Msg::Touch(Touch::Click(self.name.clone(), false)));
                }
            }
            Event::Touch(touch::Event::FingerLifted { position, .. }) => {
                if held.0.take().is_some_and(|h| h.1) && touched(position) {
                    shell.publish(Msg::Touch(Touch::Click(self.name.clone(), true)));
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) => held.0 = None,
            _ => {}
        }
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let i = self.inner.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer);
        if i == mouse::Interaction::None && !self.area && cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { i }
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, Msg, Theme, Renderer>> {
        self.inner.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_control_with_the_focus_grows_and_then_rests() {
        let (mut h, t) = (Held::default(), std::time::Instant::now());
        let at = |ms: u64| t + std::time::Duration::from_millis(ms);
        assert!(!h.grow(false, at(0), false), "without the focus nothing is drawn again");
        assert!(h.grow(true, at(0), false) && h.1 == 0.0);
        assert!(h.grow(true, at(90), false) && (h.1 - 0.5).abs() < 0.02);
        assert!(!h.grow(true, at(200), false) && h.1 == 1.0);
        assert!(!h.grow(true, at(5000), false), "and at rest nothing is drawn again");
        assert!(h.grow(false, at(5000), false) && h.grow(false, at(5090), false) && !h.grow(false, at(5300), false) && h.1 == 0.0);
        assert!(!h.grow(true, at(6000), true) && h.1 == 1.0, "Reduce motion: at once");
    }

    #[test]
    fn moving_goes_the_way_you_press() {
        begin();
        for (n, x, y) in [("look", 900.0, 30.0), ("next", 70.0, 650.0), ("lang", 260.0, 650.0), ("off", 480.0, 650.0)] {
            let _ = stop(iced::widget::space(), n, Kind::Press);
            R.with_borrow_mut(|r| r.at.insert(n.into(), Rectangle::new(Point::new(x, y), Size::new(100.0, 50.0))));
        }
        assert_eq!(next("next", Dir::Right).as_deref(), Some("lang"));
        assert_eq!(next("off", Dir::Left).as_deref(), Some("lang"));
        assert_eq!(next("off", Dir::Up).as_deref(), Some("look"));
        assert_eq!(next("next", Dir::Down), None);
        // with something on top, nothing under it can be reached
        layer_up();
        let _ = stop(iced::widget::space(), "m-ok", Kind::Press);
        assert_eq!(names(), ["m-ok"]);
        assert_eq!(kind("next"), None);
    }
}
