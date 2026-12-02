//! Games may borrow RAM: Hearth Memory's graphics layer (apps/memory/layer, VK_LAYER_HEARTH_memory) put in place or
//! taken away. It lives in your home folder only (no password, no restart, nothing on the system):
//!   ~/.local/share/hearth/memory/libhearth_memory_layer.so   the layer (copied from beside this program: the Store's copy)
//!   ~/.local/share/vulkan/implicit_layer.d/hearth_memory.json the loader's note that turns it on for every game
//!   ~/.config/hearth/memory-layer.json                        what the layer does (from Hearth Memory's own settings,
//!                                                             written only when you change them; one source of truth)
//! Off (Hearth Memory off, or "Games may borrow RAM" off): the loader's note is removed and games run as before.
//! A game started before a change keeps what it had until it's started again.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SO: &str = "libhearth_memory_layer.so";
pub const NAME: &str = "VK_LAYER_HEARTH_memory";

fn data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| crate::look::home().join(".local/share"))
}
fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| crate::look::home().join(".config"))
}
pub fn manifest() -> PathBuf {
    data().join("vulkan/implicit_layer.d/hearth_memory.json")
}
pub fn installed_so() -> PathBuf {
    data().join("hearth/memory").join(SO)
}
pub fn config_file() -> PathBuf {
    config_dir().join("hearth/memory-layer.json")
}

/// The layer that came with this program (the Store's copy has it beside the program).
pub fn bundled() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(SO);
    p.is_file().then_some(p)
}

/// Whether games go through it now.
pub fn is_on() -> bool {
    manifest().is_file() && installed_so().is_file()
}

fn write_atomic(f: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let part = f.with_extension("part");
    std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&part, f).map_err(|e| e.to_string())
}

/// The loader's note for the layer at `so`.
pub fn manifest_json(so: &Path) -> Value {
    json!({
        "file_format_version": "1.2.0",
        "layer": {
            "name": NAME,
            "type": "GLOBAL",
            "library_path": so.to_string_lossy(),
            "api_version": "1.3.0",
            "implementation_version": "1",
            "description": "Hearth Memory: the graphics card's memory and the PC's RAM as one pool",
            "disable_environment": { "HEARTH_MEMORY_LAYER_OFF": "1" }
        }
    })
}

/// What the layer does, from Hearth Memory's settings: on with Hearth Memory and "Games may borrow RAM", the share
/// ("Up to"), new memory to RAM once the card is 80% full, the processor's 4 GB kept.
pub fn layer_config(set: &Value) -> Value {
    let on = set.get("on").and_then(Value::as_bool).unwrap_or(false) && set.get("gamesBorrow").and_then(Value::as_bool).unwrap_or(true);
    let gb = set.get("gamesBorrowGb").and_then(Value::as_u64).unwrap_or(8);
    json!({ "on": on, "sharedGb": gb, "spillAt": 0.80, "keepGb": crate::KEEP / crate::look::GB, "onePool": true })
}

/// Puts the layer in place or takes it away, as the settings say. Ok(text) says what happened.
pub fn apply(set: &Value) -> Result<String, String> {
    let cfg = layer_config(set);
    write_atomic(&config_file(), serde_json::to_string_pretty(&cfg).unwrap_or_default().as_bytes())?;
    if cfg["on"].as_bool() != Some(true) {
        if manifest().exists() {
            std::fs::remove_file(manifest()).map_err(|e| e.to_string())?;
        }
        return Ok("Games use only the card's own memory again (a running game keeps its setting until it's started again).".into());
    }
    refresh()?;
    write_atomic(&manifest(), serde_json::to_string_pretty(&manifest_json(&installed_so())).unwrap_or_default().as_bytes())?;
    Ok(format!("Games now see the card's memory and {} GB of RAM as one pool. Start a game again for it to take effect.", cfg["sharedGb"]))
}

/// The layer in your home folder brought up to the one that came with this program (after a Store update).
pub fn refresh() -> Result<(), String> {
    let Some(b) = bundled() else {
        return if installed_so().is_file() { Ok(()) } else { Err("this copy of Hearth Memory came without its graphics layer: get Hearth Memory again from the Hearth Store".into()) };
    };
    let new = std::fs::read(&b).map_err(|e| e.to_string())?;
    if std::fs::read(installed_so()).map(|old| old == new).unwrap_or(false) {
        return Ok(());
    }
    // a new file, then renamed over the old one: a game that has the old one loaded keeps it
    write_atomic(&installed_so(), &new)
}

/// What the layer did for each game lately (its notes in ~/.cache/hearth/memory/games), newest first.
#[derive(Debug, Clone, Default)]
pub struct GameNote {
    pub game: String,
    pub when: u64,
    pub in_ram: u64,
    pub peak: u64,
    pub moved: u64,
    pub open: bool,
}

pub fn notes() -> Vec<GameNote> {
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| crate::look::home().join(".cache")).join("hearth/memory/games");
    let mut v: Vec<GameNote> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|j| GameNote {
            game: j["game"].as_str().unwrap_or("A game").to_string(),
            when: j["when"].as_u64().unwrap_or(0),
            in_ram: j["inRam"].as_u64().unwrap_or(0),
            peak: j["peakInRam"].as_u64().unwrap_or(0),
            moved: j["movedEarly"].as_u64().unwrap_or(0) + j["movedRefused"].as_u64().unwrap_or(0),
            open: j["open"].as_bool().unwrap_or(false),
        })
        .collect();
    v.sort_by(|a, b| b.when.cmp(&a.when));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_follows_the_settings() {
        assert_eq!(layer_config(&json!({}))["on"], false);
        assert_eq!(layer_config(&json!({"on": true}))["on"], true);
        assert_eq!(layer_config(&json!({"on": true, "gamesBorrow": false}))["on"], false);
        assert_eq!(layer_config(&json!({"on": true, "gamesBorrowGb": 12}))["sharedGb"], 12);
        let m = manifest_json(Path::new("/h/libhearth_memory_layer.so"));
        assert_eq!(m["layer"]["name"], NAME);
        assert_eq!(m["layer"]["library_path"], "/h/libhearth_memory_layer.so");
        assert!(m["layer"]["disable_environment"].is_object());
    }
}
