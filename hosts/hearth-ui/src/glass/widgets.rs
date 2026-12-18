//! The glass widgets: a panel, a button's glass (ui::glass_button), a tab bar whose selection is a liquid blob, a
//! slider whose thumb lifts into a lens and stretches with its motion, and a + that splits into drops.
//!
//! Their motion is adapted from rust-glass (https://github.com/MasterKPG/rust-glass: widgets/thumb.rs for the
//! thumb's lift and stretch, widgets/tab_bar.rs for the blob, widgets/button.rs SplitButton for the drops),
//! Copyright (c) 2026 Mohammad Amara, MIT License (THIRD-PARTY.md in this folder).
//!
//! Each one draws its glass with iced's custom shader primitive (engine.rs) and then its content in a layer above it,
//! so labels stay sharp on the glass. Light at rest: springs are stepped only on frames iced draws, and a widget asks
//! for the next frame only while one of its springs still moves. Reduce motion: they arrive at once, no stretch.
//! `HEARTH_GLASS_POSE=0..1` holds every glass widget in one moment of its motion, for CI's close-up pictures.

use super::engine::{self, Back, Corner, Glass, Material, Shape};
use super::{base, body, look, Quality};
use crate::motion::{self, rubber_band, Spring, Tuning};
use crate::theme::Pal;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::Renderer as _;
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{tree, Tree};
use iced::advanced::{overlay, renderer, Clipboard, Renderer as _, Shell, Widget};
use iced::widget::{container, row, Shader};
use iced::{mouse, touch, window, Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::Instant;

/// CI's close-ups: every glass widget held at this moment of its motion.
pub fn pose() -> Option<f32> {
    static P: OnceLock<Option<f32>> = OnceLock::new();
    *P.get_or_init(|| std::env::var("HEARTH_GLASS_POSE").ok().and_then(|v| v.trim().parse::<f32>().ok()).map(|v| v.clamp(0.0, 1.0)))
}

/// Draws `g` around `bounds` (plus its margin) with iced's shader primitive.
fn draw_glass(renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, g: Glass, bounds: Rectangle, cursor: mouse::Cursor, viewport: &Rectangle) {
    let outer = bounds.expand(g.margin);
    let node = layout::Node::new(outer.size()).move_to(outer.position());
    let el: Element<'static, ()> = Shader::new(engine::Once(RefCell::new(Some(g)))).width(Length::Fill).height(Length::Fill).into();
    let t = Tree::new(&el);
    el.as_widget().draw(&t, renderer, theme, style, Layout::new(&node), cursor, viewport);
}

/// The time since the last frame (seconds), and the next frame's start.
#[derive(Debug, Default, Clone, Copy)]
struct Clock {
    last: Option<Instant>,
}

impl Clock {
    fn dt(&mut self, now: Instant) -> f32 {
        let dt = self.last.map(|l| now.saturating_duration_since(l).as_secs_f32()).unwrap_or(1.0 / 60.0);
        self.last = Some(now);
        dt.clamp(0.0, 0.1)
    }
    fn rest(&mut self) {
        self.last = None;
    }
}

fn local(bounds: Rectangle, p: Point) -> Point {
    Point::new(p.x - bounds.x, p.y - bounds.y)
}

fn pointer(event: &Event, cursor: mouse::Cursor) -> Option<Point> {
    match event {
        Event::Touch(touch::Event::FingerPressed { position, .. } | touch::Event::FingerMoved { position, .. } | touch::Event::FingerLifted { position, .. }) => Some(*position),
        _ => cursor.position(),
    }
}

fn pressed(e: &Event) -> bool {
    matches!(e, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }))
}
fn released(e: &Event) -> bool {
    matches!(e, Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }))
}
fn moved(e: &Event) -> bool {
    matches!(e, Event::Mouse(mouse::Event::CursorMoved { .. }) | Event::Touch(touch::Event::FingerMoved { .. }))
}
fn frame(e: &Event) -> Option<Instant> {
    match e {
        Event::Window(window::Event::RedrawRequested(now)) => Some(*now),
        _ => None,
    }
}

// ------------------------------------------------------------------ the thumb (rust-glass widgets/thumb.rs)

/// How a drop gives way to acceleration (rust-glass ThumbFlex).
#[derive(Debug, Clone, Copy)]
pub struct Flex {
    pub chase: Tuning,
    pub amount: f32,
    pub at: f32,
    pub settle: Tuning,
}

impl Flex {
    pub const THUMB: Flex = Flex { chase: Tuning::new(0.628, 0.5), amount: 0.159, at: 2.4, settle: Tuning::new(0.36, 0.76) };
    pub const BLOB: Flex = Flex { chase: Tuning::new(0.42, 0.90), amount: 0.16, at: 2.3, settle: Tuning::new(0.20, 0.95) };
}

/// A thumb: where it is, how lifted, and its smoothed acceleration that shapes it.
#[derive(Debug, Default, Clone, Copy)]
pub struct Thumb {
    pub pos: Spring,
    pub lift: Spring,
    chase: Spring,
}

/// One frame of a thumb: its size (stretched), lift and the light's bend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbFrame {
    pub size: Size,
    pub lift: f32,
    pub bend: f32,
    pub moving: bool,
}

impl Thumb {
    pub fn at(pos: f32) -> Thumb {
        Thumb { pos: Spring::new(pos), lift: Spring::new(0.0), chase: Spring::new(0.0) }
    }

    /// One step (rust-glass Thumb::step_flex): `raised` keeps it lifted; `rest` and `lifted` are its sizes. The
    /// stretch keeps its area (width × height) and is none with Reduce motion.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, target: f32, follow: Tuning, raised: bool, rest: Size, lifted: Size, flex: Flex, dt: f32, reduced: bool) -> ThumbFrame {
        if reduced {
            self.pos.set(target);
            self.lift.set(if raised { 1.0 } else { 0.0 });
            self.chase.set(0.0);
            let l = self.lift.value;
            return ThumbFrame { size: lerp_size(rest, lifted, l), lift: l, bend: 0.0, moving: false };
        }
        let mut moving = self.pos.step_within(target, follow, dt, 0.01);
        let far = (self.pos.value - target).abs() > rest.width * 0.18;
        let up = raised || (far && self.lift.value > 0.3);
        let t = if up { Tuning::new(0.27, 0.72) } else { flex.settle };
        moving |= self.lift.step(if up { 1.0 } else { 0.0 }, t, dt);
        let lift = self.lift.value.max(0.0);
        let b = lerp_size(rest, lifted, lift);
        let stretch = b.width.max(b.height) * flex.amount / (flex.at * 1000.0) * (0.2 + 0.8 * lift.min(1.0));
        let rate = std::f32::consts::TAU / flex.chase.response.max(0.01);
        let precision = 0.01 / (stretch * rate).max(1e-6);
        moving |= self.chase.step_within(self.pos.velocity, flex.chase, dt, precision);
        let u = self.chase.velocity / 1000.0;
        let s = flex.amount * (u / flex.at).tanh();
        let w = 1.0 + s * (0.2 + 0.8 * lift.min(1.0));
        ThumbFrame { size: Size::new(b.width * w, b.height / w), lift, bend: (self.pos.velocity / 1800.0).clamp(-0.35, 0.35), moving }
    }
}

fn lerp_size(a: Size, b: Size, t: f32) -> Size {
    Size::new(a.width + (b.width - a.width) * t, a.height + (b.height - a.height) * t)
}

fn centered(c: Point, s: Size) -> Rectangle {
    Rectangle::new(Point::new(c.x - s.width * 0.5, c.y - s.height * 0.5), s)
}

// ------------------------------------------------------------------ the panel and the button's glass

#[derive(Debug, Default)]
struct BoxState {
    press: Spring,
    hover: Spring,
    at: Point,
    down: bool,
    over: bool,
    clock: Clock,
}

/// Glass behind content: a panel, or a button's (with its press: it swells a little, lights where it's touched and
/// springs back).
pub(crate) struct GlassBox<'a, M> {
    pub content: Element<'a, M>,
    pub p: Pal,
    pub q: Quality,
    pub corner: Corner,
    pub tint: Color,
    pub material: Material,
    pub button: bool,
}

impl<M> Widget<M, Theme, Renderer> for GlassBox<'_, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<BoxState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(BoxState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, op);
    }
    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }
    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        if !self.button {
            return;
        }
        let st = tree.state.downcast_mut::<BoxState>();
        let b = layout.bounds();
        if let Some(now) = frame(event) {
            let dt = st.clock.dt(now);
            let m = st.press.step(if st.down { 1.0 } else { 0.0 }, Tuning::new(0.30, 0.74), dt) | st.hover.step(if st.over { 1.0 } else { 0.0 }, Tuning::SNAP, dt);
            if m {
                shell.request_redraw();
            } else {
                st.clock.rest();
            }
            return;
        }
        let over = pointer(event, cursor).is_some_and(|p| b.contains(p) && viewport.contains(p));
        let (down, hov) = if pressed(event) && over {
            st.at = local(b, pointer(event, cursor).unwrap_or(b.center()));
            (true, true)
        } else if released(event) || matches!(event, Event::Window(window::Event::Unfocused)) {
            (false, over)
        } else if moved(event) || matches!(event, Event::Mouse(mouse::Event::CursorLeft)) {
            (st.down && over, over)
        } else {
            return;
        };
        if down != st.down || hov != st.over {
            st.down = down;
            st.over = hov;
            if motion::reduced_cached() {
                st.press.set(if down { 1.0 } else { 0.0 });
                st.hover.set(if hov { 1.0 } else { 0.0 });
            }
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let st = tree.state.downcast_ref::<BoxState>();
        let b = layout.bounds();
        if !engine::broken() {
            let (press, hover) = match pose() {
                Some(t) if self.button => (t, 1.0),
                _ => (st.press.value.max(0.0), st.hover.value.clamp(0.0, 1.0)),
            };
            let (sx, sy) = (1.0 + 0.04 * press, 1.0 + 0.03 * press);
            let size = Size::new(b.width * sx, b.height * sy);
            let rect = centered(Point::new(b.width * 0.5, b.height * 0.5), size);
            let mut g = base(&self.p, vec![Shape { rect, corner: self.corner, tint: self.tint }], self.material, self.q);
            g.margin = (self.material.shadow_radius * 0.9 + self.material.shadow_y).ceil();
            if self.button {
                g.brightness = 0.02 * hover + 0.03 * press;
                let at = if pose().is_some() { Point::new(b.width * 0.35, b.height * 0.4) } else { st.at };
                g.glow = (press > 0.01).then(|| (at, press * if self.p.dark { 0.35 } else { 0.5 }, b.width.max(b.height) * 0.7));
            }
            draw_glass(renderer, theme, style, g, b, cursor, viewport);
        }
        renderer.with_layer(*viewport, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport));
    }
}

/// A glass panel (cards, dialogs, bars): the container's own background gives way to the glass while it's drawn on
/// the graphics card; otherwise the container is exactly as the caller styled it (today's look).
pub fn panel<'a, M: 'a>(p: &Pal, inner: container::Container<'a, M>, radius: f32) -> Element<'a, M> {
    let Some(q) = super::active() else { return inner.into() };
    let l = look();
    let (c, k) = body(p, &l);
    Element::new(GlassBox {
        content: inner.style(|_: &Theme| container::Style::default()).into(),
        p: *p,
        q,
        corner: Corner::Radius(p.r(radius)),
        tint: Pal::a(c, k),
        material: Material::THICK,
        button: false,
    })
}

/// A button's glass (used by ui::glass_button): `tint` at `strength`, a capsule or rounded corners.
pub(crate) fn button_glass<'a, M: 'a>(p: &Pal, q: Quality, inner: Element<'a, M>, tint: Color, strength: f32, radius: f32) -> Element<'a, M> {
    Element::new(GlassBox { content: inner, p: *p, q, corner: Corner::Radius(radius), tint: Pal::a(tint, strength), material: Material::REGULAR, button: true })
}

// ------------------------------------------------------------------ the tab bar (rust-glass widgets/tab_bar.rs)

#[derive(Debug, Default)]
struct TabState {
    thumb: Option<Thumb>,
    f: Option<ThumbFrame>,
    sel: usize,
    down: bool,
    grab: Option<f32>,
    drag_x: Option<f32>,
    press_x: f32,
    dragged: bool,
    clock: Clock,
}

/// A tab bar on glass whose selection is a liquid blob: at rest a soft shade on the bar; when you pick another tab it
/// lifts into a clear blob that travels there, stretching with its speed and settling without a wobble; you can drag
/// it along the bar and let go on a tab. The blob bends the bar's own rim, with colour at its edges (glass over glass).
pub struct Tabs<'a, M> {
    content: Element<'a, M>,
    n: usize,
    selected: usize,
    on: Box<dyn Fn(usize) -> M + 'a>,
    p: Pal,
    q: Quality,
}

/// The tab bar: `cells` are the tabs' labels (not buttons: the bar handles the clicks), `selected` the one picked.
/// Only for when [`super::active`] says the glass is drawn; callers keep their own tabs otherwise.
pub fn tabs<'a, M: 'a>(p: &Pal, q: Quality, cells: Vec<Element<'a, M>>, selected: usize, height: f32, on: impl Fn(usize) -> M + 'a) -> Element<'a, M> {
    let n = cells.len();
    let r = row(cells.into_iter().map(|c| container(c).center_y(Length::Fill).into())).spacing(2.0).padding(4.0).height(Length::Fixed(height));
    Element::new(Tabs { content: r.into(), n, selected, on: Box::new(on), p: *p, q })
}

impl<M> Tabs<'_, M> {
    fn cells(layout: Layout<'_>) -> Vec<Rectangle> {
        let b = layout.bounds();
        layout.children().map(|c| {
            let r = c.bounds();
            Rectangle::new(Point::new(r.x - b.x, r.y - b.y), r.size())
        }).collect()
    }
}

impl<M> Widget<M, Theme, Renderer> for Tabs<'_, M> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TabState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(TabState::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }
    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let st = tree.state.downcast_mut::<TabState>();
        let b = layout.bounds();
        let cells = Self::cells(layout);
        if cells.is_empty() {
            return;
        }
        let sel = self.selected.min(cells.len() - 1);
        let home = cells[sel].center_x();
        let reduced = motion::reduced_cached();
        let th = st.thumb.get_or_insert_with(|| Thumb::at(home));
        if st.sel != sel {
            // picked from outside (a click, LB / RB): the blob lifts and travels
            st.sel = sel;
            if th.lift.value < 0.3 && !reduced {
                th.lift.value = 0.31;
            }
            shell.request_redraw();
        }
        let nearest = |x: f32| cells.iter().enumerate().min_by(|a, b2| (a.1.center_x() - x).abs().total_cmp(&(b2.1.center_x() - x).abs())).map(|c| c.0).unwrap_or(0);
        if let Some(now) = frame(event) {
            let dt = st.clock.dt(now);
            let rest = Size::new(cells[sel].width, cells[sel].height);
            let lifted = Size::new(rest.width * 1.3, rest.height * 1.42);
            let target = st.drag_x.unwrap_or(home);
            let follow = if st.drag_x.is_some() { Tuning::new(0.12, 0.94) } else { Tuning::new(0.30, 0.90) };
            let f = th.step(target, follow, st.down && st.grab.is_some(), rest, lifted, Flex::BLOB, dt, reduced);
            st.f = Some(f);
            if f.moving {
                shell.request_redraw();
            } else {
                st.clock.rest();
            }
            return;
        }
        let Some(pt) = pointer(event, cursor) else { return };
        let x = pt.x - b.x;
        if pressed(event) && b.contains(pt) && viewport.contains(pt) {
            st.down = true;
            st.press_x = x;
            st.dragged = false;
            st.grab = ((x - th.pos.value).abs() < cells[sel].width * 0.6).then_some(x - th.pos.value);
            shell.capture_event();
            shell.request_redraw();
        } else if moved(event) && st.down {
            if let Some(off) = st.grab {
                let (lo, hi) = (cells[0].center_x(), cells[cells.len() - 1].center_x());
                let want = x - off;
                st.drag_x = Some(want.clamp(lo, hi) + rubber_band(want - want.clamp(lo, hi), 10.0));
                st.dragged |= (x - st.press_x).abs() > 4.0;
                shell.request_redraw();
            }
        } else if released(event) && st.down {
            st.down = false;
            let pick = if st.grab.is_some() && st.dragged { nearest(st.drag_x.unwrap_or(home)) } else if b.contains(pt) { nearest(x) } else { sel };
            st.grab = None;
            st.drag_x = None;
            if pick != sel {
                shell.publish((self.on)(pick));
            }
            shell.capture_event();
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let st = tree.state.downcast_ref::<TabState>();
        let b = layout.bounds();
        let cells = Self::cells(layout);
        if !engine::broken() && !cells.is_empty() && self.n > 0 {
            let sel = self.selected.min(cells.len() - 1);
            let rest = Size::new(cells[sel].width, cells[sel].height);
            let (x, f) = match pose() {
                Some(t) => {
                    // halfway to the next tab, lifted and stretched by its speed
                    let to = cells[(sel + 1).min(cells.len() - 1)].center_x();
                    let x = cells[sel].center_x() + (to - cells[sel].center_x()) * t;
                    let w = 1.0 + 0.16 * (std::f32::consts::PI * t).sin();
                    let l = Size::new(rest.width * 1.3, rest.height * 1.42);
                    (x, ThumbFrame { size: Size::new(l.width * w, l.height / w), lift: 1.0, bend: 0.2, moving: true })
                }
                None => (
                    st.thumb.map(|t| t.pos.value).unwrap_or(cells[sel].center_x()),
                    st.f.unwrap_or(ThumbFrame { size: rest, lift: 0.0, bend: 0.0, moving: false }),
                ),
            };
            let l = look();
            let (c, k) = body(&self.p, &l);
            let lift = f.lift.clamp(0.0, 1.0);
            let mid = b.height * 0.5;
            let blob = centered(Point::new(x, mid), f.size);
            // a light milky body while lifted, so the blob reads on dark looks too (rust-glass's veil)
            let milk = if self.p.dark { Pal::a(Color::from_rgb(0.30, 0.30, 0.30), 0.30 * lift) } else { Pal::a(Color::WHITE, 0.35 * lift) };
            let mut g = base(&self.p, vec![Shape { rect: blob, corner: Corner::Capsule, tint: milk }], Material::BLOB, self.q);
            g.opacity = lift;
            g.light_bend = f.bend;
            g.paint_backdrop = true;
            g.lower = (k, 0.5, super::blur_points(&l, 4.0));
            // the selection at rest: a shade of the bar (darker on dark glass), fading as the blob lifts
            let shade = if self.p.dark { Pal::a(Color::BLACK, 0.42) } else { Pal::a(Color::BLACK, 0.09) };
            let pill = centered(Point::new(x, mid), Size::new(rest.width, rest.height));
            g.backs = vec![
                Back { rect: Rectangle::new(Point::ORIGIN, b.size()), corner: Corner::Capsule, color: Pal::a(c, 1.0), lower: true },
                Back { rect: pill, corner: Corner::Capsule, color: Pal::a(shade, shade.a * (1.0 - lift * 1.5).max(0.0)), lower: false },
            ];
            g.margin = 16.0;
            draw_glass(renderer, theme, style, g, b, cursor, viewport);
        }
        renderer.with_layer(*viewport, |r| self.content.as_widget().draw(&tree.children[0], r, theme, style, layout, cursor, viewport));
    }
}

// ------------------------------------------------------------------ the slider (rust-glass widgets/slider.rs, thumb.rs)

#[derive(Debug, Default)]
struct SlideState {
    thumb: Option<Thumb>,
    f: Option<ThumbFrame>,
    down: bool,
    drag_x: Option<f32>,
    clock: Clock,
}

/// A slider on glass: an opaque knob at rest that lifts into a clear lens while held, bending the track under it with
/// colour at its rim, and stretching with how fast it's moved.
pub struct Slider<'a, M> {
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on: Box<dyn Fn(f32) -> M + 'a>,
    p: Pal,
    q: Quality,
    width: f32,
}

const SLIDE_H: f32 = 32.0;
const KNOB: Size = Size::new(38.0, 24.0);
const LENS: Size = Size::new(50.0, 32.0);

/// The glass slider (Settings' sliders use it while the glass is drawn: kit::slide).
pub fn slider<'a, M: 'a>(p: &Pal, q: Quality, range: std::ops::RangeInclusive<f32>, value: f32, step: f32, width: f32, on: impl Fn(f32) -> M + 'a) -> Element<'a, M> {
    Element::new(Slider { range, value, step, on: Box::new(on), p: *p, q, width })
}

impl<M> Slider<'_, M> {
    fn x_of(&self, v: f32, w: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = if hi > lo { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
        KNOB.width * 0.5 + t * (w - KNOB.width)
    }
    fn v_of(&self, x: f32, w: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = ((x - KNOB.width * 0.5) / (w - KNOB.width).max(1.0)).clamp(0.0, 1.0);
        let v = lo + t * (hi - lo);
        if self.step > 0.0 { (lo + ((v - lo) / self.step).round() * self.step).clamp(lo, hi) } else { v }
    }
}

impl<M> Widget<M, Theme, Renderer> for Slider<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(SLIDE_H))
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SlideState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(SlideState::default())
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fixed(self.width), Length::Fixed(SLIDE_H))
    }
    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Grab } else { mouse::Interaction::None }
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let st = tree.state.downcast_mut::<SlideState>();
        let b = layout.bounds();
        let home = self.x_of(self.value, b.width);
        let reduced = motion::reduced_cached();
        let th = st.thumb.get_or_insert_with(|| Thumb::at(home));
        if let Some(now) = frame(event) {
            let dt = st.clock.dt(now);
            let target = st.drag_x.unwrap_or(home);
            let k = (KNOB.height / 24.0).clamp(1.0, 3.0);
            let flex = Flex { at: Flex::THUMB.at * k, ..Flex::THUMB };
            let f = th.step(target, Tuning::new(0.085, 0.95), st.down, KNOB, LENS, flex, dt, reduced);
            st.f = Some(f);
            if f.moving {
                shell.request_redraw();
            } else {
                st.clock.rest();
            }
            return;
        }
        if (th.pos.value - home).abs() > 0.01 && !st.down {
            shell.request_redraw();
        }
        let Some(pt) = pointer(event, cursor) else { return };
        let x = pt.x - b.x;
        let (lo, hi) = (KNOB.width * 0.5, b.width - KNOB.width * 0.5);
        if pressed(event) && b.contains(pt) && viewport.contains(pt) {
            st.down = true;
            st.drag_x = Some(x.clamp(lo, hi));
            shell.publish((self.on)(self.v_of(x, b.width)));
            shell.capture_event();
            shell.request_redraw();
        } else if moved(event) && st.down {
            st.drag_x = Some(x.clamp(lo, hi) + rubber_band(x - x.clamp(lo, hi), 8.0));
            let v = self.v_of(x, b.width);
            if (v - self.value).abs() > f32::EPSILON {
                shell.publish((self.on)(v));
            }
            shell.request_redraw();
        } else if released(event) && st.down {
            st.down = false;
            st.drag_x = None;
            shell.capture_event();
            shell.request_redraw();
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let st = tree.state.downcast_ref::<SlideState>();
        let b = layout.bounds();
        let p = self.p;
        let home = self.x_of(self.value, b.width);
        let (x, f) = match pose() {
            Some(t) => (home, ThumbFrame { size: Size::new(LENS.width * (1.0 + 0.12 * t), LENS.height / (1.0 + 0.12 * t)), lift: t, bend: 0.15 * t, moving: true }),
            None => (st.thumb.map(|t| t.pos.value).unwrap_or(home), st.f.unwrap_or(ThumbFrame { size: KNOB, lift: 0.0, bend: 0.0, moving: false })),
        };
        let mid = b.height * 0.5;
        let track = Pal::mix(p.panel2, p.text, if p.dark { 0.16 } else { 0.12 });
        if engine::broken() {
            // the graphics card refused the glass: a plain track and knob, still usable
            let mut q = |r: Rectangle, c: Color, rad: f32| renderer.fill_quad(renderer::Quad { bounds: r, border: iced::border::rounded(rad), ..Default::default() }, c);
            q(Rectangle::new(Point::new(b.x, b.y + mid - 3.0), Size::new(b.width, 6.0)), track, 3.0);
            q(Rectangle::new(Point::new(b.x, b.y + mid - 3.0), Size::new(x, 6.0)), p.accent, 3.0);
            q(Rectangle::new(Point::new(b.x + x - KNOB.width * 0.5, b.y + mid - KNOB.height * 0.5), KNOB), Color::WHITE, KNOB.height * 0.5);
            return;
        }
        let t = f.lift.clamp(0.0, 1.0);
        let m = Material::KNOB.lerp(&Material::LENS, t);
        let knob = Pal::a(Color::WHITE, (1.0 - t * 1.35).max(0.0).powf(1.2));
        let mut g = base(&p, vec![Shape { rect: centered(Point::new(x, mid), f.size), corner: Corner::Capsule, tint: knob }], m, self.q);
        // the knob turns clear early in the lift; the lens keeps growing after
        g.material.blur = 9.0 + (m.blur - 9.0) * (t * 1.1).min(1.0);
        g.material.tint_follow = 0.0;
        g.light_bend = f.bend;
        g.paint_backdrop = true;
        g.ambient = None;
        // what the lens bends where there's no track: the glass row it usually sits on (only the track and fill are
        // painted beside it)
        let (rc, rk) = body(&p, &look());
        let row_c = Pal::mix(p.bg, rc, rk);
        g.bg = (row_c, row_c);
        g.backs = vec![
            Back { rect: Rectangle::new(Point::new(0.0, mid - 3.0), Size::new(b.width, 6.0)), corner: Corner::Capsule, color: track, lower: false },
            Back { rect: Rectangle::new(Point::new(0.0, mid - 3.0), Size::new(x.max(6.0), 6.0)), corner: Corner::Capsule, color: p.accent, lower: false },
        ];
        g.margin = 12.0;
        // a see-through backdrop keeps the page behind the track; the lens bends the track and fill
        g.body_alpha = 1.0;
        draw_glass(renderer, theme, style, g, b, cursor, viewport);
    }
}

// ------------------------------------------------------------------ the + that splits into drops (rust-glass SplitButton)

/// One drop: its words, colour and what picking it does.
pub struct DropItem<M> {
    pub label: String,
    pub color: Color,
    pub on: M,
}

#[derive(Debug, Default)]
struct DropState {
    open: bool,
    t: Vec<Spring>,
    rot: Spring,
    clock: Clock,
    wide: bool,
}

/// A round + on glass that splits into drops, one per action: they pull apart like liquid, each a little after the
/// one before, and fuse back into the + when it closes. Picking one does its action and closes it.
pub struct Drops<'a, M> {
    items: Vec<DropItem<M>>,
    p: Pal,
    q: Quality,
    enabled: bool,
    _l: std::marker::PhantomData<&'a ()>,
}

const DROP_D: f32 = 34.0;
const DROP_GAP: f32 = 8.0;

pub fn drops<'a, M: Clone + 'a>(p: &Pal, q: Quality, items: Vec<DropItem<M>>, enabled: bool) -> Element<'a, M> {
    Element::new(Drops { items: items.into_iter().take(engine::MAX_SHAPES - 1).collect(), p: *p, q, enabled, _l: std::marker::PhantomData })
}

impl<M> Drops<'_, M> {
    fn widths(&self) -> Vec<f32> {
        self.items.iter().map(|d| (d.label.chars().count() as f32 * 7.4 + 26.0).max(DROP_D)).collect()
    }
    fn full(&self) -> f32 {
        DROP_D + self.widths().iter().map(|w| w + DROP_GAP).sum::<f32>()
    }
    /// Each drop's rectangle (points from the widget's top left) at opening `t`.
    fn rects(&self, ts: &[f32]) -> Vec<Rectangle> {
        let mut x = DROP_D + DROP_GAP;
        self.widths()
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let t = ts.get(i).copied().unwrap_or(0.0);
                let cx = DROP_D * 0.5 + (x + w * 0.5 - DROP_D * 0.5) * t;
                x += w + DROP_GAP;
                let k = 0.45 + 0.55 * t.clamp(0.0, 1.0);
                let s = Size::new((DROP_D + (w - DROP_D) * t.clamp(0.0, 1.0)) * k, DROP_D * k);
                centered(Point::new(cx, DROP_D * 0.5), s)
            })
            .collect()
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Drops<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(DROP_D))
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DropState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(DropState::default())
    }
    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        // as wide as the open drops while they're out (or held open for a picture), else just the +
        let wide = tree.state.downcast_ref::<DropState>().wide || pose().is_some_and(|t| t > 0.0);
        let w = if wide { self.full() } else { DROP_D };
        layout::atomic(limits, Length::Fixed(w), Length::Fixed(DROP_D))
    }
    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if self.enabled && cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        let st = tree.state.downcast_mut::<DropState>();
        let b = layout.bounds();
        let n = self.items.len();
        st.t.resize(n, Spring::new(0.0));
        if let Some(now) = frame(event) {
            let dt = st.clock.dt(now);
            let reduced = motion::reduced_cached();
            let goal = if st.open { 1.0 } else { 0.0 };
            let mut m = false;
            for (i, s) in st.t.iter_mut().enumerate() {
                if reduced {
                    s.set(goal);
                } else {
                    m |= s.step(goal, Tuning::new(0.40 + 0.055 * i as f32, 0.72), dt);
                }
            }
            if reduced { st.rot.set(goal) } else { m |= st.rot.step(goal, Tuning::BOUNCY, dt) }
            if m {
                shell.request_redraw();
            } else {
                st.clock.rest();
                if !st.open && st.wide {
                    // closed and home: the bar gets its room back
                    st.wide = false;
                    shell.invalidate_layout();
                }
            }
            return;
        }
        if !self.enabled || !released(event) {
            if pressed(event) && pointer(event, cursor).is_some_and(|p| b.contains(p) && viewport.contains(p)) && self.enabled {
                shell.capture_event();
            }
            return;
        }
        let Some(pt) = pointer(event, cursor) else { return };
        if !b.contains(pt) || !viewport.contains(pt) {
            return;
        }
        let at = local(b, pt);
        if Rectangle::new(Point::ORIGIN, Size::new(DROP_D, DROP_D)).contains(at) {
            st.open = !st.open;
            if st.open && !st.wide {
                st.wide = true;
                shell.invalidate_layout();
            }
        } else if st.open {
            let ts: Vec<f32> = st.t.iter().map(|s| s.value).collect();
            if let Some(i) = self.rects(&ts).iter().position(|r| r.contains(at)) {
                shell.publish(self.items[i].on.clone());
                st.open = false;
            }
        }
        shell.capture_event();
        shell.request_redraw();
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        let st = tree.state.downcast_ref::<DropState>();
        let b = layout.bounds();
        let p = self.p;
        let n = self.items.len();
        let ts: Vec<f32> = match pose() {
            Some(t) => (0..n).map(|i| (t * 1.25 - 0.08 * i as f32).clamp(0.0, 1.0)).collect(),
            None => (0..n).map(|i| st.t.get(i).map(|s| s.value).unwrap_or(0.0)).collect(),
        };
        let rot = pose().unwrap_or(st.rot.value);
        let rects = self.rects(&ts);
        let (lead, tail) = ts.iter().fold((0.0f32, 1.0f32), |(a, b2), t| (a.max(t.clamp(0.0, 1.0)), b2.min(t.clamp(0.0, 1.0))));
        let sm = |a: f32, b2: f32, x: f32| {
            let t = ((x - a) / (b2 - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        if !engine::broken() {
            let l = look();
            let (c, k) = body(&p, &l);
            let mut shapes = vec![Shape { rect: Rectangle::new(Point::ORIGIN, Size::new(DROP_D, DROP_D)), corner: Corner::Capsule, tint: Pal::a(c, k * 0.6) }];
            for (i, r) in rects.iter().enumerate() {
                shapes.push(Shape { rect: *r, corner: Corner::Capsule, tint: Pal::a(self.items[i].color, 0.62 * ts[i].clamp(0.0, 1.0)) });
            }
            let mut g = base(&p, shapes, Material::REGULAR, self.q);
            // drops pull on each other only while they move: none inside the +, none once apart
            g.fuse = 22.0 * sm(0.0, 0.25, lead) * (1.0 - sm(0.55, 0.96, tail));
            g.margin = 18.0;
            if !self.enabled {
                g.opacity = 0.5;
            }
            draw_glass(renderer, theme, style, g, b, cursor, viewport);
        }
        renderer.with_layer(*viewport, |r| {
            let ink = if self.enabled { p.text } else { p.muted };
            let txt = |r: &mut Renderer, s: &str, size: f32, at: Point, c: Color| {
                r.fill_text(
                    iced::advanced::Text {
                        content: s.to_string(),
                        bounds: Size::new(200.0, size * 1.4),
                        size: Pixels(size),
                        line_height: iced::advanced::text::LineHeight::default(),
                        font: crate::app::INTER,
                        align_x: iced::advanced::text::Alignment::Center,
                        align_y: iced::alignment::Vertical::Center,
                        shaping: iced::advanced::text::Shaping::Basic,
                        wrapping: iced::advanced::text::Wrapping::None,
                    },
                    Point::new(b.x + at.x, b.y + at.y),
                    c,
                    *viewport,
                );
            };
            // the + turns into a × as it opens
            let rot = rot.clamp(0.0, 1.0);
            txt(r, "+", 22.0, Point::new(DROP_D * 0.5, DROP_D * 0.5 - 1.0), Pal::a(ink, 1.0 - rot));
            txt(r, "×", 20.0, Point::new(DROP_D * 0.5, DROP_D * 0.5 - 1.0), Pal::a(ink, rot));
            for (i, d) in self.items.iter().enumerate() {
                let k = ((ts[i] - 0.35) / 0.5).clamp(0.0, 1.0);
                if k > 0.0 {
                    txt(r, &d.label, 13.0 * (0.8 + 0.2 * k), rects[i].center(), Pal::a(Color::WHITE, k));
                }
            }
        });
    }
}

// ------------------------------------------------------------------ a picture of glass (Settings' Glass preview)

/// A fixed-size picture: `glass` over its own backdrop shapes (drawn with it), nothing to press.
pub struct Picture {
    glass: Glass,
    size: Size,
}

/// Glass over shapes it draws itself (paint_backdrop): Settings › Personalization › Glass's preview, so what the
/// Blur and See through sliders do shows on real glass.
pub fn picture<'a, M: 'a>(glass: Glass, width: f32, height: f32) -> Element<'a, M> {
    Element::new(Picture { glass, size: Size::new(width, height) })
}

impl<M> Widget<M, Theme, Renderer> for Picture {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }
    fn draw(&self, _: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        if engine::broken() {
            return;
        }
        draw_glass(renderer, theme, style, self.glass.clone(), layout.bounds(), cursor, viewport);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(path: impl Fn(f32) -> f32, n: usize, flex: Flex, rest: Size, lifted: Size) -> Vec<Size> {
        let mut th = Thumb::at(path(0.0));
        (0..n).map(|i| th.step(path(i as f32 / 60.0), Tuning::new(0.085, 0.95), true, rest, lifted, flex, 1.0 / 60.0, false).size).collect()
    }

    #[test]
    fn the_lens_keeps_its_area_while_it_stretches() {
        // rust-glass thumb.rs's own checks: lifted, the stretch keeps the area; turning round stretches and squeezes
        let sizes = run(|t| 200.0 + 120.0 * (t * 6.0).sin(), 240, Flex::THUMB, Size::new(37.0, 24.0), Size::new(50.0, 34.0));
        for s in &sizes[60..] {
            assert!((s.width * s.height / (50.0 * 34.0) - 1.0).abs() < 0.02, "{s:?}");
        }
        let w: Vec<f32> = sizes[120..].iter().map(|s| s.width).collect();
        let (lo, hi) = (w.iter().cloned().fold(1e9, f32::min), w.iter().cloned().fold(0.0, f32::max));
        assert!(hi > 52.0 && lo < 48.0, "{lo} {hi}");
        assert!(hi < 50.0 * 1.17 && lo > 50.0 * 0.83);
    }

    #[test]
    fn the_blob_settles_without_a_wobble_and_stops() {
        let mut th = Thumb::at(200.0);
        let lifted = Size::new(116.0, 82.0);
        let mut last_moving = 0;
        for i in 0..400 {
            let t = i as f32 / 60.0;
            let x = if i < 120 { 200.0 + 150.0 * (t * 6.0).sin() } else { 200.0 + 150.0 * (2.0f32 * 6.0).sin() };
            let f = th.step(x, Tuning::new(0.14, 0.88), i < 120, Size::new(86.0, 54.0), lifted, Flex::BLOB, 1.0 / 60.0, false);
            if f.moving {
                last_moving = i;
            }
        }
        // no CPU at rest: the springs stop by themselves once it's home
        assert!(last_moving < 300, "still asking for frames at {last_moving}");
    }

    #[test]
    fn reduce_motion_arrives_at_once_with_no_stretch() {
        let mut th = Thumb::at(0.0);
        let f = th.step(300.0, Tuning::SMOOTH, false, Size::new(38.0, 24.0), Size::new(50.0, 32.0), Flex::THUMB, 1.0 / 60.0, true);
        assert_eq!(th.pos.value, 300.0);
        assert!(!f.moving);
        assert_eq!(f.size, Size::new(38.0, 24.0));
    }

    #[test]
    fn drops_part_and_fuse() {
        let d = Drops::<()> { items: vec![DropItem { label: "Folder".into(), color: Color::WHITE, on: () }, DropItem { label: "File".into(), color: Color::WHITE, on: () }], p: crate::theme::load(), q: Quality::Full, enabled: true, _l: std::marker::PhantomData };
        let shut = d.rects(&[0.0, 0.0]);
        assert!(shut.iter().all(|r| (r.center_x() - DROP_D * 0.5).abs() < 0.01), "inside the + when shut");
        let open = d.rects(&[1.0, 1.0]);
        assert!(open[0].x > DROP_D && open[1].x > open[0].x + open[0].width, "apart when open");
        assert!(d.full() >= open[1].x + open[1].width);
    }
}
