//! Files-only preferences. Keep zoom separate from Settings' config.toml so
//! either application can save without discarding the other's preferences.
//! `lumen/files/zoom` contains the grid tile size in logical pixels.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const MIN_ZOOM: f32 = 64.0;
pub const MAX_ZOOM: f32 = 256.0;
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

pub fn zoom_path() -> PathBuf {
    config_root(std::env::var_os("XDG_CONFIG_HOME"), std::env::var_os("HOME"))
        .join("lumen/files/zoom")
}

fn config_root(xdg: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> PathBuf {
    xdg.map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(home.unwrap_or_else(|| "/".into())).join(".config"))
}

pub fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() { zoom.clamp(MIN_ZOOM, MAX_ZOOM) } else { MIN_ZOOM }
}

pub fn load_zoom(path: &Path) -> f32 {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .map(clamp_zoom)
        .unwrap_or(MIN_ZOOM)
}

pub fn save_zoom(path: &Path, zoom: f32) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| io::Error::other("zoom path has no parent"))?;
    fs::create_dir_all(parent)?;
    // A unique sibling and rename keep readers from seeing a partial write,
    // including when multiple Files windows save concurrently.
    let temp = parent.join(format!(
        ".zoom-{}-{}.tmp", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let result = (|| {
        writeln!(file, "{}", clamp_zoom(zoom))?;
        // Atomic replacement is sufficient for a UI preference; do not fsync on wheel events.
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "lumen-files-zoom-test-{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn zoom(&self) -> PathBuf { self.0.join("lumen/files/zoom") }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn missing_preference_defaults_to_minimum_without_writing() {
        let fixture = Fixture::new();
        assert_eq!(load_zoom(&fixture.zoom()), MIN_ZOOM);
        assert!(!fixture.zoom().exists());
    }

    #[test]
    fn zoom_survives_reloads_and_updates() {
        let fixture = Fixture::new();
        for zoom in [64.0, 112.0, 192.0, 256.0, 80.0] {
            save_zoom(&fixture.zoom(), zoom).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), zoom);
        }
        assert_eq!(fs::read_dir(fixture.zoom().parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn clamps_saved_and_loaded_values() {
        let fixture = Fixture::new();
        for (value, expected) in [(-10.0, MIN_ZOOM), (1024.0, MAX_ZOOM), (f32::NAN, MIN_ZOOM), (f32::INFINITY, MIN_ZOOM)] {
            save_zoom(&fixture.zoom(), value).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), expected);
            fs::write(fixture.zoom(), value.to_string()).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), expected);
        }
    }

    #[test]
    fn corrupt_preference_defaults_and_can_be_replaced() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.zoom().parent().unwrap()).unwrap();
        for text in [b"".as_slice(), b"broken", b"128 trailing junk", b"\xff"] {
            fs::write(fixture.zoom(), text).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), MIN_ZOOM);
            assert_eq!(fs::read(fixture.zoom()).unwrap(), text);
            save_zoom(&fixture.zoom(), 128.0).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), 128.0);
        }
    }

    #[test]
    fn preserves_unrelated_preferences_even_if_corrupt() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.zoom().parent().unwrap()).unwrap();
        let settings = fixture.0.join("lumen/config.toml");
        let other = fixture.0.join("lumen/files/other-preference");
        for config in ["[appearance]\nwallpaper = '/example.png'\n", "invalid config ["] {
            fs::write(&settings, config).unwrap();
            fs::write(&other, "keep me").unwrap();
            save_zoom(&fixture.zoom(), 160.0).unwrap();
            assert_eq!(load_zoom(&fixture.zoom()), 160.0);
            assert_eq!(fs::read_to_string(&settings).unwrap(), config);
            assert_eq!(fs::read_to_string(&other).unwrap(), "keep me");
        }
    }

    #[test]
    fn config_location_respects_xdg_without_mutating_environment() {
        assert_eq!(config_root(Some("/xdg".into()), Some("/home/test".into())), PathBuf::from("/xdg"));
        for xdg in [None, Some("".into()), Some("relative".into())] {
            assert_eq!(config_root(xdg, Some("/home/test".into())), PathBuf::from("/home/test/.config"));
        }
    }
}
