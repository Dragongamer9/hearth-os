//! Glyph rasterising with FreeType-style light auto-hinting. Light hinting only
//! moves outlines vertically, so stems sit on pixel rows while advances, and
//! therefore text layout, stay exactly as unhinted.

use std::{borrow::Cow, collections::HashMap};

use ab_glyph_rasterizer::{Rasterizer, point};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, Engine, GlyphStyles, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target},
};

/// A glyph's coverage mask, positioned relative to its pen origin on the baseline.
pub struct Mask {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub coverage: Vec<u8>,
}

/// The em size of `font` at ab_glyph's `px`, which measures the line height
/// (ascent to descent) rather than the em that the hinter works in.
pub fn em_size(font: &impl ab_glyph::Font, px: f32) -> f32 {
    use ab_glyph::{PxScale, ScaleFont};
    font.as_scaled(PxScale::from(px)).h_scale_factor() * font.units_per_em().unwrap_or(px)
}

/// One font face's hinter, with its per-size hinting state.
pub struct Hinter {
    data: Cow<'static, [u8]>,
    index: u32,
    styles: Option<GlyphStyles>,
    /// Keyed by pixel size × 64.
    instances: HashMap<u32, Option<HintingInstance>>,
}

impl Hinter {
    pub fn new(data: impl Into<Cow<'static, [u8]>>, index: u32) -> Hinter {
        Hinter { data: data.into(), index, styles: None, instances: HashMap::new() }
    }

    /// A separate hinter for the same face.
    pub fn duplicate(&self) -> Hinter {
        Hinter::new(self.data.clone(), self.index)
    }

    /// Rasterises a glyph at the em size `px` (see [`em_size`]), shifted right by `x_offset` device pixels.
    /// `None` for blank glyphs and for anything the hinter can't handle.
    pub fn rasterize(&mut self, glyph: u16, px: f32, x_offset: f32) -> Option<Mask> {
        let font = FontRef::from_index(&self.data, self.index).ok()?;
        let outlines = font.outline_glyphs();
        let styles = self.styles.get_or_insert_with(|| GlyphStyles::new(&outlines));
        let instance = self
            .instances
            .entry((px * 64.0).round() as u32)
            .or_insert_with(|| {
                let options = HintingOptions {
                    engine: Engine::Auto(Some(styles.clone())),
                    target: Target::Smooth {
                        mode: SmoothMode::Light,
                        symmetric_rendering: true,
                        preserve_linear_metrics: true,
                    },
                };
                HintingInstance::new(&outlines, Size::new(px), LocationRef::default(), options).ok()
            })
            .as_ref()?;
        let outline = outlines.get(GlyphId::new(glyph as u32))?;
        let mut path = Path::new(x_offset);
        outline.draw(DrawSettings::hinted(instance, false), &mut path).ok()?;
        path.rasterize()
    }
}

#[derive(Clone, Copy)]
enum Segment {
    Line([f32; 4]),
    Quad([f32; 6]),
    Cubic([f32; 8]),
}

/// Collects an outline in device coordinates, y pointing down.
struct Path {
    x_offset: f32,
    segments: Vec<Segment>,
    start: (f32, f32),
    current: (f32, f32),
    bounds: [f32; 4],
}

impl Path {
    fn new(x_offset: f32) -> Path {
        Path {
            x_offset,
            segments: Vec::new(),
            start: (0.0, 0.0),
            current: (0.0, 0.0),
            bounds: [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        }
    }

    fn map(&mut self, x: f32, y: f32) -> (f32, f32) {
        let p = (x + self.x_offset, -y);
        self.bounds = [self.bounds[0].min(p.0), self.bounds[1].min(p.1), self.bounds[2].max(p.0), self.bounds[3].max(p.1)];
        p
    }

    fn rasterize(self) -> Option<Mask> {
        if self.segments.is_empty() {
            return None;
        }
        let (left, top) = (self.bounds[0].floor(), self.bounds[1].floor());
        let width = (self.bounds[2].ceil() - left) as usize;
        let height = (self.bounds[3].ceil() - top) as usize;
        if width == 0 || height == 0 {
            return None;
        }
        let at = |x: f32, y: f32| point(x - left, y - top);
        let mut raster = Rasterizer::new(width, height);
        for segment in self.segments {
            match segment {
                Segment::Line([x0, y0, x1, y1]) => raster.draw_line(at(x0, y0), at(x1, y1)),
                Segment::Quad([x0, y0, cx, cy, x1, y1]) => raster.draw_quad(at(x0, y0), at(cx, cy), at(x1, y1)),
                Segment::Cubic([x0, y0, cx0, cy0, cx1, cy1, x1, y1]) => {
                    raster.draw_cubic(at(x0, y0), at(cx0, cy0), at(cx1, cy1), at(x1, y1))
                }
            }
        }
        let mut coverage = vec![0u8; width * height];
        raster.for_each_pixel(|i, c| coverage[i] = (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        Some(Mask { left: left as i32, top: top as i32, width: width as u32, height: height as u32, coverage })
    }
}

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.start = p;
        self.current = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.map(x, y);
        self.segments.push(Segment::Line([self.current.0, self.current.1, p.0, p.1]));
        self.current = p;
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let c = self.map(cx, cy);
        let p = self.map(x, y);
        self.segments.push(Segment::Quad([self.current.0, self.current.1, c.0, c.1, p.0, p.1]));
        self.current = p;
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let c0 = self.map(cx0, cy0);
        let c1 = self.map(cx1, cy1);
        let p = self.map(x, y);
        self.segments.push(Segment::Cubic([self.current.0, self.current.1, c0.0, c0.1, c1.0, c1.1, p.0, p.1]));
        self.current = p;
    }

    fn close(&mut self) {
        if self.current != self.start {
            self.segments.push(Segment::Line([self.current.0, self.current.1, self.start.0, self.start.1]));
            self.current = self.start;
        }
    }
}
