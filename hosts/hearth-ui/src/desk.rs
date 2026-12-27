//! What every Hearth app draws the way the desktop you picked does (theme::os; docs/mockups/checklists/whole-themes.md,
//! mantel-rise.md, android-style.md): its fonts, Mantel's own line icons, the new Hearth look's arch and the Android
//! style's scalloped shape with their fills, and the folders and files of each. Apps ask for a piece here, never draw
//! their own, so they all change together.

use crate::line_icons::ICONS;
use crate::theme::{self, Os};
use crate::Pal;
use iced::widget::canvas::{self, gradient, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::widget::container;
use iced::{border, font, mouse, Background, Border, Color, Element, Font, Length, Point, Rectangle, Renderer, Shadow, Size, Theme};
use std::sync::atomic::{AtomicU8, Ordering};

// ------------------------------------------------------------------ the fonts
/// The families an app's text can be in: Hearth's look keeps Inter, a whole theme brings its own (desktop.json
/// "fontFamily", only while its "Icons, pointer and fonts" part is on).
const FACES: &[&str] = &["Inter", "Noto Sans", "Hearth Sans", "Hearth Soft"];
static FACE: AtomicU8 = AtomicU8::new(0);
/// Which of Hearth's own font files are in (1: Hearth Sans, 2: Hearth Soft). They come with Mantel (desktop/fonts, SIL
/// Open Font License: LICENSES.md there) and are read once, only when a look that uses them is on.
static LOADED: AtomicU8 = AtomicU8::new(0);
const FILES: [(&str, &[&str]); 2] = [
    ("Hearth Sans", &["HearthSans-Regular", "HearthSans-Medium", "HearthSans-SemiBold", "HearthSans-Bold", "HearthWide-Bold", "HearthDigits-Bold"]),
    ("Hearth Soft", &["HearthSoft-Regular", "HearthSoft-Medium", "HearthSoft-SemiBold", "HearthSoft-Bold", "HearthSoftWide-Bold", "HearthSoftDigits-Bold"]),
];

fn load_files(which: usize) -> bool {
    let bit = 1u8 << which;
    if LOADED.load(Ordering::Relaxed) & bit != 0 {
        return true;
    }
    let dir = crate::run::shell_helper("../fonts");
    let mut all = Vec::new();
    for f in FILES[which].1 {
        // one that's missing (a Mantel from before them): the look keeps Inter, never half a font
        let Ok(b) = std::fs::read(format!("{dir}/{f}.ttf")) else { return false };
        all.push(b);
    }
    let Ok(mut sys) = iced::advanced::graphics::text::font_system().write() else { return false };
    for b in all {
        sys.load_font(std::borrow::Cow::Owned(b));
    }
    LOADED.fetch_or(bit, Ordering::Relaxed);
    true
}

/// theme.rs says which font desktop.json asks for ("" or one that isn't a whole theme's: Inter) and which look's names
/// and numbers may be needed.
pub(crate) fn note_font(family: &str, os: Os) {
    let mut at = FACES.iter().position(|f| *f == family).unwrap_or(0);
    if at >= 2 && !load_files(at - 2) {
        at = 0;
    }
    match os {
        Os::Rise => _ = load_files(0),
        Os::Android => _ = load_files(1),
        _ => {}
    }
    FACE.store(at as u8, Ordering::Relaxed);
}

/// The font family every app's text is in now.
pub fn face() -> &'static str {
    FACES[FACE.load(Ordering::Relaxed) as usize % FACES.len()]
}
pub fn font() -> Font {
    Font::with_name(face())
}
/// The look's face for a page's or a card's name, and for big numbers; elsewhere the text's own, bold.
fn special(wide: bool) -> Font {
    let have = LOADED.load(Ordering::Relaxed);
    let name = match (theme::os(), wide) {
        (Os::Rise, true) if have & 1 != 0 => "Hearth Wide",
        (Os::Rise, false) if have & 1 != 0 => "Hearth Digits",
        (Os::Android, true) if have & 2 != 0 => "Hearth Soft Wide",
        (Os::Android, false) if have & 2 != 0 => "Hearth Soft Digits",
        _ => face(),
    };
    Font { weight: font::Weight::Bold, ..Font::with_name(name) }
}
pub fn wide() -> Font {
    special(true)
}
pub fn digits() -> Font {
    special(false)
}

/// The two looks with shapes of their own.
pub fn shaped() -> bool {
    matches!(theme::os(), Os::Rise | Os::Android)
}

// ------------------------------------------------------------------ colors (rise.js's, from the ones apps have)
fn hsl(c: Color) -> (f32, f32, f32) {
    let (mx, mn) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let (l, d) = ((mx + mn) / 2.0, mx - mn);
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let h = if mx == c.r { (c.g - c.b) / d + if c.g < c.b { 6.0 } else { 0.0 } } else if mx == c.g { (c.b - c.r) / d + 2.0 } else { (c.r - c.g) / d + 4.0 };
    (h / 6.0, if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) }, l)
}
fn of_hsl(h: f32, s: f32, l: f32) -> Color {
    let (h, s, l) = (h.rem_euclid(1.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let ch = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 { p + (q - p) * 6.0 * t } else if t < 0.5 { q } else if t < 2.0 / 3.0 { p + (q - p) * (2.0 / 3.0 - t) * 6.0 } else { p }
    };
    Color::from_rgb(ch(h + 1.0 / 3.0), ch(h), ch(h - 1.0 / 3.0))
}
/// The fire's deep end: the accent turned a little and darker.
fn deep(p: &Pal) -> Color {
    let (h, s, _) = hsl(p.accent);
    Pal::mix(p.accent, of_hsl(h - 0.055, 0.78 * s, 0.55), 0.7)
}
/// The Android style's second color as a piece.
fn second(p: &Pal) -> Color {
    let (h, s, _) = hsl(p.flame);
    if p.dark { of_hsl(h, 0.38 * s.min(1.0), 0.41) } else { of_hsl(h, 0.7 * s, 0.88) }
}

/// What a piece is filled with (Mantel's RiseFill): On the main color, Raised, Second the other color, Card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    On,
    Raised,
    Second,
    Card,
}
impl Fill {
    /// What's written or drawn on it.
    pub fn ink(self, p: &Pal) -> Color {
        match self {
            Fill::On => p.ink,
            Fill::Second if theme::os() == Os::Rise => p.flame,
            _ => p.text,
        }
    }
    fn flat(self, p: &Pal) -> Color {
        match self {
            Fill::On => p.accent,
            Fill::Raised => p.panel3,
            Fill::Second if theme::os() == Os::Android => second(p),
            Fill::Second => Pal::mix(p.panel, p.accent, 0.17),
            Fill::Card => p.panel,
        }
    }
    /// Top, middle and bottom: the new Hearth look's fire and its raised pieces; None: one flat color.
    fn shades(self, p: &Pal) -> Option<[Color; 3]> {
        if theme::os() != Os::Rise {
            return None;
        }
        match self {
            Fill::On => Some([p.flame, p.accent, deep(p)]),
            Fill::Raised => Some([Pal::mix(p.panel3, p.text, 0.04), Pal::mix(p.panel3, p.panel, 0.13), Pal::mix(p.panel, p.panel3, 0.72)]),
            _ => None,
        }
    }
    /// As a box's background.
    pub fn background(self, p: &Pal) -> Background {
        match self.shades(p) {
            Some([a, b, c]) => Background::Gradient(iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI)).add_stop(0.0, a).add_stop(0.45, b).add_stop(1.0, c).into()),
            None => Background::Color(self.flat(p)),
        }
    }
    /// A box filled with it, `r` round.
    pub fn boxed(self, p: &Pal, r: f32) -> impl Fn(&Theme) -> container::Style {
        let (bg, line) = (self.background(p), if self == Fill::Card && theme::os() == Os::Rise { Pal::a(p.text, 0.07) } else { Color::TRANSPARENT });
        move |_| container::Style {
            text_color: None,
            background: Some(bg),
            border: if line.a > 0.0 { Border { color: line, width: 1.0, radius: r.into() } } else { border::rounded(r) },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

// ------------------------------------------------------------------ line icons and shapes
fn pieces(name: &str) -> &'static [crate::line_icons::Piece] {
    ICONS.binary_search_by(|x| x.0.cmp(name)).map(|i| ICONS[i].1).unwrap_or(&[])
}
pub fn has_icon(name: &str) -> bool {
    !pieces(name).is_empty()
}

/// Draws the icon `name` in a box of `size` whose top left corner is at `at`.
fn paint_icon(f: &mut Frame, name: &str, at: Point, size: f32, c: Color, w: f32) {
    let k = size / 24.0;
    let pt = |p: &(f32, f32)| Point::new(at.x + p.0 * k, at.y + p.1 * k);
    for (fill, l) in pieces(name) {
        let Some(first) = l.first() else { continue };
        let path = Path::new(|b| {
            b.move_to(pt(first));
            for p in &l[1..] {
                b.line_to(pt(p));
            }
        });
        if *fill {
            f.fill(&path, c);
        } else {
            f.stroke(&path, Stroke::default().with_color(c).with_width((w * k).max(1.0)).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round));
        }
    }
}

/// The arch (the logo's own shape), w x h.
fn arch(w: f32, h: f32) -> Path {
    let (r, b) = (w / 2.0, w.min(h) * 0.2);
    let quarter = |p: &mut canvas::path::Builder, cx: f32, cy: f32, r: f32, from: f32, turn: f32| {
        for i in 1..=12 {
            let a = (from + turn * i as f32 / 12.0).to_radians();
            p.line_to(Point::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    Path::new(|p| {
        p.move_to(Point::new(0.0, r));
        quarter(p, r, r, r, 180.0, 90.0);
        quarter(p, r, r, r, 270.0, 90.0);
        p.line_to(Point::new(w, h - b));
        quarter(p, w - b, h - b, b, 0.0, 90.0);
        p.line_to(Point::new(b, h));
        quarter(p, b, h - b, b, 90.0, 90.0);
        p.close();
    })
}
/// The scalloped shape with `n` petals.
fn scallop(w: f32, h: f32, n: u32) -> Path {
    const A: f32 = 0.075;
    Path::new(|p| {
        for i in 0..96 {
            let t = i as f32 / 96.0 * std::f32::consts::TAU;
            let r = 0.5 * (1.0 - A + A * (n as f32 * t).cos());
            let at = Point::new(w * (0.5 + r * t.sin()), h * (0.5 - r * t.cos()));
            if i == 0 { p.move_to(at) } else { p.line_to(at) }
        }
        p.close();
    })
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// a line icon in this color
    Icon { name: &'static str, c: Color, w: f32 },
    /// an icon on the look's own shape
    Tile { name: &'static str, os: Os, flat: Color, shades: Option<[Color; 3]>, edge: Option<Color>, ink: Color, petals: u32 },
    /// a folder: its back, its front, the light line on the front, the picture on it
    Folder { back: Color, front: Color, lip: Color, ink: Color, name: &'static str },
}

struct Draw(What);

/// Kept between frames: drawn again only when the picture or its size changes (as ui::Glyph and Files' icons).
#[derive(Default)]
struct Kept {
    cache: canvas::Cache,
    key: std::cell::Cell<Option<(What, Size)>>,
}

impl<M> canvas::Program<M> for Draw {
    type State = Kept;
    fn draw(&self, st: &Kept, renderer: &Renderer, _t: &Theme, b: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let key = Some((self.0, b.size()));
        if st.key.get() != key {
            st.cache.clear();
            st.key.set(key);
        }
        vec![st.cache.draw(renderer, b.size(), |f| paint(self.0, f, b.size()))]
    }
}

fn paint(what: What, f: &mut Frame, s: Size) {
    match what {
        What::Icon { name, c, w } => paint_icon(f, name, Point::ORIGIN, s.width.min(s.height), c, w),
        What::Tile { name, os, flat, shades, edge, ink, petals } => {
            let path = if os == Os::Android { scallop(s.width, s.height, petals) } else { arch(s.width, s.height) };
            match shades {
                Some([a, b, c]) => f.fill(&path, gradient::Linear::new(Point::ORIGIN, Point::new(0.0, s.height)).add_stop(0.0, a).add_stop(0.45, b).add_stop(1.0, c)),
                None => f.fill(&path, flat),
            }
            if let Some(c) = edge {
                f.stroke(&path, Stroke::default().with_color(c).with_width(1.5));
            }
            let g = s.width * 0.48;
            paint_icon(f, name, Point::new((s.width - g) / 2.0, (s.height - g) / 2.0 + if os == Os::Rise { s.height * 0.01 } else { 0.0 }), g, ink, 1.9);
        }
        What::Folder { back, front, lip, ink, name } => {
            // a 52 x 38 folder in the middle of the box
            let k = (s.width / 56.0).min(s.height / 44.0);
            let (x, y) = ((s.width - 52.0 * k) / 2.0, (s.height - 38.0 * k) / 2.0);
            let at = |a: f32, b: f32| Point::new(x + a * k, y + b * k);
            let tab = Path::new(|p| {
                for (i, (a, b)) in [(3.0, 0.0), (17.0, 0.0), (20.0, 1.2), (23.5, 4.8), (49.0, 5.0), (52.0, 8.0), (52.0, 20.0), (0.0, 20.0), (0.0, 3.0)].iter().enumerate() {
                    if i == 0 { p.move_to(at(*a, *b)) } else { p.line_to(at(*a, *b)) }
                }
                p.close();
            });
            f.fill(&tab, back);
            f.fill(&Path::rounded_rectangle(at(0.0, 9.0), Size::new(52.0 * k, 29.0 * k), (3.5 * k).into()), front);
            f.fill_rectangle(at(0.8, 10.0), Size::new(50.4 * k, 2.6 * k), lip);
            if !name.is_empty() {
                let g = 17.0 * k;
                paint_icon(f, name, Point::new(x + 26.0 * k - g / 2.0, y + 25.0 * k - g / 2.0), g, ink, 2.1);
            }
        }
    }
}

fn cv<'a, M: 'a>(w: What, a: f32, b: f32) -> Element<'a, M> {
    canvas::Canvas::new(Draw(w)).width(Length::Fixed(a)).height(Length::Fixed(b)).into()
}

/// Mantel's line icon `name` at `size` px, `w` thick on its 24 grid (1.8 as Mantel's).
pub fn icon<'a, M: 'a>(name: &'static str, c: Color, size: f32, w: f32) -> Element<'a, M> {
    cv(What::Icon { name, c, w }, size, size)
}

/// An icon on the look's own shape: Hearth's arch or the Android style's scallops (elsewhere the arch).
pub fn tile<'a, M: 'a>(p: &Pal, name: &'static str, fill: Fill, size: f32) -> Element<'a, M> {
    let os = theme::os();
    let edge = (fill == Fill::Second && os != Os::Android).then(|| Pal::a(p.accent, 0.6));
    cv(What::Tile { name, os, flat: fill.flat(p), shades: fill.shades(p), edge, ink: fill.ink(p), petals: 8 }, size, size)
}

/// A folder in the desktop's accent with a picture on it (GNOME's and KDE's).
pub fn folder<'a, M: 'a>(p: &Pal, name: &'static str, w: f32, h: f32) -> Element<'a, M> {
    // (their boards' own two tones: a front lighter than the accent, a back darker)
    let front = Pal::mix(p.accent, Color::WHITE, if p.dark { 0.26 } else { 0.24 });
    let back = Pal::mix(p.accent, Color::BLACK, 0.16);
    cv(What::Folder { back, front, lip: Pal::mix(front, Color::WHITE, 0.42), ink: Pal::mix(p.accent, Color::BLACK, 0.52), name }, w, h)
}
/// The usual yellow folder, flat, as the Windows 11 style's list has it.
pub fn folder_small<'a, M: 'a>(size: f32) -> Element<'a, M> {
    let front = Color::from_rgb8(0xff, 0xb3, 0x55);
    cv(What::Folder { back: Color::from_rgb8(0xd9, 0x8a, 0x2c), front, lip: Color::from_rgb8(0xff, 0xc4, 0x7a), ink: Color::TRANSPARENT, name: "" }, size, size)
}

/// Mantel's line icon for one of the shared ones (ui::G), where the look draws every icon that way.
pub fn like(g: crate::ui::G) -> &'static str {
    use crate::ui::G;
    match g {
        G::Gear | G::Cog => "tune",
        G::Tasks | G::Pulse | G::Reliability => "motion",
        G::Restore | G::Update => "restart",
        G::Camera => "cam",
        G::Sound => "vol",
        G::Shield => "shield",
        G::Server => "server",
        G::Palette => "palette",
        G::Bell => "bell",
        G::Pad => "pad",
        G::Store => "store",
        G::Doc => "doc",
        G::Music => "music",
        G::Home => "home",
        G::Users | G::User => "user",
        G::Folder => "folder",
        G::Flame => "bolt",
        G::Globe => "globe",
        G::Mouse => "mouse",
        G::Keyboard => "kbd",
        G::Sun => "bulb",
        G::Snow => "snow",
        G::Chat => "chat",
        _ => "grid",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_in_order_and_there() {
        assert!(ICONS.windows(2).all(|w| w[0].0 < w[1].0), "binary_search needs them in order");
        for n in ["folder", "pad", "cube", "tag", "rows", "home", "search", "drive", "share", "tune", "motion"] {
            assert!(has_icon(n), "{n}");
        }
        assert!(!has_icon("nothing-like-it"));
        for g in [crate::ui::G::Gear, crate::ui::G::Flame, crate::ui::G::Dice, crate::ui::G::Server, crate::ui::G::Sun] {
            assert!(has_icon(like(g)));
        }
    }

    #[test]
    fn colors_there_and_back() {
        for c in [Color::from_rgb8(0xff, 0x8a, 0x3d), Color::from_rgb8(0x12, 0x96, 0x7a), Color::from_rgb8(0x80, 0x80, 0x80)] {
            let (h, s, l) = hsl(c);
            let b = of_hsl(h, s, l);
            assert!((b.r - c.r).abs() + (b.g - c.g).abs() + (b.b - c.b).abs() < 0.01, "{c:?} {b:?}");
        }
    }
}
