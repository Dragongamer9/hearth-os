//! `zbarimg -q --raw PICTURE`: the QR codes in a picture, a line each. Ends with 4 when there's none, as zbarimg does.

use crate::{Bad, R};

/// Every code's text. A small or a light-on-dark code is looked for again bigger and turned around.
pub fn codes(p: &image::GrayImage) -> Vec<String> {
    let look = |p: &image::GrayImage, turned: bool| -> Vec<String> {
        let mut g = rqrr::PreparedImage::prepare_from_greyscale(p.width() as usize, p.height() as usize, |x, y| {
            let v = p.get_pixel(x as u32, y as u32).0[0];
            if turned { 255 - v } else { v }
        });
        let mut out: Vec<String> = Vec::new();
        for t in g.detect_grids().iter().filter_map(|c| c.decode().ok()).map(|(_, t)| t) {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    };
    let v = look(p, false);
    if !v.is_empty() {
        return v;
    }
    let v = look(p, true);
    if !v.is_empty() || p.width().max(p.height()) > 2400 {
        return v;
    }
    let big = image::imageops::resize(p, p.width() * 2, p.height() * 2, image::imageops::FilterType::Triangle);
    let v = look(&big, false);
    if v.is_empty() { look(&big, true) } else { v }
}

pub fn command(args: &[String]) -> R {
    let file = args.iter().find(|a| !a.starts_with('-')).ok_or("zbarimg -q --raw PICTURE")?;
    let p = image::open(file).map_err(|e| Bad(2, format!("{file}: {e}")))?.to_luma8();
    let v = codes(&p);
    v.iter().for_each(|c| println!("{c}"));
    if v.is_empty() { Err(Bad(4, String::new())) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_code_is_not_an_error_in_the_picture() {
        assert!(super::codes(&image::GrayImage::from_pixel(120, 90, image::Luma([200]))).is_empty());
        assert!(super::codes(&image::GrayImage::from_pixel(1, 1, image::Luma([0]))).is_empty());
    }
}
