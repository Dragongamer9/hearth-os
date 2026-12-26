//! The page's pictures: its icons, the flame, Hearth's mark and the backdrop, drawn from the same SVG shapes and colours
//! as ui/installer.html (a small reader for SVG path data, so the shapes are the page's own text, not redrawn by hand).

use crate::looks::{a, mix, Frame, Vars};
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
pub const BT: Icon = Icon(&[S::P("M7 7l10 10-5 4V3l5 4L7 17")], 1.7);
pub const WARN: Icon = Icon(&[S::P("M12 3l10 18H2z"), S::P("M12 10v5M12 18h.01")], 1.8);
pub const CLOCK: Icon = Icon(&[S::Circle(12.0, 12.0, 9.0), S::P("M12 7v5l3 2")], 1.7);
pub const BRUSH: Icon = Icon(&[S::P("M14 4l6 6-8 8H6v-6z"), S::P("M4 20h4")], 1.7);
pub const MOON: Icon = Icon(&[S::P("M20 14A8 8 0 0 1 10 4a8 8 0 1 0 10 10z")], 1.7);
pub const SUN: Icon = Icon(&[S::Circle(12.0, 12.0, 4.0), S::P("M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4")], 1.7);
pub const AUTO: Icon = Icon(&[S::Circle(12.0, 12.0, 8.0), S::Filled("M12 4a8 8 0 0 1 0 16z")], 1.7);
pub const SHIFT: Icon = Icon(&[S::P("M12 4l8 8h-4v7H8v-7H4z")], 2.0);
pub const DELETE: Icon = Icon(&[S::P("M9 5h12v14H9l-6-7zM12 9.5l5 5M17 9.5l-5 5")], 2.0);
pub const KEYS: Icon = Icon(&[S::Rect(2.0, 6.0, 20.0, 12.0, 2.0), S::P("M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8")], 1.7);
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

// ------------------------------------------------------------------ the flame, the mark

const FLAME: &str = "M32 4c4 10 14 16 14 30a14 14 0 0 1-28 0c0-8 4-12 7-16 1 5 3 7 6 8-2-8 0-15 1-22z";
const CORE: &str = "M32 30c2 5 7 7 7 13a7 7 0 0 1-14 0c0-4 3-6 4-9 1 3 2 4 3 4z";

fn down(from: Point, to: Point, stops: &[(f32, Color)]) -> Fill {
    let mut g = gradient::Linear::new(from, to);
    for (o, c) in stops {
        g = g.add_stop(*o, *c);
    }
    Fill { style: Style::Gradient(canvas::Gradient::Linear(g)), ..Fill::default() }
}

/// A round light: its middle, how far it reaches, and its colour (the page's radial-gradient: full in the middle, nothing
/// at its edge).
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

/// The big flame's glow over the whole window: `at` its middle, `size` the flame's, `breath` 0 to 1.
pub fn glow<'a, M: 'a>(v: &Vars, window: Size, at: Point, size: f32, breath: f32) -> Element<'a, M> {
    let reach = size * 0.85;
    show(lit(window.width, window.height, None, &[((at.x, at.y), (reach, reach), a(v.accent, v.glow.a * 1.05))], true), 0.78 + 0.22 * breath)
}

#[derive(Clone, PartialEq)]
struct FlameP {
    v: Vars,
    size: f32,
}
impl Paint for FlameP {
    fn paint(&self, f: &mut canvas::Frame, _: Size) {
        let v = &self.v;
        let k = self.size / 64.0;
        let (top, bot) = (mix(v.accent, v.accent2, 0.4), mix(v.accent, v.danger, 0.3));
        let core = mix(v.accent2, Color::WHITE, if v.light { 0.45 } else { 0.3 });
        f.fill(&path(FLAME, k, Vector::ZERO), down(Point::new(0.0, 4.0 * k), Point::new(0.0, 48.0 * k), &[(0.0, top), (1.0, bot)]));
        f.fill(&path(CORE, k, Vector::ZERO), core);
    }
}
pub fn flame<'a, M: 'a>(v: &Vars, size: f32) -> Element<'a, M> {
    pic(FlameP { v: *v, size }, size, size)
}

/// Hearth's mark (the page's #hearth-mark), for the first moment.
#[derive(Clone, PartialEq)]
struct Mark;
impl Paint for Mark {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let k = s.width / 512.0;
        let c = |h: &str| crate::looks::hex(h).unwrap_or(Color::WHITE);
        let p = |x: f32, y: f32| Point::new(x * k, y * k);
        let Style::Gradient(stone) = down(p(0.0, 108.0), p(0.0, 475.0), &[(0.0, c("#f6ece0")), (1.0, c("#cdbba8"))]).style else { return };
        let st = |w: f32| Stroke { style: Style::Gradient(stone), width: w * k, line_cap: LineCap::Round, ..Stroke::default() };
        f.stroke(&path("M112 432V252A144 144 0 0 1 400 252V432", k, Vector::ZERO), st(30.0));
        f.stroke(&path("M76 462H436", k, Vector::ZERO), st(26.0));
        f.fill(
            &path("M256 168C298 222 340 262 340 332C340 386 302 422 256 422C210 422 172 386 172 332C172 294 190 266 212 244C210 276 222 298 242 306C232 258 236 212 256 168Z", k, Vector::ZERO),
            down(p(0.0, 168.0), p(0.0, 422.0), &[(0.0, c("#ffd166")), (0.55, c("#ff8a3d")), (1.0, c("#e5483b"))]),
        );
        f.fill(&path("M258 284C280 314 300 338 300 368C300 394 282 412 258 412C234 412 216 394 216 368C216 340 238 316 258 284Z", k, Vector::ZERO), down(p(0.0, 284.0), p(0.0, 412.0), &[(0.0, c("#fff6d6")), (1.0, c("#ffc24f"))]));
    }
}
pub fn mark<'a, M: 'a>(size: f32) -> Element<'a, M> {
    pic(Mark, size, size)
}

// ------------------------------------------------------------------ behind everything, and over it

#[derive(Clone, PartialEq)]
struct Backdrop(Vars);
impl Paint for Backdrop {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let v = &self.0;
        let (w, h) = (s.width, s.height);
        match v.frame {
            Frame::Neon => {
                // The page's floor: a sheet with lines 80 and 40 apart, laid back 55 degrees and seen from 400 away,
                // its near edge 40 below the screen.
                let (sin, cos) = 55f32.to_radians().sin_cos();
                let at = |x: f32, d: f32| {
                    let k = 400.0 / (400.0 + d * sin);
                    Point::new(w / 2.0 + x * k, h + 40.0 - d * cos * k)
                };
                let (half, deep) = (w * 0.6, 340.0);
                let sheet = Path::new(|b| {
                    b.move_to(at(-half, 0.0));
                    for q in [at(half, 0.0), at(half, deep), at(-half, deep)] {
                        b.line_to(q);
                    }
                    b.close();
                });
                let line = Stroke { style: Style::Solid(v.soft2), width: 1.0, ..Stroke::default() };
                let mut x = -half;
                while x <= half {
                    f.stroke(&Path::line(at(x, 0.0), at(x, deep)), line);
                    x += 80.0;
                }
                let mut d = 0.0;
                while d <= deep {
                    f.stroke(&Path::line(at(-half, d), at(half, d)), line);
                    d += 40.0;
                }
                f.fill(&sheet, down(at(0.0, deep), at(0.0, 0.0), &[(0.0, a(v.glow, 0.0)), (1.0, v.glow)]));
            }
            Frame::Wood => {
                let mut x = 0.0;
                while x < w {
                    f.fill_rectangle(Point::new(x, 0.0), Size::new(3.0, h), if v.light { a(Color::BLACK, 0.025) } else { a(Color::WHITE, 0.018) });
                    x += 22.0;
                }
                x = 0.0;
                while !v.light && x < w {
                    f.fill_rectangle(Point::new(x, 0.0), Size::new(1.0, h), a(Color::BLACK, 0.08));
                    x += 140.0;
                }
            }
            _ => {}
        }
    }
}
pub fn backdrop<'a, M: 'a>(v: &Vars, window: Size) -> Element<'a, M> {
    let (w, h) = (window.width, window.height);
    let mut l: Vec<Light> = vec![((w * 0.5, h * 1.1), (900.0 * 0.7, 400.0 * 0.7), v.glow), ((w * 0.78, h * 0.6), (1000.0 * 0.62, 560.0 * 0.62), v.glow)];
    if v.frame == Frame::Frost {
        l.push(((w * 0.3, h * 0.2), (600.0 * 0.6, 300.0 * 0.6), v.soft));
        l.push(((w * 0.8, h * 0.3), (500.0 * 0.6, 300.0 * 0.6), v.soft2));
    }
    let light = show(lit(w, h, Some((v.bg2, v.bg)), &l, false), 1.0);
    if matches!(v.frame, Frame::Neon | Frame::Wood) { iced::widget::stack![light, pic(Backdrop(*v), Length::Fill, Length::Fill)].into() } else { light }
}

#[derive(Clone, PartialEq)]
struct Scan(bool);
impl Paint for Scan {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let c = a(Color::BLACK, if self.0 { 0.035 } else { 0.12 });
        let mut y = 0.0;
        while y < s.height {
            f.fill_rectangle(Point::new(0.0, y), Size::new(s.width, 2.0), c);
            y += 4.0;
        }
    }
}
pub fn scanlines<'a, M: 'a>(light: bool) -> Element<'a, M> {
    pic(Scan(light), Length::Fill, Length::Fill)
}

/// The sparks beside the flame while Hearth is being copied.
#[derive(Clone, PartialEq)]
struct Embers(Vars, u32);
impl Paint for Embers {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        for (x, y, r, late) in [(0.62, 0.92, 2.0, 0.0), (0.90, 0.86, 1.5, 2.4), (0.76, 0.96, 2.5, 4.6)] {
            let t = ((self.1 as f32 / 10.0 + late) % 7.0) / 7.0;
            let seen = if t < 0.1 { t * 10.0 } else { (1.0 - t) / 0.9 };
            let c = Point::new(s.width * x, s.height * y - 420.0 * t);
            f.fill(&Path::circle(c, r * 2.6), a(self.0.accent, 0.25 * seen));
            f.fill(&Path::circle(c, r), a(self.0.btn_hi, seen));
        }
    }
}
/// `t`: tenths of a second.
pub fn embers<'a, M: 'a>(v: &Vars, t: u32) -> Element<'a, M> {
    pic(Embers(*v, t), Length::Fill, Length::Fill)
}

/// The dot that says controllers are being looked for: rings going out from it.
#[derive(Clone, PartialEq)]
struct Ping(Vars, Option<u32>);
impl Paint for Ping {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let c = Point::new(s.width / 2.0, s.height / 2.0);
        if let Some(t) = self.1 {
            let k = (1.0 - (t as f32 / 18.0 * std::f32::consts::TAU).cos()) / 2.0;
            f.fill(&Path::circle(c, 14.0 + 5.0 * k), a(self.0.accent, self.0.soft.a * k));
            f.fill(&Path::circle(c, 9.0 + 2.0 * k), self.0.soft);
        }
        f.fill(&Path::circle(c, 5.0), if self.1.is_some() { self.0.accent } else { self.0.muted });
    }
}
pub fn ping<'a, M: 'a>(v: &Vars, t: Option<u32>) -> Element<'a, M> {
    pic(Ping(*v, t), 40.0, 40.0)
}

/// A panel's shape in the look with cut corners: two of them, top left and bottom right.
#[derive(Clone, PartialEq)]
struct Cut {
    from: Color,
    to: Color,
    line: Option<(Color, f32)>,
    corner: f32,
}
impl Paint for Cut {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        // the line is inside the shape, as on the page
        let shape = |i: f32| {
            let (w, h, c) = (s.width - i, s.height - i, self.corner + i * 0.41);
            Path::new(|b| {
                b.move_to(Point::new(i + c, i));
                for q in [(w, i), (w, h - c), (w - c, h), (i, h), (i, i + c)] {
                    b.line_to(Point::new(q.0, q.1));
                }
                b.close();
            })
        };
        if self.from == self.to {
            f.fill(&shape(0.0), self.from);
        } else {
            f.fill(&shape(0.0), down(Point::ORIGIN, Point::new(s.width, 0.0), &[(0.0, self.from), (1.0, self.to)]));
        }
        if let Some((c, width)) = self.line {
            f.stroke(&shape(width / 2.0), Stroke { style: Style::Solid(c), width, ..Stroke::default() });
        }
    }
}
pub fn cut<'a, M: 'a>((from, to): (Color, Color), line: Option<(Color, f32)>, corner: f32) -> Element<'a, M> {
    pic(Cut { from, to, line, corner }, Length::Fill, Length::Fill)
}

/// A dashed outline (the "hold the pair button" tile).
#[derive(Clone, PartialEq)]
struct Dashed(Color, f32);
impl Paint for Dashed {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let p = Path::rounded_rectangle(Point::new(1.0, 1.0), Size::new(s.width - 2.0, s.height - 2.0), self.1.into());
        f.stroke(&p, Stroke { style: Style::Solid(self.0), width: 2.0, line_dash: canvas::LineDash { segments: &[7.0, 6.0], offset: 0 }, ..Stroke::default() });
    }
}
pub fn dashed<'a, M: 'a>(c: Color, r: f32) -> Element<'a, M> {
    pic(Dashed(c, r), Length::Fill, Length::Fill)
}

/// A look's little picture in the picker: its background, a bar, the flame and its accent.
#[derive(Clone, PartialEq)]
struct Preview(Vars);
impl Paint for Preview {
    fn paint(&self, f: &mut canvas::Frame, s: Size) {
        let v = &self.0;
        f.fill(&Path::rounded_rectangle(Point::ORIGIN, s, 8.0.into()), down(Point::ORIGIN, Point::new(s.width * 0.35, s.height), &[(0.0, v.bg2), (1.0, v.bg)]));
        f.fill(&Path::rounded_rectangle(Point::new(8.0, 7.0), Size::new(s.width - 16.0, 6.0), 3.0.into()), v.panel3);
        f.with_save(|f| {
            f.translate(Vector::new(s.width / 2.0 - 11.0, 18.0));
            FlameP { v: *v, size: 22.0 }.paint(f, Size::new(22.0, 22.0));
        });
        f.fill(&Path::rounded_rectangle(Point::new(s.width * 0.3, s.height - 15.0), Size::new(s.width * 0.4, 8.0), 4.0.into()), v.accent);
    }
}
pub fn preview<'a, M: 'a>(v: &Vars) -> Element<'a, M> {
    pic(Preview(*v), Length::Fill, 58.0)
}

/// Left to right, the main button's colours.
pub fn across(from: Color, to: Color) -> iced::Background {
    iced::Background::Gradient(iced::Gradient::Linear(iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2)).add_stop(0.0, from).add_stop(1.0, to)))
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
        for i in [GLOBE, ROTATE, LOCK, DRIVE, USB, POWER, WIRED, REFRESH, CHECK, PAD, BT, WARN, CLOCK, BRUSH, MOON, SUN, AUTO, KEYS, SHIFT, DELETE, WIFI[0], WIFI[4]] {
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
