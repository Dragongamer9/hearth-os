//! The window every Hearth app opens, and what it shares at start.
//!
//! Each app draws its own title bar, as its approved mockup shows (ui::title_bar), so the window asks for no frame
//! from the desktop; it can still be moved, maximized, minimized and resized from its title bar and edges.

use iced::window;
use iced::{Font, Size};

pub const INTER: Font = Font::with_name("Inter");

/// The window: its app id (the .desktop file's name, so the taskbar shows the right icon), size and smallest size.
/// Also picks how the app draws (renderer), before iced starts: every app's builder calls this before `.run()`.
/// The window always fits the screen it opens on, whatever its scale (the owner, Dec 3, 2026: "Scaling for our Apps
/// That neeeeds to be fixed"): sizes are in the screen's points, so 1840 x 970 is bigger than a 1080p screen at 150 %
/// (1280 x 720 points) and a smallest size of 1100 x 700 could never be shrunk to fit it. See [`fit`].
pub fn window(app_id: &str, size: (f32, f32), min: (f32, f32)) -> window::Settings {
    crate::onelog::begin(app_id);
    if crate::onelog::on() {
        let _ = crate::settings_file::ON_SAVE.set(crate::said::saved);
        extern "C" fn over() {
            crate::onelog::end("");
        }
        // SAFETY: a plain function without arguments, run once as the app ends
        unsafe { libc::atexit(over) };
    }
    renderer(app_id);
    // Liquid Glass on Firebox (theme::see_through_alpha): the window opens see-through (a buffer with alpha and no
    // opaque region, so Firebox blurs what's behind it), and the look draws its background with the See through alpha.
    // tiny-skia gets alpha through the vendored softbuffer's switch. Decided once, when it opens.
    let see = crate::theme::see_through_now();
    if see {
        crate::theme::mark_see_through_window();
        std::env::set_var("HEARTH_SOFTBUFFER_ALPHA", "1");
    }
    let scr = screen_points();
    let (size, min, maximized) = fit(size, min, scr);
    eprintln!("hearth-ui: window {} x {}, smallest {} x {}, maximized {}, screen {}", size.0, size.1, min.0, min.1, maximized, scr.map(|s| format!("{} x {} points", s.0, s.1)).unwrap_or("not known".into()));
    window::Settings {
        size: Size::new(size.0, size.1),
        min_size: Some(Size::new(min.0, min.1)),
        maximized,
        decorations: false,
        transparent: see,
        platform_specific: window::settings::PlatformSpecific { application_id: app_id.to_string(), override_redirect: false },
        ..window::Settings::default()
    }
}

/// The window's size, smallest size and whether it opens maximized, for a screen of `screen` points (None: not known,
/// as asked). It opens at most 92 % of the screen; the smallest size is never more than the screen (the app's own
/// layout scrolls or wraps below its usual smallest); on a screen smaller than the app's usual smallest it opens
/// maximized.
pub fn fit(size: (f32, f32), min: (f32, f32), screen: Option<(f32, f32)>) -> ((f32, f32), (f32, f32), bool) {
    let Some((sw, sh)) = screen.filter(|s| s.0 >= 200.0 && s.1 >= 150.0) else { return (size, min, false) };
    let w = size.0.min((sw * 0.92).floor());
    let h = size.1.min((sh * 0.92).floor());
    let small = min.0 > sw || min.1 > sh;
    let mw = min.0.min(w).min(sw);
    let mh = min.1.min(h).min(sh);
    ((w, h), (mw, mh), small)
}

/// The smallest screen in use, in points (its pixels over its scale, turned with it), from wlr-randr (labwc and
/// sway); HEARTH_SCREEN_POINTS=WxH for tests. None when it can't tell (the window is as asked).
pub fn screen_points() -> Option<(f32, f32)> {
    if let Ok(v) = std::env::var("HEARTH_SCREEN_POINTS") {
        let p: Vec<f32> = v.split('x').filter_map(|x| x.trim().parse().ok()).collect();
        return (p.len() == 2).then(|| (p[0], p[1]));
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return None;
    }
    let out = std::process::Command::new("wlr-randr").arg("--json").stderr(std::process::Stdio::null()).output().ok()?;
    points_of(&serde_json::from_slice(&out.stdout).ok()?)
}

/// A cooler's, fan's or case's little screen: it shows up as a monitor but is no place for a window (the owner's PC,
/// Dec 8, 2026: his 70 mm cooler screen, 640 x 480 and listed first, made Hearth Helper, the Store and PC Remote Play
/// open at 588 x 441 on a 4K TV). Told by its name (the same names as hearth_main_screen.py) or by being smaller than
/// 5 inches across in real size. `o` is one screen from wlr-randr --json.
pub fn little_screen(o: &serde_json::Value) -> bool {
    let words = format!("{} {} {}", o["make"].as_str().unwrap_or(""), o["model"].as_str().unwrap_or(""), o["description"].as_str().unwrap_or("")).to_lowercase();
    if ["nautilus", "elite lcd", "lcd cap", "capellix", "kraken", "hydroshift", "galahad", "aio lcd", "icue", "turzx", "sensor panel"].iter().any(|n| words.contains(n)) {
        return true;
    }
    let mm = |k: &str| o["physical_size"][k].as_f64().unwrap_or(0.0);
    let (w, h) = (mm("width"), mm("height"));
    w > 0.0 && h > 0.0 && (w * w + h * h).sqrt() < 127.0
}

/// wlr-randr --json's screens to the smallest one's size in points. A cooler's little screen doesn't count, unless
/// it's the only screen there is.
pub fn points_of(v: &serde_json::Value) -> Option<(f32, f32)> {
    let size = |o: &serde_json::Value| -> Option<(f32, f32)> {
        let m = o["modes"].as_array()?.iter().find(|m| m["current"] == true)?;
        let (w, h) = (m["width"].as_f64()? as f32, m["height"].as_f64()? as f32);
        let sc = o["scale"].as_f64().filter(|s| *s > 0.1).unwrap_or(1.0) as f32;
        let turned = matches!(o["transform"].as_str(), Some("90" | "270" | "flipped-90" | "flipped-270"));
        let (w, h) = if turned { (h, w) } else { (w, h) };
        Some((w / sc, h / sc))
    };
    let on: Vec<&serde_json::Value> = v.as_array()?.iter().filter(|o| o["enabled"] == true).collect();
    let smallest = |sizes: Vec<(f32, f32)>| sizes.into_iter().min_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)));
    let real: Vec<(f32, f32)> = on.iter().filter(|o| !little_screen(o)).filter_map(|o| size(o)).collect();
    let all: Vec<(f32, f32)> = on.iter().filter_map(|o| size(o)).collect();
    smallest(real).or_else(|| smallest(all))
}

/// `--page NAME` (and `--show NAME`) on the command line: which page or dialog opens first. Used by the menu's
/// actions and by CI's pictures.
pub fn arg(name: &str) -> Option<String> {
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == name {
            return it.next();
        }
        if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            return Some(v.to_string());
        }
    }
    None
}

pub fn flag(name: &str) -> bool {
    std::env::args().skip(1).any(|a| a == name)
}

/// What this build calls the system (words.rs: where it runs decides what's read).
pub const NAME: &str = "Hearth";

/// `--version`, `--help`: answered without opening a window.
pub fn handle_cli(name: &str, help: &str) -> bool {
    let (name, help) = (crate::words::command(name), crate::words::word(help));
    if flag("--help") || flag("-h") {
        println!("{name}\n{help}");
        return true;
    }
    if flag("--version") {
        println!("{name} ({}, pure Rust)", crate::words::word(NAME));
        return true;
    }
    false
}

/// What the window's own title bar and edges do (the app's only window).
pub mod win {
    use iced::window;
    use iced::Task;

    pub fn drag<M: Send + 'static>() -> Task<M> {
        window::latest().and_then(|id| window::drag(id))
    }
    pub fn toggle_maximize<M: Send + 'static>() -> Task<M> {
        window::latest().and_then(|id| window::toggle_maximize(id))
    }
    pub fn minimize<M: Send + 'static>() -> Task<M> {
        window::latest().and_then(|id| window::minimize(id, true))
    }
    pub fn resize<M: Send + 'static>(d: window::Direction) -> Task<M> {
        window::latest().and_then(move |id| window::drag_resize(id, d))
    }
    pub fn close<M: Send + 'static>() -> Task<M> {
        iced::exit()
    }
}

/// iced's own theme in the look's colours (scroll bars, text fields' insides, selections).
pub fn iced_theme(p: &crate::Pal) -> iced::Theme {
    iced::Theme::custom(
        "Hearth",
        iced::theme::Palette { background: p.bg, text: p.text, primary: p.accent, success: p.good, warning: p.warn, danger: p.danger },
    )
}

// ------------------------------------------------------------------ how the apps draw
// The owner (Nov 19, on the ROG Ally): scrolling in the Rust apps was slow and laggy with tiny-skia alone (the CPU
// draws the whole window again for every step of a scroll). iced draws with the graphics card (wgpu: Vulkan, or
// OpenGL ES where Vulkan isn't there; AMD, Intel and Nvidia) and falls back to tiny-skia by itself when wgpu can't
// start (iced_renderer's fallback compositor: wgpu first, then tiny-skia). Chosen here, once, before iced starts:
//   HEARTH_RENDERER=cpu|gpu|auto, else the first word of ~/.config/hearth/apps-renderer (written only by hand: Hearth
//   never writes it), else auto. An explicit ICED_BACKEND (iced's own: "wgpu", "tiny-skia") always wins.
//   auto: the graphics card when this PC has one (/dev/dri/renderD*), else tiny-skia straight away (no GPU driver is
//   loaded at all: CI, a VM without 3D). And a guard: if the last start with the graphics card didn't get going (the
//   app ended within 4 s of starting: a driver that crashes), the next start in this session draws with the CPU;
//   the mark lives in $XDG_RUNTIME_DIR, so the next sign-in tries the graphics card again (nothing kept for good).
// One line on stderr says which was picked (and, with wgpu, the graphics card iced chose).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;

static PICKED: OnceLock<&'static str> = OnceLock::new();
static GPU_SEEN: AtomicBool = AtomicBool::new(false);
static PANICKED: AtomicBool = AtomicBool::new(false);
static MARK: OnceLock<String> = OnceLock::new();

/// How this app draws: "gpu" (wgpu, falling back to tiny-skia by itself) or "cpu" (tiny-skia). Decided once.
pub fn renderer(app_id: &str) -> &'static str {
    PICKED.get_or_init(|| {
        leave_gamescope_layer();
        let (pick, why) = pick_renderer(app_id);
        if pick == "cpu" {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
            eprintln!("hearth-ui: drawing with the CPU (tiny-skia): {why}");
        } else {
            eprintln!("hearth-ui: drawing with the graphics card if it starts (wgpu, else tiny-skia): {why}");
            start_watch(app_id);
        }
        pick
    })
}

/// Gamescope's Vulkan layer only works inside gamescope. Outside it (Desktop Mode, Server mode) a Hearth app drawing
/// with the graphics card was stopped by "Gamescope WSI Layer Error: CreateSwapchainKHR: Creating swapchain for
/// non-Gamescope swapchain" (the owner's Legion, Nov 29: Hearth Store and other apps, after Game Mode had set
/// ENABLE_GAMESCOPE_WSI for its games). So outside gamescope, before anything Vulkan starts, the layer is switched off
/// for this app only (the loader's own DISABLE_GAMESCOPE_WSI). Inside gamescope nothing changes.
fn leave_gamescope_layer() {
    // HEARTH_WM is Desktop Mode's (labwc's autostart exports it): a GAMESCOPE_WAYLAND_DISPLAY beside it is a leftover.
    let desktop = std::env::var("HEARTH_WM").map(|w| !w.is_empty()).unwrap_or(false);
    let in_gamescope = std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_lowercase().contains("gamescope")).unwrap_or(false)
        || (std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some() && !desktop);
    if !in_gamescope {
        std::env::set_var("DISABLE_GAMESCOPE_WSI", "1");
    }
}

/// Whether wgpu really started (its "Selected" adapter line was seen).
pub fn gpu_started() -> bool {
    GPU_SEEN.load(Ordering::Relaxed)
}

fn configured() -> Option<String> {
    if let Ok(v) = std::env::var("HEARTH_RENDERER") {
        if !v.trim().is_empty() {
            return Some(v.trim().to_lowercase());
        }
    }
    let home = std::env::var("XDG_CONFIG_HOME").ok().filter(|s| !s.is_empty()).or_else(|| std::env::var("HOME").ok().map(|h| format!("{h}/.config")))?;
    let t = std::fs::read_to_string(format!("{home}/hearth/apps-renderer")).ok()?;
    t.split_whitespace().next().map(|w| w.to_lowercase())
}

/// Whether there's a screen to open a window on: a Wayland or X display is named.
pub fn display_named(wayland: Option<&str>, x: Option<&str>) -> bool {
    wayland.is_some_and(|d| !d.trim().is_empty()) || x.is_some_and(|d| !d.trim().is_empty())
}

fn guard_mark(app_id: &str) -> Option<String> {
    let rt = std::env::var("XDG_RUNTIME_DIR").ok().filter(|s| !s.is_empty())?;
    Some(format!("{rt}/hearth-ui-gpu-starting-{}", app_id.replace('/', "_")))
}

/// A graphics card to draw with. A virtual machine's one (virtio) doesn't count: its OpenGL draws the apps' icons in the
/// wrong places or not at all (seen Dec 23, 2026: wgpu's instanced images on virgl), so the processor draws there.
fn has_render_node() -> bool {
    let nodes = std::fs::read_dir("/dev/dri").map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()).unwrap_or_default();
    nodes.iter().filter(|n| n.starts_with("renderD")).any(|n| {
        let driver = std::fs::read_link(format!("/sys/class/drm/{n}/device/driver")).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        real_card(&driver)
    })
}

/// Whether a render node's kernel driver (/sys/class/drm/renderD*/device/driver's target) is a real card's.
pub fn real_card(driver: &str) -> bool {
    !driver.rsplit('/').next().unwrap_or("").starts_with("virtio")
}

#[test]
fn a_virtual_machines_card_isnt_drawn_with() {
    assert!(!real_card("../../../../bus/pci/drivers/virtio-pci"));
    assert!(!real_card("../../../bus/virtio/drivers/virtio_gpu"));
    assert!(real_card("../../../../bus/pci/drivers/amdgpu"));
    assert!(real_card(""));
}

pub fn pick_renderer(app_id: &str) -> (&'static str, String) {
    if let Ok(b) = std::env::var("ICED_BACKEND") {
        if !b.trim().is_empty() {
            let cpu = b.trim().starts_with("tiny");
            return (if cpu { "cpu" } else { "gpu" }, format!("ICED_BACKEND={b}"));
        }
    }
    match configured().as_deref() {
        Some("cpu") | Some("tiny-skia") | Some("software") => return ("cpu", "chosen (HEARTH_RENDERER / apps-renderer)".into()),
        Some("gpu") | Some("wgpu") => return ("gpu", "chosen (HEARTH_RENDERER / apps-renderer)".into()),
        _ => {}
    }
    if !has_render_node() {
        return ("cpu", "no graphics card here (/dev/dri has no real card's render node)".into());
    }
    if let Some(m) = guard_mark(app_id) {
        if std::path::Path::new(&m).exists() {
            return ("cpu", "the last start with the graphics card ended early; the next sign-in tries it again".into());
        }
    }
    ("gpu", "this PC has a graphics card".into())
}

fn start_watch(app_id: &str) {
    // The adapter iced picks is logged by iced_wgpu ("Selected: AdapterInfo {..}"): a small logger shows that one line
    // (and warnings / errors from the graphics side), nothing else.
    let _ = log::set_boxed_logger(Box::new(GpuLog)).map(|_| log::set_max_level(log::LevelFilter::Info));
    let Some(mark) = guard_mark(app_id) else { return };
    // No screen to open on (started from a shell with no display, a remote shell): the start will fail, and not
    // because of the graphics card, so it leaves no mark (the owner's Dec 9 report: hearth-mods started that way
    // drew with the CPU on its next start).
    if !display_named(std::env::var("WAYLAND_DISPLAY").ok().as_deref(), std::env::var("DISPLAY").ok().as_deref()) {
        return;
    }
    let _ = std::fs::write(&mark, b"");
    // Closed normally within the 4 s: the mark goes too (a crash in the driver leaves it; so does a panic).
    let _ = MARK.set(mark.clone());
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        PANICKED.store(true, Ordering::Relaxed);
        prev(info)
    }));
    extern "C" fn at_exit() {
        if !PANICKED.load(Ordering::Relaxed) {
            if let Some(m) = MARK.get() {
                let _ = std::fs::remove_file(m);
            }
        }
    }
    unsafe {
        libc::atexit(at_exit);
    }
    // One short-lived thread: after 4 s the app has started; the mark goes (no thread is left running).
    let _ = std::thread::Builder::new().name("hearth-ui-gpu-guard".into()).stack_size(64 * 1024).spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        let _ = std::fs::remove_file(&mark);
        if !GPU_SEEN.load(Ordering::Relaxed) {
            eprintln!("hearth-ui: renderer: tiny-skia (the graphics card didn't start, so the CPU draws)");
        }
    });
}

struct GpuLog;

impl log::Log for GpuLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        let t = m.target();
        (t.starts_with("iced_wgpu") && m.level() <= log::Level::Info) || ((t.starts_with("wgpu") || t.starts_with("iced")) && m.level() <= log::Level::Warn)
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let msg = r.args().to_string();
        if r.target().starts_with("iced_wgpu") && r.level() == log::Level::Info {
            if let Some(rest) = msg.strip_prefix("Selected: ") {
                GPU_SEEN.store(true, Ordering::Relaxed);
                let one: String = rest.split_whitespace().collect::<Vec<_>>().join(" ");
                let field = |k: &str| one.split(&format!("{k}: ")).nth(1).map(|v| v.split(',').next().unwrap_or("").trim().trim_matches('"').to_string()).unwrap_or_default();
                eprintln!("hearth-ui: renderer: wgpu on {} ({}, {})", field("name"), field("backend"), field("device_type"));
            }
            return;
        }
        eprintln!("hearth-ui: {} {}: {}", r.level(), r.target(), msg.chars().take(300).collect::<String>());
    }
    fn flush(&self) {}
}

// ------------------------------------------------------------------ frames (CI's scroll measurement only)
// HEARTH_UI_FRAMES=FILE: the window's title bar carries a 1 px canvas that counts every frame drawn and writes the
// count to FILE (hearth-apps-rust-test.sh scrolls a long page for 3 s and reads it). Without it: nothing at all.
static FRAMES: AtomicU64 = AtomicU64::new(0);
static BENCH: OnceLock<Option<String>> = OnceLock::new();

pub fn bench() -> Option<&'static str> {
    BENCH.get_or_init(|| std::env::var("HEARTH_UI_FRAMES").ok().filter(|s| !s.is_empty())).as_deref()
}

pub fn frame_tick() {
    if let Some(p) = bench() {
        let n = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = std::fs::write(p, n.to_string());
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn a_start_with_no_screen_is_not_a_graphics_card_failure() {
        // the owner's Dec 9 report: hearth-mods started from a shell with no display left its "starting" mark, so
        // its next start drew with the CPU
        assert!(!display_named(None, None));
        assert!(!display_named(Some(""), Some("  ")));
        assert!(display_named(Some("wayland-0"), None));
        assert!(display_named(None, Some(":0")));
    }

    #[test]
    fn windows_fit_every_scale() {
        // 1080p at 150 %: 1280 x 720 points
        let (s, m, max) = fit((1840.0, 970.0), (1100.0, 700.0), Some((1280.0, 720.0)));
        assert_eq!(s, (1177.0, 662.0));
        assert!(m.0 <= s.0 && m.1 <= s.1, "smallest never bigger than the window");
        assert!(!max);
        // a handheld's 1280 x 800 at 200 %: 640 x 400 points, smaller than the app's smallest: maximized
        let (s, m, max) = fit((1840.0, 970.0), (1100.0, 700.0), Some((640.0, 400.0)));
        assert!(max && s.0 <= 640.0 && m.0 <= 640.0 && m.1 <= 400.0);
        // a 4K screen at 100 %: as asked
        assert_eq!(fit((1840.0, 970.0), (1100.0, 700.0), Some((3840.0, 2160.0))), ((1840.0, 970.0), (1100.0, 700.0), false));
        // not known: as asked
        assert_eq!(fit((1280.0, 800.0), (960.0, 620.0), None), ((1280.0, 800.0), (960.0, 620.0), false));
    }

    #[test]
    fn points_from_wlr_randr() {
        let v = serde_json::json!([
            {"name": "HDMI-A-1", "enabled": true, "scale": 1.0, "transform": "normal", "modes": [{"width": 3840, "height": 2160, "current": true}]},
            {"name": "eDP-1", "enabled": true, "scale": 1.5, "transform": "90", "modes": [{"width": 1920, "height": 1200, "current": true}]},
            {"name": "DP-2", "enabled": false, "scale": 1.0, "modes": [{"width": 800, "height": 600, "current": true}]}
        ]);
        assert_eq!(points_of(&v), Some((800.0, 1280.0)));
    }

    #[test]
    fn a_coolers_little_screen_never_sizes_a_window() {
        // the owner's PC (Dec 8, 2026): the 70 mm cooler screen first at 640 x 480, the 4K TV beside it
        let v = serde_json::json!([
            {"name": "DP-3", "enabled": true, "scale": 1.0, "transform": "normal", "make": "Corsair", "model": "LCD", "physical_size": {"width": 56, "height": 42}, "modes": [{"width": 640, "height": 480, "current": true}]},
            {"name": "HDMI-A-1", "enabled": true, "scale": 1.0, "transform": "normal", "make": "TCL", "model": "55S455", "physical_size": {"width": 1210, "height": 680}, "modes": [{"width": 3840, "height": 2160, "current": true}]}
        ]);
        assert_eq!(points_of(&v), Some((3840.0, 2160.0)));
        assert_eq!(fit((900.0, 760.0), (640.0, 480.0), points_of(&v)), ((900.0, 760.0), (640.0, 480.0), false), "Hearth Helper opens at its own size on the TV");
        // told by name when the screen doesn't say its size
        let named = serde_json::json!({"enabled": true, "model": "iCUE NAUTILUS LCD", "modes": [{"width": 480, "height": 480, "current": true}]});
        assert!(little_screen(&named));
        // a handheld's own 7 inch screen and a TV that says no size are real screens
        assert!(!little_screen(&serde_json::json!({"model": "Go S", "physical_size": {"width": 172, "height": 107}})));
        assert!(!little_screen(&serde_json::json!({"model": "TV", "physical_size": {"width": 0, "height": 0}})));
        // the only screen there is still counts, little or not
        let only = serde_json::json!([{"name": "DP-3", "enabled": true, "scale": 1.0, "physical_size": {"width": 56, "height": 42}, "modes": [{"width": 640, "height": 480, "current": true}]}]);
        assert_eq!(points_of(&only), Some((640.0, 480.0)));
    }
}
