//! Drive letters, the Windows way: C: is Hearth, and every other disk you plug in (a USB stick, an SD card, another
//! drive) gets the next free letter, D: E: and on, mounted at /run/media/<letter>. The same disk gets the same letter
//! next time: the letters are remembered in ProgramData\Hearth\drives.json (/var/lib/hearth), written whole and
//! safely (a .bak beside it), and never saved over a file that couldn't be read.
//!
//! The drives there now are listed in /run/hearth/drives.json for Hearth Files and Mantel.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

/// Reads what kind of filesystem the first 72 KiB of a disk hold (no C library: the superblocks, read here).
pub fn probe(b: &[u8]) -> Option<Found> {
    // ext2/3/4: magic 0xEF53 at 1080
    if at(b, 1080, 2) == Some(&[0x53, 0xEF]) {
        return Some(Found { kind: "ext4", id: hex(at(b, 1128, 16)?), label: text(at(b, 1144, 16)?) });
    }
    // NTFS, exFAT: their names at 3
    if at(b, 3, 8) == Some(b"NTFS    ") {
        let mut s = at(b, 72, 8)?.to_vec();
        s.reverse();
        return Some(Found { kind: "ntfs3", id: hex(&s), label: String::new() });
    }
    if at(b, 3, 8) == Some(b"EXFAT   ") {
        let mut s = at(b, 100, 4)?.to_vec();
        s.reverse();
        return Some(Found { kind: "exfat", id: hex(&s), label: String::new() });
    }
    // FAT32 (82) or FAT12/16 (54), with the boot sector's signature
    if at(b, 510, 2) == Some(&[0x55, 0xAA]) {
        if at(b, 82, 5) == Some(b"FAT32") {
            let mut s = at(b, 67, 4)?.to_vec();
            s.reverse();
            return Some(Found { kind: "vfat", id: hex(&s), label: text(at(b, 71, 11)?) });
        }
        if at(b, 54, 3) == Some(b"FAT") {
            let mut s = at(b, 39, 4)?.to_vec();
            s.reverse();
            return Some(Found { kind: "vfat", id: hex(&s), label: text(at(b, 43, 11)?) });
        }
    }
    // btrfs at 64 KiB
    if at(b, 0x10040, 8) == Some(b"_BHRfS_M") {
        return Some(Found { kind: "btrfs", id: hex(at(b, 0x10020, 16)?), label: text(at(b, 0x1012b, 64)?) });
    }
    // a CD or DVD (ISO 9660)
    if at(b, 0x8001, 5) == Some(b"CD001") {
        let label = text(at(b, 0x8028, 32)?);
        return Some(Found { kind: "iso9660", id: format!("iso-{}", text(at(b, 0x832d, 16)?)), label });
    }
    None
}

/// The remembered letters: filesystem id to letter.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Letters {
    pub by_id: BTreeMap<String, char>,
    /// The file was there but couldn't be read: nothing is saved over it.
    pub broken: bool,
}

fn parse(t: &str) -> Option<BTreeMap<String, char>> {
    // { "id": "D", ... } — a flat object, read by hand (hearth-init has no JSON library)
    let t = t.trim().strip_prefix('{')?.strip_suffix('}')?;
    let mut m = BTreeMap::new();
    for part in t.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once(':')?;
        let k = k.trim().strip_prefix('"')?.strip_suffix('"')?;
        let v = v.trim().strip_prefix('"')?.strip_suffix('"')?;
        let c = v.chars().next().filter(|c| c.is_ascii_uppercase() && v.len() == 1)?;
        m.insert(k.to_string(), c);
    }
    Some(m)
}

impl Letters {
    pub fn load(dir: &Path) -> Letters {
        let main = dir.join("drives.json");
        let bak = dir.join("drives.json.bak");
        for f in [&main, &bak] {
            if let Ok(t) = std::fs::read_to_string(f) {
                if let Some(m) = parse(&t) {
                    return Letters { by_id: m, broken: false };
                }
            }
        }
        Letters { by_id: BTreeMap::new(), broken: main.exists() || bak.exists() }
    }

    pub fn text(&self) -> String {
        let parts: Vec<String> = self.by_id.iter().map(|(k, v)| format!("  \"{k}\": \"{v}\"")).collect();
        format!("{{\n{}\n}}\n", parts.join(",\n"))
    }

    /// Saved whole: the old file becomes the .bak, the new one is written beside it and moved over.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        if self.broken {
            return Err(std::io::Error::other("the drive letters' file couldn't be read, so it isn't saved over"));
        }
        std::fs::create_dir_all(dir)?;
        let main = dir.join("drives.json");
        if main.exists() {
            std::fs::copy(&main, dir.join("drives.json.bak"))?;
        }
        let tmp = dir.join(".drives.json.tmp");
        std::fs::write(&tmp, self.text())?;
        std::fs::rename(&tmp, &main)?;
        unsafe { libc::sync() };
        Ok(())
    }

    /// This filesystem's letter: the one it had before, else the first free one from D (C is Hearth). None when all
    /// 23 are taken.
    pub fn letter_for(&mut self, id: &str, in_use: &[char]) -> Option<(char, bool)> {
        if let Some(&c) = self.by_id.get(id) {
            if !in_use.contains(&c) {
                return Some((c, false));
            }
        }
        let taken: Vec<char> = self.by_id.values().copied().chain(in_use.iter().copied()).collect();
        let free = ('D'..='Z').find(|c| !taken.contains(c)).or_else(|| ('D'..='Z').find(|c| !in_use.contains(c)))?;
        // a letter remembered for a disk that isn't here may be given to this one (it's moved, like Windows does)
        self.by_id.retain(|_, v| *v != free);
        self.by_id.insert(id.to_string(), free);
        Some((free, true))
    }
}

/// A drive that's mounted now.
#[derive(Debug, Clone, PartialEq)]
pub struct Drive {
    pub letter: char,
    pub dev: String,
    pub kind: &'static str,
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub read_only: bool,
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
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") {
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
    for (name, partition) in all {
        let dev = format!("/dev/{name}");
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

fn mount(dev: &str, dir: &Path, kind: &str, flags: libc::c_ulong) -> std::io::Result<()> {
    let c = |s: &str| std::ffi::CString::new(s).unwrap();
    let (d, t, k) = (c(dev), c(&dir.to_string_lossy()), c(kind));
    let r = unsafe { libc::mount(d.as_ptr(), t.as_ptr(), k.as_ptr(), flags | libc::MS_NOSUID | libc::MS_NODEV, std::ptr::null()) };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Mounts `dev` as its letter (writable, else read-only for a locked SD card or a CD).
pub fn attach(dev: &str, f: &Found, letter: char, media: &Path) -> Result<Drive, String> {
    let dir = media.join(letter.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ro_kind = f.kind == "iso9660";
    let read_only = if !ro_kind && mount(dev, &dir, f.kind, 0).is_ok() {
        false
    } else {
        mount(dev, &dir, f.kind, libc::MS_RDONLY).map_err(|e| {
            let _ = std::fs::remove_dir(&dir);
            format!("couldn't open {dev} ({}): {e}", f.kind)
        })?;
        true
    };
    Ok(Drive { letter, dev: dev.to_string(), kind: f.kind, id: f.id.clone(), label: f.label.clone(), path: dir, read_only })
}

pub fn detach(d: &Drive) {
    let c = std::ffi::CString::new(d.path.to_string_lossy().as_bytes()).unwrap();
    unsafe {
        libc::umount2(c.as_ptr(), libc::MNT_DETACH);
    }
    let _ = std::fs::remove_dir(&d.path);
}

/// The list for Hearth Files and Mantel.
pub fn list_json(drives: &[Drive]) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let items: Vec<String> = drives
        .iter()
        .map(|d| {
            format!(
                "  {{\"letter\": \"{}:\", \"path\": \"{}\", \"label\": \"{}\", \"filesystem\": \"{}\", \"device\": \"{}\", \"readOnly\": {}}}",
                d.letter,
                esc(&d.path.to_string_lossy()),
                esc(&d.label),
                d.kind,
                d.dev,
                d.read_only
            )
        })
        .collect();
    format!("[\n{}\n]\n", items.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_start_at_d_and_stay_with_their_disk() {
        let mut l = Letters::default();
        assert_eq!(l.letter_for("stick", &[]), Some(('D', true)));
        assert_eq!(l.letter_for("card", &['D']), Some(('E', true)));
        // the stick again, alone: still D
        assert_eq!(l.letter_for("stick", &[]), Some(('D', false)));
        // a new disk while the card's away gets F (E stays the card's)
        assert_eq!(l.letter_for("new", &['D']), Some(('F', true)));
        let d = std::env::temp_dir().join(format!("hearth-drives-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        l.save(&d).unwrap();
        assert_eq!(Letters::load(&d).by_id, l.by_id);
        // a broken file isn't saved over (the .bak is used, and no save happens while both are broken)
        l.save(&d).unwrap();
        std::fs::write(d.join("drives.json"), "{ broken").unwrap();
        assert_eq!(Letters::load(&d).by_id, l.by_id, "read from the .bak");
        std::fs::write(d.join("drives.json.bak"), "nope").unwrap();
        let b = Letters::load(&d);
        assert!(b.broken);
        assert!(b.save(&d).is_err());
        assert_eq!(std::fs::read_to_string(d.join("drives.json")).unwrap(), "{ broken");
        std::fs::remove_dir_all(&d).unwrap();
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
        assert_eq!((f.kind, f.id.as_str(), f.label.as_str()), ("vfat", "12345678", "USB STICK"));
        assert_eq!(probe(&[0u8; 4096]), None);
    }
}
