//! Saves between your own devices (Settings › Your devices › Saves). The owner, Dec 12, 2026: "my game saves aren't
//! syncing from other devices … honestly I don't know if it has ever worked". It hadn't: Saves follow you needed a
//! Hearth Storage server nobody had set up, and only Hearth's own (archived) Game Mode asked for a save before a game.
//!
//! How it works now:
//! - **One PC keeps the saves** (the owner: his desktop). Every other device of yours sends its saves there and gets
//!   the newest from there, over Hearth Link (encrypted, at home or away). The PC that keeps them syncs its own saves
//!   with its store the same way, without the network. Family and friends' devices are never part of it.
//! - **A switch per device**, `savesSync` in Hearth Link's saves-sync.json (red flag 9: read fresh every time,
//!   written merged with .bak, never over a file that can't be read). It's set once by itself (the owner: "on by
//!   default for HIS own devices only … write it once as a one-time default, mark it in Changed lately with Undo,
//!   and never change it again by itself"): a desktop that's the main PC of your other devices (their names start
//!   with its name, like chris-hearth and chris-hearth-laptop) keeps them; another device uses the desktop that says
//!   it keeps them; any other desktop (like a parent's PC paired as one of yours) stays off. `defaulted` marks it
//!   done, so Undo (which takes `savesSync` away again) leaves it off for good.
//! - **When**: after a game closes (Steam's own game processes are watched, so Steam Game Mode counts, and Hearth's
//!   own starts say so), at sign-in, after waking from sleep, and every 15 minutes; never while a game runs.
//! - **What**: every game Hearth can find saves for: Steam (with or without Steam Cloud), Epic and GOG (with or
//!   without their cloud saves), native Linux games and games in Proton prefixes, through Ludusavi's list of where
//!   games keep their saves (hearth-core save_manifest/save_locate, the same as Hearth Games' Saves), and emulators'
//!   save folders (EMUS). Games in Proton prefixes the list doesn't know keep their whole Windows user folder, as
//!   Saves follow you did.
//! - **Not fighting the stores' own clouds**: only files at rest are read or written: never while a game runs, never
//!   while Steam is syncing its cloud (its cloud log changed in the last 2 minutes), never a save written in the last
//!   90 seconds; Steam's own folder for cloud files (userdata) is left to Steam. When Steam Cloud is asking which save
//!   to keep for a game, Hearth leaves that game alone until it's answered (Steam's choice wins).
//! - **Never overwritten**: each device remembers which version of the kept save it last had and what its own save
//!   looked like then (by content, so a store's cloud putting the same files back isn't a change). Only one side
//!   changed: it goes the other way. Both changed: both are kept as they are and you pick (Keep this device's, Keep
//!   the other one, or Keep both: the other one is copied into Saved Games › Hearth save copies). What's replaced is
//!   kept: on the PC that keeps them the last 5 versions, on the device the last 3 of each changed file.
//! - Each game's save is gathered into a mirror folder (`save-mirror/<game>/<place>/<path>`), which is what travels,
//!   with saves.rs's safe pieces: a pull lands in a staging folder, is checked (files, bytes) and swapped in; then its
//!   files are put in place one by one (the one there backed up first). Nothing here is ever deleted.

use crate::node::Node;
use crate::saves::{copy_tree, finalize_push, info, list, prune, save_key, stamp, staging_of, user_dir, verify_and_swap, with_state, load_state};
use crate::storage::PREFIX_SKIP;
use hearth_core::save_locate::{self as locate, Place};
use hearth_core::save_manifest::{self, Entry};
use hearth_core::settings_file as sf;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A sweep at least this often while nothing else asks for one.
pub const EVERY_MS: u64 = 15 * 60_000;
/// A save file written in the last 90 s is still being written.
pub const QUIET_MS: u64 = 90_000;
/// Steam's cloud log changed in the last 2 minutes: Steam is syncing.
pub const CLOUD_QUIET_MS: u64 = 120_000;
const TICK: Duration = Duration::from_secs(30);
const KEEP_FILES: usize = 3;
const COPY_MAX: Duration = Duration::from_secs(600);
const WHO_DEFAULT: &str = "Hearth (one-time default)";
pub const UNREADABLE: &str = "The save-sync settings file couldn't be read, so Hearth isn't changing anything. Turn save sync on or off here to start it over (the damaged file is kept aside)";

/// Something asked for a sweep soon (a game Hearth started has closed).
static KICK: AtomicBool = AtomicBool::new(false);
/// A sweep or a choice is changing saves right now.
static BUSY: AtomicBool = AtomicBool::new(false);
// Saves have priority. They never wait for a Theater network request.
static SAVE_START: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub(crate) fn saves_busy() -> bool { BUSY.load(Ordering::SeqCst) }

async fn when_idle<T>(busy: &AtomicBool, start: &tokio::sync::Notify,
                      work: impl std::future::Future<Output = Result<T,String>>) -> Result<T,String> {
    let started = start.notified();
    let later = || "Game saves are syncing. Theater will retry later.".to_string();
    if busy.load(Ordering::SeqCst) { return Err(later()); }
    tokio::select! {
        biased;
        _ = started => Err(later()),
        result = work => result,
    }
}

pub(crate) async fn theater_when_idle<T>(work: impl std::future::Future<Output = Result<T,String>>) -> Result<T,String> {
    when_idle(&BUSY, &SAVE_START, work).await
}

#[tokio::test]
async fn theater_pass_does_not_block_a_save_sync() {
    let busy = AtomicBool::new(false);
    let start = tokio::sync::Notify::new();
    let mut request = Box::pin(when_idle(&busy, &start, std::future::pending::<Result<(),String>>()));
    tokio::select! {
        biased;
        _ = &mut request => panic!("idle Theater request should be pending"),
        _ = std::future::ready(()) => {}
    }
    assert!(!busy.swap(true, Ordering::SeqCst));
    start.notify_waiters();
    tokio::select! {
        biased;
        result = request => assert!(result.is_err()),
        _ = std::future::ready(()) => panic!("save had to wait for Theater"),
    }
    assert!(when_idle(&busy, &start, async { Ok(()) }).await.is_err());
    busy.store(false, Ordering::SeqCst);
    assert!(when_idle(&busy, &start, async { Ok(()) }).await.is_ok());
}
/// The last sweep: {at, online, error, hubName, ...}.
static LAST: Mutex<Option<Value>> = Mutex::new(None);
/// Each file's content hash, by (size, time): saves are hashed again only when they change.
static HASHES: Mutex<Option<HashMap<PathBuf, (u64, u128, String)>>> = Mutex::new(None);

// ------------------------------------------------------------------ the switch (saves-sync.json)

pub fn cfg_path(dir: &Path) -> PathBuf { dir.join("saves-sync.json") }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cfg {
    pub on: bool,
    /// "me", a paired device's id, or "" (not picked yet).
    pub holder: String,
    /// The one-time default has been decided (or you changed it yourself).
    pub defaulted: bool,
    pub unreadable: bool,
}

pub fn read_cfg(dir: &Path) -> Cfg {
    match sf::read(&cfg_path(dir)) {
        sf::Read::Missing => Cfg::default(),
        sf::Read::Unreadable => Cfg { unreadable: true, ..Default::default() },
        r => {
            let m = r.map().unwrap_or_default();
            Cfg {
                on: m.get("savesSync") == Some(&Value::Bool(true)),
                holder: m.get("savesHolder").and_then(Value::as_str).unwrap_or("").to_string(),
                defaulted: m.contains_key("defaulted"),
                unreadable: false,
            }
        }
    }
}

/// Changes keys of saves-sync.json (Null takes one away), merged into the latest file; `who` puts the switch's change
/// in Settings' Changed lately (with Undo).
pub fn write_cfg(dir: &Path, changes: &[(&str, Value)], who: Option<&str>) -> Result<(), String> {
    let path = cfg_path(dir);
    // A file that can't be read is never written over by Hearth itself; your own change starts it over (the damaged
    // copy is kept aside by settings_file).
    if who != Some("you") && matches!(sf::read(&path), sf::Read::Unreadable) { return Err(UNREADABLE.into()); }
    let mut seen: Vec<(String, Value, Value)> = Vec::new();
    sf::update_json(&path, |m| {
        for (k, v) in changes {
            let old = m.get(*k).cloned().unwrap_or(Value::Null);
            if v.is_null() { m.remove(*k); } else { m.insert(k.to_string(), v.clone()); }
            if old != *v && *k == "savesSync" { seen.push((k.to_string(), old, v.clone())); }
        }
    }).map_err(|e| format!("Couldn't save it ({e})"))?;
    if let Some(w) = who { for (k, old, new) in seen { history_add(&path, &k, old, new, w); } }
    Ok(())
}

/// Settings' change history (hearth_settings_io.py history_add: ~/.local/state/nimbus/settings-history.json).
pub fn history_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("nimbus").join("settings-history.json")
}

pub fn history_add(file: &Path, key: &str, from: Value, to: Value, who: &str) {
    let p = history_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let now = crate::now_ms() / 1000;
    let r = sf::update_json(&p, |m| {
        let n = m.get("next").and_then(Value::as_i64).unwrap_or(1);
        let mut items = m.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
        items.push(json!({"id": n, "file": file.to_string_lossy(), "key": key, "from": from, "to": to, "who": who, "at": now}));
        let skip = items.len().saturating_sub(200);
        m.insert("changes".into(), Value::Array(items.into_iter().skip(skip).collect()));
        m.insert("next".into(), json!(n + 1));
    });
    if let Err(e) = r { eprintln!("hearth-link: saves: the change history wasn't written ({e})"); }
}

// ------------------------------------------------------------------ the one-time default

#[derive(Debug, Clone, PartialEq)]
pub enum Start {
    /// This desktop keeps your devices' saves.
    Hold,
    /// Left off (a desktop that isn't the main PC of your other devices).
    Off,
    /// Ask these desktops (most likely first) which one keeps your saves.
    Ask(Vec<String>),
    /// No desktop of yours yet: decided later.
    Wait,
}

/// `main` names the device `other` belongs with: "chris-hearth" and "chris-hearth-laptop".
pub fn heads(main: &str, other: &str) -> bool {
    let (m, o) = (main.trim().to_lowercase(), other.trim().to_lowercase());
    !m.is_empty() && o.len() > m.len() + 1 && o.starts_with(&m) && matches!(o.as_bytes()[m.len()], b'-' | b' ' | b'_' | b'.')
}

/// What this device's save sync starts as: `mine` are your paired devices (id, name, kind).
pub fn start_for(me_name: &str, me_kind: &str, mine: &[(String, String, String)]) -> Start {
    let plays = |k: &str| !matches!(k, "tv" | "truck");
    if me_kind == "desktop" {
        return if mine.iter().any(|(_, n, k)| plays(k) && heads(me_name, n)) { Start::Hold } else { Start::Off };
    }
    if matches!(me_kind, "tv" | "truck") { return Start::Off; }
    let mut c: Vec<&(String, String, String)> = mine.iter().filter(|(_, _, k)| k == "desktop").collect();
    if c.is_empty() { return Start::Wait; }
    c.sort_by_key(|(_, n, _)| std::cmp::Reverse(if heads(n, me_name) { n.len() } else { 0 }));
    Start::Ask(c.into_iter().map(|x| x.0.clone()).collect())
}

// ------------------------------------------------------------------ which games, and where their saves are

/// Emulators' save folders (each place: the usual folder, then its Flatpak's), relative to home.
pub const EMUS: &[(&str, &str, &[(&str, &[&str])])] = &[
    ("retroarch", "RetroArch", &[("saves", &[".config/retroarch/saves", ".var/app/org.libretro.RetroArch/config/retroarch/saves"]),
                                  ("states", &[".config/retroarch/states", ".var/app/org.libretro.RetroArch/config/retroarch/states"])]),
    ("dolphin", "Dolphin (GameCube and Wii)", &[("gc", &[".local/share/dolphin-emu/GC", ".var/app/org.DolphinEmu.dolphin-emu/data/dolphin-emu/GC"]),
                                                 ("wii", &[".local/share/dolphin-emu/Wii/title", ".var/app/org.DolphinEmu.dolphin-emu/data/dolphin-emu/Wii/title"])]),
    ("pcsx2", "PCSX2 (PlayStation 2)", &[("memcards", &[".config/PCSX2/memcards", ".var/app/net.pcsx2.PCSX2/config/PCSX2/memcards"])]),
    ("duckstation", "DuckStation (PlayStation)", &[("memcards", &[".local/share/duckstation/memcards", ".var/app/org.duckstation.DuckStation/data/duckstation/memcards"])]),
    ("ppsspp", "PPSSPP (PSP)", &[("savedata", &[".config/ppsspp/PSP/SAVEDATA", ".var/app/org.ppsspp.PPSSPP/config/ppsspp/PSP/SAVEDATA"])]),
    ("rpcs3", "RPCS3 (PlayStation 3)", &[("savedata", &[".config/rpcs3/dev_hdd0/home/00000001/savedata", ".var/app/net.rpcs3.RPCS3/config/rpcs3/dev_hdd0/home/00000001/savedata"])]),
    ("ryujinx", "Ryujinx (Switch)", &[("save", &[".config/Ryujinx/bis/user/save", ".var/app/org.ryujinx.Ryujinx/config/Ryujinx/bis/user/save"])]),
    ("cemu", "Cemu (Wii U)", &[("save", &[".local/share/Cemu/mlc01/usr/save", ".var/app/info.cemu.Cemu/data/Cemu/mlc01/usr/save"])]),
];

/// One game's save on this device.
#[derive(Debug, Clone, Default)]
pub struct SaveSet {
    pub gid: String,
    pub title: String,
    /// Every place a file of it can be in: (name, folder here, whether the whole folder is the save).
    pub places: Vec<(String, PathBuf, bool)>,
    /// Single files from the save-location list: (place, path inside it).
    pub files: Vec<(String, PathBuf)>,
    /// Steam's folder and the game's app id, for Steam Cloud's checks.
    pub steam: Option<(PathBuf, String)>,
    /// Its store keeps a cloud copy too.
    pub cloud: bool,
}

impl SaveSet {
    pub fn root(&self, place: &str) -> Option<&PathBuf> { self.places.iter().find(|p| p.0 == place).map(|p| &p.1) }
}

/// What a game is before its save is looked for: its title and ids, and its places.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub title: String,
    pub steam_id: Option<u64>,
    pub gog_id: Option<u64>,
    pub folder: Option<String>,
    pub place: Option<Place>,
    /// Folders that are the save as a whole (an emulator's, or Beacon's prefix).
    pub whole: Vec<(String, PathBuf)>,
    pub steam: Option<(PathBuf, String)>,
    pub cloud: bool,
    /// Needs the save-location list (otherwise its prefix's Windows user folder is the save).
    pub listed: bool,
}

fn xdg(var: &str, home: &Path, rel: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(rel))
}

fn place_for(home: &Path, store: &str, base: Option<PathBuf>, roots: Vec<PathBuf>, prefix: Option<PathBuf>, app: Option<u64>) -> Place {
    Place {
        home: home.to_path_buf(), xdg_data: xdg("XDG_DATA_HOME", home, ".local/share"), xdg_config: xdg("XDG_CONFIG_HOME", home, ".config"),
        store: store.into(), base, roots, prefix, steam_dir: None, steam_app: app, user: std::env::var("USER").unwrap_or_default(),
    }
}

/// The folder holding drive_c in a Proton or Wine prefix.
fn drive_c_parent(p: &Path) -> Option<PathBuf> {
    if p.join("pfx/drive_c").is_dir() { Some(p.join("pfx")) } else if p.join("drive_c").is_dir() { Some(p.to_path_buf()) } else { None }
}

fn read_json_file(p: &Path) -> Value { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }

/// Every game on this device that can have a save: steam:<app>, epic:<app>, gog:<id>, emu:<name>.
pub fn local_games(home: &Path) -> Vec<String> {
    let mut out: Vec<String> = crate::games::steam_installed(home).into_iter().map(|g| format!("steam:{}", g.1)).collect();
    if let Some(m) = read_json_file(&hearth_core::stores::epic::config().join("installed.json")).as_object() {
        out.extend(m.keys().map(|k| format!("epic:{k}")));
    }
    if let Some(m) = read_json_file(&hearth_core::paths::data_dir().join("library.json"))["gogInstalls"].as_object() {
        out.extend(m.keys().map(|k| format!("gog:{k}")));
    }
    for (id, _, places) in EMUS {
        if places.iter().any(|(_, c)| c.iter().any(|r| home.join(r).is_dir())) { out.push(format!("emu:{id}")); }
    }
    out
}

/// What this device knows about a game, or why its save isn't synced here.
pub fn find_game(home: &Path, gid: &str) -> Result<Found, String> {
    let (store, id) = gid.split_once(':').unwrap_or(("", gid));
    match store {
        "steam" => {
            let Some((lib, appid, name, dir, _, _)) = crate::games::steam_installed(home).into_iter().find(|g| g.1 == id) else { return Err("Not installed here".into()) };
            let steam = hearth_core::steam::steam_path(home);
            let prefix = drive_c_parent(&lib.join("steamapps/compatdata").join(&appid));
            let mut roots = vec![lib.clone()];
            if let Some(s) = &steam { roots.push(s.clone()); }
            let place = place_for(home, "steam", Some(lib.join("steamapps/common").join(&dir)), roots, prefix, appid.parse().ok());
            let cloud = steam.as_ref().map(|s| crate::saves::steam_cloud(s, &appid)).unwrap_or(false);
            Ok(Found { title: name, steam_id: appid.parse().ok(), folder: Some(dir), place: Some(place), steam: steam.map(|s| (s, appid)), cloud, listed: true, ..Default::default() })
        }
        "epic" => {
            let m = read_json_file(&hearth_core::stores::epic::config().join("installed.json"));
            let g = &m[id];
            let Some(install) = g["install_path"].as_str().map(PathBuf::from) else { return Err("Not installed here".into()) };
            let prefix = drive_c_parent(&hearth_core::stores::prefix_of("epic", id));
            let place = place_for(home, "epic", Some(install.clone()), vec![], prefix, None);
            let cloud = crate::saves::epic_cloud(&hearth_core::stores::epic::config(), id);
            Ok(Found { title: g["title"].as_str().unwrap_or(id).to_string(), folder: install.file_name().map(|f| f.to_string_lossy().to_string()), place: Some(place), cloud, listed: true, ..Default::default() })
        }
        "gog" => {
            let lib = read_json_file(&hearth_core::paths::data_dir().join("library.json"));
            let Some(install) = lib["gogInstalls"][id].as_str().map(PathBuf::from) else { return Err("Not installed here".into()) };
            let info = read_json_file(&install.join(format!("goggame-{id}.info")));
            let title = info["name"].as_str().map(str::to_string).or_else(|| install.file_name().map(|f| f.to_string_lossy().to_string())).unwrap_or_else(|| id.to_string());
            let prefix = drive_c_parent(&hearth_core::stores::prefix_of("gog", id));
            let place = place_for(home, "gog", Some(install.clone()), vec![], prefix, None);
            Ok(Found { title, gog_id: id.parse().ok(), folder: install.file_name().map(|f| f.to_string_lossy().to_string()), place: Some(place), cloud: true, listed: true, ..Default::default() })
        }
        "beacon" => {
            let Some(folder) = crate::games::safe_folder(id) else { return Err("Not a game Hearth can sync".into()) };
            let data = xdg("XDG_DATA_HOME", home, ".local/share");
            let bases = [data.join("beacon"), home.join(".var/app").join(hearth_core::beacon::FLATPAK_ID).join("data/beacon")];
            let u = bases.iter().flat_map(|b| [b.join("prefixes").join(&folder), b.join("prefix").join(&folder)]).find_map(|p| user_dir(&p))
                .ok_or("Beacon hasn't set this game up on this device yet")?;
            Ok(Found { title: id.to_string(), whole: vec![("prefix-user".into(), u)], ..Default::default() })
        }
        "emu" => {
            let Some((_, title, places)) = EMUS.iter().find(|e| e.0 == id) else { return Err("Hearth doesn't sync this game's saves".into()) };
            let whole: Vec<(String, PathBuf)> = places.iter().filter_map(|(n, c)| c.iter().map(|r| home.join(r)).find(|p| p.is_dir()).map(|p| (n.to_string(), p))).collect();
            if whole.is_empty() { return Err("Not set up on this device".into()); }
            Ok(Found { title: title.to_string(), whole, ..Default::default() })
        }
        _ => Err("Hearth doesn't sync this game's saves".into()),
    }
}

/// The save-location list's entries for these games, kept in `save-places.json` (looked up again when the list
/// changes), so the whole list is only read when a new game turns up. None: the list isn't here yet.
pub fn entries_for(dir: &Path, games: &[(String, Found)]) -> Option<HashMap<String, Option<Entry>>> {
    let cache_path = dir.join("save-places.json");
    let cache = read_json_file(&cache_path);
    let list_file = std::env::var_os("HEARTH_SAVES_MANIFEST").map(PathBuf::from).unwrap_or_else(|| save_manifest::cache_dir().join("manifest.json"));
    let list_at = std::fs::metadata(&list_file).map(|m| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)).unwrap_or(0);
    let fresh = cache["listAt"].as_u64() == Some(list_at) && list_at > 0;
    let mut out: HashMap<String, Option<Entry>> = HashMap::new();
    let mut missing = false;
    for (gid, _) in games.iter().filter(|g| g.1.listed) {
        match cache["games"].get(gid) {
            Some(v) if fresh => { out.insert(gid.clone(), serde_json::from_value::<Option<Entry>>(v.clone()).ok().flatten()); }
            _ => missing = true,
        }
    }
    if !missing { return Some(out); }
    // Downloaded at most every 6 hours when it isn't here (Hearth Games' Saves keeps it fresh too).
    let tried = cache["tried"].as_u64().unwrap_or(0);
    if list_at == 0 && crate::now_ms().saturating_sub(tried) < 6 * 3_600_000 { return None; }
    let loaded = save_manifest::load(false);
    let Ok((m, _)) = loaded else {
        let mut c = cache.clone();
        if !c.is_object() { c = json!({}); }
        c["tried"] = json!(crate::now_ms());
        let _ = crate::write_atomic(&cache_path, c.to_string().as_bytes());
        return None;
    };
    let list_at = std::fs::metadata(&list_file).map(|m| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)).unwrap_or(0);
    let mut keep = serde_json::Map::new();
    for (gid, f) in games.iter().filter(|g| g.1.listed) {
        let e = m.find(f.steam_id, f.gog_id, &f.title, f.folder.as_deref()).map(|(_, e)| e.clone());
        keep.insert(gid.clone(), serde_json::to_value(&e).unwrap_or(Value::Null));
        out.insert(gid.clone(), e);
    }
    let _ = crate::write_atomic(&cache_path, json!({"listAt": list_at, "games": keep}).to_string().as_bytes());
    Some(out)
}

/// A game's save here, from what's known about it and its list entry.
pub fn save_set(gid: &str, f: &Found, entry: Option<&Entry>, list_here: bool) -> Result<SaveSet, String> {
    let mut s = SaveSet { gid: gid.into(), title: f.title.clone(), steam: f.steam.clone(), cloud: f.cloud, ..Default::default() };
    for (n, p) in &f.whole { s.places.push((n.clone(), p.clone(), true)); }
    if let Some(place) = &f.place {
        for (n, p) in place.named_roots() { s.places.push((n.to_string(), p, false)); }
        let steam_data = f.steam.as_ref().map(|(st, _)| st.join("userdata"));
        if let Some(e) = entry {
            for file in locate::find_files(place, Some(e), &[]) {
                // Steam's own folder for cloud files is Steam's (it syncs it itself).
                if steam_data.as_ref().map(|d| file.starts_with(d)).unwrap_or(false) { continue; }
                if let Some((n, rel)) = place.portable(&file) { s.files.push((n.to_string(), rel)); }
            }
            if s.files.is_empty() && entry.map(|e| e.files.is_empty()).unwrap_or(true) {
                if let Some(u) = place.prefix.as_ref().and_then(|_| place.prefix_user()).filter(|u| u.is_dir()) {
                    s.places.retain(|p| p.0 != "prefix-user");
                    s.places.push(("prefix-user".into(), u, true));
                }
            }
        } else if !list_here {
            return Err("Hearth is still getting the list of where games keep their saves: this game syncs once it's here".into());
        } else if let Some(u) = place.prefix.as_ref().and_then(|_| place.prefix_user()).filter(|u| u.is_dir()) {
            // A game the list doesn't know: its Windows user folder (caches left out), as Saves follow you did.
            s.places.retain(|p| p.0 != "prefix-user");
            s.places.push(("prefix-user".into(), u, true));
        } else {
            return Err("Hearth doesn't know where this game keeps its saves".into());
        }
    }
    Ok(s)
}

// ------------------------------------------------------------------ a save's files, gathered and put back

fn mtime_ms(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The files that are this game's save here: (its name in the mirror, the file here), and the newest change (ms).
pub fn wanted(set: &SaveSet) -> (Vec<(PathBuf, PathBuf)>, u64) {
    let mut out = Vec::new();
    let mut newest = 0u64;
    for (name, root, whole) in &set.places {
        if !*whole || !root.is_dir() { continue; }
        let mut v = Vec::new();
        let _ = crate::manifest::walk(root, 0, PREFIX_SKIP, &mut v);
        for e in v.into_iter().filter(|e| e.k == "f") {
            newest = newest.max(e.m.max(0) as u64 * 1000);
            out.push((Path::new(name).join(&e.p), root.join(&e.p)));
        }
    }
    for (name, rel) in &set.files {
        let Some(root) = set.root(name) else { continue };
        let f = root.join(rel);
        if let Ok(m) = std::fs::symlink_metadata(&f) {
            if !m.is_file() { continue; }
            newest = newest.max(mtime_ms(&m));
            out.push((Path::new(name).join(rel), f));
        }
    }
    out.sort();
    out.dedup();
    (out, newest)
}

/// A file's time to the nanosecond (a save rewritten in the same second with the same size is still a change).
fn nanos(m: &std::fs::Metadata) -> u128 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0)
}

fn same_meta(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.len() == y.len() && nanos(&x) == nanos(&y),
        _ => false,
    }
}

/// A file copied with its time kept, through a temporary file and a rename (never half a file).
pub fn copy_keep(src: &Path, dst: &Path) -> Result<(), String> {
    let parent = dst.parent().ok_or("No folder")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let tmp = parent.join(format!(".{}.hearth-tmp", dst.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    std::fs::copy(src, &tmp).map_err(|e| format!("{}: {e}", src.display()))?;
    if let Ok(t) = std::fs::metadata(src).and_then(|m| m.modified()) {
        if let Ok(f) = std::fs::File::options().write(true).open(&tmp) { let _ = f.set_modified(t); }
    }
    std::fs::rename(&tmp, dst).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("{}: {e}", dst.display()) })
}

/// The mirror made the same as the save here (what's gone here goes from the mirror too; the PC that keeps the
/// saves still has it in its replaced versions).
pub fn refresh_mirror(set: &SaveSet, mirror: &Path) -> Result<usize, String> {
    let (want, _) = wanted(set);
    let keep: BTreeSet<PathBuf> = want.iter().map(|w| w.0.clone()).collect();
    std::fs::create_dir_all(mirror).map_err(|e| e.to_string())?;
    for (name, src) in &want {
        let dst = mirror.join(name);
        if !same_meta(src, &dst) { copy_keep(src, &dst)?; }
    }
    let mut have = Vec::new();
    let _ = crate::manifest::walk(mirror, 0, &[], &mut have);
    for e in have.iter().filter(|e| e.k != "d") {
        if !keep.contains(Path::new(&e.p)) { let _ = std::fs::remove_file(mirror.join(&e.p)); }
    }
    Ok(want.len())
}

fn file_hash(p: &Path, size: u64, m: u128) -> Result<String, String> {
    {
        let g = crate::lock(&HASHES);
        if let Some((s, t, h)) = g.as_ref().and_then(|h| h.get(p)) { if *s == size && *t == m { return Ok(h.clone()); } }
    }
    let mut f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = blake3::Hasher::new();
    std::io::copy(&mut f, &mut h).map_err(|e| format!("{}: {e}", p.display()))?;
    let hex = h.finalize().to_hex()[..32].to_string();
    let mut g = crate::lock(&HASHES);
    let map = g.get_or_insert_with(HashMap::new);
    if map.len() > 200_000 { map.clear(); }
    map.insert(p.to_path_buf(), (size, m, hex.clone()));
    Ok(hex)
}

/// What a save folder holds, by content (a store's cloud putting the same files back isn't a change): (digest, size,
/// files, newest change in ms). "" for an empty one.
pub fn content_digest(root: &Path) -> Result<(String, u64, usize, u64), String> {
    let mut v = Vec::new();
    if root.exists() { crate::manifest::walk(root, 0, &[], &mut v).map_err(|e| format!("Reading the save: {e}"))?; }
    let mut f: Vec<_> = v.into_iter().filter(|e| e.k == "f").collect();
    f.sort_by(|a, b| a.p.cmp(&b.p));
    let mut h = blake3::Hasher::new();
    let (mut size, mut newest) = (0u64, 0u64);
    for e in &f {
        let fh = file_hash(&root.join(&e.p), e.s, e.m.max(0) as u128 * 1_000_000_000 + e.n as u128)?;
        h.update(format!("{}\0{}\0{}\n", e.p, e.s, fh).as_bytes());
        size += e.s;
        newest = newest.max(e.m.max(0) as u64 * 1000);
    }
    let d = if f.is_empty() { String::new() } else { h.finalize().to_hex()[..32].to_string() };
    Ok((d, size, f.len(), newest))
}

fn same_content(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => {
            matches!((file_hash(a, x.len(), nanos(&x)), file_hash(b, y.len(), nanos(&y))), (Ok(p), Ok(q)) if p == q)
        }
        _ => false,
    }
}

/// The mirror's files put where this device's game looks for them. A file that's different here is backed up to
/// `backups/<when>/` first; nothing here is deleted. Returns how many files changed.
pub fn apply_mirror(set: &SaveSet, mirror: &Path, backups: &Path) -> Result<usize, String> {
    let mut have = Vec::new();
    crate::manifest::walk(mirror, 0, &[], &mut have).map_err(|e| e.to_string())?;
    let when = stamp();
    let mut n = 0;
    for e in have.iter().filter(|e| e.k == "f") {
        let rel = Path::new(&e.p);
        let mut parts = rel.components();
        let Some(place) = parts.next().map(|c| c.as_os_str().to_string_lossy().to_string()) else { continue };
        let inner = parts.as_path();
        if inner.as_os_str().is_empty() || inner.components().any(|c| !matches!(c, std::path::Component::Normal(_))) { continue; }
        let Some(root) = set.root(&place) else { continue };
        let (src, dst) = (mirror.join(rel), root.join(inner));
        if dst.exists() {
            if same_content(&src, &dst) { continue; }
            copy_keep(&dst, &backups.join(&when).join(rel))?;
        }
        copy_keep(&src, &dst)?;
        n += 1;
    }
    if n > 0 { prune(backups, KEEP_FILES); }
    Ok(n)
}

// ------------------------------------------------------------------ Steam's own cloud, and games running

/// Steam is syncing its cloud right now (its cloud log changed in the last 2 minutes).
pub fn steam_cloud_busy(steam: &Path) -> bool {
    std::fs::metadata(steam.join("logs/cloud_log.txt")).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok())
        .map(|a| a.as_millis() < CLOUD_QUIET_MS as u128).unwrap_or(false)
}

/// Steam Cloud's last word about this app was a conflict: Steam is asking which save to keep, and its answer wins.
pub fn steam_cloud_conflict(log: &str, appid: &str) -> bool {
    let tags = [format!("[AppID {appid}]"), format!("AppID {appid} "), format!("app {appid} "), format!("App {appid}:")];
    log.lines().rev().find(|l| tags.iter().any(|t| l.contains(t.as_str()))).map(|l| l.to_lowercase().contains("conflict")).unwrap_or(false)
}

fn cloud_log_tail(steam: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(steam.join("logs/cloud_log.txt")) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(256 * 1024)));
    let mut b = Vec::new();
    let _ = f.read_to_end(&mut b);
    String::from_utf8_lossy(&b).to_string()
}

/// The Steam app ids of games running now (Steam starts each through its reaper with AppId=<id>).
pub fn steam_apps_running() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(rd) = std::fs::read_dir("/proc") else { return out };
    for e in rd.flatten() {
        let n = e.file_name();
        if !n.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) { continue; }
        let Ok(c) = std::fs::read(e.path().join("cmdline")) else { continue };
        for a in c.split(|b| *b == 0) {
            if let Some(id) = a.strip_prefix(b"AppId=") {
                if !id.is_empty() && id.iter().all(u8::is_ascii_digit) { out.insert(String::from_utf8_lossy(id).to_string()); }
            }
        }
    }
    out
}

pub fn playing_now() -> bool { crate::game_running() || !steam_apps_running().is_empty() }

/// What a sweep decides for one game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plan { Nothing, Push, Pull, Adopt, Conflict }

/// From this device's memory of the game (`st`: base, digest), its save now (`local`) and the kept save (`srv`).
pub fn plan(st: &Value, local: &str, srv: &Value) -> Plan {
    let base = st["base"].as_str().unwrap_or("");
    let known = st["digest"].as_str().unwrap_or("");
    let version = srv["version"].as_str().unwrap_or("");
    let local_changed = !local.is_empty() && local != known;
    let server_changed = !version.is_empty() && version != base;
    match (local_changed, server_changed) {
        (false, false) => Plan::Nothing,
        (true, false) => Plan::Push,
        (false, true) => Plan::Pull,
        (true, true) if srv["digest"].as_str() == Some(local) => Plan::Adopt,
        (true, true) => Plan::Conflict,
    }
}

// ------------------------------------------------------------------ the service

#[derive(Debug, Clone, PartialEq)]
pub enum Hub { Me, Peer(String) }

enum Pushed { Done(String), Sent(String), Conflict(Value) }

fn set_game(dir: &Path, gid: &str, f: impl FnOnce(&mut Value)) {
    with_state(dir, |s| {
        let g = &mut s["games"][gid];
        if !g.is_object() { *g = json!({}); }
        f(g);
    });
}

fn note(dir: &Path, gid: &str, state: &str, why: &str) {
    let (st, w) = (state.to_string(), why.to_string());
    set_game(dir, gid, move |g| { g["state"] = json!(st); g["why"] = if w.is_empty() { Value::Null } else { json!(w) }; });
}

fn notify(title: String, body: String) {
    std::thread::spawn(move || { let _ = std::process::Command::new("notify-send").args(["-a", "Hearth", title.as_str(), body.as_str()]).status(); });
}

impl Node {
    fn saves_store(&self) -> PathBuf { self.st().root(&self.home).join("Saves") }
    fn mirror_of(&self, gid: &str) -> PathBuf { self.dir.join("save-mirror").join(save_key(gid)) }
    fn backups_of(&self, gid: &str) -> PathBuf { self.dir.join("save-backups").join(save_key(gid)) }
    fn holder_name(&self, id: &str) -> String { crate::lock(&self.peers).get(id).map(|p| p.name.clone()).unwrap_or_else(|| "the PC that keeps your saves".into()) }

    /// Where this device's saves are kept, or why there's nowhere (off, not picked, not paired anymore).
    pub(crate) fn saves_hub(&self) -> Result<Hub, String> {
        let c = read_cfg(&self.dir);
        if c.unreadable { return Err(UNREADABLE.into()); }
        if !c.on { return Err("Save sync is off on this device".into()); }
        match c.holder.as_str() {
            "" => Err("Pick the PC that keeps your saves".into()),
            "me" => Ok(Hub::Me),
            id if crate::lock(&self.peers).is_mine(id) => Ok(Hub::Peer(id.to_string())),
            _ => Err("The PC that kept your saves isn't one of your paired devices anymore: pick another".into()),
        }
    }

    /// The device this one's saves go to (handoff.rs asks), when it's another device.
    pub(crate) fn save_server(&self) -> Option<String> { match self.saves_hub() { Ok(Hub::Peer(id)) => Some(id), _ => None } }

    /// This PC keeps saves for `peer` (one of your devices).
    fn saves_allowed(&self, peer: &str) -> Result<PathBuf, String> {
        let c = read_cfg(&self.dir);
        if !(c.on && c.holder == "me") { return Err("That PC doesn't keep your saves (save sync is off there, or another PC keeps them)".into()); }
        if !crate::lock(&self.peers).is_mine(peer) { return Err("Saves are only kept for your own devices".into()); }
        Ok(self.saves_store())
    }

    // ---- the one-time default

    async fn saves_default(self: &Arc<Self>) {
        let mine: Vec<(String, String, String)> = crate::lock(&self.peers).mine().map(|p| (p.id.clone(), p.name.clone(), p.kind.clone())).collect();
        let now = json!(crate::now_ms());
        match start_for(&self.name(), &self.kind, &mine) {
            Start::Hold => {
                match write_cfg(&self.dir, &[("savesSync", json!(true)), ("savesHolder", json!("me")), ("defaulted", now)], Some(WHO_DEFAULT)) {
                    Ok(()) => eprintln!("hearth-link: saves: this PC keeps your devices' saves (a one-time default; Settings › Your devices › Saves)"),
                    Err(e) => eprintln!("hearth-link: saves: {e}"),
                }
            }
            Start::Off => { let _ = write_cfg(&self.dir, &[("defaulted", now)], None); }
            Start::Wait => {}
            Start::Ask(ids) => {
                for id in ids {
                    let Ok(Ok(v)) = tokio::time::timeout(Duration::from_secs(6), self.request(&id, &json!({"op": "saves.role"}))).await else { continue };
                    if v["holding"] != true { continue; }
                    self.remember_macs(&v);
                    match write_cfg(&self.dir, &[("savesSync", json!(true)), ("savesHolder", json!(id)), ("defaulted", now.clone())], Some(WHO_DEFAULT)) {
                        Ok(()) => eprintln!("hearth-link: saves: your saves sync with {} (a one-time default; Settings › Your devices › Saves)", self.holder_name(&id)),
                        Err(e) => eprintln!("hearth-link: saves: {e}"),
                    }
                    break;
                }
            }
        }
    }

    fn remember_macs(&self, v: &Value) {
        if let Some(m) = v["macs"].as_array().filter(|m| !m.is_empty()).cloned() { with_state(&self.dir, |s| s["holderMacs"] = Value::Array(m)); }
    }

    // ---- talking to the PC that keeps them

    async fn hub_list(self: &Arc<Self>, hub: &Hub) -> Result<HashMap<String, Value>, String> {
        let l: Vec<Value> = match hub {
            Hub::Me => { let root = self.saves_store(); tokio::task::spawn_blocking(move || list(&root)).await.map_err(|e| e.to_string())? }
            Hub::Peer(id) => match tokio::time::timeout(Duration::from_secs(10), self.request(id, &json!({"op": "saves.list"}))).await {
                Ok(Ok(v)) => {
                    if let Some(e) = v["error"].as_str() { return Err(e.to_string()); }
                    self.remember_macs(&v);
                    v["saves"].as_array().cloned().unwrap_or_default()
                }
                Ok(Err(e)) => return Err(e.trim_start_matches("connection: ").to_string()),
                Err(_) => return Err("it didn't answer".into()),
            },
        };
        Ok(l.into_iter().filter_map(|s| s["game"].as_str().map(|g| (g.to_string(), s.clone()))).collect())
    }

    /// Wakes the PC that keeps the saves (when there's a save to send), and waits up to about a minute and a half.
    async fn hub_wake(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let macs: Vec<String> = load_state(&self.dir)["holderMacs"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(str::to_string)).collect();
        if macs.is_empty() { return Err(format!("{} isn't answering, and this device doesn't know how to wake it yet (it learns that the next time both are on)", self.holder_name(id))); }
        crate::storage::wake(&macs);
        eprintln!("hearth-link: saves: woke {} to send saves", self.holder_name(id));
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(90) {
            tokio::time::sleep(Duration::from_secs(5)).await;
            if t.elapsed().as_secs() % 20 < 5 { crate::storage::wake(&macs); }
            if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(8), self.connect(id)).await { return Ok(()); }
        }
        Err(format!("{} didn't wake up. If it's set to wake from the network, try again in a minute", self.holder_name(id)))
    }

    /// The kept save of a game copied into `into` (a new folder).
    async fn hub_fetch(self: &Arc<Self>, hub: &Hub, gid: &str, title: &str, into: &Path) -> Result<(), String> {
        let key = save_key(gid);
        let to = into.to_path_buf();
        match hub {
            Hub::Me => {
                let from = self.saves_store().join(&key).join("current");
                tokio::task::spawn_blocking(move || { let _ = std::fs::remove_dir_all(&to); copy_tree(&from, &to) }).await.map_err(|e| e.to_string())?
            }
            Hub::Peer(id) => {
                let t2 = to.clone();
                tokio::task::spawn_blocking(move || { let _ = std::fs::remove_dir_all(&t2); std::fs::create_dir_all(&t2) }).await.map_err(|e| e.to_string())?
                    .map_err(|e| format!("Couldn't make room for the save ({e})"))?;
                let gid_job = format!("savesrv:{key}");
                crate::lock(&self.jobs).retain(|j| !(j.game_id == gid_job && matches!(j.state().as_str(), "done" | "cancelled" | "error")));
                let job = self.start_job(id, &json!({"id": gid_job, "title": format!("{title} (save)"), "store": "savesrv"}), to.clone(), false)?;
                let t = Instant::now();
                let r = loop {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    match job.state().as_str() {
                        "done" => break Ok(()),
                        "error" | "cancelled" => break Err(format!("The save didn't come over ({})", crate::lock(&job.error).clone().unwrap_or_else(|| "it stopped".into()))),
                        _ if t.elapsed() > COPY_MAX => {
                            job.cancel.store(true, Ordering::SeqCst);
                            job.stop.store(true, Ordering::SeqCst);
                            let t2 = Instant::now();
                            while job.running.load(Ordering::SeqCst) && t2.elapsed() < Duration::from_secs(15) { tokio::time::sleep(Duration::from_millis(300)).await; }
                            break Err("The save took too long to come over".into());
                        }
                        _ => {}
                    }
                };
                crate::lock(&self.jobs).retain(|j| j.id != job.id);
                if r.is_err() { let t3 = to.clone(); let _ = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(&t3)).await; }
                r
            }
        }
    }

    /// This device's save (its mirror) to the PC that keeps them, unless that one changed since `base`.
    async fn hub_push(self: &Arc<Self>, hub: &Hub, gid: &str, title: &str, base: &str, digest: &str) -> Result<Pushed, String> {
        match hub {
            Hub::Me => {
                let dir = self.saves_store().join(save_key(gid));
                let mirror = self.mirror_of(gid);
                let version = crate::hex(&crate::random_bytes::<8>());
                let pending = json!({"version": version, "from": self.me, "fromName": self.name(), "digest": digest, "title": title, "game": gid});
                let base = base.to_string();
                tokio::task::spawn_blocking(move || -> Result<Pushed, String> {
                    let cur = info(&dir);
                    if !cur.is_null() && cur["version"].as_str() != Some(base.as_str()) { return Ok(Pushed::Conflict(cur)); }
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    crate::write_atomic(&dir.join("pending.json"), pending.to_string().as_bytes())?;
                    let inc = dir.join("incoming");
                    let _ = std::fs::remove_dir_all(&inc);
                    if mirror.is_dir() { copy_tree(&mirror, &inc)?; } else { std::fs::create_dir_all(&inc).map_err(|e| e.to_string())?; }
                    let mut have = Vec::new();
                    crate::manifest::walk(&inc, 0, &[], &mut have).map_err(|e| e.to_string())?;
                    let size: u64 = have.iter().filter(|e| e.k == "f").map(|e| e.s).sum();
                    let files: Vec<Value> = have.iter().map(|e| json!({"p": e.p, "k": e.k})).collect();
                    finalize_push(&inc, &json!({"files": files, "size": size}))?;
                    Ok(Pushed::Done(pending["version"].as_str().unwrap_or("").to_string()))
                }).await.map_err(|e| e.to_string())?
            }
            Hub::Peer(id) => {
                let req = json!({"op": "saves.offer", "game": gid, "title": title, "base": base, "digest": digest});
                let v = match tokio::time::timeout(Duration::from_secs(15), self.request(id, &req)).await {
                    Ok(Ok(v)) => v,
                    Ok(Err(e)) => return Err(e.trim_start_matches("connection: ").to_string()),
                    Err(_) => return Err("it didn't answer".into()),
                };
                if let Some(e) = v["error"].as_str() { return Err(e.to_string()); }
                if v["conflict"] == true { return Ok(Pushed::Conflict(v["save"].clone())); }
                Ok(Pushed::Sent(v["version"].as_str().unwrap_or("").to_string()))
            }
        }
    }

    /// The kept save comes here: into the mirror (checked, swapped in), then into the game's own places.
    async fn pull_in(self: &Arc<Self>, hub: &Hub, set: &SaveSet, srv: &Value) -> Result<(), String> {
        let mirror = self.mirror_of(&set.gid);
        let staging = staging_of(&mirror);
        if let Some(p) = mirror.parent() { let _ = std::fs::create_dir_all(p); }
        self.hub_fetch(hub, &set.gid, &set.title, &staging).await?;
        let (m2, s2, e2, b2) = (mirror.clone(), staging.clone(), srv.clone(), self.backups_of(&set.gid).join("mirror"));
        tokio::task::spawn_blocking(move || {
            let r = verify_and_swap(&m2, &s2, &e2, &b2);
            if r.is_err() { let _ = std::fs::remove_dir_all(&s2); }
            r
        }).await.map_err(|e| e.to_string())??;
        let (set2, m3, b3) = (set.clone(), mirror.clone(), self.backups_of(&set.gid).join("files"));
        let n = tokio::task::spawn_blocking(move || apply_mirror(&set2, &m3, &b3)).await.map_err(|e| e.to_string())??;
        eprintln!("hearth-link: saves: {}: took the newer save from {} ({n} files)", set.gid, srv["fromName"].as_str().unwrap_or("the PC that keeps them"));
        Ok(())
    }

    /// One game: what's newer goes the other way; both changed: kept as they are, and you're asked.
    /// Returns "synced", "pending" (couldn't reach the PC that keeps them), "conflict", "waiting", "skip" or "error".
    async fn sync_one(self: &Arc<Self>, hub: &Hub, gid: &str, set: Result<SaveSet, String>, srv: &Value, online: bool) -> &'static str {
        let dir = self.dir.clone();
        let set = match set {
            Ok(s) => s,
            Err(why) => { note(&dir, gid, "skip", &why); return "skip"; }
        };
        let title = set.title.clone();
        set_game(&dir, gid, |g| g["title"] = json!(title));
        // At rest only: not while Steam syncs this game's cloud, not while Steam Cloud asks which save to keep, not
        // while a save is being written.
        let set2 = set.clone();
        let check = tokio::task::spawn_blocking(move || -> Result<(), String> {
            if let Some((steam, app)) = &set2.steam {
                if set2.cloud && steam_cloud_conflict(&cloud_log_tail(steam), app) {
                    return Err("Steam Cloud is asking which save to keep for this game. Answer Steam first (start the game in Steam): Hearth leaves both alone until then".into());
                }
                if set2.cloud && steam_cloud_busy(steam) { return Err("Steam is syncing this game's cloud saves: Hearth waits until it's done".into()); }
            }
            let (_, newest) = wanted(&set2);
            if crate::now_ms().saturating_sub(newest) < QUIET_MS { return Err("A save is still being written: it syncs in a moment".into()); }
            Ok(())
        }).await.unwrap_or_else(|e| Err(e.to_string()));
        if let Err(w) = check { eprintln!("hearth-link: saves: {gid}: waiting: {w}"); note(&dir, gid, "waiting", &w); return "waiting"; }
        let (set3, mirror) = (set.clone(), self.mirror_of(gid));
        let m2 = mirror.clone();
        let fp = tokio::task::spawn_blocking(move || { refresh_mirror(&set3, &m2)?; content_digest(&m2) }).await.unwrap_or_else(|e| Err(e.to_string()));
        let (d, size, files, newest) = match fp {
            Ok(x) => x,
            Err(e) => { eprintln!("hearth-link: saves: {gid}: {e}"); note(&dir, gid, "error", &format!("Couldn't read this game's save here: {e}")); return "error"; }
        };
        // A push the PC that keeps them has finished: that's the base now.
        let st = {
            let srv_v = srv["version"].as_str().unwrap_or("").to_string();
            let mut out = Value::Null;
            set_game(&dir, gid, |g| {
                if let Some(v) = g["pushing"]["version"].as_str().map(str::to_string) {
                    if v == srv_v { g["base"] = json!(v); g["digest"] = g["pushing"]["digest"].clone(); g["pushing"] = Value::Null; }
                    else if crate::now_ms().saturating_sub(g["pushing"]["at"].as_u64().unwrap_or(0)) > 20 * 60_000 { g["pushing"] = Value::Null; }
                }
                out = g.clone();
            });
            out
        };
        if !st["pushing"].is_null() { note(&dir, gid, "sending", ""); return "synced"; }
        if !online {
            // Nothing is known about the kept save: only what changed here waits to be sent.
            if !d.is_empty() && st["digest"].as_str() != Some(d.as_str()) && !st["conflict"].is_object() {
                note(&dir, gid, "pending", "");
                return "pending";
            }
            return "synced";
        }
        let p = plan(&st, &d, srv);
        if p != Plan::Nothing { eprintln!("hearth-link: saves: {gid}: {p:?}"); }
        let local = json!({"at": newest, "size": size, "files": files});
        let conflict = |dir: &Path, srv: &Value| {
            let (srv, local, gid2) = (srv.clone(), local.clone(), gid.to_string());
            let mut fresh = false;
            set_game(dir, &gid2, |g| {
                fresh = g["conflict"]["server"]["version"] != srv["version"];
                g["conflict"] = json!({"server": srv, "local": local, "at": crate::now_ms()});
                g["state"] = json!("conflict");
                g["why"] = Value::Null;
            });
            fresh
        };
        match p {
            Plan::Nothing => {
                if st["conflict"].is_object() && st["conflict"]["server"]["version"] == srv["version"] { return "conflict"; }
                set_game(&dir, gid, |g| { g["conflict"] = Value::Null; g["state"] = json!("synced"); g["why"] = Value::Null; if g["at"].is_null() { g["at"] = json!(crate::now_ms()); } });
                "synced"
            }
            Plan::Adopt => {
                let (v, d2) = (srv["version"].clone(), d.clone());
                set_game(&dir, gid, |g| { g["base"] = v; g["digest"] = json!(d2); g["conflict"] = Value::Null; g["state"] = json!("synced"); g["why"] = Value::Null; g["at"] = json!(crate::now_ms()); });
                "synced"
            }
            Plan::Conflict => {
                if conflict(&dir, srv) {
                    let from = srv["fromName"].as_str().unwrap_or("another device").to_string();
                    eprintln!("hearth-link: saves: {gid} changed here and on {from}: both kept, asking which to keep");
                    notify(format!("{}: two different saves", set.title), format!("It changed here and on {from}. Both are kept: pick one in Settings › Your devices › Saves."));
                }
                "conflict"
            }
            Plan::Pull => match self.pull_in(hub, &set, srv).await {
                Ok(()) => {
                    let m3 = mirror.clone();
                    let d2 = tokio::task::spawn_blocking(move || content_digest(&m3)).await.ok().and_then(|r| r.ok()).map(|x| x.0).unwrap_or_default();
                    let (v, from) = (srv["version"].clone(), srv["fromName"].clone());
                    set_game(&dir, gid, |g| { g["base"] = v; g["digest"] = json!(d2); g["conflict"] = Value::Null; g["state"] = json!("synced"); g["why"] = Value::Null; g["at"] = json!(crate::now_ms()); g["from"] = from; });
                    "synced"
                }
                Err(e) => { note(&dir, gid, "error", &format!("The newer save didn't come over: {e}. The one here is untouched")); "error" }
            },
            Plan::Push => {
                let base = st["base"].as_str().unwrap_or("").to_string();
                match self.hub_push(hub, gid, &set.title, &base, &d).await {
                    Ok(Pushed::Done(v)) => {
                        let d2 = d.clone();
                        set_game(&dir, gid, |g| { g["base"] = json!(v); g["digest"] = json!(d2); g["state"] = json!("synced"); g["why"] = Value::Null; g["at"] = json!(crate::now_ms()); g["from"] = Value::Null; });
                        "synced"
                    }
                    Ok(Pushed::Sent(v)) => {
                        let d2 = d.clone();
                        set_game(&dir, gid, |g| { g["pushing"] = json!({"version": v, "digest": d2, "at": crate::now_ms()}); g["state"] = json!("sending"); g["why"] = Value::Null; });
                        eprintln!("hearth-link: saves: {gid}: sending the save");
                        "synced"
                    }
                    Ok(Pushed::Conflict(cur)) => {
                        if conflict(&dir, &cur) {
                            notify(format!("{}: two different saves", set.title), "It changed here and on another device. Both are kept: pick one in Settings › Your devices › Saves.".into());
                        }
                        "conflict"
                    }
                    Err(e) => { eprintln!("hearth-link: saves: {gid}: not sent: {e}"); note(&dir, gid, "pending", &format!("Not sent yet: {e}")); "pending" }
                }
            }
        }
    }

    /// Every game, once: the background sync. Returns what happened, for the status page.
    pub async fn saves_sweep(self: &Arc<Self>, why: &str) -> Value {
        if BUSY.swap(true, Ordering::SeqCst) { return json!({"busy": true}); }
        SAVE_START.notify_waiters();
        let r = self.sweep_inner(why).await;
        BUSY.store(false, Ordering::SeqCst);
        if r["playing"] == true { eprintln!("hearth-link: saves: a game is running: syncing later"); }
        *crate::lock(&LAST) = Some(r.clone());
        r
    }

    async fn sweep_inner(self: &Arc<Self>, why: &str) -> Value {
        let now = crate::now_ms();
        let mut c = read_cfg(&self.dir);
        if c.unreadable { return json!({"at": now, "error": UNREADABLE}); }
        if !c.defaulted { self.saves_default().await; c = read_cfg(&self.dir); }
        if !c.on { return json!({"at": now, "off": true}); }
        let hub = match self.saves_hub() { Ok(h) => h, Err(e) => return json!({"at": now, "error": e}) };
        let hub_name = match &hub { Hub::Me => self.name(), Hub::Peer(id) => self.holder_name(id) };
        if tokio::task::spawn_blocking(playing_now).await.unwrap_or(true) { return json!({"at": now, "playing": true, "hubName": hub_name}); }
        let mut listed = self.hub_list(&hub).await;
        let home = self.home.clone();
        let dir = self.dir.clone();
        let known: Vec<String> = load_state(&self.dir)["games"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        let theirs: Vec<String> = listed.as_ref().map(|l| l.keys().cloned().collect()).unwrap_or_default();
        // Which games, and where their saves are (file work: off the async threads).
        let sets: Vec<(String, Result<SaveSet, String>)> = tokio::task::spawn_blocking(move || {
            let mut ids: BTreeSet<String> = local_games(&home).into_iter().collect();
            ids.extend(known);
            ids.extend(theirs);
            let found: Vec<(String, Result<Found, String>)> = ids.into_iter().map(|g| { let f = find_game(&home, &g); (g, f) }).collect();
            let ok: Vec<(String, Found)> = found.iter().filter_map(|(g, f)| f.as_ref().ok().map(|f| (g.clone(), f.clone()))).collect();
            let entries = entries_for(&dir, &ok);
            found.into_iter().map(|(g, f)| {
                let s = f.and_then(|f| {
                    let e = entries.as_ref().and_then(|m| m.get(&g).cloned().flatten());
                    save_set(&g, &f, e.as_ref(), entries.is_some())
                });
                (g, s)
            }).collect()
        }).await.unwrap_or_default();
        let mut pending: Vec<(String, Result<SaveSet, String>)> = Vec::new();
        let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
        for (gid, set) in sets {
            if tokio::task::spawn_blocking(playing_now).await.unwrap_or(true) { break; }
            let srv = listed.as_ref().ok().and_then(|l| l.get(&gid)).cloned().unwrap_or(Value::Null);
            let keep = set.clone();
            let o = self.sync_one(&hub, &gid, set, &srv, listed.is_ok()).await;
            if o == "pending" { pending.push((gid, keep)); }
            *counts.entry(o).or_default() += 1;
        }
        // Saves to send and the PC that keeps them asleep: woken, then sent.
        let mut woke_err = None;
        if let (Hub::Peer(id), false) = (&hub, pending.is_empty()) {
            if listed.is_err() {
                match self.hub_wake(id).await {
                    Ok(()) => { listed = self.hub_list(&hub).await; }
                    Err(e) => woke_err = Some(e),
                }
            }
            if listed.is_ok() {
                for (gid, set) in pending {
                    let srv = listed.as_ref().ok().and_then(|l| l.get(&gid)).cloned().unwrap_or(Value::Null);
                    let o = self.sync_one(&hub, &gid, set, &srv, true).await;
                    *counts.entry("pending").or_default() -= 1;
                    *counts.entry(o).or_default() += 1;
                }
            }
        }
        let online = listed.is_ok();
        let error = listed.err().map(|e| woke_err.unwrap_or_else(|| format!("Can't reach {hub_name}: {e}. It may be asleep or off: Hearth wakes it when there's a save to send")));
        let out = json!({"at": now, "why": why, "online": online, "error": error, "hubName": hub_name, "counts": counts});
        self.saves_report(&hub, &out).await;
        out
    }

    /// What this device tells the PC that keeps the saves about itself (its row on every device's Saves page).
    async fn saves_report(self: &Arc<Self>, hub: &Hub, last: &Value) {
        let games = load_state(&self.dir)["games"].clone();
        let count = |s: &str| games.as_object().map(|o| o.values().filter(|g| g["state"] == s).count()).unwrap_or(0);
        let me = json!({"op": "saves.report", "name": self.name(), "at": last["at"], "online": last["online"], "error": last["error"],
                        "synced": count("synced"), "pending": count("pending") + count("sending"), "conflicts": count("conflict"), "waiting": count("waiting"), "errors": count("error")});
        match hub {
            Hub::Me => { let me2 = me.clone(); let id = self.me.clone(); self.record_device(&id, &me2); }
            Hub::Peer(id) => { if last["online"] == true { let _ = tokio::time::timeout(Duration::from_secs(10), self.request(id, &me)).await; } }
        }
    }

    fn record_device(&self, id: &str, r: &Value) {
        let p = self.dir.join("saves-devices.json");
        let mut v = r.clone();
        if let Some(o) = v.as_object_mut() { o.remove("op"); }
        v["seen"] = json!(crate::now_ms());
        let _ = sf::update_json(&p, |m| { m.insert(id.to_string(), v); });
    }

    /// Every device that syncs here, as it last said (and this PC itself).
    fn devices_here(&self) -> Vec<Value> {
        let m = read_json_file(&self.dir.join("saves-devices.json"));
        let peers = crate::lock(&self.peers);
        let mut out: Vec<Value> = m.as_object().into_iter().flatten().filter_map(|(id, v)| {
            let me = id == &self.me;
            if !me && !peers.is_mine(id) { return None; }
            let mut v = v.clone();
            v["id"] = json!(id);
            v["me"] = json!(me);
            if !me { if let Some(p) = peers.get(id) { v["name"] = json!(p.name); v["lastSeen"] = json!(p.last_seen); } }
            Some(v)
        }).collect();
        out.sort_by_key(|v| (v["me"] != true, v["name"].as_str().unwrap_or("").to_lowercase()));
        out
    }

    // ---- requests from your other devices

    pub async fn saves_answer(self: Arc<Self>, peer: &str, op: &str, req: &Value) -> Result<Value, String> {
        match op {
            "saves.role" => {
                let c = read_cfg(&self.dir);
                Ok(json!({"holding": c.on && c.holder == "me", "name": self.name(), "macs": crate::storage::nics().into_iter().map(|n| n.1).collect::<Vec<_>>()}))
            }
            "saves.list" => {
                let root = self.saves_allowed(peer)?;
                let l = tokio::task::spawn_blocking(move || list(&root)).await.map_err(|e| e.to_string())?;
                Ok(json!({"saves": l, "macs": crate::storage::nics().into_iter().map(|n| n.1).collect::<Vec<_>>()}))
            }
            "saves.report" => { self.saves_allowed(peer)?; self.record_device(peer, req); Ok(json!({"ok": true})) }
            "saves.devices" => { self.saves_allowed(peer)?; Ok(json!({"devices": self.devices_here()})) }
            "saves.info" | "saves.offer" => {
                let root = self.saves_allowed(peer)?;
                let game = req["game"].as_str().unwrap_or("").to_string();
                let key = save_key(&game);
                if !crate::storage::key_ok(&key) || !game.contains(':') { return Err("No game".into()); }
                let dir = root.join(&key);
                let cur = info(&dir);
                if op == "saves.info" { return Ok(json!({"save": cur})); }
                let base = req["base"].as_str().unwrap_or("");
                if !cur.is_null() && cur["version"].as_str() != Some(base) && req["force"] != true {
                    return Ok(json!({"conflict": true, "save": cur}));
                }
                let gid = format!("savedev:{game}");
                if crate::lock(&self.jobs).iter().any(|j| j.peer == peer && j.game_id == gid && !matches!(j.state().as_str(), "done" | "cancelled" | "error")) {
                    let p = read_json_file(&dir.join("pending.json"));
                    return Ok(json!({"accepted": true, "already": true, "version": p["version"]}));
                }
                crate::lock(&self.jobs).retain(|j| !(j.peer == peer && j.game_id == gid && j.state() == "error"));
                let version = crate::hex(&crate::random_bytes::<8>());
                let from_name = self.holder_name(peer);
                let title: String = req["title"].as_str().unwrap_or("Game").chars().filter(|c| !c.is_control()).take(80).collect();
                let pending = json!({"version": version, "from": peer, "fromName": from_name, "digest": req["digest"], "title": title, "game": game});
                let d2 = dir.clone();
                let place = tokio::task::spawn_blocking(move || crate::saves::prepare_push(&d2, &pending)).await.map_err(|e| e.to_string())??;
                self.start_job(peer, &json!({"id": gid, "title": format!("{title} (save from {from_name})"), "store": "savedev"}), place, false)?;
                eprintln!("hearth-link: saves: taking {title}'s save from {from_name}");
                Ok(json!({"accepted": true, "version": version}))
            }
            "saves.done" => {
                // From the PC that keeps the saves: a save of ours is in.
                if self.saves_hub().ok() != Some(Hub::Peer(peer.to_string())) { return Err("This device doesn't keep its saves there".into()); }
                let gid = req["game"].as_str().unwrap_or("").to_string();
                let version = req["version"].as_str().unwrap_or("").to_string();
                set_game(&self.dir, &gid, |g| {
                    if g["pushing"]["version"].as_str() == Some(version.as_str()) {
                        g["base"] = json!(version); g["digest"] = g["pushing"]["digest"].clone(); g["pushing"] = Value::Null;
                        g["at"] = json!(crate::now_ms()); g["state"] = json!("synced"); g["why"] = Value::Null;
                    }
                });
                Ok(json!({"ok": true}))
            }
            _ => Err(format!("Unknown request: {op}")),
        }
    }

    /// For a copy another device asks for: this device's save of a game (savedev:<game>, only to the PC that keeps
    /// them), or a kept save (savesrv:<key>, only to your own devices).
    pub(crate) fn saves_find(&self, peer: &str, id: &str) -> Result<crate::games::LocalGame, String> {
        use crate::games::{LocalGame, Root};
        if let Some(gid) = id.strip_prefix("savedev:") {
            if self.saves_hub().ok() != Some(Hub::Peer(peer.to_string())) { return Err("This device doesn't keep its saves there".into()); }
            let m = self.mirror_of(gid);
            if !m.is_dir() { return Err("That game's save isn't here".into()); }
            return Ok(LocalGame { id: id.to_string(), title: "Save".into(), store: "savedev", size: 0, roots: vec![Root { kind: "install", path: m, skip: vec![] }], meta: json!({}) });
        }
        if let Some(key) = id.strip_prefix("savesrv:") {
            let root = self.saves_allowed(peer)?;
            if !crate::storage::key_ok(key) { return Err("No game".into()); }
            let dir = root.join(key);
            if info(&dir).is_null() { return Err("No save for that game there".into()); }
            return Ok(LocalGame { id: id.to_string(), title: "Save".into(), store: "savesrv", size: 0, roots: vec![Root { kind: "install", path: dir.join("current"), skip: vec![] }], meta: json!({}) });
        }
        Err("Not a save".into())
    }

    /// A copy of a save finished: the device that sent it is told (so it knows the kept save is its own now).
    pub async fn saves_job_done(self: &Arc<Self>, job: &crate::xfer::Job) {
        if job.store == "savedev" {
            let p = read_json_file(&job.place.parent().map(|d| d.join("save.json")).unwrap_or_default());
            let req = json!({"op": "saves.done", "game": p["game"], "version": p["version"]});
            if let Err(e) = tokio::time::timeout(Duration::from_secs(15), self.request(&job.peer, &req)).await.unwrap_or(Err("no answer".into())) {
                eprintln!("hearth-link: saves: telling the device its save is in: {e}");
            }
        }
        crate::lock(&self.jobs).retain(|j| j.id != job.id);
    }

    /// After a game closes (Hearth's own starts say so; Steam's are watched): a sweep soon.
    pub async fn saves_after(self: &Arc<Self>, gid: &str) -> Result<Value, String> {
        let g = gid.to_string();
        if g.contains(':') { set_game(&self.dir, &g, |x| x["exited"] = json!(crate::now_ms())); }
        KICK.store(true, Ordering::SeqCst);
        Ok(json!({"queued": true, "pushed": false}))
    }

    /// Waits for a running sweep (up to a minute), then holds the saves for a choice.
    async fn hold_saves(&self) -> Result<(), String> {
        let t = Instant::now();
        while BUSY.swap(true, Ordering::SeqCst) {
            if t.elapsed() > Duration::from_secs(60) { return Err("Hearth is still syncing saves: try again in a minute".into()); }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(())
    }

    /// Your pick for two different saves of a game: "local" (this device's), "server" (the other one) or "both" (the
    /// other one copied into Saved Games › Hearth save copies, this device's kept and sent).
    async fn saves_resolve(self: &Arc<Self>, gid: &str, keep: &str) -> Result<Value, String> {
        let hub = self.saves_hub()?;
        let st = load_state(&self.dir)["games"][gid].clone();
        let srv = st["conflict"]["server"].clone();
        if !st["conflict"].is_object() { return Err("There's nothing to pick for that game anymore".into()); }
        let home = self.home.clone();
        let dir = self.dir.clone();
        let g2 = gid.to_string();
        let set = tokio::task::spawn_blocking(move || {
            let f = find_game(&home, &g2)?;
            let ok = vec![(g2.clone(), f.clone())];
            let entries = entries_for(&dir, &ok);
            let e = entries.as_ref().and_then(|m| m.get(&g2).cloned().flatten());
            save_set(&g2, &f, e.as_ref(), entries.is_some())
        }).await.map_err(|e| e.to_string())??;
        if tokio::task::spawn_blocking(playing_now).await.unwrap_or(true) { return Err("A game is running: pick again once it's closed".into()); }
        self.hold_saves().await?;
        SAVE_START.notify_waiters();
        let r = self.resolve_held(&hub, gid, keep, &set, &srv).await;
        BUSY.store(false, Ordering::SeqCst);
        r
    }

    async fn resolve_held(self: &Arc<Self>, hub: &Hub, gid: &str, keep: &str, set: &SaveSet, srv: &Value) -> Result<Value, String> {
        let (hub, set, srv) = (hub.clone(), set.clone(), srv.clone());
            match keep {
                "server" => {
                    // The other one comes here (this device's files are backed up first).
                    let list = self.hub_list(&hub).await.map_err(|e| format!("Can't reach the PC that keeps your saves: {e}"))?;
                    let now_srv = list.get(gid).cloned().unwrap_or(srv.clone());
                    self.pull_in(&hub, &set, &now_srv).await?;
                    let m = self.mirror_of(gid);
                    let d = tokio::task::spawn_blocking(move || content_digest(&m)).await.map_err(|e| e.to_string())??.0;
                    let v = now_srv["version"].clone();
                    set_game(&self.dir, gid, |g| { g["base"] = v; g["digest"] = json!(d); g["conflict"] = Value::Null; g["state"] = json!("synced"); g["at"] = json!(crate::now_ms()); });
                    Ok(json!({"kept": "server"}))
                }
                "local" | "both" => {
                    if keep == "both" {
                        let title: String = set.title.chars().map(|c| if c == '/' { '-' } else { c }).collect();
                        let from: String = srv["fromName"].as_str().unwrap_or("other device").chars().map(|c| if c == '/' { '-' } else { c }).collect();
                        let dest = self.home.join("Saved Games/Hearth save copies").join(title.trim()).join(format!("{} from {from}", stamp()));
                        self.hub_fetch(&hub, gid, &set.title, &dest).await?;
                        eprintln!("hearth-link: saves: {gid}: the other save is kept in {}", dest.display());
                    }
                    // This device's save wins: the other one counts as seen, so it's replaced on the PC that keeps
                    // them (which keeps it among its replaced versions).
                    let v = srv["version"].clone();
                    set_game(&self.dir, gid, |g| { g["base"] = v; g["conflict"] = Value::Null; g["digest"] = Value::Null; g["state"] = json!("pending"); });
                    let list = self.hub_list(&hub).await.unwrap_or_default();
                    let now_srv = list.get(gid).cloned().unwrap_or(Value::Null);
                    let o = self.sync_one(&hub, gid, Ok(set.clone()), &now_srv, true).await;
                    Ok(json!({"kept": keep, "state": o}))
                }
                _ => Err("Pick this device's save, the other one, or both".to_string()),
            }
    }

    /// The Saves page: this device's switch, the PC that keeps them (asked now), every game and every device.
    async fn saves_status(self: &Arc<Self>) -> Value {
        let c = read_cfg(&self.dir);
        let st = load_state(&self.dir);
        let mut games: Vec<Value> = st["games"].as_object().into_iter().flatten()
            .filter(|(_, g)| !g["state"].is_null() && g["state"] != "skip")
            .map(|(id, g)| json!({"id": id, "title": g["title"], "state": g["state"], "why": g["why"], "at": g["at"], "from": g["from"], "conflict": g["conflict"],
                                  "pending": g["state"] == "pending" || g["state"] == "sending"}))
            .collect();
        games.sort_by_key(|g| (match g["state"].as_str() { Some("conflict") => 0, Some("error") => 1, Some("pending") | Some("sending") => 2, Some("waiting") => 3, _ => 4 }, g["title"].as_str().unwrap_or("").to_lowercase()));
        let elsewhere = st["games"].as_object().map(|o| o.values().filter(|g| g["state"] == "skip").count()).unwrap_or(0);
        let mine: Vec<Value> = crate::lock(&self.peers).mine().filter(|p| p.kind == "desktop").map(|p| json!({"id": p.id, "name": p.name})).collect();
        let mut candidates = mine;
        if self.kind == "desktop" { candidates.insert(0, json!({"id": "me", "name": format!("This PC ({})", self.name())})); }
        let hub = self.saves_hub();
        let (holder, devices, live_err) = match &hub {
            Ok(Hub::Me) => (json!({"id": "me", "name": self.name(), "me": true, "online": true}), json!(self.devices_here()), Value::Null),
            Ok(Hub::Peer(id)) => match tokio::time::timeout(Duration::from_secs(5), self.request(id, &json!({"op": "saves.devices"}))).await {
                Ok(Ok(v)) if v["error"].is_null() => (json!({"id": id, "name": self.holder_name(id), "me": false, "online": true}), v["devices"].clone(), Value::Null),
                Ok(Ok(v)) => (json!({"id": id, "name": self.holder_name(id), "me": false, "online": true}), Value::Null, v["error"].clone()),
                Ok(Err(e)) => (json!({"id": id, "name": self.holder_name(id), "me": false, "online": false}), Value::Null, json!(format!("{} isn't answering ({}). It may be asleep or off: Hearth wakes it when there's a save to send", self.holder_name(id), e.trim_start_matches("connection: ")))),
                Err(_) => (json!({"id": id, "name": self.holder_name(id), "me": false, "online": false}), Value::Null, json!(format!("{} isn't answering. It may be asleep or off: Hearth wakes it when there's a save to send", self.holder_name(id)))),
            },
            Err(_) => (Value::Null, Value::Null, Value::Null),
        };
        let last = crate::lock(&LAST).clone().unwrap_or(Value::Null);
        json!({
            "on": c.on, "readable": !c.unreadable, "defaulted": c.defaulted, "holderId": c.holder,
            "looking": !c.defaulted && self.kind != "desktop",
            "problem": hub.err(), "holder": holder, "devices": devices, "liveError": live_err,
            "games": games, "elsewhere": elsewhere, "candidates": candidates,
            "last": last, "syncing": BUSY.load(Ordering::SeqCst),
            // Saves follow you's names (the archived Game Mode's page reads these).
            "follow": c.on, "server": self.save_server(),
        })
    }

    /// The UI's storage.saves.* commands.
    pub async fn saves_command(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value, String> {
        let gid = || a["game"].as_str().filter(|g| g.contains(':') && g.len() < 200).map(str::to_string).ok_or("Missing 'game'".to_string());
        match cmd {
            "storage.saves.status" => Ok(self.saves_status().await),
            "storage.saves.set" => {
                let mut ch: Vec<(&str, Value)> = Vec::new();
                if let Some(on) = a["on"].as_bool() { ch.push(("savesSync", json!(on))); }
                if let Some(h) = a["holder"].as_str() {
                    if h != "me" && !crate::lock(&self.peers).is_mine(h) { return Err("That isn't one of your paired devices".into()); }
                    if h == "me" && self.kind != "desktop" { return Err("Only a desktop PC keeps your saves".into()); }
                    ch.push(("savesHolder", json!(h)));
                }
                if ch.is_empty() { return Err("Nothing to change".into()); }
                if !read_cfg(&self.dir).defaulted { ch.push(("defaulted", json!(crate::now_ms()))); }
                write_cfg(&self.dir, &ch, Some("you"))?;
                KICK.store(true, Ordering::SeqCst);
                Ok(self.saves_status().await)
            }
            "storage.saves.now" => {
                // A sweep already running may have looked at a game before its newest save: this one waits for it and
                // then goes through every game again (Sync now always sees what's there now).
                let t = Instant::now();
                loop {
                    if self.saves_sweep("you").await["busy"] != true { break; }
                    while BUSY.load(Ordering::SeqCst) && t.elapsed() < Duration::from_secs(240) { tokio::time::sleep(Duration::from_millis(500)).await; }
                    if t.elapsed() >= Duration::from_secs(240) { return Err("Hearth is still busy syncing saves: try again in a minute".into()); }
                }
                Ok(self.saves_status().await)
            }
            "storage.saves.resolve" => {
                let keep = match a["keep"].as_str().unwrap_or("") { "local" => "local", "server" => "server", "both" => "both", _ => return Err("Pick this device's save, the other one, or both".into()) };
                self.saves_resolve(&gid()?, keep).await?;
                Ok(self.saves_status().await)
            }
            "storage.saves.after" => self.saves_after(&gid()?).await,
            // The archived Game Mode asked before each game: the background sync has done it; a conflict is said.
            "storage.saves.before" => {
                let g = load_state(&self.dir)["games"][&gid()?].clone();
                Ok(if g["conflict"].is_object() { json!({"action": "conflict", "serverName": g["conflict"]["server"]["fromName"], "save": g["conflict"]["server"], "local": g["conflict"]["local"]}) } else { json!({"action": "none"}) })
            }
            "storage.saves.pull" => { self.saves_resolve(&gid()?, "server").await?; Ok(json!({"pulled": true})) }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    }

    /// The background: every 30 s it looks whether a game is running (Steam's or Hearth's); after one closes, at
    /// sign-in, after the PC slept, and every 15 minutes it syncs, never while a game runs.
    pub async fn saves_loop(self: Arc<Self>) {
        let mut theater_at = None;
        tokio::time::sleep(Duration::from_secs(15)).await;
        let mut last = 0u64;
        let mut wall = crate::now_ms();
        let mut was: BTreeSet<String> = BTreeSet::new();
        let mut first = true;
        loop {
            let now = crate::now_ms();
            let woke = now.saturating_sub(wall) > 3 * 60_000;
            wall = now;
            let running = tokio::task::spawn_blocking(steam_apps_running).await.unwrap_or_default();
            let ended: Vec<String> = was.difference(&running).cloned().collect();
            if !ended.is_empty() {
                let dir = self.dir.clone();
                with_state(&dir, |s| for app in &ended { let g = &mut s["games"][format!("steam:{app}")]; if !g.is_object() { *g = json!({}); } g["exited"] = json!(now); });
            }
            was = running.clone();
            let playing = !running.is_empty() || crate::game_running();
            let kicked = KICK.load(Ordering::SeqCst);
            // After a game: once its store's own cloud had time to finish (QUIET_MS).
            let exited = load_state(&self.dir)["games"].as_object().map(|o| o.values().filter_map(|g| g["exited"].as_u64()).max().unwrap_or(0)).unwrap_or(0);
            let after_game = exited > 0 && now.saturating_sub(exited) >= QUIET_MS;
            if !playing && (first || woke || kicked || after_game || now.saturating_sub(last) >= EVERY_MS) {
                let why = if first { "sign-in" } else if woke { "wake" } else if after_game || kicked { "game closed" } else { "every 15 minutes" };
                first = false;
                last = now;
                KICK.store(false, Ordering::SeqCst);
                let r = self.saves_sweep(why).await;
                if r["busy"] != true && exited > 0 {
                    with_state(&self.dir, |s| if let Some(o) = s["games"].as_object_mut() { for g in o.values_mut() { if g["exited"].as_u64().map(|t| t <= exited).unwrap_or(false) { g["exited"] = Value::Null; } } });
                }
                if let Some(e) = r["error"].as_str() { eprintln!("hearth-link: saves: {e}"); }
            }
            if woke || theater_at.is_none_or(|t: std::time::Instant| t.elapsed().as_millis() >= EVERY_MS as u128) {
                theater_at = Some(std::time::Instant::now());
                let node = self.clone();
                tokio::spawn(async move { let _ = node.theater_pass().await; });
            }
            tokio::time::sleep(TICK).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine(v: &[(&str, &str)]) -> Vec<(String, String, String)> { v.iter().enumerate().map(|(i, (n, k))| (format!("id{i}"), n.to_string(), k.to_string())).collect() }

    #[test]
    fn the_main_desktop_keeps_them_and_a_parents_pc_stays_out() {
        // The owner's devices (Dec 12, 2026), as his laptop lists them.
        let all = [("chris-hearth", "desktop"), ("chris-hearth-laptop", "laptop"), ("dad-hearth", "desktop"), ("chris-hearth-legiongo", "tablet"), ("Hearth", "tv"), ("Hearth", "truck")];
        let others = |me: &str| mine(&all.iter().filter(|d| d.0 != me).cloned().collect::<Vec<_>>());
        assert_eq!(start_for("chris-hearth", "desktop", &others("chris-hearth")), Start::Hold);
        assert_eq!(start_for("dad-hearth", "desktop", &others("dad-hearth")), Start::Off, "dad's PC stays out");
        let laptop = others("chris-hearth-laptop");
        let Start::Ask(ids) = start_for("chris-hearth-laptop", "laptop", &laptop) else { panic!() };
        assert_eq!(laptop.iter().find(|p| p.0 == ids[0]).unwrap().1, "chris-hearth", "its own desktop is asked first");
        assert_eq!(ids.len(), 2, "both desktops can be asked: only the one that keeps saves says yes");
        // A handheld named differently still asks the desktops (the one keeping saves answers yes).
        assert!(matches!(start_for("rog-ally", "handheld", &others("x")), Start::Ask(v) if v.len() == 2));
        assert_eq!(start_for("deck", "handheld", &mine(&[("tv", "tv")])), Start::Wait);
        assert_eq!(start_for("Hearth", "tv", &others("x")), Start::Off);
        assert!(heads("chris-hearth", "chris-hearth-legiongo") && !heads("chris-hearth", "chris-hearth") && !heads("chris", "christmas-pc"));
    }

    #[test]
    fn a_one_time_default_and_undo_leave_it_off() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_STATE_HOME", d.path().join("state"));
        write_cfg(d.path(), &[("savesSync", json!(true)), ("savesHolder", json!("me")), ("defaulted", json!(1))], Some(WHO_DEFAULT)).unwrap();
        let c = read_cfg(d.path());
        assert!(c.on && c.holder == "me" && c.defaulted);
        let h: Value = serde_json::from_slice(&std::fs::read(history_path()).unwrap()).unwrap();
        let ch = &h["changes"][0];
        assert_eq!((ch["key"].as_str(), ch["to"].as_bool(), ch["who"].as_str()), (Some("savesSync"), Some(true), Some(WHO_DEFAULT)));
        assert!(ch["from"].is_null());
        // Undo (hearth_settings_io history_undo) takes the key away: off, and still marked decided.
        write_cfg(d.path(), &[("savesSync", Value::Null)], None).unwrap();
        let c = read_cfg(d.path());
        assert!(!c.on && c.defaulted);
        // A file that can't be read is never written over.
        std::fs::write(cfg_path(d.path()), b"{not json").unwrap();
        let _ = std::fs::remove_file(sf::bak_path(&cfg_path(d.path())));
        assert!(read_cfg(d.path()).unreadable);
        assert!(write_cfg(d.path(), &[("savesSync", json!(true))], None).is_err());
        assert_eq!(std::fs::read(cfg_path(d.path())).unwrap(), b"{not json");
    }

    #[test]
    fn plans_never_overwrite_both() {
        let srv = json!({"version": "v2", "digest": "s"});
        assert_eq!(plan(&json!({}), "", &srv), Plan::Pull, "nothing here: the kept one comes");
        assert_eq!(plan(&json!({}), "l", &srv), Plan::Conflict, "both have a different save: asked");
        assert_eq!(plan(&json!({}), "s", &srv), Plan::Adopt, "the same save on both (by content)");
        assert_eq!(plan(&json!({"base": "v1", "digest": "l"}), "l", &srv), Plan::Pull);
        assert_eq!(plan(&json!({"base": "v2", "digest": "l"}), "l2", &srv), Plan::Push);
        assert_eq!(plan(&json!({"base": "v1", "digest": "l"}), "l2", &srv), Plan::Conflict);
        assert_eq!(plan(&json!({}), "l", &Value::Null), Plan::Push, "the first save goes to the PC that keeps them");
        assert_eq!(plan(&json!({"base": "v2", "digest": "l"}), "l", &srv), Plan::Nothing);
    }

    #[test]
    fn steam_clouds_question_wins() {
        let log = "[2026-12-12 10:00:00] [AppID 620] Upload complete\n[2026-12-12 10:05:00] [AppID 620] Conflict detected: local and remote both changed\n[2026-12-12 10:06:00] [AppID 400] Download complete\n";
        assert!(steam_cloud_conflict(log, "620"));
        assert!(!steam_cloud_conflict(log, "400"));
        assert!(!steam_cloud_conflict(&format!("{log}[2026-12-12 10:09:00] [AppID 620] Upload complete\n"), "620"), "answered: synced again");
    }

    #[test]
    fn a_mirror_round_trip_backs_up_and_never_deletes() {
        let d = tempfile::tempdir().unwrap();
        let live = d.path().join("live");
        std::fs::create_dir_all(live.join("AppData/Roaming/Game")).unwrap();
        std::fs::create_dir_all(live.join("Temp")).unwrap();
        std::fs::write(live.join("AppData/Roaming/Game/save1"), b"mine").unwrap();
        std::fs::write(live.join("Temp/cache"), b"c").unwrap();
        let set = SaveSet { gid: "steam:1".into(), title: "G".into(), places: vec![("prefix-user".into(), live.clone(), true)], ..Default::default() };
        let mirror = d.path().join("mirror");
        assert_eq!(refresh_mirror(&set, &mirror).unwrap(), 1, "caches left out");
        assert!(mirror.join("prefix-user/AppData/Roaming/Game/save1").exists() && !mirror.join("prefix-user/Temp").exists());
        let a = content_digest(&mirror).unwrap();
        // Same content with a new time (a cloud putting it back): the same save.
        std::fs::write(mirror.join("prefix-user/AppData/Roaming/Game/save1"), b"mine").unwrap();
        assert_eq!(content_digest(&mirror).unwrap().0, a.0);
        // Another device's save arrives in the mirror: applied, the one here backed up, nothing deleted here.
        std::fs::write(mirror.join("prefix-user/AppData/Roaming/Game/save1"), b"theirs").unwrap();
        std::fs::write(live.join("AppData/Roaming/Game/only-here"), b"x").unwrap();
        let bk = d.path().join("bk");
        assert_eq!(apply_mirror(&set, &mirror, &bk).unwrap(), 1);
        assert_eq!(std::fs::read(live.join("AppData/Roaming/Game/save1")).unwrap(), b"theirs");
        assert!(live.join("AppData/Roaming/Game/only-here").exists() && live.join("Temp/cache").exists());
        let kept: Vec<_> = std::fs::read_dir(&bk).unwrap().flatten().collect();
        assert_eq!(std::fs::read(kept[0].path().join("prefix-user/AppData/Roaming/Game/save1")).unwrap(), b"mine");
        // Applying again changes nothing.
        assert_eq!(apply_mirror(&set, &mirror, &bk).unwrap(), 0);
    }

    #[test]
    fn emulators_and_unknown_games() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".var/app/org.libretro.RetroArch/config/retroarch/saves")).unwrap();
        assert!(local_games(d.path()).contains(&"emu:retroarch".to_string()));
        let f = find_game(d.path(), "emu:retroarch").unwrap();
        assert_eq!(f.whole.len(), 1, "only the folder that's there (the Flatpak's)");
        assert!(find_game(d.path(), "emu:dolphin").is_err());
        assert!(find_game(d.path(), "xbox:halo").is_err());
        // A listed game whose list isn't here yet waits for it rather than syncing a different set of files.
        let g = Found { title: "G".into(), place: Some(place_for(d.path(), "steam", None, vec![], None, None)), listed: true, ..Default::default() };
        assert!(save_set("steam:1", &g, None, false).unwrap_err().contains("still getting the list"));
    }
}
