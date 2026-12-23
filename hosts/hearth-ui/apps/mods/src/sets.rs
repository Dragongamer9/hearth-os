//! Whole sets, installed in one go (board 3's "Whole sets" and Modlists & collections, checklist mod-manager.md):
//! a Nexus Collection, a Wabbajack list, a Thunderstore pack and a CurseForge modpack, each into a profile of its own
//! so your others stay as they are.
//!
//! - Nexus Collection (Nexus Mods' API v2): its newest revision's mod files go in the queue (a Premium account
//!   downloads them by itself; without Premium each one is "Mod Manager Download" on its page, one after another),
//!   into a new profile of the game's organizer instance, and each is installed there as it finishes.
//! - Wabbajack list: the Modlists page's own (wabbajack.rs).
//! - Thunderstore pack (no account): a modpack's dependencies, BepInEx first, unpacked into a profile folder of its
//!   own; the game's BepInEx/plugins points at the profile in use (the old plugins folder becomes "Default").
//! - CurseForge modpack (a key from the keyring): its manifest's Minecraft and Fabric versions make a new Prism
//!   Launcher instance; its mods are downloaded into it and its overrides copied in.

use crate::{back, frameworks, sources};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn nexus_q(query: &str, vars: Value) -> Result<Value, String> {
    let acct = hearth_gaming::nexus::account().ok_or("Sign in to Nexus Mods (Accounts) for its collections.")?;
    let body = serde_json::to_string(&json!({"query": query, "variables": vars})).unwrap_or_default();
    let (st, text) = hearth_gaming::accounts::curl_post(hearth_gaming::nexus::API2, &[("apikey", acct.key.as_str()), ("Content-Type", "application/json"), ("Application-Name", "Hearth")], &body, 30)?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&st) || v["data"].is_null() {
        return Err(format!("Nexus Mods didn't answer ({st}{}).", v["errors"][0]["message"].as_str().map(|e| format!(": {e}")).unwrap_or_default()));
    }
    Ok(v["data"].clone())
}

const COLLECTIONS: &str = "query HearthCollections($d: String) { collections(filter: { gameDomain: { value: $d, op: EQUALS } }, sort: { endorsements: { direction: DESC } }, count: 3) { nodes { slug name summary endorsements } } }";
const REVISION: &str = "query HearthCollection($slug: String) { collection(slug: $slug) { name latestPublishedRevision { revisionNumber totalSize modFiles { fileId optional file { modId name size } } } } }";

fn size_words(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else { format!("{} MB", b / 1_000_000) }
}

/// The cards: the best one of each kind for your games. `games`: (key, title, Steam app, Nexus domain, organizer?).
pub fn look(games: Vec<(String, String, Option<u64>, String, bool)>, wj: Value, mine: Vec<(String, Vec<u64>)>, cf_key: String) -> Vec<Value> {
    let mut out = Vec::new();
    // Nexus Collection: the most endorsed for your first game with an organizer instance
    if let Some((key, title, _, domain, _)) = games.iter().find(|g| g.4 && !g.3.is_empty()) {
        if let Ok(d) = nexus_q(COLLECTIONS, json!({"d": domain})) {
            if let Some(c) = d["collections"]["nodes"].as_array().and_then(|n| n.first()).cloned() {
                let slug = c["slug"].as_str().unwrap_or("").to_string();
                let (size, have, n) = nexus_q(REVISION, json!({"slug": slug})).map(|r| {
                    let rev = &r["collection"]["latestPublishedRevision"];
                    let files = rev["modFiles"].as_array().cloned().unwrap_or_default();
                    let my = mine.iter().find(|m| &m.0 == key).map(|m| m.1.clone()).unwrap_or_default();
                    let have = files.iter().filter(|f| f["file"]["modId"].as_u64().map(|i| my.contains(&i)).unwrap_or(false)).count();
                    (rev["totalSize"].as_u64().unwrap_or(0), have, files.len())
                }).unwrap_or((0, 0, 0));
                out.push(json!({"kind": "nexus", "label": "Nexus Collection", "title": c["name"], "game": title, "gameKey": key, "domain": domain, "slug": slug,
                                "size": if size > 0 { size_words(size) } else { String::new() }, "have": format!("{have} of {n} mods you have"), "install": "Install the set"}));
            }
        }
    }
    // Wabbajack list: the Modlists page's first
    if let Some(l) = wj["lists"].as_array().or(wj.as_array()).and_then(|a| a.first()) {
        out.push(json!({"kind": "wabbajack", "label": "Wabbajack list", "title": l["title"], "game": l["game"], "size": l["size"], "have": "a new instance of its own", "install": "Install the list", "index": 0,
            "id": l["id"], "thumb": l["thumb"], "image": l["image"], "nsfw": l["nsfw"]}));
    }
    // Thunderstore pack: the most downloaded modpack for a Thunderstore game of yours (Valheim…)
    for (key, title, steam, _, _) in games.iter().filter(|g| matches!(g.2, Some(892970)) || g.1.to_lowercase().contains("valheim") || g.1.to_lowercase().contains("lethal company") || g.1.to_lowercase().contains("risk of rain")) {
        let c = sources::community(title);
        let Ok(v) = sources::get(&format!("https://thunderstore.io/api/cyberstorm/listing/{c}/?q=modpack&ordering=most-downloaded"), &[("Accept", "application/json")]) else { continue };
        let Some(m) = v["results"].as_array().and_then(|r| r.iter().find(|m| m["name"].as_str().map(|n| n.to_lowercase().contains("pack")).unwrap_or(false)).cloned()) else { continue };
        let (ns, name) = (m["namespace"].as_str().unwrap_or("").to_string(), m["name"].as_str().unwrap_or("").to_string());
        let deps = sources::get(&format!("https://thunderstore.io/api/experimental/package/{ns}/{name}/"), &[("Accept", "application/json")]).ok().and_then(|p| p["latest"]["dependencies"].as_array().cloned()).unwrap_or_default();
        let plugins = install_dir_of(key, &games).map(|d| d.join("BepInEx/plugins")).and_then(|p| std::fs::read_dir(p).ok()).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect::<Vec<_>>()).unwrap_or_default();
        let have = deps.iter().filter_map(|d| d.as_str()).filter(|d| { let n = dep_name(d).to_lowercase(); plugins.iter().any(|p| p.contains(&n)) }).count();
        let _ = steam;
        out.push(json!({"kind": "thunderstore", "label": "Thunderstore pack", "title": name.replace('_', " "), "game": title, "gameKey": key, "ns": ns, "name": name,
                        "size": format!("{} mods", deps.len()), "have": format!("{have} of {} you have", deps.len()), "install": "Install the pack"}));
        break;
    }
    // CurseForge modpack: Minecraft's most popular (a key from the keyring)
    if cf_key.is_empty() {
        out.push(json!({"kind": "curseforge", "label": "CurseForge modpack", "title": "Minecraft modpacks", "game": "Minecraft", "size": "", "have": "a CurseForge key in Accounts shows these", "install": "Accounts", "needsKey": true}));
    } else {
        let h = [("x-api-key", cf_key.as_str()), ("Accept", "application/json")];
        if let Ok(v) = sources::get("https://api.curseforge.com/v1/mods/search?gameId=432&classId=4471&modLoaderType=4&sortField=2&sortOrder=desc&pageSize=1", &h) {
            if let Some(m) = v["data"].as_array().and_then(|a| a.first()) {
                let f = m["latestFiles"].as_array().and_then(|l| l.first()).cloned().unwrap_or(Value::Null);
                out.push(json!({"kind": "curseforge", "label": "CurseForge modpack", "title": m["name"], "game": "Minecraft", "id": m["id"], "fileId": f["id"],
                                "size": size_words(f["fileLength"].as_u64().unwrap_or(0)), "have": "a new Prism Launcher instance", "install": "Install the pack"}));
            }
        }
    }
    out
}

fn install_dir_of(key: &str, _games: &[(String, String, Option<u64>, String, bool)]) -> Option<PathBuf> {
    let list = hearth_gaming::mods_app::load_games();
    list.into_iter().find(|g| g.id == key).and_then(|g| g.install)
}

/// "Namespace-Name-1.2.3" → "Name".
pub fn dep_name(d: &str) -> String {
    let mut parts: Vec<&str> = d.split('-').collect();
    if parts.len() >= 3 {
        parts.pop();
        return parts[1..].join("-");
    }
    d.to_string()
}

// ------------------------------------------------------------------ installing

fn pending_file() -> PathBuf {
    back::own_dir().join("sets.json")
}

/// A Nexus Collection: a new profile, its mod files in the queue, each installed into that profile as it finishes
/// (install_finished, from the window's tick).
pub fn install_nexus(inst_id: &str, game_key: &str, domain: &str, slug: &str) -> Result<String, String> {
    let r = nexus_q(REVISION, json!({"slug": slug}))?;
    let name = r["collection"]["name"].as_str().unwrap_or(slug).to_string();
    let files: Vec<Value> = r["collection"]["latestPublishedRevision"]["modFiles"].as_array().cloned().unwrap_or_default().into_iter().filter(|f| f["optional"] != true).collect();
    if files.is_empty() {
        return Err("That collection has no mods in it.".into());
    }
    let profile = hearth_gaming::organizer::mo2::clean_name(&name);
    let _ = hearth_gaming::mods_app::route("organizer", &json!({"args": [inst_id, "profile-create", profile]}));
    hearth_gaming::mods_app::route("organizer", &json!({"args": [inst_id, "profile", profile]}))?;
    let _ = hearth_gaming::mods_app::route("organizer", &json!({"args": [inst_id, "profile-settings", "--local-saves", "on"]}));
    let mut queued = 0;
    let mut by_hand = Vec::new();
    let mut want = Vec::new();
    for f in &files {
        let (mid, fid) = (f["file"]["modId"].as_u64().unwrap_or(0), f["fileId"].as_u64().unwrap_or(0));
        want.push(json!({"modId": mid, "fileId": fid, "name": f["file"]["name"], "installed": false}));
        match crate::sync::nexus_get(domain.to_string(), mid, fid, game_key.to_string()) {
            Ok(_) => queued += 1,
            Err(_) => by_hand.push(hearth_gaming::nexus::files_page(domain, mid, Some(fid))),
        }
    }
    let mut all = back::read_own("sets.json");
    if !all.is_object() {
        all = json!({});
    }
    all[slug] = json!({"set": name, "inst": inst_id, "game": game_key, "profile": profile, "files": want, "byHand": by_hand});
    let _ = back::write_own("sets.json", &all);
    let _ = pending_file();
    Ok(if by_hand.is_empty() {
        format!("{name}: a new profile \"{profile}\", and its {queued} mods are downloading; each goes in as it finishes.")
    } else {
        format!("{name}: a new profile \"{profile}\". {queued} mods are downloading; {} need Mod Manager Download on their page (Nexus Mods without Premium): Next file › opens each.", by_hand.len())
    })
}

/// The next file of a set that needs a press on its page (Nexus without Premium).
pub fn next_by_hand() -> Option<String> {
    let mut all = back::read_own("sets.json");
    let obj = all.as_object_mut()?;
    for (_, s) in obj.iter_mut() {
        if let Some(l) = s["byHand"].as_array_mut() {
            if !l.is_empty() {
                let u = l.remove(0);
                let u = u.as_str().unwrap_or("").to_string();
                let _ = back::write_own("sets.json", &all);
                return Some(u);
            }
        }
    }
    None
}

/// Every finished download that belongs to a set goes into its instance (the set's profile is the one in use).
pub fn install_finished() -> Option<String> {
    let mut all = back::read_own("sets.json");
    let obj = all.as_object_mut()?;
    let dls = hearth_gaming::downloads::list();
    let dls = dls.as_array().cloned().unwrap_or_default();
    let mut n = 0;
    for (_, s) in obj.iter_mut() {
        let game = s["game"].as_str().unwrap_or("").to_string();
        let Some(files) = s["files"].as_array_mut() else { continue };
        for f in files.iter_mut().filter(|f| f["installed"] != true) {
            let Some(d) = dls.iter().find(|d| d["state"] == "done" && d["modId"] == f["modId"] && d["fileId"] == f["fileId"]) else { continue };
            if hearth_gaming::mods_app::route("install_download", &json!({"id": d["id"], "gameId": game})).is_ok() {
                f["installed"] = json!(true);
                n += 1;
            }
        }
    }
    if n == 0 {
        return None;
    }
    let _ = back::write_own("sets.json", &all);
    Some(format!("{n} more of the set's mods went in."))
}

pub fn pending() -> bool {
    back::read_own("sets.json").as_object().map(|o| o.values().any(|s| s["files"].as_array().map(|f| f.iter().any(|x| x["installed"] != true)).unwrap_or(false))).unwrap_or(false)
}

/// A Thunderstore pack into a profile of its own: BepInEx/plugins points at the profile's folder.
pub fn install_thunderstore(game_dir: &Path, ns: &str, name: &str) -> Result<String, String> {
    let p = sources::get(&format!("https://thunderstore.io/api/experimental/package/{ns}/{name}/"), &[("Accept", "application/json")])?;
    let deps: Vec<String> = p["latest"]["dependencies"].as_array().cloned().unwrap_or_default().iter().filter_map(|d| d.as_str().map(str::to_string)).collect();
    let profiles = back::own_dir().join("thunderstore").join(sources::community(&game_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
    let prof = profiles.join(hearth_gaming::organizer::mo2::clean_name(&name.replace('_', " ")));
    let plugins = prof.join("plugins");
    std::fs::create_dir_all(&plugins).map_err(|e| e.to_string())?;
    let bep = game_dir.join("BepInEx");
    let mut n = 0;
    for d in &deps {
        let parts: Vec<&str> = d.split('-').collect();
        if parts.len() < 3 {
            continue;
        }
        let (dns, ver) = (parts[0], parts[parts.len() - 1]);
        let dname = parts[1..parts.len() - 1].join("-");
        let zip = prof.join("downloads").join(format!("{d}.zip"));
        let _ = std::fs::create_dir_all(zip.parent().unwrap_or(&prof));
        let ok = Command::new("curl").args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-o"]).arg(&zip).arg(format!("https://thunderstore.io/package/download/{dns}/{dname}/{ver}/")).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            continue;
        }
        let x = prof.join("x").join(d);
        let _ = std::fs::remove_dir_all(&x);
        hearth_gaming::mods::unpack_to(&zip, &x)?;
        if dname.to_lowercase().starts_with("bepinexpack") {
            // BepInEx itself goes in the game (as Get BepInEx does)
            if let Some(packdir) = std::fs::read_dir(&x).ok().and_then(|r| r.flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().map(|f| f.to_string_lossy().to_lowercase().starts_with("bepinexpack")).unwrap_or(false))) {
                hearth_gaming::mods::copy_tree(&packdir, game_dir).map_err(|e| e.to_string())?;
            }
        } else {
            // r2modman's layout: a package's plugins/ (or its whole folder) under plugins/<Namespace-Name>
            let src = hearth_gaming::organizer::vfs::ci_resolve(&x, "BepInEx/plugins").or_else(|| hearth_gaming::organizer::vfs::ci_resolve(&x, "plugins")).unwrap_or(x.clone());
            hearth_gaming::mods::copy_tree(&src, &plugins.join(format!("{dns}-{dname}"))).map_err(|e| e.to_string())?;
            if let Some(cfg) = hearth_gaming::organizer::vfs::ci_resolve(&x, "config") {
                let _ = hearth_gaming::mods::copy_tree(&cfg, &prof.join("config"));
            }
        }
        n += 1;
        let _ = std::fs::remove_dir_all(&x);
    }
    let _ = std::fs::remove_dir_all(prof.join("downloads"));
    let _ = std::fs::remove_dir_all(prof.join("x"));
    use_profile(&bep, &profiles, &prof)?;
    Ok(format!("{} is in a profile of its own ({n} mods); Valheim's BepInEx uses it now. Your earlier plugins are the \"Default\" profile.", name.replace('_', " ")))
}

/// Points BepInEx/plugins at a profile's folder (the real folder there the first time becomes the "Default" profile).
pub fn use_profile(bep: &Path, profiles: &Path, prof: &Path) -> Result<(), String> {
    std::fs::create_dir_all(bep).map_err(|e| e.to_string())?;
    let pl = bep.join("plugins");
    let meta = std::fs::symlink_metadata(&pl);
    match meta {
        Ok(m) if m.file_type().is_symlink() => std::fs::remove_file(&pl).map_err(|e| e.to_string())?,
        Ok(m) if m.is_dir() => {
            let def = profiles.join("Default").join("plugins");
            std::fs::create_dir_all(def.parent().unwrap_or(profiles)).map_err(|e| e.to_string())?;
            if def.exists() {
                return Err("BepInEx's plugins folder and a Default profile are both there: nothing was changed.".into());
            }
            if std::fs::rename(&pl, &def).is_err() {
                hearth_gaming::mods::copy_tree(&pl, &def).map_err(|e| e.to_string())?;
                std::fs::remove_dir_all(&pl).map_err(|e| e.to_string())?;
            }
        }
        _ => {}
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(prof.join("plugins"), &pl).map_err(|e| format!("Couldn't point BepInEx at the profile ({e})"))?;
    Ok(())
}

/// A CurseForge modpack: a new Prism Launcher instance with its Minecraft and Fabric, its mods and its overrides.
pub fn install_curseforge(key: &str, mod_id: u64, file_id: u64) -> Result<String, String> {
    let h = [("x-api-key", key), ("Accept", "application/json")];
    let f = sources::get(&format!("https://api.curseforge.com/v1/mods/{mod_id}/files/{file_id}"), &h)?;
    let url = f["data"]["downloadUrl"].as_str().ok_or("CurseForge doesn't let this modpack be downloaded by other apps.")?.to_string();
    let w = back::own_dir().join("curseforge").join(file_id.to_string());
    let _ = std::fs::remove_dir_all(&w);
    std::fs::create_dir_all(&w).map_err(|e| e.to_string())?;
    let zip = w.join("pack.zip");
    if !Command::new("curl").args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-o"]).arg(&zip).arg(&url).status().map(|s| s.success()).unwrap_or(false) {
        return Err("Couldn't download the modpack.".into());
    }
    let x = w.join("x");
    hearth_gaming::mods::unpack_to(&zip, &x)?;
    let man: Value = serde_json::from_slice(&std::fs::read(x.join("manifest.json")).map_err(|_| "The modpack has no manifest.json.".to_string())?).map_err(|e| e.to_string())?;
    let mc = man["minecraft"]["version"].as_str().unwrap_or("").to_string();
    let loader = man["minecraft"]["modLoaders"].as_array().and_then(|l| l.iter().find(|m| m["primary"] == true).or(l.first())).and_then(|m| m["id"].as_str()).unwrap_or("").to_string();
    let Some(fabric) = loader.strip_prefix("fabric-") else {
        return Err(format!("This modpack uses {loader}: Hearth sets up Fabric modpacks."));
    };
    let root = frameworks::prism_dir().ok_or("Modpacks go into Prism Launcher: Set up Fabric (Minecraft) first.")?;
    let name = man["name"].as_str().unwrap_or("Modpack").to_string();
    let inst = frameworks::new_instance(&root, &name, &mc, fabric, None)?;
    let mods = inst.join(".minecraft/mods");
    let mut got = 0;
    let mut missing = Vec::new();
    for m in man["files"].as_array().cloned().unwrap_or_default() {
        let (pid, fid) = (m["projectID"].as_u64().unwrap_or(0), m["fileID"].as_u64().unwrap_or(0));
        let Ok(fi) = sources::get(&format!("https://api.curseforge.com/v1/mods/{pid}/files/{fid}"), &h) else { missing.push(pid.to_string()); continue };
        let (Some(u), Some(fname)) = (fi["data"]["downloadUrl"].as_str(), fi["data"]["fileName"].as_str()) else { missing.push(fi["data"]["displayName"].as_str().unwrap_or("").to_string()); continue };
        if Command::new("curl").args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "-o"]).arg(mods.join(hearth_gaming::util::safe_name(fname))).arg(u).status().map(|s| s.success()).unwrap_or(false) {
            got += 1;
        } else {
            missing.push(fname.to_string());
        }
    }
    let ov = x.join(man["overrides"].as_str().unwrap_or("overrides"));
    if ov.is_dir() {
        let _ = hearth_gaming::mods::copy_tree(&ov, &inst.join(".minecraft"));
    }
    let _ = std::fs::remove_dir_all(&w);
    Ok(if missing.is_empty() {
        format!("{name} is a new Prism Launcher instance: Minecraft {mc}, Fabric {fabric}, {got} mods.")
    } else {
        format!("{name} is a new Prism Launcher instance with {got} mods; {} couldn't be downloaded by other apps (their authors' choice): {}", missing.len(), missing.join(", "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dependency_string_names_its_mod() {
        assert_eq!(dep_name("denikson-BepInExPack_Valheim-5.4.2202"), "BepInExPack_Valheim");
        assert_eq!(dep_name("ValheimModding-Jotunn-2.20.0"), "Jotunn");
        assert_eq!(dep_name("odd"), "odd");
    }

    #[test]
    fn plugins_point_at_the_profile_and_the_old_ones_become_default() {
        let t = std::env::temp_dir().join(format!("hearth-sets-{}", std::process::id()));
        let bep = t.join("game/BepInEx");
        std::fs::create_dir_all(bep.join("plugins/OldMod")).unwrap();
        let profiles = t.join("profiles");
        let prof = profiles.join("Pack");
        std::fs::create_dir_all(prof.join("plugins/NewMod")).unwrap();
        use_profile(&bep, &profiles, &prof).unwrap();
        assert!(bep.join("plugins/NewMod").is_dir());
        assert!(profiles.join("Default/plugins/OldMod").is_dir());
        // switching again just moves the link
        use_profile(&bep, &profiles, &profiles.join("Default")).unwrap();
        assert!(bep.join("plugins/OldMod").is_dir());
        let _ = std::fs::remove_dir_all(&t);
    }
}
