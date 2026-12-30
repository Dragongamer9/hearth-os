//! Lumen Music: a simple player for a folder of tracks. Decodes with ffmpeg and
//! plays the PCM through PipeWire, the same path Lumen Videos uses for audio.

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Ctx, Fonts, KeyEvent, Keysym, Pointer, Symbol, Weight};

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "wav", "wma", "aiff", "aif", "ape", "wv"];

const LIST_Y: f32 = 204.0;
const ROW_H: f32 = 40.0;
const SEEK_Y: f32 = 108.0;
const CONTROLS_Y: f32 = 164.0;
const OPEN_X: f32 = 32.0; // from the right edge
const VOLUME_W: f32 = 72.0;
const LIBRARY_POLL: Duration = Duration::from_secs(3);

fn is_audio(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn fmt_time(t: f64) -> String {
    let t = t.max(0.0) as u64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}

/// The XDG music folder from the text of `user-dirs.dirs`, or `~/Music` when it
/// is unset or disabled (the spec's way of disabling one is pointing it at home).
fn music_dir(home: &Path, user_dirs: &str) -> PathBuf {
    let configured = user_dirs.lines().find_map(|line| {
        let value = line.trim().strip_prefix("XDG_MUSIC_DIR=")?.trim().trim_matches('"');
        Some(PathBuf::from(value.replace("$HOME", &home.to_string_lossy())))
    });
    configured.filter(|dir| dir.is_absolute() && dir != home).unwrap_or_else(|| home.join("Music"))
}

/// The library folder for this user, created if it does not exist yet.
fn ensure_library() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let dir = music_dir(&home, &std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default());
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

/// Audio files under `dir`, including album subfolders, skipping hidden entries.
fn scan(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            scan(&path, out);
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

fn sort(files: &mut [PathBuf]) {
    files.sort_by_key(|p| p.to_string_lossy().to_lowercase());
}

fn scan_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    scan(dir, &mut files);
    sort(&mut files);
    files
}

/// The queue for an opened file: the tracks beside it, positioned on it.
fn queue_for(path: &Path) -> (Vec<PathBuf>, usize) {
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_audio(p)).collect()).unwrap_or_default();
    sort(&mut files);
    let index = files.iter().position(|p| p == path).unwrap_or_else(|| {
        files.insert(0, path.to_path_buf());
        0
    });
    (files, index)
}

#[derive(Clone, Default)]
struct Info {
    title: String,
    artist: String,
    duration: f64,
    /// The cover: embedded in the file, or a cover image beside it.
    art: Option<tiny_skia::Pixmap>,
}

const ART_PX: u32 = 192;

/// Decodes the first picture ffmpeg finds in `input` to a square RGBA cover.
fn decode_cover(input: &Path, embedded: bool) -> Option<tiny_skia::Pixmap> {
    let filter = format!("scale={ART_PX}:{ART_PX}:force_original_aspect_ratio=increase:flags=lanczos,crop={ART_PX}:{ART_PX}");
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-nostdin", "-i"]).arg(input);
    if embedded {
        command.args(["-map", "0:v:0"]);
    }
    let out = command
        .args(["-frames:v", "1", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let mut rgba = out.stdout;
    if rgba.len() != (ART_PX * ART_PX * 4) as usize {
        return None;
    }
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u16;
        if a < 255 {
            for c in &mut px[..3] {
                *c = (*c as u16 * a / 255) as u8;
            }
        }
    }
    tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(ART_PX, ART_PX)?)
}

/// The track's artwork: its embedded picture, else cover/folder/front images in its folder.
fn cover_art(path: &Path) -> Option<tiny_skia::Pixmap> {
    if let Some(art) = decode_cover(path, true) {
        return Some(art);
    }
    let dir = path.parent()?;
    let mut images: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            ["cover", "folder", "front", "album", "albumart"].contains(&stem.as_str()) && ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str())
        })
        .collect();
    images.sort();
    images.iter().find_map(|image| decode_cover(image, false))
}

/// Looks a tag up in any letter case; Vorbis tags are often upper case.
fn tag(tags: &serde_json::Value, name: &str) -> Option<String> {
    let (_, value) = tags.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(name))?;
    value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

fn probe(path: &Path) -> Result<Info, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries", "format=duration:format_tags:stream_tags", "-of", "json"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run ffprobe: {e}"))?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "Could not read this file".to_string())?;
    let stream = v["streams"].get(0).ok_or("This file has no audio")?;
    let lookup = |name| tag(&v["format"]["tags"], name).or_else(|| tag(&stream["tags"], name));
    Ok(Info {
        title: lookup("title").unwrap_or_else(|| stem(path)),
        artist: lookup("artist").unwrap_or_default(),
        duration: v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        art: cover_art(path),
    })
}

/// A running decoder and sink. Dropping it silences them immediately.
struct Playback {
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<Child>>>,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for mut child in self.children.lock().unwrap().drain(..) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct Player {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    files: Vec<PathBuf>,
    /// The folder the queue mirrors; `None` once a single file was opened instead.
    library: Option<PathBuf>,
    index: usize,
    info: Option<Info>,
    error: Option<String>,
    playing: bool,
    playback: Option<Playback>,
    /// Bumped whenever playback restarts, so stale background results are dropped.
    generation: u64,
    /// Track position while stopped, or where the current playback began.
    base: f64,
    /// When sound started coming out of the current playback.
    clock: Option<Instant>,
    /// Shared with the audio thread, as volume × 1000.
    volume: Arc<AtomicU32>,
    level: f32,
    muted: bool,
    ticking: bool,
    scroll: f32,
    hover: Option<Hit>,
    scrubbing: Option<f64>,
    dragging_volume: bool,
    autoplay: bool,
    picking: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Open,
    Prev,
    Play,
    Next,
    Mute,
    Seek,
    Volume,
    Row(usize),
}

impl Player {
    fn duration(&self) -> f64 {
        self.info.as_ref().map_or(0.0, |i| i.duration)
    }

    fn position(&self) -> f64 {
        let t = self.base + self.clock.map_or(0.0, |c| c.elapsed().as_secs_f64());
        if self.duration() > 0.0 { t.min(self.duration()) } else { t }
    }

    /// Loads track `index`, starting it when `play` is set.
    fn load(&mut self, index: usize, play: bool, ctx: &mut Ctx<Self>) {
        let Some(path) = self.files.get(index).cloned() else { return };
        self.halt();
        self.index = index;
        self.base = 0.0;
        self.info = None;
        self.error = None;
        self.playing = play;
        self.reveal(ctx.height);
        let generation = self.generation;
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let result = probe(&path);
            let _ = sender.send(Box::new(move |p: &mut Player, ctx: &mut Ctx<Player>| {
                if p.generation != generation {
                    return;
                }
                match result {
                    Ok(info) => {
                        ctx.set_title(format!("{} — Music", info.title));
                        p.info = Some(info);
                        if p.playing {
                            p.start(ctx);
                        }
                    }
                    Err(e) => {
                        p.error = Some(e);
                        p.playing = false;
                    }
                }
                ctx.redraw();
            }));
        });
        ctx.redraw();
    }

    /// Stops any sound and invalidates its pending callbacks.
    fn halt(&mut self) {
        self.generation += 1;
        self.playback = None;
        self.clock = None;
    }

    /// Starts sound from `base`.
    fn start(&mut self, ctx: &mut Ctx<Self>) {
        let Some(path) = self.files.get(self.index).cloned() else { return };
        self.halt();
        match spawn_audio(&path, self.base, self.volume.clone(), ctx, self.generation) {
            Ok(playback) => self.playback = Some(playback),
            Err(e) => {
                self.error = Some(e);
                self.playing = false;
                return;
            }
        }
        if !self.ticking {
            self.ticking = true;
            self.tick(ctx);
        }
    }

    /// Keeps the clock and slider moving while playing, without a 60 Hz redraw.
    fn tick(&mut self, ctx: &mut Ctx<Self>) {
        if !self.playing {
            self.ticking = false;
            return;
        }
        ctx.redraw();
        ctx.after(Duration::from_millis(250), |p: &mut Player, ctx| p.tick(ctx));
    }

    fn toggle(&mut self, ctx: &mut Ctx<Self>) {
        if self.files.is_empty() {
            self.open(ctx);
        } else if self.info.is_none() {
            let index = self.index;
            self.load(index, true, ctx);
        } else if self.playing {
            self.base = self.position();
            self.halt();
            self.playing = false;
        } else {
            self.playing = true;
            self.start(ctx);
        }
        ctx.redraw();
    }

    fn seek(&mut self, t: f64, ctx: &mut Ctx<Self>) {
        if self.info.is_none() {
            return;
        }
        let end = self.duration();
        self.base = if end > 0.0 { t.clamp(0.0, end) } else { t.max(0.0) };
        if self.playing {
            self.start(ctx);
        } else {
            self.halt();
        }
        ctx.redraw();
    }

    fn step(&mut self, delta: i32, ctx: &mut Ctx<Self>) {
        // Back restarts the track unless it has only just begun.
        if delta < 0 && self.position() > 3.0 {
            self.seek(0.0, ctx);
            return;
        }
        let next = self.index as i32 + delta;
        if next >= 0 && (next as usize) < self.files.len() {
            let play = self.playing;
            self.load(next as usize, play, ctx);
        }
    }

    /// The current track played to its end.
    fn finished(&mut self, ctx: &mut Ctx<Self>) {
        if self.index + 1 < self.files.len() {
            self.load(self.index + 1, true, ctx);
        } else {
            self.halt();
            self.playing = false;
            self.base = 0.0;
            ctx.redraw();
        }
    }

    fn set_volume(&mut self, v: f32) {
        self.level = v.clamp(0.0, 1.0);
        self.muted = false;
        self.volume.store((self.level * 1000.0) as u32, Ordering::Relaxed);
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.volume.store(if self.muted { 0 } else { (self.level * 1000.0) as u32 }, Ordering::Relaxed);
    }

    fn open(&mut self, ctx: &mut Ctx<Self>) {
        if self.picking {
            return;
        }
        self.picking = true;
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let picked = pick_file();
            let _ = sender.send(Box::new(move |p: &mut Player, ctx: &mut Ctx<Player>| {
                p.picking = false;
                match picked {
                    Ok(Some(path)) => {
                        let (files, index) = queue_for(&path);
                        p.files = files;
                        p.library = None;
                        p.scroll = 0.0;
                        p.load(index, true, ctx);
                    }
                    Ok(None) => {}
                    Err(e) => p.error = Some(e),
                }
                ctx.redraw();
            }));
        });
    }

    /// Rescans the library off the UI thread; each result queues the next scan.
    fn watch_library(&self, ctx: &Ctx<Self>) {
        let Some(dir) = self.library.clone() else { return };
        let sender = ctx.sender();
        std::thread::spawn(move || {
            std::thread::sleep(LIBRARY_POLL);
            let files = scan_sorted(&dir);
            let _ = sender.send(Box::new(move |p: &mut Player, ctx: &mut Ctx<Player>| {
                if p.library.as_deref() == Some(dir.as_path()) {
                    p.update_library(files, ctx);
                    p.watch_library(ctx);
                }
            }));
        });
    }

    /// Swaps in a fresh scan, staying on the current track if it still exists.
    fn update_library(&mut self, files: Vec<PathBuf>, ctx: &mut Ctx<Self>) {
        if files == self.files {
            return;
        }
        let current = self.files.get(self.index).cloned();
        self.files = files;
        match current {
            // The first songs arrived. Not probed yet: they may still be copying.
            None => self.index = 0,
            Some(path) => {
                if let Some(index) = self.files.iter().position(|f| *f == path) {
                    self.index = index;
                } else if self.files.is_empty() {
                    self.halt();
                    self.playing = false;
                    self.index = 0;
                    self.base = 0.0;
                    self.info = None;
                    self.error = None;
                    ctx.set_title("Music");
                } else {
                    // Its file is gone: carry on with whichever track took its place.
                    let (index, play) = (self.index.min(self.files.len() - 1), self.playing);
                    self.load(index, play, ctx);
                }
            }
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll(ctx.height));
        ctx.redraw();
    }

    fn max_scroll(&self, h: f32) -> f32 {
        (self.files.len() as f32 * ROW_H - (h - LIST_Y)).max(0.0)
    }

    /// Scrolls the current track into view.
    fn reveal(&mut self, h: f32) {
        let top = self.index as f32 * ROW_H;
        let view = h - LIST_Y;
        if top < self.scroll {
            self.scroll = top;
        } else if top + ROW_H > self.scroll + view {
            self.scroll = top + ROW_H - view;
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll(h));
    }

    fn seek_track(w: f32) -> (f32, f32) {
        (24.0, w - 48.0)
    }

    fn volume_track(w: f32) -> (f32, f32) {
        (w - 24.0 - VOLUME_W, VOLUME_W)
    }

    fn hit(&self, x: f32, y: f32, w: f32) -> Option<Hit> {
        if y >= LIST_Y {
            let row = ((y - LIST_Y + self.scroll) / ROW_H) as usize;
            return (row < self.files.len()).then_some(Hit::Row(row));
        }
        let near = |cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
        let mid = w / 2.0;
        let (vx, vw) = Self::volume_track(w);
        if near(w - OPEN_X, 44.0, 18.0) {
            Some(Hit::Open)
        } else if near(mid, CONTROLS_Y, 26.0) {
            Some(Hit::Play)
        } else if near(mid - 54.0, CONTROLS_Y, 18.0) {
            Some(Hit::Prev)
        } else if near(mid + 54.0, CONTROLS_Y, 18.0) {
            Some(Hit::Next)
        } else if near(vx - 20.0, CONTROLS_Y, 16.0) {
            Some(Hit::Mute)
        } else if (y - CONTROLS_Y).abs() < 14.0 && x >= vx - 4.0 && x <= vx + vw + 4.0 {
            Some(Hit::Volume)
        } else if (y - SEEK_Y).abs() < 12.0 && x >= 16.0 && x <= w - 16.0 {
            Some(Hit::Seek)
        } else {
            None
        }
    }

    fn fraction_of(x: f32, (start, width): (f32, f32)) -> f64 {
        (((x - start) / width).clamp(0.0, 1.0)) as f64
    }
}

/// Spawns ffmpeg → pw-cat and a thread pumping samples between them.
fn spawn_audio(path: &Path, start: f64, volume: Arc<AtomicU32>, ctx: &Ctx<Player>, generation: u64) -> Result<Playback, String> {
    let mut decoder = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-ss", &format!("{start:.6}"), "-i"])
        .arg(path)
        .args(["-map", "0:a:0", "-f", "s16le", "-ac", "2", "-ar", "48000", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run ffmpeg: {e}"))?;
    let mut sink = match Command::new("pw-cat")
        .args(["--playback", "--raw", "--format", "s16", "--rate", "48000", "--channels", "2", "--latency", "100ms", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(sink) => sink,
        Err(e) => {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Err(format!("Could not run pw-cat: {e}"));
        }
    };
    let mut pcm = decoder.stdout.take().unwrap();
    let mut speaker = sink.stdin.take().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let children = Arc::new(Mutex::new(vec![decoder, sink]));
    let (stop2, children2, sender) = (stop.clone(), children.clone(), ctx.sender());
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut first = true;
        while !stop2.load(Ordering::Relaxed) {
            let mut n = 0;
            while n < buf.len() {
                match pcm.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => n += count,
                }
            }
            if n < 2 {
                break;
            }
            let v = volume.load(Ordering::Relaxed) as f32 / 1000.0;
            for sample in buf[..n & !1].chunks_exact_mut(2) {
                let x = i16::from_le_bytes([sample[0], sample[1]]) as f32 * v;
                sample.copy_from_slice(&(x.clamp(-32768.0, 32767.0) as i16).to_le_bytes());
            }
            if speaker.write_all(&buf[..n & !1]).is_err() {
                return;
            }
            if first {
                first = false;
                let _ = sender.send(Box::new(move |p: &mut Player, _: &mut Ctx<Player>| {
                    if p.generation == generation {
                        p.clock = Some(Instant::now());
                    }
                }));
            }
        }
        // Closing stdin lets pw-cat drain what it holds, then exit.
        drop(speaker);
        loop {
            if stop2.load(Ordering::Relaxed) {
                return;
            }
            match children2.lock().unwrap().last_mut().map(|sink| sink.try_wait()) {
                Some(Ok(None)) => {}
                None => return,
                Some(_) => break,
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let _ = sender.send(Box::new(move |p: &mut Player, ctx: &mut Ctx<Player>| {
            if p.generation == generation {
                p.finished(ctx);
            }
        }));
    });
    Ok(Playback { stop, children })
}

/// Asks the file chooser for one audio file.
fn pick_file() -> Result<Option<PathBuf>, String> {
    use std::os::unix::ffi::OsStringExt;
    let request = serde_json::json!({"title":"Open music","accept_label":"Open","multiple":false,"directory":false,"folder":[],"filters":[["Music",[[1,"audio/*"]]]],"filter":0});
    let output = Command::new("lumen-picker").arg("--request").arg(request.to_string()).output().map_err(|e| format!("Could not open file chooser: {e}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let Some(bytes) = value["paths"].as_array().and_then(|paths| paths.first()).and_then(|path| path.as_array()) else {
        return Ok(None);
    };
    let bytes: Option<Vec<u8>> = bytes.iter().map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok())).collect();
    Ok(Some(PathBuf::from(std::ffi::OsString::from_vec(bytes.ok_or("Invalid filename")?))))
}

impl App for Player {
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }

    fn app_id(&self) -> &'static str {
        "lumen-music"
    }

    fn title(&self) -> String {
        "Music".into()
    }

    fn initial_size(&self) -> (u32, u32) {
        (460, 560)
    }

    fn min_size(&self) -> (u32, u32) {
        (420, 320)
    }

    fn started(&mut self, ctx: &mut Ctx<Self>) {
        if !self.files.is_empty() {
            let (index, play) = (self.index, self.autoplay);
            self.load(index, play, ctx);
        }
        self.watch_library(ctx);
    }

    fn resized(&mut self, ctx: &mut Ctx<Self>) {
        self.scroll = self.scroll.clamp(0.0, self.max_scroll(ctx.height));
    }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        let f = &self.fonts;
        let (w, h) = (ctx.width, ctx.height);
        let (accent, on_accent) = p.accent_fill();
        c.rounded_rect(0.0, 0.0, w, h, 0.0, p.surface);

        // The queue goes first; the header is painted over rows scrolled under it.
        let first = (self.scroll / ROW_H) as usize;
        for (i, path) in self.files.iter().enumerate().skip(first) {
            let y = LIST_Y + i as f32 * ROW_H - self.scroll;
            if y >= h {
                break;
            }
            let current = i == self.index;
            if current {
                c.rounded_rect(8.0, y + 2.0, w - 16.0, ROW_H - 4.0, 6.0, accent);
            } else if self.hover == Some(Hit::Row(i)) {
                c.rounded_rect(8.0, y + 2.0, w - 16.0, ROW_H - 4.0, 6.0, p.secondary_container.with_alpha(0.3));
            }
            let (ink, soft) = if current { (on_accent, on_accent) } else { (p.on_surface, p.on_surface_variant) };
            let cy = y + ROW_H / 2.0;
            c.text(f, &(i + 1).to_string(), 40.0, cy, 12.0, Weight::Regular, Align::End, soft);
            let name = Canvas::ellipsize(f, &stem(path), 13.0, Weight::Regular, w - 76.0);
            c.text(f, &name, 52.0, cy, 13.0, Weight::Regular, Align::Start, ink);
        }
        if self.files.is_empty() {
            let hint = match self.library.as_deref().and_then(Path::file_name) {
                Some(name) => format!("Songs added to {} show up here", name.to_string_lossy()),
                None => "Open a track to play its folder".into(),
            };
            c.text(f, &hint, w / 2.0, (LIST_Y + h) / 2.0, 13.0, Weight::Regular, Align::Center, p.on_surface_variant);
        }

        c.rounded_rect(0.0, 0.0, w, LIST_Y, 0.0, p.surface);
        c.line(0.0, LIST_Y - 0.5, w, LIST_Y - 0.5, 1.0, p.outline_variant.with_alpha(0.6));

        // Now playing.
        match self.info.as_ref().and_then(|i| i.art.as_ref()) {
            Some(art) => c.image_cover(art, 20.0, 16.0, 64.0, 64.0, 8.0),
            None => {
                // White with a thin outline, like the rest of Lumen.
                c.rounded_rect(20.0, 16.0, 64.0, 64.0, 8.0, p.surface);
                c.rounded_rect_outline(20.0, 16.0, 64.0, 64.0, 8.0, 1.0, p.outline_variant);
                c.symbol(Symbol::Music, 52.0, 48.0, 28.0, p.on_surface_variant);
            }
        }
        let text_w = w - 100.0 - 60.0;
        let (title, artist) = match (&self.info, &self.error) {
            (_, Some(error)) => (self.files.get(self.index).map(|p| stem(p)).unwrap_or_else(|| "Music".into()), error.clone()),
            (Some(info), _) => (info.title.clone(), info.artist.clone()),
            (None, _) if self.files.is_empty() => ("No music yet".into(), String::new()),
            (None, _) => (self.files.get(self.index).map(|p| stem(p)).unwrap_or_default(), String::new()),
        };
        let title = Canvas::ellipsize(f, &title, 16.0, Weight::Medium, text_w);
        c.text(f, &title, 100.0, 38.0, 16.0, Weight::Medium, Align::Start, p.on_surface);
        let artist = Canvas::ellipsize(f, &artist, 13.0, Weight::Regular, text_w);
        c.text(f, &artist, 100.0, 62.0, 13.0, Weight::Regular, Align::Start, if self.error.is_some() { p.error } else { p.on_surface_variant });
        if self.hover == Some(Hit::Open) {
            c.circle(w - OPEN_X, 44.0, 17.0, p.secondary_container.with_alpha(0.3));
        }
        c.symbol(Symbol::Folder, w - OPEN_X, 44.0, 18.0, p.on_surface);

        // Seek bar and times.
        let duration = self.duration();
        let now = self.scrubbing.unwrap_or_else(|| self.position());
        let (sx, sw) = Self::seek_track(w);
        let fraction = if duration > 0.0 { (now / duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
        c.control_slider(sx, SEEK_Y, sw, fraction, p.controls(), duration > 0.0);
        c.text(f, &fmt_time(now), sx, SEEK_Y + 20.0, 11.0, Weight::Regular, Align::Start, p.on_surface_variant);
        c.text(f, &fmt_time(duration), sx + sw, SEEK_Y + 20.0, 11.0, Weight::Regular, Align::End, p.on_surface_variant);

        // Transport and volume.
        let mid = w / 2.0;
        c.circle(mid, CONTROLS_Y, 24.0, if self.hover == Some(Hit::Play) { accent.layer(on_accent, 0.12) } else { accent });
        if self.playing {
            c.rounded_rect(mid - 8.0, CONTROLS_Y - 9.0, 5.5, 18.0, 1.5, on_accent);
            c.rounded_rect(mid + 2.5, CONTROLS_Y - 9.0, 5.5, 18.0, 1.5, on_accent);
        } else {
            c.symbol(Symbol::Play, mid + 1.0, CONTROLS_Y, 26.0, on_accent);
        }
        for (x, hit, symbol) in [(mid - 54.0, Hit::Prev, Symbol::ArrowLeft), (mid + 54.0, Hit::Next, Symbol::ArrowRight)] {
            if self.hover == Some(hit) {
                c.circle(x, CONTROLS_Y, 17.0, p.secondary_container.with_alpha(0.3));
            }
            c.symbol(symbol, x, CONTROLS_Y, 18.0, p.on_surface);
        }
        let (vx, vw) = Self::volume_track(w);
        if self.hover == Some(Hit::Mute) {
            c.circle(vx - 20.0, CONTROLS_Y, 15.0, p.secondary_container.with_alpha(0.3));
        }
        c.symbol(if self.muted { Symbol::VolumeMute } else { Symbol::VolumeLevel(2) }, vx - 20.0, CONTROLS_Y, 18.0, p.on_surface);
        c.control_slider(vx, CONTROLS_Y, vw, if self.muted { 0.0 } else { self.level }, p.controls(), !self.muted);
    }

    fn key(&mut self, e: &KeyEvent, ctx: &mut Ctx<Self>) {
        match e.keysym {
            Keysym::o | Keysym::O if ctx.modifiers.ctrl => self.open(ctx),
            Keysym::space | Keysym::k => self.toggle(ctx),
            Keysym::Right | Keysym::l => {
                let t = self.position() + 5.0;
                self.seek(t, ctx);
            }
            Keysym::Left | Keysym::j => {
                let t = self.position() - 5.0;
                self.seek(t, ctx);
            }
            Keysym::Up => self.set_volume(self.level + 0.05),
            Keysym::Down => self.set_volume(self.level - 0.05),
            Keysym::n => self.step(1, ctx),
            Keysym::p => self.step(-1, ctx),
            Keysym::m => self.toggle_mute(),
            _ => return,
        }
        ctx.redraw();
    }

    fn pointer(&mut self, ev: Pointer, ctx: &mut Ctx<Self>) {
        let w = ctx.width;
        match ev {
            Pointer::Motion { x, y } => {
                if self.scrubbing.is_some() {
                    self.scrubbing = Some(Self::fraction_of(x, Self::seek_track(w)) * self.duration());
                    ctx.redraw();
                }
                if self.dragging_volume {
                    self.set_volume(Self::fraction_of(x, Self::volume_track(w)) as f32);
                    ctx.redraw();
                }
                let hover = self.hit(x, y, w);
                if hover != self.hover {
                    self.hover = hover;
                    ctx.redraw();
                }
            }
            Pointer::Press { x, y, button: BTN_LEFT } => {
                match self.hit(x, y, w) {
                    Some(Hit::Open) => self.open(ctx),
                    Some(Hit::Play) => self.toggle(ctx),
                    Some(Hit::Prev) => self.step(-1, ctx),
                    Some(Hit::Next) => self.step(1, ctx),
                    Some(Hit::Mute) => self.toggle_mute(),
                    Some(Hit::Seek) if self.duration() > 0.0 => {
                        self.scrubbing = Some(Self::fraction_of(x, Self::seek_track(w)) * self.duration());
                    }
                    Some(Hit::Volume) => {
                        self.dragging_volume = true;
                        self.set_volume(Self::fraction_of(x, Self::volume_track(w)) as f32);
                    }
                    Some(Hit::Row(i)) => self.load(i, true, ctx),
                    _ => {}
                }
                ctx.redraw();
            }
            Pointer::Release { .. } => {
                if let Some(t) = self.scrubbing.take() {
                    self.seek(t, ctx);
                }
                self.dragging_volume = false;
                ctx.redraw();
            }
            Pointer::Scroll { y, dy, discrete, .. } => {
                let steps = if discrete != 0 { discrete as f32 } else { dy / 15.0 };
                if y >= LIST_Y {
                    self.scroll = (self.scroll + steps * ROW_H).clamp(0.0, self.max_scroll(ctx.height));
                } else {
                    self.set_volume(self.level - steps * 0.05);
                }
                ctx.redraw();
            }
            Pointer::Leave => {
                self.hover = None;
                ctx.redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    let arg = std::env::args().nth(1).map(|a| PathBuf::from(a.strip_prefix("file://").unwrap_or(&a).to_string()));
    let (files, index, autoplay, library) = match &arg {
        Some(path) if path.is_dir() => (scan_sorted(path), 0, true, Some(path.clone())),
        Some(path) => {
            let (files, index) = queue_for(path);
            (files, index, true, None)
        }
        // Launched from the menu: list the library, wait for a click.
        None => {
            let library = ensure_library();
            (library.as_deref().map(scan_sorted).unwrap_or_default(), 0, false, library)
        }
    };
    lumen_app::run(Player {
        palette: AppPalette::load(),
        fonts: lumen_app::fonts(),
        files,
        library,
        index,
        info: None,
        error: None,
        playing: false,
        playback: None,
        generation: 0,
        base: 0.0,
        clock: None,
        volume: Arc::new(AtomicU32::new(1000)),
        level: 1.0,
        muted: false,
        ticking: false,
        scroll: 0.0,
        hover: None,
        scrubbing: None,
        dragging_volume: false,
        autoplay,
        picking: false,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_dir_follows_user_dirs() {
        let home = Path::new("/home/a");
        let dirs = "# comment\nXDG_MUSIC_DIR=\"$HOME/Tunes\"\n";
        assert_eq!(music_dir(home, dirs), Path::new("/home/a/Tunes"));
        assert_eq!(music_dir(home, "XDG_MUSIC_DIR=\"/mnt/lib\""), Path::new("/mnt/lib"));
    }

    #[test]
    fn music_dir_falls_back_when_unset_or_disabled() {
        let home = Path::new("/home/a");
        assert_eq!(music_dir(home, ""), Path::new("/home/a/Music"));
        assert_eq!(music_dir(home, "XDG_MUSIC_DIR=\"$HOME\""), Path::new("/home/a/Music"));
    }

    #[test]
    fn scan_finds_albums_and_skips_hidden() {
        let root = std::env::temp_dir().join(format!("lumen-music-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["Album", ".hidden"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in ["b.MP3", "Album/a.flac", "._b.mp3", ".hidden/c.ogg", "cover.jpg"] {
            std::fs::write(root.join(file), b"").unwrap();
        }
        let found = scan_sorted(&root);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [root.join("Album/a.flac"), root.join("b.MP3")]);
    }
}
