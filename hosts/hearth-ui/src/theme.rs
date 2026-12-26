//! The person's chosen look, the same way Mantel's Theme.qml and theme/hearth-theme work it out:
//! the look (desktop.json "look", else Steam-style), dark or light ("mode", with Sunset), the sub theme ("subTheme",
//! subthemes.js's rules) and the accent ("accent", else the look's own; Steam-style's Sky on new installs).
//! The colours come from palettes.json: the system's (/usr/share/nimbus/desktop/theme/palettes.json), else the copy
//! built into the app. Reading only: an app never writes desktop.json.
//!
//! On Plasma the colours are the Global Theme's (see [`apps_theme_json`]).
//!
//! [`watch`] gives a stream that says when desktop.json, palettes.json or theme.json changed (inotify, no polling), so an open
//! app follows a new look at once and does nothing at all while nothing changes.

use iced::Color;
use serde_json::{Map, Value};
use std::path::PathBuf;

const BUILT_IN: &str = include_str!("../../linux/desktop/theme/palettes.json");
const TOKENS: [&str; 12] = ["bg", "bg2", "panel", "panel2", "panel3", "line", "text", "muted", "ember", "flame", "third", "ink"];

/// One look's colours, ready to draw with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pal {
    pub bg: Color,
    pub bg2: Color,
    pub panel: Color,
    pub panel2: Color,
    pub panel3: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub danger: Color,
    /// The accent in use (yours, the sub theme's or the look's own).
    pub accent: Color,
    /// Text on the accent.
    pub ink: Color,
    pub flame: Color,
    pub good: Color,
    pub warn: Color,
    pub dark: bool,
    /// The look's largest corner (0: none), and its windows' corner.
    pub corner: f32,
    pub window_corner: f32,
    /// How much rounder than Hearth's own look every corner is (1: as asked; the new Hearth look and the Android style,
    /// by their own "How round").
    pub round: f32,
    /// The colour of the room you're in when it gives the accent (Rooms; None: "My own accent", or the room has none).
    /// Apps that keep a colour of their own (the Hearth Store's orange) use this instead while it's there.
    pub room: Option<Color>,
}

impl Pal {
    /// Widget glass is available only in a window opened with see-through support.
    pub fn glass_alpha(&self) -> Option<f32> {
        (self.bg.a < 1.0).then_some(self.bg.a)
    }

    pub fn glass_surface(&self, tint: Color, ink: Color) -> Color {
        self.glass_alpha().map_or(tint, |alpha| readable_glass(tint, ink, alpha))
    }

    pub fn glass_rim(&self) -> Color {
        if self.round > 1.0 {
            return Self::a(self.text, 0.09); // the new Hearth look's: a rim only just lit
        }
        Self::a(Color::WHITE, if self.dark { 0.28 } else { 0.72 })
    }

    /// A corner of `r` px, capped by the look (Steam-style is square-ish).
    pub fn r(&self, r: f32) -> f32 {
        let r = r * self.round;
        if self.corner > 0.0 { r.min(self.corner.max(2.0)) } else { r }
    }
    /// `c` at this opacity.
    pub fn a(c: Color, a: f32) -> Color {
        Color { a, ..c }
    }
    /// Between two colours (0 = a, 1 = b).
    pub fn mix(a: Color, b: Color, t: f32) -> Color {
        Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
    }
    /// A row that's picked or hovered.
    pub fn sel(&self) -> Color {
        Pal::mix(self.panel2, self.accent, if self.dark { 0.22 } else { 0.16 })
    }
    pub fn hover(&self) -> Color {
        Pal::mix(self.bg2, self.text, 0.05)
    }
}

fn luminance(color: Color) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

pub(crate) fn contrast(a: Color, b: Color) -> f32 {
    let a = luminance(a);
    let b = luminance(b);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Keep the requested tint and use the requested alpha where the text can support it.
/// Test the whole range of possible blurred backdrops, including their intermediate luminances.
pub(crate) fn readable_glass(mut tint: Color, ink: Color, alpha: f32) -> Color {
    let extreme = if contrast(ink, Color::BLACK) >= contrast(ink, Color::WHITE) {
        Color::BLACK
    } else {
        Color::WHITE
    };
    while contrast(tint, ink) < 4.5 {
        tint = Pal::mix(tint, extreme, 0.15);
    }
    let worst = if luminance(ink) > luminance(tint) { Color::WHITE } else { Color::BLACK };
    let mut alpha = alpha;
    let readable = |alpha| {
        let back = luminance(Pal::mix(worst, tint, alpha));
        let ink = luminance(ink);
        if worst == Color::WHITE { ink + 0.05 >= 4.5 * (back + 0.05) }
        else { back + 0.05 >= 4.5 * (ink + 0.05) }
    };
    while !readable(alpha) && alpha < 1.0 {
        alpha = (alpha + 0.02).min(1.0);
    }
    Pal::a(tint, alpha)
}

pub fn hex(s: &str) -> Option<Color> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color::from_rgb8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn home() -> PathBuf {
    crate::paths::home()
}

/// ~/.local/share/nimbus/desktop.json (Mantel's Settings.qml and hearth-plasma-looks sync keep it).
pub fn desktop_json() -> PathBuf {
    std::env::var_os("HEARTH_DESKTOP_JSON").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("nimbus/desktop.json")
    })
}

/// ~/.config/nimbus/activities.json: Mantel's rooms (docs/ROOMS.md); the room you're in can give the accent its colour.
pub fn activities_json() -> PathBuf {
    std::env::var_os("HEARTH_ACTIVITIES_JSON").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("nimbus/activities.json")
    })
}

/// The colour of the room you're in (Rooms), unless desktop.json's roomAccent is "own" or the room has none.
pub fn room_color(d: &Map<String, Value>) -> Option<Color> {
    if d.get("roomAccent").and_then(Value::as_str) == Some("own") {
        return None;
    }
    let a = read_obj(&activities_json())?;
    let cur = a.get("current").and_then(Value::as_str).unwrap_or("default");
    a.get(&format!("act:{cur}")).and_then(|r| r.get("color")).and_then(Value::as_str).and_then(hex)
}

pub fn palettes_json() -> PathBuf {
    std::env::var_os("HEARTH_PALETTES").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/share/nimbus/desktop/theme/palettes.json"))
}

fn read_obj(p: &PathBuf) -> Option<Map<String, Value>> {
    match serde_json::from_slice::<Value>(&std::fs::read(p).ok()?).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

/// palettes.json as a map (the system's, else the copy built in): Settings › Personalization lists the looks from it.
pub fn palette_map() -> Map<String, Value> {
    palettes()
}

fn palettes() -> Map<String, Value> {
    let m = read_obj(&palettes_json()).unwrap_or_else(|| match serde_json::from_str::<Value>(BUILT_IN) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    });
    match read_obj(&wall_colors_json()) {
        Some(w) => from_wallpaper(m, &w),
        None => m,
    }
}

/// The new Hearth look's and the Android style's colors, worked out from the wallpaper by Mantel (rise.js, Theme.qml).
fn wall_colors_json() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    state.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")).join("nimbus/rise-colors.json")
}

/// `pal` with those two looks' colors from the wallpaper; anything that isn't a color there is left out.
fn from_wallpaper(mut pal: Map<String, Value>, wall: &Map<String, Value>) -> Map<String, Value> {
    for look in ["_rise", "_android"] {
        for mode in ["dark", "light"] {
            let Some(new) = wall.get(look).and_then(|l| l.get(mode)).and_then(Value::as_object) else { continue };
            let Some(old) = pal.get_mut(look).and_then(|l| l.get_mut(mode)).and_then(Value::as_object_mut) else { continue };
            for (k, v) in new {
                if v.as_str().is_some_and(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())) {
                    old.insert(k.clone(), v.clone());
                }
            }
        }
    }
    pal
}

fn s<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str {
    m.get(k).and_then(Value::as_str).unwrap_or("")
}

/// subthemes.js `list` + `find`: the sub theme in use, or None for the look's own colours.
fn sub_theme<'a>(pal: &'a Map<String, Value>, look: &str, id: &str) -> Option<&'a Map<String, Value>> {
    let l = pal.get(look)?.as_object()?;
    let own = l.get("subThemes")?.as_array()?;
    let mut list: Vec<&Map<String, Value>> = Vec::new();
    for x in own {
        if let Some(o) = x.as_object() {
            if o.get("id").and_then(Value::as_str).map(|i| !i.is_empty()).unwrap_or(false) {
                list.push(o);
            }
        }
    }
    if list.is_empty() {
        return None;
    }
    if let (Some(bw), Some(set)) = (l.get("blackWallpapers").and_then(Value::as_object), pal.get("blackSet").and_then(Value::as_array)) {
        for b in set {
            if let Some(o) = b.as_object() {
                if let Some(bid) = o.get("id").and_then(Value::as_str) {
                    if bw.contains_key(bid) {
                        list.push(o);
                    }
                }
            }
        }
    }
    let found = list.iter().position(|o| o.get("id").and_then(Value::as_str) == Some(id)).unwrap_or(0);
    let own_first = found == 0 || list[found].get("own").and_then(Value::as_bool) == Some(true);
    if own_first { None } else { Some(list[found]) }
}

fn minutes(t: &str, d: i64) -> i64 {
    let mut it = t.split(':');
    match (it.next().and_then(|h| h.parse::<i64>().ok()), it.next().and_then(|m| m.parse::<i64>().ok())) {
        (Some(h), Some(m)) if (0..24).contains(&h) && (0..60).contains(&m) => h * 60 + m,
        _ => d,
    }
}

fn local_minutes() -> i64 {
    // Local time without a time-zone database: libc's localtime_r.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return 12 * 60;
        }
        tm.tm_hour as i64 * 60 + tm.tm_min as i64
    }
}

static DEFAULT_LOOK: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// The look used when none is chosen (or the chosen one isn't in palettes.json): Steam-style, unless the program
/// says otherwise before its first `load` (Firehold's shell: Hearth's own warm look, the one its mockups are drawn in).
pub fn set_default_look(look: &'static str) {
    let _ = DEFAULT_LOOK.set(look);
}

/// ~/.config/hearth/theme.json: what Hearth's apps draw with. On Plasma, hearth-plasma-looks writes it from the Global
/// Theme and colours picked in System Settings ("source": "plasma"), so every Hearth app follows KDE's choice, Hearth's
/// looks and any other theme alike.
pub fn apps_theme_json() -> PathBuf {
    std::env::var_os("HEARTH_APPS_THEME").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("hearth/theme.json")
    })
}

fn on_plasma() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.split(':').any(|x| x.eq_ignore_ascii_case("KDE"))).unwrap_or(false)
        || std::env::var_os("HEARTH_APPS_THEME").is_some()
}

/// The look Plasma shows (theme.json written by hearth-plasma-looks), or None.
fn from_plasma() -> Option<Pal> {
    if !on_plasma() {
        return None;
    }
    let t = read_obj(&apps_theme_json())?;
    if s(&t, "source") != "plasma" {
        return None;
    }
    let c = t.get("colors")?.as_object()?;
    let g = |k: &str| c.get(k).and_then(Value::as_str).and_then(hex);
    let dark = s(&t, "mode") != "light";
    let bg = g("bg")?;
    let text = g("text")?;
    let accent = g("ember").or_else(|| g("accent"))?;
    let corner = t.get("corner").and_then(Value::as_f64).map(|v| v as f32).filter(|v| *v < 900.0).unwrap_or(0.0);
    Some(Pal {
        bg,
        bg2: g("bg2").unwrap_or(bg),
        panel: g("panel").unwrap_or(bg),
        panel2: g("panel2").unwrap_or(bg),
        panel3: g("panel3").unwrap_or(bg),
        line: g("line").unwrap_or_else(|| Pal::mix(bg, text, 0.18)),
        text,
        muted: g("muted").unwrap_or_else(|| Pal::mix(text, bg, 0.4)),
        danger: g("danger").unwrap_or_else(|| hex(if dark { "#ff7a6e" } else { "#c9363b" }).unwrap()),
        accent,
        ink: g("ink").unwrap_or(Color::WHITE),
        flame: g("flame").unwrap_or(accent),
        good: if dark { hex("#7fe0a4").unwrap() } else { hex("#1f8a4c").unwrap() },
        warn: if dark { hex("#f2c14e").unwrap() } else { hex("#a86a00").unwrap() },
        dark,
        corner,
        window_corner: t.get("radius").and_then(Value::as_f64).map(|v| v as f32).unwrap_or(10.0),
        round: 1.0,
        room: None,
    })
}

// ------------------------------------------------------------------ Liquid Glass on Firebox
// The owner, Dec 12, 2026: "need the full see-through like liquid glass lol, so one app can see the other app behind
// it". With the Glass look, on Firebox (Hearth's compositor, hosts/firebox), an app's window is see-through: its
// background is the look's colour at the alpha Settings › Personalization › Glass › See through gives (desktop.json
// glassClear: 0 frosted .. 100 clear, Mantel's Theme.seeAlpha), and Firebox blurs the windows behind it by itself (its
// automatic glass for app ids starting "hearth-", as strong as Glass › Blur). Never while the glass is solid (Panel
// transparency Solid, Reduce see-through, Solid glass on battery while on battery) nor on stock labwc or any other
// desktop: then everything is as before. Only a window made see-through when it opened ([`crate::app::window`]) is
// drawn so: an opaque window never gets colours with alpha.

static SEE_THROUGH_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window was opened see-through (app::window): the look may use alpha from now on.
pub fn mark_see_through_window() {
    SEE_THROUGH_WINDOW.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// On battery right now: a laptop's or handheld's own battery discharging (HEARTH_POWER_SUPPLY for tests).
pub fn on_battery() -> bool {
    let root = std::env::var_os("HEARTH_POWER_SUPPLY").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/sys/class/power_supply"));
    let Ok(rd) = std::fs::read_dir(&root) else { return false };
    rd.flatten().any(|e| {
        let read = |f: &str| std::fs::read_to_string(e.path().join(f)).unwrap_or_default().trim().to_string();
        read("type") == "Battery" && read("scope") != "Device" && read("status") == "Discharging"
    })
}

/// Firebox is the compositor running now: its process from nimbus-session's $XDG_RUNTIME_DIR/firebox.pid (red flag 18:
/// checked, never assumed), or HEARTH_FIREBOX_RUNNING=1 (tests and CI's pictures).
pub fn firebox_running() -> bool {
    if let Some(v) = std::env::var_os("HEARTH_FIREBOX_RUNNING") {
        return v == "1";
    }
    // the compositor that started this app's desktop (labwc's LABWC_PID, which Firebox sets too): its own process name
    for v in ["HEARTH_DESKTOP_PID", "LABWC_PID"] {
        if let Some(pid) = std::env::var(v).ok().and_then(|p| p.trim().parse::<u32>().ok()) {
            if std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim() == "firebox").unwrap_or(false) {
                return true;
            }
        }
    }
    let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") else { return false };
    std::fs::read_to_string(PathBuf::from(run).join("firebox.pid"))
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(|pid| PathBuf::from(format!("/proc/{pid}")).exists())
        .unwrap_or(false)
}

/// Glass, the material, is on (Mantel 1.18.24's split, the same rule as Theme.glassOn): your own choice
/// (glassMaterial "on" / "off"), else the Glass look's own or the Liquid Glass layout's (barLayout "liquid").
pub fn glass_on(material: &str, look: &str, bar_layout: &str) -> bool {
    match material {
        "on" => true,
        "off" => false,
        _ => look == "glass" || bar_layout == "liquid",
    }
}

/// The see-through alpha for the look's background now (Some: see-through, as Mantel's Theme.seeThrough), or None.
pub fn see_through_alpha(d: &Map<String, Value>) -> Option<f32> {
    // the new Hearth look and the Android style are glass by themselves (their own See-through switch is Reduce see-through)
    let own = whole_shape(s(d, "look")) && s(d, "glassMaterial") != "off";
    if !(own || glass_on(s(d, "glassMaterial"), s(d, "look"), s(d, "barLayout"))) || s(d, "panelGlass") == "solid" || d.get("reduceSeeThrough").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    if d.get("glassBattery").and_then(Value::as_bool) == Some(true) && on_battery() {
        return None;
    }
    if !firebox_running() {
        return None;
    }
    let clear = d.get("glassClear").and_then(Value::as_f64).unwrap_or(50.0).clamp(0.0, 100.0) as f32;
    Some(see_alpha(clear))
}

/// Mantel's Theme.seeAlpha: 0.9 at frosted (0) down to 0.4 at clear (100), never under 0.35 or over 0.92.
pub fn see_alpha(clear: f32) -> f32 {
    (0.9 - clear / 100.0 * 0.5).clamp(0.35, 0.92)
}

/// Liquid Glass inside a window (Hearth Forge, the owner, Dec 20, 2026: "i like the liquid glass aproach", "lets do it"):
/// panels floating over the app's own content (Forge's model fills its window and the controls float over it) are
/// see-through glass at this opacity while Glass is on (glassMaterial, the Glass look or the Liquid Glass layout) and
/// not made solid (Panel transparency Solid, Reduce see-through, Solid glass on battery while on battery); None: solid
/// panels. Unlike [`see_through_alpha`] it needs no Firebox: what shows through is the app's own content, not the
/// desktop. See through (glassClear 0 frosted .. 100 clear) gives 0.92 .. 0.62; the text stays readable whatever is
/// under it ([`readable_glass`] raises it where needed).
pub fn panel_glass_alpha(d: &Map<String, Value>) -> Option<f32> {
    if !glass_on(s(d, "glassMaterial"), s(d, "look"), s(d, "barLayout")) || s(d, "panelGlass") == "solid" || d.get("reduceSeeThrough").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    if d.get("glassBattery").and_then(Value::as_bool) == Some(true) && on_battery() {
        return None;
    }
    let clear = d.get("glassClear").and_then(Value::as_f64).unwrap_or(50.0).clamp(0.0, 100.0) as f32;
    Some((0.92 - clear / 100.0 * 0.3).clamp(0.62, 0.92))
}

/// [`panel_glass_alpha`] for the person's settings now (KDE Plasma's colours: solid).
pub fn panel_glass() -> Option<f32> {
    if from_plasma().is_some() {
        return None;
    }
    panel_glass_alpha(&read_obj(&desktop_json()).unwrap_or_default())
}

/// A glass panel's colour over the app's own content: `tint` at `alpha`, raised where `ink` would be hard to read.
pub fn panel_glass_colour(tint: Color, ink: Color, alpha: Option<f32>) -> Color {
    let solid = Color { a: 1.0, ..tint };
    match alpha {
        Some(a) => readable_glass(solid, ink, a),
        None => solid,
    }
}

/// Whether a window opening now should be see-through (app::window asks once, before it opens).
pub fn see_through_now() -> bool {
    if from_plasma().is_some() {
        return false;
    }
    see_through_alpha(&read_obj(&desktop_json()).unwrap_or_default()).is_some()
}

/// The look's colours with the see-through alpha on the window's own background colours.
fn with_see_through(mut p: Pal, a: f32) -> Pal {
    p.bg.a = a;
    p.bg2.a = a;
    // panels a little more solid than the window, so cards stay readable
    p.panel.a = (a + 0.08).min(1.0);
    p
}

/// The desktop every Hearth app dresses as (Settings › Personalization › Themes, its "Files, Settings and every Hearth
/// app" part: desktop.json "appSet"): the window's buttons, its title and its lists. Hearth: as each app draws itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Os {
    #[default]
    Hearth,
    Windows,
    Mac,
    Gnome,
    Plasma,
    /// The new Hearth look (mantel-rise.md) and the Android style (android-style.md)
    Rise,
    Android,
}

/// A window's own buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinBtn {
    Minimize,
    Maximize,
    Close,
}

static OS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Which buttons are at the left and at the right end (desktop.json "windowButtons": GNOME's Tweaks changes it too).
static BUTTONS: std::sync::Mutex<Option<(Vec<WinBtn>, Vec<WinBtn>)>> = std::sync::Mutex::new(None);

fn os_named(v: &str) -> Os {
    match v {
        "windows11" => Os::Windows,
        "macos" => Os::Mac,
        "gnome" => Os::Gnome,
        "plasma" => Os::Plasma,
        "rise" => Os::Rise,
        "android" => Os::Android,
        _ => Os::Hearth,
    }
}

/// labwc's titlebar text ("close,iconify,max:" or "icon:iconify,max,close") as the two ends; Close is never missing.
fn buttons_of(v: &str, os: Os) -> (Vec<WinBtn>, Vec<WinBtn>) {
    let side = |t: &str| -> Vec<WinBtn> {
        t.split(',')
            .filter_map(|x| match x.trim() {
                "iconify" => Some(WinBtn::Minimize),
                "max" => Some(WinBtn::Maximize),
                "close" => Some(WinBtn::Close),
                _ => None,
            })
            .collect()
    };
    let (mut l, mut r) = v.split_once(':').map(|(a, b)| (side(a), side(b))).unwrap_or_default();
    if !l.contains(&WinBtn::Close) && !r.contains(&WinBtn::Close) {
        match os {
            Os::Mac => l = vec![WinBtn::Close, WinBtn::Minimize, WinBtn::Maximize],
            Os::Gnome => r = vec![WinBtn::Close],
            _ => r = vec![WinBtn::Minimize, WinBtn::Maximize, WinBtn::Close],
        }
    }
    (l, r)
}

fn note_os(d: &Map<String, Value>) {
    let os = os_named(s(d, "appSet"));
    OS.store(os as u8, std::sync::atomic::Ordering::Relaxed);
    // a whole theme's font, only while its "Icons, pointer and fonts" part is on (desktop.json iconSet)
    crate::desk::note_font(if s(d, "iconSet").is_empty() { "" } else { s(d, "fontFamily") }, os);
    if let Ok(mut b) = BUTTONS.lock() {
        *b = (os != Os::Hearth).then(|| buttons_of(s(d, "windowButtons"), os));
    }
}

/// The desktop this app dresses as now (kept from the last [`load`]).
pub fn os() -> Os {
    match OS.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Os::Windows,
        2 => Os::Mac,
        3 => Os::Gnome,
        4 => Os::Plasma,
        5 => Os::Rise,
        6 => Os::Android,
        _ => Os::Hearth,
    }
}

/// The window's buttons at the left and the right end; None: Hearth's own, where each app has them.
pub fn window_buttons() -> Option<(Vec<WinBtn>, Vec<WinBtn>)> {
    BUTTONS.lock().ok().and_then(|b| b.clone())
}

/// The look as it is now.
pub fn load() -> Pal {
    note_os(&read_obj(&desktop_json()).unwrap_or_default());
    let p = load_solid();
    if SEE_THROUGH_WINDOW.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(a) = see_through_alpha(&read_obj(&desktop_json()).unwrap_or_default()) {
            return with_see_through(p, a);
        }
    }
    p
}

fn load_solid() -> Pal {
    if let Some(p) = from_plasma() {
        return p;
    }
    let pal = palettes();
    let d = read_obj(&desktop_json()).unwrap_or_default();
    let mut look = s(&d, "look").to_string();
    if !pal.get(&look).map(Value::is_object).unwrap_or(false) || (look.starts_with('_') && pal[&look].get("whole").and_then(Value::as_bool) != Some(true)) || look == "accents" || look == "blackSet" {
        look = DEFAULT_LOOK.get().copied().filter(|l| pal.get(*l).map(Value::is_object).unwrap_or(false)).unwrap_or("steam").into();
    }
    // Sunset: light between sunsetLight and sunsetDark (never written; Settings.mode stays as it is).
    let mut mode = if s(&d, "mode") == "light" { "light" } else { "dark" };
    if d.get("sunset").and_then(Value::as_bool) == Some(true) {
        let (a, b, m) = (minutes(s(&d, "sunsetLight"), 420), minutes(s(&d, "sunsetDark"), 1170), local_minutes());
        let light = if a <= b { m >= a && m < b } else { m >= a || m < b };
        mode = if light { "light" } else { "dark" };
    }
    let empty = Map::new();
    let l = pal.get(&look).and_then(Value::as_object).unwrap_or(&empty);
    let base = l.get(mode).and_then(Value::as_object).unwrap_or(&empty);
    let base_dark = l.get("dark").and_then(Value::as_object).unwrap_or(&empty);
    let sub = sub_theme(&pal, &look, s(&d, "subTheme"));
    let pick = |k: &str, fallback: &str| -> Color {
        if let Some(st) = sub {
            if TOKENS.contains(&k) {
                if let Some(c) = st.get(mode).and_then(Value::as_object).and_then(|m| m.get(k)).and_then(Value::as_str).and_then(hex) {
                    return c;
                }
            }
        }
        base.get(k).and_then(Value::as_str).and_then(hex).unwrap_or_else(|| hex(fallback).unwrap())
    };
    let dark = mode == "dark";
    let ember = pick("ember", "#ff8a3d");
    let room = room_color(&d);
    let chosen = room.or_else(|| hex(s(&d, "accent")));
    let defaults_gen = d.get("defaults").and_then(Value::as_i64).unwrap_or(0);
    let sky = look == "steam" && sub.is_none() && defaults_gen >= 2;
    let accent = chosen.unwrap_or(if sky { hex("#66c0f4").unwrap() } else { ember });
    let ink = match (sub, chosen) {
        (Some(st), None) => st.get(mode).and_then(Value::as_object).and_then(|m| m.get("ink")).and_then(Value::as_str).and_then(hex),
        _ => None,
    }
    .unwrap_or_else(|| {
        let lum = accent.r * 0.2126 + accent.g * 0.7152 + accent.b * 0.0722;
        if lum > 0.45 {
            base_dark.get("ink").and_then(Value::as_str).and_then(hex).unwrap_or(Color::from_rgb8(0x2a, 0x12, 0x06))
        } else {
            Color::WHITE
        }
    });
    let num = |k: &str, d: f32| l.get(k).and_then(Value::as_f64).map(|v| v as f32).unwrap_or(d);
    let p = Pal {
        bg: pick("bg", "#171a21"),
        bg2: pick("bg2", "#1b2838"),
        panel: pick("panel", "#1e2633"),
        panel2: pick("panel2", "#24303f"),
        panel3: pick("panel3", "#2a475e"),
        line: pick("line", "#32404f"),
        text: pick("text", "#dce5ed"),
        muted: pick("muted", "#8f98a0"),
        danger: pick("danger", if dark { "#ff7a6e" } else { "#c9363b" }),
        accent,
        ink,
        flame: pick("flame", "#ffd166"),
        good: if dark { hex("#7fe0a4").unwrap() } else { hex("#1f8a4c").unwrap() },
        warn: if dark { hex("#f2c14e").unwrap() } else { hex("#a86a00").unwrap() },
        dark,
        corner: num("corner", 0.0),
        window_corner: num("windowCorner", 10.0),
        round: 1.0,
        room,
    };
    if whole_shape(&look) { shaped(p, &d) } else { p }
}

fn whole_shape(look: &str) -> bool {
    matches!(look, "_rise" | "_android")
}

/// The new Hearth look's and the Android style's windows (docs/mockups/mantel-rise, android-style): the window is the
/// glass, the cards on it darker (rise.js "s" and "k"; palettes.json has them the other way round, for Mantel's own
/// panels), and every corner is rounder, by the look's own How round (desktop.json riseRound, 78 as drawn).
fn shaped(mut p: Pal, d: &Map<String, Value>) -> Pal {
    if p.dark {
        let (s, k) = (p.panel, p.bg);
        p.bg = s;
        p.bg2 = Pal::mix(s, k, 0.25);
        p.panel = Pal::mix(s, k, 0.5);
    }
    let round = d.get("riseRound").and_then(Value::as_f64).filter(|v| (0.0..=100.0).contains(v)).unwrap_or(78.0) as f32;
    p.round = 1.0 + 2.0 * (round / 78.0).min(1.25);
    p
}

/// A stream that yields () when the look may have changed: desktop.json or palettes.json was written. One blocked
/// thread reading inotify; nothing runs while nothing changes. A folder that isn't there yet is looked for again
/// once a minute (only until it's there).
pub fn watch() -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = std::thread::Builder::new().name("hearth-ui-theme".into()).stack_size(64 * 1024).spawn(move || watch_loop(tx));
    rx
}

fn watch_loop(tx: futures::channel::mpsc::UnboundedSender<()>) {
    let files = [desktop_json(), palettes_json(), apps_theme_json(), activities_json(), wall_colors_json()];
    loop {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return;
        }
        let mut names: Vec<String> = Vec::new();
        let mut watched = 0;
        for f in &files {
            let (Some(dir), Some(name)) = (f.parent(), f.file_name()) else { continue };
            names.push(name.to_string_lossy().to_string());
            let c = std::ffi::CString::new(dir.to_string_lossy().as_bytes()).unwrap_or_default();
            let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_DELETE;
            if unsafe { libc::inotify_add_watch(fd, c.as_ptr(), mask) } >= 0 {
                watched += 1;
            }
        }
        let all = watched == files.len();
        if watched == 0 {
            unsafe { libc::close(fd) };
            std::thread::sleep(std::time::Duration::from_secs(60));
            continue;
        }
        let mut buf = [0u8; 4096];
        loop {
            // A folder that's missing is looked for again in a minute: poll() with a timeout only then.
            let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let r = unsafe { libc::poll(&mut pfd, 1, if all { -1 } else { 60_000 }) };
            if r == 0 {
                break; // look for the missing folder again
            }
            if r < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                unsafe { libc::close(fd) };
                return;
            }
            let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                continue;
            }
            let mut i = 0usize;
            let mut hit = false;
            let head = std::mem::size_of::<libc::inotify_event>();
            while i + head <= n as usize {
                let len = u32::from_ne_bytes([buf[i + 12], buf[i + 13], buf[i + 14], buf[i + 15]]) as usize;
                let name_bytes = &buf[i + head..(i + head + len).min(n as usize)];
                let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_string();
                if names.iter().any(|x| *x == name) {
                    hit = true;
                }
                i += head + len;
            }
            if hit && tx.unbounded_send(()).is_err() {
                unsafe { libc::close(fd) };
                return;
            }
        }
        unsafe { libc::close(fd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wallpapers_colors_go_only_where_they_belong() {
        let pal: Map<String, Value> = serde_json::from_str(BUILT_IN).unwrap();
        let wall: Map<String, Value> = serde_json::from_str(r##"{"_rise": {"dark": {"ember": "#123456", "bg": "red", "glass": 0.1}}, "hearth": {"dark": {"ember": "#000000"}}}"##).unwrap();
        let got = from_wallpaper(pal.clone(), &wall);
        assert_eq!(got["_rise"]["dark"]["ember"], "#123456");
        assert_eq!(got["_rise"]["dark"]["bg"], pal["_rise"]["dark"]["bg"]);
        assert_eq!(got["hearth"], pal["hearth"]);
        assert_eq!(got["_android"], pal["_android"]);
    }

    #[test]
    fn each_desktops_window_buttons() {
        use WinBtn::*;
        assert_eq!(buttons_of("close,iconify,max:", Os::Mac), (vec![Close, Minimize, Maximize], vec![]));
        assert_eq!(buttons_of("icon:iconify,max,close", Os::Windows), (vec![], vec![Minimize, Maximize, Close]));
        assert_eq!(buttons_of("", Os::Gnome), (vec![], vec![Close]), "GNOME's own: only Close");
        assert_eq!(buttons_of(":iconify", Os::Plasma).1, vec![Minimize, Maximize, Close], "a window can always be closed");
        assert_eq!(os_named(""), Os::Hearth);
    }

    #[test]
    fn solid_widget_styles_match_the_previous_styles() {
        use iced::widget::{pick_list, text_input};

        let p = load_solid();
        let theme = iced::Theme::Dark;
        let surface = crate::ui::surface(p, p.panel, 10.0, Some((p.line, 1.0)))(&theme);
        let solid = crate::ui::boxed(p.panel, 10.0, Some((p.line, 1.0)))(&theme);
        assert_eq!(surface.background, solid.background);
        assert_eq!(surface.border, solid.border);
        assert_eq!(crate::ui::field_style(p)(&theme, text_input::Status::Active),
                   text_input::default(&theme, text_input::Status::Active));
        assert_eq!(crate::ui::dropdown_style(p)(&theme, pick_list::Status::Active),
                   pick_list::default(&theme, pick_list::Status::Active));
        assert_eq!(crate::ui::menu_style(p)(&theme), iced::overlay::menu::default(&theme));
    }

    #[test]
    fn see_through_widgets_use_translucent_tints_and_light_rims() {
        use iced::widget::{pick_list, text_input};

        let mut p = with_see_through(load_solid(), 0.9);
        p.dark = true;
        p.panel = Color::BLACK;
        p.text = Color::WHITE;
        p.muted = Color::WHITE;
        let theme = iced::Theme::Dark;
        let expected = iced::Background::Color(Pal::a(Color::BLACK, 0.9));
        let card = crate::ui::surface(p, p.panel, 10.0, Some((p.line, 1.0)))(&theme);
        let field = crate::ui::field_style(p)(&theme, text_input::Status::Active);
        let dropdown = crate::ui::dropdown_style(p)(&theme, pick_list::Status::Active);
        let menu = crate::ui::menu_style(p)(&theme);
        assert_eq!(card.background, Some(expected));
        for (background, border) in [
            (card.background.unwrap(), card.border),
            (field.background, field.border),
            (dropdown.background, dropdown.border),
            (menu.background, menu.border),
        ] {
            assert_eq!(background, expected);
            assert_eq!(border.color, p.glass_rim());
            assert_eq!(border.width, 1.0);
        }
    }

    #[test]
    fn widget_glass_retains_alpha_when_readable_and_strengthens_it_when_needed() {
        let p = load_solid();
        assert_eq!(p.glass_alpha(), None);
        assert_eq!(p.glass_surface(p.panel, p.text), p.panel);
        let p = with_see_through(p, 0.4);
        assert_eq!(p.glass_alpha(), Some(0.4));
        let tint = readable_glass(Color::BLACK, Color::WHITE, 0.4);
        assert!(tint.a > 0.4 && tint.a < 1.0);
        assert!(contrast(Pal::mix(Color::WHITE, tint, tint.a), Color::WHITE) >= 4.5);
        assert_eq!(readable_glass(Color::BLACK, Color::WHITE, 0.9).a, 0.9);
    }

    #[test]
    fn see_through_only_with_glass_on_firebox_and_never_when_solid() {
        let m = |j: &str| match serde_json::from_str::<Value>(j).unwrap() { Value::Object(m) => m, _ => Map::new() };
        std::env::set_var("HEARTH_POWER_SUPPLY", "/nonexistent-power");
        std::env::set_var("HEARTH_FIREBOX_RUNNING", "1");
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass"}"#)), Some(see_alpha(50.0)));
        assert!((see_through_alpha(&m(r#"{"look": "glass", "glassClear": 100}"#)).unwrap() - 0.4).abs() < 1e-4);
        assert!((see_through_alpha(&m(r#"{"look": "glass", "glassClear": 0}"#)).unwrap() - 0.9).abs() < 1e-4);
        assert_eq!(see_through_alpha(&m(r#"{"look": "hearth"}"#)), None, "glass off");
        // the split (Mantel 1.18.24): Glass on the classic bar of any look sees through; Glass off never does
        assert!(see_through_alpha(&m(r#"{"look": "hearth", "glassMaterial": "on"}"#)).is_some());
        assert!(see_through_alpha(&m(r#"{"look": "hearth", "barLayout": "liquid"}"#)).is_some());
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass", "glassMaterial": "off"}"#)), None);
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass", "panelGlass": "solid"}"#)), None);
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass", "reduceSeeThrough": true}"#)), None);
        // Solid glass on battery: solid only while on battery
        let d = tempfile::tempdir().unwrap();
        let bat = d.path().join("BAT0");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(bat.join("type"), "Battery\n").unwrap();
        std::fs::write(bat.join("scope"), "System\n").unwrap();
        std::fs::write(bat.join("status"), "Discharging\n").unwrap();
        std::env::set_var("HEARTH_POWER_SUPPLY", d.path());
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass", "glassBattery": true}"#)), None);
        std::fs::write(bat.join("status"), "Charging\n").unwrap();
        assert!(see_through_alpha(&m(r#"{"look": "glass", "glassBattery": true}"#)).is_some());
        // stock labwc (the fallback): the wallpaper-only glass, nothing see-through
        std::env::set_var("HEARTH_FIREBOX_RUNNING", "0");
        assert_eq!(see_through_alpha(&m(r#"{"look": "glass"}"#)), None);
        std::env::remove_var("HEARTH_FIREBOX_RUNNING");
        std::env::remove_var("HEARTH_POWER_SUPPLY");
    }

    #[test]
    fn panel_glass_follows_glass_and_reduce_see_through_without_firebox() {
        let m = |j: &str| match serde_json::from_str::<Value>(j).unwrap() { Value::Object(m) => m, _ => Map::new() };
        std::env::set_var("HEARTH_POWER_SUPPLY", "/nonexistent-power");
        std::env::set_var("HEARTH_FIREBOX_RUNNING", "0");
        // no Firebox needed: the glass shows the app's own content
        assert!((panel_glass_alpha(&m(r#"{"look": "glass"}"#)).unwrap() - 0.77).abs() < 1e-4);
        assert!((panel_glass_alpha(&m(r#"{"look": "glass", "glassClear": 100}"#)).unwrap() - 0.62).abs() < 1e-4);
        assert!((panel_glass_alpha(&m(r#"{"look": "glass", "glassClear": 0}"#)).unwrap() - 0.92).abs() < 1e-4);
        assert!(panel_glass_alpha(&m(r#"{"look": "hearth", "glassMaterial": "on"}"#)).is_some());
        assert!(panel_glass_alpha(&m(r#"{"look": "hearth", "barLayout": "liquid"}"#)).is_some());
        assert_eq!(panel_glass_alpha(&m(r#"{"look": "hearth"}"#)), None, "Glass off: solid panels");
        assert_eq!(panel_glass_alpha(&m(r#"{"look": "glass", "glassMaterial": "off"}"#)), None);
        assert_eq!(panel_glass_alpha(&m(r#"{"look": "glass", "panelGlass": "solid"}"#)), None);
        assert_eq!(panel_glass_alpha(&m(r#"{"look": "glass", "reduceSeeThrough": true}"#)), None, "Reduce see-through: solid");
        // readable over anything: white text never sits on glass too clear to read it
        let c = panel_glass_colour(Color::from_rgb(0.1, 0.1, 0.12), Color::WHITE, Some(0.62));
        assert!(c.a >= 0.62 && contrast(Pal::mix(Color::WHITE, Color { a: 1.0, ..c }, c.a), Color::WHITE) >= 4.5);
        assert_eq!(panel_glass_colour(Color::from_rgba(0.1, 0.1, 0.12, 0.5), Color::WHITE, None).a, 1.0, "solid is solid");
        std::env::remove_var("HEARTH_FIREBOX_RUNNING");
        std::env::remove_var("HEARTH_POWER_SUPPLY");
    }

    #[test]
    fn steam_is_the_default_and_hearth_reads_its_own() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("desktop.json");
        std::env::set_var("HEARTH_DESKTOP_JSON", &p);
        std::env::set_var("HEARTH_PALETTES", d.path().join("none.json"));
        let steam = load();
        assert_eq!(steam.bg, hex("#171a21").unwrap());
        std::fs::write(&p, r##"{"look": "hearth", "mode": "dark", "accent": "#00ff00"}"##).unwrap();
        std::env::set_var("HEARTH_ACTIVITIES_JSON", p.with_extension("none"));
        let h = load();
        assert_eq!(h.bg, hex("#0f0b09").unwrap());
        assert_eq!(h.accent, hex("#00ff00").unwrap());
        std::fs::write(&p, r##"{"look": "steam", "mode": "light"}"##).unwrap();
        assert!(!load().dark);
        std::fs::write(&p, "not json").unwrap();
        assert_eq!(load().bg, hex("#171a21").unwrap(), "a broken file reads as the defaults, and is never written");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "not json");
        // Rooms: the room you're in gives the accent, unless "My own accent" (roomAccent "own") or it has none.
        let acts = d.path().join("activities.json");
        std::env::set_var("HEARTH_ACTIVITIES_JSON", &acts);
        std::fs::write(&acts, r##"{"current": "c1", "act:c1": {"name": "Couch", "color": "#f2b01e"}}"##).unwrap();
        std::fs::write(&p, r##"{"look": "hearth", "accent": "#00ff00"}"##).unwrap();
        assert_eq!(load().accent, hex("#f2b01e").unwrap());
        assert_eq!(load().room, hex("#f2b01e"), "the room's colour is told apart (the Store's own orange gives way to it)");
        std::fs::write(&p, r##"{"look": "hearth", "accent": "#00ff00", "roomAccent": "own"}"##).unwrap();
        assert_eq!(load().accent, hex("#00ff00").unwrap());
        assert_eq!(load().room, None);
        std::fs::write(&acts, r##"{"current": "default"}"##).unwrap();
        std::fs::write(&p, r##"{"look": "hearth", "accent": "#00ff00"}"##).unwrap();
        assert_eq!(load().accent, hex("#00ff00").unwrap(), "Desk, with no colour of its own, keeps yours");
    }
}
