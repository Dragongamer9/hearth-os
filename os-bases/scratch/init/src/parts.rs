//! Quick updates of Hearth's apps through the Store, in your home folder: the Rust twin of the Debian edition's
//! hearth-part (os/system_files/usr/libexec/hearth/hearth-part), with the same commands, folders and files, so the
//! Store, Mantel and the apps use it unchanged. Starting an app through it doesn't have to start Python first.
//!
//! A newer copy of an app is in ~/.local/share/hearth/parts/<id>/<version>/, named by part.json next to it. It's used
//! only when it was made for this Brackhorn, hasn't failed in this sign-in, and hasn't failed twice in a row;
//! anything wrong means the copy built into Hearth. Never used by root: your home folder is yours to change.
//!
//! Hearth from scratch takes the copies made for Hearth OS on Debian too (`also-for.json`, made with the system), but only ones
//! that can start here: every library and version a copy asks for is looked up before it's put in (elf.rs).

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::update::fits;
use crate::{elf, layers};

/// What this system takes besides what's made for it: {"os": ["1.18"], "builtIn": {id: the Store version the built-in one is
/// as new as}, "mustHave": {id: [file in the copy, text]}, "notHere": {id: why}}.
pub const ALSO: &str = "/usr/share/hearth/store/also-for.json";

pub struct Parts {
    pub root: PathBuf,
    pub state: PathBuf,
    /// This sign-in's folder.
    pub run: PathBuf,
    pub os: String,
    pub is_root: bool,
    pub also: Value,
    /// The system its libraries are looked up in.
    pub system: PathBuf,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// hearth-part's rule for ids and versions.
pub fn safe(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('.') && s.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
}

fn read(p: &Path) -> Option<Value> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object)
}

fn write(p: &Path, v: &Value) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    crate::etc::replace(p, &(serde_json::to_string_pretty(v).unwrap_or_default() + "\n"), 0o644)
}

/// The Store has one file for this system and the one from before. Where a text in it has other words here, it's in there a second time, in its folder
/// "brackhorn" (brand-part.py, quick-update.yml): those are put in place of the others. One that can't be is no reason not to have the update.
fn own_words(copy: &Path) {
    fn walk(from: &Path, to: &Path, top: &Path) {
        for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
            let (new, old) = (e.path(), to.join(e.file_name()));
            let (Ok(n), Ok(o)) = (std::fs::symlink_metadata(&new), std::fs::symlink_metadata(&old)) else { continue };
            if n.is_dir() && o.is_dir() {
                walk(&new, &old, top);
            } else if n.is_file() && o.is_file() && old.starts_with(top) {
                let _ = std::fs::set_permissions(&new, o.permissions()).and_then(|_| std::fs::rename(&new, &old));
            }
        }
    }
    let own = copy.join("brackhorn");
    if std::fs::symlink_metadata(&own).is_ok_and(|m| m.is_dir()) {
        walk(&own, copy, copy);
        let _ = std::fs::remove_dir_all(&own);
    }
}

impl Parts {
    pub fn here() -> Parts {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let home = PathBuf::from(env("HOME").unwrap_or_else(|| "/".into()));
        let uid = unsafe { libc::geteuid() };
        Parts {
            root: env("HEARTH_PARTS").map(PathBuf::from).unwrap_or(home.join(".local/share/hearth/parts")),
            state: env("HEARTH_PARTS_STATE").map(PathBuf::from).unwrap_or(home.join(".local/state/hearth/parts")),
            run: env("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or(PathBuf::from(format!("/tmp/hearth-{uid}"))),
            os: std::fs::read_to_string(env("HEARTH_VERSION_FILE").unwrap_or(crate::update::OS.into())).unwrap_or_default().trim().into(),
            is_root: uid == 0,
            also: read(Path::new(&env("HEARTH_ALSO_FOR").unwrap_or(ALSO.into()))).unwrap_or(Value::Null),
            system: "/".into(),
        }
    }

    fn fits(&self, made_for: &Value) -> bool {
        fits(made_for, &self.os) || self.also["os"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|o| fits(made_for, o))
    }

    /// Why a copy that's unpacked in `dir` can't be used here, in words.
    fn unusable(&self, id: &str, dir: &Path, inner: &str) -> Option<String> {
        if let Some(must) = self.also["mustHave"][id].as_array() {
            let (file, text) = (must.first().and_then(Value::as_str).unwrap_or(""), must.get(1).and_then(Value::as_str).unwrap_or(""));
            let b = std::fs::read(dir.join(file)).unwrap_or_default();
            if text.is_empty() || !b.windows(text.len()).any(|w| w == text.as_bytes()) {
                return Some("this version doesn't know this Hearth yet".into());
            }
        }
        let p = dir.join(inner);
        if p.is_file() { elf::cant_start(&p, dir, &self.system) } else { None }
    }

    pub fn info(&self, id: &str) -> Option<Value> {
        read(&self.root.join(id).join("part.json"))
    }

    fn marks(&self, id: &str) -> (PathBuf, PathBuf) {
        (self.run.join(format!("hearth-part-{id}.failed")), self.state.join(format!("{id}.json")))
    }

    fn fails(&self, id: &str, version: &str) -> u64 {
        let s = read(&self.marks(id).1).unwrap_or(Value::Null);
        if s["version"].as_str() == Some(version) { s["fails"].as_u64().unwrap_or(0) } else { 0 }
    }

    /// The Store's copy when it may be used, else the built-in path.
    pub fn chosen(&self, id: &str, builtin: &str) -> String {
        self.copy(id, builtin).unwrap_or_else(|| builtin.to_string())
    }

    fn copy(&self, id: &str, builtin: &str) -> Option<String> {
        use std::os::unix::fs::PermissionsExt;
        if self.is_root || !safe(id) {
            return None;
        }
        let i = self.info(id)?;
        let version = i["version"].as_str().filter(|v| safe(v))?;
        // (an app that isn't built in has only this copy: marked as one that didn't start, it would be no app at all. The owner's Hearth Helper, Dec 31, 2026)
        let gave_up = Path::new(builtin).exists() && (self.marks(id).0.exists() || self.fails(id, version) >= 2);
        if !self.fits(&i["os"]) || gave_up || self.also["notHere"][id].is_string() {
            return None;
        }
        // A system update brought a newer one than this copy (it isn't the one that was built in when the copy was got).
        let own = self.also["builtIn"][id].as_str().unwrap_or("");
        if !own.is_empty() && i["builtIn"].as_str() != Some(own) && layers::newer(own, version) {
            return None;
        }
        let inner = i["path"].as_str().unwrap_or("").trim_matches('/');
        if inner.split('/').any(|p| p == "..") {
            return None;
        }
        let mut p = self.root.join(id).join(version);
        if !inner.is_empty() {
            p = p.join(inner);
        }
        let m = std::fs::metadata(&p).ok()?;
        let b = std::fs::metadata(builtin).ok();
        let ok = match b {
            Some(b) if b.is_file() => m.is_file() && m.permissions().mode() & 0o111 != 0,
            Some(b) if b.is_dir() => m.is_dir(),
            _ => true,
        };
        ok.then(|| p.to_string_lossy().to_string())
    }

    /// The copy closed right after starting: the built-in one until the next sign-in, and after the second time until
    /// another version comes. What to tell the person.
    pub fn failed(&self, id: &str) -> Option<String> {
        if !safe(id) {
            return None;
        }
        let i = self.info(id).unwrap_or(Value::Null);
        let v = i["version"].as_str().unwrap_or("");
        let name = i["name"].as_str().unwrap_or(id);
        let (mark, state) = self.marks(id);
        let _ = std::fs::create_dir_all(&self.run);
        let _ = std::fs::write(mark, "");
        let fails = self.fails(id, v) + 1;
        let _ = write(&state, &json!({"version": v, "fails": fails, "at": now()}));
        let said = if fails >= 2 {
            format!("The update to {name} ({v}) didn't start twice, so the {name} built into Brackhorn is used until the next update. Hearth Store \u{203a} Updates can remove it.")
        } else {
            format!("The update to {name} ({v}) didn't start, so the {name} built into Brackhorn is used until you sign in again.")
        };
        hearth_log::say("store-part", hearth_log::Level::Error, &said);
        Some(said)
    }

    pub fn ok(&self, id: &str) {
        let v = self.info(id).and_then(|i| i["version"].as_str().map(str::to_string)).unwrap_or_default();
        if safe(id) && self.fails(id, &v) > 0 {
            let _ = write(&self.marks(id).1, &json!({"version": v, "fails": 0, "at": now()}));
        }
    }

    pub fn retry(&self, id: &str) {
        if safe(id) {
            let (mark, state) = self.marks(id);
            let _ = std::fs::remove_file(mark);
            let _ = std::fs::remove_file(state);
        }
    }

    /// An app of the Store's list that can run here, newest first: its name, and the copy to get. What's only a piece of the system isn't one.
    pub fn offered(&self, list: &Value, id: &str) -> Option<(String, Value)> {
        if !safe(id) || self.also["notHere"][id].is_string() {
            return None;
        }
        let mut best: Option<(String, Value)> = None;
        for a in list["apps"].as_array().into_iter().flatten().filter(|a| a["part"]["id"] == id && a["kind"] != "builtin" && self.fits(&a["part"]["os"])) {
            let version = a["part"]["version"].as_str().unwrap_or("");
            if safe(version) && best.as_ref().is_none_or(|(_, b)| layers::newer(version, b["version"].as_str().unwrap_or(""))) {
                best = Some((a["name"].as_str().unwrap_or(id).to_string(), a["part"].clone()));
            }
        }
        best
    }

    /// Puts a downloaded .tar.gz in: checked, unpacked beside the old copy, then switched with one rename.
    pub fn install(&self, id: &str, version: &str, file: &Path, url: &str, sha256: &str, made_for: &str, inner: &str) -> Result<(), String> {
        let e2s = |e: std::io::Error| e.to_string();
        if !safe(id) || !safe(version) {
            return Err("a bad name".into());
        }
        if let Some(why) = self.also["notHere"][id].as_str() {
            return Err(format!("{why} Nothing changed"));
        }
        if !layers::sha256_of(file).map_err(e2s)?.eq_ignore_ascii_case(sha256.trim()) {
            return Err("the download doesn't match the list's SHA-256, so nothing changed".into());
        }
        let base = self.root.join(id);
        std::fs::create_dir_all(&base).map_err(e2s)?;
        let unpack = base.join(format!(".unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&unpack);
        std::fs::create_dir_all(&unpack).map_err(e2s)?;
        let mut unusable = None;
        let done = (|| {
            // (tar never writes outside the folder it's given)
            let f = std::fs::File::open(file)?;
            tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(&unpack)?;
            own_words(&unpack);
            unusable = self.unusable(id, &unpack, inner.trim_matches('/'));
            if unusable.is_some() {
                return Err(std::io::ErrorKind::Unsupported.into());
            }
            let dest = base.join(version);
            if dest.exists() {
                std::fs::remove_dir_all(&dest)?;
            }
            std::fs::rename(&unpack, &dest)
        })();
        if let Err(e) = done {
            let _ = std::fs::remove_dir_all(&unpack);
            if let Some(why) = unusable {
                // written down, so the Store doesn't offer this version again
                let _ = write(&self.state.join(format!("{id}.refused.json")), &json!({"version": version, "why": why, "at": now()}));
                return Err(format!("{version} can't run on this Hearth: {why}. Nothing changed"));
            }
            return Err(e.to_string());
        }
        let old = self.info(id).and_then(|i| i["version"].as_str().map(str::to_string));
        let previous = old.clone().filter(|o| o != version);
        let made: Value = made_for.into();
        let _ = std::fs::remove_file(self.state.join(format!("{id}.refused.json")));
        write(&base.join("part.json"), &json!({"builtIn": self.also["builtIn"][id], "id": id, "version": version, "os": made, "path": inner, "sha256": sha256.trim().to_lowercase(), "url": url, "installed": now(), "previous": previous})).map_err(e2s)?;
        let _ = std::fs::remove_file(self.marks(id).0);
        // Only this version and the one before it stay.
        for e in std::fs::read_dir(&base).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n != version && Some(&n) != old.as_ref() && n != "part.json" && !n.starts_with('.') {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        Ok(())
    }

    /// Back to the version before (which stays next to it), or an error when there's none.
    pub fn previous(&self, id: &str) -> Result<String, String> {
        let mut i = self.info(id).filter(|_| safe(id)).ok_or("no update of it is installed")?;
        let p = i["previous"].as_str().filter(|p| safe(p) && self.root.join(id).join(p).is_dir()).ok_or("there's no version before this one here")?.to_string();
        i["previous"] = i["version"].clone();
        i["version"] = p.clone().into();
        write(&self.root.join(id).join("part.json"), &i).map_err(|e| e.to_string())?;
        self.retry(id);
        Ok(p)
    }

    /// Back to the built-in one for good; the copy goes to the Trash.
    pub fn remove(&self, id: &str, home: &Path) -> std::io::Result<()> {
        let base = self.root.join(id);
        if !safe(id) || !base.is_dir() {
            return Ok(());
        }
        let trash = home.join(".local/share/Trash/files");
        std::fs::create_dir_all(&trash)?;
        std::fs::rename(base, trash.join(format!("hearth-part-{id}-{}", now())))
    }

    pub fn status(&self, only: Option<&str>) -> Value {
        let mut ids: Vec<String> = match only {
            Some(i) => vec![i.to_string()],
            None => std::fs::read_dir(&self.root).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(),
        };
        ids.sort();
        let mut out = serde_json::Map::new();
        for id in ids.into_iter().filter(|i| safe(i)) {
            if let Some(i) = self.info(&id) {
                let v = i["version"].as_str().unwrap_or("");
                out.insert(id.clone(), json!({"version": i["version"], "os": i["os"], "fits": self.fits(&i["os"]), "fails": self.fails(&id, v), "failedNow": self.marks(&id).0.exists()}));
            }
        }
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tgz(dir: &Path, name: &str, body: &str) -> (PathBuf, String) {
        let f = dir.join(format!("{name}.tar.gz"));
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(&f).unwrap(), flate2::Compression::fast()));
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        t.append_data(&mut h, "app", body.as_bytes()).unwrap();
        t.into_inner().unwrap().finish().unwrap();
        let sha = layers::sha256_of(&f).unwrap();
        (f, sha)
    }

    /// The owner's PC (Jan 1, 2027): Hearth Helper's icon came along from the system before, and pressing it did nothing.
    #[test]
    fn an_app_whose_icon_is_here_is_found_in_the_store() {
        let d = std::env::temp_dir().join(format!("hearth-parts-offered-{}", std::process::id()));
        let p = Parts { root: d.join("parts"), state: d.join("state"), run: d.join("run"), os: "scratch".into(), is_root: false, also: json!({"os": ["1.18"], "notHere": {"mantel": "no"}}), system: d };
        let app = |id: &str, v: &str, os: &str, kind: &str| json!({"name": "An app", "kind": kind, "part": {"id": id, "version": v, "os": os}});
        let list = json!({"apps": [app("hearth-helper", "1.18.9", "1.18", "app"), app("hearth-helper", "1.18.10", "1.18", "app"), app("hearth-helper", "9", "7", "app"), app("mantel", "1", "1.18", "app"), app("hearth-session", "1", "1.18", "builtin")]});
        let (name, part) = p.offered(&list, "hearth-helper").unwrap();
        assert_eq!((name.as_str(), part["version"].as_str()), ("An app", Some("1.18.10")));
        assert!(["mantel", "hearth-session", "not-there", "../x"].iter().all(|id| p.offered(&list, id).is_none()));
    }

    #[test]
    fn an_app_is_updated_fails_goes_back_and_is_removed() {
        let d = std::env::temp_dir().join(format!("hearth-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = Parts { root: d.join("parts"), state: d.join("state"), run: d.join("run"), os: "1.18.2".into(), is_root: false, also: Value::Null, system: "/".into() };
        let builtin = d.join("builtin");
        std::fs::write(&builtin, "old").unwrap();
        let b = builtin.to_str().unwrap();
        assert_eq!(p.chosen("notes", b), b);
        let (one, sha1) = tgz(&d, "1", "one");
        assert!(p.install("notes", "1.18.1", &one, "https://x", &"0".repeat(64), "1.18", "app").is_err());
        assert_eq!(p.chosen("notes", b), b);
        p.install("notes", "1.18.1", &one, "https://x", &sha1, "1.18", "app").unwrap();
        assert_eq!(p.chosen("notes", b), d.join("parts/notes/1.18.1/app").to_str().unwrap());
        // made for another Brackhorn, or asked for by root: the built-in one
        assert_eq!(Parts { os: "2.0".into(), ..Parts { root: d.join("parts"), state: d.join("state"), run: d.join("run"), os: String::new(), is_root: false, also: Value::Null, system: "/".into() } }.chosen("notes", b), b);
        assert_eq!(Parts { root: d.join("parts"), state: d.join("state"), run: d.join("run"), os: "1.18".into(), is_root: true, also: Value::Null, system: "/".into() }.chosen("notes", b), b);
        let (two, sha2) = tgz(&d, "2", "two");
        p.install("notes", "1.18.2", &two, "https://x", &sha2, "1.18", "app").unwrap();
        assert!(p.failed("notes").unwrap().contains("until you sign in again"));
        assert_eq!(p.chosen("notes", b), b);
        // signed in again: tried again; the second failure counts for good
        std::fs::remove_dir_all(d.join("run")).unwrap();
        assert!(p.chosen("notes", b).contains("1.18.2"));
        assert!(p.failed("notes").unwrap().contains("twice"));
        std::fs::remove_dir_all(d.join("run")).unwrap();
        assert_eq!(p.chosen("notes", b), b);
        assert_eq!(p.status(None)["notes"]["fails"], 2);
        // back to the version before
        assert_eq!(p.previous("notes").unwrap(), "1.18.1");
        assert!(p.chosen("notes", b).contains("1.18.1"));
        p.remove("notes", &d).unwrap();
        assert_eq!(p.chosen("notes", b), b);
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_copy_brings_this_systems_own_words() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hearth-parts-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (f, t) in [("shell/a.qml", "one"), ("shell/b.qml", "two"), ("brackhorn/shell/a.qml", "ours"), ("brackhorn/shell/new.qml", "not in the copy"), ("brackhorn/b/c", "nor this")] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), t).unwrap();
        }
        std::fs::set_permissions(d.join("shell/a.qml"), std::fs::Permissions::from_mode(0o755)).unwrap();
        // (a link out of the copy is never followed)
        std::fs::write(d.with_extension("out"), "mine").unwrap();
        std::os::unix::fs::symlink(d.with_extension("out"), d.join("shell/l")).unwrap();
        std::fs::write(d.join("brackhorn/shell/l"), "x").unwrap();
        own_words(&d);
        let is = |f: &str| std::fs::read_to_string(d.join(f)).ok();
        assert_eq!((is("shell/a.qml").as_deref(), is("shell/b.qml").as_deref(), is("shell/l").as_deref()), (Some("ours"), Some("two"), Some("mine")));
        assert_eq!(std::fs::metadata(d.join("shell/a.qml")).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(!d.join("brackhorn").exists() && !d.join("shell/new.qml").exists() && !d.join("b").exists());
        own_words(&d);
        std::fs::remove_dir_all(&d).unwrap();
        std::fs::remove_file(d.with_extension("out")).unwrap();
    }

    #[test]
    fn copies_made_for_debian_are_used_when_they_can_start_here() {
        let d = std::env::temp_dir().join(format!("hearth-parts-also-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("system")).unwrap();
        let also = |own: &str| json!({"os": ["1.18"], "builtIn": {"notes": own}, "mustHave": {"store": ["app", "knows this Hearth"]}, "notHere": {"session": "It comes with Hearth's own updates here."}});
        let parts = |own: &str| Parts { root: d.join("parts"), state: d.join("state"), run: d.join("run"), os: "scratch".into(), is_root: false, also: also(own), system: d.join("system") };
        let p = parts("1.18.5");
        let builtin = d.join("builtin");
        std::fs::write(&builtin, "old").unwrap();
        let b = builtin.to_str().unwrap();
        let (six, sha) = tgz(&d, "6", "#!/bin/sh\n");
        p.install("notes", "1.18.6", &six, "https://x", &sha, "1.18", "app").unwrap();
        assert!(p.chosen("notes", b).ends_with("1.18.6/app") && p.status(None)["notes"]["fits"] == true);
        // one that didn't start: the built-in one goes on; an app with nothing built in keeps the only copy there is
        p.failed("notes");
        assert_eq!(p.chosen("notes", b), b);
        assert!(p.chosen("notes", "/not/built/in").ends_with("1.18.6/app"));
        p.retry("notes");
        // a system update brings a newer one: that's used; an older one than the copy isn't
        assert_eq!(parts("1.18.7").chosen("notes", b), b);
        assert!(parts("1.18.6").chosen("notes", b).ends_with("1.18.6/app"));
        // a program that can't start here (the machine's own ls: nothing it asks for is in the pretend system)
        let ls = std::fs::read("/bin/ls").unwrap();
        let f = d.join("ls.tar.gz");
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(&f).unwrap(), flate2::Compression::fast()));
        let mut h = tar::Header::new_gnu();
        h.set_size(ls.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        t.append_data(&mut h, "app", ls.as_slice()).unwrap();
        t.into_inner().unwrap().finish().unwrap();
        let e = p.install("notes", "1.18.8", &f, "https://x", &layers::sha256_of(&f).unwrap(), "1.18", "app").unwrap_err();
        assert!(e.contains("can't run on this Hearth") && e.contains("libc.so.6"), "{e}");
        assert!(p.chosen("notes", b).ends_with("1.18.6/app"), "the one before stays");
        assert_eq!(read(&d.join("state/notes.refused.json")).unwrap()["version"], "1.18.8");
        // one that would lose what makes it work here, and one that is the system's own
        let (old, sha) = tgz(&d, "o", "the Debian one");
        assert!(p.install("store", "1.18.9", &old, "https://x", &sha, "1.18", "app").unwrap_err().contains("doesn't know this Hearth"));
        let (new, sha) = tgz(&d, "n", "this one knows this Hearth");
        p.install("store", "1.18.9", &new, "https://x", &sha, "1.18", "app").unwrap();
        assert!(!d.join("state/store.refused.json").exists());
        assert!(p.install("session", "1.18.9", &new, "https://x", &sha, "1.18", "app").unwrap_err().contains("Hearth's own updates"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
