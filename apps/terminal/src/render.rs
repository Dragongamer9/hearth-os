//! CPU rendering of the terminal grid into an ARGB8888 buffer.

use std::collections::HashMap;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use alacritty_terminal::{
    term::{
        Term,
        cell::Flags,
        color::Colors,
    },
    vte::ansi::{Color, CursorShape, NamedColor, Rgb},
};

use lumen_ui::glyph::Hinter;

use crate::{
    PADDING,
    colors::{Palette, mix},
};

static REGULAR: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf");

struct Glyph {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    coverage: Vec<u8>,
}

pub struct Renderer {
    regular: FontRef<'static>,
    bold: FontRef<'static>,
    /// Regular, then bold.
    hinters: [Hinter; 2],
    size: f32,
    scale: f32,
    cell_w: f32,
    cell_h: f32,
    ascent: f32,
    cache: HashMap<(char, bool), Option<Glyph>>,
}

impl Renderer {
    pub fn new(size: f32) -> Renderer {
        let regular = FontRef::try_from_slice(REGULAR).expect("embedded font");
        let bold = FontRef::try_from_slice(BOLD).expect("embedded font");
        let mut r = Renderer {
            regular,
            bold,
            hinters: [Hinter::new(REGULAR, 0), Hinter::new(BOLD, 0)],
            size,
            scale: 1.0,
            cell_w: 0.0,
            cell_h: 0.0,
            ascent: 0.0,
            cache: HashMap::new(),
        };
        r.set_scale(1.0);
        r
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        let px = self.size * scale;
        let f = self.regular.as_scaled(PxScale::from(px));
        // Snap cells to whole device pixels so the grid stays crisp.
        self.cell_w = f.h_advance(self.regular.glyph_id('M')).round();
        self.cell_h = (f.ascent() - f.descent() + f.line_gap()).round().max(1.0);
        self.ascent = f.ascent().round();
        self.cache.clear();
    }

    /// Cell size in logical pixels.
    pub fn cell_size_logical(&self) -> (f32, f32) {
        (self.cell_w / self.scale, self.cell_h / self.scale)
    }

    fn glyph(&mut self, c: char, bold: bool) -> Option<&Glyph> {
        let px = self.size * self.scale;
        let ascent = self.ascent;
        let font = if bold { &self.bold } else { &self.regular };
        let hinter = &mut self.hinters[bold as usize];
        self.cache
            .entry((c, bold))
            .or_insert_with(|| {
                let id = font.glyph_id(c);
                if id.0 == 0 && c != ' ' {
                    // Fall back to the other weight before giving up.
                    return None;
                }
                if let Some(mask) = hinter.rasterize(id.0, lumen_ui::glyph::em_size(font, px), 0.0) {
                    return Some(Glyph {
                        left: mask.left,
                        top: mask.top + ascent as i32,
                        width: mask.width,
                        height: mask.height,
                        coverage: mask.coverage,
                    });
                }
                let glyph = id.with_scale_and_position(PxScale::from(px), point(0.0, ascent));
                let outlined = font.outline_glyph(glyph)?;
                let b = outlined.px_bounds();
                let (w, h) = (b.width().ceil() as u32, b.height().ceil() as u32);
                let mut coverage = vec![0u8; (w * h) as usize];
                outlined.draw(|x, y, c| {
                    if x < w && y < h {
                        coverage[(y * w + x) as usize] = (c.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                });
                Some(Glyph {
                    left: b.min.x.floor() as i32,
                    top: b.min.y.floor() as i32,
                    width: w,
                    height: h,
                    coverage,
                })
            })
            .as_ref()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<T: alacritty_terminal::event::EventListener>(&mut self, buf: &mut [u8], pw: u32, ph: u32, scale: f32, term: &Term<T>, palette: &Palette, focused: bool) {
        if (scale - self.scale).abs() > f32::EPSILON {
            self.set_scale(scale);
        }
        fill(buf, palette.background);
        let content = term.renderable_content();
        let colors = content.colors;
        let pad = (PADDING as f32 * scale) as i32;
        let (cw, ch) = (self.cell_w as i32, self.cell_h as i32);
        let offset = content.display_offset as i32;
        let selection = content.selection;
        let cursor = content.cursor;

        let resolve = |c: Color, bold: bool| -> Rgb {
            match c {
                Color::Spec(rgb) => rgb,
                Color::Indexed(i) => {
                    let i = if bold && i < 8 { i + 8 } else { i };
                    colors[i as usize].unwrap_or_else(|| palette.indexed(i))
                }
                Color::Named(n) => named(n, colors, palette, bold),
            }
        };

        let mut glyphs: Vec<(i32, i32, char, bool, Rgb)> = Vec::new();
        for indexed in content.display_iter {
            let cell = &indexed.cell;
            let line = indexed.point.line.0 + offset;
            let col = indexed.point.column.0 as i32;
            let x = pad + col * cw;
            let y = pad + line * ch;
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let bold = cell.flags.contains(Flags::BOLD);
            let mut fg = resolve(cell.fg, bold);
            let mut bg = resolve(cell.bg, false);
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell.flags.contains(Flags::DIM) {
                fg = mix(fg, bg, 0.4);
            }
            let selected = selection.is_some_and(|s| s.contains(indexed.point));
            if selected {
                bg = palette.selection;
            }
            let width = if cell.flags.contains(Flags::WIDE_CHAR) { cw * 2 } else { cw };
            if bg != palette.background || selected {
                rect(buf, pw, ph, x, y, width, ch, bg);
            }
            if cell.flags.contains(Flags::UNDERLINE) || cell.flags.contains(Flags::DOUBLE_UNDERLINE) {
                rect(buf, pw, ph, x, y + ch - (2.0 * scale) as i32, width, scale.ceil() as i32, fg);
            }
            if cell.flags.contains(Flags::STRIKEOUT) {
                rect(buf, pw, ph, x, y + ch / 2, width, scale.ceil() as i32, fg);
            }
            if cell.c != ' ' && cell.c != '\t' && !cell.flags.contains(Flags::HIDDEN) {
                glyphs.push((x, y, cell.c, bold, fg));
            }
        }

        // Cursor.
        let cline = cursor.point.line.0 + offset;
        if cline >= 0 && cursor.shape != CursorShape::Hidden {
            let x = pad + cursor.point.column.0 as i32 * cw;
            let y = pad + cline * ch;
            let thick = (2.0 * scale).round() as i32;
            if !focused {
                outline(buf, pw, ph, x, y, cw, ch, thick / 2 + 1, palette.cursor);
            } else {
                match cursor.shape {
                    CursorShape::Beam => rect(buf, pw, ph, x, y, thick, ch, palette.cursor),
                    CursorShape::Underline => rect(buf, pw, ph, x, y + ch - thick, cw, thick, palette.cursor),
                    CursorShape::HollowBlock => outline(buf, pw, ph, x, y, cw, ch, thick / 2 + 1, palette.cursor),
                    _ => {
                        rect(buf, pw, ph, x, y, cw, ch, palette.cursor);
                        // Draw the glyph under a block cursor in the background colour.
                        for g in glyphs.iter_mut() {
                            if g.0 == x && g.1 == y {
                                g.4 = palette.background;
                            }
                        }
                    }
                }
            }
        }

        for (x, y, c, bold, color) in glyphs {
            if block_element(buf, pw, ph, x, y, cw, ch, c, color) {
                continue;
            }
            let glyph = if self.glyph(c, bold).is_some() {
                self.glyph(c, bold)
            } else {
                self.glyph(c, !bold)
            };
            if let Some(g) = glyph {
                blit(buf, pw, ph, x + g.left, y + g.top, g, color);
            }
        }
    }
}

fn named(n: NamedColor, colors: &Colors, palette: &Palette, bold: bool) -> Rgb {
    let idx = n as usize;
    if let Some(c) = colors[idx] {
        return c;
    }
    match n {
        NamedColor::Foreground | NamedColor::BrightForeground => palette.foreground,
        NamedColor::Background => palette.background,
        NamedColor::Cursor => palette.cursor,
        NamedColor::DimForeground => mix(palette.foreground, palette.background, 0.4),
        _ if idx < 16 => palette.ansi[if bold && idx < 8 { idx + 8 } else { idx }],
        _ if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&idx) => {
            let base = idx - NamedColor::DimBlack as usize;
            mix(palette.ansi[base], palette.background, 0.35)
        }
        _ => palette.foreground,
    }
}

fn fill(buf: &mut [u8], c: Rgb) {
    let px = [c.b, c.g, c.r, 0xff];
    for chunk in buf.chunks_exact_mut(4) {
        chunk.copy_from_slice(&px);
    }
}

#[allow(clippy::too_many_arguments)]
fn rect(buf: &mut [u8], pw: u32, ph: u32, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(pw as i32), (y + h).min(ph as i32));
    let px = [c.b, c.g, c.r, 0xff];
    for yy in y0..y1 {
        let row = (yy as u32 * pw) as usize * 4;
        for xx in x0..x1 {
            let i = row + xx as usize * 4;
            buf[i..i + 4].copy_from_slice(&px);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn outline(buf: &mut [u8], pw: u32, ph: u32, x: i32, y: i32, w: i32, h: i32, t: i32, c: Rgb) {
    rect(buf, pw, ph, x, y, w, t, c);
    rect(buf, pw, ph, x, y + h - t, w, t, c);
    rect(buf, pw, ph, x, y, t, h, c);
    rect(buf, pw, ph, x + w - t, y, t, h, c);
}

/// Draws U+2580..=U+259F from the cell grid rather than the font. Font outlines
/// don't land on whole pixels, which leaves faint lines between adjoining blocks.
#[allow(clippy::too_many_arguments)]
fn block_element(buf: &mut [u8], pw: u32, ph: u32, x: i32, y: i32, w: i32, h: i32, c: char, color: Rgb) -> bool {
    const UL: u8 = 1;
    const UR: u8 = 2;
    const LL: u8 = 4;
    const LR: u8 = 8;
    let code = c as u32;
    if !(0x2580..=0x259F).contains(&code) {
        return false;
    }
    // Rectangle edges in eighths of the cell.
    let mut fill = |left: i32, top: i32, right: i32, bottom: i32| {
        let (x0, x1) = ((w * left + 4) / 8, (w * right + 4) / 8);
        let (y0, y1) = ((h * top + 4) / 8, (h * bottom + 4) / 8);
        rect(buf, pw, ph, x + x0, y + y0, x1 - x0, y1 - y0, color);
    };
    match code {
        0x2580 => fill(0, 0, 8, 4),
        0x2581..=0x2588 => fill(0, 8 - (code - 0x2580) as i32, 8, 8),
        0x2589..=0x258F => fill(0, 0, (0x2590 - code) as i32, 8),
        0x2590 => fill(4, 0, 8, 8),
        0x2591..=0x2593 => shade(buf, pw, ph, x, y, w, h, color, (code - 0x2590) * 64),
        0x2594 => fill(0, 0, 8, 1),
        0x2595 => fill(7, 0, 8, 8),
        _ => {
            let quadrants = [LL, LR, UL, UL | LL | LR, UL | LR, UL | UR | LL, UL | UR | LR, UR, UR | LL, UR | LL | LR];
            let set = quadrants[(code - 0x2596) as usize];
            if set & UL != 0 { fill(0, 0, 4, 4); }
            if set & UR != 0 { fill(4, 0, 8, 4); }
            if set & LL != 0 { fill(0, 4, 4, 8); }
            if set & LR != 0 { fill(4, 4, 8, 8); }
        }
    }
    true
}

/// Blends `c` over a rectangle; `alpha` is out of 256.
#[allow(clippy::too_many_arguments)]
fn shade(buf: &mut [u8], pw: u32, ph: u32, x: i32, y: i32, w: i32, h: i32, c: Rgb, alpha: u32) {
    for yy in y.max(0)..(y + h).min(ph as i32) {
        for xx in x.max(0)..(x + w).min(pw as i32) {
            let i = ((yy as u32 * pw + xx as u32) * 4) as usize;
            for (offset, src) in [c.b, c.g, c.r].into_iter().enumerate() {
                buf[i + offset] = ((src as u32 * alpha + buf[i + offset] as u32 * (256 - alpha)) / 256) as u8;
            }
        }
    }
}

fn blit(buf: &mut [u8], pw: u32, ph: u32, x: i32, y: i32, g: &Glyph, c: Rgb) {
    for gy in 0..g.height as i32 {
        let yy = y + gy;
        if yy < 0 || yy >= ph as i32 {
            continue;
        }
        for gx in 0..g.width as i32 {
            let xx = x + gx;
            if xx < 0 || xx >= pw as i32 {
                continue;
            }
            let a = g.coverage[(gy as u32 * g.width + gx as u32) as usize] as u32;
            if a == 0 {
                continue;
            }
            let i = ((yy as u32 * pw + xx as u32) * 4) as usize;
            let blend = |dst: u8, src: u8| ((src as u32 * a + dst as u32 * (255 - a)) / 255) as u8;
            buf[i] = blend(buf[i], c.b);
            buf[i + 1] = blend(buf[i + 1], c.g);
            buf[i + 2] = blend(buf[i + 2], c.r);
        }
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::{
        event::VoidListener,
        term::{Config, Term},
        vte::ansi::Processor,
    };

    use super::*;
    use crate::GridSize;

    /// The Claude Code logo: solid cells must touch with no seam between them.
    #[test]
    fn block_elements_tile_without_seams() {
        for scale in [1u32, 2, 3] {
            let mut renderer = Renderer::new(crate::FONT_SIZE);
            renderer.set_scale(scale as f32);
            let mut term = Term::new(Config::default(), &GridSize { cols: 20, lines: 5 }, VoidListener);
            let mut parser: Processor = Processor::new();
            parser.advance(&mut term, "\x1b[38;2;215;119;87m ▐▛███▜▌\r\n▝▜█████▛▘\r\n  ▘▘ ▝▝\r\n".as_bytes());

            let (cw, ch) = (renderer.cell_w as u32, renderer.cell_h as u32);
            let pad = crate::PADDING * scale;
            let (pw, ph) = (pad * 2 + cw * 20, pad * 2 + ch * 5);
            let mut buf = vec![0u8; (pw * ph * 4) as usize];
            let palette = Palette::load();
            renderer.draw(&mut buf, pw, ph, scale as f32, &term, &palette, true);

            if let Some(dir) = std::env::var_os("LUMEN_TERMINAL_TEST_DUMP") {
                let mut ppm = format!("P6\n{pw} {ph}\n255\n").into_bytes();
                for px in buf.chunks_exact(4) {
                    ppm.extend_from_slice(&[px[2], px[1], px[0]]);
                }
                std::fs::write(std::path::Path::new(&dir).join(format!("logo-{scale}x.ppm")), ppm).unwrap();
            }

            // Columns 3..=5 of rows 0..=1 are all full blocks.
            let mut wrong = 0;
            for y in pad..pad + ch * 2 {
                for x in pad + cw * 3..pad + cw * 6 {
                    let i = ((y * pw + x) * 4) as usize;
                    if buf[i..i + 3] != [87, 119, 215] {
                        wrong += 1;
                    }
                }
            }
            assert_eq!(wrong, 0, "{wrong} seam pixels at scale {scale}");
        }
    }
}
