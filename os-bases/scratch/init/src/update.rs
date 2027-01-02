//! Updating the system from the Hearth Store: what hearth-update does (its commands: src/bin/hearth-update.rs).
//!
//! The Store's list (catalog.json, signed with the owner's key) gets a "layers" block next to its apps:
//!
//! ```json
//! "layers": [{"id": "mesa", "name": "Graphics drivers (Mesa)", "version": "25.3.3", "os": "scratch",
//!             "url": "https://...", "sha256": "...", "size": 123, "notes": ["..."], "needs": {"glibc": "2.39"}}]
//! ```
//!
//! and, for a whole new system (rare: everything else is smaller), a "systems" block, with its files in pieces because a
//! release's files can't be over 2 GB:
//!
//! ```json
//! "systems": [{"name": "Brackhorn", "version": "...", "os": "scratch", "notes": ["..."], "files": {
//!     "system.sqfs": {"size": 123, "sha256": "...", "pieces": [{"url": "https://...", "size": 100, "sha256": "..."}]},
//!     "linux.efi": {...}, "ucode.img": {...}}}]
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

use serde_json::{json, Value};

use crate::fetch;
use crate::layers::{self, Layer, Set};
use crate::loader;
use crate::slots::{self, State};

pub const ESP: &str = "/boot/efi/hearth";
pub const KEY: &str = "/usr/share/hearth/store/catalog-key.pub";
/// Which Brackhorn the system is: a list's "os" has to fit it.
pub const OS: &str = "/usr/share/nimbus/version";

type R<T> = Result<T, String>;

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Progress for whoever started it (the Store shows it): the same lines the installer uses.
pub fn stage(name: &str, pct: f64, text: &str) {
    // (each step as it begins; how far one is isn't a line)
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != name {
        *last = name.to_string();
        hearth_log::say("steps", hearth_log::Level::Info, &format!("{name}: {text}"));
    }
    drop(last);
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

/// A piece of a file, or a whole one.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub name: &'static str,
    pub size: u64,
    pub sha256: String,
    pub pieces: Vec<Piece>,
}

/// A whole new system the Store offers.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    pub name: String,
    pub version: String,
    pub notes: Vec<String>,
    /// SYSTEM_FILES' (the last one may be missing).
    pub files: Vec<Whole>,
}

pub const SYSTEM_FILES: [&str; 3] = ["system.sqfs", "linux.efi", "ucode.img"];
/// What a whole system is called among the parts ("hearth-update install system").
pub const SYSTEM_ID: &str = "system";
/// The part that is the start program itself (loader.rs).
pub const LOADER_ID: &str = "hearth-boot";

impl System {
    pub fn from_json(v: &Value) -> Option<System> {
        let mut files = Vec::new();
        for name in SYSTEM_FILES {
            let f = &v["files"][name];
            if f.is_null() && name == "ucode.img" {
                continue;
            }
            files.push(Self::whole(f, name)?);
        }
        let version = v["version"].as_str().filter(|x| layers::safe(x))?.to_string();
        Some(System { name: v["name"].as_str().unwrap_or("Brackhorn").into(), version, notes: strings(&v["notes"]), files })
    }

    /// One file, in its pieces.
    pub fn whole(f: &Value, name: &'static str) -> Option<Whole> {
        let sum = |v: &Value| Some((v["size"].as_u64().filter(|n| *n > 0)?, v["sha256"].as_str().map(str::to_lowercase).filter(|s| s.len() == 64)?));
        let (size, sha256) = sum(f)?;
        let pieces: Vec<Piece> = f["pieces"].as_array()?.iter().map(|p| sum(p).and_then(|(size, sha256)| Some(Piece { url: p["url"].as_str()?.into(), size, sha256 }))).collect::<Option<_>>()?;
        // the pieces are the file, no more and no less
        (pieces.iter().try_fold(0u64, |n, p| n.checked_add(p.size)) == Some(size)).then_some(())?;
        Some(Whole { name, size, sha256, pieces })
    }

    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect()
}

/// The signed list, once its signature is right.
pub fn read_list(text: &[u8], sig: &str, key: &[u8; 32]) -> R<Value> {
    if !signed(key, text, sig) {
        return Err("the list of updates isn't signed by Hearth, so nothing in it is used".into());
    }
    serde_json::from_slice(text).map_err(|e| format!("the list of updates can't be read: {e}"))
}

/// The newest whole system in the list that's for this Brackhorn.
pub fn newest_system(list: &Value, os: &str) -> Option<System> {
    let all = list["systems"].as_array().into_iter().flatten().filter(|s| fits(&s["os"], os)).filter_map(System::from_json);
    all.reduce(|a, b| if layers::newer(&b.version, &a.version) { b } else { a })
}

/// The system parts in the list that are for this Brackhorn.
pub fn offers(v: &Value, os: &str) -> Vec<Offer> {
    v["layers"]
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
                notes: strings(&l["notes"]),
                needs: l["needs"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default(),
            })
        })
        .collect()
}

/// Everything that has to come along: what each one needs that isn't here in a new enough version yet.
pub fn with_needs(want: &[String], offers: &[Offer], have: &BTreeMap<String, String>) -> R<Vec<Offer>> {
    let mut out: Vec<Offer> = Vec::new();
    let mut todo: Vec<String> = want.to_vec();
    while let Some(id) = todo.pop() {
        if out.iter().any(|o| o.layer.id == id) {
            continue;
        }
        let o = offers.iter().find(|o| o.layer.id == id).ok_or_else(|| format!("the Hearth Store has no \"{id}\" for this Brackhorn"))?;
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

/// Which whole system is in a slot: its version is kept beside its kernel (`\hearth\a\version`), not in the system itself, so the
/// owner can give it its number after it's built and tried.
pub fn system_version(esp: &Path, slot: &str) -> Option<String> {
    std::fs::read_to_string(esp.join(slot).join("version")).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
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
                            if to == "linux.efi" { put_kernel(&root.join(from), &dir)? } else { copy_checked(&root.join(from), &dir.join(to))? };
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
            // (a download that was cut off stays, to go on with: hearth-update takes it away when it's for something else)
            if !n.starts_with(".get-") && !sets.iter().any(|s| s.layers.iter().any(|l| l.file == n)) {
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
        if let Some(x) = system_version(&self.esp, &set.slot) {
            v.insert(SYSTEM_ID.into(), x);
        }
        // the start program's own (one waiting for its try counts: it isn't offered again)
        let l = loader::read(&self.esp);
        let used = l.trying.as_deref().unwrap_or(&l.good);
        match loader::version(&self.esp, used) {
            Some(x) => v.insert(LOADER_ID.into(), x),
            None if used != "a" => v.remove(LOADER_ID),
            None => None,
        };
        v
    }
}

pub fn write_file(to: &Path, data: &[u8]) -> R<()> {
    let mut f = std::fs::File::create(to).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(|e| format!("can't write {}: {e}", to.display()))
}

/// Copies a file and reads the copy back from the disk. It's really there when this returns: on the start-up partition (FAT) a file that was
/// just moved to its name has no size on the drive until its own entry is written, and a power cut then leaves it empty. **In the moment
/// between, the name may stand for nothing**: never use this on the only good copy of something a PC starts from (`replace_starter`).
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
    std::fs::rename(&tmp, to).map_err(|e| format!("can't put {} in place: {e}", to.display()))?;
    settled(to).map_err(|e| format!("can't put {} in place: {e}", to.display()))
}

/// Puts a kernel in a system's or an update's folder, with its size and sum beside it: hearth-boot looks at them before it starts it. Only for
/// one nothing is to start until this is done.
pub fn put_kernel(from: &Path, dir: &Path) -> R<()> {
    let sum = dir.join("linux.sum");
    match std::fs::remove_file(&sum) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("can't change {}: {e}", sum.display())),
        _ => {}
    }
    copy_checked(from, &dir.join("linux.efi"))?;
    let k = std::fs::read(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    write_file(&sum, hearth_bootstate::loader_sum(&k).as_bytes())
}

/// A file under its new name, the folder it's in, and everything before them are on the drive itself.
fn settled(f: &Path) -> std::io::Result<()> {
    let h = std::fs::File::open(f)?;
    h.sync_all()?;
    if unsafe { libc::syncfs(h.as_raw_fd()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    std::fs::File::open(f.parent().unwrap_or(Path::new("/")))?.sync_all()
}

/// The program a PC starts from is on the start-up partition twice (where Hearth's entry in the firmware's list points, and where firmware
/// looks by itself). Each is only written when it isn't right already, and never both at once: one of them is whole at every moment.
pub fn replace_starter(from: &Path, places: [&Path; 2]) -> R<()> {
    let want = std::fs::read(from).map_err(|e| format!("can't read {}: {e}", from.display()))?;
    let right = |p: &Path| std::fs::read(p).is_ok_and(|b| b == want);
    // (one that's missing or spoiled first: the other may be the only one that works)
    let mut order = places;
    let starts = |p: &Path| std::fs::read(p).is_ok_and(|b| b.starts_with(b"MZ"));
    if starts(order[0]) && !starts(order[1]) {
        order.swap(0, 1);
    }
    for p in order.into_iter().filter(|p| !right(p)) {
        std::fs::create_dir_all(p.parent().unwrap_or(p)).map_err(e2s)?;
        copy_checked(from, p)?;
    }
    Ok(())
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
pub fn get(system: &Path, o: &Offer, from: &From, at: impl FnMut(u64)) -> R<()> {
    let dir = system.join("layers");
    std::fs::create_dir_all(&dir).map_err(e2s)?;
    if layers::check(system, &o.layer, true).is_ok() {
        return Ok(());
    }
    let to = dir.join(&o.layer.file);
    let tmp = dir.join(format!(".get-{}", o.layer.file));
    let there = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    room(&dir, o.layer.size.saturating_sub(there), &o.layer.name)?;
    match from {
        From::Folder(d) => {
            let name = o.url.rsplit('/').next().unwrap_or("");
            if !layers::safe(name) {
                return Err(format!("{}: its file has no usable name", o.layer.name));
            }
            std::fs::copy(d.join(name), &tmp).map_err(|e| format!("can't read {name}: {e}"))?;
        }
        From::Web => fetch::get(&o.url, &tmp, o.layer.size, at).map_err(|e| format!("{} couldn't be downloaded: {e}", o.layer.name))?,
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

/// Whether `need` more bytes fit, with some left over for everything else that's running.
fn room(dir: &Path, need: u64, name: &str) -> R<()> {
    room_with(dir, need, name, crate::layout::free_bytes(&dir.to_string_lossy()), Path::new(RESERVE))
}

/// 2 GB set aside so that a full drive still starts (hearth-diskguard). An update that only fits with them gets them: it's set aside again by
/// itself at a start with plenty of room. Given up only when that's enough, so a drive that's too full anyway keeps them.
const RESERVE: &str = "/var/lib/hearth/space-reserve";

fn room_with(dir: &Path, need: u64, name: &str, free: Option<u64>, reserve: &Path) -> R<()> {
    use std::os::unix::fs::MetadataExt;
    const SPARE: u64 = 64 << 20;
    if let (Some(f), Ok(r), Ok(d)) = (free, std::fs::metadata(reserve), std::fs::metadata(dir)) {
        if f < need + SPARE && r.dev() == d.dev() && f + r.blocks() * 512 >= need + SPARE && std::fs::remove_file(reserve).is_ok() {
            println!("[hearth-update] the {} MB kept for a full drive make room for {name}", (r.blocks() * 512) >> 20);
            return Ok(());
        }
    }
    match free {
        Some(free) if free < need + SPARE => Err(format!("there isn't room for {name}: {} MB are needed and {} MB are free. Make room and try again; nothing was changed", (need + SPARE) >> 20, free >> 20)),
        _ => Ok(()),
    }
}

/// A file in pieces, into `dir` under its own name, checked. Each piece is checked before it goes on, so what's there is always
/// some whole pieces from the beginning; `at` hears how many bytes of it are there.
pub fn get_whole(dir: &Path, w: &Whole, from: &From, at: &mut dyn FnMut(u64)) -> R<()> {
    let to = dir.join(w.name);
    let mut f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&to).map_err(e2s)?;
    let len = f.metadata().map_err(e2s)?.len();
    let (mut done, mut i) = (0, 0);
    while i < w.pieces.len() && done + w.pieces[i].size <= len {
        done += w.pieces[i].size;
        i += 1;
    }
    f.set_len(done).map_err(e2s)?;
    let biggest = w.pieces[i..].iter().map(|p| p.size).max().unwrap_or(0);
    room(dir, w.size - done + biggest, "the new system")?;
    for p in &w.pieces[i..] {
        // (its own name, so what's left of another piece is never gone on with)
        let tmp = dir.join(format!("{}.{}.piece", w.name, &p.sha256[..12]));
        at(done);
        match from {
            From::Folder(d) => {
                let name = p.url.rsplit('/').next().unwrap_or("");
                if !layers::safe(name) {
                    return Err("a file of the new system has no usable name".into());
                }
                std::fs::copy(d.join(name), &tmp).map_err(|e| format!("can't read {name}: {e}"))?;
            }
            From::Web => fetch::get(&p.url, &tmp, p.size, |n| at(done + n)).map_err(|e| format!("the new system couldn't be downloaded: {e}"))?,
        }
        if std::fs::metadata(&tmp).map_err(e2s)?.len() != p.size || layers::sha256_of(&tmp).map_err(e2s)? != p.sha256 {
            let _ = std::fs::remove_file(&tmp);
            return Err("the download of the new system doesn't match the Store's list, so nothing changed".into());
        }
        f.seek(SeekFrom::Start(done)).map_err(e2s)?;
        std::io::copy(&mut std::fs::File::open(&tmp).map_err(e2s)?, &mut f).and_then(|_| f.sync_all()).map_err(|e| format!("can't write the new system: {e}"))?;
        let _ = std::fs::remove_file(&tmp);
        done += p.size;
    }
    at(done);
    if layers::sha256_of(&to).map_err(e2s)? != w.sha256 {
        let _ = std::fs::remove_file(&to);
        return Err("the download of the new system doesn't match the Store's list, so nothing changed".into());
    }
    Ok(())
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
    fn what_is_kept_for_a_full_drive_makes_room_for_an_update_when_thats_enough() {
        let d = std::env::temp_dir().join(format!("hearth-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let kept = d.join("space-reserve");
        let set_aside = || std::fs::write(&kept, vec![1u8; 4 << 20]).unwrap();
        let mb = |n: u64| Some(n << 20);
        set_aside();
        // plenty: it stays
        assert!(room_with(&d, 100 << 20, "x", mb(1000), &kept).is_ok() && kept.exists());
        // too little even with it: said, and it stays
        let e = room_with(&d, 100 << 20, "x", mb(100), &kept).unwrap_err();
        assert!(e.contains("there isn't room for x") && kept.exists(), "{e}");
        // enough with it (100 MB and the 64 for everything else, 161 free)
        assert!(room_with(&d, 100 << 20, "x", mb(161), &kept).is_ok());
        assert!(!kept.exists());
        assert!(room_with(&d, 100 << 20, "x", mb(161), &kept).is_err(), "nothing kept, no room");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_start_program_is_put_right_one_place_at_a_time() {
        let d = std::env::temp_dir().join(format!("hearth-starter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("x")).unwrap();
        let (from, a, b) = (d.join("from"), d.join("x/a"), d.join("y/b"));
        std::fs::write(&from, b"MZ new").unwrap();
        std::fs::write(&a, b"MZ old").unwrap();
        replace_starter(&from, [&a, &b]).unwrap();
        assert!([&a, &b].iter().all(|p| std::fs::read(p).unwrap() == b"MZ new"));
        // right already: not written to again
        let ro = std::fs::metadata(&a).unwrap().modified().unwrap();
        replace_starter(&from, [&a, &b]).unwrap();
        assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), ro);
        std::fs::remove_dir_all(&d).unwrap();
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
        let o = offers(&read_list(text.as_bytes(), &sig, &key).unwrap(), "scratch");
        assert_eq!(o.len(), 1, "a bad name, and one for another Brackhorn, are left out");
        assert!(read_list(text.replace("m.sqfs", "n.sqfs").as_bytes(), &sig, &key).is_err());
        assert!(read_list(text.as_bytes(), "", &key).is_err());
        assert_eq!(read_key(&format!("# the key\n{}\n", layers::hex(&key))), Some(key));
    }

    #[test]
    fn a_whole_system_is_the_newest_one_whose_pieces_fit() {
        let f = |n: u64| json!({"size": n, "sha256": "a".repeat(64), "pieces": [{"url": "https://x/1", "size": n - 1, "sha256": "b".repeat(64)}, {"url": "https://x/2", "size": 1, "sha256": "c".repeat(64)}]});
        let one = |v: &str, os: &str| json!({"version": v, "os": os, "files": {"system.sqfs": f(50), "linux.efi": f(5)}});
        let mut l = json!({"systems": [one("1.9", "scratch"), one("1.10", "scratch"), one("2", "1.18")]});
        let s = newest_system(&l, "scratch").unwrap();
        assert_eq!((s.version.as_str(), s.size(), s.files.len()), ("1.10", 55, 2));
        l["systems"][1]["files"]["system.sqfs"]["size"] = 51.into();
        assert_eq!(newest_system(&l, "scratch").unwrap().version, "1.9", "pieces that aren't the file");
        l["systems"][0]["version"] = "../1".into();
        assert_eq!(newest_system(&l, "scratch"), None);
        assert_eq!(newest_system(&json!({"layers": []}), "scratch"), None, "the list as it is today");
    }

    #[test]
    fn a_download_in_pieces_goes_on_after_a_power_cut() {
        let d = std::env::temp_dir().join(format!("hearth-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let store = d.join("store");
        std::fs::create_dir_all(&store).unwrap();
        let body: Vec<u8> = (0..10_000u32).map(|n| (n % 251) as u8).collect();
        let sum = |b: &[u8]| {
            std::fs::write(d.join("t"), b).unwrap();
            layers::sha256_of(&d.join("t")).unwrap()
        };
        let mut pieces = Vec::new();
        for (i, c) in body.chunks(4000).enumerate() {
            std::fs::write(store.join(format!("p{i}")), c).unwrap();
            pieces.push(Piece { url: format!("https://x/p{i}"), size: c.len() as u64, sha256: sum(c) });
        }
        let w = Whole { name: "system.sqfs", size: 10_000, sha256: sum(&body), pieces };
        let to = d.join("got");
        std::fs::create_dir_all(&to).unwrap();
        // the first piece and a bit of the second were there when the power went; the bit is taken off and got again
        std::fs::write(to.join("system.sqfs"), &body[..4100]).unwrap();
        get_whole(&to, &w, &From::Folder(store.clone()), &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(to.join("system.sqfs")).unwrap(), body);
        // there already: nothing is read again
        std::fs::remove_file(store.join("p0")).unwrap();
        get_whole(&to, &w, &From::Folder(store.clone()), &mut |_| {}).unwrap();
        // a spoiled beginning is found at the end, and nothing of it stays
        let mut bad = body[..4000].to_vec();
        bad[7] ^= 1;
        std::fs::write(to.join("system.sqfs"), &bad).unwrap();
        std::fs::remove_file(store.join("p2")).unwrap();
        assert!(get_whole(&to, &w, &From::Folder(store.clone()), &mut |_| {}).is_err());
        std::fs::write(store.join("p2"), &body[8000..]).unwrap();
        assert!(get_whole(&to, &w, &From::Folder(store.clone()), &mut |_| {}).unwrap_err().contains("doesn't match"));
        assert!(!to.join("system.sqfs").exists());
        std::fs::remove_dir_all(&d).unwrap();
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
