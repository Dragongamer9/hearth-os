//! The built-in shell: top bar, launcher, window switcher, power menu, OSD,
//! notifications and server-side title bars, all drawn with tiny-skia into
//! memory buffers the compositor composites like any other surface.

pub mod apps;
pub mod default_apps;
pub mod greeter;
mod bar;
pub use lumen_ui::canvas;
pub mod icons;
pub(crate) mod game_icons;
mod tray_glyphs;
pub mod launcher;
pub mod notify;
pub mod overlays;
pub mod polkit;
pub mod settings;
pub mod wallpaper;

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    utils::{Logical, Point, Rectangle, Transform},
};

use self::{
    apps::App,
    canvas::{Canvas, Fonts},
    icons::IconLoader,
    launcher::Launcher,
    notify::Notification,
};
use crate::{
    config::Config,
    render::LumenElement,
    theme::{Palette, Theme},
};

/// Height reserved for the top bar, in logical pixels.
pub const BAR_HEIGHT: i32 = 44;

pub use launcher::RailItem;

/// What the pointer is over inside the shell UI.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    LauncherButton,
    Search,
    TaskView,
    Workspace(usize),
    Task(usize),
    Volume,
    Network,
    Bluetooth,
    /// A tray app, by its place in `tray_items`.
    Tray(usize),
    Clock,
    Status,
    PowerButton,
    BarEmpty,
    /// An app in the alphabetical list, by index into `Ui::apps`.
    LauncherApp(usize),
    /// A pinned tile has a separate hover identity, even for the same app.
    LauncherTile(usize),
    LauncherSearch,
    LauncherBackdrop,
    Rail(RailItem),
    PowerItem(PowerAction),
    PowerBackdrop,
    Notification(u32),
    SwitcherItem(usize),
    Setting(settings::SetHit),
    /// A pinned app on the taskbar that isn't running, by app index.
    Pinned(usize),
    MenuItem(usize),
    MenuBackdrop,
    VolumeMute,
    /// Position along the volume slider, 0..1.
    VolumeSlider(f32),
    VolumeFlyout,
    VolumeBackdrop,
}

/// What a context menu entry does.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuAction {
    Launch(usize),
    PinTaskbar(String),
    UnpinTaskbar(String),
    PinStart(String),
    UnpinStart(String),
    CloseWindows(Vec<usize>),
    /// An entry of a tray app's own menu.
    Tray { bus: String, path: String, id: i32, enabled: bool, shows_window: bool },
}

#[derive(Debug, Clone)]
pub struct ContextMenu {
    /// Logical position (relative to the output) of the corner the menu grows from.
    pub anchor: Point<i32, Logical>,
    /// Grow upwards (taskbar) instead of downwards.
    pub up: bool,
    pub title: String,
    pub items: Vec<(String, MenuAction)>,
    pub opened: Instant,
}

impl Ui {
    pub fn open_tray_menu(&mut self, menu: crate::tray::TrayMenu) {
        let crate::tray::TrayMenu { bus, path, title, items, anchor } = menu;
        let items = items.into_iter().map(|item| {
            let action = MenuAction::Tray { bus: bus.clone(), path: path.clone(), id: item.id, enabled: item.enabled, shows_window: item.shows_window() };
            (item.label, action)
        }).collect();
        self.context_menu = Some(ContextMenu { anchor: anchor.into(), up: true, title, items, opened: Instant::now() });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Lock,
    Suspend,
    Logout,
    Reboot,
    Shutdown,
}

impl PowerAction {
    pub fn label(self) -> &'static str {
        match self {
            PowerAction::Lock => "Lock",
            PowerAction::Suspend => "Suspend",
            PowerAction::Logout => "Log out",
            PowerAction::Reboot => "Restart",
            PowerAction::Shutdown => "Shut down",
        }
    }
}

/// A window as the bar and switcher see it.
#[derive(Debug, Clone)]
pub struct TaskInfo {
    pub id: usize,
    pub app_id: String,
    pub title: String,
    pub focused: bool,
    pub minimized: bool,
}

/// Compositor state the UI needs to draw, gathered once per frame.
pub struct UiInfo {
    pub workspaces: usize,
    pub active_ws: usize,
    pub occupied: Vec<bool>,
    pub tasks: Vec<TaskInfo>,
    pub hdr: Option<bool>,
    pub vrr: Option<bool>,
    pub fullscreen: bool,
    pub settings: Option<settings::SettingsView>,
}

/// A cached rasterised piece of UI.
struct Layer {
    buffer: MemoryRenderBuffer,
    /// Logical rect relative to the output.
    rect: Rectangle<i32, Logical>,
    key: u64,
    px: (i32, i32),
}

impl Layer {
    fn from_canvas(canvas: &Canvas, rect: Rectangle<i32, Logical>, key: u64) -> Layer {
        let px = canvas.physical_size();
        Layer {
            buffer: MemoryRenderBuffer::from_slice(
                canvas.pixmap.data(),
                Fourcc::Abgr8888,
                px,
                1,
                Transform::Normal,
                None,
            ),
            rect,
            key,
            px,
        }
    }

    fn element(
        &self,
        renderer: &mut GlesRenderer,
        origin: Point<i32, Logical>,
        scale: f64,
        alpha: f32,
        offset: Point<f64, Logical>,
    ) -> Option<LumenElement> {
        let loc = (self.rect.loc + origin).to_f64() + offset;
        // Buffer scale is 1, so the source rect is the buffer's pixel size.
        let src = Rectangle::from_size((self.px.0 as f64, self.px.1 as f64).into());
        MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            // A whole-pixel origin keeps the on-screen size equal to the pixmap.
            loc.to_physical(scale).to_i32_round::<i32>().to_f64(),
            &self.buffer,
            Some(alpha),
            Some(src),
            Some(self.rect.size),
            Kind::Unspecified,
        )
        .ok()
        .map(LumenElement::Memory)
    }
}

pub struct Ui {
    pub fonts: Arc<Fonts>,
    pub icons: IconLoader,
    pub apps: Vec<App>,
    window_icons: HashMap<String, String>,
    pub palette: Palette,
    pub radius: f32,
    dirty: bool,
    bar: HashMap<String, Layer>,
    overlays: HashMap<String, Vec<Layer>>,
    titlebars: HashMap<usize, Layer>,
    /// GPU strips for each window's outline (top, bottom, left, right).
    window_outlines: HashMap<usize, [SolidColorBuffer; 4]>,
    titlebar_seams: HashMap<usize, SolidColorBuffer>,
    pub launcher: Launcher,
    pub switcher: Option<Switcher>,
    pub power_menu: Option<Instant>,
    pub osd: Option<Osd>,
    pub notifications: Vec<Notification>,
    /// Where Settings was last dragged to (kept while the session runs).
    pub settings_offset: (i32, i32),
    /// Close animations: when the panel was dismissed.
    volume_anim: Tween,
    /// Last known (volume 0..1, muted).
    pub volume: Option<(f32, bool)>,
    pub microphone: Option<(f32, bool)>,
    pub audio_output_name: String,
    pub audio_input_name: String,
    pub microphone_level: u16,
    pub microphone_monitor: crate::audio::MonitorStatus,
    /// Desktop-file ids pinned to the start menu.
    pub pinned: Vec<String>,
    /// Desktop-file ids pinned to the taskbar.
    pub taskbar_pins: Vec<String>,
    pub context_menu: Option<ContextMenu>,
    /// Volume flyout: when it opened, and when it auto-closes (for volume keys).
    pub volume_flyout: Option<(Instant, Option<Instant>)>,
    pub volume_drag: bool,
    pub settings: Option<settings::SettingsState>,
    warmed_scale: Option<u32>,
    snap_preview: Option<Rectangle<i32, Logical>>,
    scrim: SolidColorBuffer,
    snap_fill: [SolidColorBuffer; 7],
    pub hover: Option<Hit>,
    /// Title bar hover: (window id, button index) so the bar can highlight it.
    pub titlebar_hover: Option<(usize, u8)>,
    clock_text: String,
    /// (percent, charger connected)
    battery: Option<(u8, bool)>,
    pub network: crate::tray::NetworkLink,
    pub tray_items: Vec<crate::tray::TrayItem>,
    /// Bumped when the tray apps change, so the taskbar knows to redraw.
    pub tray_generation: u64,
    /// Rendered tray glyphs, keyed by (tray_generation, pixel size, colour). Building them
    /// is slow (SVG render, halo scan, 4× supersampling) and the taskbar asks for them on
    /// every pointer motion over it.
    tray_icon_cache: Vec<((u64, u32, [u32; 4]), Vec<Option<resvg::tiny_skia::Pixmap>>)>,
    last_tick: Instant,
    last_apps_scan: Instant,
    apps_scan: Option<std::sync::mpsc::Receiver<Vec<App>>>,
    ws_anim: Option<(usize, usize, Instant)>,
}

pub struct Switcher {
    pub windows: Vec<smithay::desktop::Window>,
    pub index: usize,
}

pub struct Osd {
    pub symbol: canvas::Symbol,
    pub text: String,
    pub value: Option<f32>,
    pub until: Instant,
}

impl Ui {
    pub fn new(config: &Config, theme: &Theme) -> Ui {
        let fonts = Fonts::load(config.appearance.font.as_deref());
        let apps = apps::discover();
        let taskbar_pins = config.taskbar.clone().unwrap_or_else(|| default_taskbar(&apps));
        Ui {
            fonts,
            icons: IconLoader::new(config.appearance.icon_theme.as_deref()),
            apps,
            window_icons: HashMap::new(),
            palette: theme.palette.clone(),
            radius: theme.radius,
            dirty: true,
            bar: HashMap::new(),
            overlays: HashMap::new(),
            titlebars: HashMap::new(),
            window_outlines: HashMap::new(),
            titlebar_seams: HashMap::new(),
            launcher: Launcher::default(),
            switcher: None,
            power_menu: None,
            osd: None,
            notifications: Vec::new(),
            settings_offset: (0, 0),
            volume_anim: Tween::default(),
            volume: None,
            microphone: None,
            audio_output_name: String::new(),
            audio_input_name: String::new(),
            microphone_level: 0,
            microphone_monitor: crate::audio::MonitorStatus::Off,
            pinned: config.pinned.clone(),
            taskbar_pins,
            context_menu: None,
            volume_flyout: None,
            volume_drag: false,
            settings: None,
            warmed_scale: None,
            snap_preview: None,
            scrim: SolidColorBuffer::default(),
            snap_fill: std::array::from_fn(|_| SolidColorBuffer::default()),
            hover: None,
            titlebar_hover: None,
            clock_text: clock_text(),
            battery: read_battery(),
            network: crate::tray::NetworkLink::None,
            tray_items: Vec::new(),
            tray_generation: 0,
            tray_icon_cache: Vec::new(),
            last_tick: Instant::now(),
            last_apps_scan: Instant::now(),
            apps_scan: None,
            ws_anim: None,
        }
    }

    /// Preloads the icons the shell is about to need at `scale`.
    pub fn warm_icons(&mut self, scale: f64) {
        if self.warmed_scale == Some((scale * 100.0) as u32) {
            return;
        }
        self.warmed_scale = Some((scale * 100.0) as u32);
        let mut wanted = Vec::new();
        for app in &self.apps {
            if let Some(icon) = &app.icon {
                for size in [24.0, 40.0, 18.0] {
                    wanted.push((icon.clone(), (size * scale as f32).round() as u32));
                }
            }
        }
        wanted.push(("application-x-executable".into(), (24.0 * scale as f32).round() as u32));
        self.icons.warm(wanted);
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Any shell UI on screen or animating.
    pub fn shell_busy(&self) -> bool {
        self.launcher.visible()
            || self.switcher.is_some()
            || self.power_menu.is_some()
            || self.context_menu.is_some()
            || self.settings.is_some()
            || self.volume_flyout.is_some()
            || self.volume_anim.value() > 0.001
            || self.osd.is_some()
            || !self.notifications.is_empty()
    }

    /// Whether a shell transition still needs another compositor frame.
    /// Flyouts use `Tween::value()` directly while drawing, so they must be
    /// reported here as well as animations sampled through `anim_t()`.
    pub fn animations_running(&self) -> bool {
        self.volume_anim.animating()
            || self.launcher.animating()
    }

    pub fn close_all(&mut self) {
        self.launcher.close();
        self.switcher = None;
        self.power_menu = None;
        self.context_menu = None;
        self.volume_flyout = None;
        self.volume_drag = false;
        self.dirty = true;
    }

    pub fn close_settings(&mut self) {
        self.settings = None;
        self.dirty = true;
    }

    /// Whether a modal overlay currently takes keyboard input.
    pub fn is_modal(&self) -> bool {
        self.launcher.is_open() || self.power_menu.is_some()
    }

    /// Replaces the palette after a theme change and drops every cached drawing.
    pub fn set_theme(&mut self, theme: &Theme) {
        self.palette = theme.palette.clone();
        self.radius = theme.radius;
        self.bar.clear();
        self.overlays.clear();
        self.titlebars.clear();
        self.dirty = true;
    }

    pub fn workspace_changed(&mut self, from: usize, to: usize) {
        self.ws_anim = Some((from, to, Instant::now()));
        self.dirty = true;
    }

    pub fn set_snap_preview(&mut self, rect: Option<Rectangle<i32, Logical>>) {
        if self.snap_preview != rect {
            self.snap_preview = rect;
            self.dirty = true;
        }
    }

    /// Volume keys and knob: the same pill as brightness, with the current level.
    pub fn show_volume_osd(&mut self) {
        let (symbol, text, value) = self.volume_osd_content();
        self.show_osd(symbol, text, value);
    }

    /// Refreshes a volume pill that is already showing (e.g. when PipeWire
    /// reports the real level), without extending how long it stays up.
    pub fn update_volume_osd(&mut self) {
        let (symbol, text, value) = self.volume_osd_content();
        if let Some(osd) = self.osd.as_mut()
            && matches!(osd.symbol, canvas::Symbol::VolumeMute | canvas::Symbol::VolumeLevel(_))
            && (osd.symbol, &osd.text, osd.value) != (symbol, &text, value)
        {
            osd.symbol = symbol;
            osd.text = text;
            osd.value = value;
            self.dirty = true;
        }
    }

    fn volume_osd_content(&self) -> (canvas::Symbol, String, Option<f32>) {
        let symbol = bar::volume_symbol(self.volume);
        match self.volume {
            Some((_, true)) => (symbol, "Muted".into(), Some(0.0)),
            Some((v, false)) => (symbol, format!("{}%", (v * 100.0).round() as i32), Some(v.clamp(0.0, 1.0))),
            None => (symbol, "Volume".into(), None),
        }
    }

    pub fn show_osd(&mut self, symbol: canvas::Symbol, text: impl Into<String>, value: Option<f32>) {
        self.osd = Some(Osd {
            symbol,
            text: text.into(),
            value,
            until: Instant::now() + Duration::from_millis(1600),
        });
        self.dirty = true;
    }

    pub fn reload_apps(&mut self) {
        if self.apps_scan.is_some() { return; }
        let (send, receive) = std::sync::mpsc::channel();
        if std::thread::Builder::new().name("app-discovery".into()).spawn(move || {
            let _ = send.send(apps::discover());
        }).is_ok() {
            self.apps_scan = Some(receive);
        }
    }

    fn finish_apps_scan(&mut self) {
        let Some(receiver) = &self.apps_scan else { return };
        let apps = match receiver.try_recv() {
            Ok(apps) => apps,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.apps_scan = None; return; }
        };
        self.apps_scan = None;
        let changed = apps.len() != self.apps.len()
            || apps.iter().zip(&self.apps).any(|(new, old)| {
                new.id != old.id
                    || new.name != old.name
                    || new.exec != old.exec
                    || new.icon != old.icon
            });
        if changed {
            self.apps = apps;
            self.launcher.sync_apps(&self.apps);
            self.dirty = true;
        }
    }

    /// Advances clocks, animations and timeouts. Returns true if a redraw is needed.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut redraw = false;
        self.finish_apps_scan();
        // Flatpak writes exported desktop files asynchronously while an app
        // is installed. Periodic discovery makes the launcher notice them
        // without restarting Lumen, while avoiding a filesystem walk every
        // frame.
        if now.duration_since(self.last_apps_scan) >= Duration::from_secs(2) {
            self.last_apps_scan = now;
            self.reload_apps();
        }
        if now.duration_since(self.last_tick) >= Duration::from_secs(1) {
            self.last_tick = now;
            let text = clock_text();
            if text != self.clock_text {
                self.clock_text = text;
                self.dirty = true;
            }
            // Checked every tick so plugging in shows up straight away.
            let battery = read_battery();
            if battery != self.battery {
                self.battery = battery;
                self.dirty = true;
            }
        }
        if self
            .volume_flyout
            .is_some_and(|(_, until)| until.is_some_and(|u| now >= u))
            && !self.volume_drag
        {
            self.volume_flyout = None;
            self.dirty = true;
        }
        if self.osd.as_ref().is_some_and(|o| now >= o.until) {
            self.osd = None;
            self.dirty = true;
        }
        let before = self.notifications.len();
        self.notifications.retain(|n| n.until.is_none_or(|u| now < u));
        if self.notifications.len() != before {
            self.dirty = true;
        }
        if self.launcher.animating() {
            redraw = true;
        }
        if let Some((_, _, start)) = self.ws_anim {
            if now.duration_since(start) > WS_ANIM || !animations() {
                self.ws_anim = None;
            }
            redraw = true;
        }
        redraw || std::mem::take(&mut self.dirty)
    }

    /// The workspace slide offset (in output widths) for the outgoing and incoming spaces.
    pub fn workspace_transition(&self) -> Option<(usize, usize, f64)> {
        let (from, to, start) = self.ws_anim?;
        if !animations() {
            return None;
        }
        let t = anim_t(start, WS_ANIM);
        Some((from, to, Curve::STANDARD.at(t)))
    }

    /// The desktop entry a window's app id belongs to.
    pub fn app_for_app_id(&self, app_id: &str) -> Option<usize> {
        let id = app_id.to_lowercase();
        if id.is_empty() {
            return None;
        }
        // Proton games are X11 windows of class steam_app_<id>; Steam's
        // shortcut for the game launches steam://rungameid/<id>.
        if let Some(game) = game_icons::game_id(&id) {
            return self.apps.iter().position(|a| game_icons::shortcut_matches(&a.exec, game));
        }
        self.apps.iter().position(|a| {
            let aid = a.id.to_lowercase();
            aid == id
                || a.wm_class.as_deref() == Some(id.as_str())
                || aid.rsplit('.').next() == Some(id.as_str())
                || a.name.to_lowercase() == id
        })
    }

    pub fn app_by_id(&self, desktop_id: &str) -> Option<usize> {
        self.apps.iter().position(|a| a.id == desktop_id)
    }

    pub fn icon_for_app_id(&self, app_id: &str) -> Option<String> {
        if app_id.is_empty() {
            return None;
        }
        if let Some(icon) = self.window_icons.get(app_id) {
            return Some(icon.clone());
        }
        if let Some(i) = self.app_for_app_id(app_id)
            && let Some(icon) = self.apps[i].icon.clone()
        {
            return Some(icon);
        }
        Some(app_id.to_string())
    }

    pub(crate) fn register_window_icon(&mut self, app_id: String, path: String, images: Vec<(u32, resvg::tiny_skia::Pixmap)>) {
        self.icons.install(&path, images);
        if self.window_icons.get(&app_id) != Some(&path) {
            self.window_icons.insert(app_id, path);
            self.bar.clear();
            self.overlays.clear();
            self.titlebars.clear();
            self.mark_dirty();
        }
    }

    pub fn is_pinned_taskbar(&self, desktop_id: &str) -> bool {
        self.taskbar_pins.iter().any(|p| p == desktop_id)
    }
}

/// File manager, browser and Steam, whichever are installed.
fn default_taskbar(apps: &[App]) -> Vec<String> {
    let wanted = [
        &["lumen-files"][..],
        &["firefox", "chromium", "chrome", "brave"][..],
        &["steam"][..],
    ];
    wanted
        .iter()
        .filter_map(|group| {
            group.iter().find_map(|w| {
                apps.iter()
                    .find(|a| a.id.to_lowercase().contains(w))
                    .map(|a| a.id.clone())
            })
        })
        .collect()
}

pub const WS_ANIM: Duration = Duration::from_millis(300);

static ANIMATIONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_animations(on: bool) {
    ANIMATIONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn animations() -> bool {
    ANIMATIONS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A value animating towards a target that can be re-aimed at any moment:
/// it always continues from where it is drawn now, so a second click
/// mid-animation reverses smoothly instead of jumping (as GNOME does).
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f64,
    to: f64,
    start: Instant,
    duration: Duration,
    curve: Curve,
}

impl Default for Tween {
    fn default() -> Self {
        Tween { from: 0.0, to: 0.0, start: Instant::now(), duration: Duration::ZERO, curve: Curve::STANDARD }
    }
}

impl Tween {
    pub fn value(&self) -> f64 {
        if self.duration.is_zero() {
            return self.to;
        }
        let t = anim_t(self.start, self.duration);
        self.from + (self.to - self.from) * self.curve.at(t)
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    pub fn animating(&self) -> bool {
        (self.value() - self.to).abs() > 1e-4
    }

    /// Heads for `to` from the current value; a full 0→1 trip takes `full`,
    /// shorter remaining distances proportionally less (never under a third).
    pub fn retarget(&mut self, to: f64, full: Duration, curve: Curve) {
        if (to - self.to).abs() < 1e-9 {
            return;
        }
        let from = self.value();
        let distance = (to - from).abs().clamp(0.0, 1.0);
        self.from = from;
        self.to = to;
        self.start = Instant::now();
        self.duration = if animations() { full.mul_f64(distance.max(0.33)) } else { Duration::ZERO };
        self.curve = curve;
    }
}

/// The time the frame being built will reach the screen. Every animation in a
/// frame samples this one clock, so motion stays even however long the frame
/// takes to build.
static FRAME_CLOCK: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// Set when any animation sampled this frame is still running.
static ANIM_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Starts a frame that will be presented at `target` (never goes backwards).
pub fn begin_frame(target: Instant) {
    if let Ok(mut clock) = FRAME_CLOCK.lock() {
        *clock = Some(clock.map_or(target, |prev| prev.max(target)));
    }
}

fn frame_now() -> Instant {
    FRAME_CLOCK.lock().ok().and_then(|c| *c).unwrap_or_else(Instant::now)
}

/// Whether an animation asked for another frame since the last call.
pub fn take_anim_running() -> bool {
    ANIM_RUNNING.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// Linear progress 0..1 of an animation that started at `start`; always 1 when
/// animations are switched off. Anything still in progress keeps frames coming.
pub fn anim_t(start: Instant, duration: Duration) -> f64 {
    if !animations() {
        return 1.0;
    }
    let t = (frame_now().saturating_duration_since(start).as_secs_f64() / duration.as_secs_f64()).min(1.0);
    if t < 1.0 {
        ANIM_RUNNING.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    t
}

/// A CSS-style cubic-bezier easing curve through (0,0), (x1,y1), (x2,y2), (1,1).
#[derive(Debug, Clone, Copy)]
pub struct Curve(pub f64, pub f64, pub f64, pub f64);

impl Curve {
    /// Material 3 motion tokens.
    pub const STANDARD: Curve = Curve(0.2, 0.0, 0.0, 1.0);
    pub const DECELERATE: Curve = Curve(0.0, 0.0, 0.0, 1.0);
    pub const ACCELERATE: Curve = Curve(0.3, 0.0, 1.0, 1.0);
    /// Windows 10 (Fluent) entrance: "fast out, slow in".
    pub const FLUENT_DECELERATE: Curve = Curve(0.1, 0.9, 0.2, 1.0);
    /// Windows 10 (Fluent) exit: "slow out, fast in".
    pub const FLUENT_ACCELERATE: Curve = Curve(0.7, 0.0, 1.0, 0.5);
    /// GNOME Shell's minimize/unminimize easing (Clutter EASE_OUT_EXPO).
    pub const EASE_OUT_EXPO: Curve = Curve(0.16, 1.0, 0.3, 1.0);
    pub const EMPHASIZED_DECELERATE: Curve = Curve(0.05, 0.7, 0.1, 1.0);
    pub const EMPHASIZED_ACCELERATE: Curve = Curve(0.3, 0.0, 0.8, 0.15);

    /// The eased value at linear progress `t`.
    pub fn at(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let Curve(x1, y1, x2, y2) = self;
        let bez = |a: f64, b: f64, s: f64| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3);
        let dbez = |a: f64, b: f64, s: f64| 3.0 * a * (1.0 - s).powi(2) + 6.0 * (b - a) * s * (1.0 - s) + 3.0 * (1.0 - b) * s * s;
        // Solve x(s) = t with Newton's method, falling back to bisection.
        let mut s = t;
        for _ in 0..8 {
            let x = bez(x1, x2, s) - t;
            let d = dbez(x1, x2, s);
            if x.abs() < 1e-6 || d.abs() < 1e-6 {
                break;
            }
            s = (s - x / d).clamp(0.0, 1.0);
        }
        if (bez(x1, x2, s) - t).abs() > 1e-4 {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..30 {
                s = (lo + hi) / 2.0;
                if bez(x1, x2, s) < t { lo = s } else { hi = s }
            }
        }
        bez(y1, y2, s)
    }
}

/// Kept for call sites that just want "ease out".
pub fn emphasized_decelerate(t: f64) -> f64 {
    Curve::EMPHASIZED_DECELERATE.at(t)
}

/// "time|date", split by the taskbar into two lines.
fn clock_text() -> String {
    chrono::Local::now().format("%-I:%M %p|%-m/%-d/%Y").to_string()
}

/// The laptop's own battery level and whether it is on a charger. Device batteries
/// (pens, mice: scope "Device") and absent ones are skipped.
fn read_battery() -> Option<(u8, bool)> {
    let read = |path: &std::path::Path, name: &str| {
        std::fs::read_to_string(path.join(name)).map(|s| s.trim().to_string()).unwrap_or_default()
    };
    let mut entries: Vec<_> = std::fs::read_dir("/sys/class/power_supply").ok()?
        .flatten().map(|e| e.path()).collect();
    entries.sort();
    let mut battery = None;
    let mut ac_online = false;
    for path in &entries {
        let device_scope = read(path, "scope") == "Device";
        match read(path, "type").as_str() {
            "Battery" => {
                if battery.is_some() || device_scope || read(path, "present") == "0" {
                    continue;
                }
                if let Ok(level) = read(path, "capacity").parse::<u8>() {
                    battery = Some((level, read(path, "status")));
                }
            }
            "Mains" | "USB" if !device_scope => ac_online |= read(path, "online") == "1",
            _ => {}
        }
    }
    let (level, status) = battery?;
    Some((level, status == "Charging" || ac_online))
}

/// A rect as a hashable tuple.
fn rk(r: Rectangle<i32, Logical>) -> (i32, i32, i32, i32) {
    (r.loc.x, r.loc.y, r.size.w, r.size.h)
}

/// A cheap content hash for cache invalidation.
fn hash_of(parts: &impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

pub(crate) fn solid(
    buffer: &mut SolidColorBuffer,
    rect: Rectangle<i32, Logical>,
    scale: f64,
    color: crate::theme::Color,
) -> LumenElement {
    buffer.update(rect.size, color.to_array());
    LumenElement::Solid(SolidColorRenderElement::from_buffer(
        buffer,
        rect.loc.to_physical_precise_round(scale),
        scale,
        1.0,
        Kind::Unspecified,
    ))
}
