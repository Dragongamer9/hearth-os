//! User configuration, loaded from `~/.config/lumen/config.toml`.

use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub appearance: Appearance,
    pub input: Input,
    pub apps: Apps,
    /// Per-connector display settings, keyed by connector name (e.g. `DP-1`).
    pub display: HashMap<String, Display>,
    pub workspaces: usize,
    /// Commands run once when the session starts.
    pub autostart: Vec<String>,
    /// Desktop-file ids (e.g. `org.mozilla.firefox`) pinned as start menu tiles.
    pub pinned: Vec<String>,
    /// Desktop-file ids pinned to the taskbar, in order. `None` = defaults.
    pub taskbar: Option<Vec<String>>,
    /// Run X11 apps at native resolution and tell them the real DPI, instead of
    /// upscaling them (blurry). Turn off for old apps that can't scale.
    pub xwayland_native_scaling: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            input: Input::default(),
            apps: Apps::default(),
            display: HashMap::new(),
            workspaces: 4,
            autostart: Vec::new(),
            pinned: Vec::new(),
            taskbar: None,
            xwayland_native_scaling: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Appearance {
    /// Wallpaper image. The Material You palette is derived from it unless `accent` is set.
    pub wallpaper: Option<PathBuf>,
    /// Seed colour as `#rrggbb`; overrides wallpaper extraction.
    pub accent: Option<String>,
    /// `tonal-spot` (default), `vibrant`, `expressive`, `neutral`, `fidelity`, `content`, `monochrome`.
    pub scheme: String,
    pub dark: bool,
    /// Window, menu and workspace animations.
    pub animations: bool,
    pub corner_radius: f32,
    pub font: Option<String>,
    pub icon_theme: Option<String>,
    /// GNOME's Adwaita by default; other installed XCursor themes can be selected.
    /// Former Lumen/Breeze defaults migrate to Adwaita at startup.
    pub cursor_theme: Option<String>,
    pub cursor_size: u32,
    /// Write the palette to GTK/Qt colour files (see README) so apps follow the theme.
    pub export_app_colors: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            wallpaper: None,
            accent: Some("#FFB900".into()),
            scheme: "tonal-spot".into(),
            dark: false,
            animations: true,
            corner_radius: 12.0,
            font: None,
            icon_theme: None,
            cursor_theme: Some(crate::cursor::DEFAULT_THEME.into()),
            cursor_size: 24,
            export_app_colors: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Input {
    pub keyboard_layout: String,
    pub keyboard_variant: String,
    pub keyboard_options: Option<String>,
    pub repeat_delay: i32,
    pub repeat_rate: i32,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    /// libinput pointer acceleration in [-1, 1].
    pub pointer_accel: f64,
    /// `adaptive` or `flat`.
    pub accel_profile: String,
    /// Multiplies how far each wheel notch or touchpad swipe scrolls apps.
    pub scroll_speed: f64,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            keyboard_layout: String::new(),
            keyboard_variant: String::new(),
            keyboard_options: None,
            repeat_delay: 300,
            repeat_rate: 30,
            natural_scroll: false,
            tap_to_click: true,
            pointer_accel: 0.0,
            accel_profile: "adaptive".into(),
            scroll_speed: 1.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Apps {
    pub terminal: Option<String>,
    pub browser: Option<String>,
    pub files: Option<String>,
}

impl Default for Apps {
    fn default() -> Self {
        Self {
            terminal: None,
            browser: None,
            files: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VrrMode {
    Off,
    On,
    /// Enable VRR only while a fullscreen window is shown (games, video).
    #[default]
    Auto,
}

impl VrrMode {
    /// The quick toggle: games-only VRR or none. "Always" (VRR on the
    /// desktop too, which flickers on OLEDs) is only offered in Settings.
    pub fn next(self) -> Self {
        match self {
            VrrMode::Auto => VrrMode::Off,
            VrrMode::On | VrrMode::Off => VrrMode::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VrrMode::Off => "off",
            VrrMode::On => "always on",
            VrrMode::Auto => "auto (fullscreen)",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Display {
    /// `WIDTHxHEIGHT` or `WIDTHxHEIGHT@HZ`.
    pub mode: Option<String>,
    /// Output scale; `0` picks one from the pixel density.
    pub scale: f64,
    pub vrr: VrrMode,
    pub hdr: bool,
    /// Brightness of SDR white in HDR mode, in nits.
    pub sdr_white_nits: f32,
    /// Override the panel peak brightness reported by EDID, in nits.
    pub peak_nits: Option<f32>,
    /// Built-in panel backlight level (0..1), re-applied on connect; unset
    /// leaves whatever the system restored at boot.
    pub brightness: Option<f32>,
    pub position: Option<(i32, i32)>,
    pub enabled: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            mode: None,
            scale: 0.0,
            vrr: VrrMode::Auto,
            hdr: false,
            sdr_white_nits: 203.0,
            peak_nits: None,
            brightness: None,
            position: None,
            enabled: true,
        }
    }
}

impl Display {
    /// Parses `mode` into (width, height, refresh in Hz).
    pub fn parsed_mode(&self) -> Option<(u16, u16, Option<f64>)> {
        let mode = self.mode.as_deref()?;
        let (size, hz) = match mode.split_once('@') {
            Some((size, hz)) => (size, hz.trim_end_matches("Hz").parse().ok()),
            None => (mode, None),
        };
        let (w, h) = size.split_once('x')?;
        Some((w.trim().parse().ok()?, h.trim().parse().ok()?, hz))
    }
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("lumen")
}

pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("lumen")
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand_home(path: &std::path::Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => home().join(rest),
        Err(_) => path.to_path_buf(),
    }
}

impl Config {
    pub fn path() -> PathBuf {
        if crate::session::is_greeter() {
            // The login screen wears the theme the desktop left for it.
            return PathBuf::from(crate::ui::greeter::SHARED_DIR).join("greeter.toml");
        }
        config_dir().join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let mut config = match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(config) => {
                    info!(?path, "loaded config");
                    config
                }
                Err(err) => {
                    warn!(?path, "invalid config, using defaults: {err}");
                    Config::default()
                }
            },
            Err(_) => {
                info!(?path, "no config file, using defaults");
                Config::default()
            }
        };
        config.workspaces = config.workspaces.clamp(1, 10);
        if let Some(wallpaper) = &config.appearance.wallpaper {
            config.appearance.wallpaper = Some(expand_home(wallpaper));
        }
        config
    }

    /// Writes the config back to disk (used by the Settings app).
    pub fn save(&self) {
        if crate::session::is_greeter() {
            return;
        }
        if crate::session::is_session() {
            self.share_with_greeter();
        }
        let _ = std::fs::create_dir_all(config_dir());
        match toml::to_string_pretty(self) {
            Ok(text) => {
                let text = format!("# Lumen configuration (edited by Lumen Settings).\n\n{text}");
                if let Err(err) = std::fs::write(Self::path(), text) {
                    warn!("failed to save config: {err}");
                }
            }
            Err(err) => warn!("failed to serialize config: {err}"),
        }
    }

    /// Leaves the look (colours, wallpaper, displays) where the login screen can
    /// read it, if the installer created the shared directory for us.
    pub fn share_with_greeter(&self) {
        let dir = std::path::Path::new(crate::ui::greeter::SHARED_DIR);
        if !dir.is_dir() {
            return;
        }
        if let Err(err) = self.write_greeter_theme(dir) {
            warn!("couldn't share the theme with the login screen: {err}");
        }
    }

    fn write_greeter_theme(&self, dir: &std::path::Path) -> std::io::Result<()> {
        let mut shared = self.clone();
        shared.autostart.clear();
        if let Some(src) = &self.appearance.wallpaper {
            let src = src.as_path();
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("img");
            let dst = dir.join(format!("wallpaper.{ext}"));
            // Copy only when it changed: wallpapers can be large.
            let same = std::fs::metadata(src)
                .and_then(|a| std::fs::metadata(&dst).map(|b| (a, b)))
                .is_ok_and(|(a, b)| a.len() == b.len() && a.modified().ok() <= b.modified().ok());
            if same || std::fs::copy(src, &dst).is_ok() {
                shared.appearance.wallpaper = Some(dst);
            } else {
                shared.appearance.wallpaper = None;
            }
        }
        let text = toml::to_string_pretty(&shared).map_err(std::io::Error::other)?;
        let path = dir.join("greeter.toml");
        let tmp = dir.join(format!("greeter-{}.toml.tmp", std::process::id()));
        let result = std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(error) = result {
            let _ = std::fs::remove_file(&tmp);
            if error.kind() != std::io::ErrorKind::PermissionDenied {
                return Err(error);
            }
            // Packaged desktops may provide a root-owned shared directory
            // with an existing user-writable config. Update that file without
            // requiring permission to create or rename its directory entries.
            // Do not create a file or change its ownership/permissions here.
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new().write(true).truncate(true).open(&path)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        Ok(())
    }

    pub fn display(&self, connector: &str) -> Display {
        self.display.get(connector).cloned().unwrap_or_default()
    }

    /// Lumen's own terminal unless the user configured another.
    pub fn terminal(&self) -> String {
        self.apps
            .terminal
            .clone()
            .or_else(|| lumen_binary("lumen-terminal"))
            .unwrap_or_else(|| "lumen-terminal".into())
    }

    pub fn browser(&self) -> String {
        self.apps
            .browser
            .clone()
            .unwrap_or_else(|| "xdg-open https://".into())
    }

    /// Lumen's own file manager unless the user configured another.
    pub fn files(&self) -> String {
        self.apps
            .files
            .clone()
            .or_else(|| lumen_binary("lumen-files"))
            .unwrap_or_else(|| "lumen-files".into())
    }
}

/// Path of one of Lumen's own programs, installed next to the compositor.
pub fn lumen_binary(name: &str) -> Option<String> {
    // Next to the running compositor first, then the per-user install
    // (~/.local/bin is not on the session PATH).
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(name)));
    let user = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/bin").join(name));
    [beside, user].into_iter().flatten().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}

pub fn first_installed(candidates: &[&str]) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    candidates
        .iter()
        .find(|name| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
        .map(|name| name.to_string())
}

const DEFAULT_CONFIG: &str = include_str!("../config/default.toml");

/// Writes the commented default config if the user has none yet.
pub fn ensure_config_file() {
    let path = Config::path();
    if !path.exists() {
        let _ = std::fs::create_dir_all(config_dir());
        let _ = std::fs::write(&path, DEFAULT_CONFIG);
    }
}

#[cfg(test)]
mod greeter_theme_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn selected_swatch_reaches_greeter_with_a_readonly_shared_directory() {
        for readonly in [false, true] {
            let dir = std::env::temp_dir().join(format!("lumen-greeter-test-{}-{readonly}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("greeter.toml"), "[appearance]\naccent = '#69a9ff'\n").unwrap();
            if readonly {
                std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            }
            let mut config = Config::default();
            config.autostart = vec!["must-not-run-at-login".into()];
            for (accent, dark) in [("#f7630c", true), ("#0078d7", false), ("#ff00ff", true)] {
                config.appearance.accent = Some(accent.into());
                config.appearance.dark = dark;
                let result = config.write_greeter_theme(&dir);
                // Restore permissions even if the write fails, for cleanup.
                if result.is_err() {
                    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
                }
                result.unwrap();
                let shared: Config = toml::from_str(&std::fs::read_to_string(dir.join("greeter.toml")).unwrap()).unwrap();
                assert_eq!(shared.appearance.accent.as_deref(), Some(accent));
                assert_eq!(shared.appearance.dark, dark);
                assert!(shared.autostart.is_empty());
            }
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
