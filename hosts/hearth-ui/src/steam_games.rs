//! An app in Game Mode as a non-Steam game (the Hearth Store's AppImages, "Put them in Game Mode", mockup
//! hearth-store-one-store/store-8): Steam's own shortcuts.vdf for each person who uses Steam here, only while Steam is
//! closed (it writes its list over ours as it closes, and Hearth never closes it by itself), never a sign-in or an
//! account (red flag 6). A list that can't be read is never written over (red flag 9's rule).

use crate::steam_vdf::{self as vdf, Node};
use std::path::PathBuf;

/// Steam's own folder: the system Steam's, else Flathub's.
pub fn root() -> Option<PathBuf> {
    let h = crate::paths::home();
    [h.join(".local/share/Steam"), h.join(".steam/steam"), h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")].into_iter().find(|p| p.join("userdata").is_dir())
}

/// The people who use Steam here (their userdata folders).
pub fn users() -> Vec<String> {
    let Some(r) = root() else { return Vec::new() };
    let mut v: Vec<String> = std::fs::read_dir(r.join("userdata")).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !n.is_empty() && n != "0" && n.chars().all(|c| c.is_ascii_digit()))
        .collect();
    v.sort();
    v
}

/// Is Steam running? (HEARTH_STEAM_RUNNING=1/0 for CI's pictures.)
pub fn running() -> bool {
    if let Ok(v) = std::env::var("HEARTH_STEAM_RUNNING") {
        return v == "1";
    }
    let Ok(rd) = std::fs::read_dir("/proc") else { return false };
    rd.flatten().any(|e| {
        let n = e.file_name();
        n.to_string_lossy().chars().all(|c| c.is_ascii_digit()) && std::fs::read_to_string(e.path().join("comm")).map(|c| c.trim() == "steam").unwrap_or(false)
    })
}

/// How adding went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// In this many people's lists.
    Done(usize),
    /// Steam is open: added the next time it's closed (the caller keeps it waiting).
    Waiting,
    /// No Steam on this PC.
    NoSteam,
}

/// One shortcut as Steam writes them.
pub fn entry(name: &str, exe: &str, icon: &str, tags: &[&str]) -> (u32, Node) {
    let exe_q = format!("\"{}\"", exe.trim_matches('"'));
    let id = vdf::shortcut_id(&exe_q, name);
    let start = std::path::Path::new(exe.trim_matches('"')).parent().map(|p| format!("\"{}\"", p.display())).unwrap_or_default();
    let tags = Node::Map(tags.iter().enumerate().map(|(i, t)| (i.to_string(), Node::Str(t.to_string()))).collect());
    let n = Node::Map(vec![
        ("appid".into(), Node::Int(id as i32)),
        ("AppName".into(), Node::Str(name.to_string())),
        ("Exe".into(), Node::Str(exe_q)),
        ("StartDir".into(), Node::Str(start)),
        ("icon".into(), Node::Str(icon.to_string())),
        ("ShortcutPath".into(), Node::Str(String::new())),
        ("LaunchOptions".into(), Node::Str(String::new())),
        ("IsHidden".into(), Node::Int(0)),
        ("AllowDesktopConfig".into(), Node::Int(1)),
        ("AllowOverlay".into(), Node::Int(1)),
        ("OpenVR".into(), Node::Int(0)),
        ("Devkit".into(), Node::Int(0)),
        ("DevkitGameID".into(), Node::Str(String::new())),
        ("DevkitOverrideAppID".into(), Node::Int(0)),
        ("LastPlayTime".into(), Node::Int(0)),
        ("FlatpakAppID".into(), Node::Str(String::new())),
        ("tags".into(), tags),
    ]);
    (id, n)
}

/// Puts (or replaces) one shortcut in a list, or takes it out (`add` false); the list's entries numbered again.
pub fn put(root: &mut Node, id: u32, node: Option<Node>) -> Result<(), String> {
    let Node::Map(top) = root else { return Err("Steam's list isn't a list".into()) };
    if !top.iter().any(|(k, _)| k == "shortcuts") {
        top.push(("shortcuts".into(), Node::Map(vec![])));
    }
    let list = top.iter_mut().find(|(k, _)| k == "shortcuts").map(|x| &mut x.1).ok_or("no list")?;
    let Node::Map(entries) = list else { return Err("Steam's list isn't a list".into()) };
    let mut kept: Vec<Node> = entries.drain(..).map(|x| x.1).filter(|n| n.int("appid").map(|i| i as u32) != Some(id)).collect();
    if let Some(n) = node {
        kept.push(n);
    }
    *entries = kept.into_iter().enumerate().map(|(i, n)| (i.to_string(), n)).collect();
    Ok(())
}

fn change(name: &str, exe: &str, icon: &str, add: bool) -> Result<Added, String> {
    let users = users();
    if users.is_empty() {
        return Ok(Added::NoSteam);
    }
    if running() {
        return Ok(Added::Waiting);
    }
    let Some(r) = root() else { return Ok(Added::NoSteam) };
    let (id, node) = entry(name, exe, icon, &["Hearth Store"]);
    let mut n = 0;
    for u in users {
        let file = r.join("userdata").join(&u).join("config/shortcuts.vdf");
        let mut list = match std::fs::read(&file) {
            Ok(b) => vdf::read_binary(&b).map_err(|e| format!("Steam's list of games couldn't be read ({e}), so nothing was changed"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vdf::read_binary(b"")?,
            Err(e) => return Err(e.to_string()),
        };
        put(&mut list, id, add.then(|| node.clone()))?;
        let bytes = vdf::write_binary(&list);
        if !vdf::valid(&bytes) {
            return Err("Steam's new list didn't check, so nothing was written".into());
        }
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        crate::settings_file::write_bytes(&file, &bytes, vdf::valid).map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(Added::Done(n))
}

/// Adds an app to Game Mode (every Steam user here), unless Steam is open (then Waiting: nothing written).
pub fn add(name: &str, exe: &str, icon: &str) -> Result<Added, String> {
    change(name, exe, icon, true)
}

/// Takes it out again (only that shortcut: the same name and program).
pub fn remove(name: &str, exe: &str) -> Result<Added, String> {
    change(name, exe, "", false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_put_in_once_and_taken_out() {
        let mut list = vdf::read_binary(b"").unwrap();
        let (id, n) = entry("Kdenlive", "/home/a/Applications/kdenlive.AppImage", "", &["Hearth Store"]);
        put(&mut list, id, Some(n.clone())).unwrap();
        put(&mut list, id, Some(n)).unwrap();
        assert_eq!(list.get("shortcuts").unwrap().entries().len(), 1, "added again replaces it");
        let b = vdf::write_binary(&list);
        assert!(vdf::valid(&b));
        put(&mut list, id, None).unwrap();
        assert_eq!(list.get("shortcuts").unwrap().entries().len(), 0);
    }
}
