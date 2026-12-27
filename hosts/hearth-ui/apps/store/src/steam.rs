//! Steam, on a Hearth that doesn't come with it (Hearth from scratch): its page in the Store gets it from Valve through
//! `hearth-steam` (os-bases/scratch/games/tools), which downloads Valve's own launcher, checks it and sets Steam up in your
//! home folder. Hearth never signs in to it. On Hearth OS on Debian Steam is part of the system: there's no mark there
//! (/usr/share/hearth/steam-from-valve), so nothing of this shows and nothing changes.

use crate::catalog::{Entry, Kind};
use crate::files::Installed;
use crate::release::Rel;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

pub const ID: &str = "steam";

/// The program that does the work (HEARTH_STEAM for the tests).
pub fn helper() -> PathBuf {
    std::env::var_os("HEARTH_STEAM").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/bin/hearth-steam"))
}

fn mark() -> PathBuf {
    std::env::var_os("HEARTH_STEAM_MARK").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/usr/share/hearth/steam-from-valve"))
}

/// Where Steam is, or goes once it's got.
pub fn folder() -> PathBuf {
    folder_in(&hearth_ui::paths::home())
}

/// The same choice as hearth-steam's (os-bases/scratch/games/tools/src/hearth-steam.rs, steam_in): a PC that came from Hearth OS on Debian has
/// Steam and its games in Debian's own place.
fn folder_in(home: &Path) -> PathBuf {
    let usual = home.join(".local/share/Steam");
    let known = [home.join(".steam/debian-installation"), usual.clone()];
    let has = |p: &Path| p.join("steam.sh").is_file() || p.join("steamapps").is_dir();
    let links = [home.join(".steam/steam"), home.join(".steam/root")];
    let all: Vec<PathBuf> = links.iter().chain([&known[1], &known[0]]).filter(|p| has(p)).cloned().collect();
    let Some(p) = all.iter().find(|p| p.join("steam.sh").is_file()).or(all.first()) else { return usual };
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    known.into_iter().find(|k| real(k) == real(p)).unwrap_or_else(|| real(p))
}

/// What the system says about Valve's launcher: "version = 1.0.0.87", "size = 20409598".
fn told(text: &str, key: &str) -> String {
    text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim().to_string()).unwrap_or_default()
}

/// Steam's place in the list, on a system that gets it this way. None everywhere else.
pub fn entry() -> Option<Entry> {
    if !mark().is_file() || !helper().is_file() {
        return None;
    }
    let at = crate::paths::tilde(&folder());
    let mut e = Entry::from_json(
        &json!({
            "id": ID, "name": "Steam", "kind": "coming", "icon": "S", "from": "#66c0f4", "to": "#1b2838", "author": "Valve", "group": "apps",
            "tagline": "Valve's game store and library", "card": "Valve's game store and library, and Steam's Game Mode",
            "about": "Steam itself, straight from Valve: Hearth downloads Valve's launcher, checks it and sets Steam up in your home folder. The first time you open it, it downloads the rest of itself and shows its own sign-in; Hearth never signs in for you and never sees your password. Sign in once here on the desktop and Game Mode is ready too. Windows games run with Proton, Steam's own or the one that comes with Hearth. Steam updates itself. Uninstalling it leaves your games and saves where they are.",
            "selfUpdates": true, "data": [format!("{at}/steamapps"), format!("{at}/userdata")]
        }),
        false,
    )?;
    e.kind = Kind::Steam;
    Some(e)
}

/// What Get brings: Valve's launcher, the one this Hearth checked.
pub fn offer() -> Rel {
    let t = std::fs::read_to_string(mark()).unwrap_or_default();
    Rel { version: told(&t, "version"), size: told(&t, "size").parse().unwrap_or(0), ..Default::default() }
}

/// Steam in your home folder, looked at now (red flag 18): the same file `hearth-steam` goes by.
pub fn installed() -> Option<Installed> {
    installed_in(&folder())
}

pub fn installed_in(dir: &Path) -> Option<Installed> {
    let m = std::fs::metadata(dir.join("steam.sh")).ok().filter(|m| m.is_file())?;
    // Its own number is there once it has been opened and has downloaded the rest of itself.
    let version = std::fs::read_to_string(dir.join("package/steam_client_ubuntu12.manifest")).ok().and_then(|t| client_version(&t)).unwrap_or_else(|| "Not opened yet".into());
    let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
    Some(Installed { version, when, ..Default::default() })
}

/// `"version"  "1766451605"` in Steam's own list of its files.
fn client_version(text: &str) -> Option<String> {
    let l = text.lines().find(|l| l.trim_start().starts_with("\"version\""))?;
    let v = l.trim().trim_start_matches("\"version\"").trim().trim_matches('"');
    (!v.is_empty() && v.len() <= 20 && v.bytes().all(|b| b.is_ascii_digit())).then(|| v.to_string())
}

/// How far Get is: 0..1, and what it's doing.
pub type Far = Arc<Mutex<(f32, String)>>;

/// Gets Steam (or puts its files right again); the error is in plain words, from `hearth-steam`.
pub fn get(far: &Far) -> Result<(), String> {
    run("get", |v| {
        if let (Some(p), Ok(mut g)) = (v["percent"].as_f64(), far.lock()) {
            *g = ((p / 100.0).clamp(0.0, 1.0) as f32, v["text"].as_str().unwrap_or("").to_string());
        }
    })
}

/// Takes Steam off this PC. Games, saves and settings stay.
pub fn remove() -> Result<(), String> {
    run("remove", |_| {})
}

fn run(word: &str, mut told: impl FnMut(&Value)) -> Result<(), String> {
    let mut c = Command::new(helper())
        .arg(word)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("The part of Hearth that sets Steam up couldn't start ({e}). Restart the PC and try again."))?;
    let mut why = String::new();
    if let Some(o) = c.stdout.take() {
        for l in BufReader::new(o.take(4 << 20)).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
            match v["error"].as_str() {
                Some(e) => why = e.to_string(),
                None => told(&v),
            }
        }
    }
    match c.wait() {
        Ok(s) if s.success() => Ok(()),
        _ if !why.is_empty() => Err(why),
        _ => Err("It stopped before it was done. Try again.".into()),
    }
}

/// Steam's own picture, the one Valve's launcher brought (hearth-steam keeps it there): only while Steam is here.
pub fn icon() -> Option<PathBuf> {
    let p = hearth_ui::paths::home().join(".local/share/icons/hicolor/256x256/apps/steam.png");
    (installed().is_some() && p.is_file()).then_some(p)
}

/// What Steam needs that this PC hasn't got (`hearth-steam status`), in words. Empty: it's all here, or it couldn't be asked.
pub fn missing() -> Vec<String> {
    let h = helper().to_string_lossy().to_string();
    crate::net::run_short(20, &[&h, "status"]).map(|t| missing_in(&t)).unwrap_or_default()
}

fn missing_in(text: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(text.trim()).unwrap_or_default();
    v["missing"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Opens Steam, not waiting for it.
pub fn open() -> bool {
    Command::new(helper()).arg("run").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(hearth_ui::run::reap).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Everything that reads the environment is in one test: tests run side by side.
    #[test]
    fn the_page_says_what_hearth_steam_says() {
        let d = tempfile::tempdir().unwrap();
        let at = |n: &str| d.path().join(n);
        std::env::set_var("HEARTH_STEAM_MARK", at("mark"));
        std::env::set_var("HEARTH_STEAM", at("hearth-steam"));
        assert!(entry().is_none(), "Hearth OS on Debian: no mark, no page");
        std::fs::write(at("mark"), "version = 1.0.0.87\nsize = 20409598\n").unwrap();
        assert!(entry().is_none(), "no program to get it with, no page");
        let say = |script: &str| {
            std::fs::write(at("hearth-steam"), format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(at("hearth-steam"), std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        say(r#"echo '{"percent": 40, "text": "Unpacking"}'; echo noise; echo '{"error": "Steam couldn'"'"'t be downloaded. Check that you'"'"'re online, then try again."}'; exit 1"#);
        let e = entry().unwrap();
        assert_eq!((e.kind, e.author.as_str(), e.part.is_none(), e.is_hearth_part()), (Kind::Steam, "Valve", true, false));
        assert_eq!((offer().version.as_str(), offer().size), ("1.0.0.87", 20409598));
        let far: Far = Default::default();
        assert_eq!(get(&far), Err("Steam couldn't be downloaded. Check that you're online, then try again.".into()));
        assert_eq!(*far.lock().unwrap(), (0.4, "Unpacking".to_string()));
        say("exit 7");
        assert!(get(&far).unwrap_err().contains("Try again"), "never without a word");
        say(r#"[ "$1" = remove ]"#);
        assert_eq!(remove(), Ok(()));
        say(r#"echo '{"installed": false, "running": false, "ready": false, "missing": ["32-bit programs"]}'"#);
        assert_eq!(missing(), ["32-bit programs"]);
        std::fs::remove_file(at("hearth-steam")).unwrap();
        assert!(get(&far).unwrap_err().contains("couldn't start"));
        std::env::remove_var("HEARTH_STEAM_MARK");
        std::env::remove_var("HEARTH_STEAM");
    }

    #[test]
    fn steam_from_debian_shows_as_installed_where_it_is() {
        let d = tempfile::tempdir().unwrap();
        let h = std::fs::canonicalize(d.path()).unwrap();
        let deb = h.join(".steam/debian-installation");
        assert_eq!(folder_in(&h), h.join(".local/share/Steam"));
        std::fs::create_dir_all(deb.join("steamapps")).unwrap();
        std::fs::write(deb.join("steam.sh"), "").unwrap();
        std::os::unix::fs::symlink(&deb, h.join(".steam/steam")).unwrap();
        std::fs::create_dir_all(h.join(".local/share/Steam/steamapps")).unwrap();
        assert_eq!(folder_in(&h), deb);
        assert!(installed_in(&folder_in(&h)).is_some());
    }

    #[test]
    fn installed_is_looked_at_never_remembered() {
        let d = tempfile::tempdir().unwrap();
        assert!(installed_in(d.path()).is_none());
        std::fs::create_dir_all(d.path().join("steamapps")).unwrap();
        assert!(installed_in(d.path()).is_none(), "games left from before aren't Steam");
        std::fs::write(d.path().join("steam.sh"), "").unwrap();
        assert_eq!(installed_in(d.path()).unwrap().version, "Not opened yet");
        std::fs::create_dir_all(d.path().join("package")).unwrap();
        std::fs::write(d.path().join("package/steam_client_ubuntu12.manifest"), "\"ubuntu12\"\n{\n\t\"version\"\t\t\"1766451605\"\n}\n").unwrap();
        assert_eq!(installed_in(d.path()).unwrap().version, "1766451605");
        assert_eq!(client_version("\"version\" \"../x\""), None);
        assert!(missing_in("not json").is_empty());
    }
}
