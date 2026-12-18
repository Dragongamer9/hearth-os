//! Saves follow you (Hearth Storage): before a game starts, the newest save for it comes from the Hearth Storage
//! server this device backs up to if it's newer than the one here; after the game, this device's save goes back.
//! So you can stop on the handheld and carry on at the desk.
//!
//! - Only games whose store doesn't do this already: Steam games without Steam Cloud, Epic games without Epic's cloud
//!   saves, GOG games without GOG's cloud saves (or with cloud saves turned off for the game in Hearth), Beacon's
//!   games. A game's save is its Windows user folder in its own Proton/Wine prefix (caches left out, like backups).
//! - Never silently overwritten: each device remembers which server version it last had ("base") and what its own
//!   save looked like then (a digest of names, sizes and times). Only the server changed: it's pulled. Only this
//!   device changed: it's pushed after the game. Both changed: both are kept and the person picks (a controller
//!   prompt before the game starts, or Settings › Hearth Storage › Backups & saves).
//! - What's replaced is kept: on the server the old version moves to "Saves/<game>/replaced/<when> <device>" (the
//!   last 5), on the device the save that's pulled over goes to Hearth Link's "save-backups/<game>/<when>" (the
//!   last 3) first.
//! - A pull never leaves half a save: it's copied into a staging folder next to the save (same file system), checked
//!   against what the server says it has (files and bytes), and only then swapped in with renames (the old save to
//!   save-backups). A pull that fails, times out or comes in short is deleted; the save here isn't touched.
//! - Never in the way of playing: the check before a game asks the server for at most CHECK (it isn't woken: a
//!   sleeping server would take a minute), then the game starts with the save that's here.
//!
//! On the server: "Hearth Storage/Saves/<game>/current" and save.json {version, at, from, fromName, digest, size,
//! files, title}. A push copies into "incoming" (seeded with current, so only what changed is sent) and only replaces
//! current when it's all there.

use crate::storage::PREFIX_SKIP;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long asking the server may take before a game: after that the game starts with the save that's here.
pub const CHECK: Duration = Duration::from_millis(2500);
const KEEP_REPLACED: usize = 5;
const KEEP_LOCAL: usize = 3;

static STATE_LOCK: Mutex<()> = Mutex::new(());

// ------------------------------------------------------------------ which games, and where their saves are

/// The folder name of a game's saves on the server (and in this device's save backups).
pub fn save_key(gid: &str) -> String {
    let k: String = gid.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(140).collect();
    k.trim_start_matches('.').to_string()
}

/// A prefix's Windows user folder (Proton: pfx/drive_c, plain Wine: drive_c).
pub fn user_dir(prefix: &Path) -> Option<PathBuf> {
    [prefix.join("pfx/drive_c/users/steamuser"), prefix.join("drive_c/users/steamuser")].into_iter().find(|p| p.is_dir())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Followed: the save folder here.
    Follow(PathBuf),
    /// Not followed, and why (said in the UI and the log).
    Skip(String),
    /// A GOG game nobody has asked GOG about yet (whether it has cloud saves).
    AskGog { id: String, install: PathBuf },
}

/// The game's own option in Hearth (Library › game › Options › Cloud saves): off means its store doesn't sync it.
fn store_sync_off(lib: &Value, gid: &str) -> bool { lib["gameOptions"][gid]["cloudSaves"] == false }

/// Steam Cloud keeps this game's saves (Steam's own folder for them is there for some user).
pub fn steam_cloud(steam: &Path, appid: &str) -> bool {
    std::fs::read_dir(steam.join("userdata")).into_iter().flatten().flatten().any(|e| e.path().join(appid).join("remote").is_dir())
}

/// Epic's cloud saves keep this game's saves (legendary's metadata names a cloud save folder).
pub fn epic_cloud(legendary: &Path, app: &str) -> bool {
    std::fs::read(legendary.join("metadata").join(format!("{app}.json"))).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|m| m["metadata"]["customAttributes"]["CloudSaveFolder"]["value"].is_string()).unwrap_or(false)
}

/// Where a game's saves are on this device, or why they aren't followed. `gog_cloud`: what GOG said for this game.
pub fn target(home: &Path, gid: &str, gog_cloud: Option<bool>) -> Target {
    let lib = std::fs::read(hearth_core::paths::data_dir().join("library.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
    let (store, id) = gid.split_once(':').unwrap_or(("", gid));
    let first_start = || Target::Skip("Its first start here makes its save folder: its save comes over next time".into());
    match store {
        "steam" => {
            let Some((lib_dir, appid)) = crate::games::steam_installed(home).into_iter().find(|g| g.1 == id).map(|g| (g.0, g.1)) else { return Target::Skip("Not installed here".into()) };
            if let Some(steam) = hearth_core::steam::steam_path(home) { if steam_cloud(&steam, &appid) { return Target::Skip("Steam Cloud keeps its saves".into()); } }
            let prefix = lib_dir.join("steamapps/compatdata").join(&appid);
            match user_dir(&prefix) {
                Some(u) => Target::Follow(u),
                None if prefix.exists() => first_start(),
                None => Target::Skip("No Windows save folder for it here (a Linux game, or not started here yet)".into()),
            }
        }
        "epic" => {
            if epic_cloud(&hearth_core::stores::epic::config(), id) && !store_sync_off(&lib, gid) { return Target::Skip("Epic's cloud saves keep its saves".into()); }
            user_dir(&hearth_core::stores::prefix_of("epic", id)).map(Target::Follow).unwrap_or_else(first_start)
        }
        "gog" => {
            let Some(install) = lib["gogInstalls"][id].as_str().map(PathBuf::from) else { return Target::Skip("Not installed here".into()) };
            if !store_sync_off(&lib, gid) {
                match gog_cloud { Some(true) => return Target::Skip("GOG's cloud saves keep its saves".into()), None => return Target::AskGog { id: id.to_string(), install }, Some(false) => {} }
            }
            user_dir(&hearth_core::stores::prefix_of("gog", id)).map(Target::Follow).unwrap_or_else(first_start)
        }
        "beacon" => {
            // Beacon keeps a Windows prefix per game in its data folder (native or Flatpak).
            let Some(folder) = crate::games::safe_folder(id) else { return Target::Skip("Not a game Hearth can follow".into()) };
            let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
            let bases = [data.join("beacon"), home.join(".var/app").join(hearth_core::beacon::FLATPAK_ID).join("data/beacon")];
            bases.iter().flat_map(|b| [b.join("prefixes").join(&folder), b.join("prefix").join(&folder)]).find_map(|p| user_dir(&p))
                .map(Target::Follow).unwrap_or_else(|| Target::Skip("Beacon hasn't set this game up on this device yet".into()))
        }
        _ => Target::Skip("Hearth doesn't follow this game's saves".into()),
    }
}

// ------------------------------------------------------------------ a save's fingerprint

/// What a save folder looks like: (digest of every file's name, size and time; size; files; newest change in ms).
pub fn digest(root: &Path) -> Result<(String, u64, usize, u64), String> {
    let mut files = Vec::new();
    if root.exists() { crate::manifest::walk(root, 0, PREFIX_SKIP, &mut files).map_err(|e| format!("Reading the save: {e}"))?; }
    let mut f: Vec<_> = files.into_iter().filter(|e| e.k == "f").collect();
    f.sort_by(|a, b| a.p.cmp(&b.p));
    let mut h = blake3::Hasher::new();
    let (mut size, mut newest) = (0u64, 0u64);
    for e in &f {
        h.update(format!("{}\0{}\0{}\n", e.p, e.s, e.m).as_bytes());
        size += e.s;
        newest = newest.max(e.m.max(0) as u64 * 1000);
    }
    let d = if f.is_empty() { String::new() } else { h.finalize().to_hex()[..32].to_string() };
    Ok((d, size, f.len(), newest))
}

// ------------------------------------------------------------------ this device's memory of each game

/// saves.json: {games: {id: {base, digest, pushing: {version, digest}, pending, conflict, title, at}}, gogCloud: {id: bool}}.
pub fn load_state(dir: &Path) -> Value {
    let v: Value = std::fs::read(dir.join("saves.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    if v.is_object() { v } else { json!({"games": {}, "gogCloud": {}}) }
}
pub(crate) fn save_state(dir: &Path, v: &Value) { let _ = crate::write_atomic(&dir.join("saves.json"), serde_json::to_string_pretty(v).unwrap().as_bytes()); }
pub(crate) fn with_state<T>(dir: &Path, f: impl FnOnce(&mut Value) -> T) -> T {
    let _g = crate::lock(&STATE_LOCK);
    let mut v = load_state(dir);
    if !v["games"].is_object() { v["games"] = json!({}); }
    let r = f(&mut v);
    save_state(dir, &v);
    r
}

/// What to do before a game, from this device's memory of it, the save here and the server's newest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plan { Nothing, Pull, Conflict, Adopt }

pub fn plan(st: &Value, local_digest: &str, server: &Value) -> Plan {
    let base = st["base"].as_str().unwrap_or("");
    let known = st["digest"].as_str().unwrap_or("");
    let local_changed = local_digest != known;
    let srv = server["version"].as_str().unwrap_or("");
    let server_changed = !srv.is_empty() && srv != base;
    match (local_changed, server_changed) {
        (_, false) => Plan::Nothing,
        (false, true) => Plan::Pull,
        // Both, but they're the same save (copied by hand, or a push whose answer was lost): nothing to choose.
        (true, true) if !local_digest.is_empty() && server["digest"].as_str() == Some(local_digest) => Plan::Adopt,
        (true, true) => Plan::Conflict,
    }
}

// ------------------------------------------------------------------ the server's side (blocking file work)

pub fn info(dir: &Path) -> Value {
    std::fs::read(dir.join("save.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|v| v["version"].is_string() && dir.join("current").is_dir()).unwrap_or(Value::Null)
}

/// `cp -a` (keeps times, so a copy into it only sends what changed).
pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let st = std::process::Command::new("cp").arg("-a").arg("--reflink=auto").arg("--").arg(from).arg(to).status().map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("Couldn't copy {}", from.display())) }
}

/// Keeps the newest `keep` folders in `dir` (their names start with the time).
pub(crate) fn prune(dir: &Path, keep: usize) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    while v.len() > keep { let _ = std::fs::remove_dir_all(v.remove(0)); }
}

pub(crate) fn stamp() -> String {
    let s = crate::now_ms() / 1000;
    let (d, t) = (s / 86400, s % 86400);
    // Days since 1970 → y-m-d (civil from days, Howard Hinnant's algorithm).
    let z = d as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02} {:02}.{:02}.{:02}", t / 3600, t % 3600 / 60, t % 60)
}

/// A push is coming: "incoming" seeded with current, and what it'll be called once it's there.
pub fn prepare_push(dir: &Path, pending: &Value) -> Result<PathBuf, String> {
    let inc = dir.join("incoming");
    let _ = std::fs::remove_dir_all(&inc);
    // Not seeded with current: a copy skips files whose size and time look the same, and two devices' saves of the
    // same size written in the same second would then never arrive (found by savesync's e2e). Saves are small.
    std::fs::create_dir_all(&inc).map_err(|e| e.to_string())?;
    crate::write_atomic(&dir.join("pending.json"), pending.to_string().as_bytes())?;
    Ok(inc)
}

// Two changes from the same device can land during the same second.
// Never rename over a previous backup, even if that directory is empty.
fn replacement_path(rep: &Path, when: &str, from: &str) -> Result<PathBuf, String> {
    let mut n = 0u64;
    loop {
        let suffix = if n == 0 { String::new() } else { format!(".{n:08}") };
        let path = rep.join(format!("{when}{suffix} {from}").trim());
        if !path.try_exists().map_err(|e| e.to_string())? { return Ok(path); }
        n += 1;
    }
}

/// A push arrived complete (in `place`, the incoming folder): files the device doesn't have anymore removed, the old
/// version kept in replaced/, the new one made current.
pub fn finalize_push(place: &Path, manifest: &Value) -> Result<String, String> {
    let dir = place.parent().ok_or("No save folder")?;
    let pending: Value = std::fs::read(dir.join("pending.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("The save's details are missing")?;
    let keep: std::collections::HashSet<String> = manifest["files"].as_array().into_iter().flatten().filter_map(|e| e["p"].as_str().map(str::to_string)).collect();
    let mut have = Vec::new();
    crate::manifest::walk(place, 0, &[], &mut have).map_err(|e| e.to_string())?;
    for e in have.iter().filter(|e| e.k != "d" && !keep.contains(&e.p)) { let _ = std::fs::remove_file(place.join(&e.p)); }
    let files = manifest["files"].as_array().map(|f| f.iter().filter(|e| e["k"] == "f").count()).unwrap_or(0);
    let size = manifest["size"].as_u64().unwrap_or(0);
    if dir.join("current").is_dir() {
        let from = info(dir)["fromName"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-').take(30).collect::<String>();
        let rep = dir.join("replaced");
        std::fs::create_dir_all(&rep).map_err(|e| e.to_string())?;
        std::fs::rename(dir.join("current"), replacement_path(&rep, &stamp(), &from)?).map_err(|e| e.to_string())?;
        prune(&rep, KEEP_REPLACED);
    }
    std::fs::rename(place, dir.join("current")).map_err(|e| e.to_string())?;
    let mut s = pending.clone();
    s["at"] = json!(crate::now_ms()); s["size"] = json!(size); s["files"] = json!(files);
    crate::write_atomic(&dir.join("save.json"), s.to_string().as_bytes())?;
    let _ = std::fs::remove_file(dir.join("pending.json"));
    Ok("Save kept".into())
}

// ------------------------------------------------------------------ pulling, safely (the device's side)

/// The staging folder for a pull: next to the save, so the swap is a rename on the same file system.
pub fn staging_of(live: &Path) -> PathBuf {
    live.with_file_name(format!(".{}.hearth-pull", live.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}
pub(crate) fn old_of(live: &Path) -> PathBuf {
    live.with_file_name(format!(".{}.hearth-old", live.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}

/// A folder moved into `to` (a rename; copied and removed when it's on another drive).
fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    if std::fs::rename(from, to).is_ok() { return Ok(()); }
    copy_tree(from, to)?;
    std::fs::remove_dir_all(from).map_err(|e| e.to_string())
}

/// A complete pull in `staging`, checked against the server's save.json (files and bytes) and swapped in: what isn't
/// a save (caches, Temp: PREFIX_SKIP) moves over from the save here, the save here goes to `backups/<when>`, staging
/// becomes the save. Anything wrong before the swap: an error, and the save here is as it was.
pub fn verify_and_swap(live: &Path, staging: &Path, expect: &Value, backups: &Path) -> Result<(), String> {
    let (_, size, files, _) = digest(staging)?;
    if let (Some(f), Some(sz)) = (expect["files"].as_u64(), expect["size"].as_u64()) {
        if files as u64 != f || size != sz {
            return Err(format!("The save that came over isn't complete ({files} of {f} files, {size} of {sz} bytes): the one here is used"));
        }
    }
    // What isn't a save stays as it is here (a Proton prefix needs its folders).
    let mut moved: Vec<String> = Vec::new();
    let undo = |moved: &[String]| { for rel in moved { let _ = std::fs::rename(staging.join(rel), live.join(rel)); } };
    for rel in PREFIX_SKIP {
        if live.join(rel).exists() && !staging.join(rel).exists() {
            if let Some(p) = staging.join(rel).parent() { let _ = std::fs::create_dir_all(p); }
            if let Err(e) = std::fs::rename(live.join(rel), staging.join(rel)) { undo(&moved); return Err(format!("Couldn't swap the save in: {e}")); }
            moved.push(rel.to_string());
        }
    }
    let old = old_of(live);
    if old.exists() { let _ = move_dir(&old, &backups.join(format!("{} left over", stamp()))); }
    let had = live.exists();
    if had { if let Err(e) = std::fs::rename(live, &old) { undo(&moved); return Err(format!("Couldn't swap the save in: {e}")); } }
    if let Err(e) = std::fs::rename(staging, live) {
        if had { let _ = std::fs::rename(&old, live); }
        undo(&moved);
        return Err(format!("Couldn't swap the save in: {e}"));
    }
    if had {
        if let Err(e) = move_dir(&old, &backups.join(stamp())) { eprintln!("hearth-link: saves: the replaced save stays in {} ({e})", old.display()); }
        prune(backups, KEEP_LOCAL);
    }
    Ok(())
}

/// Waits for a pull's copy (`job`: its state, whether it's still running, its error), up to `max`; then swaps it in
/// (verify_and_swap) or, when it failed, timed out (it's cancelled with `cancel` and waited for) or came in short,
/// deletes the staging folder. The save here is only changed by a complete, checked pull.
pub async fn settle_pull<F: Fn() -> (String, bool, Option<String>), C: FnOnce()>(job: F, cancel: C, max: Duration, poll: Duration,
        live: &Path, staging: &Path, expect: &Value, backups: &Path) -> Result<(), String> {
    let t = Instant::now();
    let r: Result<(), String> = loop {
        tokio::time::sleep(poll).await;
        let (state, _, err) = job();
        match state.as_str() {
            "done" => break Ok(()),
            "error" | "cancelled" => break Err(format!("The save didn't come over ({}): the one here is used", err.unwrap_or_else(|| "it didn't arrive".into()))),
            _ if t.elapsed() > max => {
                cancel();
                // Nothing may still be writing into staging when it's deleted.
                let t2 = Instant::now();
                while job().1 && t2.elapsed() < Duration::from_secs(15) { tokio::time::sleep(poll).await; }
                break Err("The save took too long to come over: the one here is used".into());
            }
            _ => {}
        }
    };
    let (l, s, e, b) = (live.to_path_buf(), staging.to_path_buf(), expect.clone(), backups.to_path_buf());
    tokio::task::spawn_blocking(move || {
        let r = r.and_then(|_| verify_and_swap(&l, &s, &e, &b));
        if r.is_err() { let _ = std::fs::remove_dir_all(&s); }
        r
    }).await.map_err(|e| e.to_string())?
}

/// The saves kept on this server: [{key, title, from, at, size, replaced}].
pub fn list(root: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let i = info(&e.path());
        if i.is_null() { continue; }
        let replaced = std::fs::read_dir(e.path().join("replaced")).map(|r| r.count()).unwrap_or(0);
        out.push(json!({"key": e.file_name().to_string_lossy(), "game": i["game"], "title": i["title"], "from": i["from"], "fromName": i["fromName"], "at": i["at"],
                       "size": i["size"], "files": i["files"], "version": i["version"], "digest": i["digest"], "replaced": replaced}));
    }
    out
}

// ------------------------------------------------------------------ the service
// Moved to savesync.rs (Dec 12, 2026): saves now sync between your own devices through the PC that keeps them (no
// Hearth Storage server needed), in the background and after each game, in Steam Game Mode too. The pieces above
// (fingerprints, the server's side of a push, the safe pull) are still the ones it uses.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_plain_folder_names() {
        assert_eq!(save_key("steam:620"), "steam-620");
        assert_eq!(save_key("beacon:custom:the witcher"), "beacon-custom-the-witcher");
        assert!(crate::storage::key_ok(&save_key("gog:1207658924")));
        assert!(!save_key("../x").starts_with('.'));
    }

    #[test]
    fn plans_never_overwrite_both() {
        let srv = json!({"version": "v2", "digest": "s"});
        // Nothing known yet, nothing here: the server's comes over.
        assert_eq!(plan(&json!({}), "", &srv), Plan::Pull);
        // Nothing known yet, something here that's different: asked.
        assert_eq!(plan(&json!({}), "l", &srv), Plan::Conflict);
        // The same save on both: nothing to ask.
        assert_eq!(plan(&json!({}), "s", &srv), Plan::Adopt);
        // Only the server changed.
        assert_eq!(plan(&json!({"base": "v1", "digest": "l"}), "l", &srv), Plan::Pull);
        // Only here changed: pushed after the game, nothing before.
        assert_eq!(plan(&json!({"base": "v2", "digest": "l"}), "l2", &srv), Plan::Nothing);
        // Both changed.
        assert_eq!(plan(&json!({"base": "v1", "digest": "l"}), "l2", &srv), Plan::Conflict);
        // Nothing on the server.
        assert_eq!(plan(&json!({}), "l", &json!(null)), Plan::Nothing);
    }

    #[test]
    fn digest_sees_changes_but_not_caches() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("AppData/Roaming/Game")).unwrap();
        std::fs::create_dir_all(d.path().join("Temp")).unwrap();
        std::fs::write(d.path().join("AppData/Roaming/Game/save1"), b"one").unwrap();
        let a = digest(d.path()).unwrap();
        assert_eq!(a.2, 1);
        std::fs::write(d.path().join("Temp/junk"), b"x").unwrap();
        assert_eq!(digest(d.path()).unwrap().0, a.0);
        std::fs::write(d.path().join("AppData/Roaming/Game/save1"), b"one more").unwrap();
        assert_ne!(digest(d.path()).unwrap().0, a.0);
        assert_eq!(digest(&d.path().join("nothing")).unwrap().0, "");
    }

    #[test]
    fn same_second_replacements_keep_both_backups() {
        let d = tempfile::tempdir().unwrap();
        for data in ["first", "second", "third"] {
            let path = replacement_path(d.path(), "2026-12-16 18.54.25", "A").unwrap();
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join("save"), data).unwrap();
        }
        assert_eq!(std::fs::read_to_string(d.path().join("2026-12-16 18.54.25 A/save")).unwrap(), "first");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 3);
    }

    #[test]
    fn a_push_replaces_current_and_keeps_the_old_one() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("steam-620");
        std::fs::create_dir_all(dir.join("current")).unwrap();
        std::fs::write(dir.join("current/old"), b"old").unwrap();
        std::fs::write(dir.join("current/kept"), b"k").unwrap();
        std::fs::write(dir.join("save.json"), json!({"version": "v1", "fromName": "Deck"}).to_string()).unwrap();
        let inc = prepare_push(&dir, &json!({"version": "v2", "fromName": "Desk", "game": "steam:620"})).unwrap();
        assert!(!inc.join("old").exists(), "every file of a push is sent");
        std::fs::write(inc.join("kept"), b"k").unwrap();
        std::fs::write(inc.join("new"), b"new").unwrap();
        let m = json!({"files": [{"p": "kept", "k": "f"}, {"p": "new", "k": "f"}], "size": 4});
        finalize_push(&inc, &m).unwrap();
        assert!(dir.join("current/new").exists() && dir.join("current/kept").exists() && !dir.join("current/old").exists());
        assert_eq!(info(&dir)["version"], "v2");
        let rep: Vec<_> = std::fs::read_dir(dir.join("replaced")).unwrap().flatten().collect();
        assert_eq!(rep.len(), 1);
        assert!(rep[0].path().join("old").exists());
        assert!(rep[0].file_name().to_string_lossy().ends_with("Deck"));
        assert_eq!(list(d.path()).len(), 1);
    }

    #[test]
    fn stores_that_sync_are_left_alone() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("userdata/123/620/remote")).unwrap();
        assert!(steam_cloud(d.path(), "620"));
        assert!(!steam_cloud(d.path(), "400"));
        std::fs::create_dir_all(d.path().join("metadata")).unwrap();
        std::fs::write(d.path().join("metadata/A.json"), r#"{"metadata":{"customAttributes":{"CloudSaveFolder":{"value":"{AppData}/A"}}}}"#).unwrap();
        std::fs::write(d.path().join("metadata/B.json"), r#"{"metadata":{"customAttributes":{}}}"#).unwrap();
        assert!(epic_cloud(d.path(), "A"));
        assert!(!epic_cloud(d.path(), "B"));
        assert_eq!(target(d.path(), "xodus:Halo", None), Target::Skip("Hearth doesn't follow this game's saves".into()));
    }

    fn save_here(d: &Path) -> PathBuf {
        let live = d.join("users/steamuser");
        std::fs::create_dir_all(live.join("AppData/Roaming/Game")).unwrap();
        std::fs::create_dir_all(live.join("Temp")).unwrap();
        std::fs::write(live.join("AppData/Roaming/Game/save1"), b"mine").unwrap();
        std::fs::write(live.join("Temp/cache"), b"c").unwrap();
        live
    }

    #[tokio::test]
    async fn a_pull_that_times_out_leaves_the_save_here_alone() {
        let d = tempfile::tempdir().unwrap();
        let live = save_here(d.path());
        let staging = staging_of(&live);
        assert_eq!(staging, d.path().join("users/.steamuser.hearth-pull"));
        // Half of it arrived, then nothing more.
        std::fs::create_dir_all(staging.join("AppData/Roaming/Game")).unwrap();
        std::fs::write(staging.join("AppData/Roaming/Game/save1"), b"the").unwrap();
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (c1, c2) = (cancelled.clone(), cancelled.clone());
        let r = settle_pull(move || ("copying".to_string(), !c1.load(std::sync::atomic::Ordering::SeqCst), None),
                            move || c2.store(true, std::sync::atomic::Ordering::SeqCst),
                            Duration::from_millis(60), Duration::from_millis(10), &live, &staging, &json!({"files": 1, "size": 6}), &d.path().join("bk")).await;
        assert!(r.unwrap_err().contains("took too long"));
        assert!(cancelled.load(std::sync::atomic::Ordering::SeqCst));
        assert!(!staging.exists());
        assert_eq!(std::fs::read(live.join("AppData/Roaming/Game/save1")).unwrap(), b"mine");
        assert!(live.join("Temp/cache").exists());
        assert!(!d.path().join("bk").exists());
    }

    #[tokio::test]
    async fn a_failed_or_short_pull_is_deleted_and_a_complete_one_swapped_in() {
        let d = tempfile::tempdir().unwrap();
        let live = save_here(d.path());
        let staging = staging_of(&live);
        let bk = d.path().join("bk");
        // The copy failed.
        std::fs::create_dir_all(&staging).unwrap();
        let r = settle_pull(|| ("error".to_string(), false, Some("lost".to_string())), || {}, Duration::from_secs(5), Duration::from_millis(5), &live, &staging, &json!({}), &bk).await;
        assert!(r.unwrap_err().contains("lost"));
        assert!(!staging.exists());
        // Done, but short of what the server has.
        std::fs::create_dir_all(staging.join("AppData/Roaming/Game")).unwrap();
        std::fs::write(staging.join("AppData/Roaming/Game/save1"), b"theirs").unwrap();
        let r = settle_pull(|| ("done".to_string(), false, None), || {}, Duration::from_secs(5), Duration::from_millis(5), &live, &staging, &json!({"files": 2, "size": 12}), &bk).await;
        assert!(r.unwrap_err().contains("isn't complete"));
        assert!(!staging.exists());
        assert_eq!(std::fs::read(live.join("AppData/Roaming/Game/save1")).unwrap(), b"mine");
        // Complete: swapped in, caches kept, the old save backed up.
        std::fs::create_dir_all(staging.join("AppData/Roaming/Game")).unwrap();
        std::fs::write(staging.join("AppData/Roaming/Game/save1"), b"theirs").unwrap();
        settle_pull(|| ("done".to_string(), false, None), || {}, Duration::from_secs(5), Duration::from_millis(5), &live, &staging, &json!({"files": 1, "size": 6}), &bk).await.unwrap();
        assert_eq!(std::fs::read(live.join("AppData/Roaming/Game/save1")).unwrap(), b"theirs");
        assert!(live.join("Temp/cache").exists());
        assert!(!staging.exists() && !old_of(&live).exists());
        let kept: Vec<_> = std::fs::read_dir(&bk).unwrap().flatten().collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(kept[0].path().join("AppData/Roaming/Game/save1")).unwrap(), b"mine");
    }

    #[test]
    fn stamps_sort_by_time() {
        let s = stamp();
        assert_eq!(s.len(), 19);
        assert!(s.starts_with("20"));
    }
}
