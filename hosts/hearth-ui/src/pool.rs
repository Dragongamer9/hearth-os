//! One pool: when Hearth Memory has the graphics card's memory and the RAM working as one (its graphics layer on,
//! ~/.config/hearth/memory-layer.json), Hearth's own screens show memory as one number, RAM plus the card's own memory
//! (the owner, Dec 2, 2026: "only shows as 1 pool of ram"). Linux's own counters stay what's physically there.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Whether memory is shown as one pool (read at most every 5 seconds).
pub fn on() -> bool {
    static C: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut c = C.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, v)) = *c {
        if t.elapsed() < Duration::from_secs(5) {
            return v;
        }
    }
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".config"));
    let v = std::fs::read_to_string(dir.join("hearth/memory-layer.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .map(|j| j["on"].as_bool() == Some(true) && j["onePool"].as_bool() != Some(false))
        .unwrap_or(false);
    *c = Some((Instant::now(), v));
    v
}

/// A graphics card with its own memory (not built-in graphics, whose memory is the RAM already).
pub fn own_memory(vendor: &str, vram_total: u64) -> bool {
    let v = vendor.to_lowercase();
    v.contains("nvidia") || (vram_total >= 4 << 30 && !v.contains("intel"))
}

/// (used, total) as shown: the RAM's, plus the cards' own memory when it's one pool.
pub fn shown(ram_used: u64, ram_total: u64, cards: impl Iterator<Item = (String, u64, u64)>) -> (u64, u64) {
    if !on() {
        return (ram_used, ram_total);
    }
    cards.filter(|(v, t, _)| own_memory(v, *t)).fold((ram_used, ram_total), |(u, t), (_, ct, cu)| (u + cu, t + ct))
}
