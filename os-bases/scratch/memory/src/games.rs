//! Games that may use the PC's memory when the card is full (the layer in ../layer). It's never there by itself: a game gets it only when it's
//! started through here, somebody turned it on, and nothing that guards against cheating is in the game's folder.

use crate::graphics::GB;
use crate::{kept, R};
use serde_json::{json, Value};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

const LAYER: &str = "/usr/share/vulkan/implicit_layer.d/brackhorn_memory.json";

fn file() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")).join("brackhorn/memory.json")
}

fn share(v: &Value) -> u64 {
    v["gamesGb"].as_u64().unwrap_or(8).clamp(1, 64)
}

pub fn set(on: bool, gb: Option<&str>) -> R {
    let f = file();
    let mut v = kept::read(&f)?;
    v["games"] = json!(on);
    if let Some(g) = gb {
        v["gamesGb"] = json!(g.parse::<u64>().ok().filter(|g| (1..=64).contains(g)).ok_or("How many GB? 1 to 64.")?);
    }
    kept::write(&f, &v)?;
    Ok(json!({"ok": true}))
}

pub fn status() -> Value {
    let v = kept::read(&file()).unwrap_or_default();
    json!({"on": v["games"] == true, "gb": share(&v), "here": Path::new(LAYER).exists()})
}

/// Guards against cheating, by the names of their files and folders. Here one counts also when its maker switched it on for Linux: it may
/// still take anything unknown in the game for a cheat.
fn guards(n: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str)] = &[
        ("easyanticheat", "Easy Anti-Cheat"), ("start_protected_game", "Easy Anti-Cheat"), ("battleye", "BattlEye"), ("beservice", "BattlEye"), ("beclient", "BattlEye"), ("vgk.sys", "Vanguard"), ("vgc.exe", "Vanguard"),
        ("vanguard", "Vanguard"), ("gameguard", "nProtect GameGuard"), ("gamemon.des", "nProtect GameGuard"), ("xigncode", "XIGNCODE3"), ("x3.xem", "XIGNCODE3"), ("punkbuster", "PunkBuster"), ("pnkbstr", "PunkBuster"),
        ("equ8", "EQU8"), ("anticheatexpert", "Anti-Cheat Expert"), ("ace-base", "Anti-Cheat Expert"), ("ace-guard", "Anti-Cheat Expert"), ("mhyprot", "its maker's own"), ("hoyokprotect", "its maker's own"), ("faceit", "FACEIT"), ("ricochet", "Ricochet"),
        ("eaanticheat", "EA anticheat"), ("nexonguard", "Nexon Game Security"), ("blackcipher", "Nexon Game Security"), ("denuvo-anti-cheat", "Denuvo Anti-Cheat"), ("anti-cheat", "one it calls that itself"), ("anticheat", "one it calls that itself"),
    ];
    let n = n.to_lowercase();
    WORDS.iter().find(|w| n.contains(w.0)).map(|w| w.1)
}

/// Steam's own guard (VAC) leaves no file in a game's folder: Valve's games that have it, and well-known ones, by their number.
const VAC: &[u32] = &[10, 20, 30, 40, 50, 60, 70, 80, 130, 240, 300, 320, 360, 440, 500, 550, 570, 620, 630, 730, 1422450, 4000, 17520, 107410, 221100, 252490, 304930, 1172470];

fn look(d: &Path, deep: u32, left: &mut u32) -> Option<&'static str> {
    let mut later = vec![];
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        *left = left.checked_sub(1)?;
        if let Some(g) = guards(&e.file_name().to_string_lossy()) {
            return Some(g);
        }
        if deep > 0 && e.file_type().is_ok_and(|t| t.is_dir()) {
            later.push(e.path());
        }
    }
    later.iter().find_map(|d| look(d, deep - 1, left))
}

/// What guards the game in these folders. A folder too big to look through counts as guarded: not known isn't "no".
pub fn guard(dirs: &[PathBuf]) -> Option<&'static str> {
    for d in dirs {
        let mut left = 200_000;
        if let Some(g) = look(d, 5, &mut left) {
            return Some(g);
        }
        if left == 0 {
            return Some("unknown: there are too many files to look through");
        }
    }
    None
}

/// The folders a game is in: what Steam says, and where the program itself is (its game's top folder, not somebody's whole home).
fn folders(a: &[String]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("STEAM_COMPAT_INSTALL_PATH").map(PathBuf::from).into_iter().collect();
    for w in a {
        let p = Path::new(w);
        let Some(f) = p.is_absolute().then(|| p.canonicalize().ok()).flatten().filter(|f| f.is_file()) else { continue };
        let all: Vec<&Path> = f.ancestors().skip(1).collect();
        // .../steamapps/common/GAME, or else the folder the program is in
        let top = all.iter().position(|d| d.file_name().is_some_and(|n| n == "common") && d.parent().is_some_and(|p| p.ends_with("steamapps"))).and_then(|i| i.checked_sub(1)).map(|i| all[i]);
        let d = top.unwrap_or(all[0]);
        if !["/", "/bin", "/usr/bin"].contains(&d.to_str().unwrap_or("/")) && !v.iter().any(|x| x == d) {
            v.push(d.into());
        }
    }
    v
}

/// Why a game doesn't get it, or what it gets.
fn decide(set: &Value, here: bool, id: Option<u32>, dirs: &[PathBuf]) -> Result<Value, String> {
    if set["games"] != true {
        return Err("it's off".into());
    }
    if !here {
        return Err("the layer isn't in this system".into());
    }
    if id.is_some_and(|i| VAC.contains(&i)) {
        return Err("it has Valve's guard against cheating".into());
    }
    if let Some(g) = guard(dirs) {
        return Err(format!("it has a guard against cheating ({g})"));
    }
    Ok(json!({"on": true, "sharedGb": share(set), "spillAt": 0.8, "keepGb": 4, "onePool": true}))
}

pub fn start(a: &[String]) -> R {
    let set = kept::read(&file()).unwrap_or_default();
    let id = std::env::var("SteamAppId").ok().and_then(|v| v.parse().ok());
    let mut c = std::process::Command::new(&a[0]);
    c.args(&a[1..]).env_remove("BRACKHORN_GAME_MEMORY").env_remove("BRACKHORN_GAME_MEMORY_SET");
    match decide(&set, Path::new(LAYER).exists(), id, &folders(a)) {
        Ok(v) => {
            eprintln!("memory: this game may use {} GB of the PC's memory once the card is full", v["sharedGb"]);
            c.env("BRACKHORN_GAME_MEMORY", "1").env("BRACKHORN_GAME_MEMORY_SET", v.to_string());
        }
        Err(e) => {
            eprintln!("memory: this game uses the card's memory only: {e}");
            // (also when something above it asked for the layer)
            c.env("BRACKHORN_GAME_MEMORY_OFF", "1");
        }
    }
    Err(format!("{}: {}", a[0], c.exec()))
}

const _: () = assert!(GB == 1 << 30);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_guarded_game_never_gets_it() {
        let d = std::env::temp_dir().join(format!("bm-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let on = json!({"games": true, "gamesGb": 12});
        let game = d.join("steamapps/common/Red Arena");
        std::fs::create_dir_all(game.join("Binaries/Win64")).unwrap();
        let exe = game.join("Binaries/Win64/RedArena.exe");
        std::fs::write(&exe, "").unwrap();
        let dirs = folders(&["/bin/proton".into(), "waitforexitandrun".into(), exe.to_string_lossy().into()]);
        assert_eq!(dirs, [game.canonicalize().unwrap()], "the whole game, not only where its program is");
        assert_eq!(decide(&on, true, None, &dirs).unwrap()["sharedGb"], 12);
        assert!(decide(&json!({}), true, None, &dirs).is_err() && decide(&on, false, None, &dirs).is_err());
        assert!(decide(&on, true, Some(730), &dirs).is_err());
        for (f, who) in [("EasyAntiCheat/easyanticheat_x64.so", "Easy Anti-Cheat"), ("Engine/Extras/BattlEye/BEService_x64.exe", "BattlEye"), ("vgk.sys", "Vanguard")] {
            let f = game.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, "").unwrap();
            assert!(decide(&on, true, None, &dirs).unwrap_err().contains(who), "{who}");
            std::fs::remove_dir_all(game.join(f.strip_prefix(&game).unwrap().components().next().unwrap())).or_else(|_| std::fs::remove_file(&f)).unwrap();
        }
        assert!(decide(&on, true, None, &dirs).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }
}
