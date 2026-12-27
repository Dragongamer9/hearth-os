//! `.hearth` files on this PC: put in by one write, gone back by one press. (The Store's own programs do the same in ../../init/src/extras.rs,
//! which this joins.)
//!
//!   $HEARTH_CONVERT/installed/<id>/<version>.hearth     the file as it was signed, never unpacked
//!   $HEARTH_CONVERT/installed/state.json                which version of each is used now, and which were before the last change
//!   /run/hearth/packages/at/<id>                         its files, opened read-only
//!   /run/hearth/packages/share/applications              its menu entries

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::{e2s, package, root};

type R<T> = Result<T, String>;
type Set = BTreeMap<String, String>;

fn dir() -> PathBuf {
    root().join("installed")
}

pub fn run_dir() -> PathBuf {
    std::env::var("HEARTH_PACKAGES_RUN").unwrap_or("/run/hearth/packages".into()).into()
}

pub fn at(id: &str) -> PathBuf {
    run_dir().join("at").join(id)
}

#[derive(Debug, Default, Clone, PartialEq)]
struct State {
    now: Set,
    before: Option<Set>,
    /// Whose each is: a newer version by somebody else is refused.
    owner: Set,
}

impl State {
    fn read() -> R<State> {
        let p = dir().join("state.json");
        let set = |v: &Value| -> Set { v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect() };
        // (a damaged one is never taken for "nothing is installed": the one before it is used, or it's said)
        let (a, b) = (std::fs::read(&p), std::fs::read(p.with_extension("json.bak")));
        if a.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) && b.is_err() {
            return Ok(State::default());
        }
        let v: Value = [a, b].into_iter().flatten().find_map(|b| serde_json::from_slice(&b).ok()).ok_or("the list of what's installed is damaged. Nothing was changed")?;
        Ok(State { now: set(&v["now"]), before: v["before"].is_object().then(|| set(&v["before"])), owner: set(&v["owner"]) })
    }

    /// The one write.
    fn write(&self) -> R<()> {
        let p = dir().join("state.json");
        let new = p.with_extension("json.new");
        let mut f = File::create(&new).map_err(e2s)?;
        f.write_all(&serde_json::to_vec_pretty(&json!({"now": self.now, "before": self.before, "owner": self.owner})).map_err(e2s)?).and_then(|()| f.sync_all()).map_err(e2s)?;
        if p.exists() {
            let _ = std::fs::copy(&p, p.with_extension("json.bak"));
        }
        std::fs::rename(&new, &p).and_then(|()| File::open(dir())?.sync_all()).map_err(e2s)
    }
}

fn file(id: &str, version: &str) -> PathBuf {
    dir().join(id).join(format!("{version}.hearth"))
}

/// Who made it, in the words the window says.
pub fn who(o: &package::Opened) -> R<String> {
    let mine = package::own_key(&root().join("key"))?.verifying_key().to_bytes();
    Ok(match (o.keys.contains(&mine), o.manifest["converted"].is_object()) {
        (true, _) => "Converted on this PC".into(),
        (false, true) => "Somebody Hearth doesn't know, converted on another PC".into(),
        _ => format!("Hearth doesn't know who made this. The file says {}", o.manifest["maker"]),
    })
}

/// Puts these in as one change: all of them, or nothing.
pub fn install(files: &[&str], anyone: bool) -> R<Value> {
    std::fs::create_dir_all(dir()).map_err(e2s)?;
    let old = State::read()?;
    let mut new = State { before: Some(old.now.clone()), ..old.clone() };
    let mut said = Vec::new();
    for f in files {
        let o = package::open(Path::new(f))?;
        let (id, version) = (o.manifest["id"].as_str().unwrap().to_string(), o.manifest["version"].as_str().unwrap().to_string());
        let key = package::hex(&o.keys[0]);
        let who = who(&o)?;
        if old.owner.get(&id).is_some_and(|k| !o.keys.iter().any(|x| package::hex(x) == *k)) {
            return Err(format!("{id} on this PC is by somebody else than this file: it isn't installed"));
        }
        if who != "Converted on this PC" && !anyone {
            return Err(format!("{who}. It isn't installed without your yes"));
        }
        let to = file(&id, &version);
        std::fs::create_dir_all(to.parent().unwrap()).map_err(e2s)?;
        if to.canonicalize().ok() != Path::new(f).canonicalize().ok() {
            let half = to.with_extension("half");
            std::fs::copy(f, &half)
                .and_then(|_| File::open(&half)?.sync_all())
                .and_then(|()| std::fs::rename(&half, &to))
                .map_err(|e| format!("there's no room for it, or it can't be written ({e}). Nothing was changed"))?;
        }
        new.owner.entry(id.clone()).or_insert(key);
        new.now.insert(id.clone(), version.clone());
        said.push(json!({"id": id, "version": version, "who": who}));
    }
    // What each needs is there in just the right one, before the switch.
    for (id, v) in &new.now {
        // (one that was here already and is damaged is left off and said, and stops nobody else's)
        let o = match package::open(&file(id, v)) {
            Err(_) if old.now.get(id) == Some(v) => continue,
            o => o?,
        };
        for n in o.manifest["needs"].as_array().into_iter().flatten() {
            let (nid, want) = (n["id"].as_str().unwrap_or(""), &n["exactly"]);
            let have = new.now.get(nid).map(|v| package::open(&file(nid, v))).transpose()?;
            if have.is_none_or(|h| h.manifest["files"]["sha256"] != *want) {
                return Err(format!("{id} needs {nid}, in just the one it was made with. Nothing was changed"));
            }
        }
    }
    new.write()?;
    use_all()?;
    Ok(json!({"installed": said}))
}

/// One press: everything the last change changed is as it was before it, together.
pub fn back() -> R<Value> {
    let s = State::read()?;
    let before = s.before.clone().ok_or("there's nothing to go back to")?;
    if let Some((id, v)) = before.iter().find(|(id, v)| !file(id, v).exists()) {
        return Err(format!("{id} {v} isn't here any more. Nothing was changed"));
    }
    let changed: Vec<Value> =
        s.now.keys().chain(before.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|i| s.now.get(*i) != before.get(*i)).map(|i| json!({"id": i, "from": s.now.get(i), "to": before.get(i)})).collect();
    State { now: before, before: Some(s.now), owner: s.owner }.write()?;
    use_all()?;
    Ok(json!({"changed": changed}))
}

/// Off this PC, with its files. What it kept in people's folders stays.
pub fn remove(id: &str) -> R<Value> {
    let mut s = State::read()?;
    let v = s.now.remove(id).ok_or(format!("{id} isn't installed"))?;
    for (other, v) in &s.now {
        // (a damaged one can't be started, so it needs nothing)
        let Ok(o) = package::open(&file(other, v)) else { continue };
        if o.manifest["needs"].as_array().into_iter().flatten().any(|n| n["id"] == id) {
            return Err(format!("{other} needs it: take that one off first"));
        }
    }
    s.before = None;
    s.owner.remove(id);
    s.write()?;
    use_all()?;
    let _ = std::fs::remove_dir_all(dir().join(id));
    Ok(json!({"removed": id, "version": v}))
}

fn mounted(p: &Path) -> bool {
    let t = p.to_string_lossy();
    std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default().lines().any(|l| l.split(' ').nth(4) == Some(&t))
}

/// Its files, opened where they lie in the file.
fn open_files(p: &Path, offset: u64, to: &Path) -> R<()> {
    let c = |s: &Path| std::ffi::CString::new(s.as_os_str().as_encoded_bytes()).map_err(e2s);
    let ctl = File::options().read(true).write(true).open("/dev/loop-control").map_err(|e| format!("loop: {e}"))?;
    let f = File::open(p).map_err(e2s)?;
    for _ in 0..8 {
        let n = unsafe { libc::ioctl(ctl.as_raw_fd(), 0x4C82 as _) }; // LOOP_CTL_GET_FREE
        if n < 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let dev = PathBuf::from(format!("/dev/loop{n}"));
        let l = File::open(&dev).map_err(e2s)?;
        // struct loop_config: the file, a block's size, and loop_info64 (where it begins; read only, gone when it's closed)
        let mut conf = [0u8; 304];
        conf[..4].copy_from_slice(&(f.as_raw_fd() as u32).to_ne_bytes());
        conf[8 + 24..8 + 32].copy_from_slice(&offset.to_ne_bytes());
        conf[8 + 52..8 + 56].copy_from_slice(&(1u32 | 4).to_ne_bytes());
        if unsafe { libc::ioctl(l.as_raw_fd(), 0x4C0A as _, conf.as_ptr()) } != 0 {
            continue; // somebody else was quicker
        }
        std::fs::create_dir_all(to).map_err(e2s)?;
        let (d, t) = (c(&dev)?, c(to)?);
        let r = unsafe { libc::mount(d.as_ptr(), t.as_ptr(), c"squashfs".as_ptr(), libc::MS_RDONLY | libc::MS_NOSUID | libc::MS_NODEV, std::ptr::null()) };
        return if r == 0 { Ok(()) } else { Err(format!("its files don't open: {}", std::io::Error::last_os_error())) };
    }
    Err("its files can't be opened now: try again".into())
}

/// What's installed is there for this start: opened, and in the menu. One that doesn't open is left out and said; the others are there.
pub fn use_all() -> R<Value> {
    let s = State::read()?;
    let run = run_dir();
    let menu = run.join("share/applications");
    std::fs::create_dir_all(run.join("at")).map_err(e2s)?;
    let mut left = Vec::new();
    for e in std::fs::read_dir(run.join("at")).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        let same = std::fs::read_to_string(run.join(format!("{id}.version"))).ok().as_ref() == s.now.get(&id);
        if !same && mounted(&e.path()) {
            let p = std::ffi::CString::new(e.path().as_os_str().as_encoded_bytes()).map_err(e2s)?;
            // (one that's open goes on with what it has until it ends)
            unsafe { libc::umount2(p.as_ptr(), libc::MNT_DETACH) };
        }
        if !s.now.contains_key(&id) {
            let _ = std::fs::remove_dir(e.path());
            let _ = std::fs::remove_file(run.join(format!("{id}.version")));
            let _ = std::fs::remove_file(run.join(format!("{id}.json")));
        }
    }
    let new = run.join("share/applications.new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(e2s)?;
    for (id, v) in &s.now {
        let r = (|| -> R<()> {
            let o = package::open(&file(id, v))?;
            if !mounted(&at(id)) {
                open_files(&file(id, v), o.files_at, &at(id))?;
            }
            std::fs::write(run.join(format!("{id}.version")), v).map_err(e2s)?;
            std::fs::write(run.join(format!("{id}.json")), o.manifest.to_string()).map_err(e2s)?;
            for (name, text) in o.manifest["menu"].as_object().into_iter().flatten() {
                if !name.contains('/') && name.ends_with(".desktop") {
                    std::fs::write(new.join(format!("{id}.{name}")), entry(id, text.as_str().unwrap_or(""))).map_err(e2s)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            left.push(json!({"id": id, "why": e}));
        }
    }
    let _ = std::fs::remove_dir_all(&menu);
    std::fs::rename(&new, &menu).map_err(e2s)?;
    Ok(json!({"used": s.now, "left_off": left, "can_go_back": s.before.is_some_and(|b| b != s.now)}))
}

/// Its menu entry, as its maker wrote it, but started in its own view.
pub fn entry(id: &str, text: &str) -> String {
    let icon = |name: &str| -> Option<String> {
        let base = at(id);
        let base = [base.join("usr/share"), base.join("share")].into_iter().find(|p| p.exists())?;
        ["icons/hicolor/scalable/apps", "icons/hicolor/512x512/apps", "icons/hicolor/256x256/apps", "icons/hicolor/128x128/apps", "icons/hicolor/64x64/apps", "icons/hicolor/48x48/apps", "pixmaps"]
            .iter()
            .flat_map(|d| ["svg", "png"].map(|e| base.join(d).join(format!("{name}.{e}"))))
            .find(|p| p.exists())
            .map(|p| p.display().to_string())
    };
    text.lines()
        .filter(|l| !l.starts_with("TryExec=") && !l.starts_with("DBusActivatable="))
        .map(|l| match l.split_once('=') {
            Some(("Exec", c)) => format!("Exec=hearth-convert run {id} -- {c}\n"),
            Some(("Icon", n)) => format!("Icon={}\n", icon(n).unwrap_or(n.into())),
            _ => format!("{l}\n"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_entry_starts_in_its_own_view() {
        let t = entry("converted.deb.x", "[Desktop Entry]\nName=X\nTryExec=/usr/bin/x\nExec=/usr/bin/x --new %F\nIcon=x\n");
        assert_eq!(t, "[Desktop Entry]\nName=X\nExec=hearth-convert run converted.deb.x -- /usr/bin/x --new %F\nIcon=x\n");
    }
}
