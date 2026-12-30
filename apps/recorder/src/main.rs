use lumen_app::{
    Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Pointer, Weight,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Ready,
    Countdown,
    Waiting,
    Recording,
    Saving,
    Saved,
    Error,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Fps(usize),
    Quality(usize),
    Audio(usize),
    Record,
    Open,
    Folder,
}
#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}
fn controls(w: f32, h: f32) -> Vec<(Hit, Rect)> {
    let mut result = Vec::new();
    for (row, count) in [(0, 3), (1, 2), (2, 3)] {
        let width = (w - 48.0 - 8.0 * (count - 1) as f32) / count as f32;
        for i in 0..count {
            result.push((
                match row {
                    0 => Hit::Fps(i),
                    1 => Hit::Quality(i),
                    _ => Hit::Audio(i),
                },
                Rect {
                    x: 24.0 + i as f32 * (width + 8.0),
                    y: 138.0 + row as f32 * 84.0,
                    w: width,
                    h: 40.0,
                },
            ));
        }
    }
    result.push((
        Hit::Record,
        Rect {
            x: 24.0,
            y: 388.0,
            w: w - 48.0,
            h: 48.0,
        },
    ));
    result.push((
        Hit::Open,
        Rect {
            x: 24.0,
            y: h - 64.0,
            w: (w - 56.0) / 2.0,
            h: 40.0,
        },
    ));
    result.push((
        Hit::Folder,
        Rect {
            x: (w + 8.0) / 2.0,
            y: h - 64.0,
            w: (w - 56.0) / 2.0,
            h: 40.0,
        },
    ));
    result
}
fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("lumen")
}
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}
fn videos_dir() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    if let Ok(text) = fs::read_to_string(config.join("user-dirs.dirs")) {
        for line in text.lines() {
            if let Some(value) = line.trim().strip_prefix("XDG_VIDEOS_DIR=") {
                let value = value
                    .trim()
                    .trim_matches('"')
                    .replace("$HOME", &home().to_string_lossy());
                let path = PathBuf::from(value);
                if path.is_absolute() {
                    return path.join("Recordings");
                }
            }
        }
    }
    home().join("Videos/Recordings")
}
fn request_path() -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStrExt;
    let socket =
        std::env::var_os("WAYLAND_DISPLAY").ok_or("Recorder needs a Lumen Wayland session")?;
    let name = Path::new(&socket).file_name().unwrap_or(&socket);
    let key: String = name.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    Ok(state_dir().join(format!("recorder-request-{key}")))
}
fn publish(value: serde_json::Value) -> Result<(), String> {
    let path = request_path()?;
    fs::create_dir_all(state_dir()).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, value.to_string()).map_err(|e| e.to_string())?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(temp);
        e.to_string()
    })
}
fn status_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".status.json");
    name.into()
}
fn open(path: &Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
struct Recorder {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    fps: usize,
    quality: usize,
    audio: usize,
    phase: Phase,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    focus: Hit,
    since: Instant,
    seconds: f64,
    dropped: u64,
    resolution: String,
    message: String,
    path: Option<PathBuf>,
    token: String,
}
impl Recorder {
    fn new() -> Self {
        Self {
            palette: AppPalette::load(),
            fonts: lumen_app::fonts(),
            fps: 1,
            quality: 0,
            audio: 0,
            phase: Phase::Ready,
            hover: None,
            pressed: None,
            focus: Hit::Record,
            since: Instant::now(),
            seconds: 0.0,
            dropped: 0,
            resolution: String::new(),
            message: "Ready to record your desktop".into(),
            path: None,
            token: String::new(),
        }
    }
    fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Countdown | Phase::Waiting | Phase::Recording | Phase::Saving
        )
    }
    fn enabled(&self, hit: Hit) -> bool {
        match hit {
            Hit::Record => !matches!(self.phase, Phase::Saving | Phase::Waiting),
            Hit::Open => self.phase == Phase::Saved,
            Hit::Folder => true,
            _ => !self.busy(),
        }
    }
    fn text(&self, c: &mut Canvas, text: &str, x: f32, y: f32, size: f32, color: Color) {
        c.text(
            &self.fonts,
            text,
            x,
            y,
            size,
            Weight::Regular,
            Align::Start,
            color,
        );
    }
    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        if !self.enabled(hit) {
            return;
        }
        match hit {
            Hit::Fps(i) => self.fps = i,
            Hit::Quality(i) => self.quality = i,
            Hit::Audio(i) => self.audio = i,
            Hit::Folder => {
                let folder = videos_dir();
                let result = fs::create_dir_all(&folder)
                    .map_err(|e| e.to_string())
                    .and_then(|_| open(&folder));
                if let Err(e) = result {
                    self.message = e;
                }
            }
            Hit::Open => {
                if let Some(path) = &self.path {
                    if let Err(e) = open(path) {
                        self.message = e;
                    }
                }
            }
            Hit::Record => match self.phase {
                Phase::Countdown => {
                    self.phase = Phase::Ready;
                    self.message = "Recording cancelled".into();
                }
                Phase::Waiting | Phase::Recording => {
                    match publish(serde_json::json!({"command":"stop","token":self.token})) {
                        Ok(()) => {
                            self.phase = Phase::Saving;
                            self.message = "Finishing your WebM video…".into();
                        }
                        Err(e) => self.message = e,
                    }
                }
                _ => {
                    ctx.after(Duration::from_millis(250), |app, ctx| app.poll(ctx));
                    self.phase = Phase::Countdown;
                    self.since = Instant::now();
                    self.seconds = 0.0;
                    self.dropped = 0;
                    self.resolution.clear();
                    self.message = "Recording begins in 3 seconds. Switch to your desktop.".into();
                }
            },
        }
        ctx.redraw();
    }
    fn begin(&mut self) {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros();
        self.token = format!("{}-{stamp}", std::process::id());
        let path = videos_dir().join(format!("Recording {stamp}.webm"));
        let result = publish(
            serde_json::json!({"command":"start","path":path,"fps":([30,60,120][self.fps]),"quality":(["high","ultra"][self.quality]),"audio":(["off","desktop","microphone"][self.audio]),"token":self.token,"pid":std::process::id()}),
        );
        match result {
            Ok(()) => {
                self.path = Some(path);
                self.phase = Phase::Waiting;
                self.since = Instant::now();
                self.message = "Starting desktop capture…".into();
            }
            Err(e) => {
                self.phase = Phase::Error;
                self.message = e;
            }
        }
    }
    fn poll(&mut self, ctx: &mut Ctx<Self>) {
        let previous = self.phase;
        if self.phase == Phase::Countdown && self.since.elapsed() >= Duration::from_secs(3) {
            self.begin();
        }
        if matches!(
            self.phase,
            Phase::Waiting | Phase::Recording | Phase::Saving
        ) {
            if let Some(value) = self
                .path
                .as_ref()
                .and_then(|p| fs::read_to_string(status_path(p)).ok())
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            {
                match value["state"].as_str() {
                    Some("recording") => {
                        if self.phase != Phase::Saving {
                            self.phase = Phase::Recording;
                        }
                        self.seconds = value["seconds"].as_f64().unwrap_or(self.seconds);
                        self.dropped = value["dropped"].as_u64().unwrap_or(0);
                        self.resolution = format!(
                            "{} × {}",
                            value["width"].as_u64().unwrap_or(0),
                            value["height"].as_u64().unwrap_or(0)
                        );
                        self.message = "Recording desktop · Ctrl+Shift+R to stop".into();
                    }
                    Some("saving") => {
                        self.phase = Phase::Saving;
                        self.message = "Finishing your WebM video…".into();
                    }
                    Some("saved") => {
                        self.phase = Phase::Saved;
                        self.dropped = value["dropped"].as_u64().unwrap_or(0);
                        self.message = "WebM saved. Your recording is ready to play.".into();
                        ctx.set_title("Recorder".to_string());
                    }
                    Some("error") => {
                        self.phase = Phase::Error;
                        self.message = value["message"]
                            .as_str()
                            .unwrap_or("Recording failed")
                            .into();
                    }
                    _ => {}
                }
            } else if self.phase == Phase::Waiting && self.since.elapsed() > Duration::from_secs(10)
            {
                // Cancel a request that might be consumed after this timeout.
                let _ = publish(serde_json::json!({"command":"stop","token":self.token}));
                self.phase = Phase::Error;
                self.message =
                    "The recorder needs the updated Lumen desktop. Log out and back in.".into();
            }
            if self.phase == Phase::Recording {
                ctx.set_title(format!(
                    "Recording · {}:{:02}",
                    (self.seconds as u64) / 60,
                    (self.seconds as u64) % 60
                ));
            }
        }
        if self.busy() || previous != self.phase {
            ctx.redraw();
        }
        if self.busy() {
            ctx.after(Duration::from_millis(250), |app, ctx| app.poll(ctx));
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        if matches!(
            self.phase,
            Phase::Waiting | Phase::Recording | Phase::Saving
        ) {
            let _ = publish(serde_json::json!({"command":"stop","token":self.token}));
        }
    }
}
impl App for Recorder {
    fn app_id(&self) -> &'static str {
        "lumen-recorder"
    }
    fn title(&self) -> String {
        "Recorder".into()
    }
    fn initial_size(&self) -> (u32, u32) {
        (640, 640)
    }
    fn min_size(&self) -> (u32, u32) {
        (560, 640)
    }
    fn palette_changed(&mut self, palette: AppPalette) {
        self.palette = palette;
    }
    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        c.rounded_rect(0.0, 0.0, ctx.width, ctx.height, 0.0, p.surface);
        c.text(
            &self.fonts,
            "Recorder",
            24.0,
            34.0,
            26.0,
            Weight::Medium,
            Align::Start,
            p.on_surface,
        );
        self.text(
            c,
            "Smooth desktop capture · WebM / VP9",
            24.0,
            66.0,
            14.0,
            p.on_surface_variant,
        );
        for (label, y) in [
            ("Frame rate", 112.0),
            ("Video quality", 196.0),
            ("Audio", 280.0),
        ] {
            self.text(c, label, 24.0, y, 13.0, p.on_surface_variant);
        }
        self.text(
            c,
            "Original display resolution · Mouse pointer included",
            24.0,
            364.0,
            13.0,
            p.on_surface_variant,
        );
        for (hit, r) in controls(ctx.width, ctx.height) {
            let enabled = self.enabled(hit);
            let selected = match hit {
                Hit::Fps(i) => self.fps == i,
                Hit::Quality(i) => self.quality == i,
                Hit::Audio(i) => self.audio == i,
                _ => false,
            };
            let highlighted = selected || self.hover == Some(hit) || hit == Hit::Record;
            let (mut bg, fg) = p.controls().button(enabled, highlighted);
            if enabled && hit == Hit::Record && matches!(self.phase, Phase::Recording | Phase::Waiting) {
                bg = Color::from_u8(0xc4, 0x2b, 0x1c);
            }
            let fg = if enabled && hit == Hit::Record && matches!(self.phase, Phase::Recording | Phase::Waiting) {
                Color::from_u8(255, 255, 255)
            } else { fg };
            c.rounded_rect(r.x, r.y, r.w, r.h, r.h / 2.0, bg);
            if self.focus == hit {
                c.rounded_rect_outline(
                    r.x + 2.0,
                    r.y + 2.0,
                    r.w - 4.0,
                    r.h - 4.0,
                    r.h / 2.0 - 2.0,
                    1.0,
                    p.outline,
                );
            }
            let label = match hit {
                Hit::Fps(i) => ["30 fps", "60 fps", "120 fps"][i],
                Hit::Quality(i) => ["High quality", "Ultra quality"][i],
                Hit::Audio(i) => ["No audio", "Desktop audio", "Microphone"][i],
                Hit::Open => "Play recording",
                Hit::Folder => "Open recordings",
                Hit::Record => match self.phase {
                    Phase::Countdown => "Cancel countdown",
                    Phase::Waiting => "Starting…",
                    Phase::Recording => "Stop recording",
                    Phase::Saving => "Saving…",
                    _ => "Start recording",
                },
            };
            c.text(
                &self.fonts,
                label,
                r.x + r.w / 2.0,
                r.y + r.h / 2.0,
                14.0,
                Weight::Medium,
                Align::Center,
                fg,
            );
        }
        let timer = if self.phase == Phase::Countdown {
            format!(
                "Starting in {}…",
                3u64.saturating_sub(self.since.elapsed().as_secs())
            )
        } else {
            format!(
                "{:02}:{:02}:{:02}",
                (self.seconds as u64) / 3600,
                (self.seconds as u64) / 60 % 60,
                (self.seconds as u64) % 60
            )
        };
        let active = self.phase == Phase::Recording;
        if active {
            c.circle(32.0, 465.0, 5.0, Color::from_u8(0xc4, 0x2b, 0x1c));
        }
        c.text(
            &self.fonts,
            &timer,
            if active { 48.0 } else { 24.0 },
            466.0,
            22.0,
            Weight::Medium,
            Align::Start,
            p.on_surface,
        );
        let detail = if self.resolution.is_empty() {
            "3-second countdown before capture".into()
        } else {
            format!("{} · {} fps", self.resolution, [30, 60, 120][self.fps])
        };
        self.text(c, &detail, 24.0, 498.0, 13.0, p.on_surface_variant);
        // Wrap status by characters to keep errors within the window at all scales.
        let columns = ((ctx.width - 48.0) / 7.3).floor() as usize;
        for (i, line) in wrap(&self.message, columns).iter().take(2).enumerate() {
            self.text(
                c,
                line,
                24.0,
                524.0 + i as f32 * 18.0,
                12.0,
                if self.phase == Phase::Error {
                    p.error
                } else {
                    p.on_surface_variant
                },
            );
        }
        if self.dropped > 0 {
            self.text(
                c,
                &format!(
                    "{} capture frames skipped; try a lower frame rate",
                    self.dropped
                ),
                24.0,
                ctx.height - 83.0,
                12.0,
                p.on_surface_variant,
            );
        }
    }
    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        let hit = |x, y| {
            controls(ctx.width, ctx.height)
                .into_iter()
                .find(|(_, r)| r.contains(x, y))
                .map(|(h, _)| h)
        };
        match event {
            Pointer::Motion { x, y } => self.hover = hit(x, y),
            Pointer::Press {
                x,
                y,
                button: BTN_LEFT,
            } => {
                self.pressed = hit(x, y);
                if let Some(h) = self.pressed {
                    self.focus = h;
                }
            }
            Pointer::Release {
                x,
                y,
                button: BTN_LEFT,
            } => {
                let release = hit(x, y);
                if let Some(h) = self.pressed.take().filter(|h| Some(*h) == release) {
                    self.activate(h, ctx);
                }
            }
            Pointer::Leave => {
                self.hover = None;
                self.pressed = None;
            }
            _ => {}
        }
        ctx.redraw();
    }
    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        match event.keysym {
            Keysym::Tab => {
                let hits: Vec<_> = controls(ctx.width, ctx.height)
                    .into_iter()
                    .map(|(h, _)| h)
                    .filter(|h| self.enabled(*h))
                    .collect();
                let i = hits.iter().position(|h| *h == self.focus).unwrap_or(0);
                self.focus = hits[(i + if ctx.modifiers.shift {
                    hits.len() - 1
                } else {
                    1
                }) % hits.len()];
                ctx.redraw();
            }
            Keysym::Return | Keysym::space => self.activate(self.focus, ctx),
            Keysym::Escape if self.busy() => self.activate(Hit::Record, ctx),
            _ => {}
        }
    }
}
fn wrap(text: &str, columns: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > columns {
            lines.push(word.into());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}
fn main() {
    lumen_app::run(Recorder::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_are_locked_during_recording_but_stop_remains_available() {
        let mut app = Recorder::new();
        app.phase = Phase::Recording;
        assert!(!app.enabled(Hit::Fps(0)));
        assert!(app.enabled(Hit::Record));
        app.phase = Phase::Saving;
        assert!(!app.enabled(Hit::Record));
        app.phase = Phase::Waiting;
        assert!(!app.enabled(Hit::Record));
    }
    #[test]
    fn controls_stay_inside_minimum_window() {
        for (_, r) in controls(560.0, 640.0) {
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= 560.0 && r.y + r.h <= 640.0);
        }
    }
}
