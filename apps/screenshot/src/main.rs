use std::{
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use lumen_app::{Align, App, AppPalette, BTN_LEFT, Canvas, Color, Ctx, Fonts, KeyEvent, Keysym, Placement, Pointer, Symbol, Weight};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Area,
    Window,
    Screen,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Area, Self::Window, Self::Screen];

    fn label(self) -> &'static str {
        match self { Self::Area => "Area", Self::Window => "Window", Self::Screen => "Screen" }
    }

    fn protocol(self) -> &'static str {
        match self { Self::Area => "selection", Self::Window => "window", Self::Screen => "full" }
    }

    fn instruction(self) -> &'static str {
        match self {
            Self::Area => "Draw an area, adjust the crop, then press Enter to save.",
            Self::Window => "Select a window, then press Enter to save.",
            Self::Screen => "Capture the display containing your pointer.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit { Mode(Mode), Capture, OpenImage, OpenFolder }

#[derive(Clone, Copy, Debug)]
struct Rect { x: f32, y: f32, w: f32, h: f32 }

impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

fn controls(width: f32, height: f32) -> Vec<(Hit, Rect)> {
    let card_w = (width - 72.0) / 3.0;
    let mut items: Vec<_> = Mode::ALL.into_iter().enumerate().map(|(i, mode)| {
        (Hit::Mode(mode), Rect { x: 24.0 + i as f32 * (card_w + 12.0), y: 92.0, w: card_w, h: 92.0 })
    }).collect();
    items.extend([
        (Hit::Capture, Rect { x: 24.0, y: 252.0, w: width - 48.0, h: 44.0 }),
        (Hit::OpenImage, Rect { x: 24.0, y: height - 76.0, w: (width - 60.0) / 2.0, h: 40.0 }),
        (Hit::OpenFolder, Rect { x: (width + 12.0) / 2.0, y: height - 76.0, w: (width - 60.0) / 2.0, h: 40.0 }),
    ]);
    items
}

fn preview_rect(width: f32, height: f32) -> Rect {
    Rect { x: 24.0, y: 392.0, w: width - 48.0, h: (height - 548.0).max(1.0) }
}

fn fit_image(bounds: Rect, width: u32, height: u32) -> Rect {
    let scale = (bounds.w / width.max(1) as f32).min(bounds.h / height.max(1) as f32).min(1.0);
    let w = (width as f32 * scale).floor().max(1.0);
    let h = (height as f32 * scale).floor().max(1.0);
    Rect { x: (bounds.x + (bounds.w - w) / 2.0).floor(), y: (bounds.y + (bounds.h - h) / 2.0).floor(), w, h }
}

#[derive(Debug)]
struct Input {
    mode: Mode,
    focus: Hit,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    keyboard_focus: bool,
    busy: bool,
    saved: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self { mode: Mode::Area, focus: Hit::Mode(Mode::Area), hover: None, pressed: None, keyboard_focus: true, busy: false, saved: false }
    }
}

impl Input {
    fn enabled(&self, hit: Hit) -> bool {
        !self.busy && match hit { Hit::OpenImage | Hit::OpenFolder => self.saved, _ => true }
    }

    fn hit(&self, x: f32, y: f32, width: f32, height: f32) -> Option<Hit> {
        controls(width, height).into_iter().find(|(hit, r)| self.enabled(*hit) && r.contains(x, y)).map(|(hit, _)| hit)
    }

    fn pointer(&mut self, event: Pointer, width: f32, height: f32) -> Option<Hit> {
        match event {
            Pointer::Motion { x, y } => self.hover = self.hit(x, y, width, height),
            Pointer::Press { x, y, button: BTN_LEFT } => {
                self.pressed = self.hit(x, y, width, height);
                self.hover = self.pressed;
                self.keyboard_focus = false;
                if let Some(hit) = self.pressed { self.focus = hit; }
            }
            Pointer::Release { x, y, button: BTN_LEFT } => {
                self.hover = self.hit(x, y, width, height);
                return self.pressed.take().filter(|hit| Some(*hit) == self.hover);
            }
            Pointer::Leave => { self.hover = None; self.pressed = None; }
            _ => {}
        }
        None
    }

    fn key(&mut self, key: Keysym, shift: bool) -> Option<Hit> {
        self.pressed = None;
        self.keyboard_focus = true;
        if self.busy { return None; }
        match key {
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let mut order = vec![Hit::Mode(self.mode), Hit::Capture];
                if self.saved { order.extend([Hit::OpenImage, Hit::OpenFolder]); }
                let current = order.iter().position(|hit| *hit == self.focus).unwrap_or(0);
                let step = if shift || key == Keysym::ISO_Left_Tab { order.len() - 1 } else { 1 };
                self.focus = order[(current + step) % order.len()];
            }
            Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down if matches!(self.focus, Hit::Mode(_)) => {
                let current = Mode::ALL.iter().position(|mode| *mode == self.mode).unwrap_or(0);
                let step = if matches!(key, Keysym::Left | Keysym::Up) { 2 } else { 1 };
                self.mode = Mode::ALL[(current + step) % 3];
                self.focus = Hit::Mode(self.mode);
            }
            Keysym::space | Keysym::Return | Keysym::KP_Enter if self.enabled(self.focus) => return Some(self.focus),
            _ => {}
        }
        None
    }

    fn set_busy(&mut self, busy: bool) {
        self.busy = busy;
        self.pressed = None;
        self.hover = None;
        self.focus = Hit::Capture;
    }
}

struct Pending { path: PathBuf, started: Instant, selecting: bool }

enum Preview { Loading, Ready(u32, u32), Failed }
struct Saved { path: PathBuf, preview: Preview }

struct Screenshot {
    palette: AppPalette,
    fonts: Arc<Fonts>,
    input: Input,
    status: String,
    error: bool,
    pending: Option<Pending>,
    saved: Option<Saved>,
}

fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"))
        .join("lumen")
}

fn screenshot_path() -> PathBuf {
    let pictures = std::env::var_os("XDG_PICTURES_DIR").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures")
    });
    pictures.join("Screenshots").join(format!("Screenshot-{}.png", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()))
}

fn request_path() -> Result<PathBuf, String> {
    let socket = std::env::var_os("WAYLAND_DISPLAY").ok_or("No Wayland display is available")?;
    let name = Path::new(&socket).file_name().unwrap_or(&socket);
    let key: String = name.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    Ok(state_dir().join(format!("screenshot-request-{key}")))
}

fn status_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".status");
    PathBuf::from(name)
}

fn request_text(path: &Path, mode: Mode) -> Result<String, String> {
    let path = path.to_str().ok_or("The screenshot folder must have a UTF-8 path")?;
    if !Path::new(path).is_absolute() || path.contains(['\n', '\r']) {
        return Err("The screenshot folder must be an absolute path without line breaks".into());
    }
    Ok(format!("{path}\n{}\n", mode.protocol()))
}

#[derive(Debug, PartialEq)]
enum Response { Waiting, Selecting, Saved, Cancelled, Error(String) }

fn response(text: &str, elapsed: Duration, selecting: bool) -> Response {
    match text.lines().next() {
        Some("saved") => Response::Saved,
        Some("cancelled") => Response::Cancelled,
        Some("error") => Response::Error(text.lines().nth(1).filter(|line| !line.trim().is_empty()).unwrap_or("Unknown screenshot service error").into()),
        Some("selecting") => Response::Selecting,
        // Once acknowledged, drawing and reviewing have no arbitrary time limit.
        _ if !selecting && elapsed >= Duration::from_secs(10) => Response::Error("No response from Lumen’s screenshot service. Try Capture again.".into()),
        _ => Response::Waiting,
    }
}

fn native_command(executable: &Path, hit: Hit, path: &Path) -> Result<Command, String> {
    let (name, target) = match hit {
        Hit::OpenImage => ("lumen-viewer", path),
        Hit::OpenFolder => ("lumen-files", path.parent().ok_or("The image has no folder")?),
        _ => return Err("Not an open action".into()),
    };
    let sibling = executable.parent().ok_or("Cannot locate native apps")?.join(name);
    let mut command = Command::new(sibling);
    command.arg(target).stdin(Stdio::null());
    Ok(command)
}

/// Mode icons use the same canvas primitives as the rest of the native UI.
fn mode_icon(c: &mut Canvas, mode: Mode, x: f32, y: f32, color: Color) {
    match mode {
        Mode::Area => {
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                c.line(x + sx * 15.0, y + sy * 5.0, x + sx * 15.0, y + sy * 12.0, 2.0, color);
                c.line(x + sx * 15.0, y + sy * 12.0, x + sx * 7.0, y + sy * 12.0, 2.0, color);
            }
            c.line(x - 4.0, y, x + 4.0, y, 1.5, color);
            c.line(x, y - 4.0, x, y + 4.0, 1.5, color);
        }
        Mode::Window => {
            c.rounded_rect_outline(x - 16.0, y - 13.0, 32.0, 26.0, 4.0, 2.0, color);
            c.line(x - 15.0, y - 5.0, x + 15.0, y - 5.0, 2.0, color);
            c.circle(x - 10.0, y - 9.0, 1.2, color);
            c.circle(x - 5.0, y - 9.0, 1.2, color);
        }
        Mode::Screen => {
            c.rounded_rect_outline(x - 17.0, y - 13.0, 34.0, 23.0, 3.0, 2.0, color);
            c.line(x, y + 10.0, x, y + 16.0, 2.0, color);
            c.line(x - 8.0, y + 16.0, x + 8.0, y + 16.0, 2.0, color);
        }
    }
}

impl Screenshot {
    fn activate(&mut self, hit: Hit, ctx: &mut Ctx<Self>) {
        if !self.input.enabled(hit) { return; }
        match hit {
            Hit::Mode(mode) => { self.input.mode = mode; self.input.focus = hit; }
            Hit::Capture => self.capture(ctx),
            Hit::OpenImage | Hit::OpenFolder => {
                let Some(saved) = &self.saved else { return; };
                let result = std::env::current_exe().map_err(|e| e.to_string())
                    .and_then(|exe| native_command(&exe, hit, &saved.path))
                    .and_then(|mut command| command.spawn().map_err(|e| e.to_string()));
                match result {
                    Ok(mut child) => {
                        // Reap the child without blocking the UI while the native app runs.
                        std::thread::spawn(move || { let _ = child.wait(); });
                        self.error = false;
                        self.status = if hit == Hit::OpenImage { "Opened in Photos" } else { "Opened in Files" }.into();
                    }
                    Err(err) => {
                        self.error = true;
                        self.status = format!("Could not open {}: {err}", if hit == Hit::OpenImage { "Photos" } else { "Files" });
                    }
                }
            }
        }
    }

    fn capture(&mut self, ctx: &mut Ctx<Self>) {
        if self.pending.is_some() { return; }
        let path = screenshot_path();
        let result = (|| -> Result<(), String> {
            let text = request_text(&path, self.input.mode)?;
            let request = request_path()?;
            fs::create_dir_all(state_dir()).map_err(|e| e.to_string())?;
            fs::create_dir_all(path.parent().ok_or("Invalid screenshot directory")?).map_err(|e| e.to_string())?;
            // Publish complete requests atomically; preserve the compositor protocol.
            let temp = request.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&temp, text).map_err(|e| e.to_string())?;
            if let Err(err) = fs::rename(&temp, &request) {
                let _ = fs::remove_file(temp);
                return Err(err.to_string());
            }
            Ok(())
        })();
        self.error = false;
        match result {
            Ok(()) => {
                self.status = "Starting capture…".into();
                self.pending = Some(Pending { path, started: Instant::now(), selecting: false });
                self.input.set_busy(true);
                ctx.after(Duration::from_millis(200), |app, ctx| app.poll_capture(ctx));
            }
            Err(err) => { self.status = format!("Capture failed: {err}"); self.error = true; }
        }
    }

    fn poll_capture(&mut self, ctx: &mut Ctx<Self>) {
        let Some(pending) = &mut self.pending else { return; };
        let status_file = status_path(&pending.path);
        let status = fs::read_to_string(&status_file).unwrap_or_default();
        let result = response(&status, pending.started.elapsed(), pending.selecting);
        match result {
            Response::Waiting | Response::Selecting => {
                if result == Response::Selecting {
                    pending.selecting = true;
                    self.status = match self.input.mode {
                        Mode::Area => "Draw or adjust the crop, then press Enter to save. Cancel with Esc or the overlay’s Cancel button.",
                        _ => "Select a window, then press Enter to save. Press Esc or click Cancel to cancel.",
                    }.into();
                }
                ctx.redraw();
                ctx.after(Duration::from_millis(200), |app, ctx| app.poll_capture(ctx));
                return;
            }
            Response::Saved => {
                let path = pending.path.clone();
                if path.is_file() {
                    self.status = "Screenshot saved".into();
                    self.load_preview(path, ctx);
                } else {
                    self.status = "The service reported success, but the saved image is missing. Try again.".into();
                    self.error = true;
                }
            }
            Response::Cancelled => self.status = "Capture cancelled. Choose a mode and try again.".into(),
            Response::Error(err) => { self.status = format!("Capture failed: {err}"); self.error = true; }
        }
        let _ = fs::remove_file(status_file);
        self.pending = None;
        self.input.set_busy(false);
        ctx.redraw();
    }

    fn load_preview(&mut self, path: PathBuf, ctx: &mut Ctx<Self>) {
        self.input.saved = true;
        self.saved = Some(Saved { path: path.clone(), preview: Preview::Loading });
        ctx.place_picture(None);
        let sender = ctx.sender();
        std::thread::spawn(move || {
            let result = tiny_skia::Pixmap::load_png(&path);
            let _ = sender.send(Box::new(move |app: &mut Self, ctx: &mut Ctx<Self>| {
                let Some(saved) = &mut app.saved else { return; };
                if saved.path != path { return; }
                saved.preview = match result {
                    Ok(pixmap) => {
                        let (w, h) = (pixmap.width(), pixmap.height());
                        ctx.set_picture(pixmap.take(), w, h);
                        Preview::Ready(w, h)
                    }
                    Err(_) => Preview::Failed,
                };
                app.sync_preview(ctx);
                ctx.redraw();
            }));
        });
    }

    fn sync_preview(&self, ctx: &mut Ctx<Self>) {
        let Some(Saved { preview: Preview::Ready(w, h), .. }) = &self.saved else {
            ctx.place_picture(None);
            return;
        };
        let r = fit_image(preview_rect(ctx.width, ctx.height), *w, *h);
        ctx.place_picture(Some(Placement {
            src: (0.0, 0.0, *w as f64, *h as f64),
            dst: (r.x as i32, r.y as i32, r.w as i32, r.h as i32),
            rotation: 0,
            below: false,
        }));
    }

    fn text(&self, c: &mut Canvas, text: &str, x: f32, y: f32, width: f32, size: f32, color: Color) {
        let text = Canvas::ellipsize(&self.fonts, text, size, Weight::Regular, width);
        c.text(&self.fonts, &text, x, y, size, Weight::Regular, Align::Start, color);
    }

    fn status_lines(&self, width: f32) -> (String, String) {
        let mut first = String::new();
        let mut rest = String::new();
        for word in self.status.split_whitespace() {
            let candidate = if first.is_empty() { word.into() } else { format!("{first} {word}") };
            if rest.is_empty() && Canvas::text_width(&self.fonts, &candidate, 13.0, Weight::Regular) <= width {
                first = candidate;
            } else {
                if !rest.is_empty() { rest.push(' '); }
                rest.push_str(word);
            }
        }
        (first, rest)
    }
}

impl App for Screenshot {
    fn app_id(&self) -> &'static str { "lumen-screenshot" }
    fn title(&self) -> String { "Screenshot".into() }
    fn initial_size(&self) -> (u32, u32) { (680, 760) }
    fn min_size(&self) -> (u32, u32) { (560, 680) }

    fn draw(&mut self, c: &mut Canvas, ctx: &Ctx<Self>) {
        let p = &self.palette;
        c.rounded_rect(0.0, 0.0, ctx.width, ctx.height, 0.0, p.surface);
        c.text(&self.fonts, "Screenshot", 24.0, 34.0, 26.0, Weight::Medium, Align::Start, p.on_surface);
        self.text(c, "Choose what to capture", 24.0, 65.0, ctx.width - 48.0, 14.0, p.on_surface_variant);
        for (hit, r) in controls(ctx.width, ctx.height) {
            let enabled = self.input.enabled(hit);
            let selected = matches!(hit, Hit::Mode(mode) if mode == self.input.mode);
            let card = matches!(hit, Hit::Mode(_));
            let (bg, fg) = if card && enabled {
                if selected { (p.secondary_container, p.on_secondary_container) }
                else { (if self.input.hover == Some(hit) { p.surface_container_high.layer(p.on_surface, 0.08) } else { p.surface_container_high }, p.on_surface) }
            } else { p.controls().button(enabled, hit == Hit::Capture || self.input.hover == Some(hit)) };
            let radius = if card { 14.0 } else { r.h / 2.0 };
            c.rounded_rect(r.x, r.y, r.w, r.h, radius, bg);
            if self.input.keyboard_focus && self.input.focus == hit && enabled {
                c.rounded_rect_outline(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, radius + 3.0, 2.0, p.primary);
            }
            let label = match hit {
                Hit::Mode(mode) => {
                    mode_icon(c, mode, r.x + r.w / 2.0, r.y + 30.0, fg);
                    if selected { c.circle(r.x + r.w - 14.0, r.y + 14.0, 3.5, fg); }
                    mode.label()
                }
                Hit::Capture => if self.input.busy { "Capture in progress…" } else { "Capture" },
                Hit::OpenImage => "Open image",
                Hit::OpenFolder => "Open folder",
            };
            if let Hit::Mode(_) = hit {
                c.text(&self.fonts, label, r.x + r.w / 2.0, r.y + 68.0, 15.0, Weight::Medium, Align::Center, fg);
            } else {
                let icon = match hit {
                    Hit::Capture => Symbol::Camera,
                    Hit::OpenImage => Symbol::Image,
                    Hit::OpenFolder => Symbol::Folder,
                    Hit::Mode(_) => unreachable!(),
                };
                let text_width = Canvas::text_width(&self.fonts, label, 15.0, Weight::Medium);
                let left = r.x + (r.w - text_width - 28.0) / 2.0;
                c.symbol(icon, left + 10.0, r.y + r.h / 2.0, 20.0, fg);
                c.text(&self.fonts, label, left + 28.0, r.y + r.h / 2.0, 15.0, Weight::Medium, Align::Start, fg);
            }
        }
        self.text(c, self.input.mode.instruction(), 24.0, 210.0, ctx.width - 48.0, 14.0, p.on_surface);
        let cancel = if self.input.mode == Mode::Area { "In selection: Cancel button, Esc or right-click to cancel." }
            else if self.input.mode == Mode::Window { "In selection: Cancel button, Esc or right-click to cancel." }
            else { "Capture saves a PNG image." };
        self.text(c, cancel, 24.0, 232.0, ctx.width - 48.0, 12.0, p.on_surface_variant);
        let status_color = if self.error { p.error } else { p.on_surface_variant };
        { c.rounded_rect(24.0, 312.0, ctx.width - 48.0, 60.0, 12.0, p.surface_container); c.rounded_rect_outline(24.0, 312.0, ctx.width - 48.0, 60.0, 12.0, 1.0, p.outline_variant) };
        let (first, rest) = self.status_lines(ctx.width - 72.0);
        self.text(c, &first, 36.0, 331.0, ctx.width - 72.0, 13.0, status_color);
        self.text(c, &rest, 36.0, 353.0, ctx.width - 72.0, 13.0, status_color);
        let r = preview_rect(ctx.width, ctx.height);
        { c.rounded_rect(r.x, r.y, r.w, r.h, 12.0, p.surface_container); c.rounded_rect_outline(r.x, r.y, r.w, r.h, 12.0, 1.0, p.outline_variant) };
        let preview_label = match &self.saved {
            None => "Your saved screenshot will appear here",
            Some(Saved { preview: Preview::Loading, .. }) => "Loading saved preview…",
            Some(Saved { preview: Preview::Failed, .. }) => "Preview unavailable — use Open image",
            _ => "",
        };
        c.text(&self.fonts, preview_label, ctx.width / 2.0, r.y + r.h / 2.0, 14.0, Weight::Regular, Align::Center, p.on_surface_variant);
        if let Some(saved) = &self.saved {
            let name = saved.path.file_name().unwrap_or_default().to_string_lossy();
            let folder = saved.path.parent().unwrap_or(Path::new("")).to_string_lossy();
            self.text(c, &name, 24.0, ctx.height - 130.0, ctx.width - 48.0, 14.0, p.on_surface);
            self.text(c, &folder, 24.0, ctx.height - 106.0, ctx.width - 48.0, 12.0, p.on_surface_variant);
        } else {
            self.text(c, "No screenshot saved yet", 24.0, ctx.height - 118.0, ctx.width - 48.0, 13.0, p.on_surface_variant);
        }
        self.text(c, "Tab: move focus   ·   Arrows: mode   ·   Space / Enter: activate", 24.0, ctx.height - 16.0, ctx.width - 48.0, 12.0, p.on_surface_variant);
    }

    fn key(&mut self, event: &KeyEvent, ctx: &mut Ctx<Self>) {
        // During selection the compositor owns Escape; don't close the app on
        // a late event while waiting for its cancellation acknowledgement.
        if event.keysym == Keysym::Escape && self.pending.is_none() { ctx.close(); }
        if let Some(hit) = self.input.key(event.keysym, ctx.modifiers.shift) { self.activate(hit, ctx); }
        ctx.redraw();
    }

    fn pointer(&mut self, event: Pointer, ctx: &mut Ctx<Self>) {
        if let Some(hit) = self.input.pointer(event, ctx.width, ctx.height) { self.activate(hit, ctx); }
        ctx.redraw();
    }

    fn resized(&mut self, ctx: &mut Ctx<Self>) {
        self.input.pressed = None;
        self.input.hover = None;
        self.sync_preview(ctx);
    }

    fn palette_changed(&mut self, palette: AppPalette) { self.palette = palette; }
}

fn main() {
    lumen_app::run(Screenshot {
        palette: AppPalette::load(), fonts: lumen_app::fonts(), input: Input::default(),
        status: "Ready. Select a mode, then choose Capture.".into(), error: false, pending: None, saved: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangular_hits_exclude_margins_gaps_and_edges() {
        for (w, h) in [(560.0, 680.0), (680.0, 760.0), (1200.0, 900.0)] {
            let input = Input { saved: true, ..Input::default() };
            for (hit, r) in controls(w, h) {
                assert_eq!(input.hit(r.x, r.y, w, h), Some(hit));
                assert_eq!(input.hit(r.x + r.w - 0.1, r.y + r.h - 0.1, w, h), Some(hit));
                for (x, y) in [(r.x - 0.1, r.y), (r.x + r.w, r.y), (r.x, r.y - 0.1), (r.x, r.y + r.h)] {
                    assert_eq!(input.hit(x, y, w, h), None);
                }
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h);
            }
            assert_eq!(input.hit(0.0, 130.0, w, h), None);
            assert_eq!(input.hit(w, 130.0, w, h), None);
            assert_eq!(input.hit(f32::NAN, 130.0, w, h), None);
        }
    }

    #[test]
    fn click_requires_matching_left_press_and_release_coordinates() {
        let mut input = Input::default();
        let press = Pointer::Press { x: 30.0, y: 270.0, button: BTN_LEFT };
        let release = Pointer::Release { x: 30.0, y: 270.0, button: BTN_LEFT };
        assert_eq!(input.pointer(release, 680.0, 760.0), None);
        input.pointer(press, 680.0, 760.0);
        assert_eq!(input.pointer(Pointer::Release { x: 0.0, y: 270.0, button: BTN_LEFT }, 680.0, 760.0), None);
        input.pointer(press, 680.0, 760.0);
        assert_eq!(input.pointer(Pointer::Release { x: 30.0, y: 130.0, button: BTN_LEFT }, 680.0, 760.0), None);
        input.pointer(press, 680.0, 760.0);
        input.pointer(Pointer::Leave, 680.0, 760.0);
        assert_eq!(input.pointer(release, 680.0, 760.0), None);
        input.pointer(Pointer::Press { x: 30.0, y: 270.0, button: lumen_app::BTN_RIGHT }, 680.0, 760.0);
        assert_eq!(input.pointer(release, 680.0, 760.0), None);
        input.pointer(press, 680.0, 760.0);
        assert_eq!(input.pointer(release, 680.0, 760.0), Some(Hit::Capture));
        assert_eq!(input.pointer(release, 680.0, 760.0), None);
    }

    #[test]
    fn keyboard_selects_modes_separately_from_capture_and_skips_disabled_actions() {
        let mut input = Input::default();
        assert_eq!(input.mode, Mode::Area);
        assert_eq!(input.key(Keysym::Right, false), None);
        assert_eq!(input.mode, Mode::Window);
        assert_eq!(input.key(Keysym::Return, false), Some(Hit::Mode(Mode::Window)));
        input.key(Keysym::Tab, false);
        assert_eq!(input.key(Keysym::Return, false), Some(Hit::Capture));
        input.key(Keysym::Tab, false);
        assert_eq!(input.focus, Hit::Mode(Mode::Window));
        input.key(Keysym::ISO_Left_Tab, false);
        assert_eq!(input.focus, Hit::Capture);
        input.saved = true;
        input.key(Keysym::Tab, false);
        assert_eq!(input.key(Keysym::space, false), Some(Hit::OpenImage));
        input.key(Keysym::Tab, false);
        assert_eq!(input.focus, Hit::OpenFolder);
        input.key(Keysym::Tab, true);
        assert_eq!(input.focus, Hit::OpenImage);
    }

    #[test]
    fn pending_disables_actions_and_clears_armed_click() {
        let mut input = Input::default();
        assert!(!input.enabled(Hit::OpenImage));
        input.pointer(Pointer::Press { x: 30.0, y: 270.0, button: BTN_LEFT }, 680.0, 760.0);
        input.set_busy(true);
        assert!(input.pressed.is_none());
        for (hit, r) in controls(680.0, 760.0) {
            assert!(!input.enabled(hit));
            assert_eq!(input.hit(r.x, r.y, 680.0, 760.0), None);
        }
        assert_eq!(input.key(Keysym::Return, false), None);
        input.key(Keysym::Right, false);
        assert_eq!(input.mode, Mode::Area);
        input.set_busy(false);
        assert_eq!(input.key(Keysym::Return, false), Some(Hit::Capture));
    }

    #[test]
    fn responses_allow_review_without_timeout_and_report_failures() {
        let late = Duration::from_secs(600);
        assert!(matches!(response("", late, false), Response::Error(_)));
        assert_eq!(response("selecting", late, false), Response::Selecting);
        assert_eq!(response("", late, true), Response::Waiting);
        assert_eq!(response("saved\n", late, true), Response::Saved);
        assert_eq!(response("cancelled", late, true), Response::Cancelled);
        assert_eq!(response("error\nDisk full", late, true), Response::Error("Disk full".into()));
        assert_eq!(response("", Duration::from_secs(1), false), Response::Waiting);
    }

    #[test]
    fn preview_fits_portrait_landscape_and_small_images() {
        let bounds = preview_rect(560.0, 680.0);
        for (w, h) in [(3840, 2160), (1080, 1920), (32, 20)] {
            let fit = fit_image(bounds, w, h);
            assert!(fit.x >= bounds.x && fit.y >= bounds.y);
            assert!(fit.x + fit.w <= bounds.x + bounds.w && fit.y + fit.h <= bounds.y + bounds.h);
            assert!((fit.w / fit.h - w as f32 / h as f32).abs() < 0.03);
            assert!(fit.w <= w as f32 && fit.h <= h as f32);
        }
    }

    #[test]
    fn protocol_and_native_commands_preserve_paths_as_data() {
        let path = Path::new("/tmp/My Pictures/shot ' $(touch nope).png");
        for mode in Mode::ALL {
            assert_eq!(request_text(path, mode).unwrap(), format!("{}\n{}\n", path.display(), mode.protocol()));
        }
        assert_eq!(Mode::ALL.map(Mode::protocol), ["selection", "window", "full"]);
        assert!(request_text(Path::new("relative.png"), Mode::Area).is_err());
        assert!(request_text(Path::new("/tmp/new\nline.png"), Mode::Area).is_err());
        let exe = Path::new("/opt/Lumen Apps/lumen-screenshot");
        let image = native_command(exe, Hit::OpenImage, path).unwrap();
        assert_eq!(image.get_program(), "/opt/Lumen Apps/lumen-viewer");
        assert_eq!(image.get_args().collect::<Vec<_>>(), vec![path.as_os_str()]);
        let folder = native_command(exe, Hit::OpenFolder, path).unwrap();
        assert_eq!(folder.get_program(), "/opt/Lumen Apps/lumen-files");
        assert_eq!(folder.get_args().collect::<Vec<_>>(), vec![path.parent().unwrap().as_os_str()]);
    }
}
