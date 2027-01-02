//! Other systems' drives, kept as they are.
//!
//! **From the USB stick** (hearth-boot says so on the start line, `hearth.stick=1`): every drive but the stick itself is locked read-only
//! by the kernel (BLKROSET) before anything else runs, and stays so until the PC is turned off. One that shows up later is locked
//! before it's opened, a USB drive as well: whether it was just plugged in, was slow to start up, or came back after a sleep can't
//! be told for sure. When a drive can't be locked at the start, Hearth doesn't start (early.rs). The lock stops writing to the drive's
//! device file (root's too), erasing it, and opening it for writing. It does not stop what goes to a drive another way (starting
//! swap or device-mapper on it, a maker's own commands): nothing in Hearth does those.
//! The installer unlocks the one drive the person picked, after they confirmed, while it's installing on it. The PC's start-up
//! list (UEFI variables) is read-only too, until the installer adds Hearth to it, and the kernel keeps nothing in the PC's memory
//! when it crashes (disk.sh's start line).
//!
//! **Always**: a drive is opened writable only when it was closed properly. Windows asleep (Fast Startup is that too), a journal
//! that still has to be played back (another Linux that's asleep, or crashed), or another system's own drive: it's opened
//! read-only, with the reason (`Opened::why`), and in a way that doesn't play the journal back. A drive this Hearth itself had
//! open when the power went is its own to put right (`noted`).
//!
//! What a PC keeps besides its drives is left alone from the stick too: its own clock (hearth-sys sets only the running one), its power
//! mode (nothing is set until somebody picks one, and that's undone when it turns off), a handheld's buttons and lights (Handheld Daemon
//! doesn't start by itself).
//!
//! From the stick a mirror (Btrfs over several drives) isn't put together either, and none of Home server's things runs: its drives, backups,
//! a UPS (NUT), waking the PC (parity/services.list, "stick").
//!
//! Swap, LVM, RAID and hibernation images on a PC's drives are never started: Hearth has no program that does, and its kernel
//! only does it when told to on the start line.

use std::collections::HashMap;
use std::ffi::CString;
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::{drives, etc, gpt, slots};

/// There while Hearth runs from the USB stick.
pub const FROM_STICK: &str = "/run/hearth/from-stick";
/// The drives locked, one a line: "nvme0n1 3" (its name, and the kernel's number for this drive having that name).
pub const LOCKED: &str = "/run/hearth/locked-drives";
/// Held by whoever is locking or unlocking (turn()).
const TURN: &str = "/run/hearth/locking-drives";
/// Drives opened for writing and not closed properly yet, by their number.
const NOTES: &str = "/var/lib/hearth/drives-open.json";

/// What the PC's power switches were at before Hearth changed one (hearth-sys, power.rs): "path=value" a line.
pub const POWER_BEFORE: &str = "/run/hearth/power-before";

/// Puts them back, in that order. What didn't work.
pub fn put_power_back(file: &Path) -> Vec<String> {
    let mut wrong = Vec::new();
    for (p, v) in read(file).lines().filter_map(|l| l.split_once('=')) {
        if read(p) != v {
            if let Err(e) = std::fs::write(p, v) {
                wrong.push(format!("{p}: {e}"));
            }
        }
    }
    wrong
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim().to_string()
}

fn sys(disk: &str, f: &str) -> String {
    read(Path::new("/sys/class/block").join(disk).join(f))
}

pub fn from_stick() -> bool {
    Path::new(FROM_STICK).exists()
}

/// Does Hearth run from the stick? By the start line, the file on the stick's EFI partition, or (when that partition can't be opened)
/// that it runs from a USB drive.
pub fn is_stick(cmdline: &str, installer: bool, esp_open: bool, usb: bool) -> bool {
    cmdline.split_whitespace().any(|w| w == "hearth.stick=1" || w == "hearth.installer=1") || installer || (!esp_open && usb)
}

/// Once, at the start: writes down that Hearth runs from the stick, and locks the PC's drives. None: it doesn't run from it. An error:
/// it does, and they can't all be locked, so nothing more may start.
pub fn at_start(esp: &Path, esp_open: bool) -> Option<Result<Vec<String>, String>> {
    let ours = slots::our_disk();
    let cmdline = read("/proc/cmdline");
    if !is_stick(&cmdline, esp.join("hearth/installer").exists(), esp_open, ours.as_deref().is_some_and(on_usb)) {
        return None;
    }
    let Some(ours) = ours else { return Some(Err("the drive Hearth itself runs from can't be told from the others".into())) };
    if let Err(e) = std::fs::write(FROM_STICK, format!("{ours}\n")) {
        return Some(Err(format!("that it runs from the stick can't be written down ({e})")));
    }
    let mut said = Vec::new();
    // (a drive can be busy for a moment as it starts up)
    for n in 0..4 {
        said.extend(lock_others());
        let open = left_open(&ours);
        if open.is_empty() && !cmdline.contains("hearth.test.lockfails=1") {
            return Some(Ok(said));
        }
        if n == 3 {
            return Some(Err(format!("a drive can't be locked ({})", open.join(", "))));
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    None
}

/// The drives that should be locked and aren't.
fn left_open(ours: &str) -> Vec<String> {
    disks().into_iter().filter(|d| to_lock(d, ours, "") && sys(d, "ro") != "1").collect()
}

/// The drives there are. (A card reader without a card has no size; one hidden by the kernel is another way to a drive that's listed
/// too, and has no device file.)
fn disks() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.retain(|d| !matches!(sys(d, "size").as_str(), "" | "0") && sys(d, "hidden") != "1");
    v.sort();
    v
}

/// The disk a partition is on (a disk is its own).
pub fn disk_of(name: &str) -> String {
    let real = std::fs::canonicalize(Path::new("/sys/class/block").join(name)).unwrap_or_default();
    if real.join("partition").exists() { real.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { name.into() }
}

pub fn on_usb(name: &str) -> bool {
    std::fs::canonicalize(Path::new("/sys/class/block").join(name)).is_ok_and(|p| p.to_string_lossy().contains("/usb"))
}

fn line(disk: &str) -> String {
    format!("{disk} {}", sys(disk, "diskseq"))
}

/// Is this drive (or the one a partition is on) one of the PC's own, locked while Hearth runs from the stick?
pub fn locked(name: &str) -> bool {
    let l = line(&disk_of(name.trim_start_matches("/dev/")));
    from_stick() && read(LOCKED).lines().any(|x| x == l)
}

/// Must this disk be locked?
pub fn to_lock(disk: &str, ours: &str, installing: &str) -> bool {
    let not_a_drive = ["loop", "ram", "zram", "ublk", "sr", "fd", "nbd"].iter().any(|p| disk.starts_with(p));
    !(not_a_drive || disk == ours || (!installing.is_empty() && disk == installing))
}

fn set_ro(disk: &str, on: bool) -> std::io::Result<()> {
    let f = std::fs::File::open(format!("/dev/{disk}"))?;
    let v = on as libc::c_int;
    // BLKROSET
    if unsafe { libc::ioctl(f.as_raw_fd(), 0x125D as _, &v) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Whoever locks or unlocks drives does it alone, until this is dropped. Without it, hearth-drives (which looks every second) could read that
/// nothing is being installed, and lock the installer's drive again right after that unlocked it: "Operation not permitted" (Dec 30, 2026).
fn turn(file: &Path) -> Option<std::fs::File> {
    let f = std::fs::File::options().create(true).truncate(false).write(true).open(file).ok()?;
    (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0).then_some(f)
}

/// Locks every drive of the PC's that isn't yet. Called first thing at the start, and by hearth-drives before it opens anything.
/// What was done, and what couldn't be.
pub fn lock_others() -> Vec<String> {
    if !from_stick() {
        return Vec::new();
    }
    let Some(ours) = slots::our_disk() else { return Vec::new() };
    let _turn = turn(Path::new(TURN));
    // (read only once it's our turn: the installer says which drive before it takes its own)
    let installing = read(crate::install::BUSY);
    let (mut list, mut said) = (read(LOCKED), Vec::new());
    let before = list.clone();
    for d in disks() {
        // (one that's read-only by itself isn't ours to unlock later)
        if !to_lock(&d, &ours, &installing) || sys(&d, "ro") == "1" {
            continue;
        }
        match set_ro(&d, true) {
            Ok(()) => {
                said.push(format!("LOCKED: {d} isn't the stick Hearth runs from: nothing is written to it"));
                let l = line(&d);
                if !list.lines().any(|x| x == l) {
                    list.push_str(if list.is_empty() { "" } else { "\n" });
                    list.push_str(&l);
                }
            }
            Err(e) => said.push(format!("couldn't lock {d} ({e}): it's not opened")),
        }
    }
    if list != before {
        let _ = std::fs::write(LOCKED, list + "\n");
    }
    said
}

/// The installer's drive, for as long as this is kept: unlocked, and locked again after.
pub struct Unlocked(Option<String>);

impl Unlocked {
    /// `install::BUSY` names this drive already: whoever looks after this leaves it unlocked.
    pub fn new(disk: &str) -> std::io::Result<Unlocked> {
        let _turn = turn(Path::new(TURN));
        if !locked(disk) {
            return Ok(Unlocked(None));
        }
        set_ro(disk, false)?;
        Ok(Unlocked(Some(disk.into())))
    }
}

impl Drop for Unlocked {
    fn drop(&mut self) {
        if let Some(d) = &self.0 {
            let _ = set_ro(d, true);
        }
    }
}

// ------------------------------------------------------------------ how a drive was left

/// What a look at a file system's own first blocks says, before it's opened.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Left {
    /// It was closed properly.
    pub clean: bool,
    /// When it was last opened for writing (ext4 keeps that; 0 elsewhere).
    pub opened: u64,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

type Get<'a> = &'a dyn Fn(u64, usize) -> Option<Vec<u8>>;

/// How this file system was left. None: it can't be told.
pub fn left(kind: &str, get: Get) -> Option<Left> {
    match kind {
        "ext2" | "ext3" | "ext4" => {
            let s = get(1024, 1024)?;
            // the journal has to be played back (INCOMPAT_RECOVER), or the kernel found faults in it (EXT4_ERROR_FS)
            let clean = u32_at(&s, 0x60)? & 4 == 0 && u16_at(&s, 0x3A)? & 2 == 0;
            Some(Left { clean, opened: u32_at(&s, 0x2C)? as u64 | (*s.get(0x275)? as u64) << 32 })
        }
        // a log that has to be played back
        "btrfs" => Some(Left { clean: u64_at(&get(0x10000, 4096)?, 0x60)? == 0, opened: 0 }),
        "ntfs" | "ntfs3" => Some(Left { clean: ntfs_clean(get)?, opened: 0 }),
        "f2fs" => Some(Left { clean: f2fs_clean(get)?, opened: 0 }),
        // its log says it only to somebody who reads all of it: opened read-only
        "xfs" => None,
        _ => Some(Left { clean: true, opened: 0 }),
    }
}

/// A Btrfs that lies over several drives (a mirror, a pool): opening one of them puts them all together.
pub fn several(kind: &str, get: Get) -> bool {
    kind == "btrfs" && get(0x10000, 4096).and_then(|s| u64_at(&s, 0x88)).is_none_or(|n| n > 1)
}

/// F2FS keeps two checkpoints, and marks the newer one when it's closed properly (CP_UMOUNT_FLAG).
fn f2fs_clean(get: Get) -> Option<bool> {
    let s = get(1024, 128)?;
    let (block, segment, at) = (u32_at(&s, 16)?, u32_at(&s, 20)?, u32_at(&s, 76)? as u64);
    if u32_at(&s, 0)? != 0xF2F5_2010 || !(9..=16).contains(&block) || segment > 16 {
        return None;
    }
    let one = |n: u64| get((at + n) << block, 512).and_then(|c| Some((u64_at(&c, 0)?, u32_at(&c, 132)? & 1 != 0)));
    [one(0), one(1 << segment)].into_iter().flatten().max_by_key(|c| c.0).map(|c| c.1)
}

/// An NTFS record as it's meant: the last two bytes of each of its sectors are kept at its start.
fn fixed(mut b: Vec<u8>, sign: &[u8]) -> Option<Vec<u8>> {
    if !b.starts_with(sign) {
        return None;
    }
    let (at, n) = (u16_at(&b, 4)? as usize, u16_at(&b, 6)? as usize);
    for i in 1..n {
        let v: [u8; 2] = b.get(at + 2 * i..at + 2 * i + 2)?.try_into().ok()?;
        b.get_mut(i * 512 - 2..i * 512)?.copy_from_slice(&v);
    }
    Some(b)
}

/// The first attribute of a kind in an MFT record.
fn attribute(r: &[u8], kind: u32) -> Option<&[u8]> {
    let mut at = u16_at(r, 20)? as usize;
    loop {
        let (k, len) = (u32_at(r, at)?, u32_at(r, at + 4)? as usize);
        if k == kind {
            return r.get(at..at + len);
        }
        if k == u32::MAX || len < 16 {
            return None;
        }
        at += len;
    }
}

/// Windows says a drive is dirty in $Volume; and in $LogFile, whether it was let go of properly (ntfs-3g's rule).
fn ntfs_clean(get: Get) -> Option<bool> {
    let b = get(0, 512)?;
    let sector = u16_at(&b, 11)? as u64;
    let per = b[13] as u64;
    let cluster = sector * if per > 128 { 1 << (256 - per).min(20) } else { per };
    let size = b[64] as i8;
    let size = if size < 0 { 1u64 << (-(size as i32)).min(16) } else { size as u64 * cluster };
    if cluster == 0 || !(512..=65536).contains(&size) {
        return None;
    }
    let mft = u64_at(&b, 48)?.checked_mul(cluster)?;
    let record = |n: u64| fixed(get(mft + n * size, size as usize)?, b"FILE");
    let volume = record(3)?;
    let info = attribute(&volume, 0x70)?;
    if u16_at(info, u16_at(info, 20)? as usize + 10)? & 1 != 0 {
        return Some(false);
    }
    let log = record(2)?;
    let data = attribute(&log, 0x80)?;
    if data.get(8)? != &1 {
        return None;
    }
    // where the log starts: the first of the places its data is in
    let runs = data.get(u16_at(data, 32)? as usize..)?;
    let (n, o) = ((runs[0] & 15) as usize, (runs[0] >> 4) as usize);
    if n > 8 || o == 0 || o > 8 {
        return None;
    }
    let first = runs.get(1 + n..1 + n + o)?.iter().rev().fold(0u64, |v, x| v << 8 | *x as u64) * cluster;
    // two copies of the same page: the newer counts
    let page = |at: u64| -> Option<(u64, bool)> {
        let p = get(first + at, 4096)?;
        if p.starts_with(b"CHKD") {
            return Some((u64::MAX, true));
        }
        let p = fixed(p, b"RSTR")?;
        let a = p.get(u16_at(&p, 24)? as usize..)?;
        Some((u64_at(a, 0)?, u16_at(a, 12)? == u16::MAX || u16_at(a, 14)? & 2 != 0))
    };
    match page(0).into_iter().chain(page(4096)).max_by_key(|p| p.0) {
        Some((_, clean)) => Some(clean),
        // emptied: nothing to play back
        None => Some(get(first, 4096)?.iter().all(|b| *b == 0xFF)),
    }
}

fn look_at(dev: &str) -> impl Fn(u64, usize) -> Option<Vec<u8>> {
    let f = std::fs::File::open(dev).ok();
    move |at, n| {
        let mut b = vec![0u8; n];
        f.as_ref()?.read_exact_at(&mut b, at).ok()?;
        Some(b)
    }
}

// ------------------------------------------------------------------ whose journal it is

fn notes() -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(&read(NOTES)).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

fn note(id: &str, l: Option<&Left>) {
    let mut n = notes();
    let had = n.clone();
    match l {
        Some(l) => drop(n.insert(id.into(), json!({ "opened": l.opened }))),
        None => drop(n.remove(id)),
    }
    if n != had {
        let _ = etc::replace(Path::new(NOTES), &(Value::Object(n).to_string() + "\n"), 0o644);
    }
}

/// Did this Hearth itself open it last? Then what's left in its journal is ours to put right (the power went, or it was pulled out).
fn noted(n: &serde_json::Map<String, Value>, id: &str, l: &Left) -> bool {
    n.get(id).is_some_and(|v| v["opened"].as_u64() == Some(l.opened))
}

/// This one was closed properly.
pub fn closed(id: &str) {
    note(id, None);
}

/// Everything was closed properly: nothing is ours to put right any more (hearth-init, once the drives are closed).
pub fn all_closed() {
    let _ = std::fs::remove_file(NOTES);
}

// ------------------------------------------------------------------ opening one

/// How it was opened. `why` is said to the person when it's read-only and could have been otherwise.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Opened {
    pub read_only: bool,
    pub why: String,
}

pub const WHY_STICK: &str = "Hearth is running from the USB stick";
pub const WHY_ASLEEP: &str = "Windows is asleep on this PC (restart Windows to write here)";
pub const WHY_WINDOWS: &str = "Windows didn't close it properly (restart Windows to write here)";
pub const WHY_LEFT: &str = "another system didn't close it properly, or is asleep";
pub const WHY_UNKNOWN: &str = "Hearth can't tell whether it was closed properly";
pub const WHY_SYSTEM: &str = "another system is on it";

/// Read-only for real: these also leave a journal alone.
pub fn leave_alone(kind: &str) -> &'static str {
    match kind {
        "ext3" | "ext4" => "noload",
        "btrfs" => "rescue=nologreplay",
        "xfs" | "f2fs" => "norecovery",
        _ => "",
    }
}

fn mount(dev: &str, at: &str, kind: &str, ro: bool, options: &str) -> std::io::Result<()> {
    let c = |s: &str| CString::new(s).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput));
    let (d, t, k, o) = (c(dev)?, c(at)?, c(kind)?, c(options)?);
    let r = unsafe { libc::mount(d.as_ptr(), t.as_ptr(), k.as_ptr(), libc::MS_NOSUID | libc::MS_NODEV | if ro { libc::MS_RDONLY } else { 0 }, o.as_ptr().cast()) };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

fn read_only(dev: &str, at: &str, kind: &str, options: &str) -> std::io::Result<()> {
    let o: Vec<&str> = [options, leave_alone(kind)].into_iter().filter(|o| !o.is_empty()).collect();
    mount(dev, at, kind, true, &o.join(","))
}

fn close(at: &str) -> bool {
    CString::new(at).is_ok_and(|c| unsafe { libc::umount2(c.as_ptr(), 0) } == 0)
}

/// Another system's own drive: a Linux (its name file, also inside Btrfs' usual volumes and an image-based system's store), Windows.
pub fn a_system(at: &Path) -> bool {
    let linux = ["etc/os-release", "usr/lib/os-release", "ostree/repo", "state/deploy", "@/etc/os-release", "@/usr/lib/os-release", "@root/etc/os-release", "root/etc/os-release", "@rootfs/etc/os-release"];
    linux.iter().any(|f| std::fs::symlink_metadata(at.join(f)).is_ok()) || at.join("Windows/System32").is_dir()
}

/// Windows' memory put away on its drive: its own mark at the start of hiberfil.sys (Windows wipes it when it wakes up).
pub fn asleep(at: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 4];
    std::fs::File::open(at.join("hiberfil.sys")).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b.eq_ignore_ascii_case(b"hibr")
}

/// Is a Windows on one of the PC's inside drives asleep? It has all of the PC's Windows drives in its memory then, D: too.
/// Each drive is looked at once (read-only) until the PC is started again.
fn windows_asleep() -> bool {
    static SEEN: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    let at = "/run/hearth/look";
    let _ = std::fs::create_dir_all(at);
    let _ = std::fs::set_permissions(at, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let mut any = false;
    for e in std::fs::read_dir("/sys/class/block").into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if on_usb(&n) || ["loop", "ram", "zram", "ublk", "sr"].iter().any(|p| n.starts_with(p)) {
            continue;
        }
        let dev = format!("/dev/{n}");
        let key = format!("{n} {}", line(&disk_of(&n)));
        if !seen.contains_key(&key) {
            if look_at(&dev)(3, 8).as_deref() != Some(b"NTFS    ") {
                continue;
            }
            // (one that's open for writing now was looked at when it was opened)
            let is = !drives::is_open(&dev) && read_only(&dev, at, "ntfs3", "").is_ok() && {
                let is = asleep(Path::new(at));
                close(at);
                is
            };
            seen.insert(key.clone(), is);
        }
        any |= seen[&key];
    }
    any
}

/// Opens a drive's file system at a folder. `options`: whose files they are; `asked`: read-only was asked for; `by_hand`: a person
/// asked for this very drive (with an administrator's password for one inside the PC), so that another system is on it doesn't
/// keep it read-only.
pub fn open(dev: &str, kind: &str, id: &str, at: &str, options: &str, asked: bool, by_hand: bool) -> Result<Opened, String> {
    let words = |e: std::io::Error| e.to_string();
    let name = dev.trim_start_matches("/dev/");
    if from_stick() && !locked(name) {
        let disk = disk_of(name);
        let ours = slots::our_disk().unwrap_or_default();
        // Not locked yet, or it can't be: it isn't opened at all.
        if to_lock(&disk, &ours, "") && sys(&disk, "ro") != "1" {
            lock_others();
            if !locked(name) {
                return Err("it couldn't be locked: it stays closed while Hearth runs from the USB stick".into());
            }
        }
    }
    // From the stick no mirror is put together, not even to look: its drives stay closed.
    if from_stick() && several(kind, &look_at(dev)) {
        return Err("it's one of several drives that belong together (a mirror): they stay closed while Hearth runs from the USB stick".into());
    }
    let ro = |why: &str| read_only(dev, at, kind, options).map(|()| Opened { read_only: true, why: why.into() }).map_err(words);
    if locked(name) {
        return ro(WHY_STICK);
    }
    if asked || kind == "iso9660" || sys(name, "ro") == "1" {
        return ro("");
    }
    let get = look_at(dev);
    let was = left(kind, &get);
    match &was {
        None => return ro(WHY_UNKNOWN),
        Some(l) if !l.clean && (kind == "ntfs3" || !noted(&notes(), id, l)) => return ro(if kind == "ntfs3" { WHY_WINDOWS } else { WHY_LEFT }),
        _ => {}
    }
    if kind == "ntfs3" && !on_usb(name) && windows_asleep() {
        return ro(WHY_ASLEEP);
    }
    if matches!(kind, "ext3" | "ext4" | "btrfs" | "xfs" | "ntfs3") && was.as_ref().is_some_and(|l| l.clean) {
        // What's on it, looked at read-only first.
        read_only(dev, at, kind, options).map_err(words)?;
        let here = Path::new(at);
        let why = if kind == "ntfs3" && asleep(here) { WHY_ASLEEP } else if !by_hand && a_system(here) { WHY_SYSTEM } else { "" };
        if !why.is_empty() {
            return Ok(Opened { read_only: true, why: why.into() });
        }
        if !close(at) {
            return Ok(Opened { read_only: true, why: String::new() });
        }
    }
    match mount(dev, at, kind, false, options) {
        Ok(()) => {
            if matches!(kind, "ext3" | "ext4" | "btrfs") {
                note(id, left(kind, &get).as_ref());
            }
            Ok(Opened { read_only: false, why: String::new() })
        }
        Err(e) => {
            let e = words(e);
            read_only(dev, at, kind, options).map(|()| Opened { read_only: true, why: format!("it couldn't be opened for writing ({e})") }).map_err(words)
        }
    }
}

/// Partitions that aren't for people's files, on a drive inside the PC: start-up partitions, Windows' reserved and recovery ones.
/// They're never opened (opening a start-up partition for writing marks it as in use).
pub fn not_for_people(dev: &str) -> bool {
    let name = dev.trim_start_matches("/dev/");
    let number: u32 = sys(name, "partition").parse().unwrap_or(0);
    let disk = disk_of(name);
    if number == 0 || on_usb(&disk) {
        return false;
    }
    std::fs::File::open(format!("/dev/{disk}")).ok().and_then(|f| gpt::Gpt::read(&f).ok()).and_then(|g| g.parts().into_iter().find(|p| p.number == number)).is_some_and(|p| a_systems_own(&p.kind))
}

pub fn a_systems_own(kind: &str) -> bool {
    ["C12A7328-F81F-11D2-BA4B-00A0C93EC93B", "E3C9E316-0B5C-4DB8-817D-F92DF00215AE", "DE94BBA4-06D1-4D40-A16A-BFD50179D6AC", "BC13C2FF-59E6-4262-A352-B275FD6F7172", "0657FD6D-A4AB-43C4-84E5-0933C84B4F4F"].iter().any(|k| kind.eq_ignore_ascii_case(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drive_isnt_locked_again_under_the_installer() {
        // One looks (reads who's installing, then locks); the other says it's installing, then unlocks. Whatever the timing, it ends unlocked.
        let d = std::env::temp_dir().join(format!("hearth-turn-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (file, busy, lock) = (d.join("turn"), d.join("busy"), d.join("locked"));
        for n in 0..40 {
            let _ = std::fs::remove_file(&busy);
            let look = {
                let (file, busy, lock) = (file.clone(), busy.clone(), lock.clone());
                std::thread::spawn(move || {
                    let _turn = turn(&file).unwrap();
                    let installing = busy.exists();
                    std::thread::sleep(std::time::Duration::from_millis(4));
                    if !installing { std::fs::write(&lock, "1").unwrap(); }
                })
            };
            std::thread::sleep(std::time::Duration::from_micros(n * 100));
            std::fs::write(&busy, "x").unwrap();
            { let _turn = turn(&file).unwrap(); let _ = std::fs::remove_file(&lock); }
            look.join().unwrap();
            assert!(!lock.exists(), "locked again, try {n}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn everything_but_the_stick_is_locked() {
        assert!(["nvme0n1", "mmcblk0", "md127", "dm-0", "sdb"].iter().all(|d| to_lock(d, "sda", "")));
        assert!(!to_lock("sda", "sda", ""), "the stick itself");
        assert!(!to_lock("nvme0n1", "sda", "nvme0n1") && to_lock("nvme1n1", "sda", "nvme0n1"), "only the one being installed on");
        assert!(!to_lock("loop0", "sda", "") && !to_lock("zram0", "sda", ""));
        assert!(is_stick("ro hearth.stick=1 quiet", false, true, false) && is_stick("ro", true, true, false) && is_stick("ro", false, false, true));
        assert!(!is_stick("ro hearth.slot=a", false, true, true), "an installed Hearth on a USB drive is just that");
    }

    fn from(b: Vec<u8>) -> impl Fn(u64, usize) -> Option<Vec<u8>> {
        move |at, n| b.get(at as usize..at as usize + n).map(<[u8]>::to_vec)
    }

    #[test]
    fn a_mirror_is_known_by_its_first_blocks() {
        let one = |n: u64| {
            let mut b = vec![0u8; 0x11000];
            b[0x10088..0x10090].copy_from_slice(&n.to_le_bytes());
            b
        };
        assert!(!several("btrfs", &from(one(1))) && several("btrfs", &from(one(2))));
        assert!(several("btrfs", &from(vec![0u8; 100])), "it can't be read: left closed");
        assert!(!several("ext4", &from(one(2))));
    }

    #[test]
    fn a_linux_drive_with_a_journal_to_play_back_is_seen() {
        let mut b = vec![0u8; 8192];
        b[1024 + 0x3A] = 1;
        b[1024 + 0x2C] = 7;
        assert_eq!(left("ext4", &from(b.clone())), Some(Left { clean: true, opened: 7 }));
        b[1024 + 0x60] = 0x42 | 4;
        let l = left("ext4", &from(b.clone())).unwrap();
        assert!(!l.clean);
        // ours: opened by this Hearth, and nobody else since
        let n = json!({"x": {"opened": 7}}).as_object().unwrap().clone();
        assert!(noted(&n, "x", &l) && !noted(&n, "y", &l) && !noted(&n, "x", &Left { opened: 8, ..l }));
        b[1024 + 0x60] = 0x42;
        b[1024 + 0x3A] = 3;
        assert!(!left("ext4", &from(b)).unwrap().clean, "one with faults on it");
        assert_eq!(left("ext4", &from(vec![])), None);
        let mut b = vec![0u8; 0x12000];
        assert!(left("btrfs", &from(b.clone())).unwrap().clean);
        b[0x10060] = 1;
        assert!(!left("btrfs", &from(b)).unwrap().clean);
    }

    /// A little NTFS: the start sector, $LogFile's and $Volume's records, and the log's first page.
    fn ntfs(dirty: bool, log: Option<(u16, u16)>) -> Vec<u8> {
        let mut b = vec![0u8; 0x20000];
        b[3..11].copy_from_slice(b"NTFS    ");
        b[11..13].copy_from_slice(&512u16.to_le_bytes());
        b[13] = 8;
        b[48] = 4; // the MFT at cluster 4
        b[64] = 0xF6; // records of 1024 bytes
        let record = |b: &mut Vec<u8>, n: usize, attr: &[u8]| {
            let r = 4 * 4096 + n * 1024;
            b[r..r + 4].copy_from_slice(b"FILE");
            b[r + 4..r + 6].copy_from_slice(&48u16.to_le_bytes());
            b[r + 6..r + 8].copy_from_slice(&3u16.to_le_bytes());
            b[r + 20..r + 22].copy_from_slice(&56u16.to_le_bytes());
            b[r + 56..r + 56 + attr.len()].copy_from_slice(attr);
            b[r + 56 + attr.len()..r + 60 + attr.len()].fill(0xFF);
        };
        let mut v = vec![0u8; 40];
        v[0] = 0x70;
        v[4] = 40;
        v[20] = 24;
        v[24 + 10] = dirty as u8;
        record(&mut b, 3, &v);
        let mut d = vec![0u8; 72];
        d[0] = 0x80;
        d[4] = 72;
        d[8] = 1;
        d[32] = 64;
        d[64..67].copy_from_slice(&[0x11, 4, 16]); // 4 clusters, from cluster 16
        record(&mut b, 2, &d);
        let at = 16 * 4096;
        b[at..at + 0x4000].fill(0xFF);
        if let Some((clients, flags)) = log {
            b[at..at + 4096].fill(0);
            b[at..at + 4].copy_from_slice(b"RSTR");
            b[at + 4] = 30;
            b[at + 6] = 9;
            b[at + 24] = 48;
            b[at + 48 + 12..at + 48 + 14].copy_from_slice(&clients.to_le_bytes());
            b[at + 48 + 14..at + 48 + 16].copy_from_slice(&flags.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_windows_drive_that_was_not_let_go_is_seen() {
        let clean = |b| left("ntfs3", &from(b)).map(|l| l.clean);
        assert_eq!(clean(ntfs(false, None)), Some(true), "a log that's empty");
        assert_eq!(clean(ntfs(false, Some((0xFFFF, 0)))), Some(true));
        assert_eq!(clean(ntfs(false, Some((0, 2)))), Some(true));
        assert_eq!(clean(ntfs(false, Some((0, 0)))), Some(false), "still in use");
        assert_eq!(clean(ntfs(true, None)), Some(false), "marked dirty");
        assert_eq!(clean(vec![0; 512]), None);
    }

    #[test]
    fn f2fs_says_how_it_was_left_and_xfs_cannot() {
        let mut b = vec![0u8; 4096 * 16];
        b[1024..1028].copy_from_slice(&0xF2F5_2010u32.to_le_bytes());
        b[1024 + 16] = 12;
        b[1024 + 20] = 3;
        b[1024 + 76] = 2;
        let clean = |b: &Vec<u8>| left("f2fs", &from(b.clone())).map(|l| l.clean);
        (b[2 * 4096], b[2 * 4096 + 132]) = (5, 1);
        (b[10 * 4096], b[10 * 4096 + 132]) = (4, 0);
        assert_eq!(clean(&b), Some(true), "the newer one counts");
        b[10 * 4096] = 6;
        assert_eq!(clean(&b), Some(false));
        assert_eq!(left("f2fs", &from(vec![0; 8192])), None);
        assert_eq!(left("xfs", &from(b)), None, "opened read-only");
    }

    #[test]
    fn another_system_and_a_sleeping_windows_are_known() {
        let d = std::env::temp_dir().join(format!("hearth-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Games")).unwrap();
        assert!(!a_system(&d) && !asleep(&d));
        std::fs::write(d.join("hiberfil.sys"), b"HIBR....").unwrap();
        assert!(asleep(&d));
        std::fs::write(d.join("hiberfil.sys"), [0u8; 64]).unwrap();
        assert!(!asleep(&d), "Windows woke up since");
        std::fs::create_dir_all(d.join("etc")).unwrap();
        std::os::unix::fs::symlink("../usr/lib/os-release", d.join("etc/os-release")).unwrap();
        assert!(a_system(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn read_only_leaves_journals_alone_and_start_up_partitions_stay_closed() {
        assert_eq!((leave_alone("ext4"), leave_alone("btrfs"), leave_alone("vfat")), ("noload", "rescue=nologreplay", ""));
        assert!(a_systems_own("c12a7328-f81f-11d2-ba4b-00a0c93ec93b") && !a_systems_own("EBD0A0A2-B9E5-4433-87C0-68B6B72699C7"));
    }
}
