//! A Windows 10 style taskbar: start, search, task view, app buttons, tray and clock.

use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use super::{
    BAR_HEIGHT, Hit, Layer, Ui, UiInfo,
    canvas::{Align, Canvas, Symbol, Weight},
    hash_of,
};
use crate::{render::LumenElement, tray::NetworkLink};
use resvg::tiny_skia::Pixmap;

const H: f32 = BAR_HEIGHT as f32;
const START_W: f32 = 48.0;
const SEARCH_W: f32 = 300.0;
const ICON_BTN: f32 = 48.0;
const TRAY_ICON: f32 = 20.0;
/// Width of every tray button (status icons and apps alike) so they share one grid.
/// KDE Plasma spacing: a 20px icon with about 5px of air on each side.
const TRAY_SLOT: f32 = 30.0;

pub(super) fn volume_symbol(volume: Option<(f32, bool)>) -> Symbol {
    match volume {
        Some((value, muted)) if muted || value <= 0.0 => Symbol::VolumeMute,
        Some((value, _)) => Symbol::VolumeLevel((value * 3.0).round().clamp(1.0, 3.0) as u8),
        None => Symbol::VolumeLevel(3),
    }
}

/// The app's own icon redrawn as a single-colour glyph in the taskbar's text colour, the
/// way Steam's tray icon looks. A flat silhouette would turn full-colour icons (VLC's
/// cone, a sticky note) into blobs, so the picture is kept as shading in that one colour:
/// the parts of the icon that are closest to the text colour (its light parts on a dark
/// bar, its dark parts on a light bar) are drawn solid, and the rest fade towards
/// transparent, never below `FLOOR` so the outline survives. An icon that is already one
/// colour (a symbolic glyph, Steam's white logo) is drawn solid.
fn symbolic_icon(icon: &Pixmap, color: lumen_ui::Color) -> Pixmap {
    const FLOOR: f32 = 0.3;
    let mut out = icon.clone();
    let luma = |p: &[u8]| {
        let unpremultiply = 255.0 / f32::from(p[3].max(1));
        ((0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) * unpremultiply / 255.0)
            .min(1.0)
    };
    let visible = || icon.data().chunks_exact(4).filter(|p| p[3] > 128).map(luma);
    let (low, high) = visible().fold((1.0f32, 0.0f32), |(low, high), b| (low.min(b), high.max(b)));
    let one_colour = high - low < 0.12;
    let light_ink = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b > 0.5;
    for pixel in out.data_mut().chunks_exact_mut(4) {
        let alpha = f32::from(pixel[3]) / 255.0;
        let weight = if one_colour {
            1.0
        } else {
            let t = ((luma(pixel) - low) / (high - low)).clamp(0.0, 1.0);
            FLOOR + (1.0 - FLOOR) * if light_ink { t } else { 1.0 - t }
        };
        let a = alpha * weight * color.a;
        pixel[0] = (color.r * a * 255.0).round() as u8;
        pixel[1] = (color.g * a * 255.0).round() as u8;
        pixel[2] = (color.b * a * 255.0).round() as u8;
        pixel[3] = (a * 255.0).round() as u8;
    }
    out
}

/// Share of the tray icon square a glyph's visible shape fills, whatever padding the app
/// drew around it, so every tray icon has the same size and sits centred in its slot.
const GLYPH_FILL: f32 = 0.8;

/// `icon` with its transparent padding trimmed, scaled so its longer side is
/// `GLYPH_FILL` of `px`, and centred in a `px`×`px` square. The padding is measured on
/// `shape`, the same picture before any fading: [`symbolic_icon`] can leave only a small
/// part of an icon solid, and framing that part would zoom in on it.
fn fit(icon: &Pixmap, shape: &Pixmap, px: u32) -> Pixmap {
    use resvg::tiny_skia::{FilterQuality, PixmapPaint, Transform};
    let (w, h) = (icon.width(), icon.height());
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (i, p) in shape.data().chunks_exact(4).enumerate() {
        // Measure the solid shape only: a faint drop shadow or glow (Steam's tray PNG
        // has one) must not make an icon look smaller than the others.
        if p[3] > 128 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    let mut out = Pixmap::new(px, px).expect("tray icon size is non-zero");
    if x1 <= x0 || y1 <= y0 {
        return out;
    }
    let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let s = px as f32 * GLYPH_FILL / bw.max(bh);
    let (dx, dy) = ((px as f32 - bw * s) / 2.0 - x0 as f32 * s, (px as f32 - bh * s) / 2.0 - y0 as f32 * s);
    // Drawn at SUPER× the size and box-averaged down, so edges get real coverage-based
    // antialiasing instead of the stair steps a single resample leaves when shrinking.
    const SUPER: u32 = 4;
    let k = SUPER as f32;
    let mut big = Pixmap::new(px * SUPER, px * SUPER).expect("tray icon size is non-zero");
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    big.draw_pixmap(0, 0, icon.as_ref(), &paint, Transform::from_row(s * k, 0.0, 0.0, s * k, dx * k, dy * k), None);
    let (src, bw) = (big.data(), (px * SUPER) as usize);
    for (i, pixel) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % px * SUPER) as usize, (i as u32 / px * SUPER) as usize);
        let mut sum = [0u32; 4];
        for sy in 0..SUPER as usize { for sx in 0..SUPER as usize {
            let j = ((y + sy) * bw + x + sx) * 4;
            for c in 0..4 { sum[c] += u32::from(src[j + c]); }
        }}
        let n = SUPER * SUPER;
        for c in 0..4 { pixel[c] = ((sum[c] + n / 2) / n) as u8; }
    }
    out
}

/// Alpha at or below this is a shadow or glow baked into the icon, not part of the glyph.
const HALO_ALPHA: f32 = 64.0;

/// Whether `icon` has a baked-in shadow or glow: faint pixels two or more pixels away
/// from the solid shape. A clean vector glyph's faint pixels are only its one-pixel
/// antialiased edge, which must be kept or the glyph looks jagged.
fn has_halo(icon: &Pixmap) -> bool {
    let (w, h) = (icon.width() as i32, icon.height() as i32);
    let alpha = |x: i32, y: i32| icon.data()[((y * w + x) * 4 + 3) as usize];
    (0..h).any(|y| (0..w).any(|x| {
        let a = alpha(x, y);
        a > 0 && f32::from(a) <= HALO_ALPHA && !(-1..=1).any(|oy| (-1..=1).any(|ox| {
            let (nx, ny) = (x + ox, y + oy);
            (0..w).contains(&nx) && (0..h).contains(&ny) && alpha(nx, ny) > 128
        }))
    }))
}

/// A symbolic icon redrawn in `color`, keeping only its shape and transparency. A faint
/// halo around the shape is dropped so every glyph has the same crisp edge.
fn tint(icon: &Pixmap, color: lumen_ui::Color) -> Pixmap {
    let mut out = icon.clone();
    let cut = if has_halo(icon) { HALO_ALPHA } else { 0.0 };
    for pixel in out.data_mut().chunks_exact_mut(4) {
        let a = ((f32::from(pixel[3]) - cut) / (255.0 - cut)).clamp(0.0, 1.0) * color.a;
        pixel[0] = (color.r * a * 255.0).round() as u8;
        pixel[1] = (color.g * a * 255.0).round() as u8;
        pixel[2] = (color.b * a * 255.0).round() as u8;
        pixel[3] = (a * 255.0).round() as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbolic_tray_icons_take_the_text_colour() {
        let light = lumen_ui::Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        let glyph = pixmap(&[[36, 31, 49, 255], [18, 15, 24, 128], [0, 0, 0, 0], [8, 8, 8, 40]]);
        let out = tint(&glyph, light);
        assert_eq!(&out.data()[..4], [255, 255, 255, 255]);
        assert!(out.data()[7] > 64 && out.data()[7] < 128);
        // A faint shadow pixel is dropped.
        assert_eq!(&out.data()[8..], [0; 8]);
    }

    #[test]
    fn tray_icon_names_prefer_monochrome_variants() {
        let names = super::super::icons::symbolic_names("telegram");
        assert_eq!(names[0], "telegram-tray-symbolic");
        assert!(names.contains(&"telegram-panel".to_string()) && names.contains(&"telegram_tray_mono".to_string()));
        assert_eq!(super::super::icons::symbolic_names("nm-signal-75-symbolic"), ["nm-signal-75-symbolic"]);
        assert!(super::super::icons::symbolic_names("").is_empty());
    }

    fn pixmap(pixels: &[[u8; 4]]) -> Pixmap {
        let mut out = Pixmap::new(pixels.len() as u32, 1).unwrap();
        out.data_mut().copy_from_slice(&pixels.concat());
        out
    }

    #[test]
    fn tray_icons_lose_their_colour_but_keep_the_picture() {
        let dark = lumen_ui::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let light = lumen_ui::Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        // Steam's white glyph on transparency must show on a light taskbar too.
        let glyph = pixmap(&[[255, 255, 255, 255], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]);
        assert_eq!(symbolic_icon(&glyph, dark).data(), [0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(symbolic_icon(&glyph, light).data()[..4], [255, 255, 255, 255]);
        // A coloured icon (orange cone, white stripe, transparent corner, dark base) becomes
        // a white glyph on a dark bar: the stripe solid, the cone shaded, the base faint.
        let cone = pixmap(&[[255, 136, 0, 255], [255, 255, 255, 255], [0, 0, 0, 0], [20, 10, 0, 255]]);
        let out = symbolic_icon(&cone, light);
        for p in out.data().chunks_exact(4) {
            assert!(p[0] == p[1] && p[1] == p[2] && p[2] == p[3]);
        }
        assert_eq!(&out.data()[4..12], [255, 255, 255, 255, 0, 0, 0, 0]);
        assert!(out.data()[0] > out.data()[12] && out.data()[0] < 255 && out.data()[12] >= 76);
        // On a light bar the same icon is drawn in black, its dark base now the solid part.
        let out = symbolic_icon(&cone, dark);
        assert!(out.data().chunks_exact(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
        assert!(out.data()[15] == 255 && out.data()[7] >= 76 && out.data()[7] < out.data()[3]);
    }

    #[test]
    fn tray_icons_are_trimmed_to_one_size_and_centred() {
        // A small glyph in one corner of a big canvas and one filling its canvas end up alike.
        let mut small = Pixmap::new(40, 40).unwrap();
        let mut full = Pixmap::new(40, 40).unwrap();
        for y in 0..40 { for x in 0..40 {
            let i = ((y * 40 + x) * 4) as usize;
            if x < 10 && y < 10 { small.data_mut()[i..i + 4].copy_from_slice(&[255; 4]); }
            full.data_mut()[i..i + 4].copy_from_slice(&[255; 4]);
        }}
        // The same glyph with a faint 2px shadow ring around it is not shrunk by the ring.
        let mut halo = Pixmap::new(40, 40).unwrap();
        for y in 0..40 { for x in 0..40 {
            let i = ((y * 40 + x) * 4) as usize;
            let a = if (2..12).contains(&x) && (2..12).contains(&y) { 255 } else if x < 14 && y < 14 { 40 } else { 0 };
            halo.data_mut()[i..i + 4].copy_from_slice(&[a; 4]);
        }}
        let white = lumen_ui::Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        for icon in [small, full, tint(&halo, white)] {
            let out = fit(&icon, &icon, 20);
            let rows: Vec<u32> = (0..20).filter(|&y| out.pixel(10, y).unwrap().alpha() > 128).collect();
            assert_eq!((rows.len(), rows[0]), (16, 2));
            assert_eq!(out.pixel(0, 10).unwrap().alpha(), 0);
        }
    }

    #[test]
    fn a_faded_icon_is_framed_by_its_whole_shape() {
        // A big white disc with a small red badge: on a light bar only the badge stays
        // solid, but the icon must keep the frame of the whole picture.
        let mut icon = Pixmap::new(40, 40).unwrap();
        for y in 0..40 { for x in 0..40 {
            let px = if x >= 30 && y < 10 { [200, 0, 0, 255] } else { [255; 4] };
            icon.data_mut()[((y * 40 + x) * 4) as usize..][..4].copy_from_slice(&px);
        }}
        let dark = lumen_ui::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let out = fit(&symbolic_icon(&icon, dark), &icon, 20);
        // Drawn at its normal size, the badge covers only the top right corner.
        assert_eq!(out.pixel(16, 3).unwrap().alpha(), 255);
        assert!(out.pixel(4, 16).unwrap().alpha() < 128);
        assert!(out.pixel(4, 16).unwrap().alpha() > 0);
    }

    #[test]
    fn volume_icon_tracks_zero_mute_and_wave_levels() {
        assert!(matches!(volume_symbol(Some((0.0, false))), Symbol::VolumeMute));
        assert!(matches!(volume_symbol(Some((1.0, true))), Symbol::VolumeMute));
        for (value, expected) in [(0.01, 1), (0.5, 2), (1.0, 3), (1.5, 3)] {
            assert!(matches!(volume_symbol(Some((value, false))), Symbol::VolumeLevel(level) if level == expected));
        }
        assert!(matches!(volume_symbol(None), Symbol::VolumeLevel(3)));
    }
}

/// The taskbar's rect relative to its output.
pub fn bar_rect(output: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    Rectangle::new((0, output.size.h - BAR_HEIGHT).into(), (output.size.w, BAR_HEIGHT).into())
}

/// One taskbar button: a pinned app and/or a group of windows of the same app.
#[derive(Debug, Clone)]
pub struct BarItem {
    pub hit: Hit,
    pub app: Option<usize>,
    pub app_id: String,
    /// Window ids, most recently used first.
    pub windows: Vec<usize>,
    pub focused: bool,
    pub all_minimized: bool,
    pub pinned: bool,
}

impl Ui {
    pub fn bar_items(&self, info: &UiInfo) -> Vec<BarItem> {
        let mut items: Vec<BarItem> = Vec::new();
        let mut used = vec![false; info.tasks.len()];
        let app_of: Vec<Option<usize>> = info.tasks.iter().map(|t| self.app_for_app_id(&t.app_id)).collect();
        for pin in &self.taskbar_pins {
            let Some(app) = self.app_by_id(pin) else { continue };
            let idx: Vec<usize> = (0..info.tasks.len()).filter(|&i| app_of[i] == Some(app)).collect();
            for &i in &idx {
                used[i] = true;
            }
            items.push(self.make_item(info, &idx, Some(app), true));
        }
        for i in 0..info.tasks.len() {
            if used[i] {
                continue;
            }
            // Group the remaining windows by app (or raw app id when unknown).
            let idx: Vec<usize> = (i..info.tasks.len())
                .filter(|&j| {
                    !used[j]
                        && match (app_of[i], app_of[j]) {
                            (Some(a), Some(b)) => a == b,
                            (None, None) => info.tasks[i].app_id == info.tasks[j].app_id,
                            _ => false,
                        }
                })
                .collect();
            for &j in &idx {
                used[j] = true;
            }
            items.push(self.make_item(info, &idx, app_of[i], false));
        }
        items
    }

    fn make_item(&self, info: &UiInfo, idx: &[usize], app: Option<usize>, pinned: bool) -> BarItem {
        let tasks: Vec<&super::TaskInfo> = idx.iter().map(|&i| &info.tasks[i]).collect();
        let focused = tasks.iter().any(|t| t.focused);
        let lead = tasks.iter().find(|t| t.focused).or(tasks.first()).map(|t| t.id);
        BarItem {
            hit: match lead {
                Some(id) => Hit::Task(id),
                None => Hit::Pinned(app.unwrap_or(0)),
            },
            app,
            app_id: tasks
                .first()
                .map(|t| t.app_id.clone())
                .or_else(|| app.map(|a| self.apps[a].id.clone()))
                .unwrap_or_default(),
            windows: tasks.iter().map(|t| t.id).collect(),
            focused,
            all_minimized: !tasks.is_empty() && tasks.iter().all(|t| t.minimized),
            pinned,
        }
    }

    fn bar_key(&self, info: &UiInfo, width: i32, scale: f64) -> u64 {
        let tasks: Vec<_> = info
            .tasks
            .iter()
            .map(|t| (t.id, t.app_id.clone(), t.focused, t.minimized))
            .collect();
        hash_of(&(
            (width, (scale * 1000.0) as i64, &self.taskbar_pins),
            (tasks, &self.clock_text, self.battery, format!("{:?}", self.hover)),
            (self.launcher.is_open(), &self.launcher.query),
            (self.volume.map(|(v, m)| ((v * 100.0) as i32, m)), self.switcher.is_some()),
            (self.network, self.tray_generation),
        ))
    }

    pub fn bar_element(
        &mut self,
        renderer: &mut GlesRenderer,
        output_name: &str,
        output_geo: Rectangle<i32, Logical>,
        scale: f64,
        info: &UiInfo,
    ) -> Option<LumenElement> {
        let key = self.bar_key(info, output_geo.size.w, scale);
        if self.bar.get(output_name).is_none_or(|l| l.key != key) {
            let t = std::time::Instant::now();
            let canvas = self.draw_bar(output_geo.size.w as f32, scale as f32, info);
            tracing::debug!(elapsed = ?t.elapsed(), "drew taskbar");
            self.bar
                .insert(output_name.to_string(), Layer::from_canvas(&canvas, bar_rect(output_geo), key));
        }
        self.bar
            .get(output_name)?
            .element(renderer, output_geo.loc, scale, 1.0, Point::default())
    }

    /// Hit regions relative to the taskbar's top-left corner.
    pub fn bar_hits(&mut self, width: i32, info: &UiInfo) -> Vec<(Rectangle<i32, Logical>, Hit)> {
        let width = width as f32;
        let r = |x: f32, w: f32| Rectangle::new((x as i32, 0).into(), (w.max(1.0) as i32, BAR_HEIGHT).into());
        let mut hits = Vec::new();

        hits.push((r(0.0, START_W), Hit::LauncherButton));
        let search_w = SEARCH_W.min(width * 0.22);
        hits.push((r(START_W, search_w), Hit::Search));
        let mut x = START_W + search_w;
        hits.push((r(x, ICON_BTN), Hit::TaskView));
        x += ICON_BTN;

        // Tray from the right edge inwards.
        let mut rx = width;
        let clock_w = Canvas::text_width(&self.fonts, &self.clock_date(), 12.0, Weight::Regular).max(
            Canvas::text_width(&self.fonts, &self.clock_time(), 12.0, Weight::Regular),
        ).ceil() + 20.0;
        // Whole pixels, so every slot left of the clock starts on a pixel edge.
        rx -= clock_w;
        hits.push((r(rx, clock_w), Hit::Clock));
        for hit in [Hit::Volume, Hit::Network, Hit::Bluetooth] {
            rx -= TRAY_SLOT;
            hits.push((r(rx, TRAY_SLOT), hit));
        }
        // An app with no usable icon would only be an empty button.
        let shown: Vec<usize> = self.tray_icons((TRAY_ICON * 2.0) as u32).iter().enumerate()
            .filter_map(|(index, icon)| icon.is_some().then_some(index)).collect();
        for index in shown {
            rx -= TRAY_SLOT;
            hits.push((r(rx, TRAY_SLOT), Hit::Tray(index)));
        }
        if self.battery.is_some() {
            // A little breathing room between the battery and the tray icons.
            rx -= 8.0 + 56.0;
            hits.push((r(rx, 56.0), Hit::Status));
        }

        for item in self.bar_items(info) {
            if x + ICON_BTN > rx - 8.0 {
                break;
            }
            hits.push((r(x, ICON_BTN), item.hit));
            x += ICON_BTN;
        }
        hits
    }

    /// Each tray app's icon as a symbolic glyph in the taskbar's text colour, as KDE
    /// and GNOME trays show them: the monochrome (`-symbolic`, `-panel`, `_tray_mono`)
    /// version the app or icon theme provides. Apps without one fall back to their own
    /// icon (the image it sent, its themed icon, or one named after it) redrawn as a
    /// glyph in the same colour, so every tray icon matches Steam's.
    fn tray_icons(&mut self, px: u32) -> Vec<Option<Pixmap>> {
        // Icons are loaded at twice the size so trimming their padding and scaling them to
        // a common size stays sharp.
        let color = self.palette.on_surface;
        let key = (self.tray_generation, px, [color.r, color.g, color.b, color.a].map(f32::to_bits));
        if let Some((_, icons)) = self.tray_icon_cache.iter().find(|(k, _)| *k == key) {
            return icons.clone();
        }
        let icons = self.build_tray_icons(px, color);
        // Keep only the current generation (one entry per size: hit-testing and drawing
        // use different sizes).
        self.tray_icon_cache.retain(|(k, _)| k.0 == key.0 && k.2 == key.2);
        self.tray_icon_cache.push((key, icons.clone()));
        icons
    }

    fn build_tray_icons(&mut self, px: u32, color: lumen_ui::Color) -> Vec<Option<Pixmap>> {
        let (out_px, px) = (px, px * 2);
        let wanted: Vec<_> = self.tray_items.iter()
            .map(|item| (item.icon_name.clone(), item.id.to_ascii_lowercase(), item.icon.clone()))
            .collect();
        wanted.into_iter().map(|(name, id, sent)| {
            let named = |icons: &mut super::icons::IconLoader, name: &str| {
                (!name.is_empty()).then(|| icons.get(name, px).cloned()).flatten()
            };
            let mut symbolic = if name.starts_with('/') { vec![name.clone()] } else { super::icons::symbolic_names(&name) };
            symbolic.extend(super::icons::symbolic_names(&id));
            let glyph = self.icons.get_symbolic(&symbolic, px)
                .or_else(|| super::tray_glyphs::glyph(&name, px))
                .or_else(|| super::tray_glyphs::glyph(&id, px))
                .or_else(|| sent.as_deref().filter(|_| super::tray_glyphs::draws_own_shape(&id)).cloned());
            Some(match glyph {
                Some(glyph) => {
                    let icon = tint(&glyph, color);
                    fit(&icon, &icon, out_px)
                }
                None => {
                    let source = sent.map(|icon| (*icon).clone())
                        .or_else(|| named(&mut self.icons, &name))
                        .or_else(|| named(&mut self.icons, &id))?;
                    fit(&symbolic_icon(&source, color), &source, out_px)
                }
            })
        }).collect()
    }

    fn draw_bar(&mut self, width: f32, scale: f32, info: &UiInfo) -> Canvas {
        let hits = self.bar_hits(width as i32, info);
        let items = self.bar_items(info);
        let tray_icons = self.tray_icons((TRAY_ICON * scale).ceil() as u32);
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let mut c = Canvas::new(width, H, scale);
        c.rounded_rect(0.0, 0.0, width, H, 0.0, p.surface_container_lowest);
        let hover_bg = p.secondary_container.with_alpha(0.3);
        let hovered = |hit: &Hit| self.hover.as_ref() == Some(hit);
        let cy = H / 2.0;

        for (rect, hit) in &hits {
            let (x, w) = (rect.loc.x as f32, rect.size.w as f32);
            match hit {
                Hit::LauncherButton => {
                    let open = self.launcher.is_open();
                    if open {
                        c.rounded_rect(x, 0.0, w, H, 0.0, p.on_surface.with_alpha(0.14));
                    } else if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    let color = if hovered(hit) || open { p.primary } else { p.on_surface };
                    c.symbol(Symbol::Start, x + w / 2.0, cy, 18.0, color);
                }
                Hit::Search => {
                    // Flush with the bar: no fill and no outline (outlines are for windows).
                    if hovered(hit) || self.launcher.is_open() {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    c.symbol(Symbol::Search, x + 22.0, cy, 18.0, p.on_surface_variant);
                    if self.launcher.is_open() && !self.launcher.query.is_empty() {
                        let q = Canvas::ellipsize(&fonts, &self.launcher.query, 14.0, Weight::Regular, w - 60.0);
                        let tw = c.text(&fonts, &q, x + 44.0, cy, 14.0, Weight::Regular, Align::Start, p.on_surface);
                        c.rounded_rect(x + 46.0 + tw, cy - 9.0, 1.5, 18.0, 0.0, p.primary);
                    } else {
                        let label = Canvas::ellipsize(&fonts, "Type here to search", 14.0, Weight::Regular, w - 60.0);
                        c.text(&fonts, &label, x + 44.0, cy, 14.0, Weight::Regular, Align::Start, p.on_surface_variant);
                    }
                }
                Hit::TaskView => {
                    if hovered(hit) || self.switcher.is_some() {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    c.symbol(Symbol::TaskView, x + w / 2.0, cy, 20.0, p.on_surface);
                }
                Hit::Task(_) | Hit::Pinned(_) => {
                    let Some(item) = items.iter().find(|i| &i.hit == hit) else {
                        continue;
                    };
                    let running = !item.windows.is_empty();
                    if item.focused {
                        c.rounded_rect(x, 0.0, w, H, 0.0, p.on_surface.with_alpha(if hovered(hit) { 0.18 } else { 0.13 }));
                    } else if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    if running {
                        // Accent underline: full width when focused, inset when merely running.
                        let (ux, uw) = if item.focused { (x, w) } else { (x + 6.0, w - 12.0) };
                        let ucolor = if item.all_minimized { p.outline } else { p.primary };
                        c.rounded_rect(ux, H - 2.5, uw, 2.5, 0.0, ucolor);
                        if item.windows.len() > 1 {
                            // A second, offset edge hints that several windows are grouped.
                            c.rounded_rect(x + w - 3.0, 4.0, 1.5, H - 10.0, 0.0, ucolor);
                        }
                    }
                    let px = (24.0 * scale).round() as u32;
                    let icon_name = self.icon_for_app_id(&item.app_id)
                        .or_else(|| item.app.and_then(|a| self.apps[a].icon.clone()));
                    let icon = icon_name
                        .and_then(|name| self.icons.get(&name, px).cloned())
                        .or_else(|| self.icons.get("application-x-executable", px).cloned());
                    let alpha = if item.all_minimized { 0.55 } else { 1.0 };
                    match icon {
                        Some(icon) => c.image(&icon, x + (w - 24.0) / 2.0, cy - 13.0, 24.0, 24.0, alpha),
                        None => {
                            let letter: String = item.app_id.chars().next().unwrap_or('?').to_uppercase().collect();
                            c.rounded_rect(x + w / 2.0 - 12.0, cy - 13.0, 24.0, 24.0, 6.0, p.tertiary_container);
                            c.text(&fonts, &letter, x + w / 2.0, cy - 1.0, 12.0, Weight::Medium, Align::Center, p.on_tertiary_container);
                        }
                    }
                }
                Hit::Status => {
                    if let Some((level, charging)) = self.battery {
                        // Icon and percentage centred as one group in the slot.
                        let label = format!("{level}%");
                        let (icon, gap) = (22.0, 2.0);
                        let group = icon + gap + Canvas::text_width(&fonts, &label, 11.0, Weight::Regular);
                        let left = (x + (w - group) / 2.0).round();
                        c.symbol(Symbol::Battery(level, charging), left + icon / 2.0, cy, icon, p.on_surface);
                        c.text(&fonts, &label, left + icon + gap, cy, 11.0, Weight::Regular, Align::Start, p.on_surface);
                    }
                }
                Hit::Volume => {
                    if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    let symbol = volume_symbol(self.volume);
                    c.symbol(symbol, x + w / 2.0, cy, 18.0, p.on_surface);
                }
                Hit::Network => {
                    if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    let (symbol, color) = match self.network {
                        NetworkLink::Wifi => (Symbol::Wifi, p.on_surface),
                        NetworkLink::Ethernet => (Symbol::Ethernet, p.on_surface),
                        NetworkLink::None => (Symbol::Wifi, p.on_surface.with_alpha(0.4)),
                    };
                    c.symbol(symbol, x + w / 2.0, cy, 18.0, color);
                }
                Hit::Bluetooth => {
                    if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    c.symbol(Symbol::Bluetooth, x + w / 2.0, cy, 18.0, p.on_surface);
                }
                Hit::Tray(index) => {
                    if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    if let Some(icon) = tray_icons.get(*index).and_then(Option::as_ref) {
                        c.image(icon, x + (w - TRAY_ICON) / 2.0, cy - TRAY_ICON / 2.0, TRAY_ICON, TRAY_ICON, 1.0);
                    }
                }
                Hit::Clock => {
                    if hovered(hit) {
                        c.rounded_rect(x, 0.0, w, H, 0.0, hover_bg);
                    }
                    c.text(&fonts, &self.clock_time(), x + w / 2.0, cy - 8.0, 12.0, Weight::Regular, Align::Center, p.on_surface);
                    c.text(&fonts, &self.clock_date(), x + w / 2.0, cy + 9.0, 12.0, Weight::Regular, Align::Center, p.on_surface);
                }
                _ => {}
            }
        }
        // No top edge: the taskbar has no outline, only windows do.
        c
    }

    pub(super) fn clock_time(&self) -> String {
        self.clock_text.split('|').next().unwrap_or("").to_string()
    }

    pub(super) fn clock_date(&self) -> String {
        self.clock_text.split('|').nth(1).unwrap_or("").to_string()
    }
}
