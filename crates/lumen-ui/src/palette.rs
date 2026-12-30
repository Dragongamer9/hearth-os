//! The Material You palette Lumen exports to `~/.local/state/lumen/colors.json`,
//! for apps that want to match the desktop.

use std::path::PathBuf;

use crate::Color;

#[derive(Debug, Clone)]
pub struct AppPalette {
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,
    pub error: Color,
    pub surface: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,
}

pub fn colors_path() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state"))
        .join("lumen/colors.json")
}

impl AppPalette {
    /// The same control roles are used by shell and application surfaces.
    pub fn controls(&self) -> crate::controls::ControlStyle {
        crate::controls::ControlStyle {
            accent: self.primary_container, on_accent: self.on_primary_container,
            secondary: self.secondary_container, on_secondary: self.on_secondary_container,
            surface_highest: self.surface_container_highest, outline: self.outline,
            text: self.on_surface,
        }
    }

    /// The exact selected swatch and its theme-appropriate text color.
    pub fn accent_fill(&self) -> (Color, Color) {
        (self.primary_container, self.on_primary_container)
    }

    pub fn load() -> AppPalette {
        let json = std::fs::read_to_string(colors_path())
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
        let get = |k: &str, fallback: u32| {
            json.as_ref()
                .and_then(|j| j.get(k))
                .and_then(|v| v.as_str())
                .and_then(Color::from_hex)
                .unwrap_or(Color::from_u8((fallback >> 16) as u8, (fallback >> 8) as u8, fallback as u8))
        };
        AppPalette {
            primary: get("primary", 0xd0bcff),
            on_primary: get("on_primary", 0x381e72),
            primary_container: get("primary_container", 0x4f378b),
            on_primary_container: get("on_primary_container", 0xeaddff),
            secondary_container: get("secondary_container", 0x4a4458),
            on_secondary_container: get("on_secondary_container", 0xe8def8),
            tertiary_container: get("tertiary_container", 0x633b48),
            on_tertiary_container: get("on_tertiary_container", 0xffd8e4),
            error: get("error", 0xf2b8b5),
            surface: get("surface", 0x141218),
            surface_container_low: get("surface_container_low", 0x1d1b20),
            surface_container: get("surface_container", 0x211f26),
            surface_container_high: get("surface_container_high", 0x2b2930),
            surface_container_highest: get("surface_container_highest", 0x36343b),
            on_surface: get("on_surface", 0xe6e0e9),
            on_surface_variant: get("on_surface_variant", 0xcac4d0),
            outline: get("outline", 0x938f99),
            outline_variant: get("outline_variant", 0x49454f),
        }
    }
}

/// Notices when Lumen rewrites `colors.json`, so open apps can re-theme live.
pub struct PaletteWatcher {
    modified: Option<std::time::SystemTime>,
    checked: std::time::Instant,
}

impl Default for PaletteWatcher {
    fn default() -> Self {
        PaletteWatcher { modified: Self::mtime(), checked: std::time::Instant::now() }
    }
}

impl PaletteWatcher {
    fn mtime() -> Option<std::time::SystemTime> {
        std::fs::metadata(colors_path()).and_then(|m| m.modified()).ok()
    }

    /// Returns the new palette if the file changed since the last call (checks at most 4×/s).
    pub fn poll(&mut self) -> Option<AppPalette> {
        if self.checked.elapsed() < std::time::Duration::from_millis(250) {
            return None;
        }
        self.checked = std::time::Instant::now();
        let now = Self::mtime();
        if now == self.modified {
            return None;
        }
        self.modified = now;
        Some(AppPalette::load())
    }
}
