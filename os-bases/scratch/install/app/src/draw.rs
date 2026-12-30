//! The installer's pictures: its icons (a small reader for SVG path data), the beast, the ring and what's behind the window.

use crate::looks::{a, mix, Vars};
use iced::mouse::Cursor;
use iced::widget::canvas::{self, gradient, path::Builder, Canvas, Fill, LineCap, LineJoin, Path, Stroke, Style};
use iced::{Color, Element, Length, Point, Radians, Rectangle, Renderer, Size, Theme, Vector};

// ------------------------------------------------------------------ SVG path data

/// The numbers and letters of path data ("M4 6h16v12H4z", "14-.5", "0 0 1 20 0").
fn words(d: &str) -> Vec<(char, Vec<f32>)> {
    let mut out: Vec<(char, Vec<f32>)> = Vec::new();
    let mut n = String::new();
    let flush = |n: &mut String, out: &mut Vec<(char, Vec<f32>)>| {
        if let (Ok(v), Some(l)) = (n.parse::<f32>(), out.last_mut()) {
            l.1.push(v);
        }
        n.clear();
    };
    for c in d.chars() {
        match c {
            'a'..='z' | 'A'..='Z' => {
                flush(&mut n, &mut out);
                out.push((c, Vec::new()));
            }
            '-' if !n.is_empty() => {
                flush(&mut n, &mut out);
                n.push(c);
            }
            '.' if n.contains('.') => {
                flush(&mut n, &mut out);
                n.push(c);
            }
            '0'..='9' | '.' | '-' => n.push(c),
            _ => flush(&mut n, &mut out),
        }
    }
    flush(&mut n, &mut out);
    out
}

/// An SVG arc as Bézier curves (the way the SVG standard's notes say to).
fn arc(b: &mut Builder, from: Point, r: (f32, f32), turn: f32, large: bool, sweep: bool, to: Point) {
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return b.line_to(to);
    }
    let (sn, cs) = turn.to_radians().sin_cos();
    let (dx, dy) = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
    let (x, y) = (cs * dx + sn * dy, -sn * dx + cs * dy);
    let over = (x / rx).powi(2) + (y / ry).powi(2);
    if over > 1.0 {
        rx *= over.sqrt();
        ry *= over.sqrt();
    }
    let k = ((rx * ry).powi(2) - (rx * y).powi(2) - (ry * x).powi(2)).max(0.0) / ((rx * y).powi(2) + (ry * x).powi(2));
    let k = k.sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (k * rx * y / ry, -k * ry * x / rx);
    let centre = Point::new(cs * cx - sn * cy + (from.x + to.x) / 2.0, sn * cx + cs * cy + (from.y + to.y) / 2.0);
    let t0 = ((y - cy) / ry).atan2((x - cx) / rx);
    let mut dt = ((-y - cy) / ry).atan2((-x - cx) / rx) - t0;
    let full = std::f32::consts::TAU;
    if sweep && dt < 0.0 {
        dt += full;
    } else if !sweep && dt > 0.0 {
        dt -= full;
    }
    let n = (dt.abs() / std::f32::consts::FRAC_PI_2 - 1e-3).ceil().max(1.0);
    let step = dt / n;
    let h = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |u: f32, v: f32| Point::new(centre.x + cs * rx * u - sn * ry * v, centre.y + sn * rx * u + cs * ry * v);
    for i in 0..n as usize {
        let (s0, c0) = (t0 + step * i as f32).sin_cos();
        let (s1, c1) = (t0 + step * (i + 1) as f32).sin_cos();
        b.bezier_curve_to(at(c0 - h * s0, s0 + h * c0), at(c1 + h * s1, s1 - h * c1), at(c1, s1));
    }
}

/// Path data as a path, scaled by `k` and moved by `o`.
pub fn path(d: &str, k: f32, o: Vector) -> Path {
    Path::new(|b| {
        let m = |p: Point| Point::new(p.x * k + o.x, p.y * k + o.y);
        let (mut at, mut start) = (Point::ORIGIN, Point::ORIGIN);
        for (c, v) in words(d) {
            let rel = c.is_ascii_lowercase();
            let mut first = true;
            let mut i = 0;
            loop {
                let need = match c.to_ascii_uppercase() { 'M' | 'L' => 2, 'H' | 'V' => 1, 'C' => 6, 'A' => 7, _ => 0 };
                if need > 0 && i + need > v.len() {
                    break;
                }
                let p = |j: usize| if rel { Point::new(at.x + v[i + j], at.y + v[i + j + 1]) } else { Point::new(v[i + j], v[i + j + 1]) };
                match c.to_ascii_uppercase() {
                    'M' if first => {
                        at = p(0);
                        start = at;
                        b.move_to(m(at));
                    }
                    'M' | 'L' => {
                        at = p(0);
                        b.line_to(m(at));
                    }
                    'H' => {
                        at.x = if rel { at.x + v[i] } else { v[i] };
                        b.line_to(m(at));
                    }
                    'V' => {
                        at.y = if rel { at.y + v[i] } else { v[i] };
                        b.line_to(m(at));
                    }
                    'C' => {
                        let to = p(4);
                        b.bezier_curve_to(m(p(0)), m(p(2)), m(to));
                        at = to;
                    }
                    'A' => {
                        let to = if rel { Point::new(at.x + v[i + 5], at.y + v[i + 6]) } else { Point::new(v[i + 5], v[i + 6]) };
                        arc(b, m(at), (v[i] * k, v[i + 1] * k), v[i + 2], v[i + 3] != 0.0, v[i + 4] != 0.0, m(to));
                        at = to;
                    }
                    _ => {
                        b.close();
                        at = start;
                        break;
                    }
                }
                first = false;
                i += need;
            }
        }
    })
}

// ------------------------------------------------------------------ icons (the page's IC)

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum S {
    P(&'static str),
    /// Fainter (the Wi-Fi arcs a weak network doesn't reach).
    Faint(&'static str),
    Circle(f32, f32, f32),
    Dot(f32, f32, f32),
    Rect(f32, f32, f32, f32, f32),
    Filled(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon(pub &'static [S], pub f32);

pub const GLOBE: Icon = Icon(&[S::Circle(12.0, 12.0, 9.0), S::P("M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18")], 1.7);
pub const ROTATE: Icon = Icon(&[S::Rect(7.0, 3.0, 10.0, 18.0, 2.0), S::P("M3 9a9 9 0 0 1 4-5M21 15a9 9 0 0 1-4 5")], 1.8);
pub const LOCK: Icon = Icon(&[S::Rect(5.0, 11.0, 14.0, 9.0, 2.0), S::P("M8 11V8a4 4 0 0 1 8 0v3")], 1.8);
pub const DRIVE: Icon = Icon(&[S::P("M4 6h16v12H4zM4 14h16"), S::Dot(17.0, 16.0, 1.0)], 1.7);
pub const USB: Icon = Icon(&[S::Rect(8.0, 2.0, 8.0, 7.0, 0.0), S::P("M6 9h12v9a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4z")], 1.7);
pub const POWER: Icon = Icon(&[S::P("M12 3v8"), S::P("M6.3 6.3a8 8 0 1 0 11.4 0")], 1.9);
pub const WIRED: Icon = Icon(&[S::Rect(4.0, 4.0, 16.0, 11.0, 2.0), S::P("M8 15v5h8v-5M10 8h4")], 1.8);
pub const REFRESH: Icon = Icon(&[S::P("M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5")], 1.9);
pub const CHECK: Icon = Icon(&[S::P("M5 12.5l4.5 4.5L19 7.5")], 2.2);
pub const PAD: Icon = Icon(&[S::P("M7 8h10a4 4 0 0 1 3.9 3.1l1 4.6a2.5 2.5 0 0 1-4.3 2.1L15.5 16h-7l-2.1 1.8a2.5 2.5 0 0 1-4.3-2.1l1-4.6A4 4 0 0 1 7 8zM8 11v3M6.5 12.5h3M15.5 12h.01M17.5 13.5h.01")], 1.7);
pub const CROSS: Icon = Icon(&[S::P("M6 6l12 12M18 6L6 18")], 1.8);
pub const BACK: Icon = Icon(&[S::P("M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2")], 1.8);
pub const MIND: Icon = Icon(&[S::P("M12 4l9 16H3zM12 10v4M12 17h.01")], 1.8);
pub const WARN: Icon = Icon(&[S::P("M12 3l10 18H2z"), S::P("M12 10v5M12 18h.01")], 1.8);
pub const CLOCK: Icon = Icon(&[S::Circle(12.0, 12.0, 9.0), S::P("M12 7v5l3 2")], 1.7);
pub const BRUSH: Icon = Icon(&[S::P("M14 4l6 6-8 8H6v-6z"), S::P("M4 20h4")], 1.7);
pub const SHIFT: Icon = Icon(&[S::P("M12 4l8 8h-4v7H8v-7H4z")], 2.0);
pub const DELETE: Icon = Icon(&[S::P("M9 5h12v14H9l-6-7zM12 9.5l5 5M17 9.5l-5 5")], 2.0);
pub const KEYS: Icon = Icon(&[S::Rect(2.0, 6.0, 20.0, 12.0, 2.0), S::P("M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8")], 1.7);
pub const DOWN: Icon = Icon(&[S::P("M7 10l5 5 5-5")], 1.9);
pub const LEFT: Icon = Icon(&[S::P("M20 12H4M10 6l-6 6 6 6")], 1.9);
pub const PERSON: Icon = Icon(&[S::Circle(12.0, 9.0, 3.8), S::P("M4.5 20.3c.8-5.2 14.2-5.2 15 0")], 1.7);
pub const EYE: Icon = Icon(&[S::P("M3 12c4.5-6.8 13.5-6.8 18 0-4.5 6.8-13.5 6.8-18 0z"), S::Circle(12.0, 12.0, 2.6)], 1.7);
pub const ACCESS: Icon = Icon(&[S::Circle(12.0, 5.0, 1.9), S::P("M4.5 9l7.5 1.5L19.5 9M12 10.5V15M12 15l-3 6M12 15l3 6")], 1.7);
pub const VOLUME: Icon = Icon(&[S::P("M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"), S::P("M15.5 9a4.2 4.2 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11")], 1.7);
pub const MUTED: Icon = Icon(&[S::P("M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"), S::P("M15.5 9.5l5 5M20.5 9.5l-5 5")], 1.7);
pub const SLIDERS: Icon = Icon(&[S::P("M3 8.5h10M18 8.5h3M3 15.5h3M11 15.5h10"), S::Circle(15.5, 8.5, 2.5), S::Circle(8.5, 15.5, 2.5)], 1.7);
pub const FIX: Icon = Icon(&[S::P("M15 4.500a4.5 4.5 0 0 0-4.5 6L3.8 17.2l3 3L13.5 13.500a4.5 4.5 0 0 0 6-4.500l-3 2.2-3-3z")], 1.7);
pub const MONITOR: Icon = Icon(&[S::Rect(4.0, 5.0, 16.0, 11.0, 1.5), S::P("M12 16v4M8.5 20h7")], 1.7);
const WIFI: [Icon; 5] = [
    Icon(&[S::Faint("M2 9a15 15 0 0 1 20 0"), S::Faint("M5 12.5a10 10 0 0 1 14 0"), S::Faint("M8.5 16a5 5 0 0 1 7 0"), S::Dot(12.0, 19.0, 1.2)], 1.8),
    Icon(&[S::Faint("M2 9a15 15 0 0 1 20 0"), S::Faint("M5 12.5a10 10 0 0 1 14 0"), S::Faint("M8.5 16a5 5 0 0 1 7 0"), S::Dot(12.0, 19.0, 1.2)], 1.8),
    Icon(&[S::Faint("M2 9a15 15 0 0 1 20 0"), S::Faint("M5 12.5a10 10 0 0 1 14 0"), S::P("M8.5 16a5 5 0 0 1 7 0"), S::Dot(12.0, 19.0, 1.2)], 1.8),
    Icon(&[S::Faint("M2 9a15 15 0 0 1 20 0"), S::P("M5 12.5a10 10 0 0 1 14 0"), S::P("M8.5 16a5 5 0 0 1 7 0"), S::Dot(12.0, 19.0, 1.2)], 1.8),
    Icon(&[S::P("M2 9a15 15 0 0 1 20 0"), S::P("M5 12.5a10 10 0 0 1 14 0"), S::P("M8.5 16a5 5 0 0 1 7 0"), S::Dot(12.0, 19.0, 1.2)], 1.8),
];
pub fn wifi(bars: u32) -> Icon {
    WIFI[bars.min(4) as usize]
}

/// One picture on a canvas of its own, drawn again only when it's another one.
struct Pic<T>(T);

trait Paint: Clone + PartialEq + 'static {
    fn paint(&self, f: &mut canvas::Frame, s: Size);
}

impl<M, T: Paint> canvas::Program<M> for Pic<T> {
    type State = (canvas::Cache, std::cell::RefCell<Option<T>>);
    fn draw(&self, st: &Self::State, r: &Renderer, _: &Theme, b: Rectangle, _: Cursor) -> Vec<canvas::Geometry> {
        if st.1.borrow().as_ref() != Some(&self.0) {
            st.0.clear();
            *st.1.borrow_mut() = Some(self.0.clone());
        }
        vec![st.0.draw(r, b.size(), |f| self.0.paint(f, b.size()))]
    }
}

fn pic<'a, M: 'a, T: Paint>(t: T, w: impl Into<Length>, h: impl Into<Length>) -> Element<'a, M> {
    Canvas::new(Pic(t)).width(w).height(h).into()
}

fn stroke(c: Color, w: f32) -> Stroke<'static> {
    Stroke { style: Style::Solid(c), width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

#[derive(Clone, PartialEq)]
struct IconP(Icon, Color);
impl Paint for IconP {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let (k, z, c) = (s.width / 24.0, Vector::ZERO, self.1);
        let w = self.0 .1 * k;
        for x in self.0 .0 {
            match *x {
                S::P(d) => f.stroke(&path(d, k, z), stroke(c, w)),
                S::Faint(d) => f.stroke(&path(d, k, z), stroke(a(c, 0.3 * c.a), w)),
                S::Circle(x, y, r) => f.stroke(&Path::circle(Point::new(x * k, y * k), r * k), stroke(c, w)),
                S::Dot(x, y, r) => f.fill(&Path::circle(Point::new(x * k, y * k), r * k), c),
                S::Rect(x, y, rw, rh, r) => f.stroke(&Path::rounded_rectangle(Point::new(x * k, y * k), Size::new(rw * k, rh * k), (r * k).into()), stroke(c, w)),
                S::Filled(d) => f.fill(&path(d, k, z), c),
            }
        }
    }
}
pub fn icon<'a, M: 'a>(i: Icon, c: Color, size: f32) -> Element<'a, M> {
    pic(IconP(i, c), size, size)
}

// ------------------------------------------------------------------ the beast, the ring, what's behind

fn down(from: Point, to: Point, stops: &[(f32, Color)]) -> Fill {
    let mut g = gradient::Linear::new(from, to);
    for (o, c) in stops {
        g = g.add_stop(*o, *c);
    }
    Fill { style: Style::Gradient(canvas::Gradient::Linear(g)), ..Fill::default() }
}

/// A round light: its middle, how far it reaches, and its colour (full in the middle, nothing at its edge).
type Light = ((f32, f32), (f32, f32), Color);

type Kept = std::cell::RefCell<Vec<(String, iced::widget::image::Handle)>>;
thread_local! {
    /// Pictures of light made before, by what's in them.
    static KEPT: Kept = const { std::cell::RefCell::new(Vec::new()) };
}

/// A picture of light, a quarter of the size it's shown at (it's all soft): on `under` (top and bottom colour) where given,
/// else see-through. Worked out in full and only then rounded, with a little unevenness, so there are no rings in it.
fn lit(w: f32, h: f32, under: Option<(Color, Color)>, lights: &[Light], round: bool) -> iced::widget::image::Handle {
    let (iw, ih) = (((w / 4.0) as u32).max(2), ((h / 4.0) as u32).max(2));
    let key = format!("{iw}x{ih} {under:?} {lights:?} {round}");
    if let Some(i) = KEPT.with_borrow(|k| k.iter().find(|x| x.0 == key).map(|x| x.1.clone())) {
        return i;
    }
    let mut px = Vec::with_capacity((iw * ih * 4) as usize);
    for y in 0..ih {
        for x in 0..iw {
            let (fx, fy) = ((x as f32 + 0.5) * w / iw as f32, (y as f32 + 0.5) * h / ih as f32);
            let mut c = under.map(|(t, b)| mix(t, b, fy / h));
            let mut alone = (Color::TRANSPARENT, 0.0f32);
            for ((lx, ly), (rx, ry), l) in lights {
                let d = (((fx - lx) / rx).powi(2) + ((fy - ly) / ry).powi(2)).sqrt();
                // straight down for the page's gradients, bell-shaped for a blurred shadow
                let k = if round { (-(d * 2.1).powi(2)).exp() * if d < 1.0 { 1.0 - d.powi(6) } else { 0.0 } } else { (1.0 - d).max(0.0) };
                match &mut c {
                    Some(c) => *c = mix(*c, *l, l.a * k),
                    None => alone = (*l, alone.1.max(l.a * k)),
                }
            }
            let bump = ((x * 7 + y * 13 + (x ^ y) * 5) % 16) as f32 / 16.0;
            let q = |v: f32| (v * 255.0 + bump).clamp(0.0, 255.0) as u8;
            match c {
                Some(c) => px.extend([q(c.r), q(c.g), q(c.b), 255]),
                None => px.extend([(alone.0.r * 255.0) as u8, (alone.0.g * 255.0) as u8, (alone.0.b * 255.0) as u8, q(alone.1)]),
            }
        }
    }
    let i = iced::widget::image::Handle::from_rgba(iw, ih, px);
    KEPT.with_borrow_mut(|k| {
        if k.len() > 12 {
            k.remove(0);
        }
        k.push((key, i.clone()));
    });
    i
}

fn show<'a, M: 'a>(i: iced::widget::image::Handle, opacity: f32) -> Element<'a, M> {
    iced::widget::image(i).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Fill).opacity(opacity).into()
}

/// The warm light on the window's left side: nothing of it reaches the side's edges.
pub fn glow<'a, M: 'a>(v: &Vars, w: f32, h: f32) -> Element<'a, M> {
    let (rx, ry) = (w * 0.5, h * 0.38);
    show(lit(w, h, None, &[((w * 0.5, h * 0.6), (rx, ry), v.glow)], true), 1.0)
}

thread_local! {
    /// The pictures that come with it, read once.
    static OWN: [iced::widget::image::Handle; 4] = [
        &include_bytes!("../assets/emblem.png")[..], &include_bytes!("../assets/emblem-small.png")[..], &include_bytes!("../assets/back-dark.jpg")[..], &include_bytes!("../assets/back-light.jpg")[..],
    ].map(iced::widget::image::Handle::from_bytes);
}
fn own(i: usize) -> iced::widget::image::Handle {
    OWN.with(|o| o[i].clone())
}

/// Brackhorn's beast.
pub fn beast<'a, M: 'a>(size: f32) -> Element<'a, M> {
    iced::widget::image(own(usize::from(size < 80.0))).width(size).height(size).content_fit(iced::ContentFit::Contain).into()
}

/// What's behind the window: the desktop's own picture.
pub fn backdrop<'a, M: 'a>(v: &Vars) -> Element<'a, M> {
    iced::widget::image(own(if v.light { 3 } else { 2 })).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Cover).into()
}

/// The big six-sided picture on the window's left side.
#[derive(Clone, PartialEq)]
struct Hex(Icon, Color, Color);
impl Paint for Hex {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let k = s.width / 88.0;
        let shape = Path::new(|b| {
            for i in 0..6 {
                let t = (60.0 * i as f32 - 90.0).to_radians();
                let p = Point::new((44.0 + 36.0 * t.cos()) * k, (44.0 + 36.0 * t.sin()) * k);
                if i == 0 { b.move_to(p) } else { b.line_to(p) }
            }
            b.close();
        });
        let (top, low) = (Point::new(0.0, 8.0 * k), Point::new(0.0, 80.0 * k));
        let fill = down(top, low, &[(0.0, self.1), (1.0, self.2)]);
        let Style::Gradient(g) = fill.style else { return };
        f.stroke(&shape, Stroke { style: Style::Gradient(g), width: 16.0 * k, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Stroke::default() });
        f.fill(&shape, fill);
        let size = s.width * 0.42;
        f.with_save(|f| {
            f.translate(Vector::new((s.width - size) / 2.0, (s.height - size) / 2.0));
            IconP(Icon(self.0 .0, 1.7), Color::WHITE).paint(f, Size::new(size, size));
        });
    }
}
pub fn hexagon<'a, M: 'a>(i: Icon, top: Color, low: Color, size: f32) -> Element<'a, M> {
    pic(Hex(i, top, low), size, size)
}

/// The ring round the beast while Brackhorn is being put on the PC (0 to 100).
#[derive(Clone, PartialEq)]
struct Ring(Vars, f32);
impl Paint for Ring {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let (v, c, wide) = (&self.0, Point::new(s.width / 2.0, s.height / 2.0), s.width * 0.052);
        let r = s.width * 0.44;
        f.stroke(&Path::circle(c, r), Stroke { style: Style::Solid(a(v.text, 0.13)), width: wide, ..Stroke::default() });
        let done = (self.1 / 100.0).clamp(0.0, 1.0);
        if done > 0.0 {
            let Style::Gradient(g) = down(Point::ORIGIN, Point::new(s.width, s.height), &[(0.0, mix(v.hot, Color::WHITE, 0.3)), (1.0, v.btn_hi)]).style else { return };
            let from = -std::f32::consts::FRAC_PI_2;
            let arc = Path::new(|b| b.arc(canvas::path::Arc { center: c, radius: r, start_angle: Radians(from), end_angle: Radians(from + done * std::f32::consts::TAU) }));
            f.stroke(&arc, Stroke { style: Style::Gradient(g), width: wide, line_cap: LineCap::Round, ..Stroke::default() });
        }
    }
}
pub fn ring<'a, M: 'a>(v: &Vars, pct: f32, size: f32) -> Element<'a, M> {
    pic(Ring(*v, pct), size, size)
}

/// A little desktop, dark or light, to pick by looking at it.
#[derive(Clone, PartialEq)]
struct Preview(bool);
impl Paint for Preview {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let c = |h: &str| crate::looks::hex(h).unwrap_or(Color::BLACK);
        let (back, window, ink) = if self.0 { ([c("#f6e3d2"), c("#f0b98e"), c("#d9794a")], c("#fdfaf8"), c("#2a2022")) } else { ([c("#1a0f12"), c("#7a2a1c"), c("#ff9a52")], c("#1b1719"), c("#f4ebe3")) };
        let k = s.height / 150.0;
        let bar = |x: f32, y: f32, w: f32, h: f32, r: f32| Path::rounded_rectangle(Point::new(x, y * k), Size::new(w, h * k), (r * k).into());
        f.fill(&bar(0.0, 0.0, s.width, 150.0, 10.0), down(Point::ORIGIN, Point::new(s.width, s.height), &[(0.0, back[0]), (0.55, back[1]), (1.0, back[2])]));
        f.fill(&bar(26.0 * k, 20.0, 170.0 * k, 88.0, 8.0), window);
        f.fill(&bar(40.0 * k, 34.0, 70.0 * k, 7.0, 3.5), ink);
        f.fill(&bar(40.0 * k, 50.0, 110.0 * k, 7.0, 3.5), a(ink, 0.4));
        f.fill(&bar(s.width / 2.0 - 90.0 * k, 125.0, 180.0 * k, 16.0, 6.0), window);
    }
}
pub fn preview<'a, M: 'a>(light: bool, tall: f32) -> Element<'a, M> {
    pic(Preview(light), Length::Fill, tall)
}

/// Left to right.
pub fn across(from: Color, to: Color) -> iced::Background {
    turned(from, to, std::f32::consts::FRAC_PI_2)
}
/// Top to bottom, the main button's colours.
pub fn below(from: Color, to: Color) -> iced::Background {
    turned(from, to, std::f32::consts::PI)
}
fn turned(from: Color, to: Color, way: f32) -> iced::Background {
    iced::Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(Radians(way)).add_stop(0.0, from).add_stop(1.0, to)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_data_is_read_like_a_browser_does() {
        assert_eq!(words("M4 6h16v12H4z"), [('M', vec![4.0, 6.0]), ('h', vec![16.0]), ('v', vec![12.0]), ('H', vec![4.0]), ('z', vec![])]);
        assert_eq!(words("a9 9 0 0 1 4-5"), [('a', vec![9.0, 9.0, 0.0, 0.0, 1.0, 4.0, -5.0])]);
        assert_eq!(words("l.5.5-1-.25"), [('l', vec![0.5, 0.5, -1.0, -0.25])]);
        // every icon's path has whole commands: nothing is quietly left out of a shape
        for i in [GLOBE, ROTATE, LOCK, DRIVE, USB, POWER, WIRED, REFRESH, CHECK, PAD, WARN, CLOCK, BRUSH, KEYS, SHIFT, DELETE, DOWN, LEFT, PERSON, EYE, ACCESS, VOLUME, MUTED, SLIDERS, FIX, MONITOR, WIFI[0], WIFI[4]] {
            for s in i.0 {
                if let S::P(d) | S::Faint(d) | S::Filled(d) = s {
                    for (c, v) in words(d) {
                        let n = match c.to_ascii_uppercase() { 'M' | 'L' => 2, 'H' | 'V' => 1, 'C' => 6, 'A' => 7, 'Z' => 1, x => panic!("{x} in {d}") };
                        assert_eq!(v.len() % n, 0, "{c} {v:?} in {d}");
                    }
                }
            }
        }
    }
}
