//! The organizer's view of the game's Data folder, without changing the game's files.
//!
//! MO2 builds its view with USVFS (hooking the game's file calls on Windows). On Linux Hearth builds it for real:
//! - resolve(): every enabled mod's files merged by priority (higher wins), matched without regard to case the way
//!   Windows (and Wine) see them, using the game's own spelling of folders it already has; `.mohidden` files and
//!   folders and each mod's meta.ini are left out;
//! - overlay (preferred): the winners are hard-linked into a layer (instance/.hearth/layer) and fuse-overlayfs lays
//!   it over the game's Data folder, with the instance's overwrite folder on top for whatever the game writes, so
//!   the game folder itself is never changed;
//! - links (fallback, when fuse-overlayfs isn't there or won't mount): mods.rs's link deploy puts the winners in the
//!   Data folder, setting aside every game file it replaces; un-deploying puts them all back and moves anything the
//!   game wrote there into overwrite, leaving the folder as it was.
//! - the Root builder (MO2's "Root Builder"): what a mod keeps in a Root/ folder, and a script extender's loader and
//!   DLLs at a mod's top, go next to the game's exe, not into Data: linked into the game's own folder while it runs
//!   (setting aside any game file they replace) and taken out again afterwards, so Update SKSE's newer loader is the
//!   one that starts.
//! Profile files (plugins.txt, the profile's own inis and saves) are swapped into the game's Proton folder while it
//! runs and put back afterwards. What's deployed is written down first (instance/.hearth/active.json), so a crash
//! is undone at the next run or at sign-in (hearth-mods --remount).

use super::Instance;
use crate::mods::{self, overlay, Ledger, Want};
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------ case-insensitive paths

/// A child of `dir` named `name` ignoring case (the exact name first).
pub fn ci_find(dir: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() { return Some(dir.to_path_buf()); }
    let exact = dir.join(name);
    if std::fs::symlink_metadata(&exact).is_ok() { return Some(exact); }
    let rd = std::fs::read_dir(dir).ok()?;
    for e in rd.flatten() { if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) { return Some(e.path()); } }
    None
}
/// `rel` under `base`, each part matched ignoring case; None when a part isn't there.
pub fn ci_resolve(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut cur = base.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." { return None; }
        cur = ci_find(&cur, part)?;
    }
    Some(cur)
}
/// `rel` under `base`, reusing the spelling of the parts that are already there (the rest as given).
pub fn ci_join(base: &Path, rel: &str) -> PathBuf {
    let mut cur = base.to_path_buf();
    let mut found = true;
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty() && *p != "." && *p != "..") {
        if found { if let Some(p) = ci_find(&cur, part) { cur = p; continue; } found = false; }
        cur.push(part);
    }
    cur
}

// ------------------------------------------------------------------ the merged view

/// Something with files for the view: a mod's folder, or overwrite (always last, so it wins).
#[derive(Debug, Clone)]
pub struct Source { pub name: String, pub dir: PathBuf }

#[derive(Debug, Clone)]
pub struct Entry {
    /// The path in the view, in its one spelling.
    pub rel: String,
    /// The source that wins it, and the ones it beats (lowest first).
    pub winner: usize,
    pub losers: Vec<usize>,
    pub src: PathBuf,
}

#[derive(Debug, Default)]
pub struct View {
    /// lower-case path → entry.
    pub files: BTreeMap<String, Entry>,
    /// Files left out with .mohidden: (source, path).
    pub hidden: Vec<(usize, String)>,
    /// The game's own files in the folder: lower-case path → its spelling.
    pub base: BTreeMap<String, String>,
}

fn is_hidden(rel: &str) -> bool { rel.split('/').any(|p| p.to_ascii_lowercase().ends_with(".mohidden")) }

/// The one spelling of a path: folders as first seen (the game's own first), the file as the game has it.
fn canonical(dirs: &mut HashMap<String, String>, base: &BTreeMap<String, String>, rel: &str) -> String {
    let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
    let mut out = String::new();
    for (i, p) in parts.iter().enumerate() {
        let cand = if out.is_empty() { p.to_string() } else { format!("{out}/{p}") };
        let key = cand.to_lowercase();
        out = if i + 1 == parts.len() { base.get(&key).cloned().unwrap_or(cand) } else { dirs.entry(key).or_insert(cand).clone() };
    }
    out
}

fn rel_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    util::files_under(dir, &mut files);
    files.into_iter().filter_map(|f| { let r = f.strip_prefix(dir).ok()?.to_string_lossy().replace('\\', "/"); if r.is_empty() { None } else { Some((r, f)) } }).collect()
}

/// Merges the sources (lowest priority first) over the game's folder `base`.
pub fn resolve(base: Option<&Path>, sources: &[Source]) -> View {
    let mut dirs: HashMap<String, String> = HashMap::new();
    let mut view = View::default();
    if let Some(b) = base {
        let none = BTreeMap::new();
        for (rel, _) in rel_files(b) {
            let c = canonical(&mut dirs, &none, &rel);
            view.base.insert(c.to_lowercase(), c);
        }
    }
    for (i, s) in sources.iter().enumerate() {
        for (rel, f) in rel_files(&s.dir) {
            if rel.eq_ignore_ascii_case("meta.ini") { continue; }
            if is_hidden(&rel) { view.hidden.push((i, rel)); continue; }
            let c = canonical(&mut dirs, &view.base, &rel);
            let key = c.to_lowercase();
            match view.files.get_mut(&key) {
                Some(e) => { let w = e.winner; e.losers.push(w); e.winner = i; e.src = f; }
                None => { view.files.insert(key, Entry { rel: c, winner: i, losers: Vec::new(), src: f }); }
            }
        }
    }
    view
}

/// Each source's conflicts: the sources it beats, the ones it loses to, and how many files each way.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conflicts { pub wins_over: BTreeSet<usize>, pub loses_to: BTreeSet<usize>, pub winning: usize, pub losing: usize, pub files: usize, pub hidden: usize }

pub fn conflicts(view: &View, n: usize) -> Vec<Conflicts> {
    let mut out = vec![Conflicts::default(); n];
    for e in view.files.values() {
        if e.winner < n {
            out[e.winner].files += 1;
            if !e.losers.is_empty() { out[e.winner].winning += 1; out[e.winner].wins_over.extend(e.losers.iter().copied()); }
        }
        for &l in &e.losers { if l < n { out[l].files += 1; out[l].losing += 1; out[l].loses_to.insert(e.winner); } }
    }
    for (i, _) in &view.hidden { if *i < n { out[*i].hidden += 1; } }
    out
}

/// One source's files with who wins each (for the conflicts screen).
pub fn files_of(view: &View, i: usize, names: &[String]) -> Value {
    let name = |j: usize| names.get(j).cloned().unwrap_or_default();
    let mut list: Vec<Value> = view.files.values().filter(|e| e.winner == i || e.losers.contains(&i)).map(|e| {
        if e.winner == i { json!({"path": e.rel, "status": if e.losers.is_empty() { "alone" } else { "wins" }, "over": e.losers.iter().map(|&j| name(j)).collect::<Vec<_>>(), "replacesGameFile": view.base.contains_key(&e.rel.to_lowercase())}) }
        else { json!({"path": e.rel, "status": "loses", "to": name(e.winner)}) }
    }).collect();
    list.extend(view.hidden.iter().filter(|(j, _)| *j == i).map(|(_, r)| json!({"path": r, "status": "hidden"})));
    Value::Array(list)
}

/// Links the view's winners (all but `skip`) into `layer`, made afresh. Hard links (no space, instant), symbolic
/// links where hard links can't go (another drive).
pub fn build_layer(view: &View, skip: Option<usize>, layer: &Path) -> Result<usize, String> {
    if layer.exists() { std::fs::remove_dir_all(layer).map_err(|e| format!("Couldn't clear the old view ({e})"))?; }
    std::fs::create_dir_all(layer).map_err(|e| e.to_string())?;
    let mut n = 0;
    for e in view.files.values() {
        if Some(e.winner) == skip { continue; }
        let Some(rel) = util::clean_rel(&e.rel) else { continue };
        let dest = layer.join(rel);
        if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|er| format!("Couldn't build the view ({er})"))?; }
        if std::fs::hard_link(&e.src, &dest).is_err() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&e.src, &dest).map_err(|er| format!("Couldn't link {} ({er})", e.rel))?;
            #[cfg(not(unix))]
            std::fs::copy(&e.src, &dest).map_err(|er| format!("Couldn't copy {} ({er})", e.rel))?;
        }
        n += 1;
    }
    Ok(n)
}

// ------------------------------------------------------------------ the Root builder

/// Where a mod's file goes when it belongs next to the game's exe rather than in Data: its path under Root/, or a
/// script extender's loader or DLL kept at the mod's top (skse64_loader.exe, skse64_1_6_1170.dll, f4se_loader.exe…).
pub fn root_rel(rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    let l = rel.to_ascii_lowercase();
    if l.starts_with("root/") {
        let r = &rel[5..];
        return (!r.is_empty()).then(|| r.to_string());
    }
    (!rel.contains('/') && is_extender_file(&l)).then(|| rel.clone())
}

fn is_extender_file(l: &str) -> bool {
    const SE: [&str; 7] = ["skse64_", "sksevr_", "skse_", "f4se_", "f4sevr_", "nvse_", "fose_"];
    let se = SE.iter().any(|p| l.starts_with(p)) || l.starts_with("obse_");
    se && (l.ends_with("_loader.exe") || l.ends_with(".dll"))
}

/// Takes the Root builder's files out of a Data view (when the game has a Data folder of its own), as what to put
/// in the game's own folder: full path → the winning mod's file.
pub fn split_root(view: &mut View, sources: &[Source], game_dir: &Path, skip: Option<usize>) -> BTreeMap<String, Want> {
    let keys: Vec<String> = view.files.iter().filter(|(_, e)| root_rel(&e.rel).is_some()).map(|(k, _)| k.clone()).collect();
    let mut want = BTreeMap::new();
    for k in keys {
        let Some(e) = view.files.remove(&k) else { continue };
        if Some(e.winner) == skip { continue; }
        let Some(rel) = root_rel(&e.rel) else { continue };
        let Some(clean) = util::clean_rel(&rel) else { continue };
        let name = sources.get(e.winner).map(|s| s.name.clone()).unwrap_or_default();
        // the game's own spelling of a file it has (Windows ignores case; Linux doesn't)
        let dest = ci_resolve(game_dir, &rel).unwrap_or_else(|| game_dir.join(clean));
        want.insert(dest.to_string_lossy().to_string(), Want { by: format!("root:{name}"), label: name, src: e.src, root: game_dir.to_path_buf() });
    }
    want
}

// ------------------------------------------------------------------ deploying

/// What's deployed, written before anything is changed.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Active {
    /// overlay or hardlink.
    pub mode: String,
    /// The game folder the view is on (its Data folder).
    pub target: PathBuf,
    /// The hearth-mods that runs the game (0: deployed by hand).
    pub pid: u32,
    pub since: u64,
    pub profile: String,
    pub swaps: Vec<Swap>,
    /// Links: what's in place, and every file and folder that was in the target before.
    pub ledger: Ledger,
    pub base: Vec<String>,
    pub notes: Vec<String>,
    /// The start of the computer it was deployed in (/proc/sys/kernel/random/boot_id): after a restart the process
    /// number in `pid` may belong to another hearth-mods, so a deploy from before is never taken as still running.
    pub boot: String,
    /// The Root builder: what's next to the game's exe for the run (its own ledger: set aside and put back the same way).
    pub root: Ledger,
}

/// A file (or the saves folder) of the profile put in the game's place for the run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Swap {
    pub path: PathBuf,
    /// Where the game's own file went meanwhile.
    pub backup: Option<PathBuf>,
    /// Copied back here afterwards (the profile's own inis, which the game may change).
    pub back_to: Option<PathBuf>,
    /// A link to the profile's saves folder.
    pub link: bool,
}

fn active_file(inst: &Instance) -> PathBuf { inst.hearth_dir().join("active.json") }
pub fn read_active(inst: &Instance) -> Option<Active> {
    std::fs::read(active_file(inst)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}
fn write_active(inst: &Instance, a: &Active) -> Result<(), String> {
    let f = active_file(inst);
    if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    util::write_atomic(&f, serde_json::to_string_pretty(a).unwrap_or_default().as_bytes()).map_err(|e| format!("Couldn't note what's deployed ({e})"))
}

/// This start of the computer (empty where it can't be read).
pub fn boot_id() -> String { std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().to_string()).unwrap_or_default() }

/// Is the game still running through the organizer (the hearth-mods that deployed it, in this start of the computer)?
pub fn running(a: &Active) -> bool { running_in(a, &boot_id()) }
pub fn running_in(a: &Active, boot: &str) -> bool {
    if !a.boot.is_empty() && !boot.is_empty() && a.boot != boot { return false; }
    alive(a.pid)
}

/// Is the hearth-mods that deployed it still running?
pub fn alive(pid: u32) -> bool {
    if pid == 0 { return false; }
    if pid == std::process::id() { return true; }
    std::fs::read(format!("/proc/{pid}/cmdline")).map(|c| String::from_utf8_lossy(&c).contains("hearth-mods")).unwrap_or(false)
}

pub fn status(inst: &Instance) -> Value {
    match read_active(inst) {
        None => Value::Null,
        Some(a) => json!({"mode": a.mode, "target": a.target, "since": a.since, "profile": a.profile, "running": running(&a), "byHand": a.pid == 0,
                          "mounted": a.mode == "overlay" && overlay::mounted(Some(&a.target)), "notes": a.notes}),
    }
}

/// Every file and folder under `dir` (folders end in /), links not followed.
fn list_tree(dir: &Path) -> Vec<String> {
    fn walk(d: &Path, root: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            let rel = p.strip_prefix(root).map(|r| r.to_string_lossy().to_string()).unwrap_or_default();
            if t.is_dir() { out.push(format!("{rel}/")); walk(&p, root, out); } else { out.push(rel); }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// Puts the profile's view in place. `pid`: the hearth-mods running the game (0: by hand). `overlay_ok`: try
/// fuse-overlayfs first.
pub fn deploy(inst: &Instance, pid: u32, overlay_ok: bool) -> Result<Active, String> {
    if let Some(a) = read_active(inst) {
        if running(&a) { return Err("The game is running through the organizer: close it first.".into()); }
        // Left from before (by hand, or a crash): taken out first.
        undeploy(inst, false)?;
    }
    let target = inst.data_target().ok_or("The game's folder isn't there. Check where the game is (or install it first).")?;
    if overlay::mounted(Some(&target)) { return Err("Something is already laid over the game's folder (Hearth Mods' own overlay?). Turn that off first.".into()); }
    if let Some(g) = inst.game_dir.as_deref() { if overlay::mounted(Some(g)) { return Err("Hearth Mods' overlay is on this game's folder: switch that game's mods to Links or turn them off first.".into()); } }
    let sources = inst.sources()?;
    let ow = sources.len().saturating_sub(1);
    let mut view = resolve(Some(&target), &sources);
    // The Root builder: only for games whose mods go in a Data folder (the rest put everything next to the exe already).
    let root_want = match inst.game_dir.as_ref().filter(|g| **g != target) {
        Some(g) => split_root(&mut view, &sources, g, Some(ow)),
        None => BTreeMap::new(),
    };
    let hd = inst.hearth_dir();
    std::fs::create_dir_all(&hd).map_err(|e| e.to_string())?;
    let mut a = Active { target: target.clone(), pid, since: util::now_ms(), profile: inst.profile.clone(), boot: boot_id(), ..Default::default() };
    if overlay_ok && overlay::available() {
        let layer = hd.join("layer");
        build_layer(&view, Some(ow), &layer)?;
        a.mode = "overlay".into();
        write_active(inst, &a)?;
        if let Err(e) = overlay::mount_at(&target, &[layer.clone(), target.clone()], &inst.overwrite, &hd.join("work")) {
            a.notes.push(format!("The overlay didn't work ({e}), so links are used instead."));
            a.mode.clear();
            let _ = std::fs::remove_dir_all(&layer);
        }
    }
    if a.mode.is_empty() {
        a.mode = "hardlink".into();
        a.base = list_tree(&target);
        write_active(inst, &a)?;
        let want: BTreeMap<String, Want> = view.files.values().filter_map(|e| {
            let rel = util::clean_rel(&e.rel)?;
            let name = sources.get(e.winner).map(|s| s.name.clone()).unwrap_or_default();
            Some((target.join(rel).to_string_lossy().to_string(), Want { by: name.clone(), label: name, src: e.src.clone(), root: target.clone() }))
        }).collect();
        let mut ledger = Ledger::default();
        let rep = {
            let snap = a.clone();
            mods::sync_files(&hd.join("deploy"), &mut ledger, &want, true, &mut |l: &Ledger| { let mut x = snap.clone(); x.ledger = l.clone(); let _ = write_active(inst, &x); })
        };
        a.ledger = ledger;
        a.notes.extend(rep.problems);
        write_active(inst, &a)?;
    }
    if !root_want.is_empty() {
        let mut ledger = Ledger::default();
        let rep = {
            let snap = a.clone();
            mods::sync_files(&hd.join("deploy-root"), &mut ledger, &root_want, true, &mut |l: &Ledger| { let mut x = snap.clone(); x.root = l.clone(); let _ = write_active(inst, &x); })
        };
        a.root = ledger;
        a.notes.extend(rep.problems);
        write_active(inst, &a)?;
    }
    swap_profile_files(inst, &mut a);
    write_active(inst, &a)?;
    Ok(a)
}

/// Takes the Root builder's files out of the game's own folder and puts back any game file they replaced.
fn undeploy_root(inst: &Instance, a: &mut Active) -> Result<(), String> {
    if a.root.deployed.is_empty() && a.root.originals.is_empty() { return Ok(()); }
    let mut ledger = std::mem::take(&mut a.root);
    let rep = mods::sync_files(&inst.hearth_dir().join("deploy-root"), &mut ledger, &BTreeMap::new(), true, &mut |_: &Ledger| {});
    a.root = ledger;
    if !a.root.deployed.is_empty() || !a.root.originals.is_empty() {
        let _ = write_active(inst, a);
        return Err(format!("Couldn't take every file next to the game's exe back out: {}", rep.problems.join("; ")));
    }
    Ok(())
}

/// Takes the view away and puts everything back. `patient`: the game may still be closing (keep trying to take the
/// overlay off for a while).
pub fn undeploy(inst: &Instance, patient: bool) -> Result<Value, String> {
    let Some(mut a) = read_active(inst) else { return Ok(json!({"undeployed": false})) };
    let hd = inst.hearth_dir();
    let mut notes = Vec::new();
    undeploy_root(inst, &mut a)?;
    match a.mode.as_str() {
        "overlay" => {
            let tries = if patient { 120 } else { 3 };
            let mut n = 0;
            loop {
                match overlay::unmount(Some(&a.target)) {
                    Ok(()) => break,
                    Err(e) => { n += 1; if n >= tries { return Err(e); } std::thread::sleep(std::time::Duration::from_secs(1)); }
                }
            }
            let _ = std::fs::remove_dir_all(hd.join("layer"));
        }
        "hardlink" => {
            let mut ledger = std::mem::take(&mut a.ledger);
            let rep = mods::sync_files(&hd.join("deploy"), &mut ledger, &BTreeMap::new(), true, &mut |_: &Ledger| {});
            a.ledger = ledger;
            if !rep.kept_changed.is_empty() { notes.push(format!("The game changed {} of the mods' files in place; those copies are kept in {}", rep.kept_changed.len(), hd.join("deploy/changed").display())); }
            if !a.ledger.deployed.is_empty() || !a.ledger.originals.is_empty() {
                let _ = write_active(inst, &a);
                return Err(format!("Couldn't take every mod file out of the game folder: {}", rep.problems.join("; ")));
            }
            let moved = keep_new_files(&a.target, &a.base, &inst.overwrite);
            if moved > 0 { notes.push(format!("{moved} file{} the game wrote went to overwrite", if moved == 1 { "" } else { "s" })); }
        }
        _ => {}
    }
    let mut failed = Vec::new();
    let mut kept = Vec::new();
    for s in std::mem::take(&mut a.swaps).into_iter().rev() {
        if let Err(e) = restore_swap(&s) { failed.push(e); kept.insert(0, s); }
    }
    a.swaps = kept;
    if !failed.is_empty() {
        a.mode.clear();
        let _ = write_active(inst, &a);
        return Err(format!("Couldn't put the game's own files back in its Proton folder: {}", failed.join("; ")));
    }
    let _ = std::fs::remove_file(active_file(inst));
    Ok(json!({"undeployed": true, "mode": a.mode, "notes": notes}))
}

/// Files in `target` that weren't there before (and aren't mods'): moved into overwrite; folders made for them go.
fn keep_new_files(target: &Path, base: &[String], overwrite: &Path) -> usize {
    let before: BTreeSet<&str> = base.iter().map(|s| s.as_str()).collect();
    let now = list_tree(target);
    let mut moved = 0;
    for rel in now.iter().filter(|r| !r.ends_with('/') && !before.contains(r.as_str())) {
        let from = target.join(rel);
        let to = ci_join(overwrite, rel);
        if mods::move_file(&from, &to).is_ok() { moved += 1; }
    }
    let mut dirs: Vec<&String> = now.iter().filter(|r| r.ends_with('/') && !before.contains(r.as_str())).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for d in dirs { let _ = std::fs::remove_dir(target.join(d.trim_end_matches('/'))); }
    moved
}

// ------------------------------------------------------------------ profile files in the Proton folder

fn swap_profile_files(inst: &Instance, a: &mut Active) {
    let k = inst.kind;
    if k.folder.is_empty() { return; }
    let Some(user) = inst.prefix_user() else {
        if k.has_plugins() { a.notes.push("The game's Proton folder isn't there yet, so the profile's plugin list couldn't be given to it. Start the game once without mods, then again.".into()); }
        return;
    };
    let prof = inst.profile_dir();
    let hd = inst.hearth_dir().join("swap");
    let local = ci_join(&user, &format!("AppData/Local/{}", k.folder));
    if k.has_plugins() {
        swap_file(inst, a, &hd, &prof.join("plugins.txt"), &ci_join(&local, "Plugins.txt"), None);
        if !k.star { swap_file(inst, a, &hd, &prof.join("loadorder.txt"), &ci_join(&local, "loadorder.txt"), None); }
    }
    let set = inst.profile_settings();
    let mygames = ci_join(&user, &format!("Documents/My Games/{}", k.folder));
    if set.local_inis {
        for ini in k.inis { if let Some(src) = ci_find(&prof, ini) { if src.is_file() { swap_file(inst, a, &hd, &src, &ci_join(&mygames, ini), Some(src.clone())); } } }
    }
    // The saves folder the game really uses: My Games/<game>/Saves, and the one the INIs name with sLocalSavePath when
    // it's another (Wabbajack lists like NEFARAM set sLocalSavePath=__MO_Saves\, MO2's own folder for the profile's
    // saves; the owner, Dec 11: "New save procedure failed, NEFARAM_Start save not found"). Read after the INIs above
    // were given to the game, so it's what the game reads. __MO_Saves only ever means the profile's saves.
    let named = local_save_path_in(&[mygames.clone(), prof.clone()], k.inis);
    let mo = named.as_deref().map(|n| n.to_ascii_lowercase().starts_with("__mo_saves")).unwrap_or(false);
    if set.local_saves || mo {
        let saves = prof.join("saves");
        let mut rels: Vec<String> = Vec::new();
        if set.local_saves { rels.push("Saves".into()); }
        // (a folder inside Saves is the profile's already, through the Saves link)
        if let Some(n) = named.filter(|n| !(set.local_saves && n.to_ascii_lowercase().starts_with("saves/"))) { rels.push(n); }
        for rel in rels {
            match link_saves(&saves, &mygames, &rel) {
                Ok((s, note)) => { a.swaps.push(s); if let Some(n) = note { a.notes.push(n); } let _ = write_active(inst, a); }
                Err(e) => a.notes.push(format!("The profile's own saves couldn't be used for {rel} ({e}).")),
            }
        }
    }
}

/// My Games/<game>/<rel> becomes a link to the profile's saves for this start. Whatever was there is set aside under a
/// dated name and comes back afterwards (restore_swap): an empty folder or an old link quietly, a folder with saves in
/// it with a note saying where they are (red flag 22: nothing of the person's is ever lost).
pub fn link_saves(saves: &Path, mygames: &Path, rel: &str) -> Result<(Swap, Option<String>), String> {
    let dest = ci_join(mygames, rel);
    std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
    if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Saves".into());
    let mut note = None;
    let backup = match std::fs::symlink_metadata(&dest) {
        Ok(m) => {
            let full = m.is_dir() && std::fs::read_dir(&dest).map(|mut r| r.next().is_some()).unwrap_or(true);
            let b = dest.with_file_name(format!("{name}.hearth-{}", util::now_ms()));
            std::fs::rename(&dest, &b).map_err(|e| e.to_string())?;
            if full && !rel.eq_ignore_ascii_case("Saves") {
                note = Some(format!("The saves already in My Games › {rel} were kept as {} while the game runs (it uses the profile's saves); they're put back when it closes.",
                                    b.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            }
            Some(b)
        }
        Err(_) => None,
    };
    #[cfg(unix)]
    if let Err(e) = std::os::unix::fs::symlink(saves, &dest) { if let Some(b) = &backup { let _ = std::fs::rename(b, &dest); } return Err(e.to_string()); }
    Ok((Swap { path: dest, backup, back_to: None, link: true }, note))
}

/// sLocalSavePath from the game's INIs (in `dirs`, the first that has any of them): its [General] value, the
/// <Game>Custom.ini's winning over the others, as the game reads them. A relative folder with / between its parts and
/// no trailing slash; None when it's unset, the default Saves, or points outside My Games.
pub fn local_save_path_in(dirs: &[PathBuf], inis: &[&str]) -> Option<String> {
    for d in dirs {
        let mut texts: Vec<(String, String)> = Vec::new();
        for ini in inis {
            if let Some(f) = ci_find(d, ini).filter(|f| f.is_file()) {
                if let Ok(b) = std::fs::read(&f) { texts.push((ini.to_string(), String::from_utf8_lossy(&b).to_string())); }
            }
        }
        if !texts.is_empty() {
            let refs: Vec<(&str, &str)> = texts.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            if let Some(v) = local_save_path(&refs) { return Some(v); }
        }
    }
    None
}

/// The same from the INIs' texts: (file name, text).
pub fn local_save_path(inis: &[(&str, &str)]) -> Option<String> {
    let rank = |n: &str| { let l = n.to_ascii_lowercase(); if l.ends_with("custom.ini") { 2 } else if l.ends_with("prefs.ini") { 1 } else { 0 } };
    let mut sorted: Vec<&(&str, &str)> = inis.iter().collect();
    sorted.sort_by_key(|(n, _)| rank(n));
    let mut found: Option<String> = None;
    for (_, text) in sorted {
        let mut general = false;
        for line in text.lines() {
            let l = line.trim().trim_start_matches('\u{feff}');
            if l.starts_with('[') { general = l.trim_start_matches('[').trim_end_matches(']').trim().eq_ignore_ascii_case("General"); continue; }
            if !general || l.starts_with(';') || l.starts_with('#') { continue; }
            let Some((k, v)) = l.split_once('=') else { continue };
            if k.trim().eq_ignore_ascii_case("sLocalSavePath") { found = Some(v.trim().trim_matches('"').to_string()); }
        }
    }
    let v = found?.replace('\\', "/");
    if v.starts_with('/') || v.get(1..2) == Some(":") { return None; }
    let parts: Vec<&str> = v.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.is_empty() || parts.iter().any(|p| *p == "..") { return None; }
    let rel = parts.join("/");
    if rel.eq_ignore_ascii_case("Saves") { None } else { Some(rel) }
}

fn swap_file(inst: &Instance, a: &mut Active, store: &Path, src: &Path, dest: &Path, back_to: Option<PathBuf>) {
    if !src.is_file() { return; }
    let r = (|| -> Result<Swap, String> {
        let backup = if std::fs::symlink_metadata(dest).is_ok() {
            let b = store.join(format!("{}-{}", a.swaps.len(), dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            mods::move_file(dest, &b).map_err(|e| e.to_string())?;
            Some(b)
        } else { None };
        if let Err(e) = mods::copy_file(src, dest) { if let Some(b) = &backup { let _ = mods::move_file(b, dest); } return Err(e.to_string()); }
        Ok(Swap { path: dest.to_path_buf(), backup, back_to, link: false })
    })();
    match r {
        Ok(s) => { a.swaps.push(s); let _ = write_active(inst, a); }
        Err(e) => a.notes.push(format!("Couldn't give the game the profile's {} ({e}).", src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())),
    }
}

pub fn restore_swap(s: &Swap) -> Result<(), String> {
    if s.link {
        if std::fs::symlink_metadata(&s.path).map(|m| m.file_type().is_symlink()).unwrap_or(false) { std::fs::remove_file(&s.path).map_err(|e| e.to_string())?; }
        // symlink_metadata: an old link set aside (even one pointing nowhere) goes back too
        if let Some(b) = &s.backup { if std::fs::symlink_metadata(b).is_ok() { std::fs::rename(b, &s.path).map_err(|e| format!("{} ({e})", s.path.display()))?; } }
        return Ok(());
    }
    if let Some(back) = &s.back_to { if s.path.is_file() { let _ = mods::copy_file(&s.path, back); } }
    if std::fs::symlink_metadata(&s.path).is_ok() { std::fs::remove_file(&s.path).map_err(|e| format!("{} ({e})", s.path.display()))?; }
    if let Some(b) = &s.backup { if b.exists() { mods::move_file(b, &s.path).map_err(|e| format!("{} ({e})", s.path.display()))?; } }
    Ok(())
}

// ------------------------------------------------------------------ running

/// Something to start through the organizer (MO2's executables list).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Executable {
    pub title: String,
    pub binary: PathBuf,
    pub args: String,
    pub cwd: Option<PathBuf>,
    /// The script extender's loader (SKSE, F4SE...).
    pub extender: bool,
    /// "game" (Hearth found it) or "mo2" (the instance's ModOrganizer.ini).
    pub from: String,
    pub present: bool,
}
impl Executable {
    pub fn windows(&self) -> bool { self.binary.extension().map(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("bat")).unwrap_or(false) }
}

/// The command line for one of the instance's programs: Windows ones with Proton (hearth-proton-run, offline) in the
/// instance's prefix with the game's Steam app id and the Proton the prefix was made with (launch.rs: GAMEID umu-<app>,
/// STORE steam, PROTONPATH), Linux programs as they are. `runner` is launch::proton_runner's answer: the launcher's
/// path, or the reason there's none.
pub fn command_for(inst: &Instance, ex: &Executable, runner: Result<String, String>) -> Result<(String, Vec<String>, Vec<(String, String)>, PathBuf), String> {
    let args: Vec<String> = split_args(&ex.args);
    let cwd = ex.cwd.clone().filter(|c| c.is_dir()).or_else(|| ex.binary.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("/"));
    if !ex.windows() { return Ok((ex.binary.to_string_lossy().to_string(), args, Vec::new(), cwd)); }
    let runner = runner?;
    let app = inst.steam_app.or(if inst.kind.steam > 0 { Some(inst.kind.steam) } else { None });
    let (steam, libs) = steam_dirs();
    let env = crate::launch::umu_env(&inst.wine_prefix(), app, steam.as_deref(), &libs);
    let mut a = vec![ex.binary.to_string_lossy().to_string()];
    a.extend(args);
    Ok((runner, a, env, cwd))
}
#[cfg(target_os = "linux")]
fn steam_dirs() -> (Option<PathBuf>, Vec<PathBuf>) {
    // The regular Steam's folder and Proton (launch.rs: a game started from here can't reach the Flatpak Steam).
    let s = crate::launch::native_steam_dir(&crate::util::home()).or_else(|| hearth_core::steam::steam_path(&crate::util::home()));
    let libs = s.as_deref().map(hearth_core::steam::libraries).unwrap_or_default();
    (s, libs)
}
#[cfg(not(target_os = "linux"))]
fn steam_dirs() -> (Option<PathBuf>, Vec<PathBuf>) { (None, Vec::new()) }

/// "a \"b c\" d" → [a, b c, d]
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut q, mut any) = (String::new(), false, false);
    for c in s.chars() {
        match c {
            '"' => { q = !q; any = true; }
            ' ' | '\t' if !q => { if any || !cur.is_empty() { out.push(std::mem::take(&mut cur)); } any = false; }
            _ => cur.push(c),
        }
    }
    if any || !cur.is_empty() { out.push(cur); }
    out
}

fn has(cmd: &str) -> bool { std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file())).unwrap_or(false) }

fn game_processes(dir: &Path) -> Vec<u32> { crate::launch::processes_in(dir) }

/// Mounts the view, starts the program and waits for it (and anything it started in the game's folder) to end,
/// then takes the view away again. Used by `hearth-mods --organizer <instance> run` (the library's Play).
/// The instance's deploy mode: links (no fuse-overlayfs layer) when `.hearth/deploy-links` is there.
pub fn links_only(inst: &Instance) -> bool { inst.hearth_dir().join("deploy-links").is_file() }
/// Sets the deploy mode: "links" or "overlay" (the default, with links when fuse-overlayfs isn't there).
pub fn set_mode(inst: &Instance, mode: &str) -> Result<(), String> {
    let f = inst.hearth_dir().join("deploy-links");
    if mode == "links" { std::fs::create_dir_all(inst.hearth_dir()).map_err(|e| e.to_string())?; crate::util::write_atomic(&f, b"links\n").map_err(|e| e.to_string()) }
    else { match std::fs::remove_file(&f) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.to_string()) } }
}

pub fn run(inst: &Instance, ex: &Executable) -> Result<Value, String> {
    use crate::launch::log;
    let t = format!("organizer {}", inst.rec.title);
    if !ex.binary.is_file() { let m = format!("{} isn't there ({}).", ex.title, ex.binary.display()); log(&format!("{t}: {m}")); return Err(m); }
    // Without a Proton launcher (not Hearth OS, and umu-run couldn't be fetched) a Steam game is started by Steam
    // itself: only its own program (script extenders need Proton), with the mods laid over it all the same.
    let planned = command_for(inst, ex, if ex.windows() { crate::launch::proton_runner() } else { Ok(String::new()) });
    let app = inst.steam_app.or(if inst.kind.steam > 0 { Some(inst.kind.steam) } else { None });
    if let Err(e) = &planned {
        log(&format!("{t}: {e}"));
        if app.is_none() || !has("steam") { return Err(e.clone()); }
    }
    // A Steam game started with Proton needs the regular Steam running (Steam DRM), before the mods go on.
    #[cfg(target_os = "linux")]
    if planned.is_ok() && ex.windows() && app.is_some() { crate::launch::ensure_reachable_steam(&t)?; }
    // Before the start (start.rs; the owner's Tuxborn test, Dec 8, 2026): drive letters for drives that aren't
    // plugged in are set aside, Microsoft's shader compiler is put next to the game when the list needs it, and the
    // game's size follows the screen when this instance was told to.
    let mut before: Vec<String> = Vec::new();
    if ex.windows() {
        let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
        let (aside, back) = super::start::drive_links(&inst.wine_prefix(), &mounts);
        for a in &aside { before.push(format!("Drive {a} isn't plugged in: left out of this start so the game doesn't wait on it.")); }
        for b in &back { before.push(format!("Drive {b} is back: the game can use it again.")); }
        if let Some(n) = super::start::ensure_shader_compiler(inst) { before.push(n); }
        if let Some(n) = super::start::follow_screen(inst, super::start::screen()) { before.push(n); }
    }
    for n in &before { log(&format!("{t}: {n}")); }
    let debug = ex.windows() && crate::launch::debug_log_wanted();
    let began = std::time::SystemTime::now();
    // The deploy-mode switch (Mod Manager › the game folder): links instead of the layer when it says so.
    let a = deploy(inst, std::process::id(), !links_only(inst)).map_err(|e| { log(&format!("{t}: couldn't lay the mods over the game: {e}")); e })?;
    log(&format!("{t}: the mods are laid over the game ({})", a.mode));
    let game_dir = inst.game_dir.clone().unwrap_or_else(|| a.target.clone());
    let mut notes = a.notes.clone();
    notes.extend(before);
    let mut result = json!({"ok": true, "title": ex.title, "mode": a.mode, "notes": notes});
    let mut left_behind = false;
    let started = match planned {
        Ok((cmd, args, env, cwd)) => {
            let r = crate::launch::run_watched(&format!("{t}: {}", ex.title), &cmd, &args, &env, &cwd, Some(&game_dir), true);
            // the debug log was for this start only
            if debug { let _ = crate::launch::set_debug_log(false); }
            r.map(|(code, stopped)| { left_behind = stopped; code })
        }
        Err(_) => {
            let app = app.unwrap_or(0);
            log(&format!("{t}: starting it through Steam (steam -applaunch {app}): without a Proton launcher, Steam starts the game's own program"));
            let r = std::process::Command::new("steam").arg("-applaunch").arg(app.to_string()).stdin(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())
                .and_then(|mut c| c.wait().map_err(|e| e.to_string()));
            let t0 = std::time::Instant::now();
            while game_processes(&game_dir).is_empty() && t0.elapsed().as_secs() < 120 { std::thread::sleep(std::time::Duration::from_secs(2)); }
            while !game_processes(&game_dir).is_empty() && t0.elapsed().as_secs() < 24 * 3600 { std::thread::sleep(std::time::Duration::from_secs(2)); }
            r.map(|s| s.code())
        }
    };
    match started {
        Ok(code) => result["exit"] = json!(code),
        Err(e) => { result["ok"] = json!(false); result["error"] = json!(e); }
    }
    // A crash: the script extender's crash log from this run, or Wine's helpers had to be stopped after the game went.
    let crash = super::start::crash_log(inst, began);
    if crash.is_some() || left_behind {
        result["crashed"] = json!(true);
        result["crashLog"] = json!(crash);
        let words = match &crash {
            Some(p) => format!("{} stopped unexpectedly. The mods were taken off the game. Crash log: {}", inst.rec.title, p.display()),
            None => format!("{} ended without closing properly. What it left running was stopped and the mods were taken off the game.", inst.rec.title),
        };
        log(&format!("{t}: {words}"));
        tell(&inst.rec.title, &words);
    }
    match undeploy(inst, true) {
        Ok(u) => { log(&format!("{t}: the mods are taken away again")); result["undeploy"] = u }
        Err(e) => { log(&format!("{t}: couldn't take the mods away: {e}")); result["undeploy"] = json!({"undeployed": false, "error": e}); }
    }
    Ok(result)
}

/// A desktop notification, when there's a desktop to show one (the library's Play has no window of its own).
fn tell(title: &str, words: &str) {
    if !has("notify-send") { return; }
    let _ = std::process::Command::new("notify-send").args(["-a", "Mod Manager", "-i", "hearth-mods", title, words]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

/// `hearth-mods --organizer <instance> stop`: asks the running game to close (as closing its window would), so the
/// organizer that started it takes the mods off. Force only after it hasn't gone in `patience`.
pub fn stop(inst: &Instance, patience: std::time::Duration) -> Result<Value, String> {
    let a = read_active(inst).filter(running).ok_or("The game isn't running through the organizer.")?;
    let dir = inst.game_dir.clone().unwrap_or_else(|| a.target.clone());
    let games = crate::launch::game_programs_in(&dir);
    if games.is_empty() { return Ok(json!({"ok": true, "stopped": 0, "note": "The game's own program isn't running any more; the organizer is tidying up."})); }
    #[cfg(target_os = "linux")]
    for p in &games {
        // SAFETY: a plain signal to the game's own processes; no memory is touched.
        unsafe { libc::kill(*p as i32, libc::SIGTERM); }
    }
    let t = std::time::Instant::now();
    while !crate::launch::game_programs_in(&dir).is_empty() && t.elapsed() < patience { std::thread::sleep(std::time::Duration::from_millis(500)); }
    let left = crate::launch::game_programs_in(&dir);
    #[cfg(target_os = "linux")]
    for p in &left {
        // SAFETY: as above.
        unsafe { libc::kill(*p as i32, libc::SIGKILL); }
    }
    Ok(json!({"ok": true, "stopped": games.len(), "forced": !left.is_empty(), "note": "The organizer takes the mods off the game once it has gone (up to half a minute)."}))
}

/// At sign-in (hearth-mods --remount) and before a run: a view left by a crash or by hand is taken away.
pub fn recover(inst: &Instance) -> Option<Result<Value, String>> {
    let a = read_active(inst)?;
    if running(&a) { return None; }
    Some(undeploy(inst, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(p: &Path, t: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }

    #[test]
    fn a_deploy_from_before_a_restart_is_not_running() {
        // This test's own process stands in for the hearth-mods that runs the game.
        let a = Active { pid: std::process::id(), boot: "boot-1".into(), ..Default::default() };
        assert!(running_in(&a, "boot-1"));
        assert!(!running_in(&a, "boot-2"), "after a restart the same process number is someone else");
        assert!(running_in(&Active { boot: String::new(), ..a.clone() }, "boot-2"), "an older note (no boot) goes by the process alone");
        assert!(!running_in(&Active { pid: 0, ..a }, "boot-1"), "deployed by hand");
    }

    #[test]
    fn case_insensitive_paths() {
        let t = tempfile::tempdir().unwrap();
        put(&t.path().join("Data/Textures/Sky.dds"), "x");
        assert_eq!(ci_resolve(t.path(), "data/textures/SKY.DDS"), Some(t.path().join("Data/Textures/Sky.dds")));
        assert_eq!(ci_resolve(t.path(), "data/../x"), None);
        assert_eq!(ci_join(t.path(), "DATA/textures/new/A.dds"), t.path().join("Data/Textures/new/A.dds"));
        assert_eq!(split_args("-a \"b c\" d"), vec!["-a", "b c", "d"]);
    }

    #[test]
    fn priority_case_and_hidden() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Data");
        put(&game.join("Textures/Sky.dds"), "game");
        put(&game.join("Skyrim.esm"), "esm");
        let m = |n: &str| t.path().join("mods").join(n);
        put(&m("A").join("textures/sky.dds"), "A");
        put(&m("A").join("textures/a.dds"), "A");
        put(&m("A").join("meta.ini"), "[General]");
        put(&m("B").join("TEXTURES/SKY.DDS"), "B");
        put(&m("B").join("Meshes/b.nif"), "B");
        put(&m("B").join("textures/hidden.dds.mohidden"), "B");
        put(&m("C").join("meshes/B.NIF"), "C");
        let src = vec![Source { name: "A".into(), dir: m("A") }, Source { name: "B".into(), dir: m("B") }, Source { name: "C".into(), dir: m("C") }];
        let v = resolve(Some(&game), &src);
        let sky = &v.files["textures/sky.dds"];
        assert_eq!((sky.rel.as_str(), sky.winner, sky.losers.clone()), ("Textures/Sky.dds", 1, vec![0]), "the game's spelling, B wins over A");
        assert_eq!(v.files["textures/a.dds"].rel, "Textures/a.dds");
        assert_eq!(v.files["meshes/b.nif"].rel, "Meshes/b.nif");
        assert_eq!(v.files["meshes/b.nif"].winner, 2);
        assert!(!v.files.contains_key("meta.ini"));
        assert_eq!(v.hidden, vec![(1, "textures/hidden.dds.mohidden".to_string())]);
        let c = conflicts(&v, 3);
        assert_eq!(c[0], Conflicts { wins_over: BTreeSet::new(), loses_to: [1].into(), winning: 0, losing: 1, files: 2, hidden: 0 });
        assert_eq!(c[1].wins_over, [0].into());
        assert_eq!(c[1].loses_to, [2].into());
        assert_eq!((c[1].winning, c[1].losing, c[1].hidden), (1, 1, 1));
        assert_eq!(c[2].wins_over, [1].into());
        let names: Vec<String> = vec!["A".into(), "B".into(), "C".into()];
        let f = files_of(&v, 1, &names);
        assert!(f.as_array().unwrap().iter().any(|x| x["path"] == "Textures/Sky.dds" && x["status"] == "wins" && x["replacesGameFile"] == true));
        assert!(f.as_array().unwrap().iter().any(|x| x["path"] == "Meshes/b.nif" && x["status"] == "loses" && x["to"] == "C"));
        // The layer has the winners, in one spelling.
        let layer = t.path().join("layer");
        assert_eq!(build_layer(&v, None, &layer).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(layer.join("Textures/Sky.dds")).unwrap(), "B");
        assert_eq!(std::fs::read_to_string(layer.join("Meshes/b.nif")).unwrap(), "C");
        assert!(!layer.join("textures").exists() && !layer.join("TEXTURES").exists());
        assert_eq!(build_layer(&v, Some(2), &layer).unwrap(), 2, "a skipped source (overwrite) stays out");
    }
}

#[cfg(test)]
mod root_builder_tests {
    use super::*;

    #[test]
    fn root_files_and_extender_files_go_next_to_the_exe() {
        assert_eq!(root_rel("Root/skse64_loader.exe").as_deref(), Some("skse64_loader.exe"));
        assert_eq!(root_rel("root/enbseries/enbseries.ini").as_deref(), Some("enbseries/enbseries.ini"));
        assert_eq!(root_rel("skse64_loader.exe").as_deref(), Some("skse64_loader.exe"));
        assert_eq!(root_rel("skse64_1_6_1170.dll").as_deref(), Some("skse64_1_6_1170.dll"));
        assert_eq!(root_rel("f4se_loader.exe").as_deref(), Some("f4se_loader.exe"));
        assert_eq!(root_rel("SKSE/Plugins/po3_Tweaks.dll"), None);
        assert_eq!(root_rel("textures/sky.dds"), None);
        assert_eq!(root_rel("d3d11.dll"), None);
        assert_eq!(root_rel("Root/"), None);
    }

    #[test]
    fn split_root_takes_them_out_of_the_data_view() {
        let t = std::env::temp_dir().join(format!("hearth-root-{}", std::process::id()));
        let game = t.join("game");
        let m = t.join("mods/SKSE");
        std::fs::create_dir_all(game.join("Data")).unwrap();
        std::fs::create_dir_all(m.join("Scripts")).unwrap();
        std::fs::create_dir_all(m.join("Root")).unwrap();
        std::fs::write(game.join("SkyrimSE.exe"), b"x").unwrap();
        std::fs::write(game.join("skse64_loader.exe"), b"old").unwrap();
        std::fs::write(m.join("Scripts/skse.pex"), b"x").unwrap();
        std::fs::write(m.join("Root/skse64_loader.exe"), b"new").unwrap();
        std::fs::write(m.join("skse64_1_6_1170.dll"), b"x").unwrap();
        let sources = vec![Source { name: "SKSE".into(), dir: m.clone() }];
        let mut view = resolve(Some(&game.join("Data")), &sources);
        let want = split_root(&mut view, &sources, &game, None);
        assert!(view.files.contains_key("scripts/skse.pex"));
        assert_eq!(view.files.len(), 1, "only Data's files stay in the view");
        assert_eq!(want.len(), 2);
        assert!(want.contains_key(&game.join("skse64_loader.exe").to_string_lossy().to_string()));
        assert!(want.contains_key(&game.join("skse64_1_6_1170.dll").to_string_lossy().to_string()));
        let _ = std::fs::remove_dir_all(&t);
    }
}
