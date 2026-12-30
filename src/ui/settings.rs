//! Lumen Settings: a built-in settings window in the style of Windows 10's,
//! drawn with Material You colours.

use std::{path::PathBuf, time::Instant};

use resvg::tiny_skia::Pixmap;
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use super::{
    Hit, Layer, Ui,
    canvas::{Align, Canvas, Symbol, Weight},
    default_apps::{self, CATEGORIES},
    hash_of,
};
use crate::{render::LumenElement, theme::Color};

const CARD_W: i32 = 980;
const CARD_H: i32 = 660;
const NAV_W: f32 = 250.0;
const ROW_H: f32 = 68.0;
const TITLE_H: f32 = 44.0;
const PICKER_W: f32 = 240.0;
const MENU_ITEM_H: f32 = 36.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn test_default_apps() -> Vec<default_apps::CategoryApps> {
        CATEGORIES.iter().map(|_| default_apps::CategoryApps {
            options: ["Notepad", "VLC media player", "Chromium"].map(|name| default_apps::Choice {
                id: format!("{name}.desktop"), name: name.into(),
            }).to_vec(),
            current: Some(1),
        }).collect()
    }

    fn fixture(dark: bool, accent: Color, page: Page) -> (Ui, SettingsView) {
        let config = crate::config::Config::default();
        // Construct directly: rendering tests must not export a host palette.
        let theme = crate::theme::Theme {
            palette: crate::theme::Palette::windows(accent, dark),
            seed: accent, dark, radius: 12.0, wallpaper: None,
        };
        let mut ui = Ui::new(&config, &theme);
        ui.settings = Some(SettingsState {
            page, opened_at: Instant::now(), drag: None, offset: (0, 0), moving: None,
            wallpapers: vec![(None, None)], default_apps: test_default_apps(), menu: None,
        });
        let view = SettingsView {
            output_name: "DP-1".into(),
            output_desc: "MSI MAG 272U X24 · DisplayPort monitor".into(),
            mode: "3840 × 2160 · 240 Hz".into(), scale_index: 4,
            hdr_capable: true, hdr_on: true, sdr_white: 250, brightness: Some(60),
            vrr_capable: true, vrr_mode: 1, vrr_active: true,
            dark, animations: true, scheme: 0, accent: 1, wallpaper: None,
            natural_scroll: false, tap_to_click: true, accel: 0, accel_flat: true, scroll_speed: 10,
            gpu: "Test renderer".into(),
            audio: AudioView::default(),
        };
        (ui, view)
    }

    #[test]
    fn scale_choices_are_below_monitor_label_and_hit_test_matches() {
        let (ui, view) = fixture(false, Color::from_u8(0, 120, 215), Page::Display);
        for width in [800, 1024, 1920] {
            let output = Rectangle::from_size((width, 1080).into());
            let card = ui.settings_card(output);
            let (cx, cw) = Ui::content_geometry(card);
            let row = ui.rows(&view, Page::Display).remove(0);
            let y = TITLE_H + 72.0;
            let rects = ui.control_rects(&row.control, y, cx, cw, row.height);
            assert_eq!(rects.len(), SCALES.len());
            for (i, (rect, _)) in rects.iter().enumerate() {
                assert!(rect.loc.y >= y + 58.0);
                assert!(rect.loc.y + rect.size.h <= y + row.height - 12.0);
                assert!(rect.loc.x >= cx + 32.0);
                assert!(rect.loc.x + rect.size.w <= cx + cw - 32.0);
                let pos = card.loc.to_f64() + Point::from((
                    (rect.loc.x + rect.size.w / 2.0) as f64,
                    (rect.loc.y + rect.size.h / 2.0) as f64,
                ));
                assert!(matches!(ui.settings_hit(output, pos, &view),
                    Some(Hit::Setting(SetHit::Choice(ChoiceId::Scale, index))) if index == i));
            }
        }
    }

    #[test]
    fn rendered_toggle_uses_exact_accent_pixels_in_light_and_dark() {
        for dark in [false, true] {
            for hex in ["#0078d7", "#ffb900", "#b146c2"] {
                let accent = Color::from_hex(hex).unwrap();
                let (mut ui, view) = fixture(dark, accent, Page::Personalization);
                let card = Rectangle::from_size((980, 660).into());
                let (cx, cw) = Ui::content_geometry(card);
                let mut y = TITLE_H + 72.0;
                for row in ui.rows(&view, Page::Personalization) {
                    if matches!(row.control, Control::Toggle(ToggleId::Animations, ..)) { break; }
                    y += row.height + 8.0;
                }
                let canvas = ui.draw_settings(card, 1.0, &view);
                let pixel = canvas.pixmap.pixel((cx + cw - 24.0 - 52.0 + 8.0) as u32, (y + ROW_H / 2.0) as u32).unwrap();
                assert_eq!((pixel.red(), pixel.green(), pixel.blue()),
                    ((accent.r * 255.0).round() as u8, (accent.g * 255.0).round() as u8, (accent.b * 255.0).round() as u8));
            }
        }
    }

    #[test]
    fn audio_sliders_are_below_device_names_and_target_the_right_volume() {
        let (ui, mut view) = fixture(false, Color::from_u8(0, 120, 215), Page::Audio);
        view.audio.output = Some(AudioDeviceView { name: "Test speakers".into(), volume: 75, muted: false });
        view.audio.input = Some(AudioDeviceView { name: "Test microphone".into(), volume: 100, muted: false });
        for width in [768, 980, 1920] {
            let output = Rectangle::from_size((width, 1080).into());
            let card = ui.settings_card(output);
            let (cx, cw) = Ui::content_geometry(card);
            let mut y = TITLE_H + 72.0;
            let mut sliders = Vec::new();
            for row in ui.rows(&view, Page::Audio) {
                assert!(y + row.height <= card.size.h as f32 - 8.0);
                for (rect, hit) in ui.control_rects(&row.control, y, cx, cw, row.height) {
                    if let SetHit::Slider(id, _) = hit {
                        assert!(rect.loc.y >= y + 58.0);
                        let position = (output.loc + card.loc).to_f64()
                            + Point::from(((rect.loc.x + rect.size.w * 0.75) as f64, (rect.loc.y + 16.0) as f64));
                        assert!(matches!(ui.settings_hit(output, position, &view),
                            Some(Hit::Setting(SetHit::Slider(found, value))) if found == id && (value - 0.75).abs() < 0.01));
                        sliders.push(id);
                    }
                }
                y += row.height + 8.0;
            }
            assert_eq!(sliders, vec![SliderId::OutputVolume, SliderId::MicrophoneVolume]);
        }
    }

    #[test]
    fn unavailable_audio_devices_have_no_interactive_controls_or_fake_level() {
        let (ui, view) = fixture(true, Color::from_u8(0, 120, 215), Page::Audio);
        for row in ui.rows(&view, Page::Audio) {
            assert!(ui.control_rects(&row.control, 120.0, 250.0, 700.0, row.height).is_empty());
            if let Control::Meter(level) = row.control { assert_eq!(level, 0); }
        }
    }

    #[test]
    fn default_app_menu_opens_picks_and_dismisses_at_the_right_places() {
        let (mut ui, view) = fixture(false, Color::from_u8(0, 120, 215), Page::DefaultApps);
        let output = Rectangle::from_size((1920, 1080).into());
        let card = ui.settings_card(output);
        let at = |x: f32, y: f32| card.loc.to_f64() + Point::from((x as f64, y as f64));
        let (cx, cw) = Ui::content_geometry(card);
        for category in 0..CATEGORIES.len() {
            ui.settings.as_mut().unwrap().menu = None;
            let y = TITLE_H + 72.0 + category as f32 * (ROW_H + 8.0) + ROW_H / 2.0;
            let x = cx + cw - 24.0 - PICKER_W / 2.0;
            assert!(matches!(ui.settings_hit(output, at(x, y), &view),
                Some(Hit::Setting(SetHit::DefaultOpen(found))) if found == category));
            ui.settings.as_mut().unwrap().menu = Some(category);
            let items = ui.default_menu_items(card, category);
            assert_eq!(items.len(), 3);
            for (option, item) in items.iter().enumerate() {
                assert!(item.loc.y >= TITLE_H && item.loc.y + item.size.h <= card.size.h as f32);
                let hit = ui.settings_hit(output, at(item.loc.x + 20.0, item.loc.y + 18.0), &view);
                assert!(matches!(hit, Some(Hit::Setting(SetHit::DefaultPick(c, o))) if c == category && o == option));
            }
            assert!(matches!(ui.settings_hit(output, at(NAV_W / 2.0, 120.0), &view),
                Some(Hit::Setting(SetHit::DefaultDismiss))));
        }
    }

    #[test]
    #[ignore = "writes optional offscreen UI review images"]
    fn offscreen_review() {
        let Some(dir) = std::env::var_os("LUMEN_SETTINGS_SHOTS") else { return };
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for dark in [false, true] {
            for (name, hex, page, width) in [
                ("display", "#0078d7", Page::Display, 980),
                ("display-small", "#0078d7", Page::Display, 768),
                ("blue", "#0078d7", Page::Personalization, 980),
                ("yellow", "#ffb900", Page::Personalization, 980),
                ("audio", "#0078d7", Page::Audio, 980),
                ("defaults", "#f7630c", Page::DefaultApps, 980),
                ("defaults-small", "#f7630c", Page::DefaultApps, 768),
                ("defaults-menu", "#f7630c", Page::DefaultApps, 980),
            ] {
                let (mut ui, mut view) = fixture(dark, Color::from_hex(hex).unwrap(), page);
                view.accent = if name == "yellow" { 6 } else { 1 };
                if page == Page::Audio {
                    view.audio.output = Some(AudioDeviceView { name: "USB speakers".into(), volume: 75, muted: false });
                    view.audio.input = Some(AudioDeviceView { name: "USB microphone".into(), volume: 100, muted: false });
                    view.audio.monitor = crate::audio::MonitorStatus::Listening;
                    view.audio.level = 6200;
                }
                if name == "defaults-menu" { ui.settings.as_mut().unwrap().menu = Some(1); }
                let canvas = ui.draw_settings(Rectangle::from_size((width, 660).into()), 1.5, &view);
                canvas.pixmap.save_png(dir.join(format!("{name}-{}.png", if dark { "dark" } else { "light" }))).unwrap();
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Display,
    Audio,
    Network,
    Bluetooth,
    Personalization,
    DefaultApps,
    Input,
    About,
}

impl Page {
    const ALL: [Page; 8] = [Page::Display, Page::Audio, Page::Network, Page::Bluetooth, Page::Personalization, Page::DefaultApps, Page::Input, Page::About];

    fn label(self) -> &'static str {
        match self {
            Page::Display => "Display",
            Page::Audio => "Audio",
            Page::Network => "Network & Internet",
            Page::Bluetooth => "Bluetooth",
            Page::Personalization => "Personalization",
            Page::DefaultApps => "Default apps",
            Page::Input => "Mouse & keyboard",
            Page::About => "About",
        }
    }

    fn symbol(self) -> Symbol {
        match self {
            Page::Display => Symbol::Hdr,
            Page::Audio => Symbol::VolumeLevel(2),
            Page::Network => Symbol::Wifi,
            Page::Bluetooth => Symbol::Bluetooth,
            Page::Personalization => Symbol::Apps,
            Page::DefaultApps => Symbol::Grid,
            Page::Input => Symbol::Settings,
            Page::About => Symbol::Bell,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToggleId {
    OutputMute,
    MicrophoneMute,
    Hdr,
    Dark,
    Animations,
    NaturalScroll,
    TapToClick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChoiceId {
    Scale,
    Vrr,
    Scheme,
    AccelProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SliderId {
    OutputVolume,
    MicrophoneVolume,
    SdrWhite,
    PointerAccel,
    ScrollSpeed,
    Brightness,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SetHit {
    Close,
    OpenNetwork,
    OpenBluetooth,
    Nav(Page),
    Toggle(ToggleId),
    Choice(ChoiceId, usize),
    Slider(SliderId, f32),
    Accent(usize),
    Wallpaper(usize),
    /// Opens or closes the app list of a default-app category.
    DefaultOpen(usize),
    /// Category, then which of its apps.
    DefaultPick(usize, usize),
    DefaultDismiss,
    Card,
    /// The title bar: drag to move the panel.
    Title,
}

pub const SCALES: [f64; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5];
pub const VRR_MODES: [&str; 3] = ["Auto", "Always", "Off"];
pub const SCHEMES: [(&str, &str); 5] = [
    ("tonal-spot", "Tonal"),
    ("vibrant", "Vibrant"),
    ("expressive", "Expressive"),
    ("neutral", "Neutral"),
    ("monochrome", "Mono"),
];
/// Windows 10 accent colours (the first swatch follows the wallpaper).
pub const ACCENTS: [Option<u32>; 13] = [
    None,
    Some(0x0078D7),
    Some(0x0063B1),
    Some(0x0099BC),
    Some(0x00B294),
    Some(0x10893E),
    Some(0xFFB900),
    Some(0xF7630C),
    Some(0xE81123),
    Some(0xE3008C),
    Some(0xB146C2),
    Some(0x744DA9),
    Some(0x68768A),
];
pub const SDR_RANGE: (f32, f32) = (80.0, 480.0);

/// Current values, gathered from the compositor when drawing.
#[derive(Debug, Clone, Hash)]
pub struct AudioDeviceView {
    pub name: String,
    pub volume: u16,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, Hash)]
pub struct AudioView {
    pub output: Option<AudioDeviceView>,
    pub input: Option<AudioDeviceView>,
    pub level: u16,
    pub monitor: crate::audio::MonitorStatus,
}

#[derive(Debug, Clone, Hash)]
pub struct SettingsView {
    pub output_name: String,
    pub output_desc: String,
    pub mode: String,
    pub scale_index: usize,
    pub hdr_capable: bool,
    pub hdr_on: bool,
    pub sdr_white: i32,
    /// Built-in panel brightness in percent; `None` when it can't be set.
    pub brightness: Option<i32>,
    pub vrr_capable: bool,
    pub vrr_mode: usize,
    pub vrr_active: bool,
    pub dark: bool,
    pub animations: bool,
    pub scheme: usize,
    pub accent: usize,
    pub wallpaper: Option<PathBuf>,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub accel: i32,
    pub accel_flat: bool,
    /// Scroll speed in tenths (10 = 1.0×); an integer so the view stays hashable.
    pub scroll_speed: i32,
    pub gpu: String,
    pub audio: AudioView,
}

pub struct SettingsState {
    pub page: Page,
    pub opened_at: Instant,
    pub drag: Option<SliderId>,
    /// Where the panel was moved to, relative to centred.
    pub offset: (i32, i32),
    /// Moving by the title bar: pointer and offset when the drag began.
    pub moving: Option<(Point<f64, Logical>, (i32, i32))>,
    /// Wallpaper candidates (`None` = generated) with thumbnails.
    pub wallpapers: Vec<(Option<PathBuf>, Option<Pixmap>)>,
    pub default_apps: Vec<default_apps::CategoryApps>,
    /// The default-app category whose list is open.
    pub menu: Option<usize>,
}

enum Control {
    Toggle(ToggleId, bool, bool),
    Segments(ChoiceId, Vec<String>, usize, bool),
    Slider(SliderId, f32, String, bool),
    Swatches(usize),
    Wallpapers(Option<PathBuf>),
    Text(String),
    Meter(u16),
    Button(SetHit, &'static str),
    /// Category, the app shown, and whether there's anything to choose.
    DefaultApp(usize, String, bool),
}

struct RowSpec {
    label: String,
    desc: String,
    control: Control,
    height: f32,
}

impl Ui {
    /// The panel's rect: centred, then moved wherever it was dragged, but
    /// always with its title bar reachable on screen.
    pub fn settings_card(&self, output: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
        let mut card = card_rect(output);
        let (dx, dy) = self.settings.as_ref().map(|s| s.offset).unwrap_or_default();
        let min_x = 80 - card.size.w;
        let max_x = output.size.w - 80;
        let max_y = output.size.h - super::BAR_HEIGHT - TITLE_H as i32;
        card.loc.x = (card.loc.x + dx).clamp(min_x, max_x);
        card.loc.y = (card.loc.y + dy).clamp(0, max_y.max(0));
        card
    }

    /// Drags the panel by its title bar.
    pub fn move_settings(&mut self, pos: Point<f64, Logical>) -> bool {
        let Some(s) = self.settings.as_mut() else { return false };
        let Some((start, from)) = s.moving else { return false };
        let d = pos - start;
        s.offset = (from.0 + d.x.round() as i32, from.1 + d.y.round() as i32);
        self.settings_offset = s.offset;
        self.mark_dirty();
        true
    }
}

pub fn card_rect(output: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let w = CARD_W.min(output.size.w - 32);
    let h = CARD_H.min(output.size.h - super::BAR_HEIGHT - 32);
    Rectangle::new(
        ((output.size.w - w) / 2, (output.size.h - super::BAR_HEIGHT - h) / 2).into(),
        (w, h).into(),
    )
}

fn scan_wallpapers() -> Vec<(Option<PathBuf>, Option<Pixmap>)> {
    let home = crate::config::home();
    let mut found = Vec::new();
    for dir in [home.join("Pictures/Wallpapers"), home.join("Pictures"), home.join(".local/share/backgrounds")] {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                matches!(
                    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                    Some("jpg" | "jpeg" | "png" | "webp")
                )
            })
            .collect();
        files.sort();
        found.extend(files);
        if found.len() >= 7 {
            break;
        }
    }
    found.truncate(7);
    let mut out = vec![(None, None)];
    for path in found {
        let thumb = image::open(&path).ok().map(|img| {
            let t = img.thumbnail(320, 180).to_rgba8();
            let (w, h) = t.dimensions();
            let mut data = t.into_raw();
            // tiny-skia wants premultiplied; photos are opaque so this is exact.
            for px in data.chunks_exact_mut(4) {
                px[3] = 255;
            }
            Pixmap::from_vec(data, resvg::tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap()
        });
        out.push((Some(path), thumb));
    }
    out
}

impl Ui {
    pub fn open_settings(&mut self, page: Page) {
        self.close_all();
        let wallpapers = scan_wallpapers();
        self.settings = Some(SettingsState {
            page,
            opened_at: Instant::now(),
            drag: None,
            offset: self.settings_offset,
            moving: None,
            wallpapers,
            default_apps: default_apps::load(),
            menu: None,
        });
        self.mark_dirty();
    }

    fn rows(&self, view: &SettingsView, page: Page) -> Vec<RowSpec> {
        let row = |label: &str, desc: &str, control: Control| RowSpec {
            label: label.into(),
            desc: desc.into(),
            control,
            height: ROW_H,
        };
        match page {
            Page::Network => vec![
                row("Wi-Fi networks", "Choose a network, connect, or manage your connection.",
                    Control::Button(SetHit::OpenNetwork, "Open Network")),
            ],
            Page::Bluetooth => vec![
                row("Bluetooth devices", "Discover, pair, and connect to nearby devices.",
                    Control::Button(SetHit::OpenBluetooth, "Open Bluetooth")),
            ],
            Page::Audio => {
                let output = view.audio.output.as_ref();
                let input = view.audio.input.as_ref();
                let slider = |label: &str, device: Option<&AudioDeviceView>, id, maximum: f32| RowSpec {
                    label: label.into(),
                    desc: device.map(|d| d.name.clone()).unwrap_or_else(|| "No device available".into()),
                    control: Control::Slider(id, device.map_or(0.0, |d| d.volume as f32 / maximum),
                        device.map_or_else(|| "Unavailable".into(), |d| format!("{}%", d.volume)), device.is_some()),
                    height: 104.0,
                };
                let status = if input.is_none() { "No microphone available" }
                    else if input.is_some_and(|d| d.muted) { "Microphone is muted" }
                    else { match view.audio.monitor {
                        crate::audio::MonitorStatus::Listening if view.audio.level >= 9500 => "Very loud — lower microphone volume",
                        crate::audio::MonitorStatus::Listening => "Speak to check your microphone level",
                        crate::audio::MonitorStatus::Unavailable => "Microphone meter unavailable — check the input device",
                        _ => "Connecting to your microphone…",
                    }};
                vec![
                    slider("Output volume", output, SliderId::OutputVolume, 100.0),
                    row("Mute output", "Silence the speakers or headphones.",
                        Control::Toggle(ToggleId::OutputMute, output.is_some_and(|d| d.muted), output.is_some())),
                    slider("Microphone volume", input, SliderId::MicrophoneVolume, crate::audio::MIC_MAX * 100.0),
                    row("Mute microphone", "Turn off microphone input.",
                        Control::Toggle(ToggleId::MicrophoneMute, input.is_some_and(|d| d.muted), input.is_some())),
                    RowSpec { label: "Test your microphone".into(), desc: status.into(),
                        control: Control::Meter(if input.is_some_and(|d| !d.muted) { view.audio.level } else { 0 }), height: 108.0 },
                ]
            }
            Page::Display => vec![
                RowSpec {
                    label: "Scale".into(),
                    desc: format!("{} · {}", view.output_desc, view.mode),
                    control: Control::Segments(
                        ChoiceId::Scale,
                        SCALES.iter().map(|s| format!("{}%", (s * 100.0) as i32)).collect(),
                        view.scale_index,
                        true,
                    ),
                    height: 108.0,
                },
                row(
                    "Brightness",
                    if view.brightness.is_some() {
                        "Built-in display. Kept after restarting."
                    } else {
                        "This display's brightness can't be changed here."
                    },
                    Control::Slider(
                        SliderId::Brightness,
                        view.brightness.map_or(0.0, |b| b as f32 / 100.0),
                        view.brightness.map_or_else(|| "Unavailable".into(), |b| format!("{b}%")),
                        view.brightness.is_some(),
                    ),
                ),
                row(
                    "HDR",
                    if view.hdr_capable {
                        "Use high dynamic range (HDR10 / PQ). Super+Shift+H toggles it anywhere."
                    } else {
                        "This display or session doesn't support HDR."
                    },
                    Control::Toggle(ToggleId::Hdr, view.hdr_on, view.hdr_capable),
                ),
                row(
                    "SDR content brightness",
                    "How bright normal apps look while HDR is on.",
                    Control::Slider(
                        SliderId::SdrWhite,
                        (view.sdr_white as f32 - SDR_RANGE.0) / (SDR_RANGE.1 - SDR_RANGE.0),
                        format!("{} nits", view.sdr_white),
                        view.hdr_on,
                    ),
                ),
                row(
                    "Variable refresh rate",
                    if view.vrr_capable {
                        if view.vrr_active { "Active now. Auto turns it on for fullscreen games and video." } else { "Auto turns it on for fullscreen games and video." }
                    } else {
                        "This display or session doesn't support VRR."
                    },
                    Control::Segments(
                        ChoiceId::Vrr,
                        VRR_MODES.iter().map(|s| s.to_string()).collect(),
                        view.vrr_mode,
                        view.vrr_capable,
                    ),
                ),
            ],
            Page::Personalization => vec![
                RowSpec {
                    label: "Background".into(),
                    desc: "Colours are generated from your wallpaper unless you pick an accent.".into(),
                    control: Control::Wallpapers(view.wallpaper.clone()),
                    height: 150.0,
                },
                RowSpec {
                    label: "Accent colour".into(),
                    desc: "The first swatch follows the wallpaper.".into(),
                    control: Control::Swatches(view.accent),
                    height: 96.0,
                },
                row("Dark mode", "Use dark surfaces for the shell.", Control::Toggle(ToggleId::Dark, view.dark, true)),
                row(
                    "Animations",
                    "Window, menu and workspace motion.",
                    Control::Toggle(ToggleId::Animations, view.animations, true),
                ),
            ],
            Page::DefaultApps => CATEGORIES.iter().enumerate().map(|(i, category)| {
                let apps = self.settings.as_ref().and_then(|s| s.default_apps.get(i));
                let options = apps.map_or(&[][..], |a| a.options.as_slice());
                let shown = match apps.and_then(|a| a.current).and_then(|c| options.get(c)) {
                    Some(choice) => choice.name.clone(),
                    None if options.is_empty() => "No apps installed".into(),
                    None => "Choose an app".into(),
                };
                row(category.label, category.desc, Control::DefaultApp(i, shown, !options.is_empty()))
            }).collect(),
            Page::Input => vec![
                row(
                    "Pointer speed",
                    "Applies to mice and touchpads.",
                    Control::Slider(
                        SliderId::PointerAccel,
                        (view.accel as f32 / 100.0 + 1.0) / 2.0,
                        format!("{:+}", view.accel),
                        true,
                    ),
                ),
                row(
                    "Acceleration",
                    "Flat is best for games.",
                    Control::Segments(
                        ChoiceId::AccelProfile,
                        vec!["Flat".into(), "Adaptive".into()],
                        if view.accel_flat { 0 } else { 1 },
                        true,
                    ),
                ),
                row(
                    "Scroll speed",
                    "How far apps scroll per wheel notch or swipe.",
                    Control::Slider(
                        SliderId::ScrollSpeed,
                        ((view.scroll_speed as f64 / 10.0 - crate::input::SCROLL_SPEED.0)
                            / (crate::input::SCROLL_SPEED.1 - crate::input::SCROLL_SPEED.0)) as f32,
                        format!("{:.1}×", view.scroll_speed as f64 / 10.0),
                        true,
                    ),
                ),
                row(
                    "Natural scrolling",
                    "Content follows your fingers on touchpads.",
                    Control::Toggle(ToggleId::NaturalScroll, view.natural_scroll, true),
                ),
                row("Tap to click", "Touchpads only.", Control::Toggle(ToggleId::TapToClick, view.tap_to_click, true)),
            ],
            Page::About => vec![
                row("Lumen", "A Wayland desktop written in Rust.", Control::Text(format!("Version {}", env!("CARGO_PKG_VERSION")))),
                row("Graphics", "Rendering device.", Control::Text(view.gpu.clone())),
                row("Display", &view.output_name, Control::Text(view.mode.clone())),
                row(
                    "Config file",
                    "Advanced options live here.",
                    Control::Text(crate::config::Config::path().display().to_string()),
                ),
            ],
        }
    }

    /// Rects of a control's interactive parts, relative to the card.
    fn control_rects(&self, control: &Control, row_y: f32, content_x: f32, content_w: f32, height: f32) -> Vec<(Rectangle<f32, Logical>, SetHit)> {
        let right = content_x + content_w - 24.0;
        let cy = row_y + height / 2.0;
        let rect = |x: f32, y: f32, w: f32, h: f32| Rectangle::new((x, y).into(), (w, h).into());
        match control {
            Control::Button(hit, _) => vec![(rect(right - 176.0, cy - 18.0, 176.0, 36.0), hit.clone())],
            Control::DefaultApp(category, _, true) => vec![(rect(right - PICKER_W, cy - 18.0, PICKER_W, 36.0), SetHit::DefaultOpen(*category))],
            Control::Toggle(id, _, enabled) if *enabled => vec![(rect(right - 52.0, cy - 16.0, 52.0, 32.0), SetHit::Toggle(*id))],
            Control::Segments(id, opts, _, enabled) if *enabled => {
                let stacked = *id == ChoiceId::Scale;
                let seg_w = if stacked { ((content_w - 64.0) / opts.len().max(1) as f32).min(78.0).max(1.0) } else { 78.0 };
                let total = seg_w * opts.len() as f32;
                let x = if stacked { content_x + 32.0 } else { right - total };
                let y = if stacked { row_y + 58.0 } else { cy - 18.0 };
                (0..opts.len())
                    .map(|i| (rect(x + i as f32 * seg_w, y, seg_w, 36.0), SetHit::Choice(*id, i)))
                    .collect()
            }
            Control::Slider(id, _, _, enabled) if *enabled => {
                let stacked = matches!(id, SliderId::OutputVolume | SliderId::MicrophoneVolume);
                let (x, y, width) = if stacked { (content_x + 32.0, row_y + 60.0, (content_w - 144.0).max(1.0)) }
                    else { (right - 300.0, cy - 16.0, 220.0) };
                vec![(rect(x, y, width, 32.0), SetHit::Slider(*id, 0.0))]
            }
            Control::Swatches(_) => (0..ACCENTS.len())
                .map(|i| (rect(content_x + 24.0 + i as f32 * 52.0, row_y + 50.0, 40.0, 40.0), SetHit::Accent(i)))
                .collect(),
            Control::Wallpapers(_) => {
                let n = self.settings.as_ref().map(|s| s.wallpapers.len()).unwrap_or(1);
                (0..n)
                    .map(|i| (rect(content_x + 24.0 + i as f32 * 136.0, row_y + 52.0, 128.0, 72.0), SetHit::Wallpaper(i)))
                    .collect()
            }
            _ => vec![],
        }
    }

    /// Item rects of a category's open list, relative to the card. It drops
    /// below the control, or rises above it when there isn't room.
    fn default_menu_items(&self, card: Rectangle<i32, Logical>, category: usize) -> Vec<Rectangle<f32, Logical>> {
        let options = self.settings.as_ref().and_then(|s| s.default_apps.get(category)).map_or(0, |a| a.options.len());
        let h = card.size.h as f32;
        let fits = ((h - TITLE_H - 24.0) / MENU_ITEM_H).floor().max(0.0) as usize;
        let count = options.min(fits);
        let (cx, cw) = Self::content_geometry(card);
        let x = cx + cw - 24.0 - PICKER_W;
        let cy = TITLE_H + 72.0 + category as f32 * (ROW_H + 8.0) + ROW_H / 2.0;
        let total = count as f32 * MENU_ITEM_H + 8.0;
        let below = cy + 22.0;
        let top = if below + total <= h - 8.0 { below } else { (cy - 22.0 - total).max(TITLE_H + 8.0) };
        (0..count)
            .map(|i| Rectangle::new((x + 4.0, top + 4.0 + i as f32 * MENU_ITEM_H).into(), (PICKER_W - 8.0, MENU_ITEM_H).into()))
            .collect()
    }

    /// Closes an open app list; false if none was open.
    pub fn close_settings_menu(&mut self) -> bool {
        let closed = self.settings.as_mut().is_some_and(|s| s.menu.take().is_some());
        if closed {
            self.mark_dirty();
        }
        closed
    }

    fn content_geometry(card: Rectangle<i32, Logical>) -> (f32, f32) {
        let content_x = NAV_W;
        (content_x, card.size.w as f32 - content_x)
    }

    pub fn settings_hit(&self, output: Rectangle<i32, Logical>, pos: Point<f64, Logical>, view: &SettingsView) -> Option<Hit> {
        let st = self.settings.as_ref()?;
        let card = self.settings_card(output);
        let local = pos - (output.loc + card.loc).to_f64();
        let (lx, ly) = (local.x as f32, local.y as f32);
        if let Some(category) = st.menu {
            if let Some(option) = self.default_menu_items(card, category).iter().position(|r| r.contains((lx, ly))) {
                return Some(Hit::Setting(SetHit::DefaultPick(category, option)));
            }
            let (cx, cw) = Self::content_geometry(card);
            let cy = TITLE_H + 72.0 + category as f32 * (ROW_H + 8.0) + ROW_H / 2.0;
            let control = Rectangle::<f32, Logical>::new((cx + cw - 24.0 - PICKER_W, cy - 18.0).into(), (PICKER_W, 36.0).into());
            return Some(Hit::Setting(if control.contains((lx, ly)) { SetHit::DefaultOpen(category) } else { SetHit::DefaultDismiss }));
        }
        if lx < 0.0 || ly < 0.0 || lx >= card.size.w as f32 || ly >= card.size.h as f32 {
            return Some(Hit::Setting(SetHit::Card));
        }
        if ly < TITLE_H && lx > card.size.w as f32 - 46.0 {
            return Some(Hit::Setting(SetHit::Close));
        }
        if ly < TITLE_H {
            return Some(Hit::Setting(SetHit::Title));
        }
        if lx < NAV_W {
            for (i, page) in Page::ALL.iter().enumerate() {
                let y = TITLE_H + 56.0 + i as f32 * 44.0;
                if ly >= y && ly < y + 40.0 {
                    return Some(Hit::Setting(SetHit::Nav(*page)));
                }
            }
            return Some(Hit::Setting(SetHit::Card));
        }
        let (cx, cw) = Self::content_geometry(card);
        let mut y = TITLE_H + 72.0;
        for row in self.rows(view, st.page) {
            for (r, hit) in self.control_rects(&row.control, y, cx, cw, row.height) {
                if r.contains((lx, ly)) {
                    let hit = match hit {
                        SetHit::Slider(id, _) => SetHit::Slider(id, ((lx - r.loc.x) / r.size.w).clamp(0.0, 1.0)),
                        h => h,
                    };
                    return Some(Hit::Setting(hit));
                }
            }
            y += row.height + 8.0;
        }
        Some(Hit::Setting(SetHit::Card))
    }

    /// Slider value under the pointer while dragging, regardless of vertical position.
    pub fn settings_slider_value(&self, output: Rectangle<i32, Logical>, pos: Point<f64, Logical>, view: &SettingsView, id: SliderId) -> Option<f32> {
        let st = self.settings.as_ref()?;
        let card = self.settings_card(output);
        let local = pos - (output.loc + card.loc).to_f64();
        let (cx, cw) = Self::content_geometry(card);
        let mut y = TITLE_H + 72.0;
        for row in self.rows(view, st.page) {
            for (r, hit) in self.control_rects(&row.control, y, cx, cw, row.height) {
                if hit == SetHit::Slider(id, 0.0) {
                    return Some(((local.x as f32 - r.loc.x) / r.size.w).clamp(0.0, 1.0));
                }
            }
            y += row.height + 8.0;
        }
        None
    }

    pub fn settings_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        output_name: &str,
        output: Rectangle<i32, Logical>,
        scale: f64,
        view: &SettingsView,
        out: &mut Vec<LumenElement>,
    ) {
        let Some(st) = &self.settings else { return };
        let card = self.settings_card(output);
        // Position isn't part of the key: dragging just moves the cached layer.
        // Keep the full panel cached while only the small live meter changes.
        // The level affects the panel text only at the clipping threshold.
        let page = st.page;
        let mut static_view = view.clone();
        static_view.audio.level = if view.audio.level >= 9500 { 9500 } else { 0 };
        let key = hash_of(&(&static_view, st.page, format!("{:?}", self.hover), (card.size.w, card.size.h), (scale * 1000.0) as i64, st.wallpapers.len(), &st.default_apps, st.menu));
        let alpha = super::anim_t(st.opened_at, std::time::Duration::from_millis(150)) as f32;
        let cache = format!("{output_name}/settings");
        if self.overlays.get(&cache).and_then(|v| v.first()).is_none_or(|l| l.key != key) {
            let canvas = self.draw_settings(card, scale as f32, &static_view);
            self.overlays.insert(cache.clone(), vec![Layer::from_canvas(&canvas, card, key)]);
        }
        if page == Page::Audio {
            let (cx, cw) = Self::content_geometry(card);
            let mut y = TITLE_H + 72.0;
            for row in self.rows(view, page) {
                if y + row.height > card.size.h as f32 - 8.0 { break; }
                if let Control::Meter(level) = row.control {
                    let width = cw - 64.0;
                    let rect = Rectangle::new(card.loc + Point::<i32, Logical>::from(((cx + 32.0) as i32, (y + 66.0) as i32)),
                        (width as i32, 12).into());
                    let meter_key = hash_of(&(level, rect.size.w, (scale * 1000.0) as i64));
                    let meter_cache = format!("{output_name}/settings-meter");
                    if self.overlays.get(&meter_cache).and_then(|v| v.first()).is_none_or(|l| l.key != meter_key) {
                        let mut canvas = Canvas::new(width, 12.0, scale as f32);
                        // Opaque background covers the cached panel's meter.
                        canvas.rounded_rect(0.0, 0.0, width, 12.0, 0.0, self.palette.surface_container);
                        canvas.rounded_rect(0.0, 0.0, width, 12.0, 6.0, self.palette.outline_variant);
                        if level > 0 {
                            let color = if level >= 9500 { self.palette.error } else { self.palette.accent_fill().0 };
                            canvas.rounded_rect(0.0, 0.0, width * level as f32 / 10_000.0, 12.0, 6.0, color);
                        }
                        self.overlays.insert(meter_cache.clone(), vec![Layer::from_canvas(&canvas, rect, meter_key)]);
                    }
                    if let Some(e) = self.overlays.get(&meter_cache).and_then(|v| v.first()).and_then(|l| {
                        l.element(renderer, output.loc, scale, alpha, (rect.loc - l.rect.loc).to_f64())
                    }) { out.push(e); }
                    break;
                }
                y += row.height + 8.0;
            }
        }
        if let Some(e) = self
            .overlays
            .get(&cache)
            .and_then(|v| v.first())
            .and_then(|l| {
                let moved = (card.loc - l.rect.loc).to_f64();
                l.element(renderer, output.loc, scale, alpha, moved)
            })
        {
            out.push(e);
        }
    }

    fn draw_settings(&mut self, card: Rectangle<i32, Logical>, scale: f32, view: &SettingsView) -> Canvas {
        let p = self.palette.clone();
        let fonts = self.fonts.clone();
        let (w, h) = (card.size.w as f32, card.size.h as f32);
        let page = self.settings.as_ref().map(|s| s.page).unwrap_or(Page::Display);
        let hover = self.hover.clone();
        let is_hover = |hit: SetHit| hover == Some(Hit::Setting(hit));
        let open_menu = self.settings.as_ref().and_then(|s| s.menu);
        let mut c = Canvas::new(w, h, scale);
        let r = 8.0;
        c.rounded_rect(0.0, 0.0, w, h, r, p.surface);
        // Sidebar: same surface, split from the content by one thin line.
        c.corners_rect(0.0, 0.0, NAV_W, h, [r, 0.0, 0.0, r], p.surface_container_low);
        c.rounded_rect(NAV_W - 1.0, 0.0, 1.0, h, 0.0, p.outline_variant);
        c.rounded_rect_outline(0.0, 0.0, w, h, r, 1.0, p.outline_variant.with_alpha(0.6));

        // Title bar.
        c.text(&fonts, "Settings", 16.0, TITLE_H / 2.0, 13.0, Weight::Regular, Align::Start, p.on_surface_variant);
        if is_hover(SetHit::Close) {
            c.corners_rect(w - 46.0, 0.0, 46.0, TITLE_H, [0.0, r, 0.0, 0.0], Color::rgba(0.91, 0.07, 0.14, 1.0));
        }
        let close_fg = if is_hover(SetHit::Close) { Color::rgba(1.0, 1.0, 1.0, 1.0) } else { p.on_surface };
        c.symbol(Symbol::Close, w - 23.0, TITLE_H / 2.0, 16.0, close_fg);

        // Navigation.
        c.text(&fonts, "Lumen Settings", 20.0, TITLE_H + 22.0, 18.0, Weight::Medium, Align::Start, p.on_surface);
        for (i, pg) in Page::ALL.iter().enumerate() {
            let y = TITLE_H + 56.0 + i as f32 * 44.0;
            let selected = *pg == page;
            if selected {
                c.rounded_rect(8.0, y, NAV_W - 16.0, 40.0, 20.0, p.secondary_container);
            } else if is_hover(SetHit::Nav(*pg)) {
                c.rounded_rect(8.0, y, NAV_W - 16.0, 40.0, 20.0, p.secondary_container.with_alpha(0.3));
            }
            c.symbol(pg.symbol(), 34.0, y + 20.0, 18.0, if selected { p.on_secondary_container } else { p.on_surface });
            c.text(&fonts, pg.label(), 58.0, y + 20.0, 14.0, if selected { Weight::Medium } else { Weight::Regular }, Align::Start, if selected { p.on_secondary_container } else { p.on_surface });
        }

        // Page content.
        let (cx, cw) = Self::content_geometry(card);
        c.text(&fonts, page.label(), cx + 24.0, TITLE_H + 26.0, 26.0, Weight::Medium, Align::Start, p.on_surface);
        let mut y = TITLE_H + 72.0;
        let wallpapers = self
            .settings
            .as_ref()
            .map(|s| s.wallpapers.as_slice())
            .unwrap_or_default();
        for row in self.rows(view, page) {
            if y + row.height > h - 8.0 {
                break;
            }
            { c.rounded_rect(cx + 16.0, y, cw - 32.0, row.height, 12.0, p.surface_container); c.rounded_rect_outline(cx + 16.0, y, cw - 32.0, row.height, 12.0, 1.0, p.outline_variant) };
            let (ly, dy) = if row.height > ROW_H { (y + 22.0, y + 40.0) } else { (y + row.height / 2.0 - 9.0, y + row.height / 2.0 + 11.0) };
            c.text(&fonts, &row.label, cx + 32.0, ly, 14.0, Weight::Medium, Align::Start, p.on_surface);
            let desc_w = if row.height > ROW_H { cw - 64.0 } else { cw - 64.0 - 420.0 };
            let desc = Canvas::ellipsize(&fonts, &row.desc, 12.0, Weight::Regular, desc_w.max(120.0));
            c.text(&fonts, &desc, cx + 32.0, dy, 12.0, Weight::Regular, Align::Start, p.on_surface_variant);

            let rects = self.control_rects(&row.control, y, cx, cw, row.height);
            let cy = y + row.height / 2.0;
            match &row.control {
                Control::Button(hit, label) => {
                    let x = cx + cw - 24.0 - 176.0;
                    let (bg, fg) = p.controls().button(true, is_hover(hit.clone()));
                    c.rounded_rect(x, cy - 18.0, 176.0, 36.0, 18.0, bg);
                    c.text(&fonts, label, x + 88.0, cy, 13.0, Weight::Medium, Align::Center, fg);
                }
                Control::DefaultApp(category, shown, enabled) => {
                    let x = cx + cw - 24.0 - PICKER_W;
                    if *enabled && (is_hover(SetHit::DefaultOpen(*category)) || open_menu == Some(*category)) {
                        c.rounded_rect(x, cy - 18.0, PICKER_W, 36.0, 18.0, p.secondary_container.with_alpha(0.3));
                    }
                    let (outline, fg) = if *enabled { (p.outline, p.on_surface) } else { (p.secondary_container.with_alpha(0.3), p.on_surface.with_alpha(0.38)) };
                    c.rounded_rect_outline(x, cy - 18.0, PICKER_W, 36.0, 18.0, 1.0, outline);
                    let text = Canvas::ellipsize(&fonts, shown, 13.0, Weight::Medium, PICKER_W - 58.0);
                    c.text(&fonts, &text, x + 16.0, cy, 13.0, Weight::Medium, Align::Start, fg);
                    c.symbol(Symbol::ChevronDown, x + PICKER_W - 22.0, cy, 14.0, fg);
                }
                Control::Toggle(id, on, enabled) => {
                    let x = cx + cw - 24.0 - 52.0;
                    c.toggle(x, cy - 16.0, *on, *enabled, is_hover(SetHit::Toggle(*id)), p.controls());
                }
                Control::Segments(id, opts, sel, enabled) => {
                    for (i, (rct, _)) in rects.iter().enumerate() {
                        let _ = id;
                        let selected = i == *sel;
                        let (x, sy, sw, sh) = (rct.loc.x, rct.loc.y, rct.size.w, rct.size.h);
                        let first = i == 0;
                        let last = i + 1 == rects.len();
                        let bg = if selected { p.secondary_container } else if is_hover(SetHit::Choice(*id, i)) { p.secondary_container.with_alpha(0.3) } else { Color::TRANSPARENT };
                        c.segment_rect(x, sy, sw, sh, first, last, bg);
                        let fg = if !*enabled { p.on_surface.with_alpha(0.38) } else if selected { p.on_secondary_container } else { p.on_surface };
                        c.text(&fonts, &opts[i], x + sw / 2.0, sy + sh / 2.0, 12.5, Weight::Medium, Align::Center, fg);
                    }
                    if !rects.is_empty() {
                        let (x0, x1) = (rects[0].0.loc.x, rects.last().unwrap().0.loc.x + rects.last().unwrap().0.size.w);
                        let top = rects[0].0.loc.y;
                        c.rounded_rect_outline(x0, top, x1 - x0, 36.0, 18.0, 1.0, p.outline);
                        for rct in rects.iter().skip(1) {
                            c.rounded_rect(rct.0.loc.x, top, 1.0, 36.0, 0.0, p.outline);
                        }
                    } else {
                        // Disabled: show the options greyed out.
                        let seg_w = 78.0;
                        let total = seg_w * opts.len() as f32;
                        let x0 = cx + cw - 24.0 - total;
                        c.rounded_rect_outline(x0, cy - 18.0, total, 36.0, 18.0, 1.0, p.secondary_container.with_alpha(0.3));
                        for (i, o) in opts.iter().enumerate() {
                            c.text(&fonts, o, x0 + seg_w * (i as f32 + 0.5), cy, 12.5, Weight::Medium, Align::Center, p.on_surface.with_alpha(0.38));
                        }
                    }
                }
                Control::Slider(id, value, label, enabled) => {
                    let stacked = matches!(id, SliderId::OutputVolume | SliderId::MicrophoneVolume);
                    let (x, cy, tw) = if stacked { (cx + 32.0, y + 76.0, (cw - 144.0).max(1.0)) }
                        else { (cx + cw - 24.0 - 300.0, cy, 220.0) };
                    let v = value.clamp(0.0, 1.0);
                    c.control_slider(x, cy, tw, v, p.controls(), *enabled);
                    let fg = if *enabled { p.on_surface } else { p.on_surface.with_alpha(0.38) };
                    c.text(&fonts, label, cx + cw - 24.0, cy, 13.0, Weight::Medium, Align::End, fg);
                }
                Control::Swatches(sel) => {
                    for (i, (rct, _)) in rects.iter().enumerate() {
                        let (x, sy) = (rct.loc.x, rct.loc.y);
                        let color = match ACCENTS[i] {
                            Some(hex) => Color::rgba(
                                ((hex >> 16) & 0xff) as f32 / 255.0,
                                ((hex >> 8) & 0xff) as f32 / 255.0,
                                (hex & 0xff) as f32 / 255.0,
                                1.0,
                            ),
                            None => p.accent_fill().0,
                        };
                        if i == *sel {
                            c.circle(x + 20.0, sy + 20.0, 20.0, p.on_surface);
                            c.circle(x + 20.0, sy + 20.0, 17.0, p.surface_container);
                        }
                        c.circle(x + 20.0, sy + 20.0, 15.0, color);
                        if i == 0 {
                            c.symbol(Symbol::Apps, x + 20.0, sy + 20.0, 14.0, p.accent_fill().1);
                        }
                    }
                }
                Control::Wallpapers(current) => {
                    for (i, (rct, _)) in rects.iter().enumerate() {
                        let (x, sy, tw, th) = (rct.loc.x, rct.loc.y, rct.size.w, rct.size.h);
                        let (path, thumb) = &wallpapers[i];
                        let selected = path == current;
                        if selected {
                            c.rounded_rect(x - 3.0, sy - 3.0, tw + 6.0, th + 6.0, 10.0, p.primary);
                        }
                        match thumb {
                            Some(t) => c.image_cover(t, x, sy, tw, th, 8.0),
                            None => {
                                let color = crate::theme::background_tint(p.primary, view.dark);
                                c.rounded_rect(x, sy, tw, th, 8.0, color);
                                c.text(&fonts, "Accent colour", x + tw / 2.0, sy + th / 2.0, 12.0, Weight::Medium, Align::Center, color.contrasting_text());
                            }
                        }
                        if is_hover(SetHit::Wallpaper(i)) && !selected {
                            c.rounded_rect_outline(x, sy, tw, th, 8.0, 2.0, p.outline);
                        }
                    }
                }
                Control::Text(text) => {
                    let t = Canvas::ellipsize(&fonts, text, 13.0, Weight::Regular, 420.0);
                    c.text(&fonts, &t, cx + cw - 32.0, cy, 13.0, Weight::Regular, Align::End, p.on_surface_variant);
                }
                Control::Meter(level) => {
                    let (x, width, my) = (cx + 32.0, cw - 64.0, y + 66.0);
                    c.rounded_rect(x, my, width, 12.0, 6.0, p.outline_variant);
                    let color = if *level >= 9500 { p.error } else { p.accent_fill().0 };
                    if *level > 0 { c.rounded_rect(x, my, width * *level as f32 / 10_000.0, 12.0, 6.0, color); }
                    c.text(&fonts, "Active only while Audio settings is open", x, y + 93.0,
                        11.5, Weight::Regular, Align::Start, p.on_surface_variant);
                }
            }
            y += row.height + 8.0;
        }

        // The open app list, over the rows beneath it.
        if let Some(category) = open_menu {
            let items = self.default_menu_items(card, category);
            let apps = self.settings.as_ref().and_then(|s| s.default_apps.get(category));
            if let (Some(first), Some(apps)) = (items.first(), apps) {
                let (x, top) = (first.loc.x - 4.0, first.loc.y - 4.0);
                let height = items.len() as f32 * MENU_ITEM_H + 8.0;
                { c.rounded_rect(x, top, PICKER_W, height, 12.0, p.surface_container_high); c.rounded_rect_outline(x, top, PICKER_W, height, 12.0, 1.0, p.outline_variant) };
                for (i, item) in items.iter().enumerate() {
                    let selected = apps.current == Some(i);
                    let bg = if selected { p.secondary_container } else if is_hover(SetHit::DefaultPick(category, i)) { p.secondary_container.with_alpha(0.3) } else { Color::TRANSPARENT };
                    c.rounded_rect(item.loc.x, item.loc.y, item.size.w, item.size.h, 8.0, bg);
                    let fg = if selected { p.on_secondary_container } else { p.on_surface };
                    let name = Canvas::ellipsize(&fonts, &apps.options[i].name, 13.0, Weight::Regular, item.size.w - 24.0);
                    c.text(&fonts, &name, item.loc.x + 12.0, item.loc.y + item.size.h / 2.0, 13.0, Weight::Regular, Align::Start, fg);
                }
            }
        }
        c
    }
}
