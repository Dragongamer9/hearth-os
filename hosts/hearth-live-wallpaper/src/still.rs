//! A still picture of a wallpaper and its main color, for Mantel (Mantel Rise and the Android look take their colors from
//! the wallpaper). Made once per wallpaper, in the same box as a player, since it opens the same stranger's files.
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use serde_json::{Value, json};
use std::path::Path;

const W: u32 = 960;
const H: u32 = 540;

/// The color a person would say the picture has: the most common lively one, else (a grey picture) the average.
pub fn main_color(img: &RgbaImage) -> [u8; 3] {
    let mut bins = [(0.0f64, [0.0f64; 3]); 24];
    let (mut all, mut n) = ([0.0f64; 3], 0.0f64);
    for p in img.pixels().filter(|p| p[3] > 127) {
        let c = [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])];
        n += 1.0;
        for i in 0..3 { all[i] += c[i]; }
        let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = max - min;
        if max < 40.0 || d / max < 0.2 { continue; }
        let h = if max == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if max == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
        let weight = (d / max) * (max / 255.0);
        let b = &mut bins[((h * 4.0) as usize).min(23)];
        b.0 += weight;
        for i in 0..3 { b.1[i] += c[i] * weight; }
    }
    // Neighbouring hues count together, so a color on the edge of two bins isn't beaten by a smaller one.
    let near = |i: usize| bins[(i + 23) % 24].0 / 2.0 + bins[i].0 + bins[(i + 1) % 24].0 / 2.0;
    let best = (0..24).max_by(|&a, &b| near(a).total_cmp(&near(b))).unwrap_or(0);
    let (w, c) = bins[best];
    if w > n * 0.01 && w > 0.0 { c.map(|x| (x / w).round() as u8) } else if n > 0.0 { all.map(|x| (x / n).round() as u8) } else { [0; 3] }
}
fn picture(path: &Path) -> Result<RgbaImage, String> {
    let bytes = frame_scene::read_file(path, 64 << 20).map_err(|e| e.to_string())?;
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(16384);
    l.max_image_height = Some(16384);
    l.max_alloc = Some(512 << 20);
    r.limits(l);
    Ok(r.decode().map_err(|e| e.to_string())?.to_rgba8())
}
fn video(path: &Path) -> Result<RgbaImage, String> {
    use std::time::{Duration, Instant};
    let lib = frame_video::MpvLibrary::load(None).map_err(|e| e.to_string())?;
    let file = std::sync::Arc::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
    let mut v = frame_video::SoftwareVideo::open_source(&lib, file, None, || {}).map_err(|e| e.to_string())?;
    v.set_output_size(W, H);
    // A moment in: many videos start black.
    v.seek((v.duration() * 0.1).min(3.0));
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(5) && (v.is_seeking() || !v.update()) { std::thread::sleep(Duration::from_millis(10)); }
    let stride = v.stride();
    let rows = v.render().ok_or("no picture")?;
    let mut out = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H as usize { out.extend_from_slice(&rows[y * stride..y * stride + W as usize * 4]); }
    for p in out.chunks_exact_mut(4) { p[3] = 255; }
    RgbaImage::from_raw(W, H, out).ok_or_else(|| "no picture".into())
}
fn scene(v: &Value) -> Result<RgbaImage, String> {
    use frame_render::{GpuContext, GpuContextConfig, SceneAssetSource, SceneQualityConfig, SceneRenderer};
    let cfg = GpuContextConfig::default();
    let gpu = GpuContext::new(GpuContext::create_instance(cfg), None, cfg).map_err(|e| e.to_string())?;
    let a = SceneAssetSource::open(Path::new(v["file"].as_str().unwrap_or("")), v["assets"].as_str().map(Path::new)).map_err(|e| e.to_string())?
        .with_user_property_overrides(v["options"].as_object().cloned().unwrap_or_default().into_iter().collect());
    // No text: a clock would stay at the time the picture was made.
    let q = SceneQualityConfig { skip_text: true, ..SceneQualityConfig::default() };
    let r = SceneRenderer::load_offscreen_for_viewport_with_quality(&gpu, &a, Some((W, H)), q).map_err(|e| e.to_string())?;
    let mut px = Vec::new();
    // Three seconds in, so what flies about has had time to.
    for i in 0..30 { px = r.render_to_rgba(&gpu, W, H, i as f32 / 10.0, None).map_err(|e| e.to_string())?; }
    for p in px.chunks_exact_mut(4) { p[3] = 255; }
    RgbaImage::from_raw(W, H, px).ok_or_else(|| "no picture".into())
}
/// `still`: reads what to picture on its input, writes the picture to "out", and tells the color.
pub fn run() -> i32 {
    let mut l = String::new();
    let _ = std::io::stdin().read_line(&mut l);
    let v: Value = serde_json::from_str(&l).unwrap_or(Value::Null);
    // SAFETY: a plain system call on this process: the picture can wait for everything else.
    unsafe { libc::nice(15); }
    let file = Path::new(v["file"].as_str().unwrap_or(""));
    let made = match v["type"].as_str() { Some("video") => video(file), Some("picture") => picture(file), Some("scene") => scene(&v), _ => Err("only a preview".into()) };
    match made.or_else(|e| v["preview"].as_str().ok_or(e).and_then(|p| picture(Path::new(p)))) {
        Ok(img) => {
            let small = DynamicImage::ImageRgba8(img).resize_to_fill(W, H, FilterType::Triangle).to_rgba8();
            let c = main_color(&image::imageops::resize(&small, 96, 54, FilterType::Triangle));
            let ok = v["out"].as_str().is_some_and(|o| DynamicImage::ImageRgba8(small).to_rgb8().save_with_format(o, image::ImageFormat::Png).is_ok());
            crate::worker::tell(json!({"ev": "still", "color": format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]), "picture": ok}));
            0
        }
        Err(e) => { crate::worker::tell(json!({"ev": "error", "text": e})); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_main_color_is_the_lively_one() {
        // mostly dark grey, a good part orange, a little blue
        let img = RgbaImage::from_fn(100, 100, |x, y| image::Rgba(if y < 60 { [30, 30, 32, 255] } else if x < 80 { [230, 120, 20, 255] } else { [20, 60, 220, 255] }));
        assert_eq!(main_color(&img), [230, 120, 20]);
        assert_eq!(main_color(&RgbaImage::from_pixel(9, 9, image::Rgba([90, 90, 90, 255]))), [90, 90, 90]);
        assert_eq!(main_color(&RgbaImage::new(0, 0)), [0, 0, 0]);
    }
}
