//! Games told the real amount (board 02): on shared memory, a game sees only the BIOS's small slice as "the VRAM",
//! picks Low or refuses to start. Mesa's own per-game setting (radv_enable_unified_heap_on_apu) makes the graphics
//! report the whole amount it may use. Hearth Memory writes it for the games you fix into your own ~/.drirc, which
//! Mesa reads for you alone: no root, nothing on the system, and taking a game off puts its line back as it was.
//!
//! Only Hearth Memory's own block in ~/.drirc is ever changed (between its two marker lines); anything else in the file
//! stays exactly as it is, a copy of the file is kept as ~/.drirc.bak first, and a file that can't be read as a driconf
//! file is never written over.

use crate::look::{gbw, home, letters, Game};
use std::path::{Path, PathBuf};

const BEGIN: &str = "<!-- Hearth Memory: games told the real amount (made by Hearth Memory; it changes only these lines) -->";
const END: &str = "<!-- Hearth Memory: end -->";

pub fn drirc() -> PathBuf {
    std::env::var_os("HEARTH_DRIRC").map(PathBuf::from).unwrap_or_else(|| home().join(".drirc"))
}

/// Steam's library folders.
pub fn libraries() -> Vec<PathBuf> {
    let steam = home().join(".local/share/Steam");
    let mut out = vec![steam.join("steamapps")];
    let vdf = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    for l in vdf.lines() {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix("\"path\"") {
            let p = rest.trim().trim_matches('"').replace("\\\\", "\\");
            let s = PathBuf::from(p).join("steamapps");
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

fn acf_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix(&format!("\"{key}\""))?;
        Some(rest.trim().trim_matches('"').to_string())
    })
}

pub fn steam_name(appid: &str) -> Option<String> {
    for lib in libraries() {
        if let Ok(t) = std::fs::read_to_string(lib.join(format!("appmanifest_{appid}.acf"))) {
            return acf_value(&t, "name");
        }
    }
    None
}

/// The game's own program: the biggest .exe in its folder that isn't an installer, a launcher's helper or a crash
/// reporter (a game's folder is read two levels down, no more).
pub fn main_exe(dir: &Path) -> Option<String> {
    const SKIP: &[&str] = &["unins", "setup", "redist", "crash", "report", "launcher", "helper", "vc_", "dxsetup", "ue4prereq", "easyanticheat", "be_service", "dotnet", "install", "update"];
    let mut best: Option<(u64, String)> = None;
    let mut stack = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                if depth < 2 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            let n = e.file_name().to_string_lossy().to_string();
            let low = n.to_lowercase();
            if !low.ends_with(".exe") || SKIP.iter().any(|s| low.contains(s)) {
                continue;
            }
            if best.as_ref().map(|b| md.len() > b.0).unwrap_or(true) {
                best = Some((md.len(), n));
            }
        }
    }
    best.map(|b| b.1)
}

/// Hearth Memory's lines in ~/.drirc: (exe, game's name) for each fixed game.
pub fn fixed_now() -> Vec<(String, String)> {
    let t = std::fs::read_to_string(drirc()).unwrap_or_default();
    let Some(a) = t.find(BEGIN) else { return Vec::new() };
    let Some(b) = t[a..].find(END) else { return Vec::new() };
    let block = &t[a..a + b];
    block
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if !l.starts_with("<application") {
                return None;
            }
            let attr = |k: &str| -> Option<String> {
                let i = l.find(&format!("{k}=\""))? + k.len() + 2;
                let j = l[i..].find('"')? + i;
                Some(unescape(&l[i..j]))
            };
            Some((attr("executable")?, attr("name").unwrap_or_default()))
        })
        .collect()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The block for these games (exe, name).
fn block(games: &[(String, String)]) -> String {
    let mut s = format!("{BEGIN}\n<device driver=\"radv\">\n");
    for (exe, name) in games {
        s.push_str(&format!("<application name=\"{}\" executable=\"{}\">\n<option name=\"radv_enable_unified_heap_on_apu\" value=\"true\" />\n</application>\n", escape(name), escape(exe)));
    }
    s.push_str(&format!("</device>\n{END}\n"));
    s
}

/// ~/.drirc with Hearth Memory's block made `games` (no block when there are none), everything else as it was.
/// Err when the file is there but isn't a driconf file this can safely change.
pub fn with_games(old: Option<&str>, games: &[(String, String)]) -> Result<String, String> {
    let new_block = if games.is_empty() { String::new() } else { block(games) };
    let Some(t) = old.filter(|t| !t.trim().is_empty()) else {
        return Ok(if games.is_empty() { String::new() } else { format!("<?xml version=\"1.0\" standalone=\"yes\"?>\n<driconf>\n{new_block}</driconf>\n") });
    };
    if let Some(a) = t.find(BEGIN) {
        let Some(b) = t[a..].find(END) else { return Err("~/.drirc has Hearth Memory's first marker line but not its last".into()) };
        let after = &t[a + b + END.len()..];
        let after = after.strip_prefix('\n').unwrap_or(after);
        return Ok(format!("{}{}{}", &t[..a], new_block, after));
    }
    let Some(close) = t.rfind("</driconf>") else { return Err("~/.drirc isn't a driconf file Hearth Memory can add to (it has no </driconf>), so it was left as it is".into()) };
    Ok(format!("{}{}{}", &t[..close], new_block, &t[close..]))
}

/// A game on or off the list (pressed by you).
pub fn set(exe: &str, name: &str, on: bool) -> Result<(), String> {
    let path = drirc();
    let old = std::fs::read_to_string(&path).ok();
    let mut games = fixed_now();
    games.retain(|g| g.0 != exe);
    if on {
        games.push((exe.to_string(), name.to_string()));
    }
    let new = with_games(old.as_deref(), &games)?;
    if let Some(o) = &old {
        let _ = std::fs::write(path.with_extension("bak"), o);
    }
    if new.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    hearth_ui::settings_file::write_text(&path, &new).map(|_| ()).map_err(|e| e.to_string())
}

/// The installed games, with what each sees now (bios: the slice games mistake for the VRAM; limit: what graphics
/// may use).
pub fn list((bios, limit): (u64, u64)) -> Vec<Game> {
    let fixed = fixed_now();
    let mut out = Vec::new();
    for lib in libraries() {
        for e in std::fs::read_dir(&lib).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(id) = n.strip_prefix("appmanifest_").and_then(|x| x.strip_suffix(".acf")) else { continue };
            let t = std::fs::read_to_string(e.path()).unwrap_or_default();
            let (Some(name), Some(dir)) = (acf_value(&t, "name"), acf_value(&t, "installdir")) else { continue };
            // Steam's own tools (Proton, runtimes) aren't games
            if name.starts_with("Proton") || name.starts_with("Steam Linux Runtime") || name.starts_with("Steamworks") {
                continue;
            }
            let Some(exe) = main_exe(&lib.join("common").join(&dir)) else { continue };
            let on = fixed.iter().any(|f| f.0 == exe);
            out.push(Game {
                appid: id.into(),
                letters: letters(&name),
                before: format!("saw {} of VRAM", gbw(bios)),
                now: if on { format!("now sees {}", gbw(limit)) } else { format!("would see {}", gbw(limit)) },
                name,
                exe,
                fixed: on,
                fine: false,
            });
        }
    }
    out.sort_by(|a, b| b.fixed.cmp(&a.fixed).then(a.name.cmp(&b.name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file() {
        let t = with_games(None, &[("eldenring.exe".into(), "Elden Ring".into())]).unwrap();
        assert!(t.contains("<driconf>") && t.contains("radv_enable_unified_heap_on_apu") && t.contains("eldenring.exe"));
    }

    #[test]
    fn someone_elses_lines_stay() {
        let old = "<driconf>\n<device driver=\"radeonsi\"><application name=\"X\" executable=\"x\"><option name=\"y\" value=\"1\"/></application></device>\n</driconf>\n";
        let t = with_games(Some(old), &[("a.exe".into(), "A & B".into())]).unwrap();
        assert!(t.contains("radeonsi") && t.contains("A &amp; B"));
        // taking it off again gives back the file as it was
        let back = with_games(Some(&t), &[]).unwrap();
        assert_eq!(back, old);
    }

    #[test]
    fn a_file_it_cant_change_is_left() {
        assert!(with_games(Some("not xml at all"), &[("a.exe".into(), "A".into())]).is_err());
    }

    #[test]
    fn exe_heuristic() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("unins000.exe"), vec![0u8; 5000]).unwrap();
        std::fs::create_dir(d.path().join("Game")).unwrap();
        std::fs::write(d.path().join("Game/eldenring.exe"), vec![0u8; 3000]).unwrap();
        std::fs::write(d.path().join("Game/start_protected_game.exe"), vec![0u8; 100]).unwrap();
        assert_eq!(main_exe(d.path()).as_deref(), Some("eldenring.exe"));
    }
}
