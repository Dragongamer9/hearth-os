//! Drive letters, the Windows way, by the same rules and in the same file as the Debian edition's
//! hearth_drive_letters.py (hosts/linux/desktop/shell): C: is always Hearth and never stored; every other drive (by
//! its file system's UUID, "uuid:<as lsblk shows it>") gets the next free letter from D: to Y: the first time it's
//! seen (Z: is how Windows apps see the whole system); once a drive has a letter it keeps it, unplugged too, and a
//! letter never moves to another drive by itself. Kept in ~/.config/hearth/drive-letters.json
//! (Users\<you>\AppData\Roaming\hearth), {"version": 1, "drives": {key: {letter, name, path, kind, since}}}, written
//! whole and safely (.bak beside it) and only when a drive is new or its place changed; a file that can't be read is
//! put back from its .bak, or kept aside as .broken-<time> (never written over).
//!
//! Each drive is opened at /run/media/<you>/<letter>; the drives there now are listed in /run/hearth/drives.json.

use std::path::{Path, PathBuf};

use crate::keep;

/// A filesystem found on a partition or disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub kind: &'static str,
    /// Stays the same for this filesystem (its UUID or serial number).
    pub id: String,
    pub label: String,
}

fn at(b: &[u8], from: usize, len: usize) -> Option<&[u8]> {
    b.get(from..from + len)
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches(['\0', ' ']).trim().to_string()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A UUID as lsblk shows it: 8-4-4-4-12, lower case.
fn dashed(b: &[u8]) -> String {
    let h = hex(b);
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// A FAT or exFAT serial number as lsblk shows it: XXXX-XXXX.
fn serial(b: &[u8]) -> String {
    let h = hex(b).to_uppercase();
    format!("{}-{}", &h[0..4], &h[4..8])
}

/// Reads what kind of filesystem the first 72 KiB of a disk hold (no C library: the superblocks, read here).
pub fn probe(b: &[u8]) -> Option<Found> {
    // ext2/3/4: magic 0xEF53 at 1080
    if at(b, 1080, 2) == Some(&[0x53, 0xEF]) {
        return Some(Found { kind: "ext4", id: dashed(at(b, 1128, 16)?), label: text(at(b, 1144, 16)?) });
    }
    // NTFS, exFAT: their names at 3
    if at(b, 3, 8) == Some(b"NTFS    ") {
        let mut s = at(b, 72, 8)?.to_vec();
        s.reverse();
        return Some(Found { kind: "ntfs3", id: hex(&s).to_uppercase(), label: String::new() });
    }
    if at(b, 3, 8) == Some(b"EXFAT   ") {
        let mut s = at(b, 100, 4)?.to_vec();
        s.reverse();
        return Some(Found { kind: "exfat", id: serial(&s), label: String::new() });
    }
    // FAT32 (82) or FAT12/16 (54), with the boot sector's signature
    if at(b, 510, 2) == Some(&[0x55, 0xAA]) {
        if at(b, 82, 5) == Some(b"FAT32") {
            let mut s = at(b, 67, 4)?.to_vec();
            s.reverse();
            return Some(Found { kind: "vfat", id: serial(&s), label: text(at(b, 71, 11)?) });
        }
        if at(b, 54, 3) == Some(b"FAT") {
            let mut s = at(b, 39, 4)?.to_vec();
            s.reverse();
            return Some(Found { kind: "vfat", id: serial(&s), label: text(at(b, 43, 11)?) });
        }
    }
    // btrfs at 64 KiB
    if at(b, 0x10040, 8) == Some(b"_BHRfS_M") {
        return Some(Found { kind: "btrfs", id: dashed(at(b, 0x10020, 16)?), label: text(at(b, 0x1012b, 64)?) });
    }
    // a CD or DVD (ISO 9660)
    if at(b, 0x8001, 5) == Some(b"CD001") {
        let label = text(at(b, 0x8028, 32)?);
        return Some(Found { kind: "iso9660", id: format!("iso-{}", text(at(b, 0x832d, 16)?)), label });
    }
    None
}

pub const LETTERS: &str = "DEFGHIJKLMNOPQRSTUVWXY";

/// The remembered letters (drive-letters.json's "drives").
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Letters {
    pub drives: serde_json::Map<String, serde_json::Value>,
    /// Anything else in the file, kept as it was.
    pub rest: serde_json::Map<String, serde_json::Value>,
}

fn valid(t: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    match serde_json::from_str::<serde_json::Value>(t) {
        Ok(serde_json::Value::Object(m)) => Some(m),
        _ => None,
    }
}

impl Letters {
    pub fn file(home: &Path) -> PathBuf {
        home.join(".config/hearth/drive-letters.json")
    }

    /// Missing: none yet. Damaged: put back from .bak; with no good .bak it's kept aside (.broken-<time>) and the
    /// letters start again from what's seen next.
    pub fn load(file: &Path) -> (Letters, Option<String>) {
        let bak = PathBuf::from(format!("{}.bak", file.display()));
        let from = |m: serde_json::Map<String, serde_json::Value>| {
            let mut rest = m;
            let drives = match rest.remove("drives") {
                Some(serde_json::Value::Object(d)) => d
                    .into_iter()
                    .filter(|(_, v)| v.get("letter").and_then(|l| l.as_str()).is_some_and(|l| l.len() == 1 && LETTERS.contains(&l.to_uppercase())))
                    .collect(),
                _ => Default::default(),
            };
            Letters { drives, rest }
        };
        let Ok(t) = std::fs::read_to_string(file) else { return (Letters::default(), None) };
        if let Some(m) = valid(&t) {
            return (from(m), None);
        }
        if let Some(m) = std::fs::read_to_string(&bak).ok().and_then(|t| valid(&t)) {
            let _ = std::fs::copy(&bak, file);
            return (from(m), Some(format!("{} couldn't be read: put back from its .bak", file.display())));
        }
        let kept = format!("{}.broken-{}", file.display(), now());
        let _ = std::fs::rename(file, &kept);
        (Letters::default(), Some(format!("{} couldn't be read: kept aside as {kept}, the letters start again", file.display())))
    }

    pub fn text(&self) -> String {
        let mut m = self.rest.clone();
        m.insert("drives".into(), serde_json::Value::Object(self.drives.clone()));
        m.entry("version").or_insert(1.into());
        serde_json::to_string_pretty(&serde_json::Value::Object(m)).unwrap_or_default() + "\n"
    }

    /// Written whole: the old file becomes the .bak, the new one is written beside it and moved over.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(d) = file.parent() {
            std::fs::create_dir_all(d)?;
        }
        if file.exists() {
            std::fs::copy(file, format!("{}.bak", file.display()))?;
        }
        let tmp = PathBuf::from(format!("{}.tmp", file.display()));
        std::fs::write(&tmp, self.text())?;
        std::fs::rename(&tmp, file)?;
        unsafe { libc::sync() };
        Ok(())
    }

    pub fn letter_of(&self, key: &str) -> Option<char> {
        self.drives.get(key)?.get("letter")?.as_str()?.chars().next()
    }

    /// This drive's letter: the one it has, else the next free one (D: to Y:) given to it now. Returns the letter
    /// (None when every one is taken) and whether the file changed (a new drive, or its place moved).
    pub fn assign(&mut self, key: &str, name: &str, path: &str, kind: &str) -> (Option<char>, bool) {
        if let Some(l) = self.letter_of(key) {
            let entry = self.drives.get_mut(key).and_then(|v| v.as_object_mut());
            if let Some(e) = entry {
                if !path.is_empty() && e.get("path").and_then(|p| p.as_str()) != Some(path) {
                    e.insert("path".into(), path.into());
                    return (Some(l), true);
                }
            }
            return (Some(l), false);
        }
        let taken: Vec<char> = self.drives.keys().filter_map(|k| self.letter_of(k)).collect();
        let Some(free) = LETTERS.chars().find(|c| !taken.contains(c)) else { return (None, false) };
        self.drives.insert(key.to_string(), serde_json::json!({"letter": free.to_string(), "name": name, "path": path, "kind": kind, "since": now()}));
        (Some(free), true)
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A drive that's mounted now.
#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    pub letter: char,
    pub dev: String,
    /// The file system (vfat, ext4...).
    pub kind: &'static str,
    /// usb, sd, optical or drive (kind_of).
    pub cat: &'static str,
    pub id: String,
    /// What its letter is kept by (letter_key).
    pub key: String,
    pub label: String,
    pub path: PathBuf,
    pub read_only: bool,
    /// Why it's read-only, when it could have been otherwise (keep.rs).
    pub why: String,
}

/// The partitions and disks that may be drives: everything in /sys/class/block but Hearth's own partitions
/// (HEARTH-*), the disk Hearth started from, loop and RAM devices, and the devices named in `skip`.
pub fn candidates(skip: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/class/block") else { return v };
    let mut hearth_disks = Vec::new();
    let mut all = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let uevent = std::fs::read_to_string(e.path().join("uevent")).unwrap_or_default();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") || name.starts_with("ublk") {
            continue;
        }
        let partition = e.path().join("partition").exists();
        if uevent.lines().any(|l| l.starts_with("PARTNAME=HEARTH-")) {
            // its disk is Hearth's (C:)
            if let Ok(real) = std::fs::canonicalize(e.path()) {
                if let Some(parent) = real.parent().and_then(|p| p.file_name()) {
                    hearth_disks.push(parent.to_string_lossy().to_string());
                }
            }
            continue;
        }
        all.push((name, partition));
    }
    // The disk Hearth is being installed on (install.rs) is the installer's alone.
    let busy = std::fs::read_to_string(crate::install::BUSY).unwrap_or_default().trim().to_string();
    for (name, partition) in all {
        let dev = format!("/dev/{name}");
        if !busy.is_empty() && name.starts_with(&busy) {
            continue;
        }
        if hearth_disks.contains(&name) || skip.contains(&dev) {
            continue;
        }
        if !partition {
            // a whole disk: only when it has no partitions of its own (a stick formatted without a table)
            let has_parts = std::fs::read_dir(format!("/sys/class/block/{name}")).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with(&name))).unwrap_or(false);
            if has_parts {
                continue;
            }
        } else if let Ok(real) = std::fs::canonicalize(format!("/sys/class/block/{name}")) {
            if let Some(parent) = real.parent().and_then(|p| p.file_name()) {
                if hearth_disks.contains(&parent.to_string_lossy().to_string()) {
                    continue;
                }
            }
        }
        v.push(dev);
    }
    v.sort();
    v
}

/// What kind of drive a device is, as Hearth Files names them: sd, optical, usb (removable) or drive.
pub fn kind_of(dev: &str) -> &'static str {
    let name = dev.trim_start_matches("/dev/");
    if name.starts_with("mmcblk") {
        return "sd";
    }
    if name.starts_with("sr") {
        return "optical";
    }
    // a partition's disk says whether it's removable
    let disk = std::fs::canonicalize(format!("/sys/class/block/{name}"))
        .ok()
        .and_then(|p| if p.join("partition").exists() { p.parent().map(|q| q.to_path_buf()) } else { Some(p) });
    let removable = disk.map(|d| std::fs::read_to_string(d.join("removable")).unwrap_or_default().trim() == "1").unwrap_or(false);
    if removable { "usb" } else { "drive" }
}

pub fn read_start(dev: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(dev).ok()?;
    let mut b = vec![0u8; 72 * 1024];
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => break,
        }
    }
    b.truncate(n);
    Some(b)
}

/// A memory card in the PC's own reader (a handheld's microSD card), not storage that's built in the same way.
pub fn is_card(dev: &str) -> bool {
    let name = dev.trim_start_matches("/dev/");
    name.starts_with("mmcblk") && name.contains('p') && std::fs::read_to_string(format!("/sys/class/block/{name}/../device/type")).is_ok_and(|t| t.trim() == "SD")
}

/// Whether a drive that was just opened is given to Steam (hearth-game-card): a card, and one that can be written to. From the USB
/// stick every drive of the PC is opened read-only, so nothing is.
pub fn for_steam(d: &Drive, card: bool) -> bool {
    card && !d.read_only
}

/// How a file system is opened for a person. Windows' and cameras' file systems don't know Linux's owners, so everything
/// on them is that person's (others may read); Linux's own keep the owners written on them.
pub fn mount_options(kind: &str, uid: u32, gid: u32) -> String {
    match kind {
        "vfat" => format!("uid={uid},gid={gid},fmask=0133,dmask=0022,utf8=1,flush"),
        "exfat" | "ntfs3" => format!("uid={uid},gid={gid},fmask=0133,dmask=0022"),
        "udf" | "iso9660" => format!("uid={uid},gid={gid}"),
        _ => String::new(),
    }
}

/// The devices one Btrfs is on, this one too (one alone is the usual). Nothing when it holds no open Btrfs.
pub fn btrfs_with(name: &str) -> Vec<String> {
    let names = |p: &Path| -> Vec<String> { std::fs::read_dir(p.join("devices")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect() };
    std::fs::read_dir("/sys/fs/btrfs").into_iter().flatten().flatten().map(|e| names(&e.path())).find(|v| v.iter().any(|n| n == name)).unwrap_or_default()
}

/// Where a device is open, from /proc/self/mountinfo: by its number ("8:1"); Btrfs says a number of its own there, so by the
/// name of a device it's on (`with`: btrfs_with).
pub fn open_at(info: &str, number: &str, with: &[String]) -> Vec<String> {
    info.lines().filter_map(|l| {
        let (first, second) = l.split_once(" - ")?;
        let f: Vec<&str> = first.split(' ').collect();
        let mut s = second.split(' ');
        let mut by_name = || s.next() == Some("btrfs") && s.next().is_some_and(|d| {
            let real = std::fs::canonicalize(d).unwrap_or(d.into());
            with.iter().any(|w| real == Path::new("/dev").join(w))
        });
        (!number.is_empty() && f.get(2) == Some(&number) || by_name()).then(|| f.get(4).unwrap_or(&"").to_string())
    }).collect()
}

/// A drive that has its own fixed place on this PC (Home server's "Add a drive"): a line of /etc/fstab.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub options: String,
}

/// The drives /etc/fstab gives a place under /var/mnt or /mnt, as Hearth OS on Debian writes them. Everything else in it is left alone:
/// this system's own places aren't fstab's to change. systemd's own words (x-systemd...) and nofail say nothing to `mount`.
pub fn kept(fstab: &str) -> Vec<Kept> {
    fstab.lines().map(str::trim).filter(|l| !l.starts_with('#')).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        let (source, target) = (f.first()?.to_string(), f.get(1)?.trim_end_matches('/').replace("\\040", " "));
        let inside = target.strip_prefix("/var/mnt/").or_else(|| target.strip_prefix("/mnt/"))?;
        if inside.is_empty() || inside.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
            return None;
        }
        let options: Vec<&str> = f.get(3).unwrap_or(&"defaults").split(',').filter(|o| !o.starts_with("x-") && !matches!(*o, "nofail" | "auto" | "_netdev" | "defaults")).collect();
        if options.contains(&"noauto") {
            return None;
        }
        Some(Kept { source, target, kind: f.get(2).unwrap_or(&"auto").to_string(), options: options.join(",") })
    }).collect()
}

/// Is a device open somewhere now?
pub fn is_open(dev: &str) -> bool {
    let name = dev.trim_start_matches("/dev/");
    let number = std::fs::read_to_string(format!("/sys/class/block/{name}/dev")).unwrap_or_default();
    !open_at(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default(), number.trim(), &btrfs_with(name)).is_empty()
}

/// How much has been written to a device since the PC started (sectors): says whether it changed without reading it.
pub fn written(dev: &str) -> u64 {
    std::fs::read_to_string(format!("/sys/class/block/{}/stat", dev.trim_start_matches("/dev/"))).unwrap_or_default().split_whitespace().nth(6).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The disks hearth-sys is formatting now (names, one a line): they're left alone until it's done.
pub const BUSY: &str = "/run/hearth/drives-busy";
pub fn busy(list: &str, dev: &str) -> bool {
    let name = dev.trim_start_matches("/dev/");
    list.lines().map(str::trim).filter(|l| !l.is_empty()).any(|d| name.strip_prefix(d).is_some_and(|rest| rest.is_empty() || rest.trim_start_matches('p').bytes().all(|b| b.is_ascii_digit())))
}

/// What a drive's letter is kept by: its file system's number. Two drives can have the same one (a drive that was copied whole, or two
/// Windows drives made in the same moment): the one that comes second goes by its own serial number as well, or they'd have one letter
/// and one folder, and one would hide the other.
pub fn letter_key(id: &str, dev: &str, here: &[Drive]) -> String {
    let key = format!("uuid:{id}");
    if !here.iter().any(|d| d.key == key && d.dev != dev) {
        return key;
    }
    let name = dev.trim_start_matches("/dev/");
    let disk = keep::disk_of(name);
    let read = |f: &str| std::fs::read_to_string(format!("/sys/class/block/{f}")).unwrap_or_default().trim().to_string();
    let serial = ["device/serial", "device/wwid", "wwid"].iter().map(|f| read(&format!("{disk}/{f}"))).find(|s| !s.is_empty()).unwrap_or(disk);
    format!("{key}@{}-{}", serial.split_whitespace().collect::<Vec<_>>().join("_"), read(&format!("{name}/partition")))
}

/// Mounts `dev` as its letter, for the person whose PC it is: writable, or read-only for a locked SD card, a CD, or a drive
/// that has to stay as it is (keep.rs).
pub fn attach(dev: &str, f: &Found, key: &str, letter: char, media: &Path, uid: u32, gid: u32) -> Result<Drive, String> {
    let dir = media.join(letter.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let o = keep::open(dev, f.kind, &f.id, &dir.to_string_lossy(), &mount_options(f.kind, uid, gid), false, false).map_err(|e| {
        let _ = std::fs::remove_dir(&dir);
        format!("couldn't open {dev} ({}): {e}", f.kind)
    })?;
    Ok(Drive { letter, dev: dev.to_string(), kind: f.kind, cat: kind_of(dev), id: f.id.clone(), key: key.into(), label: f.label.clone(), path: dir, read_only: o.read_only, why: o.why })
}

pub fn detach(d: &Drive) {
    let c = std::ffi::CString::new(d.path.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        libc::umount2(c.as_ptr(), libc::MNT_DETACH);
    }
    let _ = std::fs::remove_dir(&d.path);
}

/// Takes the drives that were pulled out of `here`; they're the caller's to detach. (A stick pulled out without Eject stayed open:
/// it was in Files for ever, under another letter, and the next stick, given the same device name, was never opened.)
pub fn gone(here: &mut Vec<Drive>, found: &[String], formatting: &str) -> Vec<Drive> {
    let (stay, left) = std::mem::take(here).into_iter().partition(|d| found.contains(&d.dev) || busy(formatting, &d.dev));
    *here = stay;
    left
}

/// The list for Hearth Files and Mantel.
pub fn list_json(drives: &[Drive]) -> String {
    let items: Vec<serde_json::Value> = drives
        .iter()
        .map(|d| {
            serde_json::json!({"letter": d.letter.to_string(), "key": d.key, "name": d.label, "path": d.path,
                "device": d.dev, "fs": d.kind, "cat": d.cat, "readOnly": d.read_only, "why": d.why})
        })
        .collect();
    serde_json::to_string_pretty(&items).unwrap_or_default() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_btrfs_drive_is_seen_as_open() {
        let t = "40 30 0:52 / /run/media/chris/E rw,nosuid shared:9 - btrfs /dev/sdb1 rw\n41 30 8:1 / /run/media/chris/D rw - vfat /dev/sda1 rw\n";
        assert_eq!(open_at(t, "8:17", &["sdb1".into()]), ["/run/media/chris/E"]);
        assert_eq!(open_at(t, "8:33", &["sdc1".into(), "sdb1".into()]), ["/run/media/chris/E"], "one of the two it's on");
        assert!(open_at(t, "8:17", &[]).is_empty());
        assert_eq!(open_at(t, "8:1", &[]), ["/run/media/chris/D"]);
        assert!(open_at(t, "", &[]).is_empty());
    }

    #[test]
    fn letters_start_at_d_stay_with_their_drive_and_never_move() {
        let mut l = Letters::default();
        assert_eq!(l.assign("uuid:stick", "USB STICK", "/run/media/D", "usb"), (Some('D'), true));
        assert_eq!(l.assign("uuid:card", "SD", "/run/media/E", "sd"), (Some('E'), true));
        // the stick again: still D, nothing written
        assert_eq!(l.assign("uuid:stick", "USB STICK", "/run/media/D", "usb"), (Some('D'), false));
        // a new drive while both are unplugged still gets F: D and E stay theirs
        assert_eq!(l.assign("uuid:new", "", "/run/media/F", "drive"), (Some('F'), true));
        for i in 0..19 {
            l.assign(&format!("uuid:{i}"), "", "", "drive");
        }
        assert_eq!(l.assign("uuid:one-too-many", "", "", "drive"), (None, false), "Z: is never given");
        assert!(!l.drives.values().any(|v| v["letter"] == "Z" || v["letter"] == "C"));
        let d = std::env::temp_dir().join(format!("hearth-drives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = Letters::file(&d);
        l.save(&f).unwrap();
        let (back, said) = Letters::load(&f);
        assert_eq!((back.drives.clone(), said), (l.drives.clone(), None));
        assert_eq!(serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&f).unwrap()).unwrap()["version"], 1);
        // damaged: put back from the .bak
        l.save(&f).unwrap();
        std::fs::write(&f, "{ broken").unwrap();
        let (back, said) = Letters::load(&f);
        assert_eq!(back.drives, l.drives);
        assert!(said.unwrap().contains(".bak"));
        // damaged with a damaged .bak: kept aside, never written over
        std::fs::write(&f, "{ broken").unwrap();
        std::fs::write(format!("{}.bak", f.display()), "nope").unwrap();
        let (back, said) = Letters::load(&f);
        assert!(back.drives.is_empty() && said.unwrap().contains(".broken-"));
        let kept: Vec<_> = std::fs::read_dir(f.parent().unwrap()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".broken-")).collect();
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), "{ broken");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_stick_is_the_persons_and_a_disk_being_formatted_is_left_alone() {
        for k in ["vfat", "exfat", "ntfs3"] {
            let o = mount_options(k, 1001, 1002);
            assert!(o.contains("uid=1001,gid=1002") && o.contains("dmask=0022") && o.contains("fmask=0133"), "{k}: {o}");
        }
        assert_eq!(mount_options("ext4", 1001, 1002), "", "Linux's own file systems keep their owners");
        assert!(busy("sdb\n", "/dev/sdb1") && busy("sdb", "/dev/sdb") && busy("nvme1n1", "/dev/nvme1n1p2") && busy("mmcblk0\n", "/dev/mmcblk0p1"));
        assert!(!busy("sdb", "/dev/sdba") && !busy("sdb", "/dev/sda1") && !busy("", "/dev/sda1"));
    }

    #[test]
    fn only_a_card_that_can_be_written_to_is_given_to_steam() {
        let d = |read_only| Drive { letter: 'E', dev: "/dev/mmcblk0p1".into(), kind: "ext4", cat: "sd", id: "1".into(), key: "uuid:1".into(), label: "USD00".into(), path: "/run/media/chris/E".into(), read_only, why: String::new() };
        assert!(for_steam(&d(false), true));
        assert!(!for_steam(&d(true), true), "locked, or opened from the stick");
        assert!(!for_steam(&d(false), false), "a USB stick or a disk isn't a handheld's card");
        assert!(!is_card("/dev/sda1") && !is_card("/dev/mmcblk0"));
    }

    #[test]
    fn a_stick_pulled_out_is_let_go() {
        let d = |dev: &str| Drive { letter: 'D', dev: dev.into(), kind: "vfat", cat: "usb", id: "1".into(), key: "uuid:1".into(), label: "HOLIDAY".into(), path: "/run/media/chris/D".into(), read_only: false, why: String::new() };
        let mut here = vec![d("/dev/sda1"), d("/dev/sdb1"), d("/dev/sdc1")];
        let left = gone(&mut here, &["/dev/sdb1".to_string()], "sdc\n");
        assert_eq!(left, vec![d("/dev/sda1")]);
        assert_eq!(here, vec![d("/dev/sdb1"), d("/dev/sdc1")], "one still in, and one whose partitions are being made anew");
    }

    #[test]
    fn two_drives_with_one_number_get_a_letter_each() {
        let d = Drive { letter: 'D', dev: "/dev/nvme0n1p3".into(), kind: "ntfs3", cat: "drive", id: "AB".into(), key: "uuid:AB".into(), label: String::new(), path: "/run/media/x/D".into(), read_only: true, why: String::new() };
        let here = [d];
        assert_eq!(letter_key("AB", "/dev/nvme0n1p3", &here), "uuid:AB", "the first keeps the letter it always had");
        assert_eq!(letter_key("CD", "/dev/sda1", &here), "uuid:CD");
        let second = letter_key("AB", "/dev/sda1", &here);
        assert!(second.starts_with("uuid:AB@"), "{second}");
        let mut l = Letters::default();
        assert_ne!(l.assign("uuid:AB", "", "", "drive").0, l.assign(&second, "", "", "drive").0);
    }

    #[test]
    fn filesystems_are_known_by_their_superblocks() {
        let mut b = vec![0u8; 72 * 1024];
        b[1080] = 0x53;
        b[1081] = 0xEF;
        b[1144..1150].copy_from_slice(b"GAMES2");
        let f = probe(&b).unwrap();
        assert_eq!((f.kind, f.label.as_str()), ("ext4", "GAMES2"));
        let mut b = vec![0u8; 72 * 1024];
        b[510] = 0x55;
        b[511] = 0xAA;
        b[82..87].copy_from_slice(b"FAT32");
        b[67..71].copy_from_slice(&[0x78, 0x56, 0x34, 0x12]);
        b[71..82].copy_from_slice(b"USB STICK  ");
        let f = probe(&b).unwrap();
        assert_eq!((f.kind, f.id.as_str(), f.label.as_str()), ("vfat", "1234-5678", "USB STICK"));
        assert_eq!(probe(&[0u8; 4096]), None);
    }

    #[test]
    fn a_home_servers_drives_come_back_to_their_place() {
        let t = "# what's here\nUUID=11aa-22 /var/mnt/Big btrfs defaults,nofail,noatime,compress=zstd:1,x-systemd.device-timeout=10s 0 0 # hearth-home-server\n\
                 UUID=33 /mnt/My\\040films ext4 defaults 0 2\nUUID=44 / btrfs defaults 0 0\nUUID=55 /var/mnt/../../etc ext4 defaults 0 0\n\
                 UUID=66 /var/mnt/ ext4 defaults 0 0\nUUID=77 /var/mnt/Later ext4 noauto 0 0\nbroken\n";
        let k = kept(t);
        assert_eq!(k, vec![
            Kept { source: "UUID=11aa-22".into(), target: "/var/mnt/Big".into(), kind: "btrfs".into(), options: "noatime,compress=zstd:1".into() },
            Kept { source: "UUID=33".into(), target: "/mnt/My films".into(), kind: "ext4".into(), options: String::new() },
        ]);
    }
}
