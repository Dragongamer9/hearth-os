//! Games may borrow RAM: Hearth Memory's graphics layer (apps/memory/layer, VK_LAYER_HEARTH_memory), system-wide (the
//! owner, Dec 2, 2026: "Making it system wide be better"): every Vulkan program of every person on the PC, Steam's
//! games and Game Mode included.
//!   /usr/lib/hearth/memory/libhearth_memory_layer.so          the layer   } a small package, hearth-memory-layer, put on
//!   /usr/share/vulkan/implicit_layer.d/hearth_memory.json     the loader's note } with your admin password once (and
//!                                                               again only when a Store update brings a new layer)
//!   ~/.config/hearth/memory-layer.json                        what it does for you (from Hearth Memory's own settings,
//!                                                             written only when you change them; one source of truth)
//!   /etc/hearth/memory-layer.json                             what it does for the PC's other people (written with
//!                                                             the package, from your choices then)
//! Off ("Games may borrow RAM" or Hearth Memory off): your file says off and the layer does nothing in your programs; no
//! password. Without the admin password it goes in your home folder instead (~/.local/share/hearth/memory and
//! ~/.local/share/vulkan/implicit_layer.d): your own programs only. A program started before a change keeps what it
//! had until it's started again.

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
pub const SYS_SO: &str = "/usr/lib/hearth/memory/libhearth_memory_layer.so";
pub const SYS_MANIFEST: &str = "/usr/share/vulkan/implicit_layer.d/hearth_memory.json";
pub const SYS_CONFIG: &str = "/etc/hearth/memory-layer.json";
pub const PACKAGE: &str = "hearth-memory-layer";

/// The system-wide layer is on the PC.
pub fn system() -> bool {
    Path::new(SYS_MANIFEST).is_file() && Path::new(SYS_SO).is_file()
}
/// The system-wide layer is older than the one that came with this program (a Store update brought a new one).
pub fn system_outdated() -> bool {
    match (bundled(), system()) {
        (Some(b), true) => std::fs::read(b).ok() != std::fs::read(SYS_SO).ok(),
        _ => false,
    }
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

/// Whether the layer is on this PC for you (system-wide, or in your home folder).
pub fn is_on() -> bool {
    system() || (manifest().is_file() && installed_so().is_file())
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

/// What happens after the settings changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Done(String),
    /// the system-wide layer has to be put on the PC (or brought up to date): install_system(), off the window's thread
    Install,
}

/// Your settings for the layer written; Next::Install when the system-wide layer isn't on the PC (or is older).
pub fn apply(set: &Value) -> Result<Next, String> {
    let cfg = layer_config(set);
    write_atomic(&config_file(), serde_json::to_string_pretty(&cfg).unwrap_or_default().as_bytes())?;
    if cfg["on"].as_bool() != Some(true) {
        return Ok(Next::Done("Programs use only the card's own memory again (one already running keeps its setting until it's started again).".into()));
    }
    if !system() || system_outdated() {
        return Ok(Next::Install);
    }
    // the system-wide one is here: a home-folder copy from before isn't needed
    let _ = std::fs::remove_file(manifest());
    Ok(Next::Done(on_text(&cfg)))
}

fn on_text(cfg: &Value) -> String {
    format!("Every program now sees the card's memory and {} GB of RAM as one pool. Start a game again for it to take effect.", cfg["sharedGb"])
}

/// The system-wide layer put on the PC (asks for the administrator's password). Without the password: your home
/// folder's copy instead, for your own programs.
pub fn install_system(set: &Value) -> Result<String, String> {
    let cfg = layer_config(set);
    let Some(b) = bundled() else {
        return Err("this copy of Hearth Memory came without its graphics layer: get Hearth Memory again from the Hearth Store".into());
    };
    let so = std::fs::read(&b).map_err(|e| e.to_string())?;
    let man = serde_json::to_string_pretty(&manifest_json(Path::new(SYS_SO))).unwrap_or_default();
    let others = serde_json::to_string_pretty(&cfg).unwrap_or_default();
    // the package's own version only orders its copies (a newer one replaces an older one); it isn't Hearth's
    let ver = format!("1.{}", crate::look::now());
    let files: Vec<(&str, Vec<u8>, u32)> = vec![(SYS_SO, so, 0o644), (SYS_MANIFEST, man.into_bytes(), 0o644), (SYS_CONFIG, others.into_bytes(), 0o644)];
    let r = crate::debs::build_bytes(PACKAGE, &ver, "Hearth Memory: the graphics card's memory and the PC's RAM as one pool for every program", &files, "").and_then(|deb| crate::debs::install(&deb));
    match r {
        Ok(()) => {
            let _ = std::fs::remove_file(manifest());
            Ok(on_text(&cfg))
        }
        Err(e) => {
            // your own programs still get it, from your home folder
            refresh()?;
            write_atomic(&manifest(), serde_json::to_string_pretty(&manifest_json(&installed_so())).unwrap_or_default().as_bytes())?;
            Ok(format!("It couldn't go on the whole PC ({e}), so it's on for your own programs from your home folder. {}", on_text(&cfg)))
        }
    }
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
