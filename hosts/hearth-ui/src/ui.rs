//! The pieces every Hearth app draws with, in the person's look (theme::Pal).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Operation;
use iced::advanced::widget::{tree, Tree};
use iced::advanced::{overlay, renderer, Clipboard, Shell, Widget};
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::widget::{button, column, container, mouse_area, opaque, pick_list, row, stack, text, text_input, Space, Text};
use iced::{border, font, mouse, Background, Border, Color, Element, Event, Font, Length, Padding, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector};
use std::{cell::Cell, rc::Rc, time::Instant};

use crate::motion;
use crate::theme::{self, Pal};

// A block's own font (blocks.rs Look: Font and Text size): set only while that block's view is being made, so the
// text it makes takes it; everywhere else it's Inter at the size asked (no change).
thread_local! {
    static FACE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    // drag and drop's side panel (studio.rs, Look › Font: Light, Medium, Bold): every text made meanwhile takes it
    static WEIGHT: std::cell::Cell<Option<font::Weight>> = const { std::cell::Cell::new(None) };
}

/// `f` made with this font family, text size and weight (None: as each text asks); what it was is put back after.
pub fn with_style<R>(face: Option<&'static str>, scale: f32, w: Option<font::Weight>, f: impl FnOnce() -> R) -> R {
    let before = WEIGHT.with(|x| x.replace(w));
    let r = with_face(face, scale, f);
    WEIGHT.with(|x| x.set(before));
    r
}

/// `f` made with this font family (None: Inter) and text size (1.0: as asked); what it was is put back after.
pub fn with_face<R>(face: Option<&'static str>, scale: f32, f: impl FnOnce() -> R) -> R {
    let before = (FACE.with(|x| x.replace(face)), SCALE.with(|x| x.replace(scale)));
    let r = f();
    FACE.with(|x| x.set(before.0));
    SCALE.with(|x| x.set(before.1));
    r
}
fn scaled(size: f32) -> f32 {
    size * SCALE.with(|x| x.get()) * text_size()
}

/// Settings › Accessibility › Text size (accessibility.json `textScale`: 1, 1.15, 1.3 or 1.5), read once when the app
/// starts, as that setting says ("Apps open now use it after you sign out and in again"). The room you're in can have
/// its own (Settings › Hearth › Rooms › a room › Its own look › Text size: activities.json's
/// `act:<room>.look.text.textScale`), and an app opened in that room uses it instead. Only ever read: never written
/// here. HEARTH_TEXT_SCALE for tests.
pub fn text_size() -> f32 {
    static K: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *K.get_or_init(|| {
        let v = std::env::var("HEARTH_TEXT_SCALE").ok().and_then(|v| v.parse::<f32>().ok()).or_else(|| {
            let dir = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
            let read = |f: &str| std::fs::read(dir.join(f)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
            read("nimbus/activities.json").as_ref().and_then(room_text_size).or_else(|| read("nimbus/accessibility.json")?["textScale"].as_f64().map(|f| f as f32))
        });
        v.filter(|k| k.is_finite()).unwrap_or(1.0).clamp(1.0, 1.5)
    })
}

/// The room you're in's own text size (activities.json: "current", then `act:<id>.look.text.textScale`), if it has one.
/// A file that can't be read, a room that's gone or a value that isn't a number: none (the Accessibility one is used).
pub fn room_text_size(acts: &serde_json::Value) -> Option<f32> {
    let cur = acts.get("current").and_then(serde_json::Value::as_str).filter(|c| !c.is_empty()).unwrap_or("default");
    acts.get(format!("act:{cur}"))?.get("look")?.get("text")?.get("textScale")?.as_f64().map(|f| f as f32).filter(|k| k.is_finite())
}

/// How wide `s` is drawn at this size (Text size and the block's own look included), so a bar can be laid out from what its
/// texts really take, never from a guess.
pub fn text_width(s: &str, size: f32, font: Font) -> f32 {
    use iced::advanced::text::{self as core, Paragraph as _};
    type P = <Renderer as core::Renderer>::Paragraph;
    P::with_text(core::Text {
        content: s,
        bounds: Size::INFINITE,
        size: scaled(size).into(),
        line_height: core::LineHeight::default(),
        font,
        align_x: core::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: core::Shaping::default(),
        wrapping: core::Wrapping::None,
    })
    .min_width()
    .ceil()
        + 1.0
}

/// A part made for the width it really gets, as tall as what's in it (a bar that changes with the window). `view` runs when
/// it's laid out, with the look of the block it's in.
pub fn by_width<'a, M: 'a>(view: impl Fn(f32) -> Element<'a, M> + 'a) -> Element<'a, M> {
    let (face, scale, w) = (FACE.with(|x| x.get()), SCALE.with(|x| x.get()), WEIGHT.with(|x| x.get()));
    iced::widget::responsive(move |s: Size| with_style(face, scale, w, || view(s.width))).height(Length::Shrink).into()
}

pub fn weight(w: font::Weight) -> Font {
    let w = WEIGHT.with(|x| x.get()).unwrap_or(w);
    match FACE.with(|x| x.get()) {
        Some(n) => Font { weight: w, ..Font::with_name(n) },
        None => Font { weight: w, ..crate::desk::font() },
    }
}

/// Text with the shared typography, inheriting ink from its containing widget.
pub fn label<'a>(s: impl text::IntoFragment<'a>, size: f32, w: font::Weight) -> Text<'a> {
    text(s).size(scaled(size)).font(weight(w))
}

/// Text in Inter at this size and colour.
pub fn t<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    text(s).size(scaled(size)).color(c).font(weight(font::Weight::Normal))
}
pub fn tm<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    text(s).size(scaled(size)).color(c).font(weight(font::Weight::Medium))
}
pub fn ts<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    text(s).size(scaled(size)).color(c).font(weight(font::Weight::Semibold))
}
pub fn tb<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    text(s).size(scaled(size)).color(c).font(weight(font::Weight::Bold))
}
/// One line, never wrapped (cells, titles): the cell clips what doesn't fit.
pub fn t1<'a>(s: impl text::IntoFragment<'a>, size: f32, c: Color) -> Text<'a> {
    t(s, size, c).wrapping(text::Wrapping::None)
}

/// `s` shortened to `n` characters with an ellipsis (text in a fixed-width cell).
pub fn fit(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut o: String = s.chars().take(n.saturating_sub(1)).collect();
        o.push('…');
        o
    }
}

/// A container style: background, corners, an optional border.
pub fn boxed(bg: Color, radius: f32, line: Option<(Color, f32)>) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: None,
        background: Some(Background::Color(bg)),
        border: match line {
            Some((c, w)) => Border { color: c, width: w, radius: radius.into() },
            None => border::rounded(radius),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// A glass-ready surface for cards, tiles, menu panels and list rows. The solid style
/// remains exactly the caller's current background, border and radius.
pub fn surface(p: Pal, tint: Color, radius: f32, line: Option<(Color, f32)>) -> impl Fn(&Theme) -> container::Style {
    let glass = p.glass_alpha().is_some() && tint.a > 0.0;
    let bg = if glass { p.glass_surface(tint, p.muted) } else { tint };
    let rim = if glass { Some((p.glass_rim(), 1.0)) } else { line };
    boxed(bg, radius, rim)
}

/// A Liquid Glass panel floating over the app's own content (Hearth Forge's panels over its model; the owner, Dec 20,
/// 2026): rounded by `radius`, a rim of light, a soft shadow under it, see-through at `glass` ([`theme::panel_glass`])
/// and readable whatever is under it; solid with the look's own line when `glass` is None (Glass off, Reduce
/// see-through, Panel transparency Solid).
pub fn float_panel(p: Pal, glass: Option<f32>, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let tint = Pal::mix(Color { a: 1.0, ..p.bg }, Color { a: 1.0, ..p.panel }, 0.55);
    let bg = theme::panel_glass_colour(tint, p.text, glass);
    let rim = if glass.is_some() { Pal::a(Color::WHITE, if p.dark { 0.16 } else { 0.6 }) } else { p.line };
    move |_| container::Style {
        text_color: None,
        background: Some(Background::Color(bg)),
        border: Border { color: rim, width: 1.0, radius: radius.into() },
        // the shadow only on the graphics card: tiny-skia (the CPU) draws a quad's shadow without the redraw's clip, so
        // each partial redraw darkened the glass and the text on it a little more (Hearth Forge, Dec 20 pictures)
        shadow: if crate::app::gpu_started() { Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, if p.dark { 0.42 } else { 0.16 }), offset: Vector::new(0.0, 10.0), blur_radius: 32.0 } } else { Shadow::default() },
        snap: true,
    }
}

/// The Liquid Glass boards' segmented choice and page switch (Hearth Forge, Dec 20, 2026): the track the choices sit
/// in, a faint glass groove.
pub fn glass_track(p: &Pal) -> container::Style {
    container::Style {
        background: Some(Background::Color(Pal::a(p.text, if p.dark { 0.06 } else { 0.07 }))),
        border: Border { color: Pal::a(p.text, 0.08), width: 1.0, radius: p.r(10.0).into() },
        ..container::Style::default()
    }
}

/// A choice in [`glass_track`]: the picked one a light pill (dark on a light look), the others clear.
pub fn glass_pill(p: &Pal, on: bool, radius: f32) -> container::Style {
    container::Style {
        background: on.then(|| Background::Color(Pal::mix(p.text, p.bg, 0.06))),
        border: Border { radius: radius.into(), ..Border::default() },
        ..container::Style::default()
    }
}

/// The text on a picked [`glass_pill`].
pub fn glass_pill_ink(p: &Pal) -> Color {
    Color { a: 1.0, ..p.bg }
}

/// The controller's or keyboard's focus drawn over anything without moving it (Hearth Forge's keys, hearth_ui::keynav):
/// a ring in the accent laid on top of `inner`, its own size.
pub fn focus_ring<'a, M: 'a>(accent: Color, r: f32, inner: Element<'a, M>) -> Element<'a, M> {
    let ring = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_: &Theme| container::Style {
        background: Some(Background::Color(Pal::a(accent, 0.10))),
        border: Border { color: accent, width: 2.5, radius: r.into() },
        ..container::Style::default()
    });
    stack![inner, ring].into()
}

fn readable_ink(tint: Color, preferred: Color) -> Color {
    if theme::contrast(tint, preferred) >= 4.5 {
        preferred
    } else if theme::contrast(tint, Color::BLACK) > theme::contrast(tint, Color::WHITE) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// Native Iced field styling for apps that use a text input directly.
pub fn field_style(p: Pal) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let mut style = text_input::default(theme, status);
        if p.glass_alpha().is_some() {
            let ink = readable_ink(p.panel, p.text);
            style.background = p.glass_surface(p.panel, ink).into();
            style.value = ink;
            style.placeholder = ink;
            style.icon = ink;
            style.border.color = if matches!(status, text_input::Status::Focused { .. }) { p.accent } else { p.glass_rim() };
        }
        style
    }
}

/// Native Iced dropdown styling. Pair it with `menu_style` for the open list.
pub fn dropdown_style(p: Pal) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |theme, status| {
        let mut style = pick_list::default(theme, status);
        if p.glass_alpha().is_some() {
            let ink = readable_ink(p.panel, p.text);
            style.background = p.glass_surface(p.panel, ink).into();
            style.text_color = ink;
            style.placeholder_color = ink;
            style.handle_color = ink;
            style.border.color = if matches!(status, pick_list::Status::Active) { p.glass_rim() } else { p.accent };
        }
        style
    }
}

/// The open list of a native Iced dropdown or context menu.
pub fn menu_style(p: Pal) -> impl Fn(&Theme) -> iced::overlay::menu::Style {
    move |theme| {
        let mut style = iced::overlay::menu::default(theme);
        if p.glass_alpha().is_some() {
            let ink = readable_ink(p.panel, p.text);
            style.background = p.glass_surface(p.panel, ink).into();
            style.text_color = ink;
            style.border.color = p.glass_rim();
            style.selected_background = p.accent.into();
            style.selected_text_color = readable_ink(p.accent, p.ink);
        }
        style
    }
}

pub fn clear() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style::default()
}

/// A line across (or down, with `vline`).
pub fn hline<'a, M: 'a>(c: Color) -> Element<'a, M> {
    container(Space::new()).width(Length::Fill).height(Length::Fixed(1.0)).style(boxed(c, 0.0, None)).into()
}
pub fn vline<'a, M: 'a>(c: Color) -> Element<'a, M> {
    container(Space::new()).width(Length::Fixed(1.0)).height(Length::Fill).style(boxed(c, 0.0, None)).into()
}
pub fn gap<'a, M: 'a>(w: f32, h: f32) -> Element<'a, M> {
    Space::new().width(Length::Fixed(w)).height(Length::Fixed(h)).into()
}
pub fn fill<'a, M: 'a>() -> Element<'a, M> {
    Space::new().width(Length::Fill).into()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Danger,
}

#[derive(Default)]
struct GlassPress {
    pressed: bool,
    from: f32,
    target: f32,
    started: Option<Instant>,
}

impl GlassPress {
    fn amount(&self, now: Instant) -> f32 {
        self.started.map_or(self.target, |started| {
            let t = now.saturating_duration_since(started).as_secs_f32() * 1000.0 / motion::QUICK as f32;
            self.from + (self.target - self.from) * motion::ease(t)
        })
    }

    fn retarget(&mut self, target: f32, now: Instant, reduced: bool) {
        self.from = self.amount(now);
        self.target = target;
        self.started = (!reduced && (self.from - target).abs() > 0.001).then_some(now);
    }

    fn moving(&self, now: Instant) -> bool {
        self.started.is_some_and(|started| now.saturating_duration_since(started).as_millis() < u128::from(motion::QUICK))
    }
}

/// Keep Iced's button handling and interpolate only its glass paint.
struct GlassButton<'a, M> {
    inner: Element<'a, M>,
    amount: Rc<Cell<f32>>,
}

impl<M> Widget<M, Theme, Renderer> for GlassButton<'_, M> {
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<GlassPress>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(GlassPress::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inner));
    }

    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.inner.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.inner.as_widget_mut().operate(&mut tree.children[0], layout, renderer, op);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        self.amount.set(tree.state.downcast_ref::<GlassPress>().amount(Instant::now()));
        self.inner.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, layout: Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, M>, viewport: &Rectangle) {
        self.inner.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        let state = tree.state.downcast_mut::<GlassPress>();
        let over = cursor.is_over(layout.bounds()) && cursor.is_over(*viewport);
        let now = Instant::now();
        let target = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && shell.is_event_captured() => {
                state.pressed = true;
                -1.0
            }
            Event::Touch(iced::touch::Event::FingerPressed { position, .. })
                if layout.bounds().contains(*position) && viewport.contains(*position) && shell.is_event_captured() =>
            {
                state.pressed = true;
                -1.0
            }
            Event::Touch(iced::touch::Event::FingerLifted { .. } | iced::touch::Event::FingerLost { .. }) => {
                state.pressed = false;
                0.0
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.pressed = false;
                if over { 1.0 } else { 0.0 }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if over => if state.pressed { -1.0 } else { 1.0 },
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) => 0.0,
            Event::Window(iced::window::Event::Unfocused) => {
                state.pressed = false;
                0.0
            }
            Event::Window(iced::window::Event::RedrawRequested(_)) => {
                if state.moving(now) { shell.request_redraw(); }
                return;
            }
            _ => return,
        };
        if target != state.target {
            state.retarget(target, now, motion::reduced());
            shell.request_redraw();
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.inner.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut Tree, layout: Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: Vector) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.inner.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

/// Glass button paint and motion with caller-supplied content and padding.
pub fn glass_button<'a, M: Clone + 'a>(
    p: Pal, inner: impl Into<Element<'a, M>>, tint: Color, fg: Color,
    padding: Padding, radius: f32, on: Option<M>,
) -> Element<'a, M> {
    let amount = on.is_some().then(|| Rc::new(Cell::new(0.0)));
    let paint = amount.clone();
    let b = button(inner).padding(padding).on_press_maybe(on).style(move |_, _| {
        let motion = paint.as_ref().map_or(0.0, |amount| amount.get());
        let tint = if motion >= 0.0 {
            motion::mix(tint, Color::WHITE, motion * 0.12)
        } else {
            motion::mix(tint, Color::BLACK, -motion * 0.14)
        };
        let ink = readable_ink(tint, fg);
        button::Style {
            background: Some(p.glass_surface(tint, ink).into()),
            text_color: ink,
            border: Border { color: p.glass_rim(), width: 1.0, radius: radius.into() },
            ..button::Style::default()
        }
    });
    match amount {
        Some(amount) => Element::new(GlassButton { inner: b.into(), amount }),
        None => b.into(),
    }
}

/// A button as Hearth's mockups draw them: accent (primary), outlined, or red; a ring when the controller is on it.
pub fn btn<'a, M: Clone + 'a>(p: &Pal, label: impl text::IntoFragment<'a>, kind: Kind, focused: bool, on: Option<M>) -> Element<'a, M> {
    let p = *p;
    let enabled = on.is_some();
    let fg = match kind {
        Kind::Primary if enabled => p.ink,
        Kind::Primary => p.muted,
        Kind::Danger => Color::WHITE,
        Kind::Normal => if enabled { p.text } else { p.muted },
    };
    let semi = kind != Kind::Normal;
    let lbl = text(label).size(scaled(13.0)).font(weight(if semi { font::Weight::Semibold } else { font::Weight::Normal })).wrapping(text::Wrapping::None);
    let r = p.r(6.0);
    let padding = Padding { top: 7.0, right: if semi { 18.0 } else { 14.0 }, bottom: 7.0, left: if semi { 18.0 } else { 14.0 } };
    if p.glass_alpha().is_some() {
        let tint = match kind {
            Kind::Primary if enabled => p.accent,
            Kind::Danger if enabled => p.danger,
            _ => p.panel,
        };
        let b = glass_button(p, container(lbl).center_y(Length::Fixed(20.0)), tint, fg, padding, r, on);
        return ring(p, focused, r, b);
    }
    let b = button(container(lbl.color(fg)).center_y(Length::Fixed(20.0)))
        .padding(padding)
        .on_press_maybe(on)
        .style(move |_: &Theme, st: button::Status| {
            let hover = matches!(st, button::Status::Hovered);
            // Pressed: a little darker than at rest, so a press is felt (motion.rs's press does the same).
            let down = matches!(st, button::Status::Pressed) && enabled;
            let bg = match kind {
                Kind::Primary if enabled => if down { Pal::mix(p.accent, Color::BLACK, 0.14) } else if hover { Pal::mix(p.accent, Color::WHITE, 0.12) } else { p.accent },
                Kind::Primary => p.line,
                Kind::Danger => if down { Pal::mix(p.danger, Color::BLACK, 0.14) } else if hover { Pal::mix(p.danger, Color::WHITE, 0.12) } else { p.danger },
                Kind::Normal => if down { Pal::mix(p.hover(), Color::BLACK, 0.2) } else if hover && enabled { p.hover() } else { Color::TRANSPARENT },
            };
            // the new Hearth look: the main button is the fire itself
            let fire = kind == Kind::Primary && enabled && !hover && !down && theme::os() == theme::Os::Rise;
            button::Style {
                background: Some(if fire { crate::desk::Fill::On.background(&p) } else { Background::Color(bg) }),
                text_color: fg,
                border: Border { color: if kind == Kind::Normal { p.line } else { Color::TRANSPARENT }, width: if kind == Kind::Normal { 1.0 } else { 0.0 }, radius: r.into() },
                shadow: Shadow::default(),
                snap: true,
            }
        });
    ring(p, focused, r, b.into())
}

/// The controller's focus ring around anything (2 px in the accent), or nothing.
pub fn ring<'a, M: 'a>(p: Pal, on: bool, r: f32, inner: Element<'a, M>) -> Element<'a, M> {
    container(inner)
        .padding(3.0)
        .style(move |_: &Theme| container::Style {
            border: Border { color: if on { p.accent } else { Color::TRANSPARENT }, width: 2.0, radius: (r + 3.0).into() },
            ..container::Style::default()
        })
        .into()
}

/// A small rounded label (Running now, NEW, AI, Game · Proton…).
pub fn chip<'a, M: 'a>(label: impl text::IntoFragment<'a>, bg: Color, fg: Color) -> Element<'a, M> {
    container(text(label).size(11.0).color(fg).font(weight(font::Weight::Semibold)).wrapping(text::Wrapping::None))
        .padding(Padding { top: 1.0, right: 7.0, bottom: 1.0, left: 7.0 })
        .style(move |theme: &Theme| {
            let alpha = theme.palette().background.a;
            if alpha < 1.0 && bg.a > 0.0 {
                boxed(theme::readable_glass(bg, fg, alpha), 9.0, Some((Pal::a(Color::WHITE, 0.35), 1.0)))(theme)
            } else {
                boxed(bg, 9.0, None)(theme)
            }
        })
        .into()
}

/// A tick box with its label.
pub fn check<'a, M: Clone + 'a>(p: &Pal, on: bool, label: impl text::IntoFragment<'a>, focused: bool, msg: M) -> Element<'a, M> {
    let p = *p;
    let bx: Element<'a, M> = container(if on { glyph(G::Check, p.ink, 12.0, 3.0) } else { gap(12.0, 12.0) })
        .center_x(Length::Fixed(18.0))
        .center_y(Length::Fixed(18.0))
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(if p.glass_alpha().is_some() {
                p.glass_surface(if on { p.accent } else { p.panel }, p.ink)
            } else if on { p.accent } else { Color::TRANSPARENT })),
            border: Border {
                color: if p.glass_alpha().is_some() { p.glass_rim() } else if on { p.accent } else { p.muted },
                width: if on && p.glass_alpha().is_none() { 0.0 } else { 1.0 },
                radius: 4.0.into(),
            },
            ..container::Style::default()
        })
        .into();
    let inner = row![bx, t(label, 13.0, p.text)].spacing(10.0).align_y(iced::Center);
    ring(p, focused, 6.0, mouse_area(container(inner).padding(Padding { top: 3.0, right: 6.0, bottom: 3.0, left: 3.0 })).on_press(msg).interaction(mouse::Interaction::Pointer).into())
}

/// A card: the panel colour, a border, rounded.
pub fn card<'a, M: 'a>(p: &Pal, inner: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(inner).style(surface(*p, p.panel, p.r(10.0), Some((p.line, 1.0))))
}

/// What the window's own title bar can ask for.
#[derive(Debug, Clone)]
pub struct TitleMsgs<M> {
    pub drag: M,
    pub maximize: M,
    pub minimize: Option<M>,
    pub close: M,
}

/// One of the window's buttons the way the desktop you picked draws it (theme::os), in a bar this tall; None for Hearth's
/// own look and the Windows 11 style, whose buttons are the square, full-height ones each app draws already.
pub fn frame_button<'a, M: Clone + 'a>(p: &Pal, which: theme::WinBtn, msg: M, tall: f32) -> Option<Element<'a, M>> {
    use theme::{Os, WinBtn};
    let p = *p;
    let os = theme::os();
    let (size, slot, mark) = match os {
        Os::Hearth | Os::Windows => return None,
        Os::Mac => (13.0, 21.0, 6.5),
        Os::Gnome => (24.0, 36.0, 9.0),
        Os::Plasma => (24.0, 28.0, 12.0),
        // the boards' round ones, as big as the bar lets them be
        Os::Rise | Os::Android => { let s = (tall - 10.0).clamp(24.0, 50.0); (s, s + 10.0, 13.0) }
    };
    let g = match (which, os) {
        (WinBtn::Minimize, Os::Plasma) => G::Down,
        (WinBtn::Maximize, Os::Plasma) => G::Up,
        (WinBtn::Maximize, Os::Mac) => G::Stop,
        (WinBtn::Minimize, _) => G::Minimize,
        (WinBtn::Maximize, _) => G::Maximize,
        (WinBtn::Close, _) => G::Close,
    };
    let close = which == WinBtn::Close;
    let base = match os {
        Os::Mac if close => p.accent,
        Os::Mac => Pal::mix(p.panel, p.text, 0.2),
        Os::Gnome => Pal::mix(p.panel, p.text, 0.14),
        Os::Rise | Os::Android => p.glass_surface(p.panel, p.text),
        _ => Color::TRANSPARENT,
    };
    let ink = match os {
        Os::Mac if close => p.ink,
        Os::Mac => p.muted,
        _ => p.text,
    };
    let sign: Element<'a, M> = if os == Os::Rise || os == Os::Android {
        match which {
            WinBtn::Minimize => container(Space::new()).width(Length::Fixed(13.0)).height(Length::Fixed(2.0)).style(boxed(ink, 1.0, None)).into(),
            WinBtn::Maximize => container(Space::new()).width(Length::Fixed(12.0)).height(Length::Fixed(12.0)).style(boxed(Color::TRANSPARENT, 3.0, Some((ink, 2.0)))).into(),
            WinBtn::Close => glyph(g, ink, 12.0, 4.0),
        }
    } else {
        glyph(g, ink, mark, 2.4)
    };
    let face = button(container(sign).center_x(Length::Fixed(size)).center_y(Length::Fixed(size))).padding(0.0).on_press(msg).style(move |_: &Theme, st: button::Status| {
        let on = matches!(st, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(match os {
                Os::Plasma if on && close => p.danger,
                Os::Plasma if on => Pal::a(p.text, 0.16),
                _ if on => Pal::mix(base, p.text, 0.18),
                _ => base,
            })),
            text_color: ink,
            border: Border { radius: (size / 2.0).into(), ..Border::default() },
            shadow: Shadow::default(),
            snap: true,
        }
    });
    Some(container(face).center_x(Length::Fixed(slot)).center_y(Length::Fixed(tall)).into())
}

/// The window's buttons for a bar this tall as (the left end, the right end), the way the desktop you picked has them.
/// `own` is the app's own set, used as it is for Hearth's look and the Windows 11 style (its left end is empty).
pub fn frame_buttons<'a, M: Clone + 'a>(p: &Pal, minimize: Option<M>, maximize: M, close: M, tall: f32, own: Element<'a, M>) -> (Element<'a, M>, Element<'a, M>) {
    use theme::{Os, WinBtn};
    let none = || -> Element<'a, M> { Space::new().width(Length::Fixed(0.0)).into() };
    let Some((left, right)) = theme::window_buttons().filter(|_| !matches!(theme::os(), Os::Hearth | Os::Windows)) else {
        return (none(), own);
    };
    let end = |l: &[WinBtn], at_left: bool| -> Element<'a, M> {
        let mut r = iced::widget::Row::new().align_y(iced::Center);
        let mut n = 0;
        for w in l {
            let msg = match (w, &minimize) {
                (WinBtn::Close, _) => close.clone(),
                (_, None) => continue, // a window that can't be made small has only Close
                (WinBtn::Minimize, Some(m)) => m.clone(),
                (WinBtn::Maximize, _) => maximize.clone(),
            };
            if let Some(b) = frame_button(p, *w, msg, tall) {
                r = r.push(b);
                n += 1;
            }
        }
        if n == 0 {
            return none();
        }
        container(r).padding(if at_left { Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 10.0 } } else { Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 6.0 } }).into()
    };
    (end(&left, true), end(&right, false))
}

/// How tall a window's own top row is: 40, taller in the looks with round window buttons.
pub fn bar_tall() -> f32 {
    if crate::desk::shaped() { 62.0 } else { 40.0 }
}
/// The app's mark in that row: its line icon, on the look's own shape where it has one.
pub fn bar_mark<'a, M: 'a>(p: &Pal, g: G) -> Element<'a, M> {
    if crate::desk::shaped() { crate::desk::tile(p, crate::desk::like(g), crate::desk::Fill::On, 42.0) } else { glyph(g, p.accent, 16.0, 2.0) }
}
/// The app's name in that row, in the look's face for names.
pub fn bar_name<'a>(p: &Pal, s: impl text::IntoFragment<'a>, size: f32) -> Text<'a> {
    let t = tm(s, size, p.text).wrapping(text::Wrapping::None);
    if crate::desk::shaped() { t.size(scaled(21.0)).font(crate::desk::wide()) } else { t }
}

/// The window's title bar as the mockups draw it: the app's mark, its name, anything in the middle (Task Manager's
/// search), and the window buttons. Dragging it moves the window; a double click maximizes.
pub fn title_bar<'a, M: Clone + 'a>(p: &Pal, mark: G, title: &'a str, middle: Option<Element<'a, M>>, m: TitleMsgs<M>, bg: Color) -> Element<'a, M> {
    let p = *p;
    let tall = bar_tall();
    let wbtn = |g: G, msg: M, hover_red: bool| -> Element<'a, M> {
        button(container(glyph(g, p.muted, 10.0, 2.2)).center_x(Length::Fixed(46.0)).center_y(Length::Fixed(tall)))
            .padding(0.0)
            .on_press(msg)
            .style(move |_: &Theme, st: button::Status| button::Style {
                background: Some(Background::Color(match st {
                    button::Status::Hovered | button::Status::Pressed if hover_red => Color::from_rgb8(0xc4, 0x2b, 0x1c),
                    button::Status::Hovered | button::Status::Pressed => p.hover(),
                    _ => Color::TRANSPARENT,
                })),
                text_color: p.text,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: true,
            })
            .into()
    };
    let name = row![gap(14.0, 1.0), bar_mark(&p, mark), gap(10.0, 1.0), bar_name(&p, title, 13.0)]
        .align_y(iced::Center);
    let draggable = |e: Element<'a, M>| -> Element<'a, M> {
        mouse_area(e).on_press(m.drag.clone()).on_double_click(m.maximize.clone()).into()
    };
    let mut r = row![draggable(container(name).center_y(Length::Fixed(tall)).into())].align_y(iced::Center);
    match middle {
        Some(mid) => {
            r = r.push(draggable(container(Space::new()).width(Length::Fill).height(Length::Fixed(tall)).into()));
            r = r.push(mid);
            r = r.push(draggable(container(Space::new()).width(Length::Fill).height(Length::Fixed(tall)).into()));
        }
        None => r = r.push(draggable(container(Space::new()).width(Length::Fill).height(Length::Fixed(tall)).into())),
    }
    let mut own = iced::widget::Row::new();
    if let Some(min) = m.minimize.clone() {
        own = own.push(wbtn(G::Minimize, min, false));
        own = own.push(wbtn(G::Maximize, m.maximize.clone(), false));
    }
    own = own.push(wbtn(G::Close, m.close.clone(), true));
    let (left, right) = frame_buttons(&p, m.minimize.clone(), m.maximize.clone(), m.close.clone(), tall, own.into());
    r = iced::widget::Row::new().push(left).push(r).push(right).align_y(iced::Center);
    if let Some(fm) = frame_meter() {
        r = r.push(fm);
    }
    drag_band(container(r).width(Length::Fill).height(Length::Fixed(tall)).style(boxed(bg, 0.0, None)), m.drag.clone(), m.maximize.clone())
}

/// A window's top row (its header: the app's name, tabs, search, buttons) as the window's own title bar (the owner,
/// Dec 12, 2026: the Store moved only by its name): every empty part of the band moves the window and a double click
/// maximizes or restores; the controls in it still get their own clicks (each takes its press first).
pub fn drag_band<'a, M: Clone + 'a>(band: impl Into<Element<'a, M>>, drag: M, maximize: M) -> Element<'a, M> {
    mouse_area(band).on_press(drag).on_double_click(maximize).into()
}

/// `base` with a dimmed layer over it and `dialog` in the middle. A click outside sends `outside` (if any).
pub fn dialog<'a, M: Clone + 'a>(base: Element<'a, M>, dlg: Element<'a, M>, outside: Option<M>) -> Element<'a, M> {
    let dim = container(container(opaque(dlg)).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(boxed(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.7 }, 0.0, None));
    let layer: Element<'a, M> = match outside {
        Some(o) => mouse_area(dim).on_press(o).into(),
        None => mouse_area(dim).into(),
    };
    stack![base, opaque(layer)].into()
}

/// A dialog's box: the panel, a border, padding 20.
pub fn dialog_box<'a, M: 'a>(p: &Pal, width: f32, inner: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(inner).padding(20.0).max_width(width).width(Length::Fixed(width)).style(surface(*p, p.panel, p.r(10.0), Some((p.line, 1.0)))).into()
}

/// The window's edges: a 6 px strip on each side that resizes it (the window has no frame of its own).
pub fn edges<'a, M: Clone + 'a>(inner: Element<'a, M>, on: impl Fn(iced::window::Direction) -> M) -> Element<'a, M> {
    use iced::window::Direction as D;
    let strip = |w: Length, h: Length, d: D, i: mouse::Interaction| -> Element<'a, M> {
        mouse_area(Space::new().width(w).height(h)).on_press(on(d)).interaction(i).into()
    };
    let e = 5.0;
    let top = row![
        strip(Length::Fixed(e), Length::Fixed(e), D::NorthWest, mouse::Interaction::ResizingDiagonallyDown),
        strip(Length::Fill, Length::Fixed(e), D::North, mouse::Interaction::ResizingVertically),
        strip(Length::Fixed(e), Length::Fixed(e), D::NorthEast, mouse::Interaction::ResizingDiagonallyUp),
    ];
    let bottom = row![
        strip(Length::Fixed(e), Length::Fixed(e), D::SouthWest, mouse::Interaction::ResizingDiagonallyUp),
        strip(Length::Fill, Length::Fixed(e), D::South, mouse::Interaction::ResizingVertically),
        strip(Length::Fixed(e), Length::Fixed(e), D::SouthEast, mouse::Interaction::ResizingDiagonallyDown),
    ];
    let middle = row![
        strip(Length::Fixed(e), Length::Fill, D::West, mouse::Interaction::ResizingHorizontally),
        Space::new().width(Length::Fill).height(Length::Fill),
        strip(Length::Fixed(e), Length::Fill, D::East, mouse::Interaction::ResizingHorizontally),
    ];
    let frame = column![top, middle, bottom].width(Length::Fill).height(Length::Fill);
    stack![inner, frame].into()
}

// ------------------------------------------------------------------ glyphs
/// Line icons, drawn in a 24 × 24 box (the QML apps' Glyph paths).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum G {
    Check,
    Arrow,
    Plus,
    Close,
    Minimize,
    Maximize,
    Restore,
    Reliability,
    Tasks,
    Search,
    Gear,
    Chevron,
    Dots,
    Folder,
    Leaf,
    Stop,
    Play,
    Grid,
    Pulse,
    List,
    Clock,
    Users,
    Rocket,
    Cog,
    Down,
    Up,
    Home,
    Wifi,
    Bt,
    Display,
    Palette,
    Power,
    Shield,
    User,
    Pad,
    Server,
    Link,
    Update,
    Access,
    Store,
    Sound,
    Drive,
    Moon,
    Info,
    Camera,
    /// Settings › Hearth network: a globe (Mantel's "globe" icon).
    Globe,
    // hearth-pad-host (apps/pad): the Hearth menu's items.
    Keyboard,
    Mouse,
    Menu,
    // hearth-notes-app (apps/notes): its rail (the mockups' ▤ ▥ ✳ ⇅ ✎ ?).
    Doc,
    Columns,
    Asterisk,
    Sync,
    Pencil,
    Help,
    // hearth-ideas-app (apps/ideas): its mark.
    Bell,
    // hearth-cooler-screen-app (apps/cooler-screen): its mark (❄) and its boards' icons (⚠ ☀ 🔥 💧 🌡 💤 ◔ ◕ 🖼).
    Snow,
    Warn,
    Sun,
    Flame,
    Drop,
    Thermo,
    Sleep,
    RingLeft,
    RingRight,
    Picture,
    // Rooms, fully customizable (board 2's 28 room icons, as Mantel's icons/*.svg): the ones G didn't have yet.
    Couch, Tv, Car, Chat, Headphones, Books, Coffee, Bed, Dumbbell, Music, Flask, Baby, Wrench, Plane, Tent, Mic, Star,
    // Hearth Forge's generators: a lock shut and open (Lock what you like), a die (Roll)
    Lock, Unlock, Dice,
}

struct Glyph {
    g: G,
    c: Color,
    w: f32,
}

fn lines(g: G) -> (Vec<Vec<(f32, f32)>>, Vec<(f32, f32, f32)>) {
    let v = |pts: &[(f32, f32)]| pts.to_vec();
    match g {
        G::Check => (vec![v(&[(5.0, 12.0), (10.0, 17.0), (19.0, 7.0)])], vec![]),
        G::Arrow => (vec![v(&[(5.0, 12.0), (19.0, 12.0)]), v(&[(13.0, 6.0), (19.0, 12.0), (13.0, 18.0)])], vec![]),
        G::Plus => (vec![v(&[(12.0, 5.0), (12.0, 19.0)]), v(&[(5.0, 12.0), (19.0, 12.0)])], vec![]),
        G::Close => (vec![v(&[(2.0, 2.0), (22.0, 22.0)]), v(&[(22.0, 2.0), (2.0, 22.0)])], vec![]),
        G::Minimize => (vec![v(&[(2.0, 12.0), (22.0, 12.0)])], vec![]),
        G::Maximize => (vec![v(&[(2.0, 2.0), (22.0, 2.0), (22.0, 22.0), (2.0, 22.0), (2.0, 2.0)])], vec![]),
        G::Restore => {
            let mut arc = Vec::new();
            for i in 0..=20 {
                let a = std::f32::consts::PI * (1.0 + 1.5 * i as f32 / 20.0);
                arc.push((12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin()));
            }
            (vec![arc, v(&[(3.0, 4.0), (3.0, 9.0), (8.0, 9.0)]), v(&[(12.0, 7.0), (12.0, 12.0), (15.0, 14.0)])], vec![])
        }
        G::Reliability | G::Pulse => (vec![v(&[(3.0, 17.0), (8.0, 11.0), (12.0, 14.0), (17.0, 6.0), (21.0, 11.0)])], vec![]),
        G::Tasks => (vec![v(&[(3.0, 4.0), (21.0, 4.0), (21.0, 20.0), (3.0, 20.0), (3.0, 4.0)]), v(&[(6.0, 15.0), (10.0, 10.0), (13.0, 13.0), (18.0, 8.0)])], vec![]),
        G::Search => (vec![v(&[(15.0, 15.0), (21.0, 21.0)])], vec![(10.0, 10.0, 6.5)]),
        G::Gear | G::Cog => (vec![v(&[(12.0, 2.0), (12.0, 5.0)]), v(&[(12.0, 19.0), (12.0, 22.0)]), v(&[(2.0, 12.0), (5.0, 12.0)]), v(&[(19.0, 12.0), (22.0, 12.0)]),
                                  v(&[(5.0, 5.0), (7.0, 7.0)]), v(&[(17.0, 17.0), (19.0, 19.0)]), v(&[(19.0, 5.0), (17.0, 7.0)]), v(&[(5.0, 19.0), (7.0, 17.0)])], vec![(12.0, 12.0, 5.0)]),
        G::Chevron => (vec![v(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)])], vec![]),
        G::Down => (vec![v(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)])], vec![]),
        G::Up => (vec![v(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)])], vec![]),
        G::Dots => (vec![], vec![(5.0, 12.0, 1.2), (12.0, 12.0, 1.2), (19.0, 12.0, 1.2)]),
        G::Folder => (vec![v(&[(3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0), (3.0, 6.0)])], vec![]),
        G::Leaf => (vec![v(&[(5.0, 19.0), (5.0, 12.0), (8.0, 7.0), (19.0, 5.0), (17.0, 16.0), (12.0, 19.0), (5.0, 19.0)]), v(&[(5.0, 19.0), (14.0, 10.0)])], vec![]),
        G::Stop => (vec![v(&[(6.0, 6.0), (18.0, 6.0), (18.0, 18.0), (6.0, 18.0), (6.0, 6.0)])], vec![]),
        G::Play => (vec![v(&[(8.0, 5.0), (19.0, 12.0), (8.0, 19.0), (8.0, 5.0)])], vec![]),
        G::Grid => (vec![v(&[(4.0, 4.0), (10.0, 4.0), (10.0, 10.0), (4.0, 10.0), (4.0, 4.0)]), v(&[(14.0, 4.0), (20.0, 4.0), (20.0, 10.0), (14.0, 10.0), (14.0, 4.0)]),
                         v(&[(4.0, 14.0), (10.0, 14.0), (10.0, 20.0), (4.0, 20.0), (4.0, 14.0)]), v(&[(14.0, 14.0), (20.0, 14.0), (20.0, 20.0), (14.0, 20.0), (14.0, 14.0)])], vec![]),
        G::List => (vec![v(&[(8.0, 6.0), (20.0, 6.0)]), v(&[(8.0, 12.0), (20.0, 12.0)]), v(&[(8.0, 18.0), (20.0, 18.0)])], vec![(4.0, 6.0, 0.8), (4.0, 12.0, 0.8), (4.0, 18.0, 0.8)]),
        G::Clock => (vec![v(&[(12.0, 7.0), (12.0, 12.0), (16.0, 14.0)])], vec![(12.0, 12.0, 9.0)]),
        G::Users => (vec![v(&[(3.0, 20.0), (4.0, 16.0), (9.0, 14.0), (14.0, 16.0), (15.0, 20.0)]), v(&[(16.0, 13.0), (20.0, 15.0), (21.0, 19.0)])], vec![(9.0, 8.0, 3.5), (16.0, 8.0, 2.8)]),
        G::Home => (vec![v(&[(3.0, 11.0), (12.0, 3.0), (21.0, 11.0)]), v(&[(5.0, 9.5), (5.0, 21.0), (19.0, 21.0), (19.0, 9.5)]), v(&[(10.0, 21.0), (10.0, 15.0), (14.0, 15.0), (14.0, 21.0)])], vec![]),
        G::Wifi => {
            let arc = |r: f32| -> Vec<(f32, f32)> { (0..=12).map(|i| { let a = std::f32::consts::PI * (1.25 + 0.5 * i as f32 / 12.0); (12.0 + r * a.cos(), 19.0 + r * a.sin()) }).collect() };
            (vec![arc(15.0), arc(10.0), arc(5.0)], vec![(12.0, 19.0, 1.4)])
        }
        G::Bt => (vec![v(&[(7.0, 7.0), (17.0, 16.0), (12.0, 21.0), (12.0, 3.0), (17.0, 8.0), (7.0, 17.0)])], vec![]),
        G::Display => (vec![v(&[(3.0, 4.0), (21.0, 4.0), (21.0, 16.0), (3.0, 16.0), (3.0, 4.0)]), v(&[(12.0, 16.0), (12.0, 20.0)]), v(&[(8.0, 20.0), (16.0, 20.0)])], vec![]),
        G::Palette => (vec![], vec![(12.0, 12.0, 9.0), (8.0, 9.0, 1.4), (12.0, 7.0, 1.4), (16.0, 9.0, 1.4), (15.0, 15.0, 2.2)]),
        G::Power => {
            // A ring open at the top (from -60° round the bottom to 240°), and the line through the gap.
            let arc: Vec<(f32, f32)> = (0..=20).map(|i| { let a = (-60.0 + 300.0 * i as f32 / 20.0f32).to_radians(); (12.0 + 8.0 * a.cos(), 13.0 + 8.0 * a.sin()) }).collect();
            (vec![arc, v(&[(12.0, 3.0), (12.0, 11.0)])], vec![])
        }
        G::Shield => (vec![v(&[(12.0, 3.0), (20.0, 6.0), (19.0, 13.0), (12.0, 21.0), (5.0, 13.0), (4.0, 6.0), (12.0, 3.0)])], vec![]),
        G::User => (vec![v(&[(4.0, 21.0), (5.0, 16.0), (12.0, 13.5), (19.0, 16.0), (20.0, 21.0)])], vec![(12.0, 8.0, 4.0)]),
        G::Pad => (vec![v(&[(4.0, 8.0), (20.0, 8.0), (22.0, 17.0), (18.0, 18.0), (15.0, 14.0), (9.0, 14.0), (6.0, 18.0), (2.0, 17.0), (4.0, 8.0)]), v(&[(8.0, 9.5), (8.0, 12.5)]), v(&[(6.5, 11.0), (9.5, 11.0)])], vec![(16.0, 10.5, 0.9), (17.5, 12.0, 0.9)]),
        G::Server => (vec![v(&[(4.0, 4.0), (20.0, 4.0), (20.0, 10.0), (4.0, 10.0), (4.0, 4.0)]), v(&[(4.0, 14.0), (20.0, 14.0), (20.0, 20.0), (4.0, 20.0), (4.0, 14.0)])], vec![(7.5, 7.0, 0.9), (7.5, 17.0, 0.9)]),
        G::Link => (vec![v(&[(10.0, 14.0), (14.0, 10.0)]), v(&[(11.0, 6.0), (14.0, 3.5), (20.5, 10.0), (18.0, 13.0)]), v(&[(13.0, 18.0), (10.0, 20.5), (3.5, 14.0), (6.0, 11.0)])], vec![]),
        G::Update => {
            let arc: Vec<(f32, f32)> = (0..=20).map(|i| { let a = std::f32::consts::PI * (0.2 + 1.6 * i as f32 / 20.0); (12.0 + 8.0 * a.cos(), 12.0 + 8.0 * a.sin()) }).collect();
            (vec![arc, v(&[(18.0, 2.5), (19.5, 7.0), (15.0, 8.0)])], vec![])
        }
        G::Access => (vec![v(&[(5.0, 8.0), (12.0, 9.5), (19.0, 8.0)]), v(&[(12.0, 9.5), (12.0, 14.0)]), v(&[(8.5, 21.0), (12.0, 14.0), (15.5, 21.0)])], vec![(12.0, 4.5, 2.0)]),
        G::Store => (vec![v(&[(4.0, 8.0), (20.0, 8.0), (19.0, 21.0), (5.0, 21.0), (4.0, 8.0)]), v(&[(8.5, 8.0), (8.5, 6.0), (10.0, 3.5), (14.0, 3.5), (15.5, 6.0), (15.5, 8.0)])], vec![]),
        G::Sound => (vec![v(&[(3.0, 9.0), (7.0, 9.0), (12.0, 4.0), (12.0, 20.0), (7.0, 15.0), (3.0, 15.0), (3.0, 9.0)]), v(&[(16.0, 9.0), (17.5, 12.0), (16.0, 15.0)]), v(&[(19.0, 6.0), (21.5, 12.0), (19.0, 18.0)])], vec![]),
        G::Drive => (vec![v(&[(3.0, 6.0), (21.0, 6.0), (21.0, 18.0), (3.0, 18.0), (3.0, 6.0)]), v(&[(3.0, 13.0), (21.0, 13.0)])], vec![(17.5, 15.5, 0.9)]),
        G::Moon => {
            let mut a1: Vec<(f32, f32)> = (0..=20).map(|i| { let a = std::f32::consts::PI * (0.35 + 1.55 * i as f32 / 20.0); (12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin()) }).collect();
            let a2: Vec<(f32, f32)> = (0..=16).rev().map(|i| { let a = std::f32::consts::PI * (0.55 + 1.15 * i as f32 / 16.0); (16.0 + 7.0 * a.cos(), 9.0 + 7.0 * a.sin()) }).collect();
            a1.extend(a2);
            (vec![a1], vec![])
        }
        G::Info => (vec![v(&[(12.0, 11.0), (12.0, 17.0)])], vec![(12.0, 12.0, 9.0), (12.0, 7.5, 1.1)]),
        G::Rocket => (vec![v(&[(12.0, 3.0), (17.0, 9.0), (16.0, 16.0), (8.0, 16.0), (7.0, 9.0), (12.0, 3.0)]), v(&[(9.0, 19.0), (12.0, 22.0), (15.0, 19.0)])], vec![(12.0, 10.0, 1.6)]),
        G::Globe => {
            // The round outline, the equator, and one meridian (an ellipse 3.8 wide), as Mantel's globe.
            let mer: Vec<(f32, f32)> = (0..=24).map(|i| { let a = std::f32::consts::TAU * i as f32 / 24.0; (12.0 + 3.8 * a.cos(), 12.0 + 9.0 * a.sin()) }).collect();
            (vec![v(&[(3.0, 12.0), (21.0, 12.0)]), mer], vec![(12.0, 12.0, 9.0)])
        }
        G::Camera => (vec![v(&[(3.0, 8.0), (8.0, 8.0), (9.5, 5.0), (14.5, 5.0), (16.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0), (3.0, 8.0)])], vec![(12.0, 13.5, 3.5)]),
        G::Keyboard => (vec![v(&[(2.0, 6.0), (22.0, 6.0), (22.0, 18.0), (2.0, 18.0), (2.0, 6.0)]), v(&[(7.5, 14.5), (16.5, 14.5)])],
                        vec![(6.0, 10.0, 0.9), (10.0, 10.0, 0.9), (14.0, 10.0, 0.9), (18.0, 10.0, 0.9)]),
        G::Mouse => {
            let body: Vec<(f32, f32)> = (0..=28).map(|i| { let a = std::f32::consts::TAU * i as f32 / 28.0; (12.0 + 6.0 * a.cos(), 12.0 + 8.5 * a.sin()) }).collect();
            (vec![body, v(&[(12.0, 3.5), (12.0, 9.0)])], vec![])
        }
        G::Menu => (vec![v(&[(4.0, 7.0), (20.0, 7.0)]), v(&[(4.0, 12.0), (20.0, 12.0)]), v(&[(4.0, 17.0), (20.0, 17.0)])], vec![]),
        G::Doc => (vec![v(&[(5.0, 3.0), (19.0, 3.0), (19.0, 21.0), (5.0, 21.0), (5.0, 3.0)]), v(&[(8.0, 8.0), (16.0, 8.0)]), v(&[(8.0, 12.0), (16.0, 12.0)]), v(&[(8.0, 16.0), (13.0, 16.0)])], vec![]),
        G::Columns => (vec![v(&[(3.0, 4.0), (21.0, 4.0), (21.0, 20.0), (3.0, 20.0), (3.0, 4.0)]), v(&[(9.0, 4.0), (9.0, 20.0)]), v(&[(15.0, 4.0), (15.0, 20.0)])], vec![]),
        G::Asterisk => (vec![v(&[(12.0, 3.0), (12.0, 21.0)]), v(&[(4.2, 7.5), (19.8, 16.5)]), v(&[(19.8, 7.5), (4.2, 16.5)])], vec![]),
        G::Sync => (vec![v(&[(8.0, 20.0), (8.0, 4.0)]), v(&[(4.0, 8.0), (8.0, 4.0), (12.0, 8.0)]), v(&[(16.0, 4.0), (16.0, 20.0)]), v(&[(12.0, 16.0), (16.0, 20.0), (20.0, 16.0)])], vec![]),
        G::Pencil => (vec![v(&[(4.0, 20.0), (5.0, 15.0), (16.0, 4.0), (20.0, 8.0), (9.0, 19.0), (4.0, 20.0)]), v(&[(14.0, 6.0), (18.0, 10.0)])], vec![]),
        G::Bell => {
            let dome: Vec<(f32, f32)> = (0..=12).map(|i| { let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0); (12.0 + 6.0 * a.cos(), 11.0 + 6.0 * a.sin()) }).collect();
            let mut b = vec![(4.5, 17.0), (6.0, 15.0)];
            b.extend(std::iter::once((6.0, 11.0)).chain(dome).chain(std::iter::once((18.0, 11.0))));
            b.extend([(18.0, 15.0), (19.5, 17.0), (4.5, 17.0)]);
            (vec![b], vec![(12.0, 19.5, 1.6)])
        }
        G::Help => {
            let arc: Vec<(f32, f32)> = (0..=14).map(|i| { let a = std::f32::consts::PI * (1.0 + 1.25 * i as f32 / 14.0); (12.0 + 4.5 * a.cos(), 9.0 + 4.5 * a.sin()) }).collect();
            let mut q = arc;
            q.push((12.0, 15.0));
            (vec![q], vec![(12.0, 19.5, 1.2)])
        }
        G::Snow => {
            // Three strokes through the middle, each end with a little V pointing out (❄).
            let mut ls = Vec::new();
            for k in 0..3 {
                let a = std::f32::consts::PI * (0.5 + k as f32 / 3.0);
                ls.push(v(&[(12.0 - 9.5 * a.cos(), 12.0 - 9.5 * a.sin()), (12.0 + 9.5 * a.cos(), 12.0 + 9.5 * a.sin())]));
                for d in [a, a + std::f32::consts::PI] {
                    let (ex, ey) = (12.0 + 5.5 * d.cos(), 12.0 + 5.5 * d.sin());
                    let arm = |t: f32| (ex + 3.5 * (d + t).cos(), ey + 3.5 * (d + t).sin());
                    ls.push(vec![arm(0.85), (ex, ey), arm(-0.85)]);
                }
            }
            (ls, vec![])
        }
        G::Warn => (vec![v(&[(12.0, 3.0), (22.0, 20.5), (2.0, 20.5), (12.0, 3.0)]), v(&[(12.0, 9.0), (12.0, 14.5)])], vec![(12.0, 17.5, 1.1)]),
        G::Sun => {
            let mut ls = Vec::new();
            for k in 0..8 {
                let a = std::f32::consts::TAU * k as f32 / 8.0;
                ls.push(v(&[(12.0 + 7.0 * a.cos(), 12.0 + 7.0 * a.sin()), (12.0 + 10.0 * a.cos(), 12.0 + 10.0 * a.sin())]));
            }
            (ls, vec![(12.0, 12.0, 4.0)])
        }
        G::Flame => (vec![v(&[(12.0, 2.5), (16.0, 8.0), (18.5, 13.0), (17.5, 17.5), (14.5, 20.5), (12.0, 21.0), (9.5, 20.5), (6.5, 17.5), (5.5, 13.0), (7.5, 9.5), (9.5, 12.0), (10.5, 7.0), (12.0, 2.5)]),
                         v(&[(12.0, 12.5), (14.5, 16.0), (14.0, 18.5), (12.0, 19.5), (10.0, 18.5), (9.5, 16.0), (12.0, 12.5)])], vec![]),
        G::Drop => {
            // A point at the top, round at the bottom (💧).
            let mut d = vec![(12.0, 2.5)];
            d.extend((0..=20).map(|i| { let a = std::f32::consts::PI * (-0.17 + 1.34 * i as f32 / 20.0); (12.0 + 6.5 * a.cos(), 14.5 + 6.5 * a.sin()) }));
            d.push((12.0, 2.5));
            (vec![d], vec![])
        }
        G::Thermo => (vec![v(&[(10.0, 15.2), (10.0, 4.5), (11.0, 3.0), (13.0, 3.0), (14.0, 4.5), (14.0, 15.2)]), v(&[(12.0, 8.0), (12.0, 15.5)])], vec![(12.0, 18.0, 3.6)]),
        G::Sleep => (vec![v(&[(3.0, 10.0), (10.0, 10.0), (3.0, 19.0), (10.0, 19.0)]), v(&[(13.0, 4.0), (20.0, 4.0), (13.0, 12.0), (20.0, 12.0)])], vec![]),
        G::RingLeft | G::RingRight => {
            // A ring with a filled-in slice (◔ a quarter, ◕ three quarters).
            let part = if g == G::RingLeft { 0.25f32 } else { 0.75 };
            let mut w = vec![(12.0, 12.0)];
            w.extend((0..=24).map(|i| { let a = std::f32::consts::TAU * (-0.25 + part * i as f32 / 24.0); (12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin()) }));
            w.push((12.0, 12.0));
            (vec![w], vec![(12.0, 12.0, 9.0)])
        }
        G::Picture => (vec![v(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.0)]), v(&[(3.0, 17.0), (9.0, 11.0), (13.5, 15.5), (16.0, 13.0), (21.0, 18.0)])], vec![(16.0, 9.0, 1.6)]),
        G::Couch => (vec![v(&[(4.0, 11.0), (4.0, 7.0), (20.0, 7.0), (20.0, 11.0)]), v(&[(2.0, 12.0), (2.0, 17.0), (22.0, 17.0), (22.0, 12.0), (19.0, 12.0), (19.0, 14.0), (5.0, 14.0), (5.0, 12.0), (2.0, 12.0)]), v(&[(4.0, 17.0), (4.0, 19.0)]), v(&[(20.0, 17.0), (20.0, 19.0)])], vec![]),
        G::Tv => (vec![v(&[(3.0, 6.0), (21.0, 6.0), (21.0, 17.0), (3.0, 17.0), (3.0, 6.0)]), v(&[(8.0, 20.0), (16.0, 20.0)]), v(&[(9.0, 3.0), (12.0, 6.0), (15.0, 3.0)])], vec![]),
        G::Car => (vec![v(&[(3.0, 16.0), (3.0, 12.0), (6.0, 7.0), (18.0, 7.0), (21.0, 12.0), (21.0, 16.0), (3.0, 16.0)]), v(&[(3.0, 12.0), (21.0, 12.0)])], vec![(7.0, 17.0, 1.8), (17.0, 17.0, 1.8)]),
        G::Chat => (vec![v(&[(4.0, 5.0), (20.0, 5.0), (20.0, 16.0), (10.0, 16.0), (6.0, 20.0), (6.0, 16.0), (4.0, 16.0), (4.0, 5.0)])], vec![]),
        G::Headphones => {
            let arc: Vec<(f32, f32)> = (0..=16).map(|i| { let a = std::f32::consts::PI * (1.0 + i as f32 / 16.0); (12.0 + 8.0 * a.cos(), 13.0 + 8.0 * a.sin()) }).collect();
            (vec![arc, v(&[(4.0, 13.0), (4.0, 19.0), (7.0, 19.0), (7.0, 14.0), (4.0, 14.0)]), v(&[(20.0, 13.0), (20.0, 19.0), (17.0, 19.0), (17.0, 14.0), (20.0, 14.0)])], vec![])
        }
        G::Books => (vec![v(&[(4.0, 4.0), (8.0, 4.0), (8.0, 20.0), (4.0, 20.0), (4.0, 4.0)]), v(&[(9.0, 6.0), (13.0, 6.0), (13.0, 20.0), (9.0, 20.0), (9.0, 6.0)]), v(&[(14.0, 6.0), (17.0, 5.0), (21.0, 19.0), (18.0, 20.0), (14.0, 6.0)])], vec![]),
        G::Coffee => (vec![v(&[(4.0, 9.0), (17.0, 9.0), (17.0, 15.0), (14.0, 19.0), (7.0, 19.0), (4.0, 15.0), (4.0, 9.0)]), v(&[(17.0, 10.0), (20.0, 10.0), (20.0, 14.0), (17.0, 14.0)]), v(&[(8.0, 3.0), (8.0, 6.0)]), v(&[(12.0, 3.0), (12.0, 6.0)])], vec![]),
        G::Bed => (vec![v(&[(3.0, 6.0), (3.0, 19.0)]), v(&[(3.0, 15.0), (21.0, 15.0), (21.0, 19.0)]), v(&[(10.0, 15.0), (10.0, 10.0), (19.0, 10.0), (21.0, 12.0), (21.0, 15.0)])], vec![(6.5, 12.0, 1.8)]),
        G::Dumbbell => (vec![v(&[(7.0, 12.0), (17.0, 12.0)]), v(&[(5.0, 7.0), (7.0, 7.0), (7.0, 17.0), (5.0, 17.0), (5.0, 7.0)]), v(&[(17.0, 7.0), (19.0, 7.0), (19.0, 17.0), (17.0, 17.0), (17.0, 7.0)]), v(&[(3.0, 10.0), (3.0, 14.0)]), v(&[(21.0, 10.0), (21.0, 14.0)])], vec![]),
        G::Music => (vec![v(&[(9.0, 17.0), (9.0, 5.0), (19.0, 3.0), (19.0, 15.0)]), v(&[(9.0, 9.0), (19.0, 7.0)])], vec![(6.5, 17.5, 2.5), (16.5, 15.5, 2.5)]),
        G::Flask => (vec![v(&[(9.0, 3.0), (15.0, 3.0)]), v(&[(10.0, 3.0), (10.0, 9.0), (4.0, 19.0), (5.0, 21.0), (19.0, 21.0), (20.0, 19.0), (14.0, 9.0), (14.0, 3.0)]), v(&[(7.0, 15.0), (17.0, 15.0)])], vec![]),
        G::Baby => (vec![v(&[(9.0, 14.0), (10.5, 15.5), (13.5, 15.5), (15.0, 14.0)]), v(&[(11.0, 4.0), (12.0, 6.0)])], vec![(12.0, 12.0, 8.0), (9.5, 11.0, 0.8), (14.5, 11.0, 0.8)]),
        G::Wrench => (vec![v(&[(14.0, 4.0), (11.0, 7.0), (12.0, 10.0), (4.0, 18.0), (6.0, 20.0), (14.0, 12.0), (17.0, 13.0), (20.0, 10.0), (17.0, 9.0), (15.0, 7.0), (14.0, 4.0)])], vec![]),
        G::Plane => (vec![v(&[(12.0, 2.0), (13.5, 4.0), (13.5, 9.0), (21.0, 13.0), (21.0, 15.0), (13.5, 13.0), (13.5, 18.0), (16.0, 20.0), (16.0, 21.0), (12.0, 20.0), (8.0, 21.0), (8.0, 20.0), (10.5, 18.0), (10.5, 13.0), (3.0, 15.0), (3.0, 13.0), (10.5, 9.0), (10.5, 4.0), (12.0, 2.0)])], vec![]),
        G::Tent => (vec![v(&[(2.0, 20.0), (12.0, 4.0), (22.0, 20.0), (2.0, 20.0)]), v(&[(12.0, 4.0), (9.0, 20.0)]), v(&[(12.0, 4.0), (15.0, 20.0)])], vec![]),
        G::Mic => (vec![v(&[(9.0, 6.0), (9.0, 12.0), (10.0, 14.0), (14.0, 14.0), (15.0, 12.0), (15.0, 6.0), (14.0, 3.0), (10.0, 3.0), (9.0, 6.0)]), v(&[(6.0, 11.0), (7.0, 15.0), (12.0, 18.0), (17.0, 15.0), (18.0, 11.0)]), v(&[(12.0, 18.0), (12.0, 21.0)])], vec![]),
        G::Star => (vec![v(&[(12.0, 3.0), (14.6, 8.6), (20.6, 9.2), (16.1, 13.3), (17.4, 19.2), (12.0, 16.1), (6.6, 19.2), (7.9, 13.3), (3.4, 9.2), (9.4, 8.6), (12.0, 3.0)])], vec![]),
        G::Lock => (vec![v(&[(5.0, 11.0), (19.0, 11.0), (19.0, 21.0), (5.0, 21.0), (5.0, 11.0)]), v(&[(8.0, 11.0), (8.0, 7.5), (9.5, 4.5), (12.0, 3.5), (14.5, 4.5), (16.0, 7.5), (16.0, 11.0)])], vec![(12.0, 16.0, 1.2)]),
        G::Unlock => (vec![v(&[(5.0, 11.0), (19.0, 11.0), (19.0, 21.0), (5.0, 21.0), (5.0, 11.0)]), v(&[(8.0, 11.0), (8.0, 7.5), (9.5, 4.5), (12.0, 3.5), (14.5, 4.5), (16.0, 6.5)])], vec![(12.0, 16.0, 1.2)]),
        G::Dice => (vec![v(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0), (4.0, 4.0)])], vec![(8.5, 8.5, 1.3), (15.5, 8.5, 1.3), (12.0, 12.0, 1.3), (8.5, 15.5, 1.3), (15.5, 15.5, 1.3)]),
    }
}

/// A glyph's drawing, kept between frames (scrolling a long page redraws every frame: without this each icon's paths
/// were built, and on the graphics card tessellated, again every frame). Drawn again only when the glyph, its colour,
/// its line width or its size changes.
#[derive(Default)]
pub(crate) struct GlyphCache {
    cache: canvas::Cache,
    key: std::cell::Cell<Option<(G, Color, f32, iced::Size)>>,
}

impl<M> canvas::Program<M> for Glyph {
    type State = GlyphCache;
    fn draw(&self, st: &GlyphCache, renderer: &Renderer, _t: &Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let key = Some((self.g, self.c, self.w, bounds.size()));
        if st.key.get() != key {
            st.cache.clear();
            st.key.set(key);
        }
        vec![st.cache.draw(renderer, bounds.size(), |f| self.paint(f, bounds))]
    }
}

impl Glyph {
    fn paint(&self, f: &mut Frame, bounds: Rectangle) {
        let k = bounds.width.min(bounds.height) / 24.0;
        let (ls, cs) = lines(self.g);
        let stroke = || Stroke::default().with_color(self.c).with_width(self.w * k.max(0.5)).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round);
        for l in ls {
            if l.len() < 2 {
                continue;
            }
            let path = Path::new(|b| {
                b.move_to(Point::new(l[0].0 * k, l[0].1 * k));
                for pt in &l[1..] {
                    b.line_to(Point::new(pt.0 * k, pt.1 * k));
                }
            });
            f.stroke(&path, stroke());
        }
        for (x, y, r) in cs {
            let path = Path::circle(Point::new(x * k, y * k), r * k);
            if r < 2.0 {
                f.fill(&path, self.c);
            } else {
                f.stroke(&path, stroke());
            }
        }
    }
}

struct Meter;

impl<M> canvas::Program<M> for Meter {
    type State = ();
    fn draw(&self, _s: &(), _r: &Renderer, _t: &Theme, _b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        crate::app::frame_tick();
        vec![]
    }
}

/// CI's frame counter (app::bench, HEARTH_UI_FRAMES): a 1 px canvas that counts the frames drawn. Nothing without it.
pub fn frame_meter<'a, M: 'a>() -> Option<Element<'a, M>> {
    crate::app::bench()?;
    Some(cv(Meter).width(Length::Fixed(1.0)).height(Length::Fixed(1.0)).into())
}

/// A line icon at `size` px.
pub fn glyph<'a, M: 'a>(g: G, c: Color, size: f32, w: f32) -> Element<'a, M> {
    cv(Glyph { g, c, w }).width(Length::Fixed(size)).height(Length::Fixed(size)).into()
}

fn cv<P, M>(p: P) -> canvas::Canvas<P, M>
where
    P: canvas::Program<M>,
{
    canvas::Canvas::new(p)
}

// ------------------------------------------------------------------ graphs
/// A line graph of values 0..=max (Task Manager's Performance, Reliability's stability line), with the area under it
/// filled faintly and a dashed second line (`dashed`, e.g. compressed memory). Draws only when its values change.
pub struct Graph {
    pub values: Vec<f32>,
    pub dashed: Vec<f32>,
    pub max: f32,
    pub min: f32,
    pub color: Color,
    pub grid: Color,
    pub fill: bool,
    pub width: f32,
    /// Points sit in the middle of their column (Reliability) instead of on the edges (Performance).
    pub centred: bool,
    pub gridlines: Vec<f32>,
}

impl<M> canvas::Program<M> for Graph {
    type State = ();
    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, b.size());
        let span = (self.max - self.min).max(0.0001);
        let y_of = |v: f32| b.height - 3.0 - ((v - self.min) / span).clamp(0.0, 1.0) * (b.height - 6.0);
        for g in &self.gridlines {
            let y = y_of(*g);
            f.stroke(&Path::line(Point::new(0.0, y), Point::new(b.width, y)), Stroke::default().with_color(self.grid).with_width(1.0));
        }
        let draw = |f: &mut Frame, vals: &[f32], dashed: bool| {
            let n = vals.len();
            if n < 2 && !(self.centred && n == 1) {
                return;
            }
            let x_of = |i: usize| if self.centred { (i as f32 + 0.5) * b.width / n as f32 } else { i as f32 * b.width / (n - 1).max(1) as f32 };
            let line = Path::new(|p| {
                p.move_to(Point::new(x_of(0), y_of(vals[0])));
                for (i, v) in vals.iter().enumerate().skip(1) {
                    p.line_to(Point::new(x_of(i), y_of(*v)));
                }
            });
            if self.fill && !dashed {
                let area = Path::new(|p| {
                    p.move_to(Point::new(x_of(0), b.height));
                    for (i, v) in vals.iter().enumerate() {
                        p.line_to(Point::new(x_of(i), y_of(*v)));
                    }
                    p.line_to(Point::new(x_of(n - 1), b.height));
                    p.close();
                });
                f.fill(&area, Pal::a(self.color, 0.16));
            }
            let mut st = Stroke::default().with_color(self.color).with_width(self.width).with_line_join(LineJoin::Round).with_line_cap(LineCap::Round);
            if dashed {
                st.line_dash = canvas::LineDash { segments: &[5.0, 4.0], offset: 0 };
            }
            f.stroke(&line, st);
        };
        draw(&mut f, &self.values, false);
        if !self.dashed.is_empty() {
            draw(&mut f, &self.dashed, true);
        }
        vec![f.into_geometry()]
    }
}

pub fn graph<'a, M: 'a>(g: Graph, w: Length, h: Length) -> Element<'a, M> {
    cv(g).width(w).height(h).into()
}

/// A bar: `frac` of it in `c`, the rest in `bg` (memory composition, disk space).
pub fn bar<'a, M: 'a>(parts: Vec<(f32, Color)>, bg: Color, h: f32, r: f32) -> Element<'a, M> {
    let mut rw = row![];
    let total: f32 = parts.iter().map(|x| x.0.max(0.0)).sum::<f32>().min(1.0);
    for (fr, c) in parts {
        let fp = (fr.max(0.0) * 1000.0).round() as u16;
        if fp == 0 {
            continue;
        }
        rw = rw.push(container(Space::new()).width(Length::FillPortion(fp)).height(Length::Fixed(h)).style(boxed(c, 0.0, None)));
    }
    let rest = ((1.0 - total) * 1000.0).round() as u16;
    if rest > 0 {
        rw = rw.push(Space::new().width(Length::FillPortion(rest)).height(Length::Fixed(h)));
    }
    container(rw).width(Length::Fill).height(Length::Fixed(h)).clip(true).style(boxed(bg, r, None)).into()
}

/// A size in words: 1.2 GB, 340 MB.
pub fn bytes(b: f64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b.max(0.0);
    let mut i = 0;
    while v >= 1024.0 && i < u.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", v as u64, u[i])
    } else if v < 10.0 {
        format!("{:.1} {}", v, u[i])
    } else {
        format!("{:.0} {}", v, u[i])
    }
}


#[cfg(test)]
mod glass_tests {
    use super::*;

    #[test]
    fn reduced_motion_changes_button_paint_without_requesting_another_frame() {
        let now = Instant::now();
        let mut press = GlassPress::default();
        press.retarget(1.0, now, true);
        assert_eq!(press.amount(now), 1.0);
        assert!(!press.moving(now));
        press.retarget(-1.0, now, true);
        assert_eq!(press.amount(now), -1.0);
        assert!(!press.moving(now));
    }

    #[test]
    fn glass_button_only_moves_during_a_transition() {
        let now = Instant::now();
        let mut press = GlassPress::default();
        assert!(!press.moving(now));
        press.retarget(1.0, now, false);
        assert!(press.moving(now));
        let done = now + std::time::Duration::from_millis(motion::QUICK);
        assert_eq!(press.amount(done), 1.0);
        assert!(!press.moving(done));
    }
}

#[cfg(test)]
mod room_text_tests {
    use super::room_text_size;
    use serde_json::json;

    // The Mantel overhaul's desk-05: a room's own "Font and text" (Inter · 150 %) — apps opened in that room use its text
    // size; every other room, a room without one, or a broken value keeps Accessibility › Text size.
    #[test]
    fn the_room_youre_in_gives_its_own_text_size_and_nothing_else_does() {
        let a = json!({ "current": "couch", "act:couch": { "look": { "text": { "fontFamily": "Inter", "textScale": 1.5 } } }, "act:default": { "look": {} } });
        assert_eq!(room_text_size(&a), Some(1.5));
        assert_eq!(room_text_size(&json!({ "current": "default", "act:couch": a["act:couch"].clone() })), None);
        assert_eq!(room_text_size(&json!({ "act:default": { "look": { "text": { "textScale": 1.3 } } } })), Some(1.3), "no current: Desk");
        assert_eq!(room_text_size(&json!({ "current": "couch", "act:couch": { "look": { "text": { "textScale": "big" } } } })), None);
        assert_eq!(room_text_size(&json!({ "current": "gone" })), None);
        assert_eq!(room_text_size(&json!([])), None);
    }
}
