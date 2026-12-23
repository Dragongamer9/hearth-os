//! Updating the system from the Hearth Store: what hearth-update does (its commands: src/bin/hearth-update.rs).
//!
//! The Store's list (catalog.json, signed with the owner's key) gets a "layers" block next to its apps:
//!
//! ```json
//! "layers": [{"id": "mesa", "name": "Graphics drivers (Mesa)", "version": "25.3.3", "os": "scratch",
//!             "url": "https://...", "sha256": "...", "size": 123, "notes": ["..."], "needs": {"glibc": "2.39"}}]
//! ```
//!
//! Getting one: the list's signature is checked here with the key in this Hearth, never by whoever asked; the file is
//! downloaded next to its place, checked (size, SHA-256, that it is a squashfs), and moved in; a new set is written
//! with it; and as the very last step the start-up state asks for that set to be tried once. Cut off at any moment
//! before that last step, nothing has changed for the next start.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::layers::{self, Layer, Set};
use crate::slots::{self, State};

pub const ESP: &str = "/boot/efi/hearth";
pub const KEY: &str = "/usr/share/hearth/store/catalog-key.pub";
/// Which Hearth OS the system is: a list's "os" has to fit it.
pub const OS: &str = "/usr/share/nimbus/version";

type R<T> = Result<T, String>;

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Progress for whoever started it (the Store shows it): the same lines the installer uses.
pub fn stage(name: &str, pct: f64, text: &str) {
    println!("stage: {}", json!({"stage": name, "pct": (pct * 10.0).round() / 10.0, "text": text}));
    let _ = std::io::stdout().flush();
}

/// One at a time.
pub fn lock() -> R<std::fs::File> {
    std::fs::create_dir_all("/run/hearth").map_err(e2s)?;
    let f = std::fs::File::create("/run/hearth/update.lock").map_err(e2s)?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("another update is being put in: wait for it to finish".into());
    }
    Ok(f)
}

// ------------------------------------------------------------------ the list

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn read_key(text: &str) -> Option<[u8; 32]> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    unhex(line)?.try_into().ok()
}

/// Whether `sig` (hex) is the key's signature of exactly this text (the Store app's rule, catalog.rs).
pub fn signed(key: &[u8; 32], text: &[u8], sig: &str) -> bool {
    use ed25519_dalek::{Signature, VerifyingKey};
    let Some(sig) = unhex(sig).and_then(|s| <[u8; 64]>::try_from(s).ok()) else { return false };
    VerifyingKey::from_bytes(key).is_ok_and(|k| k.verify_strict(text, &Signature::from_bytes(&sig)).is_ok())
}

/// A system part the Store offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub layer: Layer,
    pub url: String,
    pub notes: Vec<String>,
    pub needs: BTreeMap<String, String>,
}

/// "1.18" fits 1.18 and 1.18.2 (hearth-part's rule).
pub fn fits(made_for: &Value, here: &str) -> bool {
    let one = |m: &str| m.split(',').map(str::trim).any(|m| !m.is_empty() && (here == m || here.starts_with(&format!("{m}."))));
    match made_for {
        Value::String(s) => one(s),
        Value::Array(a) => a.iter().filter_map(Value::as_str).any(one),
        _ => false,
    }
}

/// The system parts in a signed list that are for this Hearth OS.
pub fn offers(text: &[u8], sig: &str, key: &[u8; 32], os: &str) -> R<Vec<Offer>> {
    if !signed(key, text, sig) {
        return Err("the list of updates isn't signed by Hearth, so nothing in it is used".into());
    }
    let v: Value = serde_json::from_slice(text).map_err(|e| format!("the list of updates can't be read: {e}"))?;
    Ok(v["layers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| fits(&l["os"], os))
        .filter_map(|l| {
            let mut layer = Layer::from_json(l)?;
            layer.file = format!("{}-{}.sqfs", layer.id, layer.version);
            Some(Offer {
                layer,
                url: l["url"].as_str().unwrap_or("").to_string(),
                notes: l["notes"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect(),
                needs: l["needs"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default(),
            })
        })
        .collect())
}

/// Everything that has to come along: what each one needs that isn't here in a new enough version yet.
pub fn with_needs(want: &[String], offers: &[Offer], have: &BTreeMap<String, String>) -> R<Vec<Offer>> {
    let mut out: Vec<Offer> = Vec::new();
    let mut todo: Vec<String> = want.to_vec();
    while let Some(id) = todo.pop() {
        if out.iter().any(|o| o.layer.id == id) {
            continue;
        }
        let o = offers.iter().find(|o| o.layer.id == id).ok_or_else(|| format!("the Hearth Store has no \"{id}\" for this Hearth OS"))?;
        for (n, v) in &o.needs {
            let enough = |x: &str| !layers::newer(v, x);
            if have.get(n).is_some_and(|x| enough(x)) {
                continue;
            }
            let there = offers.iter().find(|p| p.layer.id == *n).is_some_and(|p| enough(&p.layer.version));
            if !there {
                return Err(format!("{} {} needs {n} {v} or newer, which isn't in the Store yet", o.layer.name, o.layer.version));
            }
            todo.push(n.clone());
        }
        out.push(o.clone());
    }
    out.reverse();
    Ok(out)
}

// ------------------------------------------------------------------ this Hearth

pub struct Here {
    pub system: PathBuf,
    pub esp: PathBuf,
    /// The entry that's running, and the slot under it.
    pub entry: String,
    pub slot: String,
    pub state: State,
}

pub fn here() -> R<Here> {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let entry = slots::running(&cmdline).ok_or("this Hearth didn't start from a slot (no hearth.slot): nothing to update")?;
    let slot = cmdline.split_whitespace().find_map(|w| w.strip_prefix("hearth.slot=")).ok_or("the running slot isn't known")?.to_string();
    let esp = PathBuf::from(ESP);
    let state = slots::read(&esp).ok_or("the slot state on the EFI partition can't be read: nothing was changed")?;
    Ok(Here { system: layers::SYSTEM.into(), esp, entry, slot, state })
}

impl Here {
    /// What the next change starts from: an update that's waiting for its restart, else what's running.
    pub fn newest(&self) -> Set {
        let e = self.state.trying.as_ref().filter(|_| self.state.tries > 0).unwrap_or(&self.entry);
        self.set(e)
    }

    pub fn set(&self, entry: &str) -> Set {
        if entry.len() == 1 {
            return Set { entry: entry.into(), slot: entry.into(), title: String::new(), made: 0, layers: Vec::new() };
        }
        Set::read(&self.system, entry).unwrap_or(Set { entry: entry.into(), slot: self.slot.clone(), title: String::new(), made: 0, layers: Vec::new() })
    }

    /// A name no set or start-up entry has yet.
    fn next_name(&self) -> String {
        let mut top = 0;
        for d in [self.system.join("sets"), self.esp.clone()] {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let n = e.file_name().to_string_lossy().trim_end_matches(".json").to_string();
                if slots::is_entry(&n) && n.len() > 1 {
                    top = top.max(n[1..].parse::<u64>().unwrap_or(0));
                }
            }
        }
        for n in [Some(&self.state.good), self.state.before.as_ref(), self.state.trying.as_ref(), self.state.failed.as_ref()].into_iter().flatten() {
            top = top.max(n[1..].parse::<u64>().unwrap_or(0));
        }
        format!("g{}", top + 1)
    }

    /// Writes a set and its start-up entry, and asks for it to be tried at the next start. The state is last.
    pub fn use_next(&mut self, slot: &str, layers: Vec<Layer>, title: &str) -> R<String> {
        if layers.is_empty() {
            self.ask(slot)?;
            return Ok(slot.to_string());
        }
        let made = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let set = Set { entry: self.next_name(), slot: slot.into(), title: title.into(), made, layers };
        let dir = self.esp.join(&set.entry);
        std::fs::create_dir_all(&dir).map_err(e2s)?;
        // A kernel among them: it has to be where the boot loader can read it.
        for l in &set.layers {
            let f = self.system.join("layers").join(&l.file);
            if l.id == "kernel" || l.id == "microcode" {
                look_inside(&f, |root| {
                    for (from, to) in [("boot/linux.efi", "linux.efi"), ("boot/ucode.img", "ucode.img")] {
                        if root.join(from).exists() {
                            copy_checked(&root.join(from), &dir.join(to))?;
                        }
                    }
                    if l.id == "kernel" && !dir.join("linux.efi").exists() {
                        return Err("there's no kernel in the kernel's update".into());
                    }
                    Ok(())
                })?;
            }
        }
        let base = std::fs::read_to_string(self.esp.join(slot).join("cmdline")).map_err(|e| format!("slot {slot} has no command line: {e}"))?;
        write_file(&dir.join("title"), format!("{title}\n").as_bytes())?;
        write_file(&dir.join("cmdline"), format!("{} hearth.slot={slot}\n", base.trim()).as_bytes())?;
        set.write(&self.system).map_err(e2s)?;
        self.ask(&set.entry)?;
        Ok(set.entry)
    }

    /// One try at the next start.
    pub fn ask(&mut self, entry: &str) -> R<()> {
        // Everything the entry needs is on the disk before anything says to start it: a file put in place by a rename
        // (the kernel, on the EFI partition) isn't until it's flushed, and the power can go right after this.
        unsafe { libc::sync() };
        self.state.try_next(entry);
        slots::write(&self.esp, &self.state).map_err(e2s)?;
        let _ = std::fs::write("/run/hearth/restart-needed", format!("{entry}\n"));
        Ok(())
    }

    /// Nothing is tried at the next start (while something is being changed under it).
    pub fn ask_nothing(&mut self) -> R<()> {
        if self.state.trying.take().is_some() {
            self.state.tries = 0;
            slots::write(&self.esp, &self.state).map_err(e2s)?;
        }
        Ok(())
    }

    /// Takes away sets, start-up entries and files nothing can go back to any more. What's running, the main one, the
    /// one before it and one waiting to be tried always stay.
    pub fn clean(&self) {
        let mut keep = self.state.needed();
        keep.push(self.entry.clone());
        let gone = |n: &str| slots::is_entry(n) && n.len() > 1 && !keep.iter().any(|k| k == n);
        for e in std::fs::read_dir(&self.esp).into_iter().flatten().flatten() {
            if gone(&e.file_name().to_string_lossy()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        for e in std::fs::read_dir(self.system.join("sets")).into_iter().flatten().flatten() {
            if gone(e.file_name().to_string_lossy().trim_end_matches(".json")) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        // A set that can't be read might still need a file: then no file is taken away.
        let sets: Option<Vec<Set>> = keep.iter().filter(|k| k.len() > 1).map(|k| Set::read(&self.system, k).ok()).collect();
        let Some(sets) = sets else { return };
        for e in std::fs::read_dir(self.system.join("layers")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !sets.iter().any(|s| s.layers.iter().any(|l| l.file == n)) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// Each part's version, as it runs now: what the system came with, and the updates on top.
    pub fn versions(&self, set: &Set) -> BTreeMap<String, String> {
        let mut v = layers::built_in(Path::new("/"));
        for l in &set.layers {
            v.insert(l.id.clone(), l.version.clone());
        }
        v
    }
}

fn write_file(to: &Path, data: &[u8]) -> R<()> {
    let mut f = std::fs::File::create(to).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(|e| format!("can't write {}: {e}", to.display()))
}

/// Copies a file and reads the copy back from the disk.
pub fn copy_checked(from: &Path, to: &Path) -> R<()> {
    let data = std::fs::read(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    let need = data.len() as u64 + (1 << 20);
    if let Some(free) = to.parent().and_then(|p| crate::layout::free_bytes(&p.to_string_lossy())) {
        let old = std::fs::metadata(to).map(|m| m.len()).unwrap_or(0);
        if free + old < need {
            return Err(format!("the start-up partition is full ({} MB free, {} MB needed)", free >> 20, need >> 20));
        }
    }
    let tmp = to.with_extension("new");
    write_file(&tmp, &data)?;
    let f = std::fs::File::open(&tmp).map_err(e2s)?;
    unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    if std::fs::read(&tmp).map_err(e2s)? != data {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{} doesn't hold what was written (a bad disk?)", to.display()));
    }
    std::fs::rename(&tmp, to).map_err(|e| format!("can't put {} in place: {e}", to.display()))
}

/// Opens a squashfs for a moment.
pub fn look_inside<T>(file: &Path, f: impl FnOnce(&Path) -> R<T>) -> R<T> {
    let at = "/run/hearth/look";
    std::fs::create_dir_all(at).map_err(e2s)?;
    let (_dev, path) = layers::loop_device(file).map_err(|e| format!("can't open {}: {e}", file.display()))?;
    crate::early::mount(&path, at, "squashfs", libc::MS_RDONLY, "").map_err(|e| format!("can't open {}: {e}", file.display()))?;
    let r = f(Path::new(at));
    unsafe { libc::umount2(c"/run/hearth/look".as_ptr(), libc::MNT_DETACH) };
    r
}

// ------------------------------------------------------------------ getting

/// Where the list and the files come from.
pub enum From {
    /// The files are next to the list in a folder (a USB stick with updates on it). Checked just the same.
    Folder(PathBuf),
    Web,
}

/// Downloads (or copies) an offer's file into the layers folder, checked. Already there and right: nothing to do.
pub fn get(system: &Path, o: &Offer, from: &From) -> R<()> {
    let dir = system.join("layers");
    std::fs::create_dir_all(&dir).map_err(e2s)?;
    if layers::check(system, &o.layer, true).is_ok() {
        return Ok(());
    }
    let to = dir.join(&o.layer.file);
    let tmp = dir.join(format!(".get-{}", o.layer.file));
    if let Some(free) = crate::layout::free_bytes(&dir.to_string_lossy()) {
        if free < o.layer.size + (64 << 20) {
            return Err(format!("there isn't room for {} ({} MB needed, {} MB free)", o.layer.name, (o.layer.size >> 20) + 64, free >> 20));
        }
    }
    match from {
        From::Folder(d) => {
            let name = o.url.rsplit('/').next().unwrap_or("");
            if !layers::safe(name) {
                return Err(format!("{}: its file has no usable name", o.layer.name));
            }
            std::fs::copy(d.join(name), &tmp).map_err(|e| format!("can't read {name}: {e}"))?;
        }
        From::Web => {
            if !o.url.starts_with("https://") {
                return Err("only https downloads".into());
            }
            let s = Command::new("curl")
                .args(["-fsSL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "-C", "-", "--max-filesize", &(o.layer.size + 1).to_string(), "-o"])
                .arg(&tmp)
                .arg(&o.url)
                .status()
                .map_err(|e| format!("couldn't start the download: {e}"))?;
            if !s.success() {
                return Err(format!("{} couldn't be downloaded: check the internet connection and try again", o.layer.name));
            }
        }
    }
    let f = std::fs::File::open(&tmp).map_err(e2s)?;
    f.sync_all().map_err(e2s)?;
    if f.metadata().map_err(e2s)?.len() != o.layer.size || layers::sha256_of(&tmp).map_err(e2s)? != o.layer.sha256 {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("the download of {} doesn't match the Store's list, so nothing changed", o.layer.name));
    }
    std::fs::rename(&tmp, &to).map_err(e2s)?;
    std::fs::File::open(&dir).and_then(|d| d.sync_all()).map_err(e2s)?;
    layers::check(system, &o.layer, false).map(|_| ())
}

/// Puts new versions into a list of layers: in the place of the one they replace, else on top.
pub fn put(mut old: Vec<Layer>, new: &[Layer]) -> Vec<Layer> {
    for l in new {
        match old.iter_mut().find(|o| o.id == l.id) {
            Some(o) => *o = l.clone(),
            None => old.push(l.clone()),
        }
    }
    old
}

// ------------------------------------------------------------------ a whole new system

/// Copies the system image onto the slot's partition, then reads it back to be sure every byte is right.
pub fn write_system(image: &Path, dev: &str) -> R<u64> {
    let size = std::fs::metadata(image).map_err(|e| format!("can't read {}: {e}", image.display()))?.len();
    let name = dev.trim_start_matches("/dev/");
    let room = std::fs::read_to_string(format!("/sys/class/block/{name}/size")).ok().and_then(|s| s.trim().parse::<u64>().ok()).map(|s| s * 512).ok_or("can't tell how big the slot is")?;
    if size > room {
        return Err(format!("the new system is {} MB but the slot holds {} MB", size >> 20, room >> 20));
    }
    let mut src = std::fs::File::open(image).map_err(e2s)?;
    copy_onto(&mut src, size, dev, |_| {})?;
    Ok(size)
}

/// Writes `size` bytes onto a partition and reads them back from the disk. `at` hears how much is done (both halves).
pub fn copy_onto(src: &mut std::fs::File, size: u64, dev: &str, mut at: impl FnMut(u64)) -> R<()> {
    let mut dst = std::fs::OpenOptions::new().write(true).read(true).open(dev).map_err(|e| format!("can't open {dev}: {e}"))?;
    src.seek(SeekFrom::Start(0)).map_err(e2s)?;
    let mut buf = vec![0u8; 4 << 20];
    let mut done = 0;
    while done < size {
        let n = (size - done).min(buf.len() as u64) as usize;
        src.read_exact(&mut buf[..n]).map_err(e2s)?;
        dst.write_all(&buf[..n]).map_err(|e| format!("writing {dev}: {e}"))?;
        done += n as u64;
        at(done / 2);
    }
    dst.sync_all().map_err(|e| format!("writing {dev}: {e}"))?;
    unsafe { libc::posix_fadvise(dst.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    src.seek(SeekFrom::Start(0)).map_err(e2s)?;
    dst.seek(SeekFrom::Start(0)).map_err(e2s)?;
    let mut back = vec![0u8; buf.len()];
    let mut left = size;
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        src.read_exact(&mut buf[..n]).map_err(e2s)?;
        dst.read_exact(&mut back[..n]).map_err(e2s)?;
        if buf[..n] != back[..n] {
            return Err(format!("{dev} doesn't hold what was written (a bad disk?): nothing was changed for the next start"));
        }
        left -= n as u64;
        at(size / 2 + (size - left) / 2);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn offer(id: &str, v: &str, needs: &[(&str, &str)]) -> Offer {
        Offer {
            layer: Layer { id: id.into(), version: v.into(), file: format!("{id}-{v}.sqfs"), sha256: "a".repeat(64), size: 1, name: id.into() },
            url: "https://x/y".into(),
            notes: vec![],
            needs: needs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }

    #[test]
    fn only_a_list_signed_with_the_key_counts() {
        let sk = SigningKey::from_bytes(&[7; 32]);
        let key = sk.verifying_key().to_bytes();
        let text = json!({"serial": 1, "layers": [
            {"id": "mesa", "version": "2", "os": "scratch", "url": "https://x/m.sqfs", "sha256": "b".repeat(64), "size": 5},
            {"id": "../../etc", "version": "2", "os": "scratch", "url": "https://x/m.sqfs", "sha256": "b".repeat(64), "size": 5},
            {"id": "mantel", "version": "1.18.36", "os": "1.18", "url": "https://x/m.sqfs", "sha256": "b".repeat(64), "size": 5}]}).to_string();
        let sig = layers::hex(&sk.sign(text.as_bytes()).to_bytes());
        let o = offers(text.as_bytes(), &sig, &key, "scratch").unwrap();
        assert_eq!(o.len(), 1, "a bad name, and one for another Hearth OS, are left out");
        assert!(offers(text.replace("m.sqfs", "n.sqfs").as_bytes(), &sig, &key, "scratch").is_err());
        assert!(offers(text.as_bytes(), "", &key, "scratch").is_err());
        assert_eq!(read_key(&format!("# the key\n{}\n", layers::hex(&key))), Some(key));
    }

    #[test]
    fn what_an_update_needs_comes_along() {
        let all = [offer("mesa", "26", &[("glibc", "2.41")]), offer("glibc", "2.41", &[]), offer("kernel", "7", &[("glibc", "3")])];
        let have = BTreeMap::from([("glibc".to_string(), "2.39".to_string())]);
        let ids = |v: Vec<Offer>| v.into_iter().map(|o| o.layer.id).collect::<Vec<_>>();
        assert_eq!(ids(with_needs(&["mesa".into()], &all, &have).unwrap()), ["glibc", "mesa"]);
        let newer = BTreeMap::from([("glibc".to_string(), "2.41".to_string())]);
        assert_eq!(ids(with_needs(&["mesa".into()], &all, &newer).unwrap()), ["mesa"]);
        assert!(with_needs(&["kernel".into()], &all, &have).unwrap_err().contains("needs glibc 3"));
        assert!(with_needs(&["nothing".into()], &all, &have).is_err());
    }

    #[test]
    fn a_new_version_takes_the_old_ones_place() {
        let l = |id: &str, v: &str| offer(id, v, &[]).layer;
        let v = put(vec![l("kernel", "1"), l("mesa", "1")], &[l("kernel", "2"), l("mantel", "1")]);
        assert_eq!(v.iter().map(|l| format!("{}{}", l.id, l.version)).collect::<Vec<_>>(), ["kernel2", "mesa1", "mantel1"]);
    }

    #[test]
    fn cleaning_keeps_everything_a_start_could_need() {
        let d = std::env::temp_dir().join(format!("hearth-clean-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (system, esp) = (d.join("system"), d.join("esp"));
        std::fs::create_dir_all(system.join("layers")).unwrap();
        for (n, v) in [("g1", "1"), ("g2", "2"), ("g3", "3"), ("g4", "4")] {
            std::fs::create_dir_all(esp.join(n)).unwrap();
            std::fs::write(system.join(format!("layers/mesa-{v}.sqfs")), "x").unwrap();
            Set { entry: n.into(), slot: "a".into(), title: "".into(), made: 0, layers: vec![offer("mesa", v, &[]).layer] }.write(&system).unwrap();
        }
        std::fs::create_dir_all(esp.join("a")).unwrap();
        let mut state = State::new("g3");
        state.before = Some("g2".into());
        let mut h = Here { system: system.clone(), esp: esp.clone(), entry: "g3".into(), slot: "a".into(), state };
        assert_eq!(h.next_name(), "g5");
        h.clean();
        let left = |p: PathBuf| {
            let mut v: Vec<String> = std::fs::read_dir(p).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
            v.sort();
            v
        };
        assert_eq!(left(esp.clone()), ["a", "g2", "g3"]);
        assert_eq!(left(system.join("layers")), ["mesa-2.sqfs", "mesa-3.sqfs"]);
        // a needed set that can't be read: no file is taken away
        std::fs::write(system.join("sets/g2.json"), "{").unwrap();
        h.state.before = Some("g2".into());
        std::fs::write(system.join("layers/other-1.sqfs"), "x").unwrap();
        h.clean();
        assert!(system.join("layers/other-1.sqfs").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
