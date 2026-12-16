//! Only explicit keyboard toolbar actions write settings.
use hearth_ui::settings_file;
use serde_json::{json, Map, Value};
use std::path::Path;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Choice { Small, Medium, Large, Manual(bool) }

pub fn read(path: &Path) -> (Choice, bool) {
    let cfg = settings_file::read_json(path);
    let size = match cfg["size"].as_str() {
        Some("s") => Choice::Small,
        Some("l") => Choice::Large,
        _ => Choice::Medium,
    };
    (size, cfg["autoOpen"] == false)
}

pub fn save(path: &Path, choice: Choice) -> std::io::Result<()> {
    let (key, value) = match choice {
        Choice::Small => ("size", json!("s")),
        Choice::Medium => ("size", json!("m")),
        Choice::Large => ("size", json!("l")),
        Choice::Manual(on) => ("autoOpen", Value::Bool(!on)),
    };
    let mut change = Map::new();
    change.insert(key.into(), value);
    settings_file::merge_json(path, &change).map(|_| ())
}

// Untagged helper requests include both touch focus and controller focus.
// The Hearth menu has its own explicit action, independent of these events.
pub fn accept_open(manual_only: bool, explicit: bool, already_open: bool) -> bool {
    already_open || explicit || !manual_only
}

pub fn height(size: &str, w: f32, h: f32) -> u32 {
    let (share, least, wide): (f32, f32, f32) = match size {
        "s" => (0.34, 250.0, 0.20),
        "l" => (0.50, 320.0, 0.29),
        _ => (0.44, 290.0, 0.24),
    };
    (h * share).min(least.max(w * wide)).round().max(160.0).min(h.floor().max(1.0)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medium_and_automatic_by_default_then_saved_choices_survive() {
        let dir = std::env::temp_dir().join(format!("hearth-pad-options-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("osk.json");
        assert_eq!(read(&path), (Choice::Medium, false));
        assert!(!path.exists());
        std::fs::write(&path, r#"{"theme":"hearth"}"#).unwrap();
        save(&path, Choice::Small).unwrap();
        save(&path, Choice::Manual(true)).unwrap();
        assert_eq!(read(&path), (Choice::Small, true));
        assert_eq!(read(&settings_file::bak_path(&path)), (Choice::Small, false));
        save(&path, Choice::Large).unwrap();
        assert_eq!(read(&path), (Choice::Large, true));
        assert_eq!(settings_file::read_json(&path)["theme"], "hearth");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn manual_mode_blocks_focus_but_allows_explicit_open_and_password_transitions() {
        assert!(!accept_open(true, false, false));
        assert!(accept_open(true, true, false));
        assert!(accept_open(true, false, true));
        assert!(accept_open(false, false, false));
    }

    #[test]
    fn sizes_fit_logical_screen() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let (w,h) = (1280.0 / scale, 800.0 / scale);
            let medium = height("m",w,h);
            assert!(height("s",w,h) < medium);
            assert!(medium < height("l",w,h));
            assert!(height("l",w,h) as f32 <= h);
        }
        assert_eq!(height("m",1280.0,800.0),307);
    }
}
