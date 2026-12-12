//! Your choices (red flag 9; board 5): ~/.config/nimbus/pc-remote-play.json, only through hearth-ui's settings_file.rs
//! (atomic, a .bak kept, merged under its lock, never defaults over a file that didn't read). Opening the app or a page
//! writes nothing: a choice is written the moment you change it, and only that choice. "This PC"'s two switches are the
//! PC's own (Settings › Remote play, hearth-remote-desktop): they're shown and changed there, never kept here.

use hearth_ui::settings_file;
use serde_json::{Map, Value};
use std::path::PathBuf;

pub fn path() -> PathBuf {
    crate::home().join(".config/nimbus/pc-remote-play.json")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    /// "screen" (match this screen), "720p", "1080p", "1440p", "4k".
    pub size: String,
    /// 30, 60, 120, or 0 for the screen's own.
    pub fps: u32,
    /// "auto", "sharper", "smoother", "low" (low signal).
    pub quality: String,
    pub hdr: bool,
    /// "best", "av1", "hevc", "h264".
    pub codec: String,
    /// Lower it by itself away from home (1080p 60, up to 30 Mbps).
    pub away_lower: bool,
    /// Ask first on a phone's hotspot (metered).
    pub hotspot_ask: bool,
    pub controller: bool,
    /// "auto", "desktop", "games".
    pub mouse: String,
    /// "device" (this device's), "stereo", "surround".
    pub sound: String,
    pub mic: bool,
    /// Lowest latency, matching Moonlight (the owner, Dec 12, 2026): Moonlight's own stream for the lowest delay
    /// (at most 1080p, this screen's frame rate, Moonlight's bitrate, HEVC or H.264). Off until you turn it on.
    pub low_latency: bool,
    /// The file couldn't be read (and wasn't restored from its .bak): nothing is written until it can be.
    pub unreadable: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            size: "screen".into(),
            fps: 0,
            quality: "auto".into(),
            hdr: true,
            codec: "best".into(),
            away_lower: true,
            hotspot_ask: true,
            controller: true,
            mouse: "auto".into(),
            sound: "device".into(),
            mic: false,
            low_latency: false,
            unreadable: false,
        }
    }
}

fn s(m: &Map<String, Value>, k: &str, ok: &[&str], d: &str) -> String {
    m.get(k).and_then(Value::as_str).filter(|v| ok.contains(v)).unwrap_or(d).to_string()
}
fn b(m: &Map<String, Value>, k: &str, d: bool) -> bool {
    m.get(k).and_then(Value::as_bool).unwrap_or(d)
}

pub fn from_map(m: &Map<String, Value>) -> Prefs {
    let d = Prefs::default();
    Prefs {
        size: s(m, "size", &["screen", "720p", "1080p", "1440p", "4k"], &d.size),
        fps: m.get("fps").and_then(Value::as_u64).filter(|v| [0, 30, 60, 120].contains(v)).map(|v| v as u32).unwrap_or(d.fps),
        quality: s(m, "quality", &["auto", "sharper", "smoother", "low"], &d.quality),
        hdr: b(m, "hdr", d.hdr),
        codec: s(m, "codec", &["best", "av1", "hevc", "h264"], &d.codec),
        away_lower: b(m, "awayLower", d.away_lower),
        hotspot_ask: b(m, "hotspotAsk", d.hotspot_ask),
        controller: b(m, "controller", d.controller),
        mouse: s(m, "mouse", &["auto", "desktop", "games"], &d.mouse),
        sound: s(m, "sound", &["device", "stereo", "surround"], &d.sound),
        mic: b(m, "mic", d.mic),
        low_latency: b(m, "lowLatency", d.low_latency),
        unreadable: false,
    }
}

pub fn load() -> Prefs {
    load_from(&path())
}

pub fn load_from(p: &std::path::Path) -> Prefs {
    match settings_file::read(p) {
        settings_file::Read::Ok(m) | settings_file::Read::Restored(m) => from_map(&m),
        settings_file::Read::Missing => Prefs::default(),
        _ => Prefs { unreadable: true, ..Prefs::default() },
    }
}

/// Writes one change (merged into what's there). Refused while the file can't be read.
pub fn set(p: &Prefs, key: &str, v: Value) -> Result<(), String> {
    set_in(&path(), p, key, v)
}

pub fn set_in(file: &std::path::Path, p: &Prefs, key: &str, v: Value) -> Result<(), String> {
    if p.unreadable {
        return Err("Your settings file couldn't be read, so nothing was saved (it's left as it is).".into());
    }
    let mut m = Map::new();
    m.insert(key.to_string(), v);
    settings_file::merge_json(file, &m).map(|_| ()).map_err(|e| format!("Couldn't save it: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_choices_and_a_broken_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("pc-remote-play.json");
        let p = load_from(&f);
        assert_eq!(p, Prefs::default());
        assert!(!f.exists(), "reading writes nothing");
        set_in(&f, &p, "fps", json!(120)).unwrap();
        set_in(&f, &p, "codec", json!("hevc")).unwrap();
        assert!(!load_from(&f).low_latency, "Lowest latency is off until it's turned on");
        set_in(&f, &p, "lowLatency", json!(true)).unwrap();
        assert!(load_from(&f).low_latency, "and remembered once it is");
        let q = load_from(&f);
        assert_eq!((q.fps, q.codec.as_str(), q.quality.as_str()), (120, "hevc", "auto"));
        std::fs::write(&f, "{\"fps\": 60, \"other\": 1}").unwrap();
        set_in(&f, &load_from(&f), "mic", json!(true)).unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.contains("\"other\"") && t.contains("60"), "merge-on-write keeps the rest");
        assert_eq!(from_map(json!({"fps": 75, "size": "8k"}).as_object().unwrap()).fps, 0);
        std::fs::write(&f, "{broken").unwrap();
        let _ = std::fs::remove_file(settings_file::bak_path(&f));
        let bad = load_from(&f);
        assert!(bad.unreadable);
        assert!(set_in(&f, &bad, "fps", json!(60)).is_err(), "a broken file is never written over");
    }
}
