//! Lumen Photos: an image and PDF viewer with smooth zoom and pan.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Instant,
};

use lumen_app::{Align, App, AppPalette, BTN_LEFT, BTN_RIGHT, Canvas, Ctx, Fonts, KeyEvent, Keysym, Placement, Pointer, Symbol, Weight};
use tiny_skia::Pixmap;

const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "webp", "gif", "bmp", "tif", "tiff", "ico", "tga", "qoi", "hdr", "pnm", "pbm",
    "pgm", "ppm", "dds", "svg", "svgz", "avif", "heic", "heif", "jxl",
];

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default()
}

fn is_pdf(p: &Path) -> bool {
    ext(p) == "pdf"
}

enum Doc {
    /// Opened without a file.
    Empty,
    Loading,
    /// Decoded on a worker thread, waiting to be uploaded.
    Pending(Vec<u8>, u32, u32),
    Failed(String),
    /// Uploaded to the picture layer; we only keep its size.
    Image(u32, u32),
    Pdf {
        pages: usize,
        page: usize,
        /// Page size in points.
        size: (f32, f32),
        /// Size of the uploaded page render and its pixels-per-point.
        rendered: Option<(u32, u32, f32)>,
        rendering: bool,
    },
}

struct Viewer {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    files: Vec<PathBuf>,
    index: usize,
    doc: Doc,
    /// Displayed logical pixels per content pixel (image px or PDF point).
    zoom: f32,
    fit: bool,
    /// Content point shown at the centre of the view.
    center: (f32, f32),
    rotation: u32,
    drag: Option<(f32, f32, (f32, f32))>,
    last_click: Option<Instant>,
    hover: Option<Hit>,
    generation: u64,
    /// Pixel size of the image the app was launched on, for the first window size.
    opened_size: Option<(u32, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Prev,
    Next,
    ZoomIn,
    ZoomOut,
    Fit,
}

const BAR_H: f32 = 52.0;

fn to_pixmap(img: image::RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u16 * a) / 255) as u8;
            }
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

/// Rasterises vectors generously so zooming stays sharp: (scale, width, height).
fn svg_raster(tree: &resvg::usvg::Tree) -> (f32, u32, u32) {
    let size = tree.size();
    let s = (4096.0 / size.width().max(size.height())).clamp(1.0, 8.0);
    (s, (size.width() * s).ceil() as u32, (size.height() * s).ceil() as u32)
}

/// An image's pixel size, without decoding it.
fn image_size(path: &Path) -> Option<(u32, u32)> {
    let e = ext(path);
    if e == "svg" || e == "svgz" {
        let data = std::fs::read(path).ok()?;
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
        let (_, w, h) = svg_raster(&tree);
        return Some((w, h));
    }
    let header = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions();
    if let Ok(size) = header {
        return Some(size);
    }
    // AVIF/HEIC/JXL and friends, as in `load_image`.
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let (w, h) = text.lines().next()?.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// The window that shows an image at 100% with the view's margin, shrunk to
/// fit 90% of the available room when the image is too big for that.
fn window_around(image: (u32, u32), bounds: Option<(u32, u32)>, scale: f32, min: (u32, u32)) -> (u32, u32) {
    const MARGIN: f32 = 32.0;
    let (iw, ih) = (image.0 as f32 / scale, image.1 as f32 / scale);
    let (max_w, max_h) = bounds.map_or((1100.0, 760.0), |(w, h)| (w as f32 * 0.9, h as f32 * 0.9));
    let fit = ((max_w - MARGIN) / iw).min((max_h - BAR_H - MARGIN) / ih).min(1.0);
    (((iw * fit + MARGIN).ceil() as u32).max(min.0), ((ih * fit + BAR_H + MARGIN).ceil() as u32).max(min.1))
}

fn load_image(path: &Path) -> Result<Pixmap, String> {
    let e = ext(path);
    if e == "svg" || e == "svgz" {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).map_err(|e| e.to_string())?;
        let (s, w, h) = svg_raster(&tree);
        let mut pm = Pixmap::new(w, h).ok_or("empty SVG")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
        return Ok(pm);
    }
    match image::ImageReader::open(path).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?.decode() {
        Ok(img) => to_pixmap(img.to_rgba8()).ok_or_else(|| "empty image".into()),
        Err(err) => {
            // AVIF/HEIC/JXL and friends via ffmpeg when available.
            let out = Command::new("ffmpeg")
                .args(["-v", "error", "-nostdin", "-i"])
                .arg(path)
                .args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .map_err(|_| err.to_string())?;
            let img = image::load_from_memory(&out.stdout).map_err(|_| err.to_string())?;
            to_pixmap(img.to_rgba8()).ok_or_else(|| "empty image".into())
        }
    }
}

fn pdf_info(path: &Path) -> Result<(usize, (f32, f32)), String> {
    let out = Command::new("pdfinfo")
        .arg(path)
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "Opening PDFs needs poppler (pdfinfo/pdftoppm)".to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut pages = 1;
    let mut size = (612.0, 792.0);
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("Pages:") {
            pages = v.trim().parse().unwrap_or(1);
        } else if let Some(v) = line.strip_prefix("Page size:") {
            let nums: Vec<f32> = v.split_whitespace().filter_map(|t| t.parse().ok()).collect();
            if nums.len() >= 2 {
                size = (nums[0], nums[1]);
            }
        }
    }
    Ok((pages, size))
}

fn render_pdf_page(path: &Path, page: usize, px_per_pt: f32) -> Result<Pixmap, String> {
    let dpi = (px_per_pt * 72.0).clamp(24.0, 600.0).round() as u32;
    let out = Command::new("pdftoppm")
        .args(["-png", "-singlefile", "-f", &page.to_string(), "-l", &page.to_string(), "-r", &dpi.to_string()])
        .arg(path)
        .arg("-")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&out.stdout).map_err(|e| e.to_string())?;
    to_pixmap(img.to_rgba8()).ok_or_else(|| "empty page".into())
}

impl Viewer {
    fn path(&self) -> Option<&PathBuf> {
        self.files.get(self.index)
    }

    /// Content size, after rotation.
    fn content_size(&self) -> Option<(f32, f32)> {
        let (w, h) = match &self.doc {
            Doc::Image(w, h) => (*w as f32, *h as f32),
            Doc::Pdf { size, .. } => *size,
            _ => return None,
        };
        Some(if self.rotation % 2 == 1 { (h, w) } else { (w, h) })
    }

    fn view_rect(ctx: &Ctx<Self>) -> (f32, f32, f32, f32) {
        (0.0, BAR_H, ctx.width, ctx.height - BAR_H)
    }

    fn fit_zoom(&self, ctx: &Ctx<Self>) -> f32 {
        let (_, _, vw, vh) = Self::view_rect(ctx);
        let Some((cw, ch)) = self.content_size() else { return 1.0 };
        let fit = ((vw - 32.0) / cw).min((vh - 32.0) / ch);
        // Small images aren't blown up beyond 100% when fitting (PDFs are).
        if matches!(self.doc, Doc::Image(..)) { fit.min(1.0 / ctx.scale) } else { fit }
    }

    fn reset_view(&mut self, ctx: &Ctx<Self>) {
        self.fit = true;
        self.zoom = self.fit_zoom(ctx);
        if let Some((w, h)) = self.content_size() {
            self.center = (w / 2.0, h / 2.0);
        }
    }

    fn open(&mut self, index: usize, ctx: &mut Ctx<Self>) {
        self.index = index;
        self.doc = Doc::Loading;
        ctx.place_picture(None);
        self.rotation = 0;
        self.generation += 1;
        let generation = self.generation;
        let Some(path) = self.path().cloned() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ctx.set_title(format!("{name} — Photos"));
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let result: Result<Doc, String> = if is_pdf(&path) {
                pdf_info(&path).map(|(pages, size)| Doc::Pdf {
                    pages,
                    page: 1,
                    size,
                    rendered: None,
                    rendering: false,
                })
            } else {
                // Decoded here; uploaded to the picture layer on the UI thread.
                load_image(&path).map(|pm| {
                    let (w, h) = (pm.width(), pm.height());
                    Doc::Pending(pm.take(), w, h)
                })
            };
            let _ = sender.send(Box::new(move |v: &mut Viewer, ctx: &mut Ctx<Viewer>| {
                if v.generation != generation {
                    return;
                }
                v.doc = match result {
                    Ok(Doc::Pending(data, w, h)) => {
                        ctx.set_picture(data, w, h);
                        Doc::Image(w, h)
                    }
                    Ok(doc) => doc,
                    Err(e) => {
                        ctx.place_picture(None);
                        Doc::Failed(e)
                    }
                };
                v.reset_view(ctx);
                v.ensure_pdf_render(ctx);
                v.sync_picture(ctx);
                ctx.redraw();
            }));
        });
        ctx.redraw();
    }

    /// Re-renders the PDF page when the current zoom needs more (or far fewer) pixels.
    fn ensure_pdf_render(&mut self, ctx: &mut Ctx<Self>) {
        let want = self.zoom * ctx.scale;
        let Some(path) = self.path().cloned() else { return };
        let generation = self.generation;
        let Doc::Pdf { page, rendered, rendering, .. } = &mut self.doc else { return };
        if *rendering {
            return;
        }
        let good = rendered.as_ref().is_some_and(|(_, _, ppp)| *ppp >= want * 0.9 && *ppp <= want * 2.5);
        if good {
            return;
        }
        *rendering = true;
        let page = *page;
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let result = render_pdf_page(&path, page, want);
            let _ = sender.send(Box::new(move |v: &mut Viewer, ctx: &mut Ctx<Viewer>| {
                if v.generation != generation {
                    return;
                }
                if let Doc::Pdf { page: cur, rendered, rendering, .. } = &mut v.doc {
                    *rendering = false;
                    if *cur == page
                        && let Ok(pm) = result
                    {
                        let (w, h) = (pm.width(), pm.height());
                        ctx.set_picture(pm.take(), w, h);
                        *rendered = Some((w, h, want));
                    }
                }
                // The zoom may have changed while we rendered.
                v.ensure_pdf_render(ctx);
                v.sync_picture(ctx);
                ctx.redraw();
            }));
        });
    }

    fn set_page(&mut self, delta: i32, ctx: &mut Ctx<Self>) -> bool {
        let Doc::Pdf { pages, page, rendered, .. } = &mut self.doc else { return false };
        let next = (*page as i32 + delta).clamp(1, *pages as i32) as usize;
        if next == *page {
            return true;
        }
        *page = next;
        *rendered = None;
        self.generation += 1;
        ctx.place_picture(None);
        self.center.1 = 0.0;
        self.reset_view(ctx);
        self.ensure_pdf_render(ctx);
        true
    }

    fn step(&mut self, delta: i32, ctx: &mut Ctx<Self>) {
        if self.set_page(delta, ctx) {
            ctx.redraw();
            return;
        }
        if self.files.len() > 1 {
            let n = self.files.len() as i32;
            let i = (self.index as i32 + delta).rem_euclid(n) as usize;
            self.open(i, ctx);
        }
    }

    /// Zooms by `factor`, keeping the content under (x, y) fixed.
    fn zoom_at(&mut self, factor: f32, x: f32, y: f32, ctx: &mut Ctx<Self>) {
        let (vx, vy, vw, vh) = Self::view_rect(ctx);
        let (cx, cy) = (vx + vw / 2.0, vy + vh / 2.0);
        let before = (self.center.0 + (x - cx) / self.zoom, self.center.1 + (y - cy) / self.zoom);
        let min = self.fit_zoom(ctx).min(0.05);
        self.zoom = (self.zoom * factor).clamp(min, 40.0);
        self.fit = false;
        self.center = (before.0 - (x - cx) / self.zoom, before.1 - (y - cy) / self.zoom);
        self.ensure_pdf_render(ctx);
        self.sync_picture(ctx);
        // The toolbar shows the zoom level.
        ctx.redraw();
    }

    /// Positions the GPU picture layer for the current zoom and pan.
    fn sync_picture(&mut self, ctx: &mut Ctx<Self>) {
        if self.fit {
            self.zoom = self.fit_zoom(ctx);
        }
        let Some((cw, ch)) = self.content_size() else {
            ctx.place_picture(None);
            return;
        };
        // Picture pixels per content unit (1 for images, render ppp for PDFs).
        let ppu = match &self.doc {
            Doc::Image(..) => 1.0,
            Doc::Pdf { rendered: Some((_, _, ppp)), .. } => *ppp,
            _ => {
                ctx.place_picture(None);
                return;
            }
        };
        let (vx, vy, vw, vh) = Self::view_rect(ctx);
        let (cx, cy) = (vx + vw / 2.0, vy + vh / 2.0);
        let x = cx - self.center.0 * self.zoom;
        let y = cy - self.center.1 * self.zoom;
        let (dw, dh) = (cw * self.zoom, ch * self.zoom);
        // Clip to the view and snap to whole logical pixels.
        let x0 = x.max(vx).round();
        let y0 = y.max(vy).round();
        let x1 = (x + dw).min(vx + vw).round();
        let y1 = (y + dh).min(vy + vh).round();
        if x1 <= x0 || y1 <= y0 {
            ctx.place_picture(None);
            return;
        }
        let k = ppu / self.zoom;
        ctx.place_picture(Some(Placement {
            src: (
                ((x0 - x) * k) as f64,
                ((y0 - y) * k) as f64,
                ((x1 - x0) * k) as f64,
                ((y1 - y0) * k) as f64,
            ),
            dst: (x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32),
            rotation: self.rotation,
            below: false,
        }));
    }

    /// Where the buttons start and the status text that fits beside them. The
    /// buttons stay centred while there's room, then slide left; in a narrow
    /// window the status text drops its file count, then the zoom.
    fn layout(&self, w: f32, scale: f32) -> (f32, String) {
        const SPAN: f32 = 5.0 * 40.0 - 4.0;
        let zoom = format!("{}%", (self.zoom * scale * 100.0).round());
        let full = match &self.doc {
            Doc::Pdf { page, pages, .. } => format!("Page {page} of {pages}   ·   {zoom}"),
            _ if self.files.len() > 1 => format!("{} of {}   ·   {zoom}", self.index + 1, self.files.len()),
            _ => zoom.clone(),
        };
        let centred = w / 2.0 - 2.5 * 40.0;
        for text in [full, zoom, String::new()] {
            let tw = Canvas::text_width(&self.fonts, &text, 13.0, Weight::Regular);
            let room = w - 20.0 - if text.is_empty() { 0.0 } else { tw + 16.0 } - SPAN;
            let x = centred.min(room);
            if x >= 12.0 || text.is_empty() {
                return (x.max(12.0), text);
            }
        }
        unreachable!()
    }

    fn toolbar(&self, w: f32, scale: f32) -> Vec<(f32, Hit, Symbol)> {
        let mut x = self.layout(w, scale).0;
        let mut out = Vec::new();
        for (hit, sym) in [
            (Hit::Prev, Symbol::ArrowLeft),
            (Hit::ZoomOut, Symbol::Minimize),
            (Hit::Fit, Symbol::Maximize),
            (Hit::ZoomIn, Symbol::Apps),
            (Hit::Next, Symbol::ArrowRight),
        ] {
            out.push((x, hit, sym));
            x += 40.0;
        }
        out
    }

    fn hit(&self, x: f32, y: f32, w: f32, scale: f32) -> Option<Hit> {
        if y >= BAR_H {
            return None;
        }
        self.toolbar(w, scale)
            .into_iter()
            .find(|(bx, _, _)| x >= *bx && x < bx + 36.0 && (8.0..44.0).contains(&y))
            .map(|(_, h, _)| h)
    }
}

impl App for Viewer {
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn app_id(&self) -> &'static str {
        "lumen-viewer"
    }

    fn title(&self) -> String {
        "Photos".into()
    }

    fn initial_size(&self) -> (u32, u32) {
        (1100, 760)
    }

    fn initial_size_within(&self, bounds: Option<(u32, u32)>, scale: f32) -> (u32, u32) {
        match self.opened_size {
            Some(image) => window_around(image, bounds, scale, self.min_size()),
            None => self.initial_size(),
        }
    }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        if !self.files.is_empty() {
            self.open(self.index, ctx);
        }
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        let f = &self.fonts;
        let (w, h) = (ctx.width, ctx.height);
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);
        let (vx, vy, vw, vh) = Self::view_rect(ctx);
        let (cx, cy) = (vx + vw / 2.0, vy + vh / 2.0);

        match &self.doc {
            Doc::Empty => {
                c.text(f, "Open an image or PDF from Files", cx, cy, 15.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
            Doc::Loading => {
                c.text(f, "Loading…", cx, cy, 15.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
            Doc::Failed(e) => {
                c.text(f, "Couldn't open this file", cx, cy - 12.0, 16.0, Weight::Medium, Align::Center, p.on_surface);
                c.text(f, e, cx, cy + 14.0, 13.0, Weight::Regular, Align::Center, p.on_surface_variant);
            }
            // The picture itself is a GPU layer placed by `sync_picture`.
            _ => {}
        }

        // Toolbar.
        c.rounded_rect(0.0, 0.0, w, BAR_H, 0.0, p.surface_container);
        c.rounded_rect(0.0, 0.0 + BAR_H - 1.0, w, 1.0, 0.0, p.outline_variant);
        let name = self.path().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (start, right) = self.layout(w, ctx.scale);
        let left = Canvas::ellipsize(f, &name, 13.0, Weight::Medium, start - 40.0);
        c.text(f, &left, 20.0, BAR_H / 2.0, 13.0, Weight::Medium, Align::Start, p.on_surface);
        for (x, hit, _) in self.toolbar(w, ctx.scale) {
            if self.hover == Some(hit) {
                c.circle(x + 18.0, BAR_H / 2.0, 18.0, p.secondary_container.with_alpha(0.3));
            }
            toolbar_icon(c, hit, x + 18.0, BAR_H / 2.0, p.on_surface);
        }
        c.text(f, &right, w - 20.0, BAR_H / 2.0, 13.0, Weight::Regular, Align::End, p.on_surface_variant);
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        let (vx, vy, vw, vh) = Self::view_rect(ctx);
        let (cx, cy) = (vx + vw / 2.0, vy + vh / 2.0);
        match e.keysym {
            Keysym::Right | Keysym::space | Keysym::Page_Down => self.step(1, ctx),
            Keysym::Left | Keysym::BackSpace | Keysym::Page_Up => self.step(-1, ctx),
            Keysym::plus | Keysym::equal | Keysym::KP_Add => self.zoom_at(1.25, cx, cy, ctx),
            Keysym::minus | Keysym::KP_Subtract => self.zoom_at(0.8, cx, cy, ctx),
            Keysym::_0 => {
                self.reset_view(ctx);
                self.ensure_pdf_render(ctx);
            }
            Keysym::_1 => {
                let target = 1.0 / ctx.scale;
                self.zoom_at(target / self.zoom, cx, cy, ctx);
            }
            Keysym::r => {
                self.rotation = (self.rotation + 1) % 4;
                self.reset_view(ctx);
            }
            Keysym::Escape | Keysym::q => ctx.close(),
            Keysym::Up => self.center.1 -= 60.0 / self.zoom,
            Keysym::Down => self.center.1 += 60.0 / self.zoom,
            _ => {}
        }
        self.sync_picture(ctx);
        ctx.redraw();
    }

    fn resized(&mut self, ctx: &mut Ctx<Self>) {
        self.sync_picture(ctx);
    }

    fn pointer(&mut self, ev: Pointer, ctx: &mut Ctx<Self>) {
        match ev {
            Pointer::Motion { x, y } => {
                if let Some((sx, sy, start)) = self.drag {
                    self.center = (start.0 - (x - sx) / self.zoom, start.1 - (y - sy) / self.zoom);
                    self.fit = false;
                    // Panning only moves the GPU layer: no redraw.
                    self.sync_picture(ctx);
                }
                let hover = self.hit(x, y, ctx.width, ctx.scale);
                if hover != self.hover {
                    self.hover = hover;
                    ctx.redraw();
                }
            }
            Pointer::Press { x, y, button: BTN_LEFT } => {
                if let Some(hit) = self.hit(x, y, ctx.width, ctx.scale) {
                    let (vx, vy, vw, vh) = Self::view_rect(ctx);
                    let (cx, cy) = (vx + vw / 2.0, vy + vh / 2.0);
                    match hit {
                        Hit::Prev => self.step(-1, ctx),
                        Hit::Next => self.step(1, ctx),
                        Hit::ZoomIn => self.zoom_at(1.25, cx, cy, ctx),
                        Hit::ZoomOut => self.zoom_at(0.8, cx, cy, ctx),
                        Hit::Fit => {
                            self.reset_view(ctx);
                            self.ensure_pdf_render(ctx);
                        }
                    }
                    self.sync_picture(ctx);
                    ctx.redraw();
                    return;
                }
                let now = Instant::now();
                if self.last_click.is_some_and(|t| now.duration_since(t).as_millis() < 400) {
                    // Double click: toggle between fit and 100%.
                    self.last_click = None;
                    if self.fit {
                        let target = 1.0 / ctx.scale;
                        self.zoom_at(target / self.zoom, x, y, ctx);
                    } else {
                        self.reset_view(ctx);
                        self.ensure_pdf_render(ctx);
                        self.sync_picture(ctx);
                    }
                } else {
                    self.last_click = Some(now);
                    self.drag = Some((x, y, self.center));
                }
                ctx.redraw();
            }
            Pointer::Press { button: BTN_RIGHT, .. } => {}
            Pointer::Release { .. } => {
                self.drag = None;
                self.ensure_pdf_render(ctx);
            }
            Pointer::Scroll { x, y, dy, discrete, .. } => {
                let pdf = matches!(self.doc, Doc::Pdf { .. });
                if pdf && !ctx.modifiers.ctrl {
                    // Scroll the page; past the ends, turn the page.
                    let before = self.center.1;
                    self.center.1 += dy / self.zoom;
                    if let Some((_, ch)) = self.content_size() {
                        let (_, _, _, vh) = Self::view_rect(ctx);
                        let half = vh / 2.0 / self.zoom;
                        let (lo, hi) = (half.min(ch / 2.0), (ch - half).max(ch / 2.0));
                        self.center.1 = self.center.1.clamp(lo, hi);
                        if self.center.1 == before && dy.abs() > 0.0 {
                            self.step(if dy > 0.0 { 1 } else { -1 }, ctx);
                        }
                    }
                    self.sync_picture(ctx);
                    return;
                }
                let notches = if discrete != 0 { discrete as f32 } else { dy / 15.0 };
                if notches != 0.0 {
                    self.zoom_at(1.15f32.powf(-notches), x, y, ctx);
                }
            }
            _ => {}
        }
    }
}

/// Draws a toolbar icon. Every icon shares one stroke width rounded to whole
/// device pixels, and straight strokes sit on the pixel grid, so none of
/// them reads thinner or blurrier than the others at fractional scales.
fn toolbar_icon(c: &mut Canvas, hit: Hit, cx: f32, cy: f32, color: lumen_app::Color) {
    use tiny_skia::PathBuilder;
    let s = c.scale;
    let px = (1.75 * s).round().max(1.0);
    let w = px / s;
    // Centre a stroke of width `w` on the pixel grid.
    let snap = |v: f32| ((v * s - px / 2.0).round() + px / 2.0) / s;
    let (cx, cy) = (snap(cx), snap(cy));
    let r = 6.0; // half-extent of every glyph
    let seg = |c: &mut Canvas, pts: &[(f32, f32)]| {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            pb.line_to(x, y);
        }
        if let Some(path) = pb.finish() {
            c.stroke_path(&path, w, color);
        }
    };
    match hit {
        Hit::Prev | Hit::Next => {
            let d = if hit == Hit::Prev { -1.0 } else { 1.0 };
            let tip = cx + d * r;
            seg(c, &[(cx - d * r, cy), (tip, cy)]);
            seg(c, &[(tip - d * 5.0, cy - 5.0), (tip, cy), (tip - d * 5.0, cy + 5.0)]);
        }
        Hit::ZoomOut => seg(c, &[(cx - r, cy), (cx + r, cy)]),
        Hit::ZoomIn => {
            seg(c, &[(cx - r, cy), (cx + r, cy)]);
            seg(c, &[(cx, cy - r), (cx, cy + r)]);
        }
        Hit::Fit => {
            let (x0, y0) = (snap(cx - r + 1.0), snap(cy - r + 1.0));
            let (x1, y1) = (snap(cx + r - 1.0), snap(cy + r - 1.0));
            if let Some(path) = lumen_app::canvas::rounded_rect_path(x0, y0, x1 - x0, y1 - y0, 1.75) {
                c.stroke_path(&path, w, color);
            }
        }
    }
}

fn main() {
    let arg = std::env::args().nth(1).map(|a| PathBuf::from(a.strip_prefix("file://").unwrap_or(&a).to_string()));
    let (files, index) = match &arg {
        Some(path) if is_pdf(path) => (vec![path.clone()], 0),
        Some(path) => {
            // Browse the other images in the same folder.
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                .map(|r| r.flatten().map(|e| e.path()).filter(|p| IMAGE_EXTS.contains(&ext(p).as_str())).collect())
                .unwrap_or_default();
            files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
            let index = files.iter().position(|p| p == path).unwrap_or_else(|| {
                files.insert(0, path.clone());
                0
            });
            (files, index)
        }
        None => (Vec::new(), 0),
    };
    let opened_size = files.get(index).filter(|p| !is_pdf(p)).and_then(|p| image_size(p));
    lumen_app::run(Viewer {
        opened_size,
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        doc: if files.is_empty() { Doc::Empty } else { Doc::Loading },
        files,
        index,
        zoom: 1.0,
        fit: true,
        center: (0.0, 0.0),
        rotation: 0,
        drag: None,
        last_click: None,
        hover: None,
        generation: 0,
    });
}
