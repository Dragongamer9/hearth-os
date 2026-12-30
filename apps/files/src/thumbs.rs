//! Thumbnail generation: a worker pool fed visible-first, backed by the shared
//! freedesktop thumbnail cache (`~/.cache/thumbnails`).

use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    time::UNIX_EPOCH,
};

use image::{DynamicImage, ImageReader, RgbaImage};
use md5::{Digest, Md5};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tiny_skia::Pixmap;

use crate::kind::{Kind, ext};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Job {
    pub path: PathBuf,
    pub kind: Kind,
    pub mtime: u64,
    pub size: u32,
}

pub struct ThumbResult {
    pub job: Job,
    pub image: Option<Pixmap>,
}

struct Queue {
    jobs: Vec<Job>,
    in_flight: HashSet<Job>,
}

pub struct Thumbnailer {
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

/// Which freedesktop size bucket covers `px`.
pub fn bucket(px: u32) -> (&'static str, u32) {
    match px {
        0..=128 => ("normal", 128),
        129..=256 => ("large", 256),
        257..=512 => ("x-large", 512),
        _ => ("xx-large", 1024),
    }
}

fn uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~!$&'()*+,;=:@".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn cache_path(path: &Path, size: u32) -> PathBuf {
    let digest = Md5::digest(uri(path).as_bytes());
    let name: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let home = std::env::var("HOME").unwrap_or_default();
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(home).join(".cache"));
    base.join("thumbnails").join(bucket(size).0).join(format!("{name}.png"))
}

impl Thumbnailer {
    pub fn new(results: Sender<ThumbResult>) -> Thumbnailer {
        let queue = Arc::new((
            Mutex::new(Queue {
                jobs: Vec::new(),
                in_flight: HashSet::new(),
            }),
            Condvar::new(),
        ));
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 12);
        for i in 0..workers {
            let queue = queue.clone();
            let results = results.clone();
            std::thread::Builder::new()
                .name(format!("thumb-{i}"))
                .spawn(move || worker(queue, results))
                .expect("spawn thumbnail worker");
        }
        Thumbnailer { queue }
    }

    /// Replaces the pending work with `jobs`, in priority order (visible first).
    pub fn request(&self, jobs: Vec<Job>) {
        let (lock, cvar) = &*self.queue;
        let mut q = lock.lock().unwrap();
        q.jobs = jobs.into_iter().filter(|j| !q.in_flight.contains(j)).collect();
        // Workers pop from the end, so reverse to serve the first job first.
        q.jobs.reverse();
        cvar.notify_all();
    }
}

fn worker(queue: Arc<(Mutex<Queue>, Condvar)>, results: Sender<ThumbResult>) {
    // On Linux this applies to the calling thread, and to the video and PDF
    // helpers it starts. Decoding must not compete with the UI for every core.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10); }
    loop {
        let job = {
            let (lock, cvar) = &*queue;
            let mut q = lock.lock().unwrap();
            loop {
                if let Some(job) = q.jobs.pop() {
                    q.in_flight.insert(job.clone());
                    break job;
                }
                q = cvar.wait(q).unwrap();
            }
        };
        let image = load_or_generate(&job);
        {
            let (lock, _) = &*queue;
            lock.lock().unwrap().in_flight.remove(&job);
        }
        if results.send(ThumbResult { job, image }).is_err() {
            return;
        }
    }
}

fn load_or_generate(job: &Job) -> Option<Pixmap> {
    let (_, bucket_px) = bucket(job.size);
    let cache = cache_path(&job.path, job.size);
    if let Some(img) = read_cached(&cache, job.mtime) {
        return to_pixmap(img);
    }
    let img = generate(job, bucket_px)?;
    let img = fit(img, bucket_px);
    write_cached(&cache, &job.path, job.mtime, &img);
    to_pixmap(img)
}

fn read_cached(path: &Path, mtime: u64) -> Option<RgbaImage> {
    let file = std::fs::File::open(path).ok()?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder.read_info().ok()?;
    let fresh = reader
        .info()
        .uncompressed_latin1_text
        .iter()
        .any(|t| t.keyword == "Thumb::MTime" && t.text.trim().parse::<u64>().ok() == Some(mtime));
    if !fresh {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let (w, h) = (info.width, info.height);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return None,
    };
    RgbaImage::from_raw(w, h, rgba)
}

fn write_cached(path: &Path, source: &Path, mtime: u64, img: &RgbaImage) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    // Write to a temp file and rename, as the spec asks, so readers never see half a PNG.
    let tmp = path.with_extension(format!("png.{}.tmp", std::process::id()));
    let Ok(file) = std::fs::File::create(&tmp) else { return };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width(), img.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let _ = enc.add_text_chunk("Thumb::URI".into(), uri(source));
    let _ = enc.add_text_chunk("Thumb::MTime".into(), mtime.to_string());
    let _ = enc.add_text_chunk("Software".into(), "Lumen Files".into());
    let ok = enc
        .write_header()
        .and_then(|mut w| w.write_image_data(img.as_raw()))
        .is_ok();
    if ok {
        let _ = std::fs::rename(&tmp, path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn fit(img: RgbaImage, max: u32) -> RgbaImage {
    if img.width() <= max && img.height() <= max {
        return img;
    }
    DynamicImage::ImageRgba8(img).thumbnail(max, max).to_rgba8()
}

fn to_pixmap(img: RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    // tiny-skia stores premultiplied alpha.
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            px[0] = ((px[0] as u16 * a) / 255) as u8;
            px[1] = ((px[1] as u16 * a) / 255) as u8;
            px[2] = ((px[2] as u16 * a) / 255) as u8;
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

fn generate(job: &Job, px: u32) -> Option<RgbaImage> {
    match job.kind {
        Kind::Image => image_thumb(&job.path, px).or_else(|| ffmpeg_frame(&job.path, px, false)),
        Kind::Svg => svg_thumb(&job.path, px),
        Kind::Video => ffmpeg_frame(&job.path, px, true),
        Kind::Audio => audio_cover(&job.path, px),
        Kind::Pdf => pdf_page(&job.path, px),
        Kind::Ebook | Kind::Comic => zip_cover(&job.path, px),
        Kind::Document | Kind::Spreadsheet | Kind::Presentation => office_preview(&job.path, px),
        Kind::Text | Kind::Code => text_preview(&job.path, px),
        Kind::Font => font_preview(&job.path, px),
        _ => None,
    }
}

fn image_thumb(path: &Path, px: u32) -> Option<RgbaImage> {
    let img = ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    Some(img.thumbnail(px, px).to_rgba8())
}

fn svg_thumb(path: &Path, px: u32) -> Option<RgbaImage> {
    let data = std::fs::read(path).ok()?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    let s = px as f32 / size.width().max(size.height());
    let (w, h) = ((size.width() * s).ceil() as u32, (size.height() * s).ceil() as u32);
    let mut pm = Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    // Un-premultiply back to straight RGBA for the cache.
    let mut data = pm.take();
    for p in data.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255) / a).min(255) as u8;
            }
        }
    }
    RgbaImage::from_raw(w.max(1), h.max(1), data)
}

fn run_capture(cmd: &mut Command) -> Option<Vec<u8>> {
    let out = cmd.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
}

/// A representative frame via ffmpeg's `thumbnail` filter (also handles AVIF/HEIC/JXL).
fn ffmpeg_frame(path: &Path, px: u32, seek: bool) -> Option<RgbaImage> {
    let scale = format!("thumbnail=40,scale='min({px},iw)':-2");
    let attempt = |seek_to: Option<&str>| {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-nostdin"]);
        if let Some(t) = seek_to {
            cmd.args(["-ss", t]);
        }
        cmd.arg("-i").arg(path);
        cmd.args(["-frames:v", "1", "-an", "-vf", &scale, "-f", "image2pipe", "-c:v", "png", "-"]);
        run_capture(&mut cmd)
    };
    let png = if seek { attempt(Some("4")).or_else(|| attempt(None)) } else { attempt(None) }?;
    image::load_from_memory(&png).ok().map(|i| i.to_rgba8())
}

fn audio_cover(path: &Path, px: u32) -> Option<RgbaImage> {
    use lofty::prelude::*;
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    let img = image::load_from_memory(pic.data()).ok()?;
    Some(img.thumbnail(px, px).to_rgba8())
}

fn pdf_page(path: &Path, px: u32) -> Option<RgbaImage> {
    let png = run_capture(
        Command::new("pdftoppm")
            .args(["-png", "-singlefile", "-f", "1", "-l", "1", "-scale-to", &px.to_string()])
            .arg(path)
            .arg("-"),
    )?;
    image::load_from_memory(&png).ok().map(|i| i.to_rgba8())
}

fn zip_entries(path: &Path) -> Option<zip::ZipArchive<std::fs::File>> {
    zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()
}

fn read_entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut f = archive.by_name(name).ok()?;
    let mut buf = Vec::new();
    f.take(64 * 1024 * 1024).read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// EPUB: the image called "cover", else the largest image. CBZ: the first page.
fn zip_cover(path: &Path, px: u32) -> Option<RgbaImage> {
    let mut archive = zip_entries(path)?;
    let mut images: Vec<(String, u64)> = (0..archive.len())
        .filter_map(|i| {
            let f = archive.by_index(i).ok()?;
            let name = f.name().to_string();
            let lower = name.to_lowercase();
            (lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png") || lower.ends_with(".webp"))
                .then_some((name, f.size()))
        })
        .collect();
    let pick = if ext(path) == "cbz" {
        images.sort();
        images.first().map(|(n, _)| n.clone())
    } else {
        images
            .iter()
            .find(|(n, _)| n.to_lowercase().contains("cover"))
            .or_else(|| images.iter().max_by_key(|(_, s)| *s))
            .map(|(n, _)| n.clone())
    }?;
    let data = read_entry(&mut archive, &pick)?;
    Some(image::load_from_memory(&data).ok()?.thumbnail(px, px).to_rgba8())
}

/// OpenDocument and OOXML files carry a ready-made preview image.
fn office_preview(path: &Path, px: u32) -> Option<RgbaImage> {
    let mut archive = zip_entries(path)?;
    let data = read_entry(&mut archive, "Thumbnails/thumbnail.png")
        .or_else(|| read_entry(&mut archive, "docProps/thumbnail.jpeg"))
        .or_else(|| read_entry(&mut archive, "docProps/thumbnail.jpg"))?;
    Some(image::load_from_memory(&data).ok()?.thumbnail(px, px).to_rgba8())
}

static PREVIEW_FONT: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// The first lines of a text file on a small page.
fn text_preview(path: &Path, px: u32) -> Option<RgbaImage> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let mut buf = vec![0u8; 4096];
    let n = std::fs::File::open(path).ok()?.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.contains(&0) {
        return None; // binary
    }
    let text = String::from_utf8_lossy(&buf);
    let w = (px as f32 * 0.78) as u32;
    let h = px;
    let mut img = RgbaImage::from_pixel(w, h, image::Rgba([250, 250, 252, 255]));
    let font = FontRef::try_from_slice(PREVIEW_FONT).ok()?;
    let size = (px as f32 / 22.0).max(5.0);
    let scaled = font.as_scaled(PxScale::from(size));
    let line_h = size * 1.3;
    let pad = size;
    for (i, line) in text.lines().take(((h as f32 - pad * 2.0) / line_h) as usize).enumerate() {
        let mut x = pad;
        let baseline = pad + scaled.ascent() + i as f32 * line_h;
        for ch in line.chars().take(80) {
            let ch = if ch == '\t' { ' ' } else { ch };
            let id = font.glyph_id(ch);
            let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, baseline));
            x += scaled.h_advance(id);
            if x > w as f32 - pad {
                break;
            }
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, c| {
                    let (px_, py_) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if px_ >= 0 && py_ >= 0 && (px_ as u32) < w && (py_ as u32) < h {
                        let p = img.get_pixel_mut(px_ as u32, py_ as u32);
                        let a = c.clamp(0.0, 1.0);
                        for k in 0..3 {
                            p[k] = (p[k] as f32 * (1.0 - a) + 40.0 * a) as u8;
                        }
                    }
                });
            }
        }
    }
    Some(img)
}

/// "Aa" in the font itself.
fn font_preview(path: &Path, px: u32) -> Option<RgbaImage> {
    use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
    let data = std::fs::read(path).ok()?;
    let font = FontVec::try_from_vec(data).ok()?;
    let mut img = RgbaImage::from_pixel(px, px, image::Rgba([250, 250, 252, 255]));
    let size = px as f32 * 0.5;
    let scaled = font.as_scaled(PxScale::from(size));
    let text = "Aa";
    let width: f32 = text.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum();
    let mut x = (px as f32 - width) / 2.0;
    let baseline = (px as f32 + scaled.ascent() + scaled.descent()) / 2.0;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, baseline));
        x += scaled.h_advance(id);
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, c| {
                let (px_, py_) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px_ >= 0 && py_ >= 0 && (px_ as u32) < px && (py_ as u32) < px {
                    let p = img.get_pixel_mut(px_ as u32, py_ as u32);
                    let a = c.clamp(0.0, 1.0);
                    for k in 0..3 {
                        p[k] = (p[k] as f32 * (1.0 - a) + 30.0 * a) as u8;
                    }
                }
            });
        }
    }
    Some(img)
}

pub fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
