//! DirectLook (rustyfiles board 2, docs/mockups/files-rustyfiles/files-rustyfiles-2-directlook.png, checklist
//! docs/mockups/checklists/files-rustyfiles.md): Hearth Files' look at a file, as its own program so a heavy video
//! never slows Files. The head: its name, N of M, kind, size (and a picture's or video's size, a video's or song's
//! length); Open with ▾ (its default app, the others in the list), Share, Close. Video and sound play in its own
//! player (ffmpeg draws the frames, ffplay plays the sound): play / pause, the time, the seek bar, the length, volume,
//! speed and full screen. Pictures, text and code (coloured), what's in an archive, and a details card for everything
//! else (icon, name, Kind, Size, Modified, Opens with). ◀ ▶, the arrow keys and the controller's ◀ ▶ go through the
//! folder; Space, Esc and the controller's B close it.
//!   hearth-directlook FILE | --list LISTFILE --at N    (LISTFILE: one path a line, as Files shows them)

use hearth_files::backend::{self, Reply};
use hearth_oss_kit_a::pad::Button as Pad;
use hearth_ui::ui::{boxed, t, tb, Kind};
use hearth_ui::{app, Pal};
use iced::keyboard::{key::Named, Key};
use iced::widget::image::Handle;
use iced::widget::{button, column, container, image, mouse_area, row, scrollable, slider, stack, text, Column, Row, Space};
use iced::{Color, Element, Font, Length, Subscription, Task};
use serde_json::Value;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::time::{Duration, Instant};

/// The speeds the 1× button goes through.
const SPEEDS: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 0.5];
/// Frames a second the player draws.
const FPS: f32 = 30.0;
/// Text and code: no more than this is read (the rest stays in its own app).
const TEXT_MAX: u64 = 512 * 1024;

#[derive(Debug, Clone)]
enum Msg {
    Prev,
    Next,
    Close,
    Loaded(usize, Look),
    Apps(usize, Vec<(String, String)>),
    OpenWith(Option<usize>),
    ToggleApps,
    Share,
    Play,
    Seek(f32),
    SeekDone,
    Volume(f32),
    Speed,
    Full,
    Tick,
    Key(iced::keyboard::Event),
    Pad(Pad),
    Theme,
}

/// What a file looks like in DirectLook.
#[derive(Debug, Clone)]
enum Look {
    Wait,
    Picture(Handle, u32, u32),
    Text(String, bool),
    Media(Media),
    Archive(Vec<(String, bool, u64)>, String),
    Card,
    Failed(String),
}

#[derive(Debug, Clone, Default)]
struct Media {
    /// The file played (a copy out of an archive when it's inside one).
    path: String,
    length: f32,
    w: u32,
    h: u32,
    video: bool,
    sound: bool,
}

/// The player while something plays.
struct Playing {
    video: Option<Child>,
    sound: Option<Child>,
    frames: Option<Receiver<Vec<u8>>>,
    /// Where it started (seconds) and when.
    from: f32,
    started: Instant,
    shown: u64,
    fw: u32,
    fh: u32,
}

impl Drop for Playing {
    fn drop(&mut self) {
        for c in [self.video.as_mut(), self.sound.as_mut()].into_iter().flatten() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

struct App {
    p: Pal,
    files: Vec<String>,
    at: usize,
    look: Look,
    /// The real file on disk (a copy out of an archive when it's inside one).
    real: String,
    size: u64,
    mtime: i64,
    apps: Vec<(String, String)>,
    apps_open: bool,
    // the player
    playing: Option<Playing>,
    pos: f32,
    seeking: bool,
    volume: f32,
    speed: usize,
    frame: Option<Handle>,
    full: bool,
    said: String,
}

fn base(p: &str) -> String {
    p.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string()
}

fn ext(p: &str) -> String {
    let b = base(p);
    b.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// What kind of file it is, from its name: (DirectLook's kind, the words for it).
fn kind(p: &str) -> (&'static str, String) {
    let e = ext(p);
    let up = e.to_uppercase();
    let k: (&'static str, &str) = match e.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => ("picture", "picture"),
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "ts" | "wmv" | "flv" => ("video", "video"),
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "wma" => ("sound", "sound"),
        "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "txz" | "zst" | "bz2" | "tbz2" => ("archive", "archive"),
        "txt" | "md" | "log" | "csv" | "ini" | "conf" | "cfg" | "toml" | "yaml" | "yml" | "json" | "xml" | "nfo" => ("text", "text"),
        "sh" | "bash" | "py" | "rs" | "js" | "ts_" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "go" | "lua" | "qml" | "css" | "html" | "kt" | "rb" | "php" | "sql" => ("code", "code"),
        "ods" | "xlsx" | "xls" => ("card", "Spreadsheet"),
        "odt" | "docx" | "doc" | "rtf" => ("card", "Document"),
        "odp" | "pptx" | "ppt" => ("card", "Presentation"),
        "pdf" => ("card", "PDF document"),
        "iso" | "img" => ("card", "Disc image"),
        "appimage" | "exe" | "msi" => ("card", "Program"),
        "desktop" => ("text", "app shortcut"),
        _ => ("card", "File"),
    };
    let words = match k.0 {
        "picture" | "video" | "sound" | "archive" if !up.is_empty() => format!("{up} {}", k.1),
        "code" if !up.is_empty() => format!("{up} code"),
        _ => k.1.to_string(),
    };
    (k.0, words)
}

fn clock(s: f32) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A file inside an archive: copied out once into the cache, so it can be shown and played.
fn real_file(path: &str) -> Result<String, String> {
    if std::path::Path::new(path).is_file() {
        return Ok(path.to_string());
    }
    let Some((ar, _)) = hearth_files::arc::split(path) else { return Err("That file isn't there any more".into()) };
    let cache = hearth_ui::paths::home().join(".cache/hearth/directlook");
    let _ = std::fs::remove_dir_all(&cache);
    let dest = cache.to_string_lossy().into_owned();
    let r: Reply = futures::executor::block_on(hearth_files::arc::extract(vec![path.to_string()], ar, dest));
    if !r.err.is_empty() {
        return Err(r.err);
    }
    r.value.get("written").and_then(|w| w.get(0)).and_then(|w| w.as_str()).map(|s| s.to_string()).ok_or_else(|| "Couldn't copy it out of the archive".into())
}

/// ffprobe's length, picture size and streams.
fn probe(path: &str) -> Media {
    let mut m = Media { path: path.to_string(), ..Default::default() };
    let out = Command::new("ffprobe").args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams", path]).output();
    let Ok(out) = out else { return m };
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    m.length = v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0);
    for s in v["streams"].as_array().cloned().unwrap_or_default() {
        match s["codec_type"].as_str() {
            // a song's cover is a "video" stream of one picture: not a video
            Some("video") if s["disposition"]["attached_pic"].as_i64() != Some(1) => {
                m.video = true;
                m.w = s["width"].as_u64().unwrap_or(0) as u32;
                m.h = s["height"].as_u64().unwrap_or(0) as u32;
            }
            Some("audio") => m.sound = true,
            _ => {}
        }
    }
    m
}

/// Code coloured: comments, strings and the usual words.
fn colour_line<'a>(p: &Pal, line: &str) -> Row<'a, Msg> {
    const WORDS: [&str; 30] = ["for", "in", "do", "done", "if", "then", "else", "fi", "while", "fn", "let", "mut", "pub", "use", "def", "return", "import", "from", "class", "function", "const", "var", "match", "struct", "impl", "echo", "case", "esac", "true", "false"];
    let green = Color::from_rgb8(0x8f, 0xd1, 0x7a);
    let blue = Color::from_rgb8(0x7a, 0xa8, 0xe8);
    let word = Color::from_rgb8(0xe8, 0x8a, 0x3c);
    let mono = |s: String, c: Color| t(s, 13.0, c).font(Font::MONOSPACE);
    let mut r = Row::new();
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') || trimmed.starts_with("//") || trimmed.starts_with("--") {
        return r.push(mono(line.to_string(), blue));
    }
    // strings, then words
    let mut cur = String::new();
    let mut in_str: Option<char> = None;
    let flush = |r: Row<'a, Msg>, cur: &mut String| -> Row<'a, Msg> {
        if cur.is_empty() {
            return r;
        }
        let mut r = r;
        let mut w = String::new();
        let mut out: Vec<(String, bool)> = vec![];
        for ch in cur.chars() {
            if ch.is_alphanumeric() || ch == '_' {
                w.push(ch);
            } else {
                if !w.is_empty() {
                    out.push((std::mem::take(&mut w), true));
                }
                out.push((ch.to_string(), false));
            }
        }
        if !w.is_empty() {
            out.push((w, true));
        }
        let mut plain = String::new();
        for (s, is_word) in out {
            if is_word && WORDS.contains(&s.as_str()) {
                if !plain.is_empty() {
                    r = r.push(mono(std::mem::take(&mut plain), p.text));
                }
                r = r.push(mono(s, word));
            } else {
                plain.push_str(&s);
            }
        }
        if !plain.is_empty() {
            r = r.push(mono(plain, p.text));
        }
        cur.clear();
        r
    };
    for ch in line.chars() {
        match in_str {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    r = r.push(mono(std::mem::take(&mut cur), green));
                    in_str = None;
                }
            }
            None if ch == '"' || ch == '\'' => {
                r = flush(r, &mut cur);
                cur.push(ch);
                in_str = Some(ch);
            }
            None => cur.push(ch),
        }
    }
    if in_str.is_some() {
        r = r.push(mono(std::mem::take(&mut cur), green));
    }
    flush(r, &mut cur)
}

/// What the file looks like (run on a thread of its own).
fn load(path: &str) -> Look {
    let (k, _) = kind(path);
        let real = match real_file(path) {
            Ok(r) => r,
            Err(e) => return Look::Failed(e),
        };
        match k {
            "picture" => match ::image::ImageReader::open(&real).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string()).and_then(|r| r.decode().map_err(|e| e.to_string())) {
                Ok(img) => {
                    let img = if img.width() > 3840 || img.height() > 2160 { img.thumbnail(3840, 2160) } else { img };
                    let (w, h) = (img.width(), img.height());
                    Look::Picture(Handle::from_rgba(w, h, img.to_rgba8().into_raw()), w, h)
                }
                Err(e) => Look::Failed(format!("Couldn't show this picture: {e}")),
            },
            "text" | "code" => {
                let mut s = String::new();
                let _ = std::fs::File::open(&real).map(|f| f.take(TEXT_MAX).read_to_string(&mut s));
                let code = k == "code" || s.starts_with("#!");
                Look::Text(s, code)
            }
            "video" | "sound" => Look::Media(probe(&real)),
            "archive" => {
                let r = hearth_files::arc::list_sync(&real);
                if !r.err.is_empty() {
                    return Look::Failed(r.err);
                }
                let items = r.value["entries"].as_array().cloned().unwrap_or_default().iter().map(|e| (e["name"].as_str().unwrap_or("").to_string(), e["dir"].as_bool().unwrap_or(false), e["size"].as_u64().unwrap_or(0))).collect();
                Look::Archive(items, r.value["archive"]["kind"].as_str().unwrap_or("Archive").to_string())
            }
            _ => Look::Card,
        }
    
}

impl App {
    fn new() -> (Self, Task<Msg>) {
        let mut files: Vec<String> = vec![];
        let mut at = 0usize;
        if let Some(lf) = app::arg("--list") {
            files = std::fs::read_to_string(&lf).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(|l| l.to_string()).collect();
            let _ = std::fs::remove_file(&lf);
            at = app::arg("--at").and_then(|a| a.parse().ok()).unwrap_or(0);
        } else if let Some(f) = std::env::args().skip(1).find(|a| !a.starts_with("--")) {
            // one file: the rest of its folder to go through, by name
            let dir = std::path::Path::new(&f).parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let mut all: Vec<String> = std::fs::read_dir(&dir)
                .map(|rd| rd.flatten().filter(|e| e.path().is_file() && !e.file_name().to_string_lossy().starts_with('.')).map(|e| e.path().to_string_lossy().into_owned()).collect())
                .unwrap_or_default();
            all.sort_by_key(|a| base(a).to_lowercase());
            at = all.iter().position(|x| *x == f).unwrap_or(0);
            if all.is_empty() {
                all.push(f);
            }
            files = all;
        }
        let a = App {
            p: hearth_ui::theme::load(),
            files,
            at: 0,
            look: Look::Wait,
            real: String::new(),
            size: 0,
            mtime: 0,
            apps: vec![],
            apps_open: false,
            playing: None,
            pos: 0.0,
            seeking: false,
            volume: 0.8,
            speed: 0,
            frame: None,
            full: false,
            said: String::new(),
        };
        let mut a = a;
        let t = a.go(at);
        (a, t)
    }

    fn path(&self) -> String {
        self.files.get(self.at).cloned().unwrap_or_default()
    }

    /// Show the file at `i` (stopping what played).
    fn go(&mut self, i: usize) -> Task<Msg> {
        self.playing = None;
        self.frame = None;
        self.pos = 0.0;
        self.apps.clear();
        self.apps_open = false;
        self.said.clear();
        if self.files.is_empty() {
            self.look = Look::Failed("Nothing to look at".into());
            return Task::none();
        }
        self.real.clear();
        self.at = i.min(self.files.len() - 1);
        self.look = Look::Wait;
        let path = self.path();
        let md = std::fs::metadata(&path).ok();
        self.size = md.as_ref().map(|m| m.len()).unwrap_or(0);
        self.mtime = md.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        let at = self.at;
        let p2 = path.clone();
        // read on a thread of its own: a big picture or an archive never holds up the window
        let (tx, rx) = futures::channel::oneshot::channel::<Look>();
        let _ = std::thread::Builder::new().name("directlook-load".into()).spawn(move || {
            let _ = tx.send(load(&path));
        });
        let loading = Task::perform(async move { rx.await.unwrap_or(Look::Failed("Couldn't read it".into())) }, move |l| Msg::Loaded(at, l));

        // the apps that open it (Open with ▾, Opens with)
        let apps = Task::perform(backend::call(vec!["apps".into(), p2], 20), move |r| {
            let l = r.value.as_array().cloned().or_else(|| r.value["apps"].as_array().cloned()).unwrap_or_default();
            Msg::Apps(at, l.iter().map(|a| (a["name"].as_str().unwrap_or("").to_string(), a["id"].as_str().unwrap_or("").to_string())).filter(|a| !a.0.is_empty()).collect())
        });
        Task::batch([loading, apps])
    }

    /// Start playing from `self.pos`.
    fn play(&mut self) {
        let Look::Media(m) = &self.look else { return };
        let m = m.clone();
        self.playing = None;
        let speed = SPEEDS[self.speed];
        let from = if self.pos >= m.length - 0.2 && m.length > 0.0 { 0.0 } else { self.pos };
        self.pos = from;
        let ss = format!("{from:.2}");
        let (mut fw, mut fh) = (0u32, 0u32);
        let (mut video, mut frames) = (None, None);
        if m.video && m.w > 0 && m.h > 0 {
            fw = m.w.min(1280);
            fh = ((m.h as f32 * fw as f32 / m.w as f32) / 2.0).round() as u32 * 2;
            fw -= fw % 2;
            let vf = format!("fps={FPS},scale={fw}:{fh}");
            if let Ok(mut c) = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-ss", &ss, "-i", &m.path, "-an", "-sn", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                let mut out = c.stdout.take();
                let (tx, rx) = sync_channel::<Vec<u8>>(6);
                let n = (fw * fh * 4) as usize;
                let _ = std::thread::Builder::new().name("directlook-frames".into()).spawn(move || {
                    let Some(out) = out.as_mut() else { return };
                    loop {
                        let mut buf = vec![0u8; n];
                        if out.read_exact(&mut buf).is_err() || tx.send(buf).is_err() {
                            break;
                        }
                    }
                });
                video = Some(c);
                frames = Some(rx);
            }
        }
        let mut sound = None;
        if m.sound {
            let vol = format!("{}", (self.volume * 100.0).round() as i32);
            let mut args: Vec<String> = ["-nodisp", "-autoexit", "-loglevel", "quiet", "-ss", &ss, "-volume", &vol].iter().map(|s| s.to_string()).collect();
            if (speed - 1.0).abs() > 0.01 {
                args.push("-af".into());
                args.push(format!("atempo={speed}"));
            }
            args.push(m.path.clone());
            sound = Command::new("ffplay").args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        if video.is_none() && sound.is_none() {
            self.said = "Couldn't play it here: ffmpeg isn't there. Open it with Hearth Player.".into();
            return;
        }
        self.playing = Some(Playing { video, sound, frames, from, started: Instant::now(), shown: 0, fw, fh });
    }

    fn length(&self) -> f32 {
        match &self.look {
            Look::Media(m) => m.length,
            _ => 0.0,
        }
    }

    fn tick(&mut self) {
        let len = self.length();
        let speed = SPEEDS[self.speed];
        let Some(pl) = self.playing.as_mut() else { return };
        let gone = pl.started.elapsed().as_secs_f32() * speed;
        self.pos = pl.from + gone;
        // the frames due by now (dropping late ones so the picture keeps up with the sound)
        let due = (gone * FPS) as u64;
        if let Some(rx) = &pl.frames {
            let mut last = None;
            while pl.shown < due {
                match rx.try_recv() {
                    Ok(f) => {
                        last = Some(f);
                        pl.shown += 1;
                    }
                    Err(_) => break,
                }
            }
            if let Some(f) = last {
                self.frame = Some(Handle::from_rgba(pl.fw, pl.fh, f));
            }
        }
        if len > 0.0 && self.pos >= len {
            self.pos = len;
            self.playing = None;
        }
    }
}

fn update(a: &mut App, m: Msg) -> Task<Msg> {
    match m {
        Msg::Prev if a.at > 0 => return a.go(a.at - 1),
        Msg::Next if a.at + 1 < a.files.len() => return a.go(a.at + 1),
        Msg::Prev | Msg::Next => {}
        Msg::Close => {
            a.playing = None;
            return iced::exit();
        }
        Msg::Loaded(at, l) if at == a.at => {
            a.look = l;
            if let Look::Media(m) = &a.look {
                a.real = m.path.clone();
            }
            // videos and songs start playing, as the mockup shows (⏸)
            if matches!(a.look, Look::Media(_)) {
                a.play();
            }
        }
        Msg::Loaded(..) => {}
        Msg::Apps(at, l) if at == a.at => a.apps = l,
        Msg::Apps(..) => {}
        Msg::ToggleApps => a.apps_open = !a.apps_open,
        Msg::OpenWith(i) => {
            a.apps_open = false;
            let path = if a.real.is_empty() { a.path() } else { a.real.clone() };
            let id = i.and_then(|i| a.apps.get(i)).map(|x| x.1.clone()).unwrap_or_default();
            a.playing = None;
            let mut args = vec!["open".to_string(), path];
            if !id.is_empty() {
                args.push(id);
            }
            return Task::perform(backend::call(args, 20), |_| Msg::Close);
        }
        Msg::Share => {
            // Share: its path on the clipboard, ready to paste into a chat or a mail (Files' Share does the same)
            let path = a.path();
            a.said = "Copied where it is: paste it to share it".into();
            return iced::clipboard::write(path);
        }
        Msg::Play => {
            if a.playing.is_some() {
                a.tick();
                a.playing = None;
            } else {
                a.play();
            }
        }
        Msg::Seek(v) => {
            a.seeking = true;
            a.pos = v;
        }
        Msg::SeekDone => {
            a.seeking = false;
            if a.playing.is_some() {
                a.play();
            }
        }
        Msg::Volume(v) => {
            a.volume = v;
            if a.playing.is_some() {
                a.tick();
                a.play();
            }
        }
        Msg::Speed => {
            a.speed = (a.speed + 1) % SPEEDS.len();
            if a.playing.is_some() {
                a.tick();
                a.play();
            }
        }
        Msg::Full => {
            a.full = !a.full;
            let mode = if a.full { iced::window::Mode::Fullscreen } else { iced::window::Mode::Windowed };
            return iced::window::latest().and_then(move |id| iced::window::set_mode(id, mode));
        }
        Msg::Tick => {
            if !a.seeking {
                a.tick();
            }
        }
        Msg::Key(ev) => match (if let iced::keyboard::Event::KeyPressed { key, .. } = ev { key } else { Key::Unidentified }) {
            Key::Named(Named::ArrowLeft) => return update(a, Msg::Prev),
            Key::Named(Named::ArrowRight) => return update(a, Msg::Next),
            Key::Named(Named::Escape) | Key::Named(Named::Space) => {
                if a.full {
                    return update(a, Msg::Full);
                }
                return update(a, Msg::Close);
            }
            Key::Character(c) if c.as_str() == "k" || c.as_str() == "p" => return update(a, Msg::Play),
            Key::Character(c) if c.as_str() == "f" => return update(a, Msg::Full),
            _ => {}
        },
        Msg::Pad(b) => match b {
            Pad::Left => return update(a, Msg::Prev),
            Pad::Right => return update(a, Msg::Next),
            Pad::B => return update(a, Msg::Close),
            Pad::A => return update(a, Msg::Play),
            _ => {}
        },
        Msg::Theme => a.p = hearth_ui::theme::load(),
    }
    Task::none()
}

/// A round button with a glyph.
fn round<'a>(p: &Pal, label: &'a str, size: f32, bg: Color, fg: Color, on: Msg) -> Element<'a, Msg> {
    button(container(text(label).size(size * 0.42).color(fg)).center(Length::Fixed(size)))
        .padding(0)
        .on_press(on)
        .style(move |_, _| button::Style { background: Some(bg.into()), border: iced::Border { radius: (size / 2.0).into(), ..Default::default() }, ..Default::default() })
        .into()
}

fn plain<'a>(label: String, fg: Color, on: Msg) -> Element<'a, Msg> {
    button(t(label, 13.0, fg)).padding([4, 6]).on_press(on).style(|_, _| button::Style::default()).into()
}

fn head<'a>(a: &'a App) -> Element<'a, Msg> {
    let p = a.p;
    let path = a.path();
    let (_, words) = kind(&path);
    let mut bits = vec![format!("{} of {}", a.at + 1, a.files.len()), words];
    match &a.look {
        Look::Picture(_, w, h) => bits.push(format!("{w}×{h}")),
        Look::Media(m) => {
            if m.video && m.w > 0 {
                bits.push(format!("{}×{}", m.w, m.h));
            }
            if m.length > 0.0 {
                bits.push(clock(m.length));
            }
        }
        _ => {}
    }
    bits.push(hearth_ui::ui::bytes(a.size as f64));
    let open = a.apps.first().map(|x| format!("Open with {} ▾", x.0)).unwrap_or_else(|| "Open with ▾".into());
    row![
        tb(base(&path), 15.0, p.text).wrapping(text::Wrapping::None),
        t(bits.join(" · "), 14.0, p.muted).wrapping(text::Wrapping::None),
        Space::new().width(Length::Fill),
        hearth_ui::ui::btn(&p, open, Kind::Normal, false, Some(Msg::ToggleApps)),
        hearth_ui::ui::btn(&p, "⇪", Kind::Normal, false, Some(Msg::Share)),
        hearth_ui::ui::btn(&p, "✕", Kind::Normal, false, Some(Msg::Close)),
    ]
    .spacing(12.0)
    .align_y(iced::Center)
    .padding([10, 18])
    .into()
}

fn player<'a>(a: &'a App, m: &'a Media) -> Element<'a, Msg> {
    let p = a.p;
    let playing = a.playing.is_some();
    let picture: Element<'a, Msg> = match (&a.frame, m.video) {
        (Some(f), _) => image(f.clone()).content_fit(iced::ContentFit::Contain).width(Length::Fill).height(Length::Fill).into(),
        (None, _) => container(t(if m.video { "" } else { "♪" }, 96.0, Pal::a(p.text, 0.25))).center(Length::Fill).style(boxed(Pal::mix(p.bg, Color::from_rgb8(0x1f, 0x5a, 0x48), 0.55), 0.0, None)).into(),
    };
    // the big play / pause in the middle, and ◀ ▶ at the sides
    let mid = container(round(&p, if playing { "❚❚" } else { "▶" }, 90.0, p.accent, p.ink, Msg::Play)).center(Length::Fill);
    let sides = row![
        container(round(&p, "◀", 54.0, Pal::a(Color::BLACK, 0.55), Color::WHITE, Msg::Prev)).center_y(Length::Fill).padding([0, 24]),
        Space::new().width(Length::Fill),
        container(round(&p, "▶", 54.0, Pal::a(Color::BLACK, 0.55), Color::WHITE, Msg::Next)).center_y(Length::Fill).padding([0, 24]),
    ];
    let screen = mouse_area(stack![picture, mid, sides].width(Length::Fill).height(Length::Fill)).on_double_click(Msg::Full);
    let len = m.length.max(0.1);
    // volume: 🔊 and five bars, each one a step (the mockup's ▮▮▮▮▯)
    let mut vol = Row::new().spacing(2.0).align_y(iced::Center).push(plain("🔊".into(), p.text, Msg::Volume(if a.volume > 0.0 { 0.0 } else { 0.8 })));
    for i in 0..5 {
        let lit = (i as f32) < (a.volume * 5.0).round();
        let bar = container(Space::new()).width(Length::Fixed(4.0)).height(Length::Fixed(12.0)).style(boxed(if lit { p.text } else { Pal::a(p.text, 0.25) }, 1.0, None));
        vol = vol.push(mouse_area(bar).on_press(Msg::Volume((i + 1) as f32 / 5.0)));
    }
    let bar = row![
        plain(if playing { "❚❚".into() } else { "▶".into() }, p.text, Msg::Play),
        t(clock(a.pos), 13.0, p.text),
        slider(0.0..=len, a.pos.min(len), Msg::Seek).on_release(Msg::SeekDone).step(0.1).width(Length::Fill).style(move |_, _| slider::Style {
            rail: slider::Rail { backgrounds: (p.accent.into(), Pal::mix(p.panel, p.text, 0.18).into()), width: 6.0, border: iced::Border { radius: 3.0.into(), ..Default::default() } },
            handle: slider::Handle { shape: slider::HandleShape::Circle { radius: 0.0 }, background: p.accent.into(), border_width: 0.0, border_color: Color::TRANSPARENT },
        }),
        t(clock(m.length), 13.0, p.text),
        vol,
        plain(format!("{}×", SPEEDS[a.speed]), p.text, Msg::Speed),
        plain("⛶".into(), p.text, Msg::Full),
    ]
    .spacing(14.0)
    .align_y(iced::Center)
    .padding([12, 20]);
    column![screen, bar].into()
}

fn body<'a>(a: &'a App) -> Element<'a, Msg> {
    let p = a.p;
    let side = |inner: Element<'a, Msg>| -> Element<'a, Msg> {
        let prev = container(round(&p, "◀", 54.0, Pal::a(Color::BLACK, 0.55), Color::WHITE, Msg::Prev)).center_y(Length::Fill).padding([0, 24]);
        let next = container(round(&p, "▶", 54.0, Pal::a(Color::BLACK, 0.55), Color::WHITE, Msg::Next)).center_y(Length::Fill).padding([0, 24]);
        stack![inner, row![prev, Space::new().width(Length::Fill), next]].width(Length::Fill).height(Length::Fill).into()
    };
    match &a.look {
        Look::Wait => container(t("…", 20.0, p.muted)).center(Length::Fill).into(),
        Look::Failed(e) => side(container(t(e.clone(), 15.0, p.muted)).center(Length::Fill).into()),
        Look::Media(m) => player(a, m),
        Look::Picture(h, ..) => side(container(image(h.clone()).content_fit(iced::ContentFit::Contain)).center(Length::Fill).padding(16.0).into()),
        Look::Text(s, code) => {
            let mut c = Column::new().spacing(2.0);
            for line in s.lines().take(4000) {
                c = c.push(if *code { colour_line(&p, line).into() } else { Element::from(t(line.to_string(), 13.0, p.text).font(Font::MONOSPACE)) });
            }
            side(container(scrollable(container(c).padding([18, 90]).width(Length::Fill))).height(Length::Fill).into())
        }
        Look::Archive(items, kind_words) => {
            let mut c = Column::new().spacing(4.0).push(t(format!("INSIDE THE {} · {} ITEMS", kind_words.to_uppercase(), items.len()), 12.0, p.muted));
            for (n, d, s) in items {
                c = c.push(container(row![t(n.clone(), 14.0, p.text), Space::new().width(Length::Fill), t(if *d { "folder".into() } else { hearth_ui::ui::bytes(*s as f64) }, 13.0, p.muted)]).padding([8, 14]).style(boxed(p.panel2, p.r(8.0), None)));
            }
            side(container(scrollable(container(c).padding([18, 90]).width(Length::Fill))).height(Length::Fill).into())
        }
        Look::Card => {
            let path = a.path();
            let (_, words) = kind(&path);
            let opens = a.apps.first().map(|x| x.0.clone()).unwrap_or_else(|| "Ask each time".into());
            let kv = |k: &'static str, v: String| row![container(t(k, 14.0, p.muted)).width(Length::Fixed(110.0)), t(v, 14.0, p.text)];
            let card = column![
                container(Space::new()).width(Length::Fixed(64.0)).height(Length::Fixed(64.0)).style(boxed(Color::from_rgb8(0x3b, 0x7d, 0xc4), p.r(12.0), None)),
                tb(base(&path), 16.0, p.text),
                kv("Kind", words),
                kv("Size", hearth_ui::ui::bytes(a.size as f64)),
                kv("Modified", hearth_ui::time::when(a.mtime)),
                kv("Opens with", opens),
            ]
            .spacing(10.0);
            side(container(container(card).padding(24.0).width(Length::Fixed(360.0)).style(boxed(p.panel2, p.r(14.0), Some((p.line, 1.0))))).center(Length::Fill).into())
        }
    }
}

fn view(a: &App) -> Element<'_, Msg> {
    let p = a.p;
    let mut c = Column::new();
    if !a.full {
        c = c.push(head(a)).push(hearth_ui::ui::hline(p.line));
    }
    c = c.push(body(a));
    if !a.said.is_empty() {
        c = c.push(container(t(a.said.clone(), 13.0, p.muted)).padding([6, 18]));
    }
    let base_view: Element<'_, Msg> = container(c).width(Length::Fill).height(Length::Fill).style(boxed(p.bg, 0.0, None)).into();
    if !a.apps_open {
        return base_view;
    }
    // Open with ▾: every app that opens it, its default first
    let mut l = Column::new().spacing(2.0);
    for (i, (n, _)) in a.apps.iter().enumerate() {
        l = l.push(button(t(n.clone(), 14.0, p.text)).width(Length::Fill).padding([8, 12]).on_press(Msg::OpenWith(Some(i))).style(move |_, st| button::Style { background: matches!(st, button::Status::Hovered).then(|| p.hover().into()), ..Default::default() }));
    }
    if a.apps.is_empty() {
        l = l.push(t("Looking for the apps that open it…", 13.0, p.muted));
    }
    let menu = container(l).padding(6.0).width(Length::Fixed(280.0)).style(boxed(p.panel, p.r(10.0), Some((p.line, 1.0))));
    let at = column![Space::new().height(Length::Fixed(52.0)), row![Space::new().width(Length::Fill), menu, Space::new().width(Length::Fixed(120.0))]];
    stack![base_view, mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Msg::ToggleApps), at].into()
}

fn subscription(a: &App) -> Subscription<Msg> {
    let mut s = vec![
        Subscription::run(hearth_ui::theme::watch).map(|_| Msg::Theme),
        Subscription::run(hearth_oss_kit_a::pad::presses).map(Msg::Pad),
        iced::keyboard::listen().map(Msg::Key),
    ];
    if a.playing.is_some() {
        s.push(iced::time::every(Duration::from_millis((1000.0 / FPS) as u64)).map(|_| Msg::Tick));
    }
    Subscription::batch(s)
}

fn main() -> iced::Result {
    if app::handle_cli("hearth-directlook", "DirectLook: Hearth Files' look at a file (its own program).\n  hearth-directlook FILE | --list LISTFILE --at N") {
        return Ok(());
    }
    let w = app::window("hearth-directlook", (1280.0, 800.0), (640.0, 420.0));
    iced::application(App::new, update, view).title(|a: &App| format!("{} · DirectLook", base(&a.path()))).subscription(subscription).theme(|a: &App| app::iced_theme(&a.p)).window(w).default_font(app::INTER).run()
}
