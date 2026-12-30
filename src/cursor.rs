//! GNOME's Adwaita cursors, with support for other installed XCursor themes.

pub mod theme;

use std::{collections::HashMap, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::element::memory::MemoryRenderBuffer,
    },
    input::pointer::CursorIcon,
    utils::Transform,
};
use tracing::warn;
use xcursor::{CursorTheme, parser::Image};

pub const DEFAULT_THEME: &str = "Adwaita";

pub struct CursorManager {
    theme: Option<CursorTheme>,
    pub theme_name: String,
    pub size: u32,
    cache: HashMap<(CursorIcon, u32), Vec<Image>>,
    buffers: HashMap<(CursorIcon, u32, usize), MemoryRenderBuffer>,
    override_icon: Option<CursorIcon>,
}

impl CursorManager {
    pub fn new(theme: Option<&str>, size: u32) -> Self {
        let name = resolve_theme(theme, std::env::var("XCURSOR_THEME").ok().as_deref());
        let size = if size == 0 {
            std::env::var("XCURSOR_SIZE").ok().and_then(|s| s.parse().ok()).unwrap_or(24)
        } else { size }.clamp(8, 256);
        // Make Xwayland and toolkits agree with us.
        // Safety: called during startup, before Lumen's helper threads are spawned.
        unsafe {
            std::env::set_var("XCURSOR_THEME", &name);
            // X11 apps draw cursors in physical pixels and libXcursor prefers this variable
            // over the scaled Xcursor.size Lumen sets, so 24 would be half size at 2x scale.
            // Wayland toolkits already default to 24.
            if size == 24 {
                std::env::remove_var("XCURSOR_SIZE");
            } else {
                std::env::set_var("XCURSOR_SIZE", size.to_string());
            }
        }
        CursorManager {
            theme: Some(CursorTheme::load(&name)),
            theme_name: name,
            size,
            cache: HashMap::new(),
            buffers: HashMap::new(),
            override_icon: None,
        }
    }

    /// Forces a cursor regardless of what clients asked for (used during resize).
    pub fn set_override(&mut self, icon: Option<CursorIcon>) {
        self.override_icon = icon;
    }

    pub fn override_icon(&self) -> Option<CursorIcon> {
        self.override_icon
    }

    fn images(&mut self, icon: CursorIcon, size: u32) -> &Vec<Image> {
        let theme = &self.theme;
        self.cache.entry((icon, size)).or_insert_with(|| {
            let fallback = CursorTheme::load(DEFAULT_THEME);
            for theme in theme.iter().chain(std::iter::once(&fallback)) {
                let names = std::iter::once(icon.name()).chain(icon.alt_names().iter().copied());
                for name in names {
                    if let Some(path) = theme.load_icon(name)
                        && let Ok(data) = std::fs::read(&path)
                        && let Some(images) = xcursor::parser::parse_xcursor(&data)
                        && !images.is_empty()
                    {
                        return nearest(images, size);
                    }
                }
            }
            warn!(?icon, "cursor shape unavailable in selected theme and Adwaita; using emergency shape");
            theme::images(icon, size)
        })
    }

    /// Keep presentation ticking for animated named cursors on an idle desktop.
    pub fn is_animated(&mut self, icon: CursorIcon, scale: u32) -> bool {
        let size = self.size.saturating_mul(scale.max(1)).clamp(8, 256);
        let images = self.images(icon, size);
        images.len() > 1 && images.iter().any(|image| image.delay > 0)
    }

    /// The image, hotspot and pixel size at the current animation time.
    pub fn get(&mut self, icon: CursorIcon, scale: u32, time: Duration) -> (MemoryRenderBuffer, (i32, i32), (i32, i32)) {
        let size = self.size.saturating_mul(scale.max(1)).clamp(8, 256);
        self.images(icon, size);
        let images = &self.cache[&(icon, size)];
        let total: u128 = images.iter().map(|i| u128::from(i.delay)).sum();
        let mut idx = 0;
        if total > 0 && images.len() > 1 {
            let mut t = time.as_millis() % total;
            for (i, img) in images.iter().enumerate() {
                if t < u128::from(img.delay) {
                    idx = i;
                    break;
                }
                t -= u128::from(img.delay);
            }
        }
        let img = &images[idx];
        let buffer = self
            .buffers
            .entry((icon, size, idx))
            .or_insert_with(|| {
                MemoryRenderBuffer::from_slice(
                    &img.pixels_rgba,
                    // XCursor pixels are native-endian ARGB words.
                    Fourcc::Argb8888,
                    (img.width as i32, img.height as i32),
                    1,
                    Transform::Normal,
                    None,
                )
            })
            .clone();
        (buffer, (img.xhot as i32, img.yhot as i32), (img.width as i32, img.height as i32))
    }

    /// The default cursor at `scale`× the configured size (for Xwayland).
    pub fn default_image_scaled(&mut self, scale: u32) -> Image {
        let size = self.size.saturating_mul(scale.max(1)).clamp(8, 256);
        self.default_image_size(size)
    }

    /// The default cursor at an exact physical pixel size (for fractional
    /// output scales such as 125% or 150%).
    pub fn default_image_size(&mut self, size: u32) -> Image {
        self.images(CursorIcon::Default, size)[0].clone()
    }
}

fn nearest(images: Vec<Image>, size: u32) -> Vec<Image> {
    let best = images
        .iter()
        .min_by_key(|i| i.size.abs_diff(size))
        .map(|i| i.size)
        .unwrap_or(size);
    images.into_iter().filter(|i| i.size == best).collect()
}

/// Migrate former defaults to GNOME's theme; preserve unrelated theme choices.
fn resolve_theme(configured: Option<&str>, inherited: Option<&str>) -> String {
    match configured.filter(|s| !s.trim().is_empty()).or(inherited.filter(|s| !s.trim().is_empty())) {
        None | Some("Lumen" | "breeze_cursors" | "Breeze" | "breeze") => DEFAULT_THEME.into(),
        Some(name) => name.into(),
    }
}

fn prepare_theme(size: u32) -> std::io::Result<()> {
    use std::{hash::{Hash, Hasher}, path::PathBuf};
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cache"));
    // The source fingerprint invalidates the cache whenever artwork/aliases change.
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    include_str!("cursor/theme.rs").hash(&mut hash);
    let root = cache.join(format!("lumen/cursors-{:x}-{size}", hash.finish()));
    let directory = root.join(theme::NAME);
    let mut sizes = theme::SIZES.to_vec();
    for scale in [1., 1.25, 1.5, 1.75, 2., 2.5, 3., 4.] {
        sizes.push((size as f64 * scale).round().clamp(8., 256.) as u32);
    }
    sizes.sort_unstable();
    sizes.dedup();
    if !directory.join(".complete").is_file() {
        // Build in a unique staging directory, publish the whole theme atomically.
        // Separate nested/session processes may both reach here on first launch.
        std::fs::create_dir_all(&root)?;
        let staging = root.join(format!(".Lumen-{}", std::process::id()));
        let result = (|| {
            theme::export(&staging, &sizes)?;
            std::fs::write(staging.join(".complete"), b"Lumen\n")?;
            match std::fs::rename(&staging, &directory) {
                Ok(()) => Ok(()),
                Err(_) if directory.join(".complete").is_file() => Ok(()),
                Err(error) => Err(error),
            }
        })();
        if staging.exists() { let _ = std::fs::remove_dir_all(staging); }
        result?;
    }
    // XCURSOR_PATH replaces the library defaults. Preserve user paths AND the
    // standard locations so unrelated themes and their inheritance still work.
    let mut paths = vec![root];
    if let Some(existing) = std::env::var_os("XCURSOR_PATH") {
        paths.extend(std::env::split_paths(&existing));
    }
    paths.push(std::env::var_os("XDG_DATA_HOME").map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share")).join("icons"));
    paths.push(home.join(".icons"));
    let data_dirs = std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    paths.extend(std::env::split_paths(&data_dirs).map(|p| p.join("icons")));
    paths.extend([PathBuf::from("/usr/share/pixmaps"), home.join(".cursors"), PathBuf::from("/usr/share/cursors/xorg-x11")]);
    let path = std::env::join_paths(paths).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    // Safety: same startup-only environment setup as CursorManager::new.
    unsafe { std::env::set_var("XCURSOR_PATH", path); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_animated_shapes_request_continuous_presentation() {
        let mut manager = CursorManager {
            theme: None, theme_name: theme::NAME.into(), size: 24,
            cache: HashMap::new(), buffers: HashMap::new(), override_icon: None,
        };
        assert!(!manager.is_animated(CursorIcon::Default, 1));
        assert!(!manager.is_animated(CursorIcon::SeResize, 2));
        assert!(manager.is_animated(CursorIcon::Wait, 1));
        assert!(manager.is_animated(CursorIcon::Progress, 2));
    }

    #[test]
    fn migrate_only_the_old_default() {
        assert_eq!(resolve_theme(None, None), "Adwaita");
        assert_eq!(resolve_theme(None, Some("breeze_cursors")), "Adwaita");
        assert_eq!(resolve_theme(Some("breeze_cursors"), None), "Adwaita");
        assert_eq!(resolve_theme(Some("Adwaita"), Some("breeze_cursors")), "Adwaita");
        assert_eq!(resolve_theme(None, Some("Bibata-Modern-Ice")), "Bibata-Modern-Ice");
        assert_eq!(resolve_theme(Some("Lumen"), Some("Adwaita")), "Adwaita");
        assert_eq!(resolve_theme(None, Some("Lumen")), "Adwaita");
        assert_eq!(resolve_theme(Some(""), Some("")), "Adwaita");
        assert_eq!(resolve_theme(Some("Bibata-Modern-Ice"), Some("Lumen")), "Bibata-Modern-Ice");
        assert_eq!(crate::config::Appearance::default().cursor_theme.as_deref(), Some("Adwaita"));
    }

    #[test]
    fn nearest_keeps_only_frames_of_the_selected_size() {
        let frames = [24, 48].into_iter().flat_map(|size| theme::images(CursorIcon::Wait, size)).collect();
        let chosen = nearest(frames, 40);
        assert_eq!(chosen.len(), 12);
        assert!(chosen.iter().all(|i| i.size == 48));
    }
}
