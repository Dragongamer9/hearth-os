//! Making one: a folder with the app's files and a `brackhorn.json` that says what it is. The same folder gives the same bytes every time.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ed25519_dalek::SigningKey;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{e2s, head_bytes, hex, inside, BLOCK, MOST_PACKS, R};

/// A file as it was in a version: what's in it (or where a link leads), whether it can be run, how big.
#[derive(Clone, Debug, PartialEq)]
pub struct One {
    pub is: String,
    pub run: bool,
    pub size: u64,
}

pub type Files = BTreeMap<String, One>;

fn walk(top: &Path, dir: &Path, v: &mut Files) -> R<()> {
    let mut l: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().collect();
    l.sort_by_key(|e| e.file_name());
    for e in l {
        let (p, t) = (e.path(), e.file_type().map_err(e2s)?);
        let name = p.strip_prefix(top).map_err(e2s)?.to_str().ok_or_else(|| format!("{} has a name that isn't text", p.display()))?.to_string();
        if !inside(&name) {
            return Err(format!("{name} can't be a file's name in a package"));
        }
        if t.is_dir() {
            walk(top, &p, v)?;
        } else if t.is_symlink() {
            let to = std::fs::read_link(&p).map_err(e2s)?;
            let mut deep = name.split('/').count() as i64 - 1;
            for c in to.components() {
                deep += match c {
                    std::path::Component::ParentDir => -1,
                    std::path::Component::Normal(_) => 1,
                    std::path::Component::CurDir => 0,
                    _ => -9999,
                };
                if deep < 0 {
                    return Err(format!("{name} is a link that leads out of the package ({})", to.display()));
                }
            }
            v.insert(name, One { is: format!("link {}", to.display()), run: false, size: 0 });
        } else if t.is_file() {
            let m = std::fs::metadata(&p).map_err(e2s)?;
            if m.permissions().mode() & 0o6000 != 0 {
                return Err(format!("{name} is marked to run as somebody else (setuid): a package can't do that"));
            }
            let (mut f, mut sum, mut b) = (std::fs::File::open(&p).map_err(e2s)?, Sha256::new(), vec![0; 1 << 20]);
            loop {
                let n = f.read(&mut b).map_err(e2s)?;
                if n == 0 {
                    break;
                }
                sum.update(&b[..n]);
            }
            v.insert(name, One { is: hex(&sum.finalize()), run: m.permissions().mode() & 0o111 != 0, size: m.len() });
        } else {
            return Err(format!("{name} isn't a file, a folder or a link"));
        }
    }
    Ok(())
}

pub fn files_of(top: &Path) -> R<Files> {
    let mut v = Files::new();
    walk(top, top, &mut v)?;
    Ok(v)
}

/// What a new version brings over an old one: the files that are new or changed, and the names that are gone (a folder's, when all of it is).
pub fn changes(old: &Files, new: &Files) -> (Vec<String>, Vec<String>) {
    let brings = new.iter().filter(|(n, f)| old.get(*n) != Some(f)).map(|(n, _)| n.clone()).collect();
    let mut dirs = BTreeSet::new();
    for n in new.keys() {
        let mut at = 0;
        while let Some(i) = n[at..].find('/') {
            at += i + 1;
            dirs.insert(&n[..at - 1]);
        }
    }
    let mut gone = BTreeSet::new();
    for n in old.keys().filter(|n| !new.contains_key(*n)) {
        // (what's a folder now, or is in something that's a file now, is hidden by that already)
        if dirs.contains(n.as_str()) {
            continue;
        }
        let (mut at, mut top, mut hidden) = (0, n.as_str(), false);
        while let Some(i) = n[at..].find('/') {
            at += i + 1;
            let d = &n[..at - 1];
            if new.contains_key(d) {
                hidden = true;
                break;
            }
            if !dirs.contains(d) {
                top = d;
                break;
            }
        }
        if !hidden {
            gone.insert(top.to_string());
        }
    }
    (brings, gone.into_iter().collect())
}

/// One squashfs with these files. `gone`: hidden from the packs below it.
fn pack(top: &Path, files: &[String], gone: &[String], out: &Path, tmp: &Path) -> R<()> {
    let _ = std::fs::remove_dir_all(tmp);
    std::fs::create_dir_all(tmp).map_err(e2s)?;
    let stage = tmp.join("files");
    std::fs::create_dir_all(&stage).map_err(e2s)?;
    for n in files {
        let (from, to) = (top.join(n), stage.join(n));
        std::fs::create_dir_all(to.parent().unwrap_or(&stage)).map_err(e2s)?;
        let m = std::fs::symlink_metadata(&from).map_err(e2s)?;
        if m.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&from).map_err(e2s)?, &to).map_err(e2s)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("{n}: {e}"))?;
            let run = m.permissions().mode() & 0o111 != 0;
            std::fs::set_permissions(&to, std::fs::Permissions::from_mode(if run { 0o755 } else { 0o644 })).map_err(e2s)?;
        }
    }
    let mut dirs = vec![stage.clone()];
    while let Some(d) = dirs.pop() {
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).map_err(e2s)?;
        dirs.extend(std::fs::read_dir(&d).map_err(e2s)?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()));
    }
    // (a device of the numbers 0 and 0 is how an overlay says "this isn't here any more")
    let hide = tmp.join("gone");
    let mut h = String::new();
    for g in gone {
        let mut at = 0;
        while let Some(i) = g[at..].find('/') {
            at += i + 1;
            let d = &g[..at - 1];
            let line = format!("\"{}\" d 755 0 0\n", d.replace('\\', "\\\\").replace('"', "\\\""));
            if !stage.join(d).is_dir() && !h.contains(&line) {
                h.push_str(&line);
            }
        }
        h.push_str(&format!("\"{}\" c 644 0 0 0 0\n", g.replace('\\', "\\\\").replace('"', "\\\"")));
    }
    std::fs::write(&hide, h).map_err(e2s)?;
    let _ = std::fs::remove_file(out);
    let o = Command::new("mksquashfs").arg(&stage).arg(out).args(["-all-root", "-noappend", "-quiet", "-no-progress", "-no-xattrs", "-comp", "zstd", "-Xcompression-level", "15", "-b", "256K", "-mkfs-time", "0", "-all-time", "0", "-pf"]).arg(&hide).env_remove("SOURCE_DATE_EPOCH").output().map_err(|e| format!("mksquashfs (squashfs-tools) is needed to make a package: {e}"))?;
    let _ = std::fs::remove_dir_all(tmp);
    if !o.status.success() {
        return Err(format!("mksquashfs: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let f = std::fs::OpenOptions::new().write(true).open(out).map_err(e2s)?;
    let n = f.metadata().map_err(e2s)?.len();
    f.set_len(n.div_ceil(BLOCK) * BLOCK).map_err(e2s)
}

fn index(v: &Value) -> R<(Files, Vec<Value>)> {
    let f = v["files"].as_object().ok_or("the last version's list can't be read")?;
    let files = f.iter().filter_map(|(n, x)| Some((n.clone(), One { is: x[0].as_str()?.into(), run: x[1].as_bool()?, size: x[2].as_u64()? }))).collect();
    Ok((files, v["packs"].as_array().cloned().unwrap_or_default()))
}

pub struct Made {
    /// The whole package in one file.
    pub file: PathBuf,
    /// For the Store: the front alone, each pack by itself, and the list the next version is made from.
    pub parts: PathBuf,
    /// What somebody with the last version downloads.
    pub update: u64,
    pub whole: u64,
}

/// `dir` has brackhorn.json and the app's files in `files/`. `last`: the .files.json of the version before, for an update that only brings what changed.
pub fn make(dir: &Path, last: Option<&Path>, out: &Path, key: &SigningKey) -> R<Made> {
    let said = std::fs::read_to_string(dir.join("brackhorn.json")).map_err(|e| format!("{}/brackhorn.json: {e}", dir.display()))?;
    let mut m: Value = serde_json::from_str(&said).map_err(|e| format!("brackhorn.json: {e}"))?;
    let top = dir.join("files");
    let files = files_of(&top)?;
    for (n, c) in m["commands"].as_object().into_iter().flatten() {
        let run = c.as_str().or_else(|| c["run"].as_str()).unwrap_or("");
        if !files.get(run).is_some_and(|f| f.run || f.is.starts_with("link ")) {
            return Err(format!("the command {n} starts files/{run}, which isn't there or can't be run"));
        }
    }
    for (n, e) in m["menu"].as_object().into_iter().flatten() {
        if let Some(i) = e["icon"].as_str().filter(|i| !files.contains_key(*i)) {
            return Err(format!("the menu entry {n} has files/{i} for a picture, which isn't there"));
        }
    }
    std::fs::create_dir_all(out).map_err(e2s)?;
    let name = format!("{}-{}", m["id"].as_str().unwrap_or("app"), m["version"].as_str().unwrap_or("0"));
    let parts = out.join(format!("{name}-parts"));
    let _ = std::fs::remove_dir_all(&parts);
    std::fs::create_dir_all(&parts).map_err(e2s)?;
    let all: u64 = files.values().map(|f| f.size).sum();
    let mut packs: Vec<Value> = Vec::new();
    let (mut brings, mut gone) = (files.keys().cloned().collect::<Vec<_>>(), Vec::new());
    if let Some(l) = last {
        let v: Value = serde_json::from_slice(&std::fs::read(l).map_err(|e| format!("{}: {e}", l.display()))?).map_err(e2s)?;
        if v["id"] != m["id"] {
            return Err("the last version's list is another app's".into());
        }
        let (old, had) = index(&v)?;
        // What's been replaced since still takes room on a PC: when that's more than a third, or there are many packs, it's made whole again.
        let kept: u64 = v["raw"].as_u64().unwrap_or(0);
        let (b, g) = changes(&old, &files);
        let new: u64 = b.iter().map(|n| files[n].size).sum();
        if had.len() < MOST_PACKS && kept + new <= all + all / 3 {
            (packs, brings, gone) = (had, b, g);
        }
    }
    let raw = |packs: &[Value]| packs.iter().filter_map(|p| p["raw"].as_u64()).sum::<u64>();
    let mut update = 0;
    if !(brings.is_empty() && gone.is_empty()) || packs.is_empty() {
        let tmp = parts.join("new.sqfs");
        pack(&top, &brings, &gone, &tmp, &parts.join("stage"))?;
        let one = files_of_one(&tmp)?;
        update = one.1;
        std::fs::rename(&tmp, parts.join(format!("{}.pack", one.0))).map_err(e2s)?;
        packs.push(json!({"sha256": one.0, "size": one.1, "raw": brings.iter().map(|n| files[n].size).sum::<u64>()}));
    }
    m["packs"] = packs.iter().map(|p| json!({"sha256": p["sha256"], "size": p["size"]})).collect();
    m["installed"] = all.into();
    if m["for"].is_null() {
        m["for"] = json!({"os": ["scratch"], "cpu": "x86_64"});
    }
    let head = head_bytes(&m, std::slice::from_ref(key))?;
    std::fs::write(parts.join("head"), &head).map_err(e2s)?;
    let list: serde_json::Map<String, Value> = files.iter().map(|(n, f)| (n.clone(), json!([f.is, f.run, f.size]))).collect();
    std::fs::write(parts.join("files.json"), serde_json::to_vec(&json!({"id": m["id"], "version": m["version"], "raw": raw(&packs), "packs": packs, "files": list})).map_err(e2s)?).map_err(e2s)?;
    // The whole one, when every pack is here (an update's older packs are beside the last version's).
    let file = out.join(format!("{name}.brackhorn"));
    let older = last.and_then(Path::parent).map(Path::to_path_buf);
    let at: Option<Vec<PathBuf>> = packs.iter().map(|p| [Some(parts.clone()), older.clone()].into_iter().flatten().map(|d| d.join(format!("{}.pack", p["sha256"].as_str().unwrap_or("")))).find(|f| f.exists())).collect();
    if let Some(at) = &at {
        let half = file.with_extension("half");
        let mut f = std::fs::File::create(&half).map_err(e2s)?;
        f.write_all(&head).map_err(e2s)?;
        for p in at {
            std::io::copy(&mut std::fs::File::open(p).map_err(e2s)?, &mut f).map_err(e2s)?;
            let to = parts.join(p.file_name().unwrap_or_default());
            if !to.exists() {
                std::fs::hard_link(p, &to).or_else(|_| std::fs::copy(p, &to).map(|_| ())).map_err(e2s)?;
            }
        }
        std::fs::rename(&half, &file).map_err(e2s)?;
    }
    let whole = head.len() as u64 + packs.iter().filter_map(|p| p["size"].as_u64()).sum::<u64>();
    Ok(Made { file: if at.is_some() { file } else { PathBuf::new() }, parts, update, whole })
}

fn files_of_one(f: &Path) -> R<(String, u64)> {
    let mut s = Sha256::new();
    let n = std::io::copy(&mut std::fs::File::open(f).map_err(e2s)?, &mut s).map_err(e2s)?;
    Ok((hex(&s.finalize()), n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(l: &[(&str, &str)]) -> Files {
        l.iter().map(|(n, is)| (n.to_string(), One { is: is.to_string(), run: false, size: 1 })).collect()
    }

    #[test]
    fn an_update_only_brings_what_changed() {
        let old = f(&[("a", "1"), ("b/c", "1"), ("b/d", "1"), ("old/x/y", "1"), ("old/z", "1"), ("was-dir/q", "1"), ("was-file", "1")]);
        let new = f(&[("a", "1"), ("b/c", "2"), ("n", "1"), ("was-dir", "1"), ("was-file/in", "1")]);
        assert_eq!(changes(&old, &new), (vec!["b/c".into(), "n".into(), "was-dir".into(), "was-file/in".into()], vec!["b/d".into(), "old".into()]));
        assert_eq!(changes(&new, &new), (vec![], vec![]));
    }

    #[test]
    fn one_is_made_updated_and_read() {
        if Command::new("mksquashfs").arg("-version").output().is_err() {
            return eprintln!("no mksquashfs here: not tried");
        }
        let d = std::env::temp_dir().join(format!("brackhorn-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("app/files/bin")).unwrap();
        let (app, k) = (d.join("app/files"), SigningKey::from_bytes(&[3; 32]));
        let said = |v: &str| std::fs::write(d.join("app/brackhorn.json"), json!({"id": "x", "name": "X", "version": v, "maker": "Me", "licence": "MIT", "about": "It", "commands": {"x": "bin/x"}}).to_string()).unwrap();
        // something that doesn't get smaller, so the sizes say what's in it
        let noise = |n: u64| -> Vec<u8> { (0..20000u64).flat_map(|i| Sha256::digest((i * 7 + n).to_le_bytes()).to_vec()).collect() };
        std::fs::write(app.join("bin/x"), "#!/bin/sh\n").unwrap();
        std::fs::write(app.join("big"), noise(1)).unwrap();
        std::fs::write(app.join("goes away"), "1").unwrap();
        said("1");
        assert!(make(&d.join("app"), None, &d.join("out"), &k).err().unwrap().contains("can't be run"));
        std::fs::set_permissions(app.join("bin/x"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let one = make(&d.join("app"), None, &d.join("out"), &k).unwrap();
        let again = make(&d.join("app"), None, &d.join("again"), &k).unwrap();
        assert_eq!(std::fs::read(&one.file).unwrap(), std::fs::read(&again.file).unwrap(), "the same folder gives the same bytes");
        std::fs::remove_file(app.join("goes away")).unwrap();
        std::fs::write(app.join("new"), "2").unwrap();
        said("2");
        let two = make(&d.join("app"), Some(&one.parts.join("files.json")), &d.join("out"), &k).unwrap();
        assert!(two.update < 20000 && two.whole > 600_000, "{} of {}", two.update, two.whole);
        let h = crate::read_head(&mut std::fs::File::open(&two.file).unwrap()).unwrap();
        assert_eq!((h.manifest.packs.len(), h.manifest.s("version")), (2, "2"));
        assert_eq!(std::fs::metadata(&two.file).unwrap().len(), two.whole);
        let l = Command::new("unsquashfs").args(["-lls", "-no-progress"]).arg(two.parts.join(format!("{}.pack", h.manifest.packs[1].sha256))).output().unwrap();
        let l = String::from_utf8_lossy(&l.stdout).into_owned();
        assert!(l.lines().any(|x| x.starts_with('c') && x.ends_with("goes away")) && l.contains("/new") && !l.contains("/big"), "{l}");
        // most of it is another: made whole again
        std::fs::write(app.join("big"), noise(900_000)).unwrap();
        said("3");
        let three = make(&d.join("app"), Some(&two.parts.join("files.json")), &d.join("out"), &k).unwrap();
        assert_eq!(crate::read_head(&mut std::fs::File::open(&three.file).unwrap()).unwrap().manifest.packs.len(), 1);
        std::os::unix::fs::symlink("../../etc", app.join("out")).unwrap();
        assert!(make(&d.join("app"), None, &d.join("out"), &k).err().unwrap().contains("leads out"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
