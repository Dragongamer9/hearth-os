//! Letters: which font a program gets for the one it asks for, how big they are, and how they're drawn. There are no fonts of Microsoft's here:
//! "Segoe UI" is the desktop's own font.

use std::{collections::HashMap, os::fd::AsRawFd, sync::{Arc, Mutex, OnceLock}};

use ab_glyph::{Font as _, FontArc, FontRef, GlyphId, OutlineCurve, Point as P};

use super::{draw::Surf, region::Rect};

/// LOGFONT, its texts as ours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked { pub height: i32, pub width: i32, pub turn: i32, pub weight: i32, pub italic: bool, pub under: bool, pub strike: bool, pub charset: u8, pub rest: [u8; 3], pub family: u8, pub name: String }

pub struct Face { font: Option<FontArc>, pub name: String, weight: i32, italic: bool, pub mono: bool, number: usize }
impl Face {
    fn per_em(&self) -> f32 { self.font.as_ref().and_then(|f| f.units_per_em()).unwrap_or(1000.0) }
    fn has(&self, c: char) -> bool { self.font.as_ref().is_some_and(|f| f.glyph_id(c).0 != 0) }
}

pub struct Font { pub asked: Asked, pub em: f32, pub up: i32, pub down: i32, pub gap: i32, pub average: i32, pub widest: i32, pub face: Arc<Face>, wide: f32, smear: bool, lean: bool }

struct Glyph { x: i32, y: i32, w: i32, h: i32, cover: Vec<u8> }

struct Fonts { db: fontdb::Database, faces: HashMap<fontdb::ID, Arc<Face>>, files: HashMap<std::path::PathBuf, &'static [u8]>, by_name: HashMap<(String, i32, bool, u8), Arc<Face>>, others: HashMap<char, Option<Arc<Face>>> }

fn fonts() -> &'static Mutex<Fonts> {
    static F: OnceLock<Mutex<Fonts>> = OnceLock::new();
    F.get_or_init(|| { let mut db = fontdb::Database::new(); db.load_system_fonts(); Mutex::new(Fonts { db, faces: HashMap::new(), files: HashMap::new(), by_name: HashMap::new(), others: HashMap::new() }) })
}

const PLAIN: &[&str] = &["Inter", "Inter Variable", "Noto Sans", "DejaVu Sans", "Liberation Sans"];
const ARIAL: &[&str] = &["Arimo", "Liberation Sans", "Inter", "Inter Variable", "Noto Sans", "DejaVu Sans"];
const EVEN: &[&str] = &["JetBrains Mono", "Liberation Mono", "Cousine", "Noto Sans Mono", "DejaVu Sans Mono"];
const SERIF: &[&str] = &["Liberation Serif", "Tinos", "Noto Serif", "DejaVu Serif"];
const OTHERS: &[&str] = &["Noto Sans", "Noto Sans Symbols", "Noto Sans Symbols 2", "Noto Sans Math", "DejaVu Sans", "Noto Sans CJK SC", "Noto Sans CJK JP", "Noto Sans Mono", "Noto Emoji"];

/// The ones that stand for a name, best first.
fn stand_ins(name: &str, family: u8) -> &'static [&'static str] {
    match name.to_lowercase().as_str() {
        "arial" | "helvetica" | "arial unicode ms" => ARIAL,
        "courier new" | "courier" | "consolas" | "lucida console" | "fixedsys" | "terminal" | "cascadia mono" | "cascadia code" | "lucida sans typewriter" | "andale mono" => EVEN,
        "times new roman" | "times" | "georgia" | "cambria" | "garamond" | "book antiqua" | "palatino linotype" | "constantia" => SERIF,
        "" | "segoe ui" | "ms shell dlg" | "ms shell dlg 2" | "tahoma" | "ms sans serif" | "microsoft sans serif" | "system" | "verdana" | "calibri" | "segoe ui semibold" | "segoe ui light" | "trebuchet ms" => PLAIN,
        _ => if family & 3 == 1 || family & 0xf0 == 0x30 { EVEN } else if family & 0xf0 == 0x10 { SERIF } else { PLAIN },
    }
}

impl Fonts {
    fn face(&mut self, id: fontdb::ID) -> Arc<Face> {
        if let Some(f) = self.faces.get(&id) { return f.clone() }
        let number = self.faces.len() + 1;
        let (source, index, name, weight, italic, mono) = { let i = self.db.face(id).expect("it was just found"); (i.source.clone(), i.index, i.families.first().map(|f| f.0.clone()).unwrap_or_default(), i.weight.0 as i32, i.style != fontdb::Style::Normal, i.monospaced) };
        let data: Option<&'static [u8]> = match source {
            fontdb::Source::File(p) | fontdb::Source::SharedFile(p, _) => if let Some(d) = self.files.get(&p) { Some(*d) } else { let d = whole_file(&p); if let Some(d) = d { self.files.insert(p, d); } d },
            fontdb::Source::Binary(b) => Some(Box::leak((*b).as_ref().to_vec().into_boxed_slice())),
        };
        let font = data.and_then(|d| FontRef::try_from_slice_and_index(d, index).ok()).map(FontArc::new);
        let f = Arc::new(Face { font, name, weight, italic, mono, number });
        self.faces.insert(id, f.clone());
        f
    }
    fn ask(&mut self, name: &str, weight: i32, italic: bool) -> Option<Arc<Face>> {
        let q = fontdb::Query { families: &[fontdb::Family::Name(name)], weight: fontdb::Weight(weight.clamp(1, 1000) as u16), stretch: fontdb::Stretch::Normal, style: if italic { fontdb::Style::Italic } else { fontdb::Style::Normal } };
        let id = self.db.query(&q)?;
        let f = self.face(id);
        f.font.is_some().then_some(f)
    }
    fn best(&mut self, name: &str, weight: i32, italic: bool, family: u8) -> Arc<Face> {
        let key = (name.to_lowercase(), weight, italic, family);
        if let Some(f) = self.by_name.get(&key) { return f.clone() }
        let weight = if weight <= 0 { if name.eq_ignore_ascii_case("segoe ui semibold") { 600 } else { 400 } } else { weight };
        let mut f = if name.is_empty() { None } else { self.ask(name, weight, italic) };
        for n in stand_ins(name, family).iter().chain(PLAIN) { if f.is_some() { break } f = self.ask(n, weight, italic); }
        if f.is_none() { let all: Vec<_> = self.db.faces().map(|f| f.id).collect(); f = all.into_iter().map(|i| self.face(i)).find(|f| f.has('a')); }
        let f = f.unwrap_or_else(|| Arc::new(Face { font: None, name: "None".into(), weight: 400, italic: false, mono: false, number: 0 }));
        self.by_name.insert(key, f.clone());
        f
    }
    /// A font that has a letter the one that was asked for doesn't.
    fn other(&mut self, c: char) -> Option<Arc<Face>> {
        if let Some(f) = self.others.get(&c) { return f.clone() }
        let mut f = None;
        for n in OTHERS { f = self.ask(n, 400, false).filter(|f| f.has(c)); if f.is_some() { break } }
        if f.is_none() && !c.is_control() && !c.is_whitespace() {
            let all: Vec<_> = self.db.faces().filter(|f| f.style == fontdb::Style::Normal && !f.families.iter().any(|n| n.0.contains("Color"))).map(|f| f.id).collect();
            f = all.into_iter().map(|i| self.face(i)).find(|f| f.has(c));
        }
        self.others.insert(c, f.clone());
        f
    }
}

/// A font's file, in memory for as long as the program runs (only what's looked at is really read).
fn whole_file(p: &std::path::Path) -> Option<&'static [u8]> {
    let f = std::fs::File::open(p).ok()?;
    let n = f.metadata().ok()?.len() as usize;
    if n == 0 { return None }
    unsafe { let m = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0); (m != libc::MAP_FAILED).then(|| std::slice::from_raw_parts(m as *const u8, n)) }
}

/// Every family there is, and whether its letters are all as wide.
pub fn families() -> Vec<(String, bool)> {
    let f = fonts().lock().unwrap();
    let mut v: Vec<(String, bool)> = f.db.faces().filter_map(|f| f.families.first().map(|n| (n.0.clone(), f.monospaced))).collect();
    v.sort();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

impl Font {
    /// `scale`: how big a font is that nobody said a size for.
    pub fn new(a: Asked, scale: f32) -> Font {
        let face = fonts().lock().unwrap().best(a.name.trim_start_matches('@'), a.weight, a.italic, a.family);
        let (up, down, gap) = face.font.as_ref().map_or((0.8, 0.2, 0.0), |f| { let e = face.per_em(); (f.ascent_unscaled() / e, -f.descent_unscaled() / e, f.line_gap_unscaled() / e) });
        let em = match a.height { 0 => 12.0 * scale, h if h < 0 => -h as f32, h => (h as f32 / (up + down)).max(1.0) };
        let em = em.clamp(1.0, 2000.0);
        let mut f = Font { smear: a.weight >= 600 && face.weight < 600, lean: a.italic && !face.italic, em, up: (up * em).round().max(1.0) as i32, down: (down * em).round() as i32, gap: (gap * em).round() as i32, average: 0, widest: 0, wide: 1.0, asked: a, face };
        if f.asked.height > 0 { f.down = (f.asked.height - f.up).max(0); }
        let letters: i32 = ('a'..='z').chain('A'..='Z').map(|c| f.advance(c)).sum();
        f.average = ((letters + 26) / 52).max(1);
        if f.asked.width != 0 { f.wide = f.asked.width.abs() as f32 / f.average as f32; f.average = f.asked.width.abs(); }
        f.widest = if f.face.mono { f.average } else { f.advance('W').max(f.advance('@')) };
        f
    }
    pub fn height(&self) -> i32 { self.up + self.down }
    fn from(&self, c: char) -> Option<Arc<Face>> { if self.face.has(c) || self.face.font.is_none() { None } else { fonts().lock().unwrap().other(c) } }
    /// How far a letter moves on: whole pixels, so what's measured and what's drawn agree.
    pub fn advance(&self, c: char) -> i32 {
        if (c as u32) < 128 {
            if let Some(w) = known(self, c) { return w }
        }
        let other = self.from(c);
        let f = other.as_ref().unwrap_or(&self.face);
        let w = match &f.font { Some(x) => { let c = if c.is_control() { ' ' } else { c }; (x.h_advance_unscaled(x.glyph_id(c)) * self.em * self.wide / f.per_em()).round() as i32 } None => (self.em / 2.0) as i32 } + self.smear as i32;
        if (c as u32) < 128 { know(self, c, w); }
        w
    }
    fn key(&self, f: &Face) -> (usize, u32, u32, bool, bool, i32) { (f.number, self.em.to_bits(), self.wide.to_bits(), self.smear, self.lean, self.asked.turn) }
    fn glyph(&self, c: char) -> Arc<Glyph> {
        type Key = ((usize, u32, u32, bool, bool, i32), char);
        static ALL: Mutex<Option<HashMap<Key, Arc<Glyph>>>> = Mutex::new(None);
        let other = self.from(c);
        let face = other.as_ref().unwrap_or(&self.face);
        let key = (self.key(face), c);
        if let Some(g) = ALL.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) { return g.clone() }
        let g = Arc::new(self.drawn(face, c));
        let mut all = ALL.lock().unwrap();
        let all = all.get_or_insert_with(HashMap::new);
        if all.len() > 20_000 { all.clear(); }
        all.insert(key, g.clone());
        g
    }
    fn drawn(&self, face: &Face, c: char) -> Glyph {
        let none = Glyph { x: 0, y: 0, w: 0, h: 0, cover: Vec::new() };
        let Some(font) = &face.font else { return none };
        let id: GlyphId = font.glyph_id(c);
        if c.is_control() || c.is_whitespace() { return none }
        let Some(o) = font.outline(id) else { return none };
        let s = self.em / face.per_em();
        let (sin, cos) = (self.asked.turn as f32 / 10.0).to_radians().sin_cos();
        let lean = if self.lean { 0.2 } else { 0.0 };
        let at = |p: P| { let (x, y) = ((p.x + p.y * lean) * s * self.wide, -p.y * s); P { x: x * cos + y * sin, y: -x * sin + y * cos } };
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for c in &o.curves { let ps: &[P] = match c { OutlineCurve::Line(a, b) => &[*a, *b], OutlineCurve::Quad(a, b, c) => &[*a, *b, *c], OutlineCurve::Cubic(a, b, c, d) => &[*a, *b, *c, *d] }; for p in ps { let p = at(*p); l = l.min(p.x); t = t.min(p.y); r = r.max(p.x); b = b.max(p.y); } }
        if l > r { return none }
        let (x, y) = (l.floor() as i32, t.floor() as i32);
        let (w, h) = (r.ceil() as i32 - x + 1 + self.smear as i32, b.ceil() as i32 - y + 1);
        if w > 4000 || h > 4000 { return none }
        let at = |p: P| { let p = at(p); ab_glyph_rasterizer::point(p.x - x as f32, p.y - y as f32) };
        let mut z = ab_glyph_rasterizer::Rasterizer::new(w as usize, h as usize);
        for c in &o.curves { match c { OutlineCurve::Line(a, b) => z.draw_line(at(*a), at(*b)), OutlineCurve::Quad(a, b, c) => z.draw_quad(at(*a), at(*b), at(*c)), OutlineCurve::Cubic(a, b, c, d) => z.draw_cubic(at(*a), at(*b), at(*c), at(*d)) } }
        let mut cover = vec![0u8; (w * h) as usize];
        z.for_each_pixel(|i, a| if let Some(c) = cover.get_mut(i) { *c = (a.min(1.0) * 255.0 + 0.5) as u8 });
        if self.smear {
            let much = (self.em / 20.0).clamp(0.4, 1.0);
            for row in cover.chunks_mut(w as usize) { for i in (1..row.len()).rev() { row[i] = (row[i] as f32 + row[i - 1] as f32 * much).min(255.0) as u8; } }
        }
        Glyph { x, y, w, h, cover }
    }

    /// Each letter of a text and how far it moves on, by its UTF-16 units (the second half of a letter moves nothing).
    pub fn laid(&self, t: &[u16], extra: i32) -> Vec<(char, i32)> {
        let mut out = Vec::with_capacity(t.len());
        for c in char::decode_utf16(t.iter().copied()) { let c = c.unwrap_or('\u{fffd}'); out.push((c, self.advance(c) + extra)); if c.len_utf16() == 2 { out.push(('\0', 0)); } }
        out
    }
    pub fn width(&self, t: &[u16]) -> i32 { self.laid(t, 0).iter().map(|x| x.1).sum() }
    /// Draws letters, the first at (x, y) where they stand on.
    pub fn draw(&self, s: &Surf, x: i32, y: i32, all: &[(char, i32)], ink: u32, within: Option<&Rect>) {
        let (sin, cos) = (self.asked.turn as f64 / 10.0).to_radians().sin_cos();
        let mut on = 0;
        for (c, by) in all {
            if *c != '\0' {
                let g = self.glyph(*c);
                let (px, py) = if self.asked.turn == 0 { (x + on, y) } else { ((x as f64 + on as f64 * cos).round() as i32, (y as f64 - on as f64 * sin).round() as i32) };
                if g.w > 0 { s.mask(Rect::new(px + g.x, py + g.y, px + g.x + g.w, py + g.y + g.h), &g.cover, ink, within); }
            }
            on += by;
        }
        if self.asked.turn != 0 || on == 0 { return }
        let thick = (self.em / 14.0).round().max(1.0) as i32;
        let line = |at: i32| { let r = Rect::new(x, at, x + on, at + thick); s.solid(within.map_or(r, |w| r.and(w)), ink) };
        if self.asked.under { line(y + (self.em / 9.0).round().max(1.0) as i32); }
        if self.asked.strike { line(y - (self.em * 0.3) as i32); }
    }
}

type Width = (usize, u32, u32, bool, bool);
static WIDTHS: Mutex<Option<HashMap<Width, [i16; 128]>>> = Mutex::new(None);
fn width_key(f: &Font) -> Width { (f.face.number, f.em.to_bits(), f.wide.to_bits(), f.smear, f.lean) }
fn known(f: &Font, c: char) -> Option<i32> { WIDTHS.lock().unwrap().as_ref()?.get(&width_key(f)).map(|w| w[c as usize]).filter(|w| *w >= 0).map(|w| w as i32) }
fn know(f: &Font, c: char, w: i32) { WIDTHS.lock().unwrap().get_or_insert_with(HashMap::new).entry(width_key(f)).or_insert([-1; 128])[c as usize] = w as i16; }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_measured_is_whats_drawn() {
        let f = Font::new(Asked { height: -16, name: "Segoe UI".into(), ..Default::default() }, 1.0);
        if f.face.font.is_none() { return }
        let t: Vec<u16> = "Hello, 𝄞!".encode_utf16().collect();
        let l = f.laid(&t, 0);
        assert_eq!(l.len(), t.len());
        assert_eq!(l.iter().map(|x| x.1).sum::<i32>(), f.width(&t));
        assert!(f.up > 10 && f.down >= 2 && f.average > 4 && f.widest >= f.average);
        // (asked for by its whole height, it's exactly as high)
        assert_eq!(Font::new(Asked { height: 20, ..Default::default() }, 1.0).height(), 20);
    }
}
