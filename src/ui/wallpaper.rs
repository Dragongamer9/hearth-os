//! Wallpaper rasterisation: the configured image scaled to cover the output,
//! or a colour (or vertical gradient) generated from the accent.

use image::{RgbaImage, imageops::FilterType};

use crate::theme::Color;

pub fn render(image: Option<&RgbaImage>, (top, bottom): (Color, Color), w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w.max(1), h.max(1));
    match image {
        Some(img) => cover(img, w, h),
        None if top == bottom => {
            let channel = |v: f32| (v * 255.0).round() as u8;
            [channel(top.r), channel(top.g), channel(top.b), 255].repeat((w * h) as usize)
        }
        None => gradient(top, bottom, w, h),
    }
}

/// A vertical gradient, eased so the colour lingers at the top, with a 4x4
/// ordered dither so dark gradients don't band on 8-bit panels.
fn gradient(top: Color, bottom: Color, w: u32, h: u32) -> Vec<u8> {
    const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let t = y as f32 / (h - 1).max(1) as f32;
        let t = t * t * (3.0 - 2.0 * t);
        let mix = |a: f32, b: f32| (a + (b - a) * t) * 255.0;
        let (r, g, b) = (mix(top.r, bottom.r), mix(top.g, bottom.g), mix(top.b, bottom.b));
        for x in 0..w {
            let d = BAYER[((y % 4) * 4 + x % 4) as usize] / 16.0 - 0.5;
            let q = |v: f32| (v + d).round().clamp(0.0, 255.0) as u8;
            data.extend_from_slice(&[q(r), q(g), q(b), 255]);
        }
    }
    data
}

fn cover(img: &RgbaImage, w: u32, h: u32) -> Vec<u8> {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let s = (w as f64 / iw).max(h as f64 / ih);
    let (sw, sh) = ((iw * s).ceil() as u32, (ih * s).ceil() as u32);
    let scaled = image::imageops::resize(img, sw.max(w), sh.max(h), FilterType::Triangle);
    let x = (scaled.width() - w) / 2;
    let y = (scaled.height() - h) / 2;
    let cropped = image::imageops::crop_imm(&scaled, x, y, w, h).to_image();
    // Wallpapers are opaque; make sure alpha is too so it can be treated as such.
    let mut data = cropped.into_raw();
    for px in data.chunks_exact_mut(4) {
        px[3] = 255;
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_background_is_one_solid_colour() {
        let c = Color::from_u8(0xFF, 0xF4, 0xB8);
        let pixels = render(None, (c, c), 64, 32);
        assert_eq!(pixels.len(), 64 * 32 * 4);
        assert!(pixels.chunks_exact(4).all(|px| px == [0xFF, 0xF4, 0xB8, 255]));
    }
}
