//! Icon theme lookup and rasterisation (SVG via resvg, PNG via tiny-skia).

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use resvg::{tiny_skia::Pixmap, usvg};

use super::apps::data_dirs;

type Warmed = Vec<((String, u32), Option<Pixmap>)>;

pub struct IconLoader {
    theme: Option<String>,
    incoming: Option<std::sync::mpsc::Receiver<Warmed>>,
    themes: Vec<String>,
    roots: Vec<PathBuf>,
    cache: HashMap<(String, u32), Option<Pixmap>>,
    path_cache: HashMap<String, Option<PathBuf>>,
}

const SUBDIRS: &[&str] = &[
    "scalable/apps",
    "apps/scalable",
    "512x512/apps",
    "256x256/apps",
    "apps/256",
    "128x128/apps",
    "apps/128",
    "96x96/apps",
    "apps/96",
    "64x64/apps",
    "apps/64",
    "48x48/apps",
    "apps/48",
    "32x32/apps",
    "apps/32",
    "scalable/places",
    "places/64",
    "48x48/places",
    "scalable/devices",
    "devices/64",
];

/// Where themes keep monochrome icons, the kind a desktop shows in its tray.
const SYMBOLIC_SUBDIRS: &[&str] = &[
    "symbolic/status",
    "symbolic/apps",
    "symbolic/devices",
    "symbolic/actions",
    "scalable/status",
    "scalable/apps",
    "status/22",
    "status/symbolic",
    "22x22/status",
    "apps/22",
    "22x22/apps",
    "status/16",
    "16x16/status",
    "apps/16",
    "16x16/apps",
    "24x24/status",
    "24x24/apps",
];

/// Names apps and themes give the monochrome version of a tray icon, most
/// specific first (`foo-symbolic`, Breeze's `foo-panel`/`foo_tray_mono`, ...).
pub fn symbolic_names(base: &str) -> Vec<String> {
    if base.is_empty() || base.contains('/') {
        return Vec::new();
    }
    if base.ends_with("-symbolic") || base.ends_with("_mono") || base.ends_with("-mono") {
        return vec![base.to_string()];
    }
    ["-tray-symbolic", "-panel-symbolic", "-symbolic", "_tray_mono", "-tray-mono", "-mono", "-panel"]
        .iter()
        .map(|suffix| format!("{base}{suffix}"))
        .collect()
}

impl IconLoader {
    pub fn new(theme: Option<&str>) -> Self {
        let mut themes = Vec::new();
        if let Some(t) = theme {
            themes.push(t.to_string());
        }
        for t in ["breeze-dark", "breeze", "Papirus-Dark", "Papirus", "Adwaita", "hicolor"] {
            if !themes.iter().any(|x| x == t) {
                themes.push(t.to_string());
            }
        }
        let mut roots = vec![crate::config::home().join(".icons")];
        roots.extend(data_dirs().into_iter().map(|d| d.join("icons")));
        IconLoader {
            theme: theme.map(str::to_string),
            incoming: None,
            themes,
            roots,
            cache: HashMap::new(),
            path_cache: HashMap::new(),
        }
    }

    fn find(&mut self, name: &str) -> Option<PathBuf> {
        if let Some(hit) = self.path_cache.get(name) {
            return hit.clone();
        }
        let result = self.find_uncached(name);
        self.path_cache.insert(name.to_string(), result.clone());
        result
    }

    fn find_uncached(&self, name: &str) -> Option<PathBuf> {
        if let Some(symbolic) = name.strip_prefix("symbolic:") {
            return self.find_in(symbolic, SYMBOLIC_SUBDIRS);
        }
        let p = Path::new(name);
        if p.is_absolute() {
            return p.exists().then(|| p.to_path_buf());
        }
        self.find_in(name, SUBDIRS).or_else(|| {
            data_dirs().into_iter().flat_map(|dir| {
                ["svg", "png"].map(|ext| dir.join("pixmaps").join(format!("{name}.{ext}")))
            }).find(|candidate| candidate.is_file())
        })
    }

    fn find_in(&self, name: &str, subdirs: &[&str]) -> Option<PathBuf> {
        for theme in &self.themes {
            for root in &self.roots {
                let base = root.join(theme);
                if !base.is_dir() {
                    continue;
                }
                for sub in subdirs {
                    for ext in ["svg", "png"] {
                        let candidate = base.join(sub).join(format!("{name}.{ext}"));
                        if candidate.is_file() {
                            return Some(candidate);
                        }
                    }
                }
            }
        }
        None
    }

    /// The first monochrome icon found for any of `names`, rasterised to `px`.
    /// An icon file path is checked for a `-symbolic` sibling next to it, the way
    /// apps that ship their own tray icons lay them out.
    pub fn get_symbolic(&mut self, names: &[String], px: u32) -> Option<Pixmap> {
        for name in names {
            let path = Path::new(name);
            let key = if path.is_absolute() {
                let cache_key = format!("sibling:{name}");
                let found = match self.path_cache.get(&cache_key) {
                    Some(hit) => hit.clone(),
                    None => {
                        let (Some(dir), Some(stem)) = (path.parent(), path.file_stem().and_then(|s| s.to_str())) else { continue };
                        let found = symbolic_names(stem).into_iter()
                            .flat_map(|n| ["svg", "png"].map(|ext| dir.join(format!("{n}.{ext}"))))
                            .find(|candidate| candidate.is_file());
                        self.path_cache.insert(cache_key, found.clone());
                        found
                    }
                };
                match found {
                    Some(found) => found.to_string_lossy().into_owned(),
                    None => continue,
                }
            } else {
                format!("symbolic:{name}")
            };
            if let Some(icon) = self.get(&key, px) {
                return Some(icon.clone());
            }
        }
        None
    }

    /// Rasterises `wanted` icons on a background thread so the first time a
    /// menu shows them doesn't stall a frame.
    pub fn warm(&mut self, wanted: Vec<(String, u32)>) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.incoming = Some(rx);
        let theme = self.theme.clone();
        std::thread::Builder::new()
            .name("icon-warmup".into())
            .spawn(move || {
                let mut loader = IconLoader::new(theme.as_deref());
                let mut batch = Vec::new();
                for (name, px) in wanted {
                    let pm = loader.get(&name, px).cloned();
                    batch.push(((name, px), pm));
                    if batch.len() >= 16 && tx.send(std::mem::take(&mut batch)).is_err() {
                        return;
                    }
                }
                let _ = tx.send(batch);
            })
            .ok();
    }

    fn drain_warmed(&mut self) {
        let Some(rx) = &self.incoming else { return };
        while let Ok(batch) = rx.try_recv() {
            for (key, pm) in batch {
                self.cache.entry(key).or_insert(pm);
            }
        }
    }

    pub(crate) fn install(&mut self, name: &str, images: Vec<(u32, Pixmap)>) {
        for (px, image) in images {
            self.cache.insert((name.to_string(), px), Some(image));
        }
    }

    /// Returns the icon rasterised to `px`×`px` physical pixels.
    pub fn get(&mut self, name: &str, px: u32) -> Option<&Pixmap> {
        self.drain_warmed();
        let key = (name.to_string(), px);
        if !self.cache.contains_key(&key) {
            let pixmap = if let Some(builtin) = name.strip_prefix("lumen:") {
                builtin_icon(builtin, px)
            } else {
                self.find(name).and_then(|path| rasterize(&path, px))
            };
            self.cache.insert(key.clone(), pixmap);
        }
        self.cache.get(&key).and_then(|p| p.as_ref())
    }
}

pub(crate) fn rasterize(path: &Path, px: u32) -> Option<Pixmap> {
    let data = std::fs::read(path).ok()?;
    let mut out = Pixmap::new(px, px)?;
    if path.extension().and_then(|e| e.to_str()) == Some("svg") {
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
        let size = tree.size();
        let s = px as f32 / size.width().max(size.height());
        let dx = (px as f32 - size.width() * s) / 2.0;
        let dy = (px as f32 - size.height() * s) / 2.0;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_row(s, 0.0, 0.0, s, dx, dy),
            &mut out.as_mut(),
        );
    } else {
        let src = if path.extension().and_then(|e| e.to_str()) == Some("png") {
            Pixmap::decode_png(&data).ok()?
        } else {
            let rgba = image::load_from_memory(&data).ok()?.to_rgba8();
            let mut pm = Pixmap::new(rgba.width(), rgba.height())?;
            for (out, pixel) in pm.data_mut().chunks_exact_mut(4).zip(rgba.pixels()) {
                let a = u16::from(pixel[3]);
                out.copy_from_slice(&[(u16::from(pixel[0]) * a / 255) as u8,
                    (u16::from(pixel[1]) * a / 255) as u8, (u16::from(pixel[2]) * a / 255) as u8, pixel[3]]);
            }
            pm
        };
        // Exact area-average resample: every source pixel contributes by its
        // coverage, so big downscales (256px PNG -> 36px at 150%) stay smooth.
        let s = px as f32 / src.width().max(src.height()) as f32;
        let (w, h) = (((src.width() as f32 * s).round() as u32).clamp(1, px), ((src.height() as f32 * s).round() as u32).clamp(1, px));
        let scaled = area_resize(&src, w, h)?;
        out.draw_pixmap(
            ((px - w) / 2) as i32,
            ((px - h) / 2) as i32,
            scaled.as_ref(),
            &resvg::tiny_skia::PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Nearest, ..Default::default() },
            resvg::tiny_skia::Transform::identity(),
            None,
        );
    }
    Some(out)
}

/// Resizes a premultiplied pixmap with a box filter that weights each source
/// pixel by how much of it falls inside the destination pixel. Upscales blend linearly.
fn area_resize(src: &Pixmap, w: u32, h: u32) -> Option<Pixmap> {
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    if (sw, sh) == (w as usize, h as usize) {
        return Some(src.clone());
    }
    // Per-axis (source index, weight) lists for each destination index.
    fn spans(src_len: usize, dst_len: usize) -> Vec<Vec<(usize, f32)>> {
        let ratio = src_len as f32 / dst_len as f32;
        (0..dst_len).map(|d| {
            let (a, b) = (d as f32 * ratio, (d as f32 + 1.0) * ratio);
            if ratio <= 1.0 {
                // Upscale: linear blend of the two nearest source pixels.
                let c = ((a + b) / 2.0 - 0.5).clamp(0.0, (src_len - 1) as f32);
                let i = c.floor() as usize;
                let f = c - i as f32;
                return if i + 1 < src_len && f > 0.0 { vec![(i, 1.0 - f), (i + 1, f)] } else { vec![(i, 1.0)] };
            }
            let mut v = Vec::new();
            let mut i = a.floor() as usize;
            while (i as f32) < b && i < src_len {
                let cov = (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0);
                if cov > 0.0 { v.push((i, cov / ratio)); }
                i += 1;
            }
            v
        }).collect()
    }
    let (xs, ys) = (spans(sw, w as usize), spans(sh, h as usize));
    let mut out = Pixmap::new(w, h)?;
    let s = src.data();
    let d = out.data_mut();
    for (y, yspan) in ys.iter().enumerate() {
        for (x, xspan) in xs.iter().enumerate() {
            let mut acc = [0f32; 4];
            for &(sy, wy) in yspan {
                let row = sy * sw * 4;
                for &(sx, wx) in xspan {
                    let k = wx * wy;
                    let o = row + sx * 4;
                    for c in 0..4 { acc[c] += s[o + c] as f32 * k; }
                }
            }
            let o = (y * w as usize + x) * 4;
            let a = acc[3].round().clamp(0.0, 255.0);
            d[o + 3] = a as u8;
            // Keep premultiplied invariant (colour <= alpha).
            for c in 0..3 { d[o + c] = acc[c].round().clamp(0.0, a) as u8; }
        }
    }
    Some(out)
}

/// Icons for Lumen's own apps, drawn rather than loaded from a theme.
fn builtin_icon(name: &str, px: u32) -> Option<Pixmap> {
    use resvg::tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Stroke, Transform};
    let mut pm = Pixmap::new(px, px)?;
    let s = px as f32 / 48.0;
    let t = Transform::from_scale(s, s);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let rounded = |x: f32, y: f32, w: f32, h: f32, r: f32| crate::ui::canvas::rounded_rect_path(x, y, w, h, r);
    match name.trim_start_matches("lumen-") {
        "monitor" => {
            paint.set_color_rgba8(0x00, 0x78, 0xd7, 255);
            pm.fill_path(&rounded(4.0, 7.0, 40.0, 29.0, 3.0)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(14.0, 40.0, 20.0, 3.0, 1.0)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(21.0, 34.0, 6.0, 8.0, 1.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xee, 0xf8, 0xff, 255);
            pm.fill_path(&rounded(7.0, 10.0, 34.0, 22.0, 1.0)?, &paint, FillRule::Winding, t, None);
            let mut path = PathBuilder::new();
            for (i, (x, y)) in [(10.0, 24.0), (16.0, 24.0), (20.0, 15.0), (24.0, 28.0), (29.0, 19.0), (33.0, 24.0), (38.0, 24.0)].into_iter().enumerate() {
                if i == 0 { path.move_to(x, y); } else { path.line_to(x, y); }
            }
            paint.set_color_rgba8(0x00, 0x78, 0xd7, 255);
            pm.stroke_path(&path.finish()?, &paint, &Stroke { width: 2.5, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, t, None);
        }
        "network" | "bluetooth" => {
            let bluetooth = name.trim_start_matches("lumen-") == "bluetooth";
            if bluetooth { paint.set_color_rgba8(0x08, 0x74, 0xd0, 255); }
            else { paint.set_color_rgba8(0x00, 0x80, 0x80, 255); }
            pm.fill_path(&rounded(4.0, 4.0, 40.0, 40.0, 10.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xf4, 0xff, 0xff, 255);
            let stroke = Stroke { width: 2.7, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            if bluetooth {
                let mut path = PathBuilder::new();
                for (i, (x, y)) in [(17.0, 17.0), (30.0, 30.0), (24.0, 36.0),
                    (24.0, 12.0), (30.0, 18.0), (17.0, 31.0)].into_iter().enumerate() {
                    if i == 0 { path.move_to(x, y); } else { path.line_to(x, y); }
                }
                pm.stroke_path(&path.finish()?, &paint, &stroke, t, None);
            } else {
                for radius in [6.0, 11.0, 16.0] {
                    let mut path = PathBuilder::new();
                    for i in 0..=24 {
                        let angle = (-135.0 + i as f32 * 90.0 / 24.0).to_radians();
                        let (x, y) = (24.0 + radius * angle.cos(), 34.0 + radius * angle.sin());
                        if i == 0 { path.move_to(x, y); } else { path.line_to(x, y); }
                    }
                    pm.stroke_path(&path.finish()?, &paint, &stroke, t, None);
                }
                pm.fill_path(&PathBuilder::from_circle(24.0, 34.0, 2.0)?, &paint, FillRule::Winding, t, None);
            }
        }
        "terminal" => {
            // Keep the terminal icon neutral so it does not inherit the
            // wallpaper accent like the other app icons.
            paint.set_color_rgba8(0x12, 0x12, 0x12, 255);
            pm.fill_path(&rounded(4.0, 6.0, 40.0, 36.0, 8.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            pb.move_to(12.0, 22.0);
            pb.line_to(19.0, 27.0);
            pb.line_to(12.0, 32.0);
            let stroke = Stroke {
                width: 3.0,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            paint.set_color_rgba8(0xff, 0xff, 0xff, 255);
            pm.stroke_path(&pb.finish()?, &paint, &stroke, t, None);
            pm.fill_path(&rounded(22.0, 30.0, 12.0, 3.0, 1.5)?, &paint, FillRule::Winding, t, None);
        }
        "files" => {
            paint.set_color_rgba8(0xe0, 0xa3, 0x2e, 255);
            pm.fill_path(&rounded(4.0, 9.0, 18.0, 8.0, 2.5)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(4.0, 12.0, 40.0, 28.0, 3.5)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xf6, 0xc2, 0x4c, 255);
            pm.fill_path(&rounded(4.0, 16.0, 40.0, 25.0, 3.5)?, &paint, FillRule::Winding, t, None);
        }
        "settings" => {
            paint.set_color_rgba8(0x3b, 0x6e, 0xc9, 255);
            pm.fill_path(&PathBuilder::from_circle(24.0, 24.0, 20.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            for i in 0..=32 {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                let r = if (i / 2) % 2 == 0 { 13.0 } else { 10.0 };
                let (x, y) = (24.0 + r * a.cos(), 24.0 + r * a.sin());
                if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
            }
            pb.close();
            paint.set_color_rgba8(0xf2, 0xf4, 0xff, 255);
            pm.fill_path(&pb.finish()?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0x3b, 0x6e, 0xc9, 255);
            pm.fill_path(&PathBuilder::from_circle(24.0, 24.0, 4.5)?, &paint, FillRule::Winding, t, None);
        }
        "calculator" => {
            paint.set_color_rgba8(0x2d, 0x2a, 0x36, 255);
            pm.fill_path(&rounded(8.0, 4.0, 32.0, 40.0, 7.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xb8, 0xe6, 0xc9, 255);
            pm.fill_path(&rounded(12.0, 8.0, 24.0, 9.0, 3.0)?, &paint, FillRule::Winding, t, None);
            for row in 0..3 {
                for col in 0..3 {
                    let (x, y) = (12.0 + col as f32 * 8.5, 21.0 + row as f32 * 7.5);
                    if row == 2 && col == 2 {
                        paint.set_color_rgba8(0xf0, 0x9a, 0x6a, 255);
                    } else {
                        paint.set_color_rgba8(0x5a, 0x55, 0x66, 255);
                    }
                    pm.fill_path(&rounded(x, y, 6.5, 5.5, 1.5)?, &paint, FillRule::Winding, t, None);
                }
            }
        }
        "music" => {
            // A warm tile with a white pair of beamed notes.
            paint.set_color_rgba8(0xf0, 0x5f, 0x3c, 255);
            pm.fill_path(&rounded(4.0, 4.0, 40.0, 40.0, 10.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xff, 0xff, 0xff, 255);
            pm.fill_path(&rounded(19.5, 15.0, 3.0, 19.0, 1.5)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(32.5, 12.0, 3.0, 19.0, 1.5)?, &paint, FillRule::Winding, t, None);
            let mut beam = PathBuilder::new();
            beam.move_to(19.5, 15.0);
            beam.line_to(35.5, 11.5);
            beam.line_to(35.5, 16.5);
            beam.line_to(19.5, 20.0);
            beam.close();
            pm.fill_path(&beam.finish()?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&PathBuilder::from_oval(resvg::tiny_skia::Rect::from_xywh(12.0, 30.0, 10.5, 8.0)?)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&PathBuilder::from_oval(resvg::tiny_skia::Rect::from_xywh(25.0, 27.0, 10.5, 8.0)?)?, &paint, FillRule::Winding, t, None);
        }
        "cadence" => {
            // Neutral like the terminal: a dark tile with a white equalizer.
            paint.set_color_rgba8(0x12, 0x12, 0x12, 255);
            pm.fill_path(&rounded(4.0, 4.0, 40.0, 40.0, 10.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xff, 0xff, 0xff, 255);
            for (x, y, h) in [(11.0, 20.0, 8.0), (17.0, 15.0, 18.0), (23.0, 11.0, 26.0), (29.0, 16.0, 16.0), (35.0, 21.0, 6.0)] {
                pm.fill_path(&rounded(x - 1.75, y, 3.5, h, 1.75)?, &paint, FillRule::Winding, t, None);
            }
        }
        "notepad" => {
            paint.set_color_rgba8(0xf4, 0xf5, 0xf8, 255);
            pm.fill_path(&rounded(9.0, 4.0, 30.0, 40.0, 4.5)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0x26, 0x7e, 0xd8, 255);
            pm.fill_path(&rounded(9.0, 4.0, 30.0, 9.0, 4.5)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(9.0, 9.0, 30.0, 4.0, 0.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0x8b, 0x91, 0xa0, 255);
            for (row, width) in [22.0, 22.0, 22.0, 14.0].into_iter().enumerate() {
                pm.fill_path(&rounded(13.0, 18.5 + row as f32 * 6.0, width, 2.5, 1.25)?, &paint, FillRule::Winding, t, None);
            }
        }
        "viewer" => {
            paint.set_color_rgba8(0x26, 0x7e, 0xd8, 255);
            pm.fill_path(&rounded(4.0, 8.0, 40.0, 32.0, 6.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xff, 0xd8, 0x5e, 255);
            pm.fill_path(&PathBuilder::from_circle(33.0, 17.0, 4.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            pb.move_to(8.0, 36.0);
            pb.line_to(18.0, 22.0);
            pb.line_to(26.0, 31.0);
            pb.line_to(31.0, 26.0);
            pb.line_to(40.0, 36.0);
            pb.close();
            paint.set_color_rgba8(0xe8, 0xf2, 0xff, 255);
            pm.fill_path(&pb.finish()?, &paint, FillRule::Winding, t, None);
        }
        "recorder" => {
            paint.set_color(super::overlays::CLOSE_RED.to_skia());
            pm.fill_path(&rounded(3.0, 9.0, 30.0, 30.0, 7.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            pb.move_to(35.0, 18.0); pb.line_to(45.0, 12.0); pb.line_to(45.0, 36.0); pb.line_to(35.0, 30.0); pb.close();
            pm.fill_path(&pb.finish()?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(255, 255, 255, 255);
            pm.fill_path(&PathBuilder::from_circle(18.0, 24.0, 7.0)?, &paint, FillRule::Winding, t, None);
        }
        "screenshot" => {
            // A camera inside crop corners, distinct from Photos' landscape.
            paint.set_color_rgba8(0x16, 0x91, 0x91, 255);
            pm.fill_path(&rounded(4.0, 4.0, 40.0, 40.0, 9.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xe4, 0xff, 0xfa, 255);
            pm.fill_path(&rounded(12.0, 18.0, 24.0, 16.0, 3.0)?, &paint, FillRule::Winding, t, None);
            pm.fill_path(&rounded(19.0, 14.0, 10.0, 6.0, 2.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0x0b, 0x65, 0x70, 255);
            pm.fill_path(&PathBuilder::from_circle(24.0, 26.0, 6.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0x71, 0xd8, 0xd0, 255);
            pm.fill_path(&PathBuilder::from_circle(24.0, 26.0, 3.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            for (x, y, dx, dy) in [(9.0, 9.0, 1.0, 1.0), (39.0, 9.0, -1.0, 1.0),
                                    (9.0, 39.0, 1.0, -1.0), (39.0, 39.0, -1.0, -1.0)] {
                pb.move_to(x, y + 5.0 * dy);
                pb.line_to(x, y);
                pb.line_to(x + 5.0 * dx, y);
            }
            paint.set_color_rgba8(0xe4, 0xff, 0xfa, 255);
            pm.stroke_path(&pb.finish()?, &paint, &Stroke {
                width: 2.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default()
            }, t, None);
        }
        "videos" => {
            paint.set_color(super::overlays::CLOSE_RED.to_skia());
            pm.fill_path(&rounded(4.0, 8.0, 40.0, 32.0, 7.0)?, &paint, FillRule::Winding, t, None);
            let mut pb = PathBuilder::new();
            pb.move_to(19.0, 16.0);
            pb.line_to(32.0, 24.0);
            pb.line_to(19.0, 32.0);
            pb.close();
            paint.set_color_rgba8(0xff, 0xff, 0xff, 255);
            pm.fill_path(&pb.finish()?, &paint, FillRule::Winding, t, None);
        }
        "archives" => {
            paint.set_color_rgba8(0x9a, 0x6b, 0x3c, 255);
            pm.fill_path(&rounded(6.0, 12.0, 36.0, 30.0, 4.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xb9, 0x87, 0x52, 255);
            pm.fill_path(&rounded(4.0, 6.0, 40.0, 10.0, 3.0)?, &paint, FillRule::Winding, t, None);
            paint.set_color_rgba8(0xe9, 0xd8, 0xb8, 255);
            pm.fill_path(&rounded(19.0, 20.0, 10.0, 6.0, 2.0)?, &paint, FillRule::Winding, t, None);
        }
        _ => return None,
    }
    Some(pm)
}
