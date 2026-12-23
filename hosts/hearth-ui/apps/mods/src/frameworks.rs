//! Each game modded the way its players do it (board 8, checklist mod-manager.md): the mod loaders the Mod Manager
//! puts in for games the Hearth Mod Organizer doesn't take, and how Play modded starts them (launch.rs loader_plan).
//!
//! - Stardew Valley: SMAPI, from its own releases (Pathoschild/SMAPI on GitHub), put in by its own installer
//!   (`--install --game-path … --no-prompt`); its mods go in Mods/.
//! - Valheim: BepInEx (denikson's BepInExPack_Valheim, from Thunderstore, as r2modman does), unpacked into the game;
//!   Thunderstore mods go in BepInEx/plugins.
//! - Cyberpunk 2077: REDmod (CD PROJEKT's free DLC, from Steam); REDmod mods go in mods/, archive mods in
//!   archive/pc/mod, and Play modded runs REDmod's deploy first.
//! - Minecraft: Fabric, in a Prism Launcher instance of its own (Prism fetches Minecraft and Fabric itself);
//!   CurseForge modpacks (a key from the keyring) go into a new instance with their mods and overrides.
//! - Battle for Middle-earth II · Edain: through Beacon (its own `beacon mod-get rotwk edain`).

use crate::back;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fw {
    Smapi,
    BepInEx,
    Redmod,
    Fabric,
    Beacon,
}

impl Fw {
    pub fn name(self) -> &'static str {
        match self {
            Fw::Smapi => "SMAPI",
            Fw::BepInEx => "BepInEx",
            Fw::Redmod => "REDmod",
            Fw::Fabric => "Fabric",
            Fw::Beacon => "Edain (Beacon)",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Fw::Smapi => "smapi",
            Fw::BepInEx => "bepinex",
            Fw::Redmod => "redmod",
            Fw::Fabric => "fabric",
            Fw::Beacon => "beacon",
        }
    }
    pub fn from_id(s: &str) -> Option<Fw> {
        [Fw::Smapi, Fw::BepInEx, Fw::Redmod, Fw::Fabric, Fw::Beacon].into_iter().find(|f| f.id() == s)
    }
}

/// The loader a game uses, from its Steam app or its name.
pub fn for_game(title: &str, steam: Option<u64>, beacon: bool) -> Option<Fw> {
    let t = title.to_lowercase();
    match steam {
        Some(413150) => return Some(Fw::Smapi),
        Some(892970) => return Some(Fw::BepInEx),
        Some(1091500) => return Some(Fw::Redmod),
        _ => {}
    }
    if beacon || t.contains("middle-earth") || t.contains("bfme") {
        Some(Fw::Beacon)
    } else if t.contains("stardew") {
        Some(Fw::Smapi)
    } else if t.contains("valheim") {
        Some(Fw::BepInEx)
    } else if t.contains("cyberpunk") {
        Some(Fw::Redmod)
    } else if t.contains("minecraft") {
        Some(Fw::Fabric)
    } else {
        None
    }
}

fn ci(dir: &Path, rel: &str) -> Option<PathBuf> {
    hearth_gaming::organizer::vfs::ci_resolve(dir, rel)
}

/// Is it in, and what to say: (in?, words).
pub fn status(fw: Fw, dir: Option<&Path>) -> (bool, String) {
    match fw {
        Fw::Smapi => {
            let Some(d) = dir else { return (false, "the game's folder isn't known".into()) };
            let has = ci(d, "StardewModdingAPI").or_else(|| ci(d, "StardewModdingAPI.dll")).is_some();
            let mods = ci(d, "Mods").and_then(|m| std::fs::read_dir(m).ok()).map(|r| r.flatten().filter(|e| e.path().is_dir()).count()).unwrap_or(0);
            if has { (true, format!("SMAPI is in · {mods} in Mods")) } else { (false, "SMAPI isn't in yet".into()) }
        }
        Fw::BepInEx => {
            let Some(d) = dir else { return (false, "the game's folder isn't known".into()) };
            let has = ci(d, "BepInEx/core/BepInEx.dll").or_else(|| ci(d, "BepInEx/core/BepInEx.Preloader.dll")).is_some();
            let n = ci(d, "BepInEx/plugins").and_then(|m| std::fs::read_dir(m).ok()).map(|r| r.count()).unwrap_or(0);
            if has { (true, format!("BepInEx is in · {n} in plugins")) } else { (false, "BepInEx isn't in yet".into()) }
        }
        Fw::Redmod => {
            let Some(d) = dir else { return (false, "the game's folder isn't known".into()) };
            let has = ci(d, "tools/redmod/bin/redMod.exe").is_some();
            let n = ci(d, "mods").and_then(|m| std::fs::read_dir(m).ok()).map(|r| r.count()).unwrap_or(0);
            if has { (true, format!("REDmod is in · {n} REDmod mods")) } else { (false, "REDmod (free DLC) isn't in yet".into()) }
        }
        Fw::Fabric => match fabric_instance() {
            Some(i) => (true, format!("Fabric · Prism instance {}", i.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
            None if prism_dir().is_some() => (false, "Prism Launcher is here · no Fabric instance yet".into()),
            None => (false, "Prism Launcher comes too (from Flathub)".into()),
        },
        Fw::Beacon => match beacon_cli() {
            Some(b) => {
                let out = Command::new(&b).args(["--json", "mods", "rotwk"]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                if out.to_lowercase().contains("edain") { (true, "Edain is in Beacon".into()) } else { (false, "Beacon is here · Edain isn't in yet".into()) }
            }
            None => (false, "needs Beacon (Hearth Store › Beacon)".into()),
        },
    }
}

fn dl(url: &str, to: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(to.parent().unwrap_or(Path::new("/tmp")));
    let part = to.with_extension("part");
    let ok = Command::new("curl").args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-A", "Hearth-Mod-Manager", "-o"]).arg(&part).arg(url).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Couldn't download {url} (is the internet on?)."));
    }
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

fn get_json(url: &str) -> Result<Value, String> {
    let o = Command::new("curl").args(["-fsSL", "--max-time", "30", "-A", "Hearth-Mod-Manager", "-H", "Accept: application/json"]).arg(url).output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!("{url} didn't answer."));
    }
    serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())
}

fn work_dir(fw: Fw) -> PathBuf {
    back::own_dir().join("frameworks").join(fw.id())
}

fn find_named(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(p);
        }
        if p.is_dir() {
            subs.push(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subs.into_iter().find_map(|s| find_named(&s, name, depth - 1))
}

#[cfg(unix)]
fn make_runnable(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(m) = std::fs::metadata(p) {
        let mut perm = m.permissions();
        perm.set_mode(perm.mode() | 0o755);
        let _ = std::fs::set_permissions(p, perm);
    }
}

/// Puts the loader in. `dir`: the game's folder; `prefix`/`steam`: its Proton folder (Windows builds).
pub fn install(fw: Fw, title: &str, dir: Option<PathBuf>, prefix: Option<PathBuf>, steam: Option<u64>) -> Result<String, String> {
    match fw {
        Fw::Smapi => {
            let d = dir.ok_or("Stardew Valley's folder isn't known.")?;
            let rel = get_json("https://api.github.com/repos/Pathoschild/SMAPI/releases/latest")?;
            let asset = rel["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().map(|n| n.ends_with("-installer.zip") && !n.contains("developer")).unwrap_or(false)).cloned()).ok_or("SMAPI's newest release has no installer.")?;
            let w = work_dir(fw);
            let _ = std::fs::remove_dir_all(&w);
            let zip = w.join("smapi.zip");
            dl(asset["browser_download_url"].as_str().unwrap_or(""), &zip)?;
            let out = w.join("x");
            hearth_gaming::mods::unpack_to(&zip, &out)?;
            let windows = ci(&d, "Stardew Valley.exe").is_some() && ci(&d, "StardewValley").is_none();
            let ver = rel["tag_name"].as_str().unwrap_or("");
            if windows {
                let exe = find_named(&out, "SMAPI.Installer.exe", 4).ok_or("SMAPI's installer for Windows wasn't in its download.")?;
                let pfx = prefix.ok_or("Stardew's Proton folder isn't there yet: start the game once, then Get SMAPI again.")?;
                let runner = hearth_gaming::launch::proton_runner()?;
                let (st, libs) = hearth_gaming::launch::steam_folders();
                let env = hearth_gaming::launch::umu_env(&pfx, steam, st.as_deref(), &libs);
                let ok = Command::new(runner).arg(&exe).args(["--install", "--game-path", &hearth_gaming::organizer::mo2::linux_to_win(&d), "--no-prompt"]).envs(env).status().map(|s| s.success()).unwrap_or(false);
                if !ok {
                    return Err("SMAPI's installer didn't finish.".into());
                }
            } else {
                let exe = find_named(&out, "linux", 2).and_then(|l| find_named(&l, "SMAPI.Installer", 1)).ok_or("SMAPI's installer for Linux wasn't in its download.")?;
                make_runnable(&exe);
                let ok = Command::new(&exe).args(["--install", "--game-path"]).arg(&d).arg("--no-prompt").current_dir(exe.parent().unwrap_or(&out)).status().map(|s| s.success()).unwrap_or(false);
                if !ok {
                    return Err("SMAPI's installer didn't finish.".into());
                }
            }
            let _ = std::fs::create_dir_all(d.join("Mods"));
            Ok(format!("SMAPI {ver} is in. Play modded starts Stardew through it; its mods go in Mods."))
        }
        Fw::BepInEx => {
            let d = dir.ok_or("Valheim's folder isn't known.")?;
            let pkg = get_json("https://thunderstore.io/api/experimental/package/denikson/BepInExPack_Valheim/")?;
            let url = pkg["latest"]["download_url"].as_str().ok_or("Thunderstore didn't give BepInEx's download.")?.to_string();
            let ver = pkg["latest"]["version_number"].as_str().unwrap_or("").to_string();
            let w = work_dir(fw);
            let _ = std::fs::remove_dir_all(&w);
            let zip = w.join("bepinex.zip");
            dl(&url, &zip)?;
            let out = w.join("x");
            hearth_gaming::mods::unpack_to(&zip, &out)?;
            let pack = find_named(&out, "BepInExPack_Valheim", 1).filter(|p| p.is_dir()).ok_or("BepInEx's pack had no BepInExPack_Valheim folder.")?;
            hearth_gaming::mods::copy_tree(&pack, &d).map_err(|e| format!("Couldn't put BepInEx in the game's folder ({e})"))?;
            if let Some(sh) = ci(&d, "start_game_bepinex.sh") {
                make_runnable(&sh);
            }
            let _ = std::fs::create_dir_all(d.join("BepInEx/plugins"));
            Ok(format!("BepInEx {ver} is in. Play modded starts Valheim through it; Thunderstore mods go in BepInEx/plugins."))
        }
        Fw::Redmod => {
            // CD PROJEKT's REDmod is a free DLC of the game on Steam (app 2060310): Steam puts it in.
            let _ = Command::new("xdg-open").arg("steam://install/2060310").spawn().map(hearth_ui::run::reap);
            Ok("Steam is putting REDmod in (a free DLC). Once it's there, Play modded runs REDmod's deploy and starts the game with -modded.".into())
        }
        Fw::Fabric => {
            // Prism Launcher (Flathub) when it isn't here: for your user only, no password
            if prism_dir().is_none() {
                let ok = Command::new("flatpak").args(["install", "--user", "--noninteractive", "-y", "flathub", "org.prismlauncher.PrismLauncher"]).status().map(|s| s.success()).unwrap_or(false);
                if !ok {
                    return Err("Couldn't get Prism Launcher from Flathub (is the internet on?).".into());
                }
                let _ = std::fs::create_dir_all(hearth_oss_kit_a::home().join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"));
            }
            let root = prism_dir().ok_or("Prism Launcher's folder isn't there yet: open Prism Launcher once, then Set up Fabric again.")?;
            let mc = fabric_versions()?;
            let name = format!("Fabric {}", mc.0);
            let inst = new_instance(&root, &name, &mc.0, &mc.1, None)?;
            Ok(format!("{} is a new Prism Launcher instance (Minecraft {} with Fabric {}): Prism downloads the game the first time it starts. Fabric mods go in its mods folder.", inst.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(name), mc.0, mc.1))
        }
        Fw::Beacon => {
            let b = beacon_cli().ok_or("Edain comes through Beacon: get Beacon from the Hearth Store first.")?;
            let st = Command::new(&b).args(["--json", "mod-get", "rotwk", "edain", "--yes"]).status().map_err(|e| e.to_string())?;
            if st.success() {
                Ok(format!("Edain is in Beacon for {title}: Play it from Beacon (it starts the game with Edain)."))
            } else {
                Err("Beacon couldn't get Edain (open Beacon to see why).".into())
            }
        }
    }
}

// ------------------------------------------------------------------ Minecraft (Prism Launcher)

/// Prism Launcher's data folder (its Flatpak's, or the native one's).
pub fn prism_dir() -> Option<PathBuf> {
    let h = hearth_oss_kit_a::home();
    [h.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"), h.join(".local/share/PrismLauncher")].into_iter().find(|p| p.join("instances").is_dir() || p.join("prismlauncher.cfg").is_file())
}

/// A Prism instance with Fabric in it.
pub fn fabric_instance() -> Option<PathBuf> {
    let root = prism_dir()?;
    let rd = std::fs::read_dir(root.join("instances")).ok()?;
    let found = rd.flatten().map(|e| e.path()).find(|p| std::fs::read_to_string(p.join("mmc-pack.json")).map(|s| s.contains("net.fabricmc.fabric-loader")).unwrap_or(false));
    found
}

/// The newest stable Minecraft and Fabric loader (Fabric's own meta API).
fn fabric_versions() -> Result<(String, String), String> {
    let games = get_json("https://meta.fabricmc.net/v2/versions/game")?;
    let mc = games.as_array().and_then(|a| a.iter().find(|g| g["stable"] == true)).and_then(|g| g["version"].as_str()).ok_or("Fabric's list of Minecraft versions was empty.")?.to_string();
    let loaders = get_json("https://meta.fabricmc.net/v2/versions/loader")?;
    let l = loaders.as_array().and_then(|a| a.iter().find(|g| g["stable"] == true)).and_then(|g| g["version"].as_str()).ok_or("Fabric's list of loaders was empty.")?.to_string();
    Ok((mc, l))
}

/// Writes a Prism instance (instance.cfg + mmc-pack.json: Minecraft, Fabric's intermediary and its loader).
pub fn new_instance(root: &Path, name: &str, mc: &str, fabric: &str, icon: Option<&str>) -> Result<PathBuf, String> {
    let base = hearth_gaming::organizer::mo2::clean_name(name);
    let mut dir = root.join("instances").join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = root.join("instances").join(format!("{base} {n}"));
        n += 1;
    }
    std::fs::create_dir_all(dir.join(".minecraft/mods")).map_err(|e| e.to_string())?;
    let cfg = format!("[General]\nConfigVersion=1.2\nInstanceType=OneSix\nname={name}\niconKey={}\n", icon.unwrap_or("default"));
    std::fs::write(dir.join("instance.cfg"), cfg).map_err(|e| e.to_string())?;
    let pack = json!({"formatVersion": 1, "components": [
        {"uid": "net.minecraft", "version": mc, "important": true},
        {"uid": "net.fabricmc.intermediary", "version": mc, "dependencyOnly": true},
        {"uid": "net.fabricmc.fabric-loader", "version": fabric}
    ]});
    std::fs::write(dir.join("mmc-pack.json"), serde_json::to_string_pretty(&pack).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(dir)
}

// ------------------------------------------------------------------ Beacon

/// Beacon's command line (`beacon`, next to Beacon's app: the Store's copy or the built-in one).
pub fn beacon_cli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("beacon")).find(|p| p.is_file())) {
        return Some(p);
    }
    let h = hearth_oss_kit_a::home();
    let mut c: Vec<PathBuf> = vec![PathBuf::from("/usr/lib/beacon/beacon"), PathBuf::from("/opt/beacon/beacon"), h.join(".local/share/beacon/beacon")];
    // the Hearth Store's copy (its parts folder: <part>/<version>/…)
    for parts in [h.join(".local/share/hearth/parts/beacon"), h.join(".local/share/hearth/store/beacon")] {
        if let Ok(rd) = std::fs::read_dir(&parts) {
            for e in rd.flatten() {
                c.push(e.path().join("beacon"));
                c.push(e.path().join("bin/beacon"));
            }
        }
    }
    c.into_iter().find(|p| p.is_file())
}

pub fn work_status(games: &[back::Game]) -> Value {
    let mut out = serde_json::Map::new();
    for g in games {
        let Some(fw) = for_game(&g.title, g.lib["steamApp"].as_u64(), g.beacon) else { continue };
        let dir = g.lib["install"].as_str().map(PathBuf::from);
        let (on, words) = status(fw, dir.as_deref());
        out.insert(g.key.clone(), json!({"fw": fw.id(), "name": fw.name(), "in": on, "words": words}));
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_game_gets_its_own_loader() {
        assert_eq!(for_game("Stardew Valley", Some(413150), false), Some(Fw::Smapi));
        assert_eq!(for_game("Valheim", Some(892970), false), Some(Fw::BepInEx));
        assert_eq!(for_game("Cyberpunk 2077", Some(1091500), false), Some(Fw::Redmod));
        assert_eq!(for_game("Minecraft", None, false), Some(Fw::Fabric));
        assert_eq!(for_game("The Lord of the Rings: The Battle for Middle-earth II", None, true), Some(Fw::Beacon));
        assert_eq!(for_game("Skyrim Special Edition", Some(489830), false), None);
        assert_eq!(Fw::from_id("bepinex"), Some(Fw::BepInEx));
    }

    #[test]
    fn status_reads_the_game_folder() {
        let t = std::env::temp_dir().join(format!("hearth-fw-{}", std::process::id()));
        std::fs::create_dir_all(t.join("BepInEx/core")).unwrap();
        std::fs::create_dir_all(t.join("BepInEx/plugins/a")).unwrap();
        assert!(!status(Fw::BepInEx, Some(&t)).0);
        std::fs::write(t.join("BepInEx/core/BepInEx.dll"), b"x").unwrap();
        let (on, w) = status(Fw::BepInEx, Some(&t));
        assert!(on && w.contains("1 in plugins"), "{w}");
        assert!(!status(Fw::Smapi, Some(&t)).0);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn a_prism_instance_with_fabric() {
        let t = std::env::temp_dir().join(format!("hearth-prism-{}", std::process::id()));
        std::fs::create_dir_all(t.join("instances")).unwrap();
        let d = new_instance(&t, "Fabric 1.21.4", "1.21.4", "0.16.10", None).unwrap();
        let pack = std::fs::read_to_string(d.join("mmc-pack.json")).unwrap();
        assert!(pack.contains("net.fabricmc.fabric-loader") && pack.contains("0.16.10") && pack.contains("1.21.4"));
        assert!(d.join(".minecraft/mods").is_dir());
        let d2 = new_instance(&t, "Fabric 1.21.4", "1.21.4", "0.16.10", None).unwrap();
        assert_ne!(d, d2, "a second one gets a name of its own");
        let _ = std::fs::remove_dir_all(&t);
    }
}
