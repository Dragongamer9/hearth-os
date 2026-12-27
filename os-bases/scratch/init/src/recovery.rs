//! Hearth Recovery for this Hearth: a PC that doesn't start is put right from the USB stick. The commands, and what they answer, are the
//! Debian edition's (os/recovery/src/hearth-recovery), so its screen (os/recovery/src/ui) works with either.
//!
//! The stick has the whole system on it, so putting it back needs no internet. People's files are on a partition of their own
//! (HEARTH-DATA, or Hearth OS on Debian's for a PC that moved: home.rs); nothing here writes over it but a factory reset, after
//! the person held the button for it.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::early::mount;
use crate::gpt::{self, Gpt, Part};
use crate::home;
use crate::install::{self, e2s, R};
use crate::layers::Set;
use crate::update::{self, copy_onto, stage, write_file};
use crate::{accounts, btrfs, drives, held, keep, layout, slots};

const AT: &str = "/run/hearth/recovery";
const GIB: u64 = 1 << 30;
const LOGS_URL: &str = "https://hearth-counter.game305-cl.workers.dev/v1/logs";
/// At most this much is sent.
const MOST: usize = 600_000;

// ------------------------------------------------------------------ the Hearth on a drive

struct Sys {
    /// "nvme0n1"
    disk: String,
    table: Gpt,
    esp: Part,
    slots: [Part; 2],
    data: Part,
    /// What people's files are on, looked at before anything is opened.
    files: held::Says,
}

struct Mounted(PathBuf);

impl Drop for Mounted {
    fn drop(&mut self) {
        if let Ok(c) = std::ffi::CString::new(self.0.to_string_lossy().as_bytes()) {
            unsafe { libc::umount2(c.as_ptr(), 0) };
        }
    }
}

fn open(dev: &str, name: &str, kind: &str, write: bool, options: &str) -> R<Mounted> {
    let at = Path::new(AT).join(name);
    std::fs::create_dir_all(&at).map_err(e2s)?;
    let flags = libc::MS_NOSUID | libc::MS_NODEV | if write { 0 } else { libc::MS_RDONLY };
    let own = if write || kind == "vfat" { "" } else { keep::leave_alone(kind) };
    let o = [options, own].iter().filter(|o| !o.is_empty()).copied().collect::<Vec<_>>().join(",");
    let r = mount(dev, &at.to_string_lossy(), kind, flags, &o);
    // A damaged Btrfs, to read what can be read of it.
    let r = ["rescue=usebackuproot,rescue=nologreplay", "rescue=usebackuproot,rescue=all"].iter().filter(|_| kind == "btrfs" && !write).fold(r, |r, how| {
        r.or_else(|_| mount(dev, &at.to_string_lossy(), kind, flags, &[options, how].iter().filter(|o| !o.is_empty()).copied().collect::<Vec<_>>().join(",")))
    });
    r.map_err(|e| format!("{dev} can't be opened ({e})"))?;
    Ok(Mounted(at))
}

impl Sys {
    fn kind(&self) -> held::Kind {
        if self.files == held::Says::Is(held::Kind::Ext4) { held::Kind::Ext4 } else { held::Kind::Btrfs }
    }
    fn dev(&self, p: &Part) -> String {
        gpt::part_dev(&format!("/dev/{}", self.disk), p.number)
    }
    fn id(&self) -> String {
        self.dev(&self.data)
    }
    fn esp(&self, write: bool) -> R<Mounted> {
        open(&self.dev(&self.esp), "esp", "vfat", write, "umask=0077")
    }
    fn data(&self, write: bool) -> R<Mounted> {
        let dev = self.dev(&self.data);
        match self.files {
            held::Says::Unknown => Err(format!("{dev} doesn't say clearly what's on it, so nothing is tried on it")),
            _ if self.kind() == held::Kind::Btrfs => open(&dev, "data", "btrfs", write, if write { "compress=zstd:1" } else { "" }),
            _ => open(&dev, "data", "ext4", write, ""),
        }
    }
    /// People's folders: on its own partition, or where home.json says.
    fn homes(&self, data: &Path, write: bool) -> R<(PathBuf, Option<Mounted>)> {
        match home::read(&data.join("system/home.json")) {
            Ok(None) => Ok((data.join("home"), None)),
            Ok(Some(e)) => {
                let dev = home::find(&e.uuid).ok_or("the part of the drive people's files are on isn't there")?;
                let m = open(&dev, "home", "btrfs", write, &format!("subvol=/{}", e.folder))?;
                Ok((m.0.clone(), Some(m)))
            }
            Err(e) => Err(e),
        }
    }
}

fn systems() -> Vec<Sys> {
    let ours = slots::our_disk();
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|d| !install::not_a_drive(d)).collect();
    names.sort();
    names.into_iter().filter(|d| ours.as_ref() != Some(d)).filter_map(|disk| {
        let table = File::open(format!("/dev/{disk}")).ok().and_then(|f| Gpt::read(&f).ok())?;
        let parts = table.parts();
        let one = |n: &str| parts.iter().find(|p| p.name == n).cloned();
        let mut s = Sys { esp: one("HEARTH-ESP")?, slots: [one("HEARTH-SYSTEM-A")?, one("HEARTH-SYSTEM-B")?], data: one("HEARTH-DATA")?, disk, table, files: held::Says::Unknown };
        let esp = s.esp(false).ok();
        s.files = held::says(&s.dev(&s.data), &esp.as_ref().map(|m| m.0.join(held::NOTE)).unwrap_or_default());
        drop(esp);
        Some(s)
    }).collect()
}

fn system(id: &str) -> R<Sys> {
    systems().into_iter().find(|s| s.id() == id).ok_or("that Hearth OS isn't there any more: go back and look again".into())
}

/// Runs something that writes to that drive: unlocked for as long, with everything else keeping off it.
fn writing<T>(s: &Sys, f: impl FnOnce() -> R<T>) -> R<T> {
    let _ = std::fs::write(install::BUSY, &s.disk);
    let r = keep::Unlocked::new(&s.disk).map_err(|e| format!("that drive can't be unlocked ({e}). Nothing was changed")).and_then(|_open| {
        // hearth-drives looks every second: the time to notice
        std::thread::sleep(std::time::Duration::from_millis(1500));
        install::release(&format!("/dev/{}", s.disk))?;
        let r = f();
        unsafe { libc::sync() };
        for p in [&s.esp, &s.data] {
            install::flush(&s.dev(p));
        }
        r
    });
    let _ = std::fs::remove_file(install::BUSY);
    r
}

// ------------------------------------------------------------------ what's on it

/// "Dec 8, 2026" or "today at 6:12 pm", in this PC's time zone.
fn when(t: u64, clock: bool) -> String {
    let part = |t: u64| {
        let (mut tm, t): (libc::tm, _) = (unsafe { std::mem::zeroed() }, t as libc::time_t);
        unsafe { libc::localtime_r(&t, &mut tm) };
        tm
    };
    if t == 0 {
        return String::new();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (a, b) = (part(t), part(now));
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][a.tm_mon.clamp(0, 11) as usize];
    if !clock {
        return format!("{month} {}, {}", a.tm_mday, a.tm_year + 1900);
    }
    let time = format!("{}:{:02} {}", (a.tm_hour + 11) % 12 + 1, a.tm_min, if a.tm_hour < 12 { "am" } else { "pm" });
    if (a.tm_year, a.tm_yday) == (b.tm_year, b.tm_yday) { format!("today at {time}") } else { format!("{month} {} at {time}", a.tm_mday) }
}

fn changed(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// What can be started on a drive, the main one first: (its entry, what's known of it).
fn versions(esp: Option<&Path>, data: Option<&Path>) -> Vec<(String, Value)> {
    let dir = esp.map(|e| e.join("hearth"));
    let state = dir.as_deref().and_then(slots::read);
    let mut names: Vec<String> = state.iter().flat_map(|s| [Some(s.good.clone()), s.before.clone()]).flatten().collect();
    if let Some(d) = &dir {
        names.extend(["a", "b"].into_iter().filter(|s| d.join(s).join("linux.efi").exists() && d.join(s).join("cmdline").exists()).map(str::to_string));
    }
    let mut out: Vec<(String, Value)> = Vec::new();
    for n in names {
        if out.iter().any(|o| o.0 == n) {
            continue;
        }
        let set = data.filter(|_| n.len() > 1).and_then(|d| Set::read(&d.join("system"), &n).ok());
        let slot = if n.len() == 1 { n.clone() } else { set.as_ref().map(|s| s.slot.clone()).unwrap_or_default() };
        let version = dir.as_deref().and_then(|d| update::system_version(d, &slot)).unwrap_or_default();
        let made = set.as_ref().map(|s| s.made).filter(|t| *t > 0).or_else(|| dir.as_ref().map(|d| changed(&d.join(&n).join("cmdline")))).unwrap_or(0);
        let title = match &set {
            Some(s) if !s.title.is_empty() => format!("with {}", s.title),
            Some(s) => format!("with {} updates from the Hearth Store", s.layers.len()),
            None if n.len() == 1 => "without updates from the Hearth Store".into(),
            None => "an update".into(),
        };
        out.push((n.clone(), json!({"index": out.len(), "hearthVersion": version, "osName": "Hearth OS", "osVersion": title, "title": title, "deployedText": when(made, false), "builtText": "", "checksum": n, "serial": 0, "edition": "scratch"})));
    }
    if out.is_empty() {
        // Its start-up files can't be read. It's still there to be put right.
        out.push((String::new(), json!({"index": 0, "hearthVersion": "", "osName": "Hearth OS", "osVersion": "", "title": "its start-up files can't be read", "deployedText": "", "builtText": "", "checksum": "", "serial": 0, "edition": "scratch"})));
    }
    out
}

fn people(data: &Path) -> Vec<accounts::Person> {
    accounts::people(&data.join("system/etc/upper"))
}

fn model(disk: &str) -> String {
    ["device/model", "device/name"].iter().map(|f| install::sys(disk, f)).find(|s| !s.is_empty()).unwrap_or("Drive".into())
}

fn summary(s: &Sys) -> Value {
    let (esp, data) = (s.esp(false), s.data(false));
    let (e, d) = (esp.as_ref().ok().map(|m| m.0.as_path()), data.as_ref().ok().map(|m| m.0.as_path()));
    let users: Vec<Value> = d.map(people).unwrap_or_default().iter().map(|p| json!({"name": p.name, "full": p.full, "home": p.home})).collect();
    let host = d.and_then(|d| std::fs::read_to_string(d.join("system/etc/upper/hostname")).ok()).unwrap_or_default();
    json!({"id": s.id(), "device": s.id(), "disk": format!("/dev/{}", s.disk), "model": model(&s.disk), "size": s.table.total * s.table.sector, "fstype": s.kind().name(), "edition": "scratch",
        "editionLabel": "Hearth OS", "offline": true, "users": users, "deployments": versions(e, d).into_iter().map(|v| v.1).collect::<Vec<_>>(), "hostname": host.trim()})
}

pub fn scan() -> Value {
    json!({"systems": systems().iter().map(summary).collect::<Vec<_>>()})
}

// ------------------------------------------------------------------ what's wrong with it

/// One of its last starts, from the logs it kept (crash.rs): 0 is the newest.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub at: u64,
    pub entry: String,
    /// It got to the screen.
    pub up: bool,
}

fn starts(data: &Path) -> Vec<Start> {
    (0..5).map(|n| data.join(format!("system/log/{n}"))).filter(|d| d.join("entry").exists()).map(|d| Start { at: changed(&d.join("entry")), entry: std::fs::read_to_string(d.join("entry")).unwrap_or_default().trim().into(), up: d.join("up").exists() }).collect()
}

/// What was found, to be put into words.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub model: String,
    pub versions: Vec<(String, String)>,
    pub starts: Vec<Start>,
    pub free: Option<u64>,
    /// The start-up files, the state, or a system that can't be read; and the partition with people's files.
    pub broken: Vec<String>,
    pub files: Option<String>,
    pub fell_back: bool,
    pub trial: Vec<String>,
    pub people: Vec<String>,
}

fn gb(n: u64) -> String {
    if n >= 10_000_000_000 { format!("{} GB", (n + 500_000_000) / 1_000_000_000) } else { format!("{:.1} GB", n as f64 / 1e9) }
}

/// The checks and the likeliest fix, as the recovery screen shows them.
pub fn in_words(f: &Found) -> Value {
    let name = |i: usize| f.versions.get(i).map(|v| if v.1.is_empty() { "Hearth OS".to_string() } else { format!("Hearth OS {}", v.1) }).unwrap_or("Hearth OS".into());
    let check = |id: &str, state: &str, title: String, detail: String| json!({"id": id, "state": state, "title": title, "detail": detail});
    let mut checks = vec![check("drive", "unknown", "The drive".into(), format!("{} · It couldn't be asked how it's doing", f.model))];
    let failing = f.starts.iter().take_while(|s| !s.up).count();
    let main = f.versions.first().map(|v| v.0.as_str()).unwrap_or_default();
    match &f.files {
        Some(e) => checks.push(check("files", "bad", "Your files' partition can't be opened".into(), format!("{e}. Reinstalling, keeping your files, checks and repairs it"))),
        None if !f.people.is_empty() => checks.push(check("files", "ok", "Your files are there".into(), format!("{} · this check only looked at them", f.people.join(", ")))),
        None => {}
    }
    let low = f.free.filter(|n| *n < 2 * GIB);
    match f.free {
        Some(n) if low.is_some() => checks.push(check("space", "bad", "The drive is almost full".into(), format!("Only {} free: Hearth OS needs about 2 GB to start properly", gb(n)))),
        Some(n) => checks.push(check("space", "ok", "There is room on the drive".into(), format!("{} free", gb(n)))),
        None => {}
    }
    if f.broken.is_empty() {
        checks.push(check("system", "ok", format!("{} is there", name(0)), if f.versions.len() > 1 { format!("{} other version{} on the drive to go back to", f.versions.len() - 1, if f.versions.len() == 2 { "" } else { "s" }) } else { "no previous version on the drive".into() }));
    } else {
        checks.push(check("system", "bad", "Hearth OS is damaged".into(), f.broken.join("; ")));
    }
    if f.starts.is_empty() {
        checks.push(check("starts", "unknown", "Its last starts".into(), "There are no logs of them on the drive".into()));
    } else if failing > 0 {
        let times: Vec<String> = f.starts[..failing].iter().take(3).map(|s| when(s.at, true)).collect();
        checks.push(check("starts", "bad", format!("{} didn't finish starting", name(0)), format!("{} stopped before the sign-in or the desktop came up ({})", if failing == 1 { "Its last start".into() } else { format!("Its last {failing} starts") }, times.join(", "))));
    } else {
        checks.push(check("starts", "ok", "It started fine last time".into(), format!("Hearth came up {}", when(f.starts[0].at, true))));
    }
    if f.fell_back {
        checks.push(check("fallback", "warn", "It went back to the previous version by itself".into(), "After the newest update didn't start".into()));
    }
    if !f.trial.is_empty() {
        checks.push(check("display", "warn", "Game Mode is trying a new display setting".into(), format!("For {}: it can turn the screen black", f.trial.join(", "))));
    }
    let good = |e: &str| f.starts.iter().filter(|s| s.up && s.entry == e).count();
    let fix = |act: &str, title: &str, body: String, button: &str| json!({"act": act, "title": title, "body": body, "button": button});
    let fix = if !f.broken.is_empty() || f.files.is_some() {
        fix("update", "Reinstall Hearth OS, keeping your files", "Part of Hearth OS on the drive can't be read. This puts the one on this USB stick there again. Your files, games and settings stay.".into(), "Reinstall, keeping my files")
    } else if let Some(n) = low {
        fix("desktop", "Start in Desktop Mode and free up space", format!("With only {} free, Hearth can't work properly. Uninstall a game or delete big files in Desktop Mode, then switch back.", gb(n)), "Start in Desktop Mode")
    } else if failing > 0 && f.versions.len() > 1 && good(main) == 0 {
        fix("previous", "Start the previous version", format!("{} is still on the drive. Going back changes nothing in your files, and the next update tries again.", name(1)), "Start the previous version")
    } else if failing > 0 && !f.trial.is_empty() {
        fix("resetdisplay", "Reset Game Mode's display settings", "Game Mode was trying a new display setting when it stopped starting. This puts the renderer, resolution and refresh rate back to automatic.".into(), "Reset display settings")
    } else if failing > 0 {
        fix("update", "Reinstall Hearth OS, keeping your files", "It doesn't get to the screen. This puts the Hearth OS on this USB stick there. Your files, games and settings stay.".into(), "Reinstall, keeping my files")
    } else {
        Value::Null
    };
    let is = |s: &str| checks.iter().any(|c| c["state"] == s);
    let title = if is("bad") { "We found what's wrong" } else if is("warn") { "Mostly fine" } else { "Everything looks fine" };
    let per: serde_json::Map<String, Value> = f.versions.iter().enumerate().map(|(i, v)| {
        let last = f.starts.iter().find(|s| s.up && s.entry == v.0).map(|s| when(s.at, true)).unwrap_or_default();
        (i.to_string(), json!({"good": good(&v.0), "failed": f.starts.iter().filter(|s| !s.up && s.entry == v.0).count(), "lastGood": last}))
    }).collect();
    json!({"title": title, "checks": checks, "fix": fix, "starts": per})
}

/// Is a system's partition one that can be opened, and does it have what a start needs?
fn slot_problem(s: &Sys, i: usize) -> Option<String> {
    let m = open(&s.dev(&s.slots[i]), "slot", "squashfs", false, "").ok();
    let whole = m.is_some_and(|m| m.0.join("init").exists() && std::fs::read(m.0.join("etc/passwd")).is_ok());
    (!whole).then(|| format!("system {} can't be read", ["A", "B"][i]))
}

const TRIAL: [&str; 3] = ["renderer-once", "display-pending.json", "renderer-qt-crashes"];

pub fn health(id: &str) -> R<Value> {
    let s = system(id)?;
    let mut f = Found { model: model(&s.disk), ..Default::default() };
    let esp = s.esp(false);
    let data = s.data(false);
    let d = data.as_ref().ok().map(|m| m.0.clone());
    match &esp {
        Err(_) => f.broken.push("its start-up partition can't be read".into()),
        Ok(e) => {
            let dir = e.0.join("hearth");
            match slots::read(&dir) {
                None => f.broken.push("the note of what starts can't be read".into()),
                Some(st) => {
                    f.fell_back = st.failed.is_some();
                    let slot = if st.good.len() == 1 { st.good.clone() } else { d.as_ref().and_then(|d| Set::read(&d.join("system"), &st.good).ok()).map(|x| x.slot).unwrap_or("a".into()) };
                    if !dir.join(&st.good).join("cmdline").exists() || !(dir.join(&st.good).join("linux.efi").exists() || dir.join(&slot).join("linux.efi").exists()) {
                        f.broken.push("its start-up files aren't all there".into());
                    } else {
                        let at = [&st.good, &slot].into_iter().map(|e| dir.join(e)).find(|d| d.join("linux.efi").exists()).unwrap_or(dir.clone());
                        let sum = std::fs::read_to_string(at.join("linux.sum")).ok();
                        if !std::fs::read(at.join("linux.efi")).is_ok_and(|k| hearth_bootstate::kernel_whole(&k, sum.as_deref())) {
                            f.broken.push("its kernel isn't whole".into());
                        }
                    }
                    f.broken.extend(slot_problem(&s, (slot == "b") as usize));
                }
            }
            if !e.0.join("EFI/BOOT/BOOTX64.EFI").exists() {
                f.broken.push("the program that starts it is gone".into());
            }
        }
    }
    let trouble = esp.as_ref().is_ok_and(|m| m.0.join(held::TROUBLE).exists());
    f.versions = versions(esp.as_ref().ok().map(|m| m.0.as_path()), d.as_deref()).into_iter().map(|v| (v.0, v.1["hearthVersion"].as_str().unwrap_or_default().to_string())).collect();
    match (&data, &d) {
        (_, Some(d)) => {
            f.starts = starts(d);
            f.people = people(d).iter().map(|p| if p.full.is_empty() { p.name.clone() } else { p.full.clone() }).collect();
            match s.homes(d, false) {
                Ok((h, _m)) => {
                    f.free = layout::free_bytes(&h.to_string_lossy());
                    f.trial = people(d).iter().filter(|p| TRIAL.iter().any(|t| h.join(&p.name).join(".config/nimbus").join(t).exists())).map(|p| p.name.clone()).collect();
                }
                Err(e) => f.files = Some(e),
            }
        }
        (Err(e), _) => f.files = Some(e.clone()),
        _ => {}
    }
    if trouble && f.files.is_none() {
        f.files = Some("At its last start they could only be read. They're all still there: copy them to another drive first".into());
    }
    Ok(in_words(&f))
}

// ------------------------------------------------------------------ another version, and the display

pub fn set_default(id: &str, index: usize, wanted: Option<&str>) -> R<Value> {
    let s = system(id)?;
    writing(&s, || {
        let (esp, data) = (s.esp(true)?, s.data(false).ok());
        let d = data.as_ref().map(|m| m.0.as_path());
        let all = versions(Some(&esp.0), d);
        let (entry, about) = all.get(index).filter(|v| !v.0.is_empty()).ok_or("that version is gone: go back and look again")?;
        if wanted.is_some_and(|w| w != entry) {
            return Err("the versions on this drive changed since you looked, so nothing was changed: go back and look again".into());
        }
        let dir = esp.0.join("hearth");
        if entry.len() > 1 && !d.is_some_and(|d| Set::read(&d.join("system"), entry).is_ok_and(|x| x.layers.iter().all(|l| d.join("system/layers").join(&l.file).metadata().is_ok_and(|m| m.len() == l.size)))) {
            return Err("that version isn't all there any more. Nothing was changed".into());
        }
        let mut st = slots::read(&dir).unwrap_or(slots::State::new(entry));
        if st.good != *entry {
            st.before = Some(std::mem::replace(&mut st.good, entry.clone()));
        }
        (st.trying, st.tries, st.failed, st.starts) = (None, 0, None, 0);
        slots::write(&dir, &st).map_err(e2s)?;
        if slots::read(&dir).map(|x| x.good).as_ref() != Some(entry) {
            return Err("the change didn't stick: another version still starts".into());
        }
        Ok(json!({"ok": true, "how": "state", "grubMenu": [], "default": about, "deployments": versions(Some(&esp.0), d).into_iter().map(|v| v.1).collect::<Vec<_>>()}))
    })
}

const DESKTOP_NOTE: &str = "# Hearth Recovery: start in Desktop Mode (Settings › Sign-in › Start in changes it back)";
/// Game Mode's settings that can leave the screen black (~/.config/nimbus).
const DISPLAY_FILES: [&str; 7] = ["renderer-once", "renderer-chromium-starts", "renderer-qt-starts", "renderer-qt-crashes", "display.sh", "display-pending.json", "nvidia-drawing"];

/// A NIMBUS_GAMESCOPE_ARGS line without its resolution and refresh rate; None when nothing else was on it.
fn gamescope_line(l: &str) -> Option<String> {
    let bare = l.trim_start().strip_prefix("export ").unwrap_or(l.trim_start());
    let Some(v) = bare.trim_start().strip_prefix("NIMBUS_GAMESCOPE_ARGS=") else { return Some(l.into()) };
    let head = &l[..l.len() - v.len()];
    let quote = v.trim().chars().next().filter(|c| *c == '"' || *c == '\'');
    let inner = v.trim().trim_matches(|c| c == '"' || c == '\'');
    const MODES: [&str; 7] = ["-W", "-H", "-r", "--output-width", "--output-height", "--nested-refresh", "--framerate-limit"];
    let (mut kept, mut words) = (Vec::new(), inner.split_whitespace());
    while let Some(w) = words.next() {
        if MODES.contains(&w) {
            words.next();
        } else if !MODES.iter().any(|m| w.strip_prefix(m).is_some_and(|r| r.starts_with('='))) {
            kept.push(w);
        }
    }
    if kept.is_empty() {
        return None;
    }
    let q = quote.map(String::from).unwrap_or_default();
    Some(format!("{head}{q}{}{q}", kept.join(" ")))
}

/// session.conf without Game Mode's screen modes and, with `desktop`, starting in Desktop Mode. Everything else stays.
pub fn session_conf(old: &str, desktop: bool) -> String {
    let mut v: Vec<String> = old.lines().filter_map(gamescope_line).collect();
    if desktop {
        v.retain(|l| l != DESKTOP_NOTE && !l.trim_start().trim_start_matches("export ").trim_start().starts_with("NIMBUS_START_MODE="));
        v.extend([DESKTOP_NOTE.to_string(), "NIMBUS_START_MODE=desktop".into()]);
    }
    let t = v.join("\n");
    if t.trim().is_empty() { String::new() } else { t.trim_matches('\n').to_string() + "\n" }
}

fn reset_person(home: &Path, p: &accounts::Person, desktop: bool, stamp: u64) -> R<Value> {
    use std::os::unix::fs::lchown;
    let cfg = home.join(".config/nimbus");
    let own = |f: &Path| lchown(f, Some(p.uid), Some(p.gid)).map_err(e2s);
    if !cfg.is_dir() {
        std::fs::create_dir_all(&cfg).map_err(e2s)?;
        own(&cfg)?;
    }
    let kept = format!("recovery-backup-{stamp}");
    let save = |f: &Path| -> R<()> {
        if f.is_file() {
            let to = cfg.join(&kept);
            if !to.is_dir() {
                std::fs::create_dir(&to).map_err(e2s)?;
                own(&to)?;
            }
            let to = to.join(f.file_name().unwrap_or_default());
            std::fs::copy(f, &to).map_err(e2s)?;
            own(&to)?;
        }
        Ok(())
    };
    let put = |f: &Path, t: &str| crate::etc::replace(f, t, 0o644).map_err(e2s).and_then(|()| own(f));
    let mut said = Vec::new();
    let conf = cfg.join("session.conf");
    let old = match std::fs::read_to_string(&conf) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}'s session.conf can't be read ({e})", p.name)),
    };
    let new = session_conf(&old, desktop);
    if new != old {
        save(&conf)?;
        put(&conf, &new)?;
        said.push(format!("session.conf ({})", if desktop { "starts in Desktop Mode" } else { "Game Mode resolution back to automatic" }));
    }
    let r = cfg.join("renderer");
    let was = std::fs::read_to_string(&r).unwrap_or_default().trim().to_string();
    if !["", "auto"].contains(&was.as_str()) {
        save(&r)?;
        put(&r, "auto")?;
        said.push(format!("renderer ({was} → automatic)"));
    }
    for n in DISPLAY_FILES {
        let f = cfg.join(n);
        if f.symlink_metadata().is_ok() {
            save(&f)?;
            std::fs::remove_file(&f).map_err(e2s)?;
            said.push(format!("{n} removed"));
        }
    }
    let backup = if cfg.join(&kept).is_dir() { format!("~/.config/nimbus/{kept}") } else { String::new() };
    Ok(json!({"user": p.name, "changed": said, "backup": backup}))
}

/// Puts the partition with people's files right first: writing to one that wasn't closed properly makes it worse.
fn mend(s: &Sys) -> R<bool> {
    let dev = s.dev(&s.data);
    match s.files {
        held::Says::Is(held::Kind::Ext4) => {}
        held::Says::Unknown => return Err("your files' partition doesn't say clearly what's on it, so nothing was tried on it. Nothing was changed".into()),
        _ => return mend_btrfs(s, &dev),
    }
    let run = |args: &[&str]| Command::new("/bin/e2fsck").args(args).arg(&dev).output().ok().and_then(|o| o.status.code()).ok_or("your files' partition can't be checked".to_string());
    let c = run(&["-p"])?;
    if c & 4 == 0 && c < 8 {
        return Ok(c != 0);
    }
    stage("files", 3.0, "Repairing your files' partition (this can take a while)");
    match run(&["-f", "-y"])? {
        c if c & 4 == 0 && c < 8 => Ok(true),
        _ => Err("your files' partition can't be repaired from here. Copy your files off first".into()),
    }
}

/// A Btrfs' first block, from its copy.
fn first_block(dev: &str) -> bool {
    Command::new(held::tool()).args(["rescue", "super-recover", "-y", dev]).output().is_ok_and(|o| matches!(o.status.code(), Some(0 | 2)))
}

/// Btrfs: the steps of a start (held.rs), and when only its log can't be read, without it. Never `btrfs check --repair`: it can make things worse.
fn mend_btrfs(s: &Sys, dev: &str) -> R<bool> {
    let at = Path::new(AT).join("mend");
    std::fs::create_dir_all(&at).map_err(e2s)?;
    let to = at.to_string_lossy().into_owned();
    let safe = libc::MS_NOSUID | libc::MS_NODEV;
    let open_it = || {
        let r = held::open(s.files, &held::options(dev), &mut |flags, o| held::step(dev, &to, flags | safe, o), &mut || first_block(dev));
        if r.is_ok() {
            unsafe { libc::sync() };
            drop(Mounted(at.clone()));
        }
        r.ok()
    };
    match open_it() {
        Some(held::Opened::Whole) => return Ok(s.files == held::Says::Damaged),
        Some(held::Opened::Older) => {
            println!("log: your files' partition was opened from its records of a moment before");
            return Ok(true);
        }
        _ => {}
    }
    stage("files", 3.0, "Repairing your files' partition (this can take a while)");
    // Everything but the log can be read: without it, the last seconds before the PC went off are lost, and nothing else.
    if btrfs::superblock(dev).is_some_and(|b| b.log) && mount(dev, &to, "btrfs", safe | libc::MS_RDONLY, "rescue=nologreplay").is_ok() {
        drop(Mounted(at.clone()));
        let ok = Command::new(held::tool()).args(["rescue", "zero-log", dev]).output().is_ok_and(|o| o.status.success());
        if ok && matches!(open_it(), Some(held::Opened::Whole | held::Opened::Older)) {
            println!("log: your files' partition was put right without its log: what was saved in the last seconds before the PC went off may be missing");
            return Ok(true);
        }
    }
    Err("your files' partition can't be repaired from here. Copy your files to another drive first (Copy files does that), then use Factory reset. Nothing else was changed".into())
}

pub fn reset_display(id: &str, desktop: bool, user: Option<&str>) -> R<Value> {
    let s = system(id)?;
    writing(&s, || {
        mend(&s)?;
        let data = s.data(true)?;
        let (homes, _m) = s.homes(&data.0, true)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let who: Vec<_> = people(&data.0).into_iter().filter(|p| user.is_none_or(|u| u == p.name)).collect();
        if who.is_empty() {
            return Err("no user account found on that Hearth OS".into());
        }
        let out: R<Vec<Value>> = who.iter().map(|p| {
            let h = homes.join(&p.name);
            if h.is_dir() { reset_person(&h, p, desktop, stamp) } else { Ok(json!({"user": p.name, "changed": [], "skipped": true, "note": "its home folder couldn't be found, so nothing was changed for it"})) }
        }).collect();
        Ok(json!({"ok": true, "desktop": desktop, "users": out?}))
    })
}

// ------------------------------------------------------------------ the system's own settings, as Hearth comes

/// What stays of a PC's /etc: its people and their passwords, its name, time zone and keyboard, how signing in goes, networks, printers.
const STAYS: [&str; 17] = ["passwd", "group", "shadow", "gshadow", "subuid", "subgid", "hostname", "hosts", "timezone", "localtime", "locale.conf", "default/keyboard", "hearth/signin.json", "nimbus/no-autologin",
    "NetworkManager/system-connections", "cups/printers.conf", "cups/ppd"];

/// Makes `upper` (this PC's changes to /etc) hold only what STAYS; all of it as it was goes to `kept`. The two change places in one step, so a
/// power cut leaves one or the other, never a PC without its people.
pub fn settings_back(etc: &Path, kept: &str) -> std::io::Result<usize> {
    let (upper, new) = (etc.join("upper"), etc.join("aside").join(kept));
    std::fs::create_dir_all(&new)?;
    let mut n = 0;
    for f in STAYS.iter().filter(|f| upper.join(f).symlink_metadata().is_ok()) {
        // the folders it's in, with their own owner and permissions
        let mut dir = std::path::PathBuf::new();
        for d in Path::new(f).parent().into_iter().flat_map(|p| p.components()) {
            dir.push(d);
            if !new.join(&dir).is_dir() {
                std::fs::create_dir(new.join(&dir))?;
                let m = std::fs::metadata(upper.join(&dir))?;
                std::fs::set_permissions(new.join(&dir), m.permissions())?;
            }
        }
        crate::btrfs::copy_tree(&upper.join(f), &new.join(f))?;
        n += 1;
    }
    std::fs::set_permissions(&new, std::fs::metadata(&upper)?.permissions())?;
    crate::btrfs::sync(&File::open(&new)?)?;
    let c = |p: &Path| std::ffi::CString::new(p.to_string_lossy().as_bytes()).map_err(std::io::Error::other);
    let (a, b) = (c(&upper)?, c(&new)?);
    // RENAME_EXCHANGE
    if unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), 2) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    crate::btrfs::sync(&File::open(etc)?)?;
    Ok(n)
}

pub fn reset_system(id: &str) -> R<Value> {
    let s = system(id)?;
    writing(&s, || {
        mend(&s)?;
        let data = s.data(true)?;
        let etc = data.0.join("system/etc");
        if people(&data.0).is_empty() {
            return Err("this PC's accounts can't be read, so its settings stay as they are".into());
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let kept = format!("recovery-{stamp}");
        let n = settings_back(&etc, &kept).map_err(|e| format!("the settings can't be put back ({e}). They stay as they are"))?;
        Ok(json!({"ok": true, "stayed": n, "copy": format!("/data/system/etc/aside/{kept}")}))
    })
}

// ------------------------------------------------------------------ the system again, keeping files

/// Puts the stick's own system on the drive. The one that starts now stays, for "previous version"; when the start-up partition can't
/// be read, it's made again and both systems with it.
pub fn update(id: &str) -> R<Value> {
    let s = system(id)?;
    let src = install::source()?;
    if s.slots.iter().any(|p| p.sectors() * s.table.sector < src.size) {
        return Err("the system on this USB stick is too big for its place on that drive".into());
    }
    if !held::opens(Path::new("/"), s.kind()) {
        return Err("the Hearth on this USB stick is from before Btrfs, and that PC's files are on Btrfs: it couldn't open them. Make the USB stick again with the newest Hearth. Nothing was changed".into());
    }
    writing(&s, || {
        stage("files", 2.0, "Checking your files' partition");
        let mended = mend(&s)?;
        // The partition table's first copy, when only the one at the drive's end could be read.
        let disk = File::options().read(true).write(true).open(format!("/dev/{}", s.disk)).map_err(e2s)?;
        s.table.write(&disk, false).map_err(|e| format!("the drive can't be written to ({e})"))?;
        drop(disk);
        let esp = s.esp(true).and_then(|m| std::fs::read_dir(&m.0).map_err(e2s).map(|_| m)).ok();
        let state = esp.as_ref().and_then(|m| slots::read(&m.0.join("hearth")));
        // The state's own words for what may still be started stay true: only the slot it doesn't need is written to.
        let data = s.data(false).ok();
        let under = |e: &str| if e.len() == 1 { e.to_string() } else { data.as_ref().and_then(|d| Set::read(&d.0.join("system"), e).ok()).map(|x| x.slot).unwrap_or("a".into()) };
        let now = state.as_ref().map(|x| under(&x.good)).filter(|n| slot_problem(&s, (n == "b") as usize).is_none());
        drop(data);
        let targets: Vec<usize> = match (&esp, &now) {
            (Some(_), Some(n)) => vec![(n == "a") as usize],
            _ => vec![0, 1],
        };
        let esp = match esp {
            Some(m) => m,
            None => {
                stage("boot", 5.0, "Making the start-up partition again");
                install::format_esp(&s.dev(&s.esp), s.table.sector)?;
                let m = s.esp(true)?;
                if s.kind() == held::Kind::Btrfs {
                    std::fs::create_dir_all(m.0.join("hearth")).map_err(e2s)?;
                    write_file(&m.0.join(held::NOTE), b"btrfs\n")?;
                }
                m
            }
        };
        let dir = esp.0.join("hearth");
        let _ = std::fs::remove_file(esp.0.join(held::TROUBLE));
        // Nothing may be tried from a system that's being written over.
        if let Some(mut st) = state.clone().filter(|x| x.trying.is_some()) {
            (st.trying, st.tries) = (None, 0);
            slots::write(&dir, &st).map_err(e2s)?;
        }
        let mut from = src.system.try_clone().map_err(e2s)?;
        let n = targets.len() as f64;
        for (k, i) in targets.iter().enumerate() {
            let mut told = 0;
            copy_onto(&mut from, src.size, &s.dev(&s.slots[*i]), |done| {
                let pct = 6.0 + 84.0 * (k as f64 + done as f64 / src.size as f64) / n;
                if pct as u32 != told {
                    told = pct as u32;
                    stage("copy", pct, "Putting Hearth OS on the drive");
                }
            })?;
            let to = dir.join(["a", "b"][*i]);
            std::fs::create_dir_all(&to).map_err(e2s)?;
            src.put_boot(&to)?;
            let screen = std::fs::read_to_string(to.join("cmdline")).ok().filter(|l| l.contains("root=PARTUUID=") && !l.contains('\0'));
            let line = screen.map(|l| l.trim().to_string()).unwrap_or_else(|| install::start_line("", &gpt::guid(&s.slots[*i].id).unwrap_or_default()));
            write_file(&to.join("cmdline"), format!("{line}\n").as_bytes())?;
        }
        stage("boot", 92.0, "Setting up starting up");
        update::replace_starter(&src.loader, [&esp.0.join("EFI/Hearth/hearth-boot.efi"), &esp.0.join("EFI/BOOT/BOOTX64.EFI")])?;
        let new = ["a", "b"][targets[0]].to_string();
        let mut st = slots::State::new(&new);
        st.before = match (&state, &now) {
            (Some(x), Some(_)) => Some(x.good.clone()),
            _ => Some("b".into()),
        };
        unsafe { libc::sync() };
        slots::write(&dir, &st).map_err(e2s)?;
        // A newer start program from the Store was for the system before it, and can be what's wrong.
        for f in hearth_bootstate::LOADER {
            let _ = std::fs::remove_file(dir.join(f));
        }
        let entry = gpt::guid(&s.esp.id).filter(|id| install::entries_on(id).is_empty()).map(|id| install::boot_entry(&s.esp, &id, s.table.sector, false));
        if let Some(Err(e)) = &entry {
            println!("log: the PC's start-up list wasn't changed: {e}");
        }
        let after = versions(Some(&esp.0), None);
        stage("done", 100.0, "Hearth OS is on the drive again");
        Ok(json!({"ok": true, "same": false, "image": "Hearth OS", "new": after[0].1, "kept": now.is_some() as u8, "lost": 0, "repaired": mended}))
    })
}

// ------------------------------------------------------------------ all of it again, from nothing

/// (what would be erased: "whole", "hearth" or null, and what else is on the drive)
fn factory(s: &Sys) -> R<Value> {
    let ours = [&s.esp, &s.slots[0], &s.slots[1], &s.data].map(|p| p.number);
    let text = |p: &Part| {
        let kind = drives::read_start(&s.dev(p)).as_deref().and_then(drives::probe).map(|f| f.kind).unwrap_or("");
        let what: Vec<String> = [s.dev(p), kind.to_string(), gb(p.sectors() * s.table.sector)].into_iter().filter(|x| !x.is_empty()).collect();
        format!("{} ({})", if p.name.is_empty() { "partition" } else { &p.name }, what.join(", "))
    };
    let (mine, others): (Vec<Part>, Vec<Part>) = s.table.parts().into_iter().partition(|p| ours.contains(&p.number));
    let moved = s.data(false).ok().is_some_and(|d| !matches!(home::read(&d.0.join("system/home.json")), Ok(None)));
    let user = s.data(false).ok().and_then(|d| people(&d.0).into_iter().next()).map(|p| p.name).unwrap_or("player".into());
    let room: u64 = mine.iter().map(|p| p.sectors() * s.table.sector).sum();
    let (mode, why) = match () {
        _ if moved => (Value::Null, "your files are in the Hearth OS that was on this PC before, and both use them. Take this Hearth out from that one instead"),
        _ if room < install::MIN => (Value::Null, "Hearth OS's place on this drive is smaller than a new install needs"),
        _ if others.is_empty() => ("whole".into(), ""),
        _ => ("hearth".into(), ""),
    };
    Ok(json!({"mode": mode, "reason": why, "erase": mine.iter().map(text).collect::<Vec<_>>(), "others": others.iter().map(text).collect::<Vec<_>>(),
        "disk": format!("/dev/{}", s.disk), "model": model(&s.disk), "edition": "scratch", "editionLabel": "Hearth OS", "user": user}))
}

pub fn factory_check(id: &str) -> R<Value> {
    factory(&system(id)?)
}

pub fn factory_reset(id: &str, mode: &str) -> R<Value> {
    let s = system(id)?;
    let info = factory(&s)?;
    if info["mode"].is_null() {
        return Err(format!("{}. Nothing was changed", info["reason"].as_str().unwrap_or_default()));
    }
    if info["mode"] != mode {
        return Err("the drive changed since you confirmed. Go back and choose Factory reset again. Nothing was changed".into());
    }
    let (host, zone) = s.data(false).map(|d| {
        let up = d.0.join("system/etc/upper");
        let t = |f: &str| std::fs::read_to_string(up.join(f)).unwrap_or_default().trim().to_string();
        (t("hostname"), t("timezone"))
    }).unwrap_or_default();
    // A start line for tests (the serial line) goes on being used.
    let kargs = s.esp(false).ok().and_then(|e| std::fs::read_to_string(e.0.join("hearth/a/cmdline")).ok()).filter(|l| l.contains("hearth.test")).map(|l| l.split_whitespace().filter(|w| w.starts_with("console=") || w.starts_with("hearth.test")).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
    let disk = format!("/dev/{}", s.disk);
    if mode == "hearth" {
        // Only Hearth's own partitions: they become free space, and the installer goes into that.
        writing(&s, || {
            let f = File::options().read(true).write(true).open(&disk).map_err(e2s)?;
            let mut g = s.table.clone();
            for p in [&s.esp, &s.slots[0], &s.slots[1], &s.data] {
                g.remove(p.number);
            }
            g.write(&f, false).map_err(e2s)?;
            for p in [&s.esp, &s.slots[0], &s.slots[1], &s.data] {
                let _ = gpt::tell_kernel(&f, gpt::Tell::Remove, g.sector, p);
            }
            if let Some(id) = gpt::guid(&s.esp.id) {
                let gone = install::entries_on(&id);
                if !gone.is_empty() && install::firmware_open().is_ok() {
                    let _ = install::set_boot_order(&install::boot_order().into_iter().filter(|n| !gone.contains(n)).collect::<Vec<_>>());
                    gone.iter().for_each(|n| install::firmware_forget(&format!("Boot{n:04X}")));
                }
            }
            Ok(())
        })?;
    }
    let plan = json!({"mode": if mode == "whole" { "whole" } else { "beside" }, "disk": disk, "id": install::id_of(&s.disk), "user": {"name": info["user"], "full": "", "nopassword": true}, "hostname": host,
        "timezone": if zone.is_empty() { "UTC".into() } else { zone }, "kargs": kargs});
    let r = install::run(&plan)?;
    Ok(json!({"ok": true, "user": info["user"], "edition": "scratch", "disk": disk, "mode": mode, "kept": info["others"], "installer": r}))
}

// ------------------------------------------------------------------ files off the PC

const SKIP: [&str; 9] = [".cache", ".local/share/Steam", ".steam", ".local/share/Trash", "Games/Heroic", ".local/share/heroic", ".local/share/nimbus/prefixes", ".local/share/containers", ".local/share/flatpak"];

/// Left out of the copy: games, and what can be made or got again. (AppData's names are the same folders: layout.rs.)
pub fn left_out(rel: &str) -> bool {
    let rel = rel.replacen("AppData/Local/Temp", ".cache", 1).replacen("AppData/Local", ".local/share", 1);
    let app = rel.strip_prefix(".var/app/").and_then(|r| r.split_once('/')).is_some_and(|r| r.1 == "cache" || r.1.starts_with("cache/"));
    app || SKIP.iter().any(|s| rel == *s || rel.strip_prefix(s).is_some_and(|r| r.starts_with('/')))
}

/// Made again by itself when it's gone.
pub fn only_a_cache(rel: &str) -> bool {
    let rel = rel.replacen("AppData/Local/Temp", ".cache", 1);
    rel == ".cache" || rel.starts_with(".cache/") || rel.strip_prefix(".var/app/").and_then(|r| r.split_once('/')).is_some_and(|r| r.1 == "cache" || r.1.starts_with("cache/"))
}

const STEAMOS: [&str; 7] = ["rootfs-A", "rootfs-B", "var-A", "var-B", "efi-A", "efi-B", "home"];

/// A drive with a system on it is never copied to.
fn has_a_system(top: &Path) -> bool {
    let names: Vec<String> = std::fs::read_dir(top).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect()).unwrap_or(vec!["ostree".into()]);
    let has = |n: &str| names.iter().any(|x| x == n);
    has("ostree") || has("bootmgr") || has(".hearth-move") || top.join("root/ostree").is_dir() || (has("windows") && ["program files", "users", "pagefile.sys", "hiberfil.sys"].iter().any(|n| has(n))) || top.join("etc/os-release").exists() || top.join("usr/lib/os-release").exists() || top.join("loader/entries").is_dir()
}

pub fn copy_targets(id: Option<&str>) -> R<Value> {
    let ours = slots::our_disk();
    let own = id.map(system).transpose()?.map(|s| s.disk);
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|d| !install::not_a_drive(d) && ours.as_ref() != Some(d)).collect();
    names.sort();
    let mut out = Vec::new();
    for d in names {
        let table = File::open(format!("/dev/{d}")).ok().and_then(|f| Gpt::read(&f).ok());
        let parts = table.as_ref().map(Gpt::parts).unwrap_or_default();
        let steam = parts.iter().any(|p| p.name == "rootfs-A");
        let mut on = install::partitions(&d);
        if on.is_empty() {
            on.push(d.clone());
        }
        for p in on {
            let number: u32 = install::sys(&d, &format!("{p}/partition")).parse().unwrap_or(0);
            let g = parts.iter().find(|x| x.number == number);
            let kinds = [gpt::ESP, "BC13C2FF-59E6-4262-A352-B275FD6F7172", "E3C9E316-0B5C-4DB8-817D-F92DF00215AE", "DE94BBA4-06D1-4D40-A16A-BFD50179D6AC"];
            if g.is_some_and(|g| kinds.contains(&g.kind.as_str()) || g.name.starts_with("HEARTH-") || g.name == "hearth" || g.name == "boot" || (steam && STEAMOS.contains(&g.name.as_str()))) {
                continue;
            }
            let dev = format!("/dev/{p}");
            let Some(f) = drives::read_start(&dev).as_deref().and_then(drives::probe).filter(|f| f.kind != "iso9660") else { continue };
            // (one that's open already, on a stick that's being tried out, can't be opened a second time another way)
            let (at, _m) = match crate::moving::opened(&dev) {
                Some(at) => (PathBuf::from(at), None),
                None => match open(&dev, "peek", f.kind, false, "") {
                    Ok(m) => (m.0.clone(), Some(m)),
                    Err(_) => continue,
                },
            };
            if has_a_system(&at) {
                continue;
            }
            let free = layout::free_bytes(&at.to_string_lossy()).unwrap_or(0);
            let usb = keep::on_usb(&d) || install::sys(&d, "removable") == "1";
            let size = install::sys(&d, &if number > 0 { format!("{p}/size") } else { "size".into() }).parse::<u64>().unwrap_or(0) * 512;
            out.push(json!({"part": dev, "label": if f.label.is_empty() { model(&d) } else { f.label.clone() }, "model": model(&d), "fstype": if f.kind == "ntfs3" { "ntfs" } else { f.kind }, "size": size, "free": free, "kind": if usb { "usb" } else { "internal" }, "sameDrive": own.as_ref() == Some(&d)}));
        }
    }
    out.sort_by_key(|x| (x["kind"] != "usb", x["sameDrive"] == true, std::cmp::Reverse(x["free"].as_u64())));
    Ok(json!({"drives": out}))
}

/// Every file and folder to copy, from `top`: (its path under it, its size, is it a folder).
fn to_copy(top: &Path, rel: &str, out: &mut Vec<(String, u64, bool)>) {
    for e in std::fs::read_dir(top.join(rel)).into_iter().flatten().flatten() {
        let r = if rel.is_empty() { e.file_name().to_string_lossy().into_owned() } else { format!("{rel}/{}", e.file_name().to_string_lossy()) };
        let Ok(m) = e.metadata() else { continue };
        if left_out(&r) {
            continue;
        }
        if m.is_dir() {
            out.push((r.clone(), 0, true));
            to_copy(top, &r, out);
        } else if m.is_file() {
            out.push((r, m.len(), false));
        }
    }
}

/// Names a Windows drive can't hold get "_" for what it doesn't allow.
pub fn fits_name(rel: &str) -> String {
    rel.split('/').map(|n| {
        let t: String = n.chars().map(|c| if "<>:\"\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
        if t.ends_with(['.', ' ']) { t[..t.len() - 1].to_string() + "_" } else { t }
    }).collect::<Vec<_>>().join("/")
}

pub fn copy_home(id: &str, user: &str, part: &str) -> R<Value> {
    let s = system(id)?;
    let to = copy_targets(Some(id))?["drives"].as_array().into_iter().flatten().find(|d| d["part"] == part).cloned().ok_or("that drive is gone or can't be used: plug it in again and pick it")?;
    // (Linux opens a Btrfs only by its first block; that one is put right from its copy, and nothing else is written)
    if s.files == held::Says::Damaged {
        writing(&s, || if first_block(&s.dev(&s.data)) { Ok(()) } else { Err("your files' partition can't be opened: its first block is damaged, and so is the copy of it".into()) })?;
    }
    let data = s.data(false)?;
    let p = people(&data.0).into_iter().find(|p| p.name == user).ok_or("no such user on that Hearth OS")?;
    let (homes, _m) = s.homes(&data.0, false)?;
    let from = homes.join(user);
    if !from.is_dir() {
        return Err(format!("{user}'s home folder isn't on the drive"));
    }
    stage("copy", 1.0, "Working out how much there is to copy");
    let mut list = Vec::new();
    to_copy(&from, "", &mut list);
    let need: u64 = list.iter().map(|f| f.1).sum();
    let free = to["free"].as_u64().unwrap_or(0);
    if need as f64 > free as f64 * 0.98 {
        return Err(format!("your files need {}, and that drive has {} free. Pick a bigger drive, or free some space on it. Nothing was copied", gb(need), gb(free)));
    }
    let disk = keep::disk_of(part.trim_start_matches("/dev/"));
    let kind = drives::read_start(part).as_deref().and_then(drives::probe).map(|f| f.kind).ok_or("that drive can't be read any more")?;
    let _ = std::fs::write(install::BUSY, &disk);
    let r = keep::Unlocked::new(&disk).map_err(e2s).and_then(|_open| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        install::release(&format!("/dev/{disk}"))?;
        let hint = if kind == "ntfs3" { " (Windows' Fast Startup or hibernation keeps it locked: shut Windows down fully first)" } else { "" };
        let at = open(part, "usb", kind, true, "").map_err(|e| format!("couldn't write to that drive{hint}: {e}"))?;
        let plain = ["vfat", "exfat", "ntfs3"].contains(&kind);
        let mut folder = format!("Hearth-files-{user}");
        for n in 2.. {
            if !at.0.join(&folder).exists() {
                break;
            }
            folder = format!("Hearth-files-{user}-{n}");
        }
        let top = at.0.join(&folder);
        std::fs::create_dir(&top).map_err(|e| format!("couldn't write to that drive{hint}: {e}"))?;
        let own = |f: &Path| if plain { Ok(()) } else { std::os::unix::fs::lchown(f, Some(p.uid), Some(p.gid)) };
        let _ = own(&top);
        let (mut done, mut missed, mut told) = (0u64, 0u64, 0u32);
        for (rel, size, is_dir) in &list {
            let t = top.join(if plain { fits_name(rel) } else { rel.clone() });
            let r = if *is_dir { std::fs::create_dir_all(&t) } else { std::fs::copy(from.join(rel), &t).map(|_| ()).and_then(|()| {
                let m = std::fs::metadata(from.join(rel))?.modified()?;
                File::options().write(true).open(&t)?.set_modified(m)
            }) };
            match r {
                Ok(()) => drop(own(&t)),
                Err(e) if e.raw_os_error() == Some(libc::ENOSPC) => return Err("copying stopped: that drive is full".into()),
                Err(e) if e.raw_os_error() == Some(libc::EIO) && !top.exists() => return Err("copying stopped: that drive is gone".into()),
                Err(_) => missed += 1,
            }
            done += size;
            let pct = 2.0 + 96.0 * done as f64 / need.max(1) as f64;
            if pct as u32 != told {
                told = pct as u32;
                stage("copy", pct, &format!("Copying your files · {}", gb(done)));
            }
        }
        stage("copy", 99.0, "Making sure all of it is on the drive");
        let c = File::open(&top).map_err(e2s)?;
        crate::btrfs::sync(&c).map_err(|e| format!("not everything got onto that drive ({e})"))?;
        Ok(json!({"ok": true, "folder": folder, "partial": missed > 0, "missed": missed, "skipped": SKIP, "drive": to["label"], "kind": to["kind"], "bytes": need}))
    });
    let _ = std::fs::remove_file(install::BUSY);
    r
}

// ------------------------------------------------------------------ logs, to the developer

/// Personal details out (hosts/hearth-core/src/logs.rs, redact: the same rules).
pub fn redact(text: &str, user: &str) -> String {
    use regex_lite::Regex;
    let mut t = text.to_string();
    if !user.is_empty() {
        if let Ok(r) = Regex::new(&format!(r"(?:/var)?/home/{user}\b")) {
            t = r.replace_all(&t, "~").into();
        }
    }
    for (re, to) in [
        (r#"(?i)("?(?:access_token|refresh_token|id_token|token|password|passwd|psk|secret|cookie|authorization|session_?id|code)"?\s*[:=]\s*"?)[^\s",&}]{4,}"#, "${1}[removed]"),
        (r"(?i)(bearer\s+)[A-Za-z0-9._~+/=-]{8,}", "${1}[removed]"),
        (r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", "[email]"),
        (r"\b7656119\d{10}\b", "[steam-id]"),
        (r"(?i)([?&](?:code|token|key|sig|signature)=)[^&\s]+", "${1}[removed]"),
        (r"(?i)(ssid[\s:=]+)\S+", "${1}[wifi]"),
    ] {
        if let Ok(r) = Regex::new(re) {
            t = r.replace_all(&t, to).into();
        }
    }
    t
}

fn tail(p: &Path, lines: usize) -> String {
    let t = String::from_utf8_lossy(&std::fs::read(p).unwrap_or_default()).into_owned();
    let v: Vec<&str> = t.lines().collect();
    v[v.len().saturating_sub(lines)..].join("\n")
}

/// What's sent, with personal details taken out.
fn report(s: &Sys, note: &str) -> String {
    let (esp, data) = (s.esp(false).ok(), s.data(false).ok());
    let d = data.as_ref().map(|m| m.0.as_path());
    let all = versions(esp.as_ref().map(|m| m.0.as_path()), d);
    let mut out = format!("Hearth logs · Hearth {} (from scratch) · sent from Hearth Recovery (USB)\n", all[0].1["hearthVersion"].as_str().unwrap_or("?"));
    if !note.is_empty() {
        out += &format!("What happened: {note}\n");
    }
    let mut part = |t: &str, b: String| out += &format!("\n===== {t} =====\n{}\n", b.trim_end());
    let id = |f: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{f}")).unwrap_or_default().trim().to_string();
    part("About this device", format!("{} {} · board {} · BIOS {} · drive {}", id("sys_vendor"), id("product_name"), id("board_name"), id("bios_version"), model(&s.disk)));
    part("Installed versions (the first starts by default)", all.iter().map(|v| format!("[{}] {}: Hearth {} {}\n", v.1["index"], v.0, v.1["hearthVersion"].as_str().unwrap_or(""), v.1["title"].as_str().unwrap_or(""))).collect());
    if let Some(e) = &esp {
        let f = |n: &str| std::fs::read_to_string(e.0.join("hearth").join(n)).unwrap_or("(can't be read)".into()).trim().to_string();
        part("What starts", format!("state: {}\na: {}\nb: {}", f("state"), f("a/cmdline"), f("b/cmdline")));
    }
    let Some(d) = d else {
        part("Its logs", "(your files' partition can't be opened)".into());
        return redact(&out, "");
    };
    for n in 0..3 {
        let dir = d.join(format!("system/log/{n}"));
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        files.sort();
        for f in files {
            let lines = if n == 0 { 600 } else { 200 };
            part(&format!("start {n}: {}", f.file_name().unwrap_or_default().to_string_lossy()), tail(&f, lines));
        }
    }
    let who = people(d);
    if let Ok((h, _m)) = s.homes(d, false) {
        for p in &who {
            for f in ["session.log", "bridge.log", "labwc.log", "qml.log", "updates.log"] {
                let t = tail(&h.join(&p.name).join(".local/share/nimbus").join(f), 400);
                if !t.is_empty() {
                    part(&format!("{}: {f}", p.name), t);
                }
            }
        }
    }
    who.iter().fold(redact(&out, ""), |t, p| redact(&t, &p.name))
}

/// At most `most` bytes: the oldest lines go first, the beginning stays.
pub fn fit(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.into();
    }
    let cut = |mut i: usize| {
        while !text.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let (head, mut from) = (cut(2000), text.len() - (most - 2100));
    while !text.is_char_boundary(from) {
        from += 1;
    }
    format!("{}\n[older lines left out to fit]\n{}", &text[..head], text[from..].split_once('\n').map_or("", |x| x.1))
}

pub fn send_logs(id: &str, note: &str) -> R<Value> {
    let s = system(id)?;
    if net_status()["online"] != true && !Path::new("/run/hearth/recovery-logs-url").exists() {
        return Err("there's no internet connection. Connect to Wi-Fi first (Wi-Fi on the main screen), then try again".into());
    }
    stage("collect", 10.0, "Reading the logs on the drive");
    let text = fit(&report(&s, note), MOST);
    let file = Path::new(AT).join("logs.txt");
    std::fs::create_dir_all(AT).and_then(|()| std::fs::write(&file, &text)).map_err(e2s)?;
    stage("send", 60.0, "Sending the logs");
    // (a test's own server, only from a stick that's being tested)
    let url = std::fs::read_to_string("/run/hearth/recovery-logs-url").ok().filter(|_| std::fs::read_to_string("/proc/cmdline").is_ok_and(|c| c.contains("hearth.test=1"))).map(|u| u.trim().to_string()).unwrap_or(LOGS_URL.into());
    let said: String = note.chars().map(|c| if c.is_ascii_alphanumeric() || " -_.".contains(c) { c } else { '_' }).take(300).collect();
    let o = Command::new("curl").args(["-sS", "--max-time", "90", "-H", "Content-Type: text/plain; charset=utf-8", "-H", "X-Hearth-Version: recovery", "-H", "X-Hearth-Kind: other", "-H", &format!("X-Hearth-Note: Hearth Recovery USB. {said}"), "-A", "hearth-recovery", "--data-binary"])
        .arg(format!("@{}", file.display())).arg(&url).output().map_err(e2s)?;
    if !o.status.success() {
        return Err("couldn't send the logs. Check the internet connection (Wi-Fi) and try again".into());
    }
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    match v["code"].as_str() {
        Some(c) => Ok(json!({"ok": true, "code": c, "url": format!("{url}/{c}"), "path": file.display().to_string(), "bytes": text.len()})),
        None => Err(format!("the log service said no ({}). Try again in a minute", v["error"].as_str().unwrap_or("no answer"))),
    }
}

// ------------------------------------------------------------------ Wi-Fi, and out

/// nmcli -t: fields between ":", with "\:" inside one.
pub fn fields(l: &str) -> Vec<String> {
    let (mut out, mut c) = (vec![String::new()], l.chars());
    while let Some(x) = c.next() {
        match x {
            '\\' => out.last_mut().unwrap().extend(c.next()),
            ':' => out.push(String::new()),
            x => out.last_mut().unwrap().push(x),
        }
    }
    out
}

fn nmcli(args: &[&str]) -> (bool, String, String) {
    match Command::new("nmcli").args(args).env("LC_ALL", "C").output() {
        Ok(o) => (o.status.success(), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into()),
        Err(e) => (false, String::new(), e.to_string()),
    }
}

pub fn net_status() -> Value {
    let c = nmcli(&["-t", "-f", "CONNECTIVITY", "general"]).1.trim().to_string();
    let on = nmcli(&["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show", "--active"]).1;
    let name = on.lines().map(fields).find(|f| f.len() > 1 && ["802-11-wireless", "802-3-ethernet", "wifi", "ethernet"].contains(&f[1].as_str())).map(|f| f[0].clone()).unwrap_or_default();
    json!({"online": c == "full", "connectivity": if c.is_empty() { "unknown" } else { &c }, "connection": name})
}

pub fn wifi_list() -> Value {
    let t = nmcli(&["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "yes"]).1;
    let mut nets: Vec<(String, u32, bool, bool)> = Vec::new();
    for f in t.lines().map(fields).filter(|f| f.len() >= 4 && !f[1].is_empty()) {
        let (signal, secure, on) = (f[2].parse().unwrap_or(0), !["", "--"].contains(&f[3].as_str()), f[0] == "*");
        match nets.iter_mut().find(|n| n.0 == f[1]) {
            Some(n) => *n = (n.0.clone(), n.1.max(signal), n.2 || secure, n.3 || on),
            None => nets.push((f[1].clone(), signal, secure, on)),
        }
    }
    nets.sort_by_key(|n| (!n.3, std::cmp::Reverse(n.1)));
    let mut v = net_status();
    v["networks"] = nets.iter().map(|n| json!({"ssid": n.0, "signal": n.1, "secure": n.2, "connected": n.3})).collect();
    v
}

pub fn wifi_connect(ssid: &str, password: &str) -> R<Value> {
    let mut a = vec!["device", "wifi", "connect", ssid];
    if !password.is_empty() {
        a.extend(["password", password]);
    }
    let (ok, out, err) = nmcli(&a);
    if !ok {
        let m = [err, out].into_iter().find(|t| !t.trim().is_empty()).unwrap_or_default().trim().lines().last().unwrap_or("it didn't answer").replace("Error: ", "");
        let l = m.to_lowercase();
        return Err(if ["secrets", "password", "802-11-wireless-security"].iter().any(|w| l.contains(w)) { "wrong password, or this network needs one".into() } else { format!("couldn't connect: {m}") });
    }
    let mut v = net_status();
    v["ok"] = true.into();
    Ok(v)
}

/// The next start is the installed Hearth's, also with the stick still in.
pub fn start_next(id: &str) -> Option<u16> {
    let s = system(id).ok()?;
    let n = *install::entries_on(&gpt::guid(&s.esp.id)?).first()?;
    install::firmware_open().and_then(|()| install::firmware_set("BootNext", &n.to_le_bytes())).ok().map(|()| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found { model: "Drive".into(), versions: vec![("g3".into(), "2".into()), ("a".into(), "2".into())], starts: vec![Start { at: 5, entry: "g3".into(), up: true }], free: Some(50 * GIB), people: vec!["Sam".into()], ..Default::default() }
    }
    fn act(f: &Found) -> String {
        in_words(f)["fix"]["act"].as_str().unwrap_or("none").into()
    }

    #[test]
    fn what_is_wrong_gets_the_fix_for_it() {
        let f = found();
        assert_eq!((act(&f).as_str(), in_words(&f)["title"].as_str().unwrap()), ("none", "Everything looks fine"));
        let bad = |e: &str| Start { at: 9, entry: e.into(), up: false };
        assert_eq!(act(&Found { starts: vec![bad("g3"), bad("g3")], ..f.clone() }), "previous", "the update never came up: back");
        assert_eq!(act(&Found { starts: vec![bad("g3"), f.starts[0].clone()], trial: vec!["sam".into()], ..f.clone() }), "resetdisplay");
        assert_eq!(act(&Found { starts: vec![bad("g3")], versions: f.versions[..1].to_vec(), ..f.clone() }), "update");
        assert_eq!(act(&Found { broken: vec!["system A can't be read".into()], ..f.clone() }), "update");
        assert_eq!(act(&Found { files: Some("x".into()), ..f.clone() }), "update");
        assert_eq!(act(&Found { free: Some(GIB), ..f.clone() }), "desktop");
        let v = in_words(&Found { starts: vec![bad("g3")], ..f });
        assert_eq!((v["title"].as_str().unwrap(), v["starts"]["0"]["failed"].as_u64()), ("We found what's wrong", Some(1)));
    }

    #[test]
    fn only_the_screen_modes_go() {
        let old = "NIMBUS_START_MODE=game\nexport NIMBUS_GAMESCOPE_ARGS=\"-W 1280 -H 800 --hdr-enabled -r 60 --nested-refresh=90\"\nOTHER=1\n";
        assert_eq!(session_conf(old, false), "NIMBUS_START_MODE=game\nexport NIMBUS_GAMESCOPE_ARGS=\"--hdr-enabled\"\nOTHER=1\n");
        let d = session_conf(old, true);
        assert!(d.ends_with("\nNIMBUS_START_MODE=desktop\n") && !d.contains("=game") && d.contains("OTHER=1"));
        assert_eq!(session_conf(&d, true), d, "again changes nothing");
        assert_eq!(session_conf("NIMBUS_GAMESCOPE_ARGS='-W 1 -H 2'\n", false), "");
    }

    #[test]
    fn a_pcs_people_stay_when_its_settings_go_back() {
        let d = std::env::temp_dir().join(format!("hearth-back-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |f: &str, t: &str| {
            std::fs::create_dir_all(d.join("upper").join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join("upper").join(f), t).unwrap();
        };
        for f in ["passwd", "shadow", "hearth/signin.json", "NetworkManager/system-connections/Home.nmconnection", "NetworkManager/NetworkManager.conf", "ld.so.preload", "fstab"] {
            put(f, f);
        }
        std::os::unix::fs::symlink("../usr/share/zoneinfo/UTC", d.join("upper/localtime")).unwrap();
        assert_eq!(settings_back(&d, "was").unwrap(), 5);
        let is = |f: &str| d.join(f).symlink_metadata().is_ok();
        for f in ["passwd", "shadow", "hearth/signin.json", "NetworkManager/system-connections/Home.nmconnection", "localtime"] {
            assert!(is(&format!("upper/{f}")), "{f} stays");
        }
        for f in ["NetworkManager/NetworkManager.conf", "ld.so.preload", "fstab"] {
            assert!(!is(&format!("upper/{f}")) && is(&format!("aside/was/{f}")), "{f} goes, and is kept");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn games_and_caches_stay_behind() {
        for p in [".cache", ".cache/x", ".local/share/Steam/steamapps", "AppData/Local/Temp/x", "AppData/Local/Steam", ".var/app/org.x/cache/a"] {
            assert!(left_out(p), "{p}");
        }
        for p in ["Documents/a", ".local/share/Steamy", ".var/app/org.x/data", ".config/nimbus/a", "AppData/Roaming"] {
            assert!(!left_out(p), "{p}");
        }
        assert_eq!(fits_name("a:b/c?.txt/end."), "a_b/c_.txt/end_");
    }

    #[test]
    fn nothing_personal_is_sent() {
        let t = redact("refresh_token=abcdef123456 for sam.smith@example.com in /home/sam/Games, ssid: CasaWifi, 76561198012345678 Bearer abcdefghijkl", "sam");
        for w in ["abcdef", "example.com", "/home/sam", "CasaWifi", "7656119", "abcdefghijkl"] {
            assert!(!t.contains(w), "{w}: {t}");
        }
        let long: String = (0..100_000).map(|n| format!("line {n} é\n")).collect();
        let f = fit(&long, 10_000);
        assert!(f.len() <= 10_100 && f.starts_with("line 0") && f.ends_with("line 99999 é\n"));
        assert_eq!(fields(r"*:My\:Net:80:WPA2"), ["*", "My:Net", "80", "WPA2"]);
    }
}
