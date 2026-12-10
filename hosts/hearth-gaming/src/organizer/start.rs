//! What is checked and put right just before a game starts through the organizer, and tidied when it ends. Each is
//! from the owner's Tuxborn test on his PC (Dec 8, 2026; hearth-workspace
//! hearth/research/2026-12-08-mods-tuxborn-test):
//!
//! - Community Shaders can't compile its shaders with Proton's built-in d3dcompiler_47.dll (3,437 failures): when
//!   the list has it, Microsoft's own one is put next to the game ([`shader_compiler`]).
//! - A drive letter in the prefix that points at a drive that isn't plugged in (a systemd automount) stalled a start
//!   for four minutes: such links are set aside before a start and put back when the drive is there
//!   ([`drive_links`]). Never by looking at the folder itself: that is what waits.
//! - The list's resolution was 2560x1440 on a 3840x2160 screen, so the game sat in a corner ([`resolution`]).

use super::{vfs, Instance};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ drives that aren't plugged in

/// /proc/mounts writes a space in a path as \040 (and tab, newline, backslash the same way).
fn unescape(s: &str) -> String {
    s.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\")
}

/// Is `target` on a drive that isn't there: the mount that holds it (the longest mount point that is the path or a
/// folder above it; the last such line wins, as the kernel stacks them) is only the automounter's own waiting place
/// (autofs) with nothing mounted on it. `mounts` is /proc/mounts' text. The path itself is never touched.
pub fn unplugged(target: &Path, mounts: &str) -> bool {
    let mut best: Option<(usize, bool)> = None;
    for l in mounts.lines() {
        let mut f = l.split(' ');
        let (Some(_dev), Some(at), Some(kind)) = (f.next(), f.next(), f.next()) else { continue };
        let at = unescape(at);
        if !target.starts_with(Path::new(&at)) { continue; }
        let depth = Path::new(&at).components().count();
        if best.map(|(d, _)| depth >= d).unwrap_or(true) { best = Some((depth, kind == "autofs")); }
    }
    best.map(|(_, waiting)| waiting).unwrap_or(false)
}

fn aside_dir(prefix: &Path) -> PathBuf { prefix.join("dosdevices").join(".hearth-unplugged") }

/// Before a start: drive letters (not c: or z:) whose folder is on a drive that isn't plugged in are set aside
/// (the link is removed and what it pointed at is kept in dosdevices/.hearth-unplugged/<letter>), and ones set aside
/// earlier whose drive is back are put back. Returns (set aside, put back), as "d: → /var/mnt/games".
pub fn drive_links(prefix: &Path, mounts: &str) -> (Vec<String>, Vec<String>) {
    let dos = prefix.join("dosdevices");
    let (mut aside, mut back) = (Vec::new(), Vec::new());
    let keep = aside_dir(prefix);
    // put back first, so a drive that was plugged in again is there for this start
    if let Ok(rd) = std::fs::read_dir(&keep) {
        for e in rd.flatten() {
            let letter = e.file_name().to_string_lossy().to_string();
            let Ok(target) = std::fs::read_to_string(e.path()) else { continue };
            let target = PathBuf::from(target.trim());
            if unplugged(&target, mounts) { continue; }
            let link = dos.join(&letter);
            // symlink_metadata reads the link's own record, never what it points at
            if std::fs::symlink_metadata(&link).is_ok() { let _ = std::fs::remove_file(e.path()); continue; }
            #[cfg(unix)]
            if std::os::unix::fs::symlink(&target, &link).is_ok() {
                let _ = std::fs::remove_file(e.path());
                back.push(format!("{letter} → {}", target.display()));
            }
        }
    }
    let Ok(rd) = std::fs::read_dir(&dos) else { return (aside, back) };
    for e in rd.flatten() {
        let letter = e.file_name().to_string_lossy().to_string();
        let b = letter.as_bytes();
        // only plain drive letters ("d:"), never c: (the prefix's own disk), z: (the whole PC) or a device ("d::")
        if b.len() != 2 || b[1] != b':' || !b[0].is_ascii_alphabetic() || matches!(b[0].to_ascii_lowercase(), b'c' | b'z') { continue; }
        let Ok(target) = std::fs::read_link(e.path()) else { continue };
        if !target.is_absolute() || !unplugged(&target, mounts) { continue; }
        if std::fs::create_dir_all(&keep).is_err() || crate::util::write_atomic(&keep.join(&letter), target.to_string_lossy().as_bytes()).is_err() { continue; }
        if std::fs::remove_file(e.path()).is_ok() { aside.push(format!("{letter} → {}", target.display())); } else { let _ = std::fs::remove_file(keep.join(&letter)); }
    }
    aside.sort();
    back.sort();
    (aside, back)
}

// ------------------------------------------------------------------ Community Shaders' compiler

/// Is this DLL one of Wine's own (Proton's built-in stand-ins say so near the start of the file)?
pub fn wine_builtin(dll: &Path) -> bool {
    use std::io::Read;
    let mut head = vec![0u8; 4096];
    let n = std::fs::File::open(dll).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    let head = &head[..n];
    let has = |needle: &[u8]| head.windows(needle.len()).any(|w| w == needle);
    has(b"Wine builtin DLL") || has(b"Wine placeholder DLL")
}

const COMPILER: &str = "d3dcompiler_47.dll";
/// Plugins that compile shaders while the game runs and need Microsoft's compiler (in a mod's SKSE/Plugins or F4SE/Plugins).
const NEEDS_COMPILER: &[&str] = &["SKSE/Plugins/CommunityShaders.dll", "F4SE/Plugins/CommunityShaders.dll"];

/// What stands with the shader compiler for this instance.
#[derive(Debug, Clone, PartialEq)]
pub enum Compiler {
    /// Nothing in the list needs it.
    NotNeeded,
    /// Microsoft's is already next to the game.
    There(PathBuf),
    /// It's needed and the list brings one (here): it can be put next to the game.
    CanAdd(PathBuf),
    /// It's needed and there's none to use.
    Missing,
}

pub fn shader_compiler(inst: &Instance) -> Compiler {
    let Some(game) = inst.game_dir.as_ref().filter(|g| g.is_dir()) else { return Compiler::NotNeeded };
    let sources = inst.sources().unwrap_or_default();
    if !sources.iter().any(|s| NEEDS_COMPILER.iter().any(|rel| vfs::ci_resolve(&s.dir, rel).map(|p| p.is_file()).unwrap_or(false))) { return Compiler::NotNeeded; }
    let real = |p: &PathBuf| p.is_file() && !wine_builtin(p) && std::fs::metadata(p).map(|m| m.len() > 1_000_000).unwrap_or(false);
    if let Some(p) = vfs::ci_find(game, COMPILER).filter(real) { return Compiler::There(p); }
    // the list's own copy: Wabbajack lists keep one in dlls/ (MO2's), a mod may bring one for the game's folder
    let mut places: Vec<PathBuf> = vec![inst.dir.join("dlls"), inst.dir.clone()];
    for s in sources.iter().rev() { places.push(s.dir.join("Root")); places.push(s.dir.clone()); }
    match places.iter().filter_map(|d| vfs::ci_find(d, COMPILER)).find(real) {
        Some(p) => Compiler::CanAdd(p),
        None => Compiler::Missing,
    }
}

/// Before a start: puts Microsoft's compiler next to the game when the list needs it and has it. Says what it did
/// (or what's missing) in words for the log and the answer.
pub fn ensure_shader_compiler(inst: &Instance) -> Option<String> {
    match shader_compiler(inst) {
        Compiler::NotNeeded | Compiler::There(_) => None,
        Compiler::CanAdd(from) => {
            let to = inst.game_dir.as_ref()?.join(COMPILER);
            match std::fs::copy(&from, &to) {
                Ok(_) => Some(format!("Community Shaders needs Microsoft's {COMPILER}: put the list's own copy next to the game ({} → {}).", from.display(), to.display())),
                Err(e) => Some(format!("Community Shaders needs Microsoft's {COMPILER}, and the list's copy couldn't be put next to the game ({e}): its shaders may fail to compile.")),
            }
        }
        Compiler::Missing => Some(format!("Community Shaders needs Microsoft's {COMPILER} and this list doesn't bring one: its shaders will fail to compile until one is put next to the game.")),
    }
}

// ------------------------------------------------------------------ the game's resolution

/// The game's prefs file the profile uses: the profile's own when it has one, else the one in Documents/My Games.
pub fn prefs_file(inst: &Instance) -> Option<PathBuf> {
    let name = inst.kind.inis.iter().find(|n| n.to_lowercase().contains("prefs"))?;
    if let Some(p) = vfs::ci_find(&inst.profile_dir(), name).filter(|p| p.is_file()) { return Some(p); }
    let user = inst.prefix_user()?;
    vfs::ci_find(&vfs::ci_join(&user, &format!("Documents/My Games/{}", inst.kind.folder)), name).filter(|p| p.is_file())
}

fn key_of(line: &str) -> Option<(String, &str)> {
    let (k, v) = line.split_once('=')?;
    Some((k.trim().to_lowercase(), v.trim()))
}

/// The width and height a prefs file asks for (iSize W, iSize H under [Display]).
pub fn resolution(text: &str) -> Option<(u32, u32)> {
    let (mut w, mut h) = (None, None);
    for l in text.lines() {
        match key_of(l) {
            Some((k, v)) if k == "isize w" => w = v.parse().ok(),
            Some((k, v)) if k == "isize h" => h = v.parse().ok(),
            _ => {}
        }
    }
    Some((w?, h?))
}

/// The same file asking for `w` x `h`: only those two lines change, everything else (order, spacing, line ends) stays.
pub fn with_resolution(text: &str, w: u32, h: u32) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for l in text.split_inclusive('\n') {
        let body = l.trim_end_matches(['\r', '\n']);
        let end = &l[body.len()..];
        let new = match key_of(body) {
            Some((k, _)) if k == "isize w" => Some(w),
            Some((k, _)) if k == "isize h" => Some(h),
            _ => None,
        };
        match new {
            Some(n) => { out.push_str(body.split_once('=').map(|(k, _)| k).unwrap_or(body)); out.push('='); out.push_str(&n.to_string()); out.push_str(end); }
            None => out.push_str(l),
        }
    }
    out
}

/// This screen's size in real pixels, when it can be told.
#[cfg(target_os = "linux")]
pub fn screen() -> Option<(u32, u32)> {
    let s = hearth_core::display::read(hearth_core::display::detect()?, 100)?;
    s.current.map(|(w, h, _)| (w, h)).or(s.preferred).filter(|(w, h)| *w >= 640 && *h >= 480)
}
#[cfg(not(target_os = "linux"))]
pub fn screen() -> Option<(u32, u32)> { None }

/// Where the instance's choice is kept: "match" (follow this screen at every start) or "keep" (leave the list's).
fn mode_file(inst: &Instance) -> PathBuf { inst.hearth_dir().join("resolution-mode") }
pub fn resolution_mode(inst: &Instance) -> String {
    std::fs::read_to_string(mode_file(inst)).map(|s| s.trim().to_string()).ok().filter(|s| s == "match" || s == "keep").unwrap_or_default()
}

/// What the game is set to and what the screen is.
pub fn resolution_status(inst: &Instance, screen: Option<(u32, u32)>) -> Value {
    let file = prefs_file(inst);
    let game = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| resolution(&t));
    let pair = |p: Option<(u32, u32)>| p.map(|(w, h)| json!({"width": w, "height": h})).unwrap_or(Value::Null);
    json!({"file": file, "game": pair(game), "screen": pair(screen), "matches": match (game, screen) { (Some(g), Some(s)) => json!(g == s), _ => Value::Null }, "mode": resolution_mode(inst)})
}

/// Sets the game's resolution in its prefs file. The file as it was is kept once, beside it
/// (`<name>.before-hearth`), so the list's own setting can always be put back.
pub fn set_resolution(inst: &Instance, w: u32, h: u32) -> Result<PathBuf, String> {
    if !(640..=16384).contains(&w) || !(480..=16384).contains(&h) { return Err("That isn't a screen size (like 3840x2160).".into()); }
    let file = prefs_file(inst).ok_or("The game's prefs file isn't there yet: start the game once first.")?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("The game's prefs file couldn't be read ({e}); nothing was changed."))?;
    if resolution(&text).is_none() { return Err("The game's prefs file has no size in it (iSize W, iSize H); nothing was changed.".into()); }
    let new = with_resolution(&text, w, h);
    if new == text { return Ok(file); }
    let before = file.with_file_name(format!("{}.before-hearth", file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    if !before.exists() { std::fs::write(&before, &text).map_err(|e| format!("A copy of the prefs file couldn't be kept ({e}); nothing was changed."))?; }
    crate::util::write_atomic(&file, new.as_bytes()).map_err(|e| format!("The prefs file couldn't be written ({e}); it is as it was."))?;
    Ok(file)
}

/// "match" or "keep", remembered for this instance; "match" also sets it now.
pub fn set_resolution_mode(inst: &Instance, mode: &str, screen: Option<(u32, u32)>) -> Result<Value, String> {
    if mode != "match" && mode != "keep" { return Err("Say match (follow this screen) or keep (leave the list's size).".into()); }
    if mode == "match" {
        let (w, h) = screen.ok_or("This screen's size couldn't be told here, so nothing was changed. Give the size instead, like 3840x2160.")?;
        set_resolution(inst, w, h)?;
    }
    std::fs::create_dir_all(inst.hearth_dir()).map_err(|e| e.to_string())?;
    crate::util::write_atomic(&mode_file(inst), mode.as_bytes()).map_err(|e| e.to_string())?;
    Ok(resolution_status(inst, screen))
}

/// Before a start, when the instance follows the screen: the game's size is set to it. Says what changed.
pub fn follow_screen(inst: &Instance, screen: Option<(u32, u32)>) -> Option<String> {
    if resolution_mode(inst) != "match" { return None; }
    let (w, h) = screen?;
    let was = prefs_file(inst).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| resolution(&t))?;
    if was == (w, h) { return None; }
    match set_resolution(inst, w, h) {
        Ok(_) => Some(format!("The game's size was {}x{}; set to this screen's {w}x{h} (this game follows the screen).", was.0, was.1)),
        Err(e) => Some(format!("The game's size couldn't be set to this screen's: {e}")),
    }
}

/// A line for the instance's warnings when the game's size isn't the screen's and nothing was chosen yet.
pub fn resolution_warning(inst: &Instance, screen: Option<(u32, u32)>) -> Option<String> {
    if !resolution_mode(inst).is_empty() { return None; }
    let (w, h) = screen?;
    let (gw, gh) = prefs_file(inst).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| resolution(&t))?;
    if (gw, gh) == (w, h) { return None; }
    Some(format!("The game is set to {gw}x{gh} and this screen is {w}x{h}, so it won't fill the screen. Match my screen sets it to {w}x{h}."))
}

// ------------------------------------------------------------------ after the game ends

/// The newest crash log the game's script extender wrote since `since` (Documents/My Games/<game>/SKSE or F4SE,
/// crash-*.log).
pub fn crash_log(inst: &Instance, since: std::time::SystemTime) -> Option<PathBuf> {
    let user = inst.prefix_user()?;
    let mg = vfs::ci_join(&user, &format!("Documents/My Games/{}", inst.kind.folder));
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for sub in ["SKSE", "F4SE", "NVSE", "OBSE", "SFSE", ""] {
        let dir = if sub.is_empty() { mg.clone() } else { match vfs::ci_find(&mg, sub) { Some(d) => d, None => continue } };
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !(n.starts_with("crash-") && n.ends_with(".log")) { continue; }
            let Ok(at) = e.metadata().and_then(|m| m.modified()) else { continue };
            if at >= since && newest.as_ref().map(|(t, _)| at > *t).unwrap_or(true) { newest = Some((at, e.path())); }
        }
    }
    newest.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "/dev/nvme0n1p3 / ext4 rw 0 0\n\
systemd-1 /var/mnt/games-Games autofs rw,relatime,fd=60 0 0\n\
systemd-1 /var/mnt/My\\040Drive autofs rw,relatime 0 0\n\
/dev/sda1 /var/mnt/My\\040Drive ext4 rw 0 0\n\
/dev/nvme1n1p1 /var/mnt/fast btrfs rw 0 0\n";

    #[test]
    fn a_drive_that_isnt_plugged_in_is_told_from_the_mount_list_alone() {
        // the owner's: a USB drive's automount with nothing on it
        assert!(unplugged(Path::new("/var/mnt/games-Games"), MOUNTS));
        assert!(unplugged(Path::new("/var/mnt/games-Games/SteamLibrary/steamapps"), MOUNTS));
        // the same kind of automount with the drive there (the real disk's line comes after the automounter's)
        assert!(!unplugged(Path::new("/var/mnt/My Drive/Games"), MOUNTS));
        assert!(!unplugged(Path::new("/var/mnt/fast"), MOUNTS));
        assert!(!unplugged(Path::new("/home/chris"), MOUNTS));
        assert!(!unplugged(Path::new("/var/mnt/games-Games-2"), MOUNTS), "a folder that only starts with the same letters is another folder");
        assert!(!unplugged(Path::new("/anything"), ""), "no mount list: nothing is called unplugged");
    }

    #[cfg(unix)]
    #[test]
    fn drive_letters_for_unplugged_drives_are_set_aside_and_put_back() {
        let t = std::env::temp_dir().join(format!("hearth-start-drives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let dos = t.join("pfx/dosdevices");
        std::fs::create_dir_all(&dos).unwrap();
        let link = |n: &str, to: &str| std::os::unix::fs::symlink(to, dos.join(n)).unwrap();
        link("c:", "../drive_c");
        link("z:", "/");
        link("d:", "/var/mnt/games-Games");
        link("e:", "/var/mnt/fast");
        link("d::", "/dev/sdb1");
        let (aside, back) = drive_links(&t.join("pfx"), MOUNTS);
        assert_eq!(aside, vec!["d: → /var/mnt/games-Games".to_string()]);
        assert!(back.is_empty());
        assert!(std::fs::symlink_metadata(dos.join("d:")).is_err(), "the link that would stall the start is gone");
        for kept in ["c:", "z:", "e:", "d::"] { assert!(std::fs::symlink_metadata(dos.join(kept)).is_ok(), "{kept} is left alone"); }
        assert_eq!(std::fs::read_to_string(dos.join(".hearth-unplugged/d:")).unwrap(), "/var/mnt/games-Games");
        // still unplugged: nothing more happens
        assert_eq!(drive_links(&t.join("pfx"), MOUNTS), (vec![], vec![]));
        // plugged in again: it's put back exactly
        let plugged = format!("{MOUNTS}/dev/sdb1 /var/mnt/games-Games ext4 rw 0 0\n");
        let (aside, back) = drive_links(&t.join("pfx"), &plugged);
        assert!(aside.is_empty());
        assert_eq!(back, vec!["d: → /var/mnt/games-Games".to_string()]);
        assert_eq!(std::fs::read_link(dos.join("d:")).unwrap(), PathBuf::from("/var/mnt/games-Games"));
        assert!(!dos.join(".hearth-unplugged/d:").exists());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn only_the_two_size_lines_of_a_prefs_file_change() {
        let text = "[Display]\r\nbBorderless=1\r\nbFull Screen=0\r\niSize H=1440\r\niSize W = 2560\r\nfGamma=1.0000\r\n[General]\r\nsLanguage=ENGLISH";
        assert_eq!(resolution(text), Some((2560, 1440)));
        let new = with_resolution(text, 3840, 2160);
        assert_eq!(new, "[Display]\r\nbBorderless=1\r\nbFull Screen=0\r\niSize H=2160\r\niSize W =3840\r\nfGamma=1.0000\r\n[General]\r\nsLanguage=ENGLISH");
        assert_eq!(resolution(&new), Some((3840, 2160)));
        assert_eq!(with_resolution(&new, 3840, 2160), new, "already right: untouched");
        assert_eq!(resolution("[Display]\niSize W=1920\n"), None, "half a size is no size");
    }

    #[test]
    fn wines_own_stand_in_isnt_microsofts_compiler() {
        let t = std::env::temp_dir().join(format!("hearth-start-dll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let mut wine = b"MZ\x90\x00".to_vec();
        wine.extend_from_slice(&[0u8; 60]);
        wine.extend_from_slice(b"Wine builtin DLL\0");
        std::fs::write(t.join("wine.dll"), &wine).unwrap();
        std::fs::write(t.join("ms.dll"), b"MZ\x90\x00This program cannot be run in DOS mode.").unwrap();
        assert!(wine_builtin(&t.join("wine.dll")));
        assert!(!wine_builtin(&t.join("ms.dll")));
        assert!(!wine_builtin(&t.join("nothing.dll")));
        let _ = std::fs::remove_dir_all(&t);
    }
}
