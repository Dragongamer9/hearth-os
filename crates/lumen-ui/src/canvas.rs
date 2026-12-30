//! A tiny immediate-mode drawing layer over tiny-skia, working in logical
//! coordinates and rasterising at the output scale.

use std::sync::Arc;

use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};
use tiny_skia::{
    self, FillRule, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform,
};

use crate::{Color, glyph::{Hinter, Mask}};

/// The UI typefaces, regular and medium weight.
pub struct Fonts {
    pub regular: FontArc,
    pub medium: FontArc,
    /// Rasterised glyphs, shared by every canvas drawing with these fonts.
    cache: std::sync::Mutex<std::collections::HashMap<GlyphKey, Option<Arc<Mask>>>>,
    /// Regular, then medium.
    hinters: std::sync::Mutex<[Hinter; 2]>,
    /// Characters the UI face lacks, and the fallback face that draws each one.
    fallbacks: std::sync::Mutex<std::collections::HashMap<char, Option<(u16, GlyphId)>>>,
}

/// A run of text laid out in one font size: each glyph's face, id and pen position.
struct Placed {
    /// 0 is the UI face; anything else is a fallback face, see [`fallback_face`].
    face: u16,
    id: GlyphId,
    x: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    medium: bool,
    face: u16,
    glyph: u16,
    /// Pixel size × 4.
    size: u32,
    /// Horizontal sub-pixel offset in quarter pixels.
    subpx: u8,
}

impl Fonts {
    fn new(regular: FontArc, medium: FontArc, hinters: [Hinter; 2]) -> Fonts {
        Fonts {
            regular,
            medium,
            cache: Default::default(),
            hinters: std::sync::Mutex::new(hinters),
            fallbacks: Default::default(),
        }
    }

    fn primary(&self, medium: bool) -> &FontArc {
        if medium { &self.medium } else { &self.regular }
    }

    /// The face and glyph that draw `ch`: the UI face when it has the
    /// character, else the first fallback face that does. Characters no
    /// installed font has come back as glyph 0, which is never drawn.
    fn resolve(&self, medium: bool, ch: char) -> (u16, GlyphId) {
        let font = self.primary(medium);
        let id = font.glyph_id(ch);
        if id.0 != 0 || ch.is_control() || ch.is_whitespace() {
            return (0, id);
        }
        if invisible(ch) {
            return (u16::MAX, GlyphId(0));
        }
        let mut map = self.fallbacks.lock().unwrap();
        *map.entry(ch).or_insert_with(|| fallback_for(ch)).get_or_insert((0, GlyphId(0)))
    }

    /// The pixel size for `face` that gives it the UI face's em size at `px`,
    /// so a CJK or symbol glyph matches the Latin text around it.
    fn face_px(&self, medium: bool, face: u16, px: f32) -> f32 {
        if face == 0 || face == u16::MAX {
            return px;
        }
        let Some(fb) = fallback_face(face) else { return px };
        let em = crate::glyph::em_size(self.primary(medium), px);
        let fb_em = crate::glyph::em_size(&fb.font, px);
        if fb_em > 0.0 { px * em / fb_em } else { px }
    }

    /// Lays `text` out at pixel size `px`; returns the glyphs and the total advance.
    fn layout(&self, text: &str, px: f32, medium: bool) -> (Vec<Placed>, f32) {
        let mut out = Vec::with_capacity(text.len());
        let mut caret = 0.0;
        let mut prev: Option<(u16, GlyphId)> = None;
        for ch in text.chars() {
            let (face, id) = self.resolve(medium, ch);
            if face == u16::MAX {
                continue;
            }
            let fpx = self.face_px(medium, face, px);
            let advance;
            if face == 0 {
                let scaled = self.primary(medium).as_scaled(PxScale::from(fpx));
                if let Some((0, p)) = prev {
                    caret += scaled.kern(p, id);
                }
                advance = scaled.h_advance(id);
            } else {
                let fb = fallback_face(face).expect("resolved fallback face");
                let scaled = fb.font.as_scaled(PxScale::from(fpx));
                if let Some((pf, p)) = prev && pf == face {
                    caret += scaled.kern(p, id);
                }
                advance = scaled.h_advance(id);
            }
            out.push(Placed { face, id, x: caret });
            caret += advance;
            prev = Some((face, id));
        }
        (out, caret)
    }

    fn glyph(&self, medium: bool, face: u16, id: GlyphId, px: f32, subpx: u8) -> Option<Arc<Mask>> {
        if id.0 == 0 {
            // Missing everywhere: draw nothing rather than a box.
            return None;
        }
        let key = GlyphKey {
            medium,
            face,
            glyph: id.0,
            size: (px * 4.0).round() as u32,
            subpx,
        };
        let mut cache = self.cache.lock().unwrap();
        if let Some(hit) = cache.get(&key) {
            return hit.clone();
        }
        if cache.len() > 20_000 {
            cache.clear();
        }
        let fb = if face == 0 { None } else { fallback_face(face) };
        let font = match fb {
            Some(fb) => &fb.font,
            None => self.primary(medium),
        };
        let em = crate::glyph::em_size(font, px);
        let hinted = match fb {
            Some(fb) => fb.hinter.lock().unwrap().rasterize(id.0, em, subpx as f32 / 4.0),
            None => self.hinters.lock().unwrap()[medium as usize].rasterize(id.0, em, subpx as f32 / 4.0),
        };
        if let Some(mask) = hinted {
            let mask = Arc::new(mask);
            cache.insert(key, Some(mask.clone()));
            return Some(mask);
        }
        let glyph = id.with_scale_and_position(PxScale::from(px), point(subpx as f32 / 4.0, 0.0));
        let bitmap = font.outline_glyph(glyph).map(|outlined| {
            let b = outlined.px_bounds();
            let (w, h) = (b.width().ceil().max(0.0) as u32, b.height().ceil().max(0.0) as u32);
            let mut coverage = vec![0u8; (w * h) as usize];
            outlined.draw(|x, y, c| {
                if x < w && y < h {
                    coverage[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            });
            Arc::new(Mask {
                left: b.min.x.floor() as i32,
                top: b.min.y.floor() as i32,
                width: w,
                height: h,
                coverage,
            })
        });
        cache.insert(key, bitmap.clone());
        bitmap
    }
}

/// Default-ignorable characters: variation selectors, joiners, bidi marks.
/// They have no ink of their own and must not fall back to a box.
fn invisible(ch: char) -> bool {
    matches!(ch as u32,
        0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F
        | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFF8 | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A
        | 0xE0000..=0xE0FFF)
}

/// A font face used for characters the UI face lacks.
struct FallbackFace {
    font: FontArc,
    hinter: std::sync::Mutex<Hinter>,
}

/// The system's fonts, in the order they are tried for missing characters.
/// Shared by the whole process: faces are loaded the first time they are
/// needed and then kept, so their data lives as long as the process.
struct FallbackSet {
    db: fontdb::Database,
    order: Vec<fontdb::ID>,
    /// `faces[i]` is face number `i + 1`, once loaded.
    faces: Vec<Option<&'static FallbackFace>>,
}

fn fallback_set() -> &'static std::sync::Mutex<FallbackSet> {
    static SET: std::sync::OnceLock<std::sync::Mutex<FallbackSet>> = std::sync::OnceLock::new();
    SET.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let lang = std::env::var("LC_ALL").ok().filter(|v| !v.is_empty())
            .or_else(|| std::env::var("LC_CTYPE").ok().filter(|v| !v.is_empty()))
            .or_else(|| std::env::var("LANG").ok())
            .unwrap_or_default();
        // Han characters are shared, but each region draws them its own way.
        let cjk: &[&str] = if lang.starts_with("ja") {
            &["JP", "SC", "TC", "KR", "HK"]
        } else if lang.starts_with("ko") {
            &["KR", "SC", "JP", "TC", "HK"]
        } else if lang.starts_with("zh_TW") {
            &["TC", "HK", "SC", "JP", "KR"]
        } else if lang.starts_with("zh_HK") {
            &["HK", "TC", "SC", "JP", "KR"]
        } else {
            &["SC", "JP", "TC", "KR", "HK"]
        };
        let mut families: Vec<String> = Vec::new();
        for region in cjk {
            families.push(format!("Noto Sans CJK {region}"));
        }
        for name in [
            "Noto Sans", "Noto Sans Symbols", "Noto Sans Symbols 2", "Noto Sans Math",
            "DejaVu Sans", "Noto Sans Mono", "Source Han Sans", "WenQuanYi Zen Hei",
            "Droid Sans Fallback", "Liberation Sans",
        ] {
            families.push(name.to_string());
        }
        let mut order = Vec::new();
        for family in &families {
            let query = fontdb::Query {
                families: &[fontdb::Family::Name(family)],
                weight: fontdb::Weight::NORMAL,
                stretch: fontdb::Stretch::Normal,
                style: fontdb::Style::Normal,
            };
            if let Some(id) = db.query(&query) && !order.contains(&id) {
                order.push(id);
            }
        }
        // Then every other upright face, regular weight first; colour emoji
        // fonts are bitmap-only and can't be drawn as a coverage mask.
        let mut rest: Vec<(bool, String, fontdb::ID)> = db
            .faces()
            .filter(|f| f.style == fontdb::Style::Normal && !order.contains(&f.id))
            .filter(|f| !f.families.iter().any(|(n, _)| n.contains("Color Emoji")))
            .map(|f| (f.weight != fontdb::Weight::NORMAL, f.families.first().map(|(n, _)| n.clone()).unwrap_or_default(), f.id))
            .collect();
        rest.sort();
        order.extend(rest.into_iter().map(|(_, _, id)| id));
        let faces = vec![None; order.len()];
        std::sync::Mutex::new(FallbackSet { db, order, faces })
    })
}

/// Fallback face number `face` (1-based), if it has been loaded.
fn fallback_face(face: u16) -> Option<&'static FallbackFace> {
    let set = fallback_set().lock().unwrap();
    *set.faces.get(face as usize - 1)?
}

/// Finds the first fallback face that has `ch`, loading faces as it goes.
fn fallback_for(ch: char) -> Option<(u16, GlyphId)> {
    let mut set = fallback_set().lock().unwrap();
    for i in 0..set.order.len().min(u16::MAX as usize - 2) {
        if let Some(face) = set.faces[i] {
            let id = face.font.glyph_id(ch);
            if id.0 != 0 {
                return Some((i as u16 + 1, id));
            }
            continue;
        }
        let id = set.order[i];
        // Check coverage before keeping anything: most faces won't have it.
        let found = set.db.with_face_data(id, |data, index| {
            let font = ab_glyph::FontRef::try_from_slice_and_index(data, index).ok()?;
            let glyph = font.glyph_id(ch);
            (glyph.0 != 0 && font.outline_glyph(glyph.with_scale(32.0)).is_some()
                || glyph.0 != 0 && ch.is_whitespace())
                .then(|| (data.to_vec(), index, glyph))
        }).flatten();
        if let Some((data, index, glyph)) = found {
            let data: &'static [u8] = Box::leak(data.into_boxed_slice());
            let Ok(font) = ab_glyph::FontRef::try_from_slice_and_index(data, index) else { continue };
            let face: &'static FallbackFace = Box::leak(Box::new(FallbackFace {
                font: FontArc::new(font),
                hinter: std::sync::Mutex::new(Hinter::new(data, index)),
            }));
            set.faces[i] = Some(face);
            return Some((i as u16 + 1, glyph));
        }
    }
    None
}

static INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
static INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.ttf");

impl Fonts {
    /// Lumen ships its own typeface (Inter); a configured font family overrides it.
    pub fn load(preferred: Option<&str>) -> Arc<Fonts> {
        let embedded = || {
            Fonts::new(
                FontArc::try_from_slice(INTER_REGULAR).expect("embedded font"),
                FontArc::try_from_slice(INTER_MEDIUM).expect("embedded font"),
                [Hinter::new(INTER_REGULAR, 0), Hinter::new(INTER_MEDIUM, 0)],
            )
        };
        let Some(family) = preferred else {
            return Arc::new(embedded());
        };
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let families = [fontdb::Family::Name(family)];
        let load = |weight: u16| -> Option<(FontArc, Hinter)> {
            let id = db.query(&fontdb::Query {
                families: &families,
                weight: fontdb::Weight(weight),
                stretch: fontdb::Stretch::Normal,
                style: fontdb::Style::Normal,
            })?;
            db.with_face_data(id, |data, index| {
                ab_glyph::FontVec::try_from_vec_and_index(data.to_vec(), index)
                    .ok()
                    .map(|font| (FontArc::new(font), Hinter::new(data.to_vec(), index)))
            })
            .flatten()
        };
        match load(400) {
            Some((regular, hint_regular)) => {
                let (medium, hint_medium) = load(500).unwrap_or_else(|| (regular.clone(), hint_regular.duplicate()));
                Arc::new(Fonts::new(regular, medium, [hint_regular, hint_medium]))
            }
            None => {
                tracing::warn!(family, "configured font not found, using Inter");
                Arc::new(embedded())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

pub struct Canvas {
    pub pixmap: Pixmap,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    /// Whether rectangles and straight lines land on whole device pixels.
    snap: bool,
}

impl Canvas {
    /// The pixmap is `round(logical × scale)`, the size the compositor shows a
    /// surface of that logical size at, so it is displayed without resampling.
    pub fn new(width: f32, height: f32, scale: f32) -> Canvas {
        let pw = ((width * scale).round() as u32).max(1);
        let ph = ((height * scale).round() as u32).max(1);
        Canvas {
            pixmap: Pixmap::new(pw, ph).expect("canvas allocation"),
            scale,
            width,
            height,
            snap: true,
        }
    }

    /// A logical thickness as a whole number of device pixels, in logical units.
    /// Hairlines round down like browser borders so 1px stays light at 1.5×.
    fn snapped_thickness(&self, thickness: f32) -> f32 {
        let px = thickness * self.scale;
        if !self.snap || px < 0.5 {
            thickness
        } else if px < 3.0 {
            px.floor().max(1.0) / self.scale
        } else {
            px.round() / self.scale
        }
    }

    /// Snaps one axis of a rectangle. Edges round independently so neighbours
    /// still meet, except thin spans, which keep one uniform thickness.
    fn snapped_span(&self, start: f32, length: f32) -> (f32, f32) {
        let s = self.scale;
        if !self.snap || length * s < 0.5 {
            return (start, length);
        }
        let a = (start * s).round();
        let b = if length * s < 3.0 { a + (length * s).floor().max(1.0) } else { ((start + length) * s).round() };
        (a / s, (b - a) / s)
    }

    pub fn physical_size(&self) -> (i32, i32) {
        (self.pixmap.width() as i32, self.pixmap.height() as i32)
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    fn paint(color: Color) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        paint
    }

    pub fn clear(&mut self, color: Color) {
        self.pixmap.fill(color.to_skia());
    }

    pub fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        let ((x, w), (y, h)) = (self.snapped_span(x, w), self.snapped_span(y, h));
        if let Some(path) = rounded_rect_path(x, y, w, h, r) {
            self.pixmap
                .fill_path(&path, &Self::paint(color), FillRule::Winding, self.transform(), None);
        }
    }

    pub fn corners_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radii: [f32; 4], color: Color) {
        let ((x, w), (y, h)) = (self.snapped_span(x, w), self.snapped_span(y, h));
        if let Some(path) = corners_path(x, y, w, h, radii) {
            self.pixmap
                .fill_path(&path, &Self::paint(color), FillRule::Winding, self.transform(), None);
        }
    }

    /// One segment of a pill group, filled once so translucent hover colors
    /// stay uniform. Only the outside corners are rounded.
    pub fn segment_rect(&mut self, x: f32, y: f32, w: f32, h: f32, first: bool, last: bool, color: Color) {
        let left = if first { h / 2.0 } else { 0.0 };
        let right = if last { h / 2.0 } else { 0.0 };
        self.corners_rect(x, y, w, h, [left, right, right, left], color);
    }

    pub fn rounded_rect_outline(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, color: Color) {
        let ((x, w), (y, h)) = (self.snapped_span(x, w), self.snapped_span(y, h));
        let width = self.snapped_thickness(width);
        let inset = width / 2.0;
        if let Some(path) = rounded_rect_path(x + inset, y + inset, w - width, h - width, r - inset) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &Self::paint(color), &stroke, self.transform(), None);
        }
    }

    /// Shared Lumen slider used by shell flyouts and Settings.
    /// `y` is the vertical center; `value` is clamped to 0..1.
    pub fn slider(&mut self, x: f32, y: f32, width: f32, value: f32, active: Color, inactive: Color, thumb: Color) {
        let value = value.clamp(0.0, 1.0);
        let track_h = 6.0;
        let radius = track_h / 2.0;
        self.rounded_rect(x, y - radius, width, track_h, radius, inactive);
        self.rounded_rect(x, y - radius, (width * value).max(track_h), track_h, radius, active);
        self.circle(x + width * value, y, 9.0, thumb);
    }

    /// Slider matching Audio Settings and the desktop sound flyout.
    pub fn control_slider(&mut self, x: f32, y: f32, width: f32, value: f32, style: crate::controls::ControlStyle, enabled: bool) {
        let (active, inactive, thumb) = style.slider(enabled);
        self.slider(x, y, width, value, active, inactive, thumb);
    }

    /// Shared 52×32 switch; `(x, y)` is its top-left corner.
    pub fn toggle(&mut self, x: f32, y: f32, on: bool, enabled: bool, hovered: bool, style: crate::controls::ControlStyle) {
        let (track, thumb, outline) = match (on, enabled) {
            (true, true) => (style.accent, style.accent.contrasting_thumb(), None),
            (false, true) => (style.surface_highest, style.outline, Some(style.outline)),
            (_, false) => (style.text.with_alpha(0.12), style.text.with_alpha(0.38), None),
        };
        self.rounded_rect(x, y, 52.0, 32.0, 16.0, track);
        if let Some(outline) = outline { self.rounded_rect_outline(x, y, 52.0, 32.0, 16.0, 2.0, outline); }
        let (tx, radius) = if on { (x + 36.0, 12.0) } else { (x + 16.0, if hovered && enabled { 10.0 } else { 8.0 }) };
        if hovered && enabled { self.circle(tx, y + 16.0, 20.0, style.text.with_alpha(0.08)); }
        self.circle(tx, y + 16.0, radius, thumb);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
            self.pixmap
                .fill_path(&path, &Self::paint(color), FillRule::Winding, self.transform(), None);
        }
    }

    /// A soft drop shadow approximating Material elevation, built from
    /// stacked translucent rounded rects.
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, elevation: f32, color: Color) {
        // Soft by design: snapping each layer would only add banding.
        let snap = std::mem::replace(&mut self.snap, false);
        let steps = 8;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let spread = elevation * (1.0 - t);
            let alpha = 0.10 * t * t;
            self.rounded_rect(
                x - spread,
                y - spread + elevation * 0.35,
                w + spread * 2.0,
                h + spread * 2.0,
                r + spread,
                color.with_alpha(alpha),
            );
        }
        self.snap = snap;
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
        let (mut x0, mut y0, mut x1, mut y1, mut width) = (x0, y0, x1, y1, width);
        if self.snap && (x0 == x1) != (y0 == y1) {
            width = self.snapped_thickness(width);
            let s = self.scale;
            let centre = |v: f32| ((v * s - width * s / 2.0).round() + width * s / 2.0) / s;
            if y0 == y1 {
                y0 = centre(y0);
                y1 = y0;
            } else {
                x0 = centre(x0);
                x1 = x0;
            }
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(path) = pb.finish() {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &Self::paint(color), &stroke, self.transform(), None);
        }
    }

    pub fn stroke_path(&mut self, path: &tiny_skia::Path, width: f32, color: Color) {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Stroke::default()
        };
        self.pixmap
            .stroke_path(path, &Self::paint(color), &stroke, self.transform(), None);
    }

    pub fn fill_path(&mut self, path: &tiny_skia::Path, color: Color) {
        self.pixmap
            .fill_path(path, &Self::paint(color), FillRule::Winding, self.transform(), None);
    }

    /// Draws `src` (already at physical resolution) into the logical rect.
    pub fn image(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        let sx = w * self.scale / src.width() as f32;
        let sy = h * self.scale / src.height() as f32;
        // Already at the target size (the usual case for icons rasterised at
        // `logical * scale`): snap to whole device pixels and copy 1:1. At
        // fractional scales a half-pixel offset would otherwise resample and
        // smear the whole image.
        let exact = (sx - 1.0).abs() < 0.02 && (sy - 1.0).abs() < 0.02;
        let paint = PixmapPaint {
            opacity: alpha,
            quality: if exact { tiny_skia::FilterQuality::Nearest } else { tiny_skia::FilterQuality::Bicubic },
            ..PixmapPaint::default()
        };
        let transform = if exact {
            Transform::from_translate((x * self.scale).round(), (y * self.scale).round())
        } else {
            Transform::from_row(sx, 0.0, 0.0, sy, x * self.scale, y * self.scale)
        };
        self.pixmap.draw_pixmap(0, 0, src.as_ref(), &paint, transform, None);
    }

    /// Draws `src` rotated by `quarter_turns`×90° clockwise into the logical rect.
    pub fn image_rotated(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, h: f32, quarter_turns: u32) {
        let (sw, sh) = (src.width() as f32, src.height() as f32);
        let turns = quarter_turns % 4;
        let (iw, ih) = if turns % 2 == 1 { (sh, sw) } else { (sw, sh) };
        let (kx, ky) = (w * self.scale / iw, h * self.scale / ih);
        let (px, py) = (x * self.scale, y * self.scale);
        // Map source pixels onto the destination rect, rotating about its origin.
        let transform = match turns {
            1 => Transform::from_row(0.0, ky, -kx, 0.0, px + w * self.scale, py),
            2 => Transform::from_row(-kx, 0.0, 0.0, -ky, px + w * self.scale, py + h * self.scale),
            3 => Transform::from_row(0.0, -ky, kx, 0.0, px, py + h * self.scale),
            _ => Transform::from_row(kx, 0.0, 0.0, ky, px, py),
        };
        let paint = PixmapPaint {
            quality: tiny_skia::FilterQuality::Bicubic,
            ..PixmapPaint::default()
        };
        self.pixmap.draw_pixmap(0, 0, src.as_ref(), &paint, transform, None);
    }

    /// Fills a rect with `src` cropped to cover it, like CSS `object-fit: cover`.
    /// Source-over at a physical pixel position, for already-rendered content.
    pub fn blit(&mut self, src: &Pixmap, x: i32, y: i32) {
        let (dw, dh) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let (sw, sh) = (src.width() as i32, src.height() as i32);
        let (left, right) = ((-x).max(0), (dw - x).min(sw));
        if left >= right {
            return;
        }
        let dest = self.pixmap.data_mut();
        for row in (-y).max(0)..(dh - y).min(sh) {
            let from = (row * sw + left) as usize * 4;
            let to = ((row + y) * dw + x + left) as usize * 4;
            let len = (right - left) as usize * 4;
            for (d, s) in dest[to..to + len].chunks_exact_mut(4).zip(src.data()[from..from + len].chunks_exact(4)) {
                match s[3] {
                    0 => {}
                    255 => d.copy_from_slice(s),
                    alpha => {
                        let inverse = 255 - alpha as u32;
                        for (d, s) in d.iter_mut().zip(s) {
                            *d = *s + ((*d as u32 * inverse + 127) / 255) as u8;
                        }
                    }
                }
            }
        }
    }

    pub fn image_cover(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32) {
        // The paint transform (logical → physical) also applies to the shader,
        // so the pattern is placed in logical coordinates.
        let (sw, sh) = (src.width() as f32, src.height() as f32);
        let s = (w / sw).max(h / sh);
        let ox = x + (w - sw * s) / 2.0;
        let oy = y + (h - sh * s) / 2.0;
        let pattern = tiny_skia::Pattern::new(
            src.as_ref(),
            tiny_skia::SpreadMode::Pad,
            tiny_skia::FilterQuality::Bilinear,
            1.0,
            Transform::from_row(s, 0.0, 0.0, s, ox, oy),
        );
        let paint = Paint {
            shader: pattern,
            anti_alias: true,
            ..Paint::default()
        };
        if let Some(path) = rounded_rect_path(x, y, w, h, r) {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                self.transform(),
                None,
            );
        }
    }

    pub fn text_width(fonts: &Fonts, text: &str, size: f32, weight: Weight) -> f32 {
        fonts.layout(text, size, weight == Weight::Medium).1
    }

    /// Truncates `text` with an ellipsis so it fits `max_width`.
    pub fn ellipsize(fonts: &Fonts, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        if Self::text_width(fonts, text, size, weight) <= max_width {
            return text.to_string();
        }
        let mut chars: Vec<char> = text.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let candidate: String = chars.iter().collect::<String>().trim_end().to_string() + "…";
            if Self::text_width(fonts, &candidate, size, weight) <= max_width {
                return candidate;
            }
        }
        String::new()
    }

    /// Draws a single line of text; `y` is the vertical centre of the line.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        fonts: &Fonts,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        align: Align,
        color: Color,
    ) -> f32 {
        let font = match weight {
            Weight::Regular => &fonts.regular,
            Weight::Medium => &fonts.medium,
        };
        let px = size * self.scale;
        let scaled = font.as_scaled(PxScale::from(px));
        let width_logical = Self::text_width(fonts, text, size, weight);
        let start_x = match align {
            Align::Start => x,
            Align::Center => x - width_logical / 2.0,
            Align::End => x - width_logical,
        } * self.scale;
        // Centre the cap-height-ish box on y.
        let baseline = y * self.scale + (scaled.ascent() + scaled.descent()) / 2.0;

        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let baseline = baseline.round() as i32;
        let medium = weight == Weight::Medium;
        // Premultiplied source colour in 0..=255.
        let ca = color.a.clamp(0.0, 1.0);
        let src = [color.r * ca * 255.0, color.g * ca * 255.0, color.b * ca * 255.0, ca * 255.0];
        let data = self.pixmap.data_mut();
        let (glyphs, _) = fonts.layout(text, px, medium);
        for placed in glyphs {
            let caret = start_x + placed.x;
            let pen = caret.floor();
            let subpx = ((caret - pen) * 4.0).round().min(3.0) as u8;
            let fpx = fonts.face_px(medium, placed.face, px);
            let Some(g) = fonts.glyph(medium, placed.face, placed.id, fpx, subpx) else {
                continue;
            };
            let ox = pen as i32 + g.left;
            let oy = baseline + g.top;
            for gy in 0..g.height as i32 {
                let y = oy + gy;
                if y < 0 || y >= ph {
                    continue;
                }
                let row = (gy as u32 * g.width) as usize;
                for gx in 0..g.width as i32 {
                    let x = ox + gx;
                    if x < 0 || x >= pw {
                        continue;
                    }
                    let cov = g.coverage[row + gx as usize];
                    if cov == 0 {
                        continue;
                    }
                    let a = cov as f32 / 255.0;
                    let idx = ((y * pw + x) * 4) as usize;
                    let inv = 1.0 - src[3] / 255.0 * a;
                    for k in 0..4 {
                        data[idx + k] = (src[k] * a + data[idx + k] as f32 * inv).round().min(255.0) as u8;
                    }
                }
            }
        }
        width_logical
    }
}

pub fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    if r <= 0.0 && w > 0.0 && h > 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    corners_path(x, y, w, h, [r; 4])
}

/// A rectangle with its own radius per corner: top-left, top-right, bottom-right, bottom-left.
pub fn corners_path(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let [tl, tr, br, bl] = radii.map(|r| r.min(w / 2.0).min(h / 2.0).max(0.0));
    // Cubic approximation of a quarter circle.
    const K: f32 = 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + tl, y);
    pb.line_to(x + w - tr, y);
    pb.cubic_to(x + w - tr + tr * K, y, x + w, y + tr - tr * K, x + w, y + tr);
    pb.line_to(x + w, y + h - br);
    pb.cubic_to(x + w, y + h - br + br * K, x + w - br + br * K, y + h, x + w - br, y + h);
    pb.line_to(x + bl, y + h);
    pb.cubic_to(x + bl - bl * K, y + h, x, y + h - bl + bl * K, x, y + h - bl);
    pb.line_to(x, y + tl);
    pb.cubic_to(x, y + tl - tl * K, x + tl - tl * K, y, x + tl, y);
    pb.close();
    pb.finish()
}

/// Simple vector glyphs for shell chrome, drawn in a 24×24 box like Material Symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Apps,
    Power,
    Search,
    Close,
    Maximize,
    Restore,
    Minimize,
    Restart,
    Logout,
    Sleep,
    Lock,
    Volume,
    VolumeLevel(u8),
    VolumeMute,
    Bluetooth,
    Wifi,
    Ethernet,
    Hdr,
    Vrr,
    Bell,
    /// Charge level and whether the charger is connected.
    Battery(u8, bool),
    Start,
    TaskView,
    Notifications,
    Settings,
    Folder,
    Pin,
    Unpin,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    ChevronRight,
    ChevronDown,
    List,
    Grid,
    Play,
    Music,
    Image,
    Camera,
    Document,
    Monitor,
    Brightness,
}

impl Canvas {
    /// Draws `symbol` centred at (cx, cy), `size` logical px across.
    pub fn symbol(&mut self, symbol: Symbol, cx: f32, cy: f32, size: f32, color: Color) {
        // Align the whole glyph once, leaving its proportions alone.
        let s = self.scale;
        let shift = |c: f32| ((c - size / 2.0) * s).round() / s - (c - size / 2.0);
        let (cx, cy) = (cx + shift(cx), cy + shift(cy));
        let snap = std::mem::replace(&mut self.snap, false);
        self.draw_symbol(symbol, cx, cy, size, color);
        self.snap = snap;
    }

    fn draw_symbol(&mut self, symbol: Symbol, cx: f32, cy: f32, size: f32, color: Color) {
        let u = size / 24.0;
        let ox = cx - size / 2.0;
        let oy = cy - size / 2.0;
        let p = |x: f32, y: f32| (ox + x * u, oy + y * u);
        let stroke = 2.0 * u;
        match symbol {
            Symbol::Bluetooth => {
                let mut path = PathBuilder::new();
                for (i, (x, y)) in [(7.0, 7.0), (17.0, 17.0), (12.0, 22.0),
                    (12.0, 2.0), (17.0, 7.0), (7.0, 17.0)].into_iter().enumerate() {
                    let (x, y) = p(x, y);
                    if i == 0 { path.move_to(x, y); } else { path.line_to(x, y); }
                }
                if let Some(path) = path.finish() { self.stroke_path(&path, stroke, color); }
            }
            Symbol::Brightness => {
                // Sun: a ring with eight short rays.
                let (x, y) = p(12.0, 12.0);
                if let Some(path) = PathBuilder::from_circle(x, y, 4.0 * u) {
                    self.stroke_path(&path, stroke, color);
                }
                for i in 0..8 {
                    let a = (i as f32 * 45.0).to_radians();
                    let (x0, y0) = p(12.0 + 7.5 * a.cos(), 12.0 + 7.5 * a.sin());
                    let (x1, y1) = p(12.0 + 10.0 * a.cos(), 12.0 + 10.0 * a.sin());
                    self.line(x0, y0, x1, y1, stroke, color);
                }
            }
            Symbol::Wifi => {
                // A standard 90 degree fan, wider than it is tall, centred in its box
                // like the other tray symbols (it spans y = 4..21 including the stroke).
                for radius in [5.0, 10.0, 15.0] {
                    let mut path = PathBuilder::new();
                    for i in 0..=24 {
                        let angle = (-135.0 + i as f32 * 90.0 / 24.0).to_radians();
                        let (x, y) = p(12.0 + radius * angle.cos(), 19.0 + radius * angle.sin());
                        if i == 0 { path.move_to(x, y); } else { path.line_to(x, y); }
                    }
                    if let Some(path) = path.finish() { self.stroke_path(&path, stroke, color); }
                }
                let (x, y) = p(12.0, 19.0);
                self.circle(x, y, 2.0 * u, color);
            }
            Symbol::Ethernet => {
                // One box wired down to two, the usual wired network mark.
                for (x, y) in [(9.0, 3.0), (3.0, 16.0), (15.0, 16.0)] {
                    let (x, y) = p(x, y);
                    if let Some(path) = rounded_rect_path(x, y, 6.0 * u, 5.0 * u, 1.0 * u) {
                        self.stroke_path(&path, stroke, color);
                    }
                }
                for (a, b) in [((12.0, 8.0), (12.0, 12.0)), ((6.0, 12.0), (18.0, 12.0)), ((6.0, 12.0), (6.0, 16.0)), ((18.0, 12.0), (18.0, 16.0))] {
                    let (a, b) = (p(a.0, a.1), p(b.0, b.1));
                    self.line(a.0, a.1, b.0, b.1, stroke, color);
                }
            }
            Symbol::Camera => {
                let mut pb = PathBuilder::new();
                let points = [(4.0, 7.0), (8.0, 7.0), (10.0, 4.0), (14.0, 4.0),
                              (16.0, 7.0), (20.0, 7.0), (21.0, 8.0), (21.0, 19.0),
                              (3.0, 19.0), (3.0, 8.0)];
                for (i, (x, y)) in points.into_iter().enumerate() {
                    let (x, y) = p(x, y);
                    if i == 0 { pb.move_to(x, y); } else { pb.line_to(x, y); }
                }
                pb.close();
                if let Some(path) = pb.finish() { self.stroke_path(&path, stroke, color); }
                let (x, y) = p(12.0, 12.5);
                self.rounded_rect_outline(x - 3.5 * u, y - 3.5 * u, 7.0 * u, 7.0 * u, 3.5 * u, 1.5 * u, color);
            }
            Symbol::Apps => {
                for row in 0..3 {
                    for col in 0..3 {
                        let (x, y) = p(5.0 + col as f32 * 7.0, 5.0 + row as f32 * 7.0);
                        self.circle(x, y, 2.0 * u, color);
                    }
                }
            }
            Symbol::Power => {
                // Windows 10/Fluent PowerButton: an open circular ring and a
                // centered stem, with a deliberate gap at twelve o'clock.
                let mut pb = PathBuilder::new();
                let (cx, cy) = p(12.0, 12.5);
                let r = 8.0 * u;
                for i in 0..=40 {
                    let angle = (-55.0 + i as f32 * 290.0 / 40.0).to_radians();
                    let point = (cx + r * angle.cos(), cy + r * angle.sin());
                    if i == 0 {
                        pb.move_to(point.0, point.1);
                    } else {
                        pb.line_to(point.0, point.1);
                    }
                }
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 2.0 * u, color);
                }
                self.line(p(12.0, 2.5).0, p(12.0, 2.5).1, p(12.0, 11.0).0, p(12.0, 11.0).1, 2.0 * u, color);
            }
            Symbol::Search => {
                let (x, y) = p(10.0, 10.0);
                if let Some(path) = PathBuilder::from_circle(x, y, 6.0 * u) {
                    self.stroke_path(&path, stroke, color);
                }
                let (x0, y0) = p(14.5, 14.5);
                let (x1, y1) = p(20.0, 20.0);
                self.line(x0, y0, x1, y1, stroke, color);
            }
            Symbol::Close => {
                let (a, b) = (p(6.0, 6.0), p(18.0, 18.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let (a, b) = (p(18.0, 6.0), p(6.0, 18.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
            }
            Symbol::Maximize => {
                let (x, y) = p(6.0, 6.0);
                if let Some(path) = rounded_rect_path(x, y, 12.0 * u, 12.0 * u, 2.0 * u) {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::Restore => {
                let (x, y) = p(5.0, 8.0);
                if let Some(path) = rounded_rect_path(x, y, 11.0 * u, 11.0 * u, 2.0 * u) {
                    self.stroke_path(&path, stroke, color);
                }
                let mut pb = PathBuilder::new();
                let a = p(8.0, 5.0);
                let b = p(19.0, 5.0);
                let c = p(19.0, 16.0);
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::Minimize => {
                let (a, b) = (p(6.0, 12.0), p(18.0, 12.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
            }
            Symbol::Restart => {
                // Shared refresh/restart mark, matching the user's reference:
                // two rounded circular arrows with open right-angle heads.
                for opposite in [false, true] {
                    let at = |x: f32, y: f32| if opposite { p(24.0 - x, 24.0 - y) } else { p(x, y) };
                    let mut pb = PathBuilder::new();
                    let a = at(3.0, 11.2);
                    let b = at(3.8, 3.0);
                    let c = at(15.3, -1.0);
                    let d = at(21.0, 8.7);
                    pb.move_to(a.0, a.1);
                    pb.cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
                    if let Some(path) = pb.finish() { self.stroke_path(&path, 1.7 * u, color); }
                    let mut pb = PathBuilder::new();
                    let a = at(21.0, 4.3);
                    let b = at(21.0, 8.7);
                    let c = at(16.6, 8.7);
                    pb.move_to(a.0, a.1);
                    pb.line_to(b.0, b.1);
                    pb.line_to(c.0, c.1);
                    if let Some(path) = pb.finish() { self.stroke_path(&path, 1.7 * u, color); }
                }
            }
            Symbol::Logout => {
                let mut pb = PathBuilder::new();
                let a = p(10.0, 4.0);
                let b = p(5.0, 4.0);
                let c = p(5.0, 20.0);
                let d = p(10.0, 20.0);
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                pb.line_to(d.0, d.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
                let (a, b) = (p(10.0, 12.0), p(20.0, 12.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let mut pb = PathBuilder::new();
                let a = p(16.0, 8.0);
                let b = p(20.0, 12.0);
                let c = p(16.0, 16.0);
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::Sleep => {
                // Crescent moon.
                let (x, y) = p(12.0, 12.0);
                self.circle(x, y, 8.0 * u, color);
                let (x2, y2) = p(16.0, 8.5);
                let mut paint = Paint::default();
                paint.blend_mode = tiny_skia::BlendMode::Clear;
                paint.anti_alias = true;
                if let Some(path) = PathBuilder::from_circle(x2, y2, 7.0 * u) {
                    self.pixmap
                        .fill_path(&path, &paint, FillRule::Winding, self.transform(), None);
                }
            }
            Symbol::Lock => {
                let (x, y) = p(5.0, 11.0);
                self.rounded_rect(x, y, 14.0 * u, 10.0 * u, 2.0 * u, color);
                let mut pb = PathBuilder::new();
                let a = p(8.0, 11.0);
                pb.move_to(a.0, a.1);
                let steps = 20;
                let (c_x, c_y) = p(12.0, 8.0);
                for i in 0..=steps {
                    let ang = (180.0 + i as f32 / steps as f32 * 180.0f32).to_radians();
                    pb.line_to(c_x + 4.0 * u * ang.cos(), c_y + 4.0 * u * ang.sin());
                }
                let b = p(16.0, 11.0);
                pb.line_to(b.0, b.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::Volume | Symbol::VolumeLevel(_) | Symbol::VolumeMute => {
                // Shifted one unit left so the widest form (speaker plus two waves, or
                // the mute cross) is centred; the speaker stays put as the level changes.
                let p = |x: f32, y: f32| p(x - 1.0, y);
                let mut pb = PathBuilder::new();
                let pts = [p(4.0, 9.0), p(8.0, 9.0), p(13.0, 4.5), p(13.0, 19.5), p(8.0, 15.0), p(4.0, 15.0)];
                pb.move_to(pts[0].0, pts[0].1);
                for pt in &pts[1..] {
                    pb.line_to(pt.0, pt.1);
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    self.fill_path(&path, color);
                }
                if symbol == Symbol::VolumeMute {
                    let (a, b) = (p(16.0, 9.0), p(21.0, 15.0));
                    self.line(a.0, a.1, b.0, b.1, stroke, color);
                    let (a, b) = (p(21.0, 9.0), p(16.0, 15.0));
                    self.line(a.0, a.1, b.0, b.1, stroke, color);
                } else {
                    let curves = match symbol {
                        Symbol::VolumeLevel(level) => level.min(2),
                        _ => 1,
                    };
                    for curve in 0..curves {
                        let mut pb = PathBuilder::new();
                        let (c_x, c_y) = p(13.0, 12.0);
                        let radius = (5.0 + curve as f32 * 3.0) * u;
                        for i in 0..=20 {
                            let ang = (-50.0 + i as f32 * 5.0f32).to_radians();
                            let (x, y) = (c_x + radius * ang.cos(), c_y + radius * ang.sin());
                            if i == 0 {
                                pb.move_to(x, y)
                            } else {
                                pb.line_to(x, y)
                            }
                        }
                        if let Some(path) = pb.finish() {
                            self.stroke_path(&path, stroke, color);
                        }
                    }
                }
            }
            Symbol::Hdr | Symbol::Vrr => {
                let (x, y) = p(1.5, 6.0);
                if let Some(path) = rounded_rect_path(x, y, 21.0 * u, 12.0 * u, 3.0 * u) {
                    self.stroke_path(&path, 1.5 * u, color);
                }
            }
            Symbol::Bell => {
                let mut pb = PathBuilder::new();
                let a = p(6.0, 17.0);
                let b = p(6.0, 11.0);
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                let c1 = p(6.0, 4.0);
                let c2 = p(18.0, 4.0);
                let d = p(18.0, 11.0);
                pb.cubic_to(c1.0, c1.1, c2.0, c2.1, d.0, d.1);
                let e = p(18.0, 17.0);
                pb.line_to(e.0, e.1);
                pb.close();
                if let Some(path) = pb.finish() {
                    self.fill_path(&path, color);
                }
                let (a, b) = (p(4.0, 17.0), p(20.0, 17.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let (x, y) = p(12.0, 20.0);
                self.circle(x, y, 2.0 * u, color);
            }
            Symbol::Start => {
                // Four panes, a neutral start glyph.
                for (gx, gy) in [(4.0, 4.0), (13.0, 4.0), (4.0, 13.0), (13.0, 13.0)] {
                    let (x, y) = p(gx, gy);
                    self.rounded_rect(x, y, 7.5 * u, 7.5 * u, 1.5 * u, color);
                }
            }
            Symbol::TaskView => {
                let (x, y) = p(3.0, 6.0);
                if let Some(path) = rounded_rect_path(x, y, 12.0 * u, 12.0 * u, 1.5 * u) {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                let (x, y) = p(17.0, 6.0);
                self.rounded_rect(x, y, 4.0 * u, 5.0 * u, 1.0 * u, color);
                let (x, y) = p(17.0, 13.0);
                self.rounded_rect(x, y, 4.0 * u, 5.0 * u, 1.0 * u, color);
            }
            Symbol::Notifications => {
                let mut pb = PathBuilder::new();
                let pts = [p(3.0, 4.0), p(21.0, 4.0), p(21.0, 16.0), p(14.0, 16.0), p(10.0, 20.0), p(10.0, 16.0), p(3.0, 16.0)];
                pb.move_to(pts[0].0, pts[0].1);
                for pt in &pts[1..] {
                    pb.line_to(pt.0, pt.1);
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                for row in [8.0, 12.0] {
                    let (a, b) = (p(7.0, row), p(17.0, row));
                    self.line(a.0, a.1, b.0, b.1, 1.4 * u, color);
                }
            }
            Symbol::Settings => {
                let (cx2, cy2) = p(12.0, 12.0);
                let mut pb = PathBuilder::new();
                let teeth = 8;
                for i in 0..teeth * 4 {
                    let a = i as f32 / (teeth * 4) as f32 * std::f32::consts::TAU;
                    let r = if (i / 2) % 2 == 0 { 9.0 } else { 7.0 } * u;
                    let (x, y) = (cx2 + r * a.cos(), cy2 + r * a.sin());
                    if i == 0 {
                        pb.move_to(x, y);
                    } else {
                        pb.line_to(x, y);
                    }
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 1.5 * u, color);
                }
                if let Some(path) = PathBuilder::from_circle(cx2, cy2, 3.0 * u) {
                    self.stroke_path(&path, 1.5 * u, color);
                }
            }
            Symbol::Folder => {
                let mut pb = PathBuilder::new();
                let pts = [p(3.0, 6.0), p(9.0, 6.0), p(11.0, 8.0), p(21.0, 8.0), p(21.0, 19.0), p(3.0, 19.0)];
                pb.move_to(pts[0].0, pts[0].1);
                for pt in &pts[1..] {
                    pb.line_to(pt.0, pt.1);
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 1.6 * u, color);
                }
            }
            Symbol::Pin | Symbol::Unpin => {
                // A push pin: head, body and needle.
                let (x, y) = p(8.0, 3.0);
                self.rounded_rect(x, y, 8.0 * u, 3.0 * u, 1.0 * u, color);
                let mut pb = PathBuilder::new();
                let pts = [p(9.0, 6.0), p(15.0, 6.0), p(17.0, 13.0), p(7.0, 13.0)];
                pb.move_to(pts[0].0, pts[0].1);
                for pt in &pts[1..] {
                    pb.line_to(pt.0, pt.1);
                }
                pb.close();
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                let (a, b) = (p(12.0, 13.0), p(12.0, 21.0));
                self.line(a.0, a.1, b.0, b.1, 1.6 * u, color);
                if symbol == Symbol::Unpin {
                    let (a, b) = (p(4.0, 4.0), p(20.0, 20.0));
                    self.line(a.0, a.1, b.0, b.1, 1.6 * u, color);
                }
            }
            Symbol::ArrowLeft | Symbol::ArrowRight | Symbol::ArrowUp | Symbol::ArrowDown => {
                // Draw a left arrow and rotate the points for the other directions.
                let rot = |x: f32, y: f32| -> (f32, f32) {
                    let (dx, dy) = (x - 12.0, y - 12.0);
                    let (rx, ry) = match symbol {
                        Symbol::ArrowRight => (-dx, -dy),
                        Symbol::ArrowUp => (dy, dx),
                        Symbol::ArrowDown => (-dy, -dx),
                        _ => (dx, dy),
                    };
                    p(12.0 + rx, 12.0 + ry)
                };
                let (a, b) = (rot(5.0, 12.0), rot(19.0, 12.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let mut pb = PathBuilder::new();
                let (c1, c2, c3) = (rot(11.0, 6.0), rot(5.0, 12.0), rot(11.0, 18.0));
                pb.move_to(c1.0, c1.1);
                pb.line_to(c2.0, c2.1);
                pb.line_to(c3.0, c3.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::ChevronRight => {
                let mut pb = PathBuilder::new();
                let (a, b, c) = (p(9.0, 5.0), p(16.0, 12.0), p(9.0, 19.0));
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::ChevronDown => {
                let mut pb = PathBuilder::new();
                let (a, b, c) = (p(5.0, 9.0), p(12.0, 16.0), p(19.0, 9.0));
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, stroke, color);
                }
            }
            Symbol::List => {
                for row in [6.0, 12.0, 18.0] {
                    let (x, y) = p(4.0, row);
                    self.circle(x, y, 1.5 * u, color);
                    let (a, b) = (p(8.0, row), p(20.0, row));
                    self.line(a.0, a.1, b.0, b.1, stroke, color);
                }
            }
            Symbol::Grid => {
                for (gx, gy) in [(4.0, 4.0), (13.0, 4.0), (4.0, 13.0), (13.0, 13.0)] {
                    let (x, y) = p(gx, gy);
                    if let Some(path) = rounded_rect_path(x, y, 7.0 * u, 7.0 * u, 1.5 * u) {
                        self.stroke_path(&path, 1.6 * u, color);
                    }
                }
            }
            Symbol::Play => {
                let mut pb = PathBuilder::new();
                let (a, b, c) = (p(7.0, 4.0), p(20.0, 12.0), p(7.0, 20.0));
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                pb.close();
                if let Some(path) = pb.finish() {
                    self.fill_path(&path, color);
                }
            }
            Symbol::Music => {
                let (x, y) = p(8.0, 18.0);
                self.circle(x, y, 3.5 * u, color);
                let (x2, y2) = p(18.0, 15.0);
                self.circle(x2, y2, 3.5 * u, color);
                let (a, b) = (p(11.0, 18.0), p(11.0, 5.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let (a, b) = (p(21.0, 15.0), p(21.0, 3.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
                let (a, b) = (p(11.0, 5.0), p(21.0, 3.0));
                self.line(a.0, a.1, b.0, b.1, stroke * 1.4, color);
            }
            Symbol::Image => {
                let (x, y) = p(3.0, 5.0);
                if let Some(path) = rounded_rect_path(x, y, 18.0 * u, 14.0 * u, 2.0 * u) {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                let mut pb = PathBuilder::new();
                let pts = [p(5.0, 17.0), p(10.0, 11.0), p(13.0, 14.0), p(16.0, 10.0), p(19.0, 17.0)];
                pb.move_to(pts[0].0, pts[0].1);
                for pt in &pts[1..] {
                    pb.line_to(pt.0, pt.1);
                }
                if let Some(path) = pb.finish() {
                    self.stroke_path(&path, 1.6 * u, color);
                }
            }
            Symbol::Document => {
                let (x, y) = p(5.0, 3.0);
                if let Some(path) = rounded_rect_path(x, y, 14.0 * u, 18.0 * u, 2.0 * u) {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                for row in [8.0, 12.0, 16.0] {
                    let (a, b) = (p(8.0, row), p(16.0, row));
                    self.line(a.0, a.1, b.0, b.1, 1.4 * u, color);
                }
            }
            Symbol::Monitor => {
                let (x, y) = p(2.0, 4.0);
                if let Some(path) = rounded_rect_path(x, y, 20.0 * u, 13.0 * u, 2.0 * u) {
                    self.stroke_path(&path, 1.6 * u, color);
                }
                let (a, b) = (p(8.0, 21.0), p(16.0, 21.0));
                self.line(a.0, a.1, b.0, b.1, stroke, color);
            }
            Symbol::Battery(level, charging) => {
                let (x, y) = p(2.0, 7.0);
                if let Some(path) = rounded_rect_path(x, y, 18.0 * u, 10.0 * u, 2.5 * u) {
                    self.stroke_path(&path, 1.5 * u, color);
                }
                let (tx, ty) = p(20.5, 10.0);
                self.rounded_rect(tx, ty, 1.8 * u, 4.0 * u, 0.8 * u, color);
                let fill = 14.0 * (level.min(100) as f32 / 100.0);
                let (fx, fy) = p(4.0, 9.0);
                // While charging the level is dimmed so the bolt on top reads clearly.
                let fill_color = if charging { color.with_alpha(color.a * 0.35) } else { color };
                self.rounded_rect(fx, fy, fill * u, 6.0 * u, 1.0 * u, fill_color);
                if charging {
                    let mut bolt = PathBuilder::new();
                    for (i, (x, y)) in [(12.6, 7.6), (7.8, 12.8), (10.8, 12.8), (9.4, 16.4),
                        (14.2, 11.2), (11.2, 11.2)].into_iter().enumerate() {
                        let (x, y) = p(x, y);
                        if i == 0 { bolt.move_to(x, y); } else { bolt.line_to(x, y); }
                    }
                    bolt.close();
                    if let Some(path) = bolt.finish() { self.fill_path(&path, color); }
                }
            }
        }
    }
}

#[cfg(test)]
mod bench {
    use super::*;

    /// Red channel of every pixel in a column or row, on a black background.
    fn thin_rect_rows(scale: f32, y: f32) -> Vec<u8> {
        let mut c = Canvas::new(20.0, 10.0, scale);
        c.clear(Color::rgba(0.0, 0.0, 0.0, 1.0));
        c.rounded_rect(0.0, y, 20.0, 1.0, 0.0, Color::rgba(1.0, 1.0, 1.0, 1.0));
        (0..c.pixmap.height() as usize).map(|row| c.pixmap.data()[row * c.pixmap.width() as usize * 4]).collect()
    }

    #[test]
    fn hairlines_are_one_solid_device_row_at_fractional_scale() {
        for y in [3.0, 4.0, 5.0] {
            let rows = thin_rect_rows(1.5, y);
            assert_eq!(rows.iter().filter(|v| **v == 255).count(), 1, "y={y}: {rows:?}");
            assert!(rows.iter().all(|v| *v == 0 || *v == 255), "y={y}: {rows:?}");
        }
    }

    #[test]
    fn canvas_matches_the_rounded_surface_size() {
        assert_eq!(Canvas::new(301.0, 33.0, 1.25).physical_size(), (376, 41));
        assert_eq!(Canvas::new(301.0, 33.0, 1.5).physical_size(), (452, 50));
    }

    #[test]
    fn hinting_keeps_glyph_widths() {
        let fonts = Fonts::load(None);
        let px = 21.0;
        for ch in ['H', 'm', 'o', 'l', 'W', 'g'] {
            let id = fonts.regular.glyph_id(ch);
            let plain = fonts.regular.outline_glyph(id.with_scale_and_position(PxScale::from(px), point(0.0, 0.0))).unwrap().px_bounds();
            let hinted = fonts.glyph(false, 0, id, px, 0).unwrap();
            let difference = (hinted.width as i32 - plain.width().ceil() as i32).abs();
            assert!(difference <= 1, "{ch}: {} wide hinted, {} plain", hinted.width, plain.width());
        }
    }

    #[test]
    fn hinting_keeps_text_on_pixel_rows() {
        // Sum of ink per row: hinted x-height and baseline edges are sharp
        // transitions, so the row just below the baseline stays empty.
        let fonts = Fonts::load(None);
        let mut c = Canvas::new(120.0, 30.0, 1.5);
        c.clear(Color::rgba(1.0, 1.0, 1.0, 1.0));
        c.text(&fonts, "xzxzxz", 4.0, 15.0, 14.0, Weight::Regular, Align::Start, Color::rgba(0.0, 0.0, 0.0, 1.0));
        let (w, h) = (c.pixmap.width() as usize, c.pixmap.height() as usize);
        let ink: Vec<u32> = (0..h)
            .map(|y| (0..w).map(|x| 255 - c.pixmap.data()[(y * w + x) * 4] as u32).sum())
            .collect();
        let top = ink.iter().position(|v| *v > 0).unwrap();
        let bottom = ink.iter().rposition(|v| *v > 0).unwrap();
        let peak = *ink.iter().max().unwrap();
        // No faint fringe row above or below the letters.
        assert!(ink[top] > peak / 3, "fringe above x-height: {ink:?}");
        assert!(ink[bottom] > peak / 3, "fringe below baseline: {ink:?}");
    }

    #[test]
    fn translucent_segment_hover_has_uniform_coverage_in_both_halves() {
        for scale in [1.0, 1.5, 2.0] {
            for (first, last) in [(true, false), (false, true), (false, false), (true, true)] {
                let mut canvas = Canvas::new(104.0, 32.0, scale);
                canvas.segment_rect(0.0, 0.0, 104.0, 32.0, first, last, Color::rgba(1.0, 1.0, 1.0, 0.08));
                let pixel = |x: f32, y: f32| canvas.pixmap.pixel((x * scale) as u32, (y * scale) as u32).unwrap();
                let left = pixel(26.0, 16.0);
                let right = pixel(78.0, 16.0);
                assert_eq!(left, right, "hover must not be composited twice over half a segment");
                assert!((19..=22).contains(&left.alpha()));
                if first { assert_eq!(pixel(0.0, 0.0).alpha(), 0); }
                if last { assert_eq!(pixel(103.0, 0.0).alpha(), 0); }
            }
        }
    }

    /// `cargo test -p lumen-ui --release -- --nocapture text_speed`
    #[test]
    fn text_speed() {
        let fonts = Fonts::load(None);
        let draw = || {
            let mut c = Canvas::new(700.0, 640.0, 2.0);
            for row in 0..40 {
                c.text(&fonts, "Mozilla Firefox Web Browser 123", 20.0, 10.0 + row as f32 * 16.0, 14.0, Weight::Regular, Align::Start, Color::rgba(1.0, 1.0, 1.0, 1.0));
            }
        };
        let t = std::time::Instant::now();
        draw();
        let cold = t.elapsed();
        let t = std::time::Instant::now();
        for _ in 0..10 {
            draw();
        }
        println!("text panel: first draw {:?}, cached {:?} per draw", cold, t.elapsed() / 10);
    }
}

#[cfg(test)]
mod symbol_tests {
    use super::*;

    /// The drawn area of a symbol as (left, top, right, bottom), in pixels.
    fn bounds(symbol: Symbol) -> (u32, u32, u32, u32) {
        const SIZE: u32 = 240;
        let mut canvas = Canvas::new(SIZE as f32, SIZE as f32, 1.0);
        canvas.symbol(symbol, SIZE as f32 / 2.0, SIZE as f32 / 2.0, SIZE as f32, Color::rgba(0.0, 0.0, 0.0, 1.0));
        let drawn: Vec<(u32, u32)> = canvas.pixmap.pixels().iter().enumerate()
            .filter(|(_, pixel)| pixel.alpha() > 127)
            .map(|(i, _)| (i as u32 % SIZE, i as u32 / SIZE))
            .collect();
        let xs = drawn.iter().map(|point| point.0);
        let ys = drawn.iter().map(|point| point.1);
        (xs.clone().min().unwrap(), ys.clone().min().unwrap(), xs.max().unwrap(), ys.max().unwrap())
    }

    #[test]
    fn wifi_lines_up_with_bluetooth() {
        let (wifi, bluetooth) = (bounds(Symbol::Wifi), bounds(Symbol::Bluetooth));
        assert!(wifi.3 - wifi.1 < wifi.2 - wifi.0, "taller than wide: {wifi:?}");
        assert!(wifi.1 > bluetooth.1, "taller than Bluetooth: {wifi:?} {bluetooth:?}");
        assert!((wifi.1 + wifi.3).abs_diff(bluetooth.1 + bluetooth.3) <= 4, "vertical centres differ: {wifi:?} {bluetooth:?}");
        assert!((wifi.0 + wifi.2).abs_diff(bluetooth.0 + bluetooth.2) <= 2, "centres differ: {wifi:?} {bluetooth:?}");
        assert!(wifi.0 > 0 && wifi.2 < 239, "wider than its box: {wifi:?}");
    }

    #[test]
    fn tray_symbols_are_centred() {
        for symbol in [Symbol::Wifi, Symbol::Bluetooth, Symbol::Ethernet, Symbol::VolumeMute,
            Symbol::VolumeLevel(2), Symbol::Notifications, Symbol::Battery(50, false),
            Symbol::Battery(50, true)] {
            let (l, t, r, b) = bounds(symbol);
            assert!((l + r).abs_diff(239) <= 8, "{symbol:?} off centre horizontally: {l}..{r}");
            assert!((t + b).abs_diff(239) <= 8, "{symbol:?} off centre vertically: {t}..{b}");
        }
    }
}


#[cfg(test)]
mod fallback_tests {
    use super::*;

    #[test]
    fn missing_characters_fall_back_instead_of_boxes() {
        let fonts = Fonts::load(None);
        for ch in ['中', 'あ', 'カ', '한', '★', '♫', '→', '✓'] {
            let (face, id) = fonts.resolve(false, ch);
            assert!(id.0 != 0, "{ch} has no font");
            if face != 0 {
                assert!(fonts.glyph(false, face, id, fonts.face_px(false, face, 20.0), 0).is_some(), "{ch} has no ink");
            }
        }
        // Variation selectors take no room and draw nothing.
        assert_eq!(Canvas::text_width(&fonts, "a\u{fe0f}", 14.0, Weight::Regular), Canvas::text_width(&fonts, "a", 14.0, Weight::Regular));
        if let Ok(path) = std::env::var("LUMEN_FALLBACK_PNG") {
            let mut c = Canvas::new(520.0, 120.0, 1.5);
            c.clear(Color::rgba(1.0, 1.0, 1.0, 1.0));
            let black = Color::rgba(0.0, 0.0, 0.0, 1.0);
            c.text(&fonts, "Hello 你好世界 こんにちは 카타카나 ★ ♫ → ✓ 😀", 10.0, 30.0, 16.0, Weight::Regular, Align::Start, black);
            c.text(&fonts, "米津玄師 - Lemon · 周杰倫 · YOASOBI「夜に駆ける」", 10.0, 75.0, 16.0, Weight::Medium, Align::Start, black);
            c.pixmap.save_png(path).unwrap();
        }
    }
}
