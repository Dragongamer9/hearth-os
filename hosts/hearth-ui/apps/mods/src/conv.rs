//! Whole-game conversions (the approved board docs/mockups/mods-conversions/01-conversions.png, checklist
//! docs/mockups/checklists/mods-conversions.md): one Fallout played inside another.
//!
//! - Tale of Two Wastelands (the TTW team): Fallout 3 and New Vegas as one game in New Vegas. The TTW file (.mpi)
//!   comes from mod.pub with a free account (caught from Hearth Browser's downloads); Hearth's Linux installer
//!   (ttw-installer: SulfurNitride's ttw_linux_installer, GPL-3, built from its pinned source with the Mod Manager's
//!   Store part) builds it from your own two games into a New Vegas instance of its own ("Tale of Two Wastelands").
//! - Fallout 34 (Cobalt): Fallout 3 and New Vegas rebuilt in Fallout 4. Cobalt's installer is hosted with his
//!   permission on hearth-os's `mods-fallout34` release (checked by SHA-256 below); it runs silently under Proton in
//!   Fallout 4's own prefix, with your three games' mods laid over them, into a mod of its own ("Fallout 34") in your
//!   Fallout 4 instance, switched on only in a profile of its own ("Fallout 34", with its own saves).
//!
//! The long part runs in a process of its own (`hearth-mods --conversion ttw|f34`, under systemd-inhibit so the PC
//! doesn't sleep), so closing the window doesn't stop it; it writes where it is to
//! ~/.local/share/nimbus/mods/manager/conversions/<id>.json and the page reads that. No game's files are ever shared
//! or downloaded: both are built from your own copies.

use crate::{back, App, Msg, Page};
use hearth_gaming::games::GameEntry;
use hearth_gaming::organizer::{self, kinds::Kind, Ctx};
use hearth_oss_kit_a::{self as k, Ch, Sz, Tag, E};
use hearth_ui::ui::{self, t, tb};
use hearth_ui::Pal;
use iced::widget::text::Wrapping;
use iced::widget::{column, container, row, scrollable, stack, Column, Row, Space};
use iced::{Color, Length, Task};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// ------------------------------------------------------------------ what Hearth pins

/// Fallout 34's installer: Cobalt's own zip, unchanged, on hearth-os's mods-fallout34 release (the owner has his
/// permission to host it; each new version Cobalt posts on his Discord goes on the same release and moves this pin).
/// 0.9.195 (Cobalt's build of Dec 8, 2026; the owner sent it Dec 9: "i have the updated fallout 34 keep the last
/// version"). The version before stays on the release, and what a PC already unpacked or converted with it stays.
pub const F34_VERSION: &str = "0.9.195";
pub const F34_URL: &str = "https://github.com/Dragongamer9/hearth-os/releases/download/mods-fallout34/Fallout34_Installer_v0.9.195.zip";
pub const F34_SHA256: &str = "2c0965115beb1e5e48d6f2a0c60cbc8bf49eac825e70cb422886071654e9404b";
pub const F34_SIZE: u64 = 218_632_100;
/// The version before this one, kept on the same release (never removed when the pin moves): (version, SHA-256, size).
#[allow(dead_code)]
pub const F34_LAST: (&str, &str, u64) = ("0.9.148", "53e433d711eae4753d084d908036e5f690f2cc654b57b1f2ae2a0e7cd37588bb", 211_140_448);
/// Where the installers are: every version Cobalt posts is added to this one release (never anywhere else).
pub const F34_RELEASE_API: &str = "https://api.github.com/repos/Dragongamer9/hearth-os/releases/tags/mods-fallout34";
pub const F34_DOWNLOADS: &str = "https://github.com/Dragongamer9/hearth-os/releases/download/mods-fallout34/";

/// One hosted installer: what to download and what it must hash to.
#[derive(Debug, Clone, PartialEq)]
pub struct F34 {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// The installer this Mod Manager was made with: used when the release can't be asked (no internet) and never
/// gone below.
pub fn f34_built_in() -> F34 {
    F34 { version: F34_VERSION.into(), url: F34_URL.into(), sha256: F34_SHA256.into(), size: F34_SIZE }
}

/// "0.9.195" as numbers, for comparing; None for anything that isn't digits and dots.
pub fn f34_ver(v: &str) -> Option<Vec<u64>> {
    if v.is_empty() || v.len() > 24 {
        return None;
    }
    v.split('.').map(|n| if n.is_empty() || n.len() > 6 { None } else { n.parse::<u64>().ok() }).collect()
}

/// The newest installer on the release (the owner, Dec 9, 2026: "have it to were it points at the newest version
/// avalible"), from GitHub's own answer for that release. Only a file named Fallout34_Installer_v<version>.zip that
/// finished uploading, with GitHub's SHA-256 of it and a believable size, counts; the address is built here from its
/// name (never taken from the answer); nothing older than the built-in one is ever picked.
pub fn f34_from_release(release: &Value) -> Option<F34> {
    let floor = f34_ver(F34_VERSION)?;
    let mut best: Option<(Vec<u64>, F34)> = None;
    for a in release["assets"].as_array()? {
        let name = a["name"].as_str().unwrap_or("");
        let Some(version) = name.strip_prefix("Fallout34_Installer_v").and_then(|r| r.strip_suffix(".zip")) else { continue };
        let Some(v) = f34_ver(version) else { continue };
        let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("");
        let size = a["size"].as_u64().unwrap_or(0);
        if a["state"] != "uploaded" || sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || !(50_000_000..=2_000_000_000).contains(&size) || v < floor {
            continue;
        }
        if best.as_ref().map(|(b, _)| v > *b).unwrap_or(true) {
            best = Some((v, F34 { version: version.into(), url: format!("{F34_DOWNLOADS}{name}"), sha256: sha.to_ascii_lowercase(), size }));
        }
    }
    best.map(|(_, f)| f)
}

fn f34_newest_file() -> PathBuf {
    dir().join("f34").join("newest.json")
}

/// The installer to use: the newest one the release had when it was last asked (kept in newest.json), else the
/// built-in one. Reads a file only, so pages can call it.
pub fn f34_pick() -> F34 {
    let v: Value = std::fs::read_to_string(f34_newest_file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    // The kept answer goes through the same checks as a fresh one (an old or damaged file: the built-in one).
    f34_from_release(&json!({ "assets": [v] })).unwrap_or_else(f34_built_in)
}

/// Asks the release which installer is newest and keeps the answer. Off the window's thread only (it waits on the
/// internet, 12 s at most). No answer changes nothing: what was known before stays.
pub fn f34_refresh(max_age_secs: u64) {
    let f = f34_newest_file();
    // When it was last asked, answered or not: with no internet the page isn't held up again and again.
    let asked = dir().join("f34").join("newest.asked");
    let age = std::fs::metadata(&asked).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).map(|d| d.as_secs());
    if age.map(|a| a < max_age_secs).unwrap_or(false) {
        return;
    }
    let _ = std::fs::create_dir_all(dir().join("f34"));
    let _ = std::fs::write(&asked, b"");
    let o = Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "4", "--max-time", "12", "-A", "Hearth-Mod-Manager", "-H", "Accept: application/vnd.github+json"]).arg(F34_RELEASE_API).output();
    let Ok(o) = o else { return };
    if !o.status.success() {
        return;
    }
    let Ok(rel) = serde_json::from_slice::<Value>(&o.stdout) else { return };
    let Some(n) = f34_from_release(&rel) else { return };
    let keep = json!({ "name": format!("Fallout34_Installer_v{}.zip", n.version), "state": "uploaded", "digest": format!("sha256:{}", n.sha256), "size": n.size });
    let part = f.with_extension("json.part");
    if std::fs::write(&part, keep.to_string()).is_ok() {
        let _ = std::fs::rename(&part, &f);
    }
}

/// The Fallout 4 the installer is made for (its DEPENDENCIES.md: Next-Gen 1.10.984; OG and AE untested).
pub const F34_FO4: &str = "1.10.984";
/// Free space it needs while converting (its installer.ini [Checks] NeedGB / NeedGBUpdate).
pub const F34_NEED_GB: u64 = 120;
pub const F34_NEED_GB_UPDATE: u64 = 80;
/// TTW's own page on mod.pub (a free account; the download holds the .mpi).
pub const TTW_PAGE: &str = "https://mod.pub/ttw/133/files";
/// TTW's output is about 18 GB; 22 GB free leaves room for its work.
pub const TTW_NEED_GB: u64 = 22;
/// Viva New Vegas's TTW guide (its Wabbajack list goes on top).
pub const VNV: &str = "Viva New Vegas";

/// Fallout 34's required mods (its read me's table, github.com/cobaltmods/Fallout34_Installer), each with how Hearth
/// sees it's there (a file in the game folder or in one of the game's mods that is on) and its page. ReShade is the
/// one that isn't a Nexus mod.
pub struct Req {
    pub game: &'static str,
    pub chip: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    /// Any of these (relative to the game folder; Data\ also matches a mod's own top folder; * at the end: a prefix).
    pub files: &'static [&'static str],
}

pub const REQS: &[Req] = &[
    Req { game: "fo4", chip: "Buffout 4", name: "Buffout 4 NG and VR", url: "https://www.nexusmods.com/fallout4/mods/64880", files: &["Data/F4SE/Plugins/Buffout4.dll", "Data/F4SE/Plugins/Addictol.dll"] },
    Req { game: "fo4", chip: "F4SE", name: "Fallout 4 Script Extender (F4SE)", url: "https://www.nexusmods.com/fallout4/mods/42147", files: &["f4se_loader.exe"] },
    Req { game: "fo4", chip: "Address Library", name: "Address Library for F4SE Plugins", url: "https://www.nexusmods.com/fallout4/mods/47327", files: &["Data/F4SE/Plugins/version-1-10-984-0.bin", "Data/F4SE/Plugins/version-*"] },
    Req { game: "fo4", chip: "FallUI Inventory", name: "FallUI - Inventory", url: "https://www.nexusmods.com/fallout4/mods/48758", files: &["Data/MCM/Config/FallUI/config.json", "Data/FallUI*"] },
    Req { game: "fo4", chip: "MCM", name: "Mod Configuration Menu (1.40 or newer)", url: "https://www.nexusmods.com/fallout4/mods/21497", files: &["Data/F4SE/Plugins/mcm.dll"] },
    Req { game: "fo4", chip: "Extended Dialogue", name: "Extended Dialogue Interface", url: "https://www.nexusmods.com/fallout4/mods/27216", files: &["Data/F4SE/Plugins/XDI.dll"] },
    Req { game: "fo4", chip: "High FPS Physics Fix", name: "High FPS Physics Fix", url: "https://www.nexusmods.com/fallout4/mods/44798", files: &["Data/F4SE/Plugins/HighFPSPhysicsFix.dll"] },
    Req { game: "fo4", chip: "LevelUpMenuEx", name: "LevelUpMenuEx", url: "https://www.nexusmods.com/fallout4/mods/28822", files: &["Data/F4SE/Plugins/PRKF.dll"] },
    Req { game: "fo4", chip: "Backpacks", name: "Backpacks of the Commonwealth", url: "https://www.nexusmods.com/fallout4/mods/29447", files: &["Data/Backpacks*", "Data/Meshes/Backpacks*"] },
    // Fallout 34's installer puts SSR Fixes in itself (its "SSR Fix" option, on for Next-Gen).
    Req { game: "fo4", chip: "SSR Fixes", name: "Screen Space Reflections (SSR) Fixes by Cobalt", url: "https://www.nexusmods.com/fallout4/mods/110081", files: &[] },
    Req { game: "fnv", chip: "ILO (NV)", name: "Interior Lighting Overhaul", url: "https://www.nexusmods.com/newvegas/mods/35794?tab=files", files: &["Data/Interior Lighting Overhaul - *", "Data/ILO - *"] },
    Req { game: "fnv", chip: "MIM (NV)", name: "Mesh Improvement Mod", url: "https://www.nexusmods.com/newvegas/mods/74295", files: &["Data/NVMIM*"] },
    Req { game: "fo3", chip: "ATMOS (FO3)", name: "ATMOS - Interior Lighting Overhaul", url: "https://www.nexusmods.com/fallout3/mods/25911", files: &["Data/Interior Lighting.esp"] },
    Req { game: "fo3", chip: "DC Interiors", name: "D.C. Interiors", url: "https://www.nexusmods.com/fallout3/mods/5573", files: &["Data/DCInteriors*"] },
    Req { game: "fo3", chip: "Street Lights", name: "Fallout Street Lights", url: "https://www.nexusmods.com/fallout3/mods/8069?tab=files", files: &["Data/StreetLights*"] },
    Req { game: "fo4", chip: "ReShade", name: "ReShade (with add-on support)", url: "https://reshade.me/", files: &["dxgi.dll", "ReShade.ini"] },
];

const FO3_DLC: &[&str] = &["Anchorage.esm", "ThePitt.esm", "BrokenSteel.esm", "PointLookout.esm", "Zeta.esm"];
const FNV_DLC: &[&str] = &["DeadMoney.esm", "HonestHearts.esm", "OldWorldBlues.esm", "LonesomeRoad.esm", "GunRunnersArsenal.esm", "CaravanPack.esm"];
const FO4_DLC: &[&str] = &["DLCRobot.esm", "DLCworkshop01.esm", "DLCCoast.esm", "DLCworkshop02.esm", "DLCworkshop03.esm", "DLCNukaWorld.esm"];

// ------------------------------------------------------------------ what's on this PC

#[derive(Debug, Clone, Default)]
pub struct Found {
    pub title: String,
    pub key: String,
    pub install: PathBuf,
    pub prefix: Option<PathBuf>,
    pub steam: Option<u64>,
    pub source: String,
    /// Its Hearth Mod Organizer instance (the one tied to the library game).
    pub inst: Option<String>,
}

/// One line of "What it needs": ✓ or !, the words, the quieter words, what's on the right, and what "Get it" does.
#[derive(Debug, Clone, Default)]
pub struct Need {
    pub ok: bool,
    pub text: String,
    pub sub: String,
    pub right: String,
    pub get: Option<Act>,
}

#[derive(Debug, Clone, Default)]
pub struct World {
    pub checked: bool,
    pub fo3: Option<Found>,
    pub fnv: Option<Found>,
    pub fo4: Option<Found>,
    pub ttw: Vec<Need>,
    pub f34: Vec<Need>,
    /// Fallout 34's required mods: (chip, there?, page)
    pub reqs: Vec<(&'static str, bool, &'static str)>,
    pub ttw_st: Value,
    pub f34_st: Value,
    pub fo4_version: String,
    pub f34_free_gb: u64,
    /// A TTW download Hearth caught (Hearth Browser's downloads, or the one you picked).
    pub mpi: Option<PathBuf>,
}

impl World {
    pub fn ready(&self, id: &str) -> bool {
        let n = if id == "ttw" { &self.ttw } else { &self.f34 };
        !n.is_empty() && n.iter().all(|x| x.ok)
    }
    pub fn st(&self, id: &str) -> &Value {
        if id == "ttw" { &self.ttw_st } else { &self.f34_st }
    }
    pub fn found_words(&self) -> String {
        let mut v = Vec::new();
        if self.fo3.is_some() { v.push("Fallout 3"); }
        if self.fnv.is_some() { v.push("New Vegas"); }
        if self.fo4.is_some() { v.push("Fallout 4"); }
        if v.is_empty() { "Fallout 3, New Vegas and Fallout 4 not found".into() } else { format!("{} found", v.join(" · ")) }
    }
    pub fn running(&self) -> usize {
        ["ttw", "f34"].iter().filter(|i| matches!(self.st(i)["state"].as_str(), Some("running") | Some("paused"))).count()
    }
}

pub fn dir() -> PathBuf {
    back::own_dir().join("conversions")
}
pub fn status_file(id: &str) -> PathBuf {
    dir().join(format!("{id}.json"))
}
pub fn status(id: &str) -> Value {
    let v = hearth_ui::settings_file::read_json(&status_file(id));
    // A job whose process is gone (the PC restarted, it was killed) isn't running any more.
    if matches!(v["state"].as_str(), Some("running") | Some("paused")) {
        let pid = v["pid"].as_u64().unwrap_or(0);
        if pid == 0 || !Path::new(&format!("/proc/{pid}")).exists() {
            let mut w = v.clone();
            w["state"] = json!("stopped");
            w["error"] = json!("It stopped before it finished (the PC was restarted or it was closed). Start it again: it goes on from what's done.");
            return w;
        }
    }
    v
}
fn raw(id: &str) -> Value {
    hearth_ui::settings_file::read_json(&status_file(id))
}
fn save_status(id: &str, v: &Value) {
    let _ = std::fs::create_dir_all(dir());
    let _ = hearth_ui::settings_file::write_json(&status_file(id), v);
}
fn settings() -> Value {
    hearth_ui::settings_file::read_json(&dir().join("settings.json"))
}
pub fn set_setting(key: &str, v: Value) -> Result<(), String> {
    let mut s = settings();
    if !s.is_object() {
        s = json!({});
    }
    s[key] = v;
    let _ = std::fs::create_dir_all(dir());
    hearth_ui::settings_file::write_json(&dir().join("settings.json"), &s).map(|_| ()).map_err(|e| e.to_string())
}

fn which_game(g: &GameEntry) -> Option<&'static str> {
    let by_app = match g.steam_app {
        Some(22370) | Some(22300) => Some("fo3"),
        Some(22380) | Some(22490) => Some("fnv"),
        Some(377160) => Some("fo4"),
        _ => None,
    };
    by_app.or_else(|| {
        let k = g.install.as_deref().and_then(Kind::by_folder)?;
        match k.id {
            "fallout3" => Some("fo3"),
            "falloutnv" => Some("fnv"),
            "fallout4" => Some("fo4"),
            _ => None,
        }
    })
}

/// Fallout 3, New Vegas and Fallout 4 on this PC (Steam's GOTY Fallout 3 before the plain one), with their instances.
pub fn find_games(games: &[GameEntry]) -> (Option<Found>, Option<Found>, Option<Found>) {
    let ctx = Ctx::system(games.to_vec());
    let recs = ctx.recs();
    let mut out: [Option<Found>; 3] = [None, None, None];
    for g in games {
        let Some(w) = which_game(g) else { continue };
        let Some(install) = g.install.clone().filter(|p| p.is_dir()) else { continue };
        let i = match w { "fo3" => 0, "fnv" => 1, _ => 2 };
        // Fallout 3 GOTY (22370) wins over the plain one.
        if i == 0 && out[0].as_ref().map(|f| f.steam == Some(22370)).unwrap_or(false) {
            continue;
        }
        let inst = recs.iter().find(|r| r.library_id == g.id).map(|r| r.id.clone());
        out[i] = Some(Found { title: g.title.clone(), key: g.id.clone(), install, prefix: g.prefix.clone(), steam: g.steam_app, source: g.source.clone(), inst });
    }
    let [a, b, c] = out;
    (a, b, c)
}

fn ci(dir: &Path, rel: &str) -> Option<PathBuf> {
    organizer::vfs::ci_resolve(dir, rel)
}

/// A file (or a prefix with * at the end) in a folder, any case.
fn has_in(dir: &Path, rel: &str) -> bool {
    if let Some(prefix) = rel.strip_suffix('*') {
        let (parent, name) = match prefix.rsplit_once('/') {
            Some((p, n)) => (ci(dir, p), n.to_lowercase()),
            None => (Some(dir.to_path_buf()), prefix.to_lowercase()),
        };
        let Some(parent) = parent else { return false };
        return std::fs::read_dir(parent).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&name))).unwrap_or(false);
    }
    ci(dir, rel).is_some()
}

/// The folders of a game's mods that are on (its instance's current profile): where Hearth Mod Organizer keeps them.
fn mods_on(games: &[GameEntry], inst: Option<&str>) -> Vec<PathBuf> {
    let Some(id) = inst else { return Vec::new() };
    let ctx = Ctx::system(games.to_vec());
    let Ok(i) = ctx.open(id) else { return Vec::new() };
    i.modlist().into_iter().filter(|m| m.state == '+').map(|m| i.mods_dir.join(&m.name)).collect()
}

/// Is this file in the game, or in one of its mods that's on? A mod holds what goes in Data at its top (and what goes
/// next to the game's exe in Root/, as Mod Organizer 2 has it).
fn has_file(game: &Path, mods: &[PathBuf], rel: &str) -> bool {
    if has_in(game, rel) {
        return true;
    }
    let in_data = rel.strip_prefix("Data/");
    mods.iter().any(|m| match in_data {
        Some(d) => has_in(m, d),
        None => has_in(m, &format!("Root/{rel}")) || has_in(m, rel),
    })
}

/// Fallout 34's DLC: Fallout 4's are needed (what blocks it); Fallout 3's and New Vegas's aren't (the owner, Dec 10:
/// "disable the requirment for the fallout 3 and NV dlc and just use the base game"). Their missing ones are only
/// said (their areas aren't converted). (what blocks, a note)
pub fn f34_dlc(fo3: &[String], fnv: &[String], fo4: &[String]) -> (Vec<String>, Option<String>) {
    let block = if fo4.is_empty() { Vec::new() } else { vec![format!("Fallout 4 misses {}", fo4.join(", "))] };
    let mut not = Vec::new();
    if !fo3.is_empty() {
        not.push(format!("Fallout 3 without {}", fo3.join(", ")));
    }
    if !fnv.is_empty() {
        not.push(format!("New Vegas without {}", fnv.join(", ")));
    }
    let note = (!not.is_empty()).then(|| format!("{}: fine, the base games are enough (those DLC's areas just aren't there)", not.join("; ")));
    (block, note)
}

fn dlc_missing(game: &Path, list: &[&str]) -> Vec<String> {
    let data = ci(game, "Data").unwrap_or_else(|| game.join("Data"));
    list.iter().filter(|f| ci(&data, f).is_none()).map(|f| f.trim_end_matches(".esm").to_string()).collect()
}

/// The game's own settings, made the first time it starts (Proton's Documents › My Games).
fn started_once(f: &Found, folder: &str) -> bool {
    let Some(p) = &f.prefix else { return true };
    let user = p.join("drive_c/users/steamuser");
    ci(&user, &format!("Documents/My Games/{folder}/Fallout.ini")).is_some() || ci(&user, &format!("Documents/My Games/{folder}/FalloutPrefs.ini")).is_some()
}

pub fn free_gb(p: &Path) -> u64 {
    let mut d = p.to_path_buf();
    while !d.exists() {
        if !d.pop() {
            return 0;
        }
    }
    let out = Command::new("df").arg("--output=avail").arg("-B1").arg(&d).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().nth(1).and_then(|l| l.trim().parse::<u64>().ok())).map(|b| b / 1_000_000_000).unwrap_or(0)
}

fn drive_name(p: &Path) -> String {
    let out = Command::new("df").arg("--output=target").arg(p).output();
    let mnt = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().nth(1).map(|l| l.trim().to_string())).unwrap_or_default();
    match mnt.as_str() {
        "" | "/" | "/var" | "/home" | "/var/home" => "this PC's drive".into(),
        m => m.rsplit('/').next().unwrap_or(m).to_string(),
    }
}

/// A Windows program's version (its VS_FIXEDFILEINFO): Fallout4.exe 1.10.984.0.
pub fn exe_version(exe: &Path) -> Option<String> {
    let b = std::fs::read(exe).ok()?;
    let sig = [0xBDu8, 0x04, 0xEF, 0xFE];
    let i = b.windows(4).position(|w| w == sig)?;
    let rd = |o: usize| -> Option<u32> { b.get(i + o..i + o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])) };
    let (ms, ls) = (rd(8)?, rd(12)?);
    Some(format!("{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16))
}

static FO4_VER: std::sync::Mutex<Option<(PathBuf, std::time::SystemTime, String)>> = std::sync::Mutex::new(None);
fn fo4_version(game: &Path) -> String {
    let Some(exe) = ci(game, "Fallout4.exe") else { return String::new() };
    let m = std::fs::metadata(&exe).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
    let mut c = FO4_VER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, t, v)) = c.as_ref() {
        if *p == exe && *t == m {
            return v.clone();
        }
    }
    let v = exe_version(&exe).unwrap_or_default();
    *c = Some((exe, m, v.clone()));
    v
}

/// TTW's download (or its .mpi) where Hearth Browser saves files, or the one you picked.
pub fn find_mpi() -> Option<PathBuf> {
    if let Some(p) = settings()["mpi"].as_str().map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for d in hearth_gaming::guided::browser_download_dirs() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let p = e.path();
            if p.with_file_name(format!("{}.part", e.file_name().to_string_lossy())).exists() {
                continue; // still downloading
            }
            let ttw = n.ends_with(".mpi") || ((n.starts_with("ttw") || n.contains("tale of two") || n.contains("taleoftwo") || n.contains("tale_of_two")) && (n.ends_with(".7z") || n.ends_with(".zip") || n.ends_with(".rar")));
            if !ttw {
                continue;
            }
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map(|b| t > b.0).unwrap_or(true) {
                best = Some((t, p));
            }
        }
    }
    best.map(|b| b.1)
}

/// Everything the page shows, worked out off the window's thread.
pub fn look() -> World {
    let games = hearth_gaming::mods_app::load_games();
    let (fo3, fnv, fo4) = find_games(&games);
    let mut w = World { checked: true, ttw_st: status("ttw"), f34_st: status("f34"), mpi: find_mpi(), ..World::default() };
    // ---- Tale of Two Wastelands
    let lib = |f: &Option<Found>| f.as_ref().map(|g| if g.source.is_empty() { "".to_string() } else { format!(" · {}", nice_source(&g.source)) }).unwrap_or_default();
    match &fo3 {
        Some(g) => {
            let miss = dlc_missing(&g.install, FO3_DLC);
            let goty = g.steam == Some(22370) || g.install.to_string_lossy().to_lowercase().contains("goty") || miss.is_empty();
            w.ttw.push(Need { ok: miss.is_empty(), text: if goty { "Fallout 3 Game of the Year Edition".into() } else { "Fallout 3".into() }, sub: format!("{}{}", lib(&fo3), if miss.is_empty() { " · all 5 DLC".to_string() } else { format!(" · missing {}", miss.join(", ")) }), right: short_path(&g.install), get: None });
        }
        None => w.ttw.push(Need { ok: false, text: "Fallout 3 Game of the Year Edition".into(), sub: " · not found on this PC".into(), right: String::new(), get: Some(Act::Store("Fallout 3 Game of the Year Edition".into())) }),
    }
    match &fnv {
        Some(g) => {
            let miss = dlc_missing(&g.install, FNV_DLC);
            w.ttw.push(Need { ok: miss.is_empty(), text: "Fallout: New Vegas".into(), sub: format!("{}{}", lib(&fnv), if miss.is_empty() { " · all 6 DLC".to_string() } else { format!(" · missing {}", miss.join(", ")) }), right: short_path(&g.install), get: None });
        }
        None => w.ttw.push(Need { ok: false, text: "Fallout: New Vegas".into(), sub: " · not found on this PC".into(), right: String::new(), get: Some(Act::Store("Fallout New Vegas Ultimate Edition".into())) }),
    }
    let once = fo3.as_ref().map(|g| started_once(g, "Fallout3")).unwrap_or(false) && fnv.as_ref().map(|g| started_once(g, "FalloutNV")).unwrap_or(false);
    w.ttw.push(Need { ok: once, text: "Both started once".into(), sub: if once { " (their first-run settings made)".into() } else { " · start each from Steam once, to its menu, then close it".into() }, right: String::new(), get: None });
    let done_ttw = w.ttw_st["state"] == "done";
    w.ttw.push(Need {
        ok: w.mpi.is_some() || done_ttw,
        text: "The TTW file (.mpi)".into(),
        sub: match &w.mpi {
            Some(p) => format!(" · {}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
            None => " · from mod.pub with a free account".into(),
        },
        right: String::new(),
        get: if w.mpi.is_none() && !done_ttw { Some(Act::GetMpi) } else { None },
    });
    // TTW goes into its own instance, in Hearth's data folder
    let ttw_dest = hearth_gaming::util::data_dir();
    let free = free_gb(&ttw_dest);
    w.ttw.push(Need { ok: free >= TTW_NEED_GB || done_ttw, text: format!("{TTW_NEED_GB} GB free on {}", drive_name(&ttw_dest)), sub: if free >= TTW_NEED_GB { " · makes about 18 GB".into() } else { format!(" · {free} GB free now: make room first") }, right: String::new(), get: None });

    // ---- Fallout 34
    let all = fo3.is_some() && fnv.is_some() && fo4.is_some();
    let miss_of = |g: &Option<Found>, l: &[&str]| g.as_ref().map(|g| dlc_missing(&g.install, l)).unwrap_or_default();
    let (dlc, dlc_note) = f34_dlc(&miss_of(&fo3, FO3_DLC), &miss_of(&fnv, FNV_DLC), &miss_of(&fo4, FO4_DLC));
    let own = all && {
        let a = [&fo3, &fnv, &fo4].iter().filter_map(|g| g.as_ref().map(|g| g.install.clone())).collect::<Vec<_>>();
        a[0] != a[1] && a[1] != a[2] && a[0] != a[2]
    };
    // TTW in New Vegas's own Data folder would be converted a second time (the installer's known_mods.json: red).
    let ttw_in_nv = fnv.as_ref().map(|g| ci(&g.install, "Data/TaleOfTwoWastelands.esm").is_some()).unwrap_or(false);
    w.fo4_version = fo4.as_ref().map(|g| fo4_version(&g.install)).unwrap_or_default();
    let ver_ok = w.fo4_version.is_empty() || w.fo4_version == F34_FO4;
    let missing_games: Vec<&str> = [(&fo3, "Fallout 3 GOTY"), (&fnv, "New Vegas"), (&fo4, "Fallout 4")].iter().filter(|(g, _)| g.is_none()).map(|(_, n)| *n).collect();
    w.f34.push(Need {
        ok: all && dlc.is_empty() && own && !ttw_in_nv && ver_ok,
        text: "Fallout 3, New Vegas and Fallout 4 (with Fallout 4's DLC), each in its own folder".into(),
        sub: if !missing_games.is_empty() {
            format!(" · not found: {}", missing_games.join(", "))
        } else if !dlc.is_empty() {
            format!(" · {}", dlc.join("; "))
        } else if ttw_in_nv {
            " · Tale of Two Wastelands is in New Vegas's own Data folder: Fallout 34 would convert Fallout 3 twice (Hearth's TTW is in its own instance, which is fine)".into()
        } else if !ver_ok {
            format!(" · your Fallout 4 is {}: Fallout 34 is made for Next-Gen {F34_FO4}", w.fo4_version)
        } else {
            dlc_note.map(|n| format!(" · {n}")).unwrap_or_default()
        },
        right: fo4.as_ref().map(|g| nice_source(&g.source)).unwrap_or_default(),
        get: None,
    });
    let fo4_mods = mods_on(&games, fo4.as_ref().and_then(|g| g.inst.as_deref()));
    let fo3_mods = mods_on(&games, fo3.as_ref().and_then(|g| g.inst.as_deref()));
    let fnv_mods = mods_on(&games, fnv.as_ref().and_then(|g| g.inst.as_deref()));
    let there = |r: &Req| -> bool {
        if r.files.is_empty() {
            return true; // the installer puts it in itself
        }
        let (g, m) = match r.game {
            "fo3" => (&fo3, &fo3_mods),
            "fnv" => (&fnv, &fnv_mods),
            _ => (&fo4, &fo4_mods),
        };
        g.as_ref().map(|g| r.files.iter().any(|f| has_file(&g.install, m, f))).unwrap_or(false)
    };
    w.reqs = REQS.iter().map(|r| (r.chip, there(r), r.url)).collect();
    let f4se = there(&REQS[1]) && there(&REQS[2]);
    w.f34.push(Need { ok: f4se, text: "Fallout 4 Script Extender (F4SE) and its Address Library".into(), sub: String::new(), right: if f4se { "put in by Hearth".into() } else { String::new() }, get: if f4se { None } else { Some(Act::Open(if there(&REQS[1]) { REQS[2].url } else { REQS[1].url }.into())) } });
    let nexus: Vec<&(&str, bool, &str)> = w.reqs.iter().filter(|r| r.0 != "ReShade").collect();
    let got = nexus.iter().filter(|r| r.1).count();
    w.f34.push(Need { ok: got == nexus.len(), text: format!("{} required mods across the three games", nexus.len()), sub: " · from Nexus Mods".into(), right: format!("{got} of {}", nexus.len()), get: nexus.iter().find(|r| !r.1).map(|r| Act::Open(r.2.into())) });
    f34_refresh(6 * 3600);
    let zip = installer_zip();
    let have_zip = zip.is_file();
    let pick = f34_pick();
    w.f34.push(Need { ok: true, text: "The Fallout 34 installer".into(), sub: format!(" · {}, the newest one Hearth hosts with Cobalt's permission", pick.version), right: if have_zip { "downloaded".into() } else { format!("{} MB, fetched by itself", pick.size / 1_000_000) }, get: None });
    w.f34_free_gb = fo4.as_ref().map(|g| free_gb(&g.install)).unwrap_or(0);
    w.fo3 = fo3;
    w.fnv = fnv;
    w.fo4 = fo4;
    w
}

fn nice_source(s: &str) -> String {
    match s {
        "steam" => "Steam".into(),
        "gog" | "heroic-gog" => "GOG".into(),
        "epic" | "heroic-epic" => "Epic".into(),
        "" => String::new(),
        x => x.to_string(),
    }
}

fn short_path(p: &Path) -> String {
    format!("~/…/{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
}

pub fn installer_zip() -> PathBuf {
    dir().join("f34").join(format!("Fallout34_Installer_v{}.zip", f34_pick().version))
}

// ------------------------------------------------------------------ what the page asks for

#[derive(Debug, Clone)]
pub enum Act {
    Start(&'static str),
    Pause(&'static str),
    Resume(&'static str),
    Stop(&'static str),
    GetMpi,
    PickMpi,
    MpiPicked(Option<String>),
    Open(String),
    Store(String),
    Online(bool),
    Vnv,
    Play(&'static str),
    AddSteam(&'static str),
    Send(&'static str),
    Looked(Box<World>),
    Said(Result<String, String>),
    HowIn,
}

impl Default for Act {
    fn default() -> Self {
        Act::GetMpi
    }
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("hearth-mods"))
}

/// Starts the long part in a process of its own (it outlives the window), kept awake while it runs.
pub fn start(id: &str, update: bool) -> Result<String, String> {
    let st = status(id);
    if matches!(st["state"].as_str(), Some("running") | Some("paused")) {
        return Err("It's already running.".into());
    }
    let _ = std::fs::create_dir_all(dir());
    let log = std::fs::File::create(dir().join(format!("{id}.log"))).map_err(|e| e.to_string())?;
    let why = if id == "ttw" { "Building Tale of Two Wastelands" } else { "Converting Fallout 3 and New Vegas for Fallout 4 (Fallout 34)" };
    let me = exe();
    let mut args: Vec<String> = vec!["--conversion".into(), id.into()];
    if update {
        args.push("--update".into());
    }
    let inhibit = Path::new("/usr/bin/systemd-inhibit").is_file();
    let mut c = if inhibit {
        let mut c = Command::new("systemd-inhibit");
        c.arg("--what=sleep:idle").arg("--who=Mod Manager").arg(format!("--why={why}")).arg("--mode=block").arg(&me).args(&args);
        c
    } else {
        let mut c = Command::new(&me);
        c.args(&args);
        c
    };
    use std::os::unix::process::CommandExt;
    c.process_group(0).stdin(Stdio::null()).stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log);
    // what it keeps from before (the instance it made, what it converted) stays; it starts again from step 1
    let mut v = raw(id);
    if !v.is_object() {
        v = json!({});
    }
    for (k2, x) in [("state", json!("running")), ("step", json!(1)), ("pct", json!(0.0)), ("phase", json!("Starting")), ("started", json!(hearth_gaming::util::now_ms())), ("update", json!(update)), ("error", Value::Null), ("pausedFor", json!(0)), ("pausedAt", Value::Null)] {
        v[k2] = x;
    }
    save_status(id, &v);
    let child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            v["state"] = json!("failed");
            v["error"] = json!(format!("Couldn't start it ({e})"));
            save_status(id, &v);
            return Err(format!("Couldn't start it ({e})"));
        }
    };
    let mut now = raw(id);
    now["pgid"] = json!(child.id());
    if now["pid"].is_null() {
        now["pid"] = json!(child.id());
    }
    save_status(id, &now);
    // the window doesn't wait for it (it outlives the window); its exit is reaped by whoever outlives it
    std::thread::spawn(move || {
        let mut child = child;
        let _ = child.wait();
    });
    Ok(if id == "ttw" { "Building Tale of Two Wastelands: about an hour. You can close the Mod Manager; it keeps going.".into() } else { "Converting Fallout 34: 2-4 hours. You can close the Mod Manager; it keeps going (close your games: it needs the memory).".into() })
}

fn signal(id: &str, sig: &str) -> Result<(), String> {
    let st = status(id);
    let g = st["pgid"].as_u64().unwrap_or(0);
    // only the group this Mod Manager started (never 0 or 1, never someone else's)
    let cmd = std::fs::read(format!("/proc/{g}/cmdline")).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    if g <= 1 || !(cmd.contains("--conversion") || cmd.contains("systemd-inhibit")) {
        return Err("It isn't running.".into());
    }
    let ok = Command::new("kill").arg(format!("-{sig}")).arg("--").arg(format!("-{g}")).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("Couldn't reach it (it may have just finished).".into()) }
}

pub fn pause(id: &str, on: bool) -> Result<String, String> {
    signal(id, if on { "STOP" } else { "CONT" })?;
    let mut st = status(id);
    st["state"] = json!(if on { "paused" } else { "running" });
    if on {
        st["pausedAt"] = json!(hearth_gaming::util::now_ms());
    } else if let Some(p) = st["pausedAt"].as_u64() {
        let away = hearth_gaming::util::now_ms().saturating_sub(p);
        st["pausedFor"] = json!(st["pausedFor"].as_u64().unwrap_or(0) + away);
    }
    save_status(id, &st);
    Ok(if on { "Paused. Your games' mods stay laid over them until you go on or stop it.".into() } else { "Going on.".into() })
}

/// Stops it and takes away what it made so far; your games and their mods are as they were.
pub fn stop_and_undo(id: &str) -> Result<String, String> {
    let st = status(id);
    let _ = signal(id, "CONT");
    let _ = signal(id, "TERM");
    std::thread::sleep(std::time::Duration::from_secs(2));
    let _ = signal(id, "KILL");
    let games = hearth_gaming::mods_app::load_games();
    let ctx = Ctx::system(games.clone());
    let mut said = Vec::new();
    // the mods laid over the games come off again
    for i in st["deployed"].as_array().cloned().unwrap_or_default() {
        if let Some(i) = i.as_str() {
            if let Ok(inst) = ctx.open(i) {
                let _ = organizer::vfs::undeploy(&inst, false);
            }
        }
    }
    // what it made so far (never a game folder: only the conversion's own mod folder)
    if let Some(out) = st["out"].as_str().map(PathBuf::from) {
        let name = out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if (name == "Tale of Two Wastelands" || name == "Fallout 34") && out.parent().map(|p| p.file_name().map(|n| n == "mods").unwrap_or(false)).unwrap_or(false) {
            let _ = std::fs::remove_dir_all(&out);
            said.push(format!("{name}'s files so far were taken away"));
        }
    }
    save_status(id, &json!({"state": "idle", "undone": hearth_gaming::util::now_ms()}));
    Ok(if said.is_empty() { "Stopped. Nothing it made is left.".into() } else { format!("Stopped. {}; your games are as they were.", said.join(", ")) })
}

// ------------------------------------------------------------------ the long part (its own process)

struct Job {
    id: &'static str,
    v: Value,
    last: std::time::Instant,
}

impl Job {
    fn new(id: &'static str) -> Job {
        let mut v = status(id);
        if !v.is_object() {
            v = json!({});
        }
        v["state"] = json!("running");
        v["pid"] = json!(std::process::id());
        v["error"] = Value::Null;
        Job { id, v, last: std::time::Instant::now() }
    }
    fn step(&mut self, n: u64, phase: &str) {
        self.v["step"] = json!(n);
        self.v["phase"] = json!(phase);
        self.v["pct"] = json!(0.0);
        self.save();
        println!("step {n}: {phase}");
    }
    fn progress(&mut self, pct: f64, phase: &str) {
        self.v["pct"] = json!(pct);
        if !phase.is_empty() {
            self.v["phase"] = json!(phase);
        }
        if self.last.elapsed().as_secs_f32() >= 1.0 {
            self.save();
            self.last = std::time::Instant::now();
        }
    }
    fn save(&self) {
        // Paused from the window: keep saying so (the window wrote it).
        let cur = raw(self.id);
        let mut v = self.v.clone();
        if cur["state"] == "paused" {
            v["state"] = json!("paused");
        }
        for k2 in ["pausedAt", "pausedFor", "pgid", "started", "update", "version"] {
            if !cur[k2].is_null() && v[k2].is_null() {
                v[k2] = cur[k2].clone();
            }
        }
        save_status(self.id, &v);
    }
    fn fail(&mut self, e: String) -> i32 {
        eprintln!("{e}");
        self.v["state"] = json!("failed");
        self.v["error"] = json!(e);
        self.v["finished"] = json!(hearth_gaming::util::now_ms());
        self.save();
        1
    }
}

/// `hearth-mods --conversion ttw|f34 [--update]`
pub fn run_cli(args: &[String]) -> Option<i32> {
    let i = args.iter().position(|a| a == "--conversion")?;
    let id = args.get(i + 1).map(|s| s.as_str()).unwrap_or("");
    let update = args.iter().any(|a| a == "--update");
    Some(match id {
        "ttw" => run_ttw(),
        "f34" => run_f34(update),
        _ => {
            eprintln!("Say ttw or f34.");
            2
        }
    })
}

/// `hearth-mods --conversion-play f34`: plays Fallout 34 (its profile in your Fallout 4 instance), then puts the
/// profile you had back, so your plain Fallout 4 plays as before.
pub fn play_cli(args: &[String]) -> Option<i32> {
    let i = args.iter().position(|a| a == "--conversion-play")?;
    let st = status(args.get(i + 1).map(|s| s.as_str()).unwrap_or("f34"));
    let Some(inst) = st["instance"].as_str() else {
        eprintln!("Fallout 34 isn't installed yet.");
        return Some(1);
    };
    let games = hearth_gaming::mods_app::load_games();
    let ctx = Ctx::system(games);
    let Ok(mut i) = ctx.open(inst) else {
        eprintln!("Fallout 4's instance isn't there.");
        return Some(1);
    };
    let before = i.profile.clone();
    let profile = st["profile"].as_str().unwrap_or(&before).to_string();
    if let Err(e) = i.select_profile(&profile) {
        eprintln!("{e}");
        return Some(1);
    }
    let r = organizer::command(&ctx, &[inst.to_string(), "run".to_string()]);
    if before != profile {
        if let Ok(mut i2) = ctx.open(inst) {
            let _ = i2.select_profile(&before);
        }
    }
    Some(match r {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    })
}

fn org(ctx: &Ctx, args: &[&str]) -> Result<Value, String> {
    let v: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    organizer::command(ctx, &v)
}

/// The plugins a conversion made (its mod folder's top), for switching them on.
fn plugins_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| { let l = n.to_lowercase(); l.ends_with(".esm") || l.ends_with(".esp") || l.ends_with(".esl") }).collect())
        .unwrap_or_default();
    // masters first
    v.sort_by_key(|n| (!n.to_lowercase().ends_with(".esm"), n.to_lowercase()));
    v
}

/// Where Hearth's TTW installer is: next to the Mod Manager (the Store's copy has it beside it), else the built-in.
pub fn ttw_installer() -> Option<PathBuf> {
    let here = exe().parent().map(|d| d.join("ttw-installer"));
    [here, Some(PathBuf::from("/usr/libexec/hearth/ttw-installer"))].into_iter().flatten().find(|p| p.is_file())
}

fn run_ttw() -> i32 {
    let mut j = Job::new("ttw");
    let games = hearth_gaming::mods_app::load_games();
    let (fo3, fnv, _) = find_games(&games);
    let (Some(fo3), Some(fnv)) = (fo3, fnv) else { return j.fail("Fallout 3 and New Vegas both have to be installed.".into()) };
    j.step(1, "The TTW file");
    let Some(mpi) = find_mpi() else { return j.fail("The TTW file isn't here yet: Get it from mod.pub first.".into()) };
    let mpi = if mpi.extension().map(|e| e.eq_ignore_ascii_case("mpi")).unwrap_or(false) {
        mpi
    } else {
        let out = dir().join("ttw-file");
        let _ = std::fs::remove_dir_all(&out);
        if let Err(e) = hearth_gaming::mods::unpack_to(&mpi, &out) {
            return j.fail(format!("Couldn't unpack the TTW download: {e}"));
        }
        match walkdir_find(&out, "mpi") {
            Some(p) => p,
            None => return j.fail("The download has no .mpi in it: is it Tale of Two Wastelands' own download from mod.pub?".into()),
        }
    };
    let Some(tool) = ttw_installer() else { return j.fail("Hearth's TTW installer isn't here: it comes with the Mod Manager's Store update. Update the Mod Manager in the Hearth Store.".into()) };
    j.step(2, "Building TTW from your two games");
    let ctx = Ctx::system(games.clone());
    let Some(fnv_game) = games.iter().find(|g| g.id == fnv.key) else { return j.fail("New Vegas isn't in the library any more.".into()) };
    let rec = match organizer::create_separate(&ctx, fnv_game, Some("falloutnv"), "Tale of Two Wastelands") {
        Ok(r) => r,
        Err(e) => return j.fail(format!("Couldn't make Tale of Two Wastelands' own setup: {e}")),
    };
    let inst = match ctx.open(&rec.id) {
        Ok(i) => i,
        Err(e) => return j.fail(e),
    };
    let out = inst.mods_dir.join("Tale of Two Wastelands");
    j.v["instance"] = json!(rec.id);
    j.v["out"] = json!(out);
    j.save();
    let _ = std::fs::create_dir_all(&out);
    let mut c = Command::new(&tool);
    c.arg("install").arg("--mpi").arg(&mpi).arg("--fo3").arg(&fo3.install).arg("--fnv").arg(&fnv.install).arg("--dest").arg(&out);
    let code = follow(&mut j, c, parse_ttw);
    if code != 0 {
        return j.fail(format!("TTW's installer stopped (code {code}). Its log: {}", dir().join("ttw.log").display()));
    }
    j.step(3, "Its own New Vegas setup");
    let id = rec.id.clone();
    let _ = org(&ctx, &[id.as_str(), "enable", "Tale of Two Wastelands"]);
    for p in plugins_in(&out) {
        let _ = org(&ctx, &[id.as_str(), "plugin-enable", p.as_str()]);
    }
    let _ = org(&ctx, &[id.as_str(), "sort"]);
    let _ = org(&ctx, &[id.as_str(), "profile-settings", "--local-saves", "on"]);
    j.v["state"] = json!("done");
    j.v["finished"] = json!(hearth_gaming::util::now_ms());
    j.v["pct"] = json!(100.0);
    j.v["mpi"] = json!(mpi.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    j.save();
    0
}

/// TTW's installer: "… Progress: 42% - Patching assets" (its log lines).
pub fn parse_ttw(line: &str) -> Option<(f64, String)> {
    let l = line.split("Progress:").nth(1)?;
    let (num, rest) = l.trim().split_once('%')?;
    Some((num.trim().parse::<f64>().ok()?, rest.trim_start_matches([' ', '-']).trim().to_string()))
}

/// Fallout 34's silent mode: "[ 58.3%] Converting the Mojave's worldspace".
pub fn parse_f34(line: &str) -> Option<(f64, String)> {
    let (num, rest) = line.split_once("%]")?;
    let num = num.rsplit(['[', ' ']).find(|s| !s.is_empty())?;
    let v = num.trim().parse::<f64>().ok()?;
    (0.0..=100.0).contains(&v).then(|| (v, rest.trim().to_string()))
}

fn walkdir_find(dir: &Path, ext: &str) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subs.push(p);
        } else if p.extension().map(|x| x.eq_ignore_ascii_case(ext)).unwrap_or(false) {
            return Some(p);
        }
    }
    subs.into_iter().find_map(|s| walkdir_find(&s, ext))
}

/// Runs a program, keeps its output in the job's log, and reads its progress from it. Returns its exit code.
fn follow(j: &mut Job, mut c: Command, parse: impl Fn(&str) -> Option<(f64, String)>) -> i32 {
    c.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            eprintln!("couldn't start {:?}: {e}", c.get_program());
            return 127;
        }
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    for s in [child.stdout.take().map(|x| Box::new(x) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|x| Box::new(x) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for l in BufReader::new(s).split(b'\n').flatten() {
                // the installers' progress lines are redrawn with \r
                for part in String::from_utf8_lossy(&l).split('\r') {
                    let _ = tx.send(part.to_string());
                }
            }
        });
    }
    drop(tx);
    for line in rx {
        if line.trim().is_empty() {
            continue;
        }
        println!("{line}");
        if let Some((pct, phase)) = parse(&line) {
            j.progress(pct, &phase);
        }
        if line.to_lowercase().contains("community patch") || line.to_lowercase().contains("bugfix") || line.to_lowercase().contains("bug fix") {
            j.v["patches"] = json!(true);
        }
    }
    child.wait().ok().and_then(|s| s.code()).unwrap_or(1)
}

/// Fallout 34's installer: the newest one on the release (asked now), downloaded once and checked against the
/// SHA-256 GitHub holds for that file (the built-in one's when the release couldn't be asked).
fn fetch_f34(j: &mut Job) -> Result<(PathBuf, F34), String> {
    f34_refresh(0);
    let pick = f34_pick();
    let zip = installer_zip();
    if zip.is_file() && sha256(&zip).as_deref() == Some(pick.sha256.as_str()) {
        return Ok((zip, pick));
    }
    let _ = std::fs::create_dir_all(zip.parent().unwrap_or(Path::new("/tmp")));
    let part = zip.with_extension("zip.part");
    j.progress(0.0, &format!("Getting Fallout 34's installer ({})", pick.version));
    let ok = Command::new("curl").args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-o"]).arg(&part).arg(&pick.url).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Couldn't download Fallout 34's installer {} (is the internet on?).", pick.version));
    }
    if sha256(&part).as_deref() != Some(pick.sha256.as_str()) {
        let _ = std::fs::remove_file(&part);
        return Err("The downloaded installer isn't the one Hearth checked (its SHA-256 differs), so it wasn't used.".into());
    }
    std::fs::rename(&part, &zip).map_err(|e| e.to_string())?;
    Ok((zip, pick))
}

fn sha256(p: &Path) -> Option<String> {
    let o = Command::new("sha256sum").arg(p).output().ok()?;
    String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(str::to_string)
}

fn run_f34(update: bool) -> i32 {
    let mut j = Job::new("f34");
    let games = hearth_gaming::mods_app::load_games();
    let (fo3, fnv, fo4) = find_games(&games);
    let (Some(fo3), Some(fnv), Some(fo4)) = (fo3, fnv, fo4) else { return j.fail("Fallout 3, New Vegas and Fallout 4 all have to be installed.".into()) };
    let need = if update { F34_NEED_GB_UPDATE } else { F34_NEED_GB };
    let free = free_gb(&fo4.install);
    if free < need {
        return j.fail(format!("Fallout 34 needs about {need} GB free on Fallout 4's drive while it converts; there's {free} GB."));
    }
    let ctx = Ctx::system(games.clone());
    // Fallout 4's instance (made now if it hasn't one): Fallout 34 goes in as a mod of its own.
    let Some(fo4_game) = games.iter().find(|g| g.id == fo4.key) else { return j.fail("Fallout 4 isn't in the library any more.".into()) };
    let rec = match organizer::create(&ctx, fo4_game, Some("fallout4"), None) {
        Ok(r) => r,
        Err(e) => return j.fail(format!("Couldn't set up Fallout 4's mods: {e}")),
    };
    // ---- 1: the three games' mods laid over them for the installer (it checks they're there and converts with them)
    j.step(1, "Required mods into each game");
    let mut laid: Vec<String> = Vec::new();
    for id in [Some(rec.id.clone()), fo3.inst.clone(), fnv.inst.clone()].into_iter().flatten() {
        match ctx.open(&id) {
            Ok(inst) => match organizer::vfs::deploy(&inst, std::process::id(), true) {
                Ok(_) => laid.push(id),
                Err(e) => {
                    undeploy_all(&ctx, &laid);
                    return j.fail(format!("Couldn't lay {}'s mods over it: {e}", inst.rec.title));
                }
            },
            Err(e) => {
                undeploy_all(&ctx, &laid);
                return j.fail(e);
            }
        }
    }
    j.v["deployed"] = json!(laid);
    j.save();
    let undo = |ctx: &Ctx| undeploy_all(ctx, &laid);
    // ---- 2: the installer, in Fallout 4's Proton prefix
    let (zip, pick) = match fetch_f34(&mut j) {
        Ok(z) => z,
        Err(e) => {
            undo(&ctx);
            return j.fail(e);
        }
    };
    let unpacked = dir().join("f34").join(&pick.version);
    let setup = walk_named(&unpacked, "Fallout34Setup.exe", 1);
    let setup = match setup {
        Some(s) => s,
        None => {
            let _ = std::fs::remove_dir_all(&unpacked);
            if let Err(e) = hearth_gaming::mods::unpack_to(&zip, &unpacked) {
                undo(&ctx);
                return j.fail(format!("Couldn't unpack Fallout 34's installer: {e}"));
            }
            match walk_named(&unpacked, "Fallout34Setup.exe", 1) {
                Some(s) => s,
                None => {
                    undo(&ctx);
                    return j.fail("Fallout 34's installer has no Fallout34Setup.exe in it.".into());
                }
            }
        }
    };
    let inst = match ctx.open(&rec.id) {
        Ok(i) => i,
        Err(e) => {
            undo(&ctx);
            return j.fail(e);
        }
    };
    let out = inst.mods_dir.join("Fallout 34");
    let _ = std::fs::create_dir_all(&out);
    j.v["instance"] = json!(rec.id);
    j.v["out"] = json!(out);
    j.step(2, "Fallout 34's installer started in Fallout 4's Proton folder");
    let runner = match hearth_gaming::launch::proton_runner() {
        Ok(r) => r,
        Err(e) => {
            undo(&ctx);
            return j.fail(e);
        }
    };
    let (steam, libs) = hearth_gaming::launch::steam_folders();
    let prefix = fo4.prefix.clone().unwrap_or_else(|| inst.wine_prefix());
    let env = hearth_gaming::launch::umu_env(&prefix, Some(377160), steam.as_deref(), &libs);
    let win = |p: &Path| organizer::mo2::linux_to_win(p);
    let online = settings()["online"].as_bool().unwrap_or(false);
    // Its options: the defaults it ships with, Fallout 34 Online only when you added it (the board's "+ Fallout 34 Online").
    let options = if online { "SSRFix,F34Online,ReactorEnbInis,FallUIGreen" } else { "SSRFix,ReactorEnbInis,FallUIGreen" };
    let mut c = Command::new(&runner);
    c.arg(&setup).arg("--silent").arg("--fo4").arg(win(&fo4.install)).arg("--fo3").arg(win(&fo3.install)).arg("--fnv").arg(win(&fnv.install)).arg("--out").arg(win(&out)).arg("--options").arg(options).arg("--log").arg(win(&dir().join("f34-installer.log")));
    if update {
        c.arg("--update");
    }
    c.current_dir(setup.parent().unwrap_or(&unpacked));
    for (k2, v) in env {
        c.env(k2, v);
    }
    // a long run: Proton's own log stays quiet
    c.env("WINEDEBUG", "-all").env("PROTON_LOG", "0");
    let code = follow(&mut j, c, parse_f34);
    undo(&ctx);
    j.v["deployed"] = json!([]);
    if code != 0 {
        return j.fail(format!("Fallout 34's installer stopped (code {code}). Its log: {}", dir().join("f34-installer.log").display()));
    }
    // ---- 4: its bug-fix patch and the community patches came with it (payload\patches)
    j.step(4, "Bug-fix patch and Community Patches");
    // ---- 5: a profile of its own: everything you had, plus Fallout 34 and its plugins
    j.step(5, "Its own profile, and what to do in the game");
    let id = rec.id.clone();
    let Ok(mut inst) = ctx.open(&id) else { return j.fail("Fallout 4's instance went away.".into()) };
    let before = inst.profile.clone();
    let profile = "Fallout 34";
    if !inst.profiles().iter().any(|p| p == profile) {
        let _ = org(&ctx, &[id.as_str(), "profile-create", profile, "--from", before.as_str()]);
    }
    if inst.select_profile(profile).is_ok() {
        let _ = org(&ctx, &[id.as_str(), "enable", "Fallout 34"]);
        for p in plugins_in(&out) {
            let _ = org(&ctx, &[id.as_str(), "plugin-enable", p.as_str()]);
        }
        let _ = org(&ctx, &[id.as_str(), "profile-settings", "--local-saves", "on"]);
        if let Ok(mut back_to) = ctx.open(&id) {
            let _ = back_to.select_profile(&before);
        }
    }
    let _ = library_entry("f34", "Fallout 34", "fallout4", &out);
    j.v["state"] = json!("done");
    j.v["profile"] = json!(profile);
    j.v["version"] = json!(pick.version);
    j.v["finished"] = json!(hearth_gaming::util::now_ms());
    j.v["pct"] = json!(100.0);
    j.save();
    0
}

/// Fallout 34 in Hearth's library (Hearth Games, Game Mode), as an organizer instance is: Play starts
/// `hearth-mods --conversion-play f34`. (TTW's own instance has its library entry already.)
fn library_entry(id: &str, title: &str, game: &str, folder: &Path) -> Result<(), String> {
    let dir = hearth_gaming::util::data_dir().join("mods").join("modlists");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let desktop = dir.join(format!("conv-{id}.desktop"));
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let text = format!("[Desktop Entry]\nType=Application\nName={title}\nExec={} --conversion-play {id}\n", q(&exe().to_string_lossy()));
    hearth_gaming::util::write_atomic(&desktop, text.as_bytes()).map_err(|e| e.to_string())?;
    hearth_gaming::util::write_json(&dir.join(format!("conv-{id}.json")), &json!({"id": format!("conv-{id}"), "title": format!("{title} (Hearth Mod Organizer)"), "launch": desktop, "folder": folder, "game": game, "added": hearth_gaming::util::now_ms(), "note": "Whole-game conversion"}))
}

/// "Add to Steam as its own game, with its art": a shortcut that starts it the way Play does, with New Vegas's or
/// Fallout 4's pictures. Hearth Sync makes Steam's shortcut from the list.
pub fn add_to_steam(id: &'static str) -> Result<String, String> {
    let st = status(id);
    if st["state"] != "done" {
        return Err("It isn't installed yet.".into());
    }
    let games = hearth_gaming::mods_app::load_games();
    let (_, fnv, fo4) = find_games(&games);
    let base = if id == "ttw" { fnv } else { fo4 };
    let art = base.as_ref().and_then(|b| games.iter().find(|g| g.id == b.key)).map(|g| g.art.clone()).unwrap_or_default();
    let title = if id == "ttw" { "Tale of Two Wastelands" } else { "Fallout 34" };
    let file = hearth_gaming::launch::shortcuts_file();
    let mut list: Vec<Value> = hearth_gaming::util::read_json(&file).as_array().cloned().unwrap_or_default();
    let key = format!("hearth-mods:conversion:{id}");
    let launch: Vec<String> = if id == "ttw" {
        vec![exe().to_string_lossy().to_string(), "--organizer".into(), st["instance"].as_str().unwrap_or("").to_string(), "run".into()]
    } else {
        vec![exe().to_string_lossy().to_string(), "--conversion-play".into(), id.into()]
    };
    let e = json!({"id": key, "title": title, "game": format!("conversion:{id}"), "kind": "modded", "launch": launch, "cwd": hearth_gaming::util::home(),
        "cover": art.get("cover"), "wide": art.get("wide").or(art.get("hero")), "hero": art.get("hero").or(art.get("wide")), "logo": art.get("logo"), "icon": art.get("icon"), "added": hearth_gaming::util::now_ms()});
    match list.iter().position(|x| x["id"] == json!(key)) {
        Some(i) => list[i] = e,
        None => list.push(e),
    }
    hearth_gaming::util::write_json(&file, &Value::Array(list))?;
    Ok(format!("{title} is in Steam (Hearth Sync adds it the next time Steam starts)."))
}

fn undeploy_all(ctx: &Ctx, ids: &[String]) {
    for id in ids {
        if let Ok(inst) = ctx.open(id) {
            let _ = organizer::vfs::undeploy(&inst, false);
        }
    }
}

fn walk_named(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut subs = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            subs.push(p);
        } else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subs.into_iter().find_map(|s| walk_named(&s, name, depth - 1))
}

// ------------------------------------------------------------------ the window's side

pub fn update(a: &mut App, act: Act) -> Task<Msg> {
    let refresh = || Task::perform(back::work(look), |w| Msg::Conv(Act::Looked(Box::new(w))));
    match act {
        Act::Looked(w) => a.conv = *w,
        Act::Said(r) => {
            a.said = r.unwrap_or_else(|e| e);
            return refresh();
        }
        Act::Start(id) => {
            let update = a.conv.st(id)["state"] == "done";
            return Task::perform(back::work(move || start(id, update)), |r| Msg::Conv(Act::Said(r)));
        }
        Act::Pause(id) => return Task::perform(back::work(move || pause(id, true)), |r| Msg::Conv(Act::Said(r))),
        Act::Resume(id) => return Task::perform(back::work(move || pause(id, false)), |r| Msg::Conv(Act::Said(r))),
        Act::Stop(id) => return Task::perform(back::work(move || stop_and_undo(id)), |r| Msg::Conv(Act::Said(r))),
        Act::GetMpi => {
            a.said = match hearth_gaming::guided::open_in_browser(TTW_PAGE) {
                Ok(()) => "mod.pub is open in Hearth Browser: sign in (a free account), press Download on Tale of Two Wastelands, and Hearth catches the file here.".into(),
                Err(e) => e,
            };
        }
        Act::PickMpi => return Task::perform(k::pick_file("The TTW file (.mpi, or its .7z download)", &["*.mpi", "*.7z", "*.zip", "*.rar"]), |p| Msg::Conv(Act::MpiPicked(p))),
        Act::MpiPicked(Some(p)) => {
            a.said = set_setting("mpi", json!(p)).map(|_| "Got the TTW file.".to_string()).unwrap_or_else(|e| e);
            return refresh();
        }
        Act::MpiPicked(None) => {}
        Act::Open(u) => {
            let _ = hearth_gaming::guided::open_in_browser(&u);
        }
        Act::Store(name) => {
            let url = format!("steam://openurl/https://store.steampowered.com/search/?term={}", name.replace(' ', "+"));
            hearth_ui::run::detached(&["xdg-open", url.as_str()]);
        }
        Act::Online(on) => {
            a.said = set_setting("online", json!(on)).map(|_| if on { "Fallout 34 Online goes in with it (it also needs F4SE Menu Framework and FallSouls: the installer says when they're missing).".to_string() } else { "Fallout 34 Online left out.".to_string() }).unwrap_or_else(|e| e);
        }
        Act::Vnv => {
            let lists = a.modlists["gallery"]["lists"].as_array().or(a.modlists["gallery"].as_array()).cloned().unwrap_or_default();
            if let Some(i) = lists.iter().position(|l| l["title"].as_str().map(|t| t.eq_ignore_ascii_case(VNV) || t.contains(VNV)).unwrap_or(false)) {
                return crate::update(a, Msg::SetInstall(i));
            }
            a.said = "Viva New Vegas comes from Modlists & collections: pick it there (its TTW version goes on top of this).".into();
            return crate::update(a, Msg::Go(Page::Modlists));
        }
        Act::Play(id) => {
            let st = a.conv.st(id).clone();
            if id == "ttw" {
                let Some(inst) = st["instance"].as_str() else { return Task::none() };
                return Task::perform(back::call("organizer_run", json!({"id": inst, "exe": ""})), Msg::Said);
            }
            let me = exe().to_string_lossy().to_string();
            hearth_ui::run::detached(&[me.as_str(), "--conversion-play", "f34"]);
            a.said = "Starting Fallout 34 (Fallout 4 with its Fallout 34 profile; your own profile is back when you quit).".into();
        }
        Act::AddSteam(id) => return Task::perform(back::work(move || add_to_steam(id)), |r| Msg::Conv(Act::Said(r))),
        Act::Send(id) => {
            let st = a.conv.st(id).clone();
            if let Some(inst) = st["instance"].as_str() {
                a.pick = format!("instance:{inst}");
                if !a.games.iter().any(|g| g.key == a.pick) {
                    if let Some(g) = a.games.iter().find(|g| g.inst_id().as_deref() == Some(inst)) {
                        a.pick = g.key.clone();
                    }
                }
                a.pop = Some("send");
            }
        }
        Act::HowIn => {
            a.said = "In Fallout 34: load a save or start a new game, then use the Red Rocket near Sanctuary to travel to the Capital Wasteland or the Mojave. Pip-Boy colour Green is set for you (FallUI); in Pause › Mod Config › FallUI Map, set the map's background opacity to your liking.".into();
        }
    }
    Task::none()
}

pub fn refresh_task() -> Task<Msg> {
    Task::perform(back::work(look), |w| Msg::Conv(Act::Looked(Box::new(w))))
}

/// On a handheld (Ally, Legion Go, Steam Deck): converting is better done on the big PC.
pub fn handheld() -> bool {
    let r = |f: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{f}")).unwrap_or_default().trim().to_lowercase();
    let p = format!("{} {}", r("product_name"), r("product_family"));
    crate::sync::kind() == "ALLY" || p.contains("legion go") || p.contains("jupiter") || p.contains("galileo") || p.contains("steam deck") || p.contains("83e1") || p.contains("83l3") || p.contains("83n6")
}

// ------------------------------------------------------------------ the page (board 01-conversions)

fn art<'a>(title: &str, from: &str, mid: &str, to: &str, state: (String, Tag), p: &Pal) -> E<'a, Msg> {
    let gr = iced::gradient::Linear::new(iced::Degrees(135.0)).add_stop(0.0, k::rgb(from)).add_stop(0.55, k::rgb(mid)).add_stop(1.0, k::rgb(to));
    let bg = container(Space::new()).width(Length::Fill).height(Length::Fixed(150.0)).style(move |_: &iced::Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(gr))), ..container::Style::default() });
    stack![bg, container(column![k::tag::<Msg>(p, state.0, state.1), k::fill(), tb(title.to_string(), 26.0, Color::WHITE)]).padding(14.0).height(Length::Fixed(150.0))].into()
}

/// Words in a few looks (plain, quiet, bold, the accent) that wrap as one paragraph.
pub fn words<'a>(p: &Pal, parts: &[(&str, u8)], size: f32) -> E<'a, Msg> {
    use iced::widget::text::Span;
    let bold = ui::weight(iced::font::Weight::Bold);
    let spans: Vec<Span<'a, (), iced::Font>> = parts
        .iter()
        .map(|(s, kind)| {
            let sp = iced::widget::span(s.to_string()).size(size);
            match kind {
                1 => sp.color(p.muted),
                2 => sp.color(p.text).font(bold),
                3 => sp.color(p.accent),
                _ => sp.color(p.text),
            }
        })
        .collect();
    iced::widget::rich_text(spans).into()
}

fn need_row<'a>(p: &Pal, n: &Need) -> E<'a, Msg> {
    let mark = if n.ok { t("✓", 13.0, k::GREEN) } else { t("!", 13.0, k::YELLOW) };
    let words = self::words(p, &[(n.text.as_str(), 0), (n.sub.as_str(), 1)], 12.5);
    let right: E<'a, Msg> = match &n.get {
        Some(g) => crate::nav::chip(p, if matches!(g, Act::GetMpi) { "Get it" } else { "Get" }, Ch::Acc, Sz::Sm, Some(Msg::Conv(g.clone()))),
        None => t(n.right.clone(), 11.5, p.muted).wrapping(Wrapping::None).into(),
    };
    column![row![container(mark).width(Length::Fixed(16.0)), container(words).width(Length::Fill), right].spacing(10.0).align_y(iced::Center), ui::hline(Pal::mix(p.line, p.panel, 0.4))].spacing(6.0).into()
}

fn step_row<'a>(p: &Pal, n: usize, words: E<'a, Msg>, state: u8) -> E<'a, Msg> {
    // state: 0 to come, 1 now, 2 done
    let (bg, fg, label) = match state {
        2 => (Pal::mix(p.panel, k::GREEN, 0.18), k::GREEN, "✓".to_string()),
        1 => (p.accent, Color::from_rgb8(0x1a, 0x12, 0x0c), n.to_string()),
        _ => (p.panel2, p.text, n.to_string()),
    };
    let dot = container(t(label, 11.0, fg)).width(Length::Fixed(20.0)).height(Length::Fixed(20.0)).center_x(Length::Fixed(20.0)).center_y(Length::Fixed(20.0)).style(hearth_oss_kit_a::glass_box(&p, fg, bg, 10.0, Some((Pal::mix(p.line, fg, 0.3), 1.0))));
    row![dot, container(words).width(Length::Fill)].spacing(10.0).align_y(iced::alignment::Vertical::Top).into()
}

fn mins(ms: u64) -> String {
    let m = ms / 60_000;
    if m >= 60 { format!("{} h {:02} min", m / 60, m % 60) } else { format!("{m} min") }
}

/// "about 1 h 05 min left": from how far it's come and how long it's been at it (pauses left out).
fn left(st: &Value) -> String {
    let pct = st["pct"].as_f64().unwrap_or(0.0);
    let start = st["started"].as_u64().unwrap_or(0);
    if pct < 1.0 || start == 0 {
        return "working out how long it takes".into();
    }
    let now = st["pausedAt"].as_u64().filter(|_| st["state"] == "paused").unwrap_or_else(hearth_gaming::util::now_ms);
    let spent = now.saturating_sub(start).saturating_sub(st["pausedFor"].as_u64().unwrap_or(0));
    let rest = (spent as f64 * (100.0 - pct) / pct) as u64;
    format!("about {} left", mins(rest))
}

fn state_tag(st: &Value, ready: bool, needs: usize) -> (String, Tag) {
    match st["state"].as_str().unwrap_or("") {
        "running" => (format!("CONVERTING · {}%", st["pct"].as_f64().unwrap_or(0.0) as u32), Tag::Bl),
        "paused" => (format!("PAUSED · {}%", st["pct"].as_f64().unwrap_or(0.0) as u32), Tag::Warn),
        "done" => ("INSTALLED".into(), Tag::Ok),
        "failed" | "stopped" => ("STOPPED".into(), Tag::Bad),
        _ if ready => ("READY TO INSTALL".into(), Tag::Ok),
        _ => (format!("NEEDS {needs} THING{}", if needs == 1 { "" } else { "S" }), Tag::Warn),
    }
}

fn ttw_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let w = &a.conv;
    let st = &w.ttw_st;
    let state = st["state"].as_str().unwrap_or("");
    let ready = w.ready("ttw");
    let needs = w.ttw.iter().filter(|n| !n.ok).count();
    let mut needs_c = Column::new().spacing(6.0).push(k::cap::<Msg>(&p, "What it needs"));
    for n in &w.ttw {
        needs_c = needs_c.push(need_row(&p, n));
    }
    if w.mpi.is_none() && state != "done" {
        needs_c = needs_c.push(row![k::mu1::<Msg>(&p, "Already downloaded it?", 11.0), crate::nav::click(t(" Choose the file", 11.0, p.accent), Some(Msg::Conv(Act::PickMpi)))]);
    }
    let cur = st["step"].as_u64().unwrap_or(0) as usize;
    let running = matches!(state, "running" | "paused");
    let sst = |i: usize| -> u8 {
        if state == "done" || (running && i < cur) || (i == 1 && w.mpi.is_some()) { 2 } else if running && i == cur { 1 } else { 0 }
    };
    let mut how = Column::new().spacing(6.0).push(k::cap::<Msg>(&p, "How Hearth does it"));
    how = how.push(step_row(&p, 1, t("\"Get it\" opens mod.pub in Hearth Browser; you press Download and Hearth catches the file", 12.5, p.text).into(), sst(1)));
    let mut s2 = Column::new().push(words(&p, &[("Hearth's own Linux installer builds TTW from your two games ", 0), ("(no Proton, about 1 hour)", 1)], 12.5));
    if running && cur == 2 {
        s2 = s2.push(k::gap(1.0, 6.0)).push(k::bar(&p, (st["pct"].as_f64().unwrap_or(0.0) / 100.0) as f32, 8.0, Length::Fill)).push(k::mu(&p, format!("{} · {}", left(st), ui::fit(st["phase"].as_str().unwrap_or(""), 60)), 11.0));
    }
    how = how.push(step_row(&p, 2, s2.into(), sst(2)));
    how = how.push(step_row(&p, 3, words(&p, &[("A new New Vegas setup ", 0), ("\"Tale of Two Wastelands\"", 2), (" with its own mods and saves; your plain New Vegas stays as it is", 0)], 12.5), sst(3)));
    let actions: E<'_, Msg> = match state {
        "running" => row![crate::nav::chip(&p, "Pause", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Pause("ttw")))), crate::nav::chip(&p, "Stop and undo", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Stop("ttw"))))].spacing(8.0).into(),
        "paused" => row![crate::nav::chip(&p, "Go on", Ch::Acc, Sz::Lg, Some(Msg::Conv(Act::Resume("ttw")))), crate::nav::chip(&p, "Stop and undo", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Stop("ttw"))))].spacing(8.0).into(),
        "done" => row![crate::nav::chip(&p, "▶ Play", Ch::Acc, Sz::Lg, Some(Msg::Conv(Act::Play("ttw")))), crate::nav::chip(&p, "+ Viva New Vegas on top", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Vnv)))].spacing(8.0).into(),
        _ => row![crate::nav::chip(&p, "Install Tale of Two Wastelands", Ch::Acc, Sz::Lg, ready.then_some(Msg::Conv(Act::Start("ttw")))), crate::nav::chip(&p, "+ Viva New Vegas on top", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Vnv)))].spacing(8.0).into(),
    };
    let mut body = Column::new()
        .spacing(12.0)
        .push(words(&p, &[("Fallout 3 and New Vegas as ", 0), ("one game in New Vegas", 2), (": walk from the Capital Wasteland to the Mojave, one character, every DLC. ", 0), ("TTW team · free", 1)], 12.5))
        .push(needs_c)
        .push(how);
    if let Some(e) = st["error"].as_str().filter(|_| matches!(state, "failed" | "stopped")) {
        body = body.push(k::para(k::RED, e.to_string(), 11.5));
    }
    body = body.push(Space::new().height(Length::Fill)).push(actions);
    card(&p, column![art("Tale of Two Wastelands", "#8a6a3a", "#3a2a14", "#1a2430", state_tag(st, ready, needs), &p), container(scrollable(body).height(Length::Fill)).padding(k::pad(14.0, 16.0, 14.0, 16.0)).height(Length::Fill)].into(), state == "running" || state == "paused")
}

fn f34_card(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let w = &a.conv;
    let st = &w.f34_st;
    let state = st["state"].as_str().unwrap_or("");
    let ready = w.ready("f34");
    let needs = w.f34.iter().filter(|n| !n.ok).count();
    let mut needs_c = Column::new().spacing(6.0).push(k::cap::<Msg>(&p, "What it needs"));
    for n in &w.f34 {
        needs_c = needs_c.push(need_row(&p, n));
    }
    let mut chips = Row::new().spacing(5.0);
    for (name, got, url) in &w.reqs {
        let c = if *got { k::GREEN } else { p.muted };
        let chip = container(t(name.to_string(), 11.0, if *got { Pal::mix(p.text, k::GREEN, 0.6) } else { p.text })).padding(k::pad(2.0, 7.0, 2.0, 7.0)).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel2, 6.0, Some((Pal::mix(p.line, c, if *got { 0.5 } else { 0.0 }), 1.0))));
        chips = chips.push(crate::nav::click(chip, (!*got).then(|| Msg::Conv(Act::Open(url.to_string())))));
    }
    let cur = st["step"].as_u64().unwrap_or(0) as usize;
    let running = matches!(state, "running" | "paused");
    let sst = |i: usize| -> u8 {
        if state == "done" || (running && i < cur) { 2 } else if running && i == cur { 1 } else { 0 }
    };
    let mut conv = Column::new().spacing(6.0).push(k::cap::<Msg>(&p, if state == "done" { "Converted" } else { "Converting" }));
    conv = conv.push(step_row(&p, 1, t("Required mods into each game", 12.5, p.text).into(), sst(1)));
    conv = conv.push(step_row(&p, 2, t("Fallout 34's installer started in Fallout 4's Proton folder", 12.5, p.text).into(), sst(2)));
    let mut s3 = Column::new().push({
        let phase = if running && cur == 3 { ui::fit(st["phase"].as_str().unwrap_or("Converting"), 60) } else { "Converting Fallout 3's and the Mojave's worlds".to_string() };
        let tail = if running && cur == 3 { format!(" · step 3 of 5 · {}%", st["pct"].as_f64().unwrap_or(0.0) as u32) } else { String::new() };
        words(&p, &[(phase.as_str(), 0), (tail.as_str(), 1)], 12.5)
    });
    if running && cur == 3 {
        s3 = s3.push(k::gap(1.0, 6.0)).push(k::bar(&p, (st["pct"].as_f64().unwrap_or(0.0) / 100.0) as f32, 8.0, Length::Fill)).push(k::mu(&p, format!("{} · the PC won't sleep · close your games: it needs the memory", left(st)), 11.0));
    }
    conv = conv.push(step_row(&p, 3, s3.into(), sst(3)));
    conv = conv.push(step_row(&p, 4, words(&p, &[("Bug-fix patch and Community Patches ", 0), ("(Nexus 111001)", 1)], 12.5), sst(4)));
    conv = conv.push(step_row(&p, 5, column![words(&p, &[("In-game: Pip-Boy colour Green (FallUI), map opacity in MCM", 0), (" · ", 1)], 12.5), crate::nav::click(t("Hearth shows how", 12.5, p.accent), Some(Msg::Conv(Act::HowIn)))].into(), sst(5)));
    let online = settings()["online"].as_bool().unwrap_or(false);
    let online_link = crate::nav::click(t(if online { "✓ Fallout 34 Online (co-op)" } else { "+ Fallout 34 Online (co-op)" }, 12.0, p.accent), Some(Msg::Conv(Act::Online(!online))));
    let pick_version = f34_pick().version;
    let newer = state == "done" && st["version"].as_str().map(|v| v != pick_version).unwrap_or(false);
    let actions: E<'_, Msg> = match state {
        "running" => row![crate::nav::chip(&p, "Pause", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Pause("f34")))), crate::nav::chip(&p, "Stop and undo", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Stop("f34")))), k::fill(), online_link].spacing(8.0).align_y(iced::Center).into(),
        "paused" => row![crate::nav::chip(&p, "Go on", Ch::Acc, Sz::Lg, Some(Msg::Conv(Act::Resume("f34")))), crate::nav::chip(&p, "Stop and undo", Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Stop("f34")))), k::fill(), online_link].spacing(8.0).align_y(iced::Center).into(),
        "done" => row![crate::nav::chip(&p, "▶ Play", Ch::Acc, Sz::Lg, Some(Msg::Conv(Act::Play("f34")))), crate::nav::chip(&p, if newer { format!("Update to {pick_version}") } else { "Convert again".into() }, Ch::Plain, Sz::Lg, Some(Msg::Conv(Act::Start("f34")))), k::fill(), online_link].spacing(8.0).align_y(iced::Center).into(),
        _ => row![crate::nav::chip(&p, "Install Fallout 34", Ch::Acc, Sz::Lg, ready.then_some(Msg::Conv(Act::Start("f34")))), k::fill(), online_link].spacing(8.0).align_y(iced::Center).into(),
    };
    let mut body = Column::new()
        .spacing(12.0)
        .push(words(&p, &[("Fallout 3 and New Vegas ", 0), ("rebuilt in Fallout 4", 2), (": the Capital Wasteland and the Mojave reached from the Red Rocket near Sanctuary. ", 0), ("by Cobalt · free · co-op with Fallout 34 Online", 1)], 12.5))
        .push(needs_c)
        .push(chips.wrap())
        .push(conv);
    if w.f34_free_gb > 0 && w.f34_free_gb < F34_NEED_GB && state != "done" && !running {
        body = body.push(k::para(k::YELLOW, format!("It needs about {F34_NEED_GB} GB free on Fallout 4's drive while it converts (less afterwards); there's {} GB.", w.f34_free_gb), 11.5));
    }
    if let Some(e) = st["error"].as_str().filter(|_| matches!(state, "failed" | "stopped")) {
        body = body.push(k::para(k::RED, e.to_string(), 11.5));
    }
    body = body.push(Space::new().height(Length::Fill)).push(actions);
    card(&p, column![art("Fallout 34", "#3a6a7a", "#14303a", "#2a2410", state_tag(st, ready, needs), &p), container(scrollable(body).height(Length::Fill)).padding(k::pad(14.0, 16.0, 14.0, 16.0)).height(Length::Fill)].into(), running)
}

fn card<'a>(p: &Pal, inner: E<'a, Msg>, picked: bool) -> E<'a, Msg> {
    container(inner).width(Length::FillPortion(1)).height(Length::Fill).clip(true).style(hearth_oss_kit_a::glass_box(&p, p.text, p.panel, p.r(14.0), Some((if picked { p.accent } else { p.line }, if picked { 2.0 } else { 1.0 })))).into()
}

fn yours(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let mut c = Column::new().spacing(8.0).push(k::h2::<Msg>(&p, "Your conversions"));
    for (id, title, from, to) in [("ttw", "Tale of Two Wastelands", "#8a6a3a", "#1a2430"), ("f34", "Fallout 34", "#3a6a7a", "#2a2410")] {
        let st = a.conv.st(id);
        let state = st["state"].as_str().unwrap_or("");
        let pct = st["pct"].as_f64().unwrap_or(0.0) as u32;
        let words = match state {
            "running" => format!("converting · {pct}%"),
            "paused" => format!("paused · {pct}%"),
            "done" => format!("installed{}", st["finished"].as_u64().map(|f| format!(" · {}", hearth_ui::time::when((f / 1000) as i64))).unwrap_or_default()),
            "failed" | "stopped" => "stopped · see its card".into(),
            _ => "not installed yet".into(),
        };
        let right: E<'_, Msg> = match state {
            "running" | "paused" => k::tag(&p, format!("{pct}%"), Tag::Bl),
            "done" => row![crate::nav::chip(&p, "▶ Play", Ch::Acc, Sz::Sm, Some(Msg::Conv(Act::Play(if id == "ttw" { "ttw" } else { "f34" })))), crate::nav::chip(&p, "Add to Steam", Ch::Plain, Sz::Sm, Some(Msg::Conv(Act::AddSteam(if id == "ttw" { "ttw" } else { "f34" }))))].spacing(6.0).into(),
            _ => crate::nav::chip(&p, "Install", Ch::Plain, Sz::Sm, a.conv.ready(id).then_some(Msg::Conv(Act::Start(if id == "ttw" { "ttw" } else { "f34" })))),
        };
        let gr = iced::gradient::Linear::new(iced::Degrees(135.0)).add_stop(0.0, k::rgb(from)).add_stop(1.0, k::rgb(to));
        let th = container(Space::new()).width(Length::Fixed(30.0)).height(Length::Fixed(30.0)).style(move |_: &iced::Theme| container::Style { background: Some(iced::Background::Gradient(iced::Gradient::Linear(gr))), border: iced::Border { radius: 6.0.into(), ..iced::Border::default() }, ..container::Style::default() });
        c = c.push(row![th, column![tb(title.to_string(), 14.0, p.text), k::mu(&p, words, 11.0)].spacing(1.0).width(Length::Fill), right].spacing(10.0).align_y(iced::Center));
    }
    k::card_fit(&p, c)
}

fn when_done(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let line = |icon: &str, bold: &str, rest: &str| -> E<'static, Msg> {
        row![container(t(icon.to_string(), 12.0, p.text)).width(Length::Fixed(18.0)), container(words(&p, &[(bold, 2), (rest, 0)], 12.5)).width(Length::Fill)].spacing(10.0).into()
    };
    k::card_fit(
        &p,
        column![
            k::h2::<Msg>(&p, "When it's done"),
            line("▶", "Play", " starts it with its script extender, from here, Hearth Games and Steam's Game Mode"),
            line("+", "Add to Steam", " as its own game, with its art"),
            line("⟲", "", "Your plain Fallout 3, New Vegas and Fallout 4 still play as before; their saves are kept apart"),
            line("⇩", "", "Updates to TTW or Fallout 34 show in Updates & going back; nothing updates by itself"),
        ]
        .spacing(10.0),
    )
}

fn note<'a>(p: &Pal, bold: &str, words: String, c: Color, send: Option<Msg>) -> E<'a, Msg> {
    let mut r = Column::new().spacing(4.0).push(self::words(p, &[(bold, 2), (words.as_str(), 0)], 12.0));
    if let Some(m) = send {
        r = r.push(crate::nav::click(t("Send it to a device", 12.0, p.accent), Some(m)));
    }
    container(r).padding(10.0).width(Length::Fill).style(hearth_oss_kit_a::glass_box(&p, p.text, Pal::mix(p.panel, c, 0.14), p.r(10.0), Some((Pal::mix(p.line, c, 0.55), 1.0)))).into()
}

pub fn page(a: &App) -> E<'_, Msg> {
    let p = a.p;
    let w = &a.conv;
    let found_ok = w.fo3.is_some() && w.fnv.is_some() && w.fo4.is_some();
    let head = row![
        column![k::h1::<Msg>(&p, "Whole-game conversions"), k::mu(&p, "One Fallout played inside another · Hearth checks you own the games, gets what it can, runs the long part, and gives you one ▶ Play", 12.0)].spacing(4.0),
        k::fill(),
        k::tag::<Msg>(&p, w.found_words(), if found_ok { Tag::Ok } else { Tag::Warn })
    ]
    .spacing(14.0)
    .align_y(iced::alignment::Vertical::Bottom);
    if !w.checked {
        return container(column![head, k::mu(&p, "Looking for Fallout 3, New Vegas and Fallout 4…", 13.0)].spacing(14.0)).padding(k::pad(18.0, 20.0, 18.0, 20.0)).into();
    }
    let done = ["ttw", "f34"].into_iter().find(|i| a.conv.st(i)["state"] == "done");
    let hand = handheld();
    let big = if hand { "Nvidia PC".to_string() } else { crate::sync::here() };
    let small = if hand { "this device".to_string() } else { a.devices.iter().filter_map(|d| d["name"].as_str()).find(|n| { let l = n.to_lowercase(); l.contains("legion") || l.contains("ally") || l.contains("deck") }).unwrap_or("the Legion").to_string() };
    let device_note = note(
        &p,
        "On a handheld:",
        format!(" converting takes 2–4 hours on Fallout 34. Hearth can do it on your {big} and send the result to {small}."),
        k::BLUE,
        done.filter(|_| !a.devices.is_empty() && !hand).map(|i| Msg::Conv(Act::Send(if i == "ttw" { "ttw" } else { "f34" }))),
    );
    let right = column![yours(a), when_done(a), device_note, note(&p, "", "The games' files are never shared or downloaded: both conversions are built from your own copies.".into(), k::YELLOW, None)].spacing(14.0).width(Length::Fixed(430.0));
    let body = column![head, row![ttw_card(a), f34_card(a), right].spacing(16.0).height(Length::Fill)].spacing(14.0);
    container(body).padding(k::pad(18.0, 20.0, 14.0, 20.0)).height(Length::Fill).into()
}

/// For the Updates page: a newer Fallout 34 than the one converted (nothing updates by itself; Update there starts
/// the installer's "update only what changed").
pub fn updates() -> Vec<Value> {
    let st = status("f34");
    let to = f34_pick().version;
    if st["state"] == "done" && st["version"].as_str().map(|v| v != to).unwrap_or(false) {
        return vec![json!({"conversion": "f34", "name": "Fallout 34", "game": "Fallout 4", "from": st["version"], "to": to})];
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallout_34_needs_only_the_base_fallout_3_and_new_vegas() {
        let none: Vec<String> = Vec::new();
        let fo3 = vec!["Anchorage".to_string(), "Zeta".to_string()];
        let fnv = vec!["DeadMoney".to_string()];
        let (block, note) = super::f34_dlc(&fo3, &fnv, &none);
        assert!(block.is_empty(), "Fallout 3 and New Vegas DLC never block Fallout 34");
        let n = note.unwrap();
        assert!(n.contains("Fallout 3 without Anchorage, Zeta") && n.contains("New Vegas without DeadMoney"), "{n}");
        let (block, _) = super::f34_dlc(&none, &none, &vec!["DLCCoast".to_string()]);
        assert_eq!(block, vec!["Fallout 4 misses DLCCoast".to_string()]);
        assert_eq!(super::f34_dlc(&none, &none, &none), (Vec::new(), None));
    }

    #[test]
    fn reads_both_installers_progress() {
        assert_eq!(parse_ttw("2026-11-30T01:00:00 INFO Progress: 42% - Patching assets"), Some((42.0, "Patching assets".into())));
        assert_eq!(parse_ttw("Extracting BSA"), None);
        assert_eq!(parse_f34("[ 58.3%] Converting the Mojave's worldspace"), Some((58.3, "Converting the Mojave's worldspace".into())));
        assert_eq!(parse_f34("[100.0%] Done"), Some((100.0, "Done".into())));
        assert_eq!(parse_f34("no progress here"), None);
    }

    #[test]
    fn reads_a_windows_programs_version() {
        // VS_FIXEDFILEINFO: signature, struct version, then FileVersionMS / LS
        let mut b = vec![0u8; 64];
        b.extend_from_slice(&[0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0]);
        b.extend_from_slice(&((1u32 << 16) | 10).to_le_bytes());
        b.extend_from_slice(&((984u32 << 16) | 0).to_le_bytes());
        b.extend_from_slice(&[0u8; 32]);
        let d = std::env::temp_dir().join(format!("conv-ver-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("Fallout4.exe");
        std::fs::write(&f, &b).unwrap();
        assert_eq!(exe_version(&f).as_deref(), Some("1.10.984"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_required_mod_is_seen_in_the_game_or_in_a_mod_that_is_on() {
        let d = std::env::temp_dir().join(format!("conv-has-{}", std::process::id()));
        let game = d.join("Fallout 4");
        let m = d.join("mods/Buffout 4");
        let f4se = d.join("mods/F4SE");
        std::fs::create_dir_all(game.join("Data")).unwrap();
        std::fs::create_dir_all(m.join("F4SE/Plugins")).unwrap();
        std::fs::create_dir_all(f4se.join("Root")).unwrap();
        std::fs::write(m.join("F4SE/Plugins/Buffout4.dll"), b"x").unwrap();
        std::fs::write(f4se.join("Root/f4se_loader.exe"), b"x").unwrap();
        std::fs::write(game.join("Data/DCInteriors_ArmoredCompanions.esp"), b"x").unwrap();
        let mods = vec![m.clone(), f4se.clone()];
        assert!(has_file(&game, &mods, "Data/F4SE/Plugins/Buffout4.dll"));
        assert!(has_file(&game, &mods, "f4se_loader.exe"));
        assert!(has_file(&game, &mods, "Data/DCInteriors*"));
        assert!(!has_file(&game, &mods, "Data/F4SE/Plugins/XDI.dll"));
        assert!(!has_file(&game, &[], "f4se_loader.exe"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_newest_installer_on_the_release_is_the_one_used() {
        let sha = "ab".repeat(32);
        let asset = |name: &str, size: u64, state: &str, digest: &str| json!({"name": name, "size": size, "state": state, "digest": digest, "browser_download_url": "https://elsewhere.example/x.zip"});
        let good = format!("sha256:{sha}");
        // the release as it is on Dec 9, 2026: only 0.9.195
        let now = json!({"assets": [asset("Fallout34_Installer_v0.9.195.zip", F34_SIZE, "uploaded", &format!("sha256:{F34_SHA256}"))]});
        assert_eq!(f34_from_release(&now), Some(f34_built_in()));
        // a newer one is picked by number (0.9.200 and 0.10.1 beat 0.9.195; 0.9.1000 isn't read as older), its address built here
        let later = json!({"assets": [
            asset("Fallout34_Installer_v0.9.195.zip", F34_SIZE, "uploaded", &format!("sha256:{F34_SHA256}")),
            asset("Fallout34_Installer_v0.10.1.zip", 230_000_000, "uploaded", &good),
            asset("Fallout34_Installer_v0.9.200.zip", 220_000_000, "uploaded", &good),
        ]});
        let n = f34_from_release(&later).unwrap();
        assert_eq!(n.version, "0.10.1");
        assert_eq!(n.url, "https://github.com/Dragongamer9/hearth-os/releases/download/mods-fallout34/Fallout34_Installer_v0.10.1.zip");
        assert_eq!(n.sha256, sha);
        // never: an older one, one still uploading, one with no SHA-256, a tiny file, another file name
        for bad in [
            asset("Fallout34_Installer_v0.9.148.zip", 211_140_448, "uploaded", &good),
            asset("Fallout34_Installer_v0.9.300.zip", 220_000_000, "starter", &good),
            asset("Fallout34_Installer_v0.9.300.zip", 220_000_000, "uploaded", ""),
            asset("Fallout34_Installer_v0.9.300.zip", 220_000_000, "uploaded", "sha256:xyz"),
            asset("Fallout34_Installer_v0.9.300.zip", 4_000, "uploaded", &good),
            asset("Fallout34_Installer_v0_9_300.zip", 220_000_000, "uploaded", &good),
            asset("Fallout34_Installer_v9.9.9/../x.zip", 220_000_000, "uploaded", &good),
            asset("Something_else_v9.9.9.zip", 220_000_000, "uploaded", &good),
        ] {
            assert_eq!(f34_from_release(&json!({"assets": [bad.clone()]})), None, "{bad}");
        }
        // an empty release (as it was for ten minutes on Dec 9) or no answer: the built-in one is used
        assert_eq!(f34_from_release(&json!({"assets": []})), None);
        assert_eq!(f34_from_release(&json!({"message": "Not Found"})), None);
        assert!(f34_ver("0.9.1000") > f34_ver("0.9.195"));
        assert_eq!(f34_ver("0.9.x"), None);
    }

    #[test]
    fn the_hosted_installer_is_pinned() {
        assert!(F34_URL.ends_with(&format!("Fallout34_Installer_v{F34_VERSION}.zip")));
        assert_eq!(F34_SHA256.len(), 64);
        assert_eq!(REQS.iter().filter(|r| r.chip != "ReShade").count(), 15);
    }
}
