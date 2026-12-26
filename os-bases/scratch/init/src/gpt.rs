//! A disk's partition table (GPT), read and written by Hearth itself: the installer makes Hearth's partitions with it,
//! and hearth-init makes the last one bigger once on a USB stick bigger than the image.
//!
//! Partitions that aren't being added are carried over byte for byte, whatever made them. The copy at the end of the
//! disk is written first and flushed, then the main one: a power cut in between leaves one whole table.

use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, FileTypeExt};
use std::path::Path;

pub const ESP: &str = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B";
pub const LINUX: &str = "0FC63DAF-8483-4772-8E79-3D69D8477DE4";
const MIB: u64 = 1 << 20;
const ENTRY: usize = 128;

fn crc(b: &[u8]) -> u32 {
    hearth_bootstate::crc32(b)
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// "C12A7328-F81F-..." to the bytes on the disk (the first three groups are little-endian).
pub fn guid(text: &str) -> Option<[u8; 16]> {
    let hex: Vec<u8> = text.bytes().filter(|c| *c != b'-').collect();
    if hex.len() != 32 {
        return None;
    }
    let mut b = [0u8; 16];
    for (i, c) in hex.chunks(2).enumerate() {
        b[i] = u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()?;
    }
    b[0..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    Some(b)
}

pub fn guid_text(b: &[u8; 16]) -> String {
    let mut b = *b;
    b[0..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    let h: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// A new random identifier, from the kernel.
pub fn new_guid() -> std::io::Result<[u8; 16]> {
    use std::io::Read;
    let mut b = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut b)?;
    b[7] = (b[7] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    Ok(b)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its number (1 is the first).
    pub number: u32,
    pub kind: String,
    pub id: String,
    /// In sectors.
    pub first: u64,
    pub last: u64,
    pub name: String,
}

impl Part {
    pub fn sectors(&self) -> u64 {
        self.last - self.first + 1
    }
}

#[derive(Clone, Debug)]
pub struct Gpt {
    /// Bytes in a sector (512, or 4096 on some NVMe drives).
    pub sector: u64,
    /// The disk's size, in sectors.
    pub total: u64,
    disk: [u8; 16],
    first_usable: u64,
    last_usable: u64,
    entries: Vec<u8>,
}

/// A disk's (or an image file's) sector size and size in bytes.
pub fn geometry(f: &File) -> std::io::Result<(u64, u64)> {
    let m = f.metadata()?;
    if !m.file_type().is_block_device() {
        return Ok((512, m.len()));
    }
    let (mut ss, mut size) = (0i32, 0u64);
    unsafe {
        if libc::ioctl(f.as_raw_fd(), 0x1268 as _, &mut ss) != 0 || libc::ioctl(f.as_raw_fd(), 0x8008_1272u64 as _, &mut size) != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok((ss.max(512) as u64, size))
}

fn bad<T>(m: impl Into<String>) -> std::io::Result<T> {
    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, m.into()))
}

impl Gpt {
    /// An empty table for this disk.
    pub fn new(sector: u64, bytes: u64) -> std::io::Result<Gpt> {
        let total = bytes / sector;
        let table = (128 * ENTRY as u64).div_ceil(sector);
        if total < 2 * table + 64 {
            return bad("the disk is too small for partitions");
        }
        Ok(Gpt { sector, total, disk: new_guid()?, first_usable: 2 + table, last_usable: total - table - 2, entries: vec![0; 128 * ENTRY] })
    }

    fn read_at(f: &File, sector: u64, total: u64, lba: u64) -> std::io::Result<Gpt> {
        let mut h = vec![0u8; sector as usize];
        f.read_exact_at(&mut h, lba * sector)?;
        let len = u32_at(&h, 12) as usize;
        if &h[0..8] != b"EFI PART" || !(92..=sector as usize).contains(&len) {
            return bad("no partition table (GPT)");
        }
        let want = u32_at(&h, 16);
        let mut c = h[..len].to_vec();
        c[16..20].fill(0);
        let (at, n, size) = (u64_at(&h, 72), u32_at(&h, 80) as usize, u32_at(&h, 84) as usize);
        if crc(&c) != want || u64_at(&h, 24) != lba || size != ENTRY || !(1..=1024).contains(&n) {
            return bad("the partition table is damaged");
        }
        let mut entries = vec![0u8; n * size];
        f.read_exact_at(&mut entries, at * sector)?;
        if crc(&entries) != u32_at(&h, 88) {
            return bad("the partition table is damaged");
        }
        Ok(Gpt { sector, total, disk: h[56..72].try_into().unwrap(), first_usable: u64_at(&h, 40), last_usable: u64_at(&h, 48), entries })
    }

    /// The table on a disk: the main one, or the copy at the end when that one is damaged.
    pub fn read(f: &File) -> std::io::Result<Gpt> {
        let (sector, bytes) = geometry(f)?;
        let total = bytes / sector;
        if total < 128 {
            return bad("the disk is too small");
        }
        Gpt::read_at(f, sector, total, 1).or_else(|e| Gpt::read_at(f, sector, total, total - 1).map_err(|_| e))
    }

    /// Whether both copies of the table are whole and say the same. After a power cut between the two they don't.
    pub fn both_same(&self, f: &File) -> bool {
        [1, self.total - 1].iter().all(|at| Gpt::read_at(f, self.sector, self.total, *at).is_ok_and(|g| g.entries == self.entries))
    }

    fn slot(&self, i: usize) -> &[u8] {
        &self.entries[i * ENTRY..(i + 1) * ENTRY]
    }

    pub fn count(&self) -> usize {
        self.entries.len() / ENTRY
    }

    pub fn parts(&self) -> Vec<Part> {
        (0..self.count())
            .filter(|i| self.slot(*i)[0..16] != [0; 16])
            .map(|i| {
                let e = self.slot(i);
                let name: Vec<u16> = e[56..128].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                Part {
                    number: i as u32 + 1,
                    kind: guid_text(e[0..16].try_into().unwrap()),
                    id: guid_text(e[16..32].try_into().unwrap()),
                    first: u64_at(e, 32),
                    last: u64_at(e, 40),
                    name: String::from_utf16_lossy(&name),
                }
            })
            .collect()
    }

    /// The stretches nothing uses, as (first sector, sectors), lined up to 1 MiB, the biggest first.
    pub fn free(&self) -> Vec<(u64, u64)> {
        let step = MIB / self.sector;
        let mut used: Vec<(u64, u64)> = self.parts().iter().map(|p| (p.first, p.last)).collect();
        used.sort();
        let mut out = Vec::new();
        let mut at = self.first_usable;
        for (a, b) in used.into_iter().chain([(self.last_usable + 1, self.last_usable + 1)]) {
            let from = at.next_multiple_of(step);
            let to = a / step * step;
            if to > from {
                out.push((from, to - from));
            }
            at = at.max(b + 1);
        }
        out.sort_by_key(|r| std::cmp::Reverse(r.1));
        out
    }

    /// Adds a partition in a stretch nothing uses; refuses one that would touch another.
    pub fn add(&mut self, first: u64, sectors: u64, kind: &str, id: [u8; 16], name: &str) -> std::io::Result<Part> {
        let last = first + sectors.max(1) - 1;
        if first < self.first_usable || last > self.last_usable || self.parts().iter().any(|p| first <= p.last && last >= p.first) {
            return bad("that part of the disk is in use");
        }
        let Some(i) = (0..self.count()).find(|i| self.slot(*i)[0..16] == [0; 16]) else { return bad("the partition table is full") };
        let e = &mut self.entries[i * ENTRY..(i + 1) * ENTRY];
        e.fill(0);
        e[0..16].copy_from_slice(&guid(kind).ok_or(std::io::ErrorKind::InvalidInput)?);
        e[16..32].copy_from_slice(&id);
        e[32..40].copy_from_slice(&first.to_le_bytes());
        e[40..48].copy_from_slice(&last.to_le_bytes());
        for (j, c) in name.encode_utf16().take(36).enumerate() {
            e[56 + j * 2..58 + j * 2].copy_from_slice(&c.to_le_bytes());
        }
        Ok(self.parts().into_iter().find(|p| p.number == i as u32 + 1).unwrap())
    }

    /// Gives one partition another name; nothing else about it changes.
    pub fn rename(&mut self, number: u32, name: &str) {
        let i = number as usize - 1;
        let e = &mut self.entries[i * ENTRY + 56..(i + 1) * ENTRY];
        e.fill(0);
        for (j, c) in name.encode_utf16().take(36).enumerate() {
            e[j * 2..j * 2 + 2].copy_from_slice(&c.to_le_bytes());
        }
    }

    /// Gives a partition another last sector; where it starts, its number and all else stay. Refuses one that would touch another.
    pub fn ends_at(&mut self, number: u32, last: u64) -> std::io::Result<Part> {
        let parts = self.parts();
        let Some(p) = parts.iter().find(|p| p.number == number) else { return bad("that partition isn't there") };
        if last <= p.first || last > self.last_usable || parts.iter().any(|o| o.number != number && p.first <= o.last && last >= o.first) {
            return bad("that part of the disk is in use");
        }
        let i = (number as usize - 1) * ENTRY;
        self.entries[i + 40..i + 48].copy_from_slice(&last.to_le_bytes());
        Ok(Part { last, ..p.clone() })
    }

    /// Takes one partition out of the table.
    pub fn remove(&mut self, number: u32) {
        let i = number as usize - 1;
        self.entries[i * ENTRY..(i + 1) * ENTRY].fill(0);
    }

    /// Uses all of a disk that's bigger than the table says (an image written to a bigger stick), and makes partition
    /// `number` reach to its end when nothing comes after it. Its new size in sectors, or None (nothing to do).
    pub fn grow_last(&mut self, number: u32) -> Option<u64> {
        let table = (self.entries.len() as u64).div_ceil(self.sector);
        self.last_usable = self.last_usable.max(self.total - table - 2);
        let parts = self.parts();
        let p = parts.iter().find(|p| p.number == number)?;
        if parts.iter().any(|o| o.first > p.last) {
            return None;
        }
        let step = MIB / self.sector;
        let last = (self.last_usable + 1) / step * step - 1;
        // less than 64 MiB more isn't worth it
        if last <= p.last || (last - p.last) * self.sector < 64 * MIB {
            return None;
        }
        let i = number as usize - 1;
        self.entries[i * ENTRY + 40..i * ENTRY + 48].copy_from_slice(&last.to_le_bytes());
        Some(last - p.first + 1)
    }

    fn header(&self, main: bool) -> Vec<u8> {
        let table = (self.entries.len() as u64).div_ceil(self.sector);
        let (here, there) = if main { (1, self.total - 1) } else { (self.total - 1, 1) };
        let mut h = vec![0u8; self.sector as usize];
        h[0..8].copy_from_slice(b"EFI PART");
        h[8..12].copy_from_slice(&0x0001_0000u32.to_le_bytes());
        h[12..16].copy_from_slice(&92u32.to_le_bytes());
        h[24..32].copy_from_slice(&u64::to_le_bytes(here));
        h[32..40].copy_from_slice(&u64::to_le_bytes(there));
        h[40..48].copy_from_slice(&self.first_usable.to_le_bytes());
        h[48..56].copy_from_slice(&self.last_usable.to_le_bytes());
        h[56..72].copy_from_slice(&self.disk);
        h[72..80].copy_from_slice(&(if main { 2 } else { self.total - 1 - table }).to_le_bytes());
        h[80..84].copy_from_slice(&(self.count() as u32).to_le_bytes());
        h[84..88].copy_from_slice(&(ENTRY as u32).to_le_bytes());
        h[88..92].copy_from_slice(&crc(&self.entries).to_le_bytes());
        let c = crc(&h[..92]);
        h[16..20].copy_from_slice(&c.to_le_bytes());
        h
    }

    /// Writes the table. `fresh`: a disk being erased, which gets the protective MBR too (otherwise sector 0 is left
    /// exactly as it is).
    pub fn write(&self, f: &File, fresh: bool) -> std::io::Result<()> {
        let ss = self.sector;
        let table = (self.entries.len() as u64).div_ceil(ss);
        f.write_all_at(&self.entries, (self.total - 1 - table) * ss)?;
        f.write_all_at(&self.header(false), (self.total - 1) * ss)?;
        f.sync_all()?;
        if fresh {
            let mut mbr = vec![0u8; ss as usize];
            mbr[446..462].copy_from_slice(&[0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0]);
            mbr[458..462].copy_from_slice(&((self.total - 1).min(u32::MAX as u64) as u32).to_le_bytes());
            mbr[510] = 0x55;
            mbr[511] = 0xAA;
            f.write_all_at(&mbr, 0)?;
        }
        f.write_all_at(&self.entries, 2 * ss)?;
        f.write_all_at(&self.header(true), ss)?;
        f.sync_all()
    }
}

/// "/dev/nvme0n1" and 3 to "/dev/nvme0n1p3"; "/dev/sda" to "/dev/sda3".
pub fn part_dev(disk: &str, number: u32) -> String {
    format!("{disk}{}{number}", if disk.ends_with(|c: char| c.is_ascii_digit()) { "p" } else { "" })
}

#[repr(C)]
struct BlkpgPartition {
    start: i64,
    length: i64,
    pno: i32,
    devname: [u8; 64],
    volname: [u8; 64],
}

#[repr(C)]
struct BlkpgArg {
    op: i32,
    flags: i32,
    datalen: i32,
    data: *mut BlkpgPartition,
}

/// What the kernel is told about a partition, without it reading the whole table again (that's refused while any
/// partition of the disk is in use).
#[derive(Clone, Copy)]
pub enum Tell {
    Add = 1,
    Remove = 2,
    Resize = 3,
}

pub fn tell_kernel(f: &File, what: Tell, sector: u64, p: &Part) -> std::io::Result<()> {
    let mut d = BlkpgPartition { start: (p.first * sector) as i64, length: (p.sectors() * sector) as i64, pno: p.number as i32, devname: [0; 64], volname: [0; 64] };
    let mut a = BlkpgArg { op: what as i32, flags: 0, datalen: std::mem::size_of::<BlkpgPartition>() as i32, data: &mut d };
    if unsafe { libc::ioctl(f.as_raw_fd(), 0x1269 as _, &mut a) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Has the kernel read a disk's table again (only when nothing on it is in use).
pub fn reread(f: &File) -> std::io::Result<()> {
    if unsafe { libc::ioctl(f.as_raw_fd(), 0x125F as _, 0) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Waits for a device to show up (a new partition's takes a moment).
pub fn wait_for(dev: &str) -> bool {
    (0..100).any(|_| {
        let there = Path::new(dev).exists();
        if !there {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        there
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(name: &str, mb: u64) -> (std::path::PathBuf, File) {
        let p = std::env::temp_dir().join(format!("hearth-gpt-{name}-{}", std::process::id()));
        let f = File::options().read(true).write(true).create(true).truncate(true).open(&p).unwrap();
        f.set_len(mb << 20).unwrap();
        (p, f)
    }

    #[test]
    fn a_new_table_is_one_other_tools_read_too() {
        let (p, f) = image("new", 100);
        let mut g = Gpt::new(512, 100 << 20).unwrap();
        g.add(2048, 20480, ESP, new_guid().unwrap(), "HEARTH-ESP").unwrap();
        let (at, n) = g.free()[0];
        assert_eq!(at, 22528);
        g.add(at, n, LINUX, new_guid().unwrap(), "HEARTH-DATA").unwrap();
        assert!(g.free().is_empty());
        assert!(g.add(4096, 10, LINUX, [1; 16], "x").is_err(), "never on top of another partition");
        g.write(&f, true).unwrap();
        let back = Gpt::read(&f).unwrap();
        assert_eq!(back.parts(), g.parts());
        assert_eq!(back.parts()[0].kind, ESP);
        // sfdisk (on the build machine) finds nothing wrong with it
        if let Ok(o) = std::process::Command::new("sfdisk").args(["--verify", p.to_str().unwrap()]).output() {
            let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            assert!(o.status.success() && said.contains("No errors detected"), "{said}");
        }
        // the main one ruined: the copy at the end is used
        f.write_all_at(&[0; 512], 512).unwrap();
        assert_eq!(Gpt::read(&f).unwrap().parts(), g.parts());
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn other_systems_partitions_stay_byte_for_byte() {
        let (p, f) = image("beside", 200);
        let mut g = Gpt::new(512, 200 << 20).unwrap();
        g.add(2048, 2048 * 10, ESP, [7; 16], "EFI system partition").unwrap();
        g.add(2048 * 11, 2048 * 50, "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7", [8; 16], "Basic data partition").unwrap();
        g.entries[48] = 0x80; // an attribute Hearth knows nothing about
        g.write(&f, true).unwrap();
        let before = g.entries.clone();
        let mut sector0 = [0u8; 512];
        f.read_exact_at(&mut sector0, 0).unwrap();
        let mut h = Gpt::read(&f).unwrap();
        let (at, n) = h.free()[0];
        h.add(at, n, LINUX, [9; 16], "HEARTH-DATA").unwrap();
        h.write(&f, false).unwrap();
        let after = Gpt::read(&f).unwrap();
        assert_eq!(after.entries[..256], before[..256]);
        assert_eq!(after.disk, g.disk);
        let mut now = [0u8; 512];
        f.read_exact_at(&mut now, 0).unwrap();
        assert_eq!(now, sector0);
        // another name for ours: only its name changes, and theirs not at all
        let mut h = after.clone();
        h.rename(3, "HEARTH-OTHER");
        assert_eq!((h.parts()[2].name.as_str(), h.parts()[2].first, h.parts()[2].id.clone()), ("HEARTH-OTHER", after.parts()[2].first, after.parts()[2].id.clone()));
        assert_eq!(h.entries[..256], before[..256]);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn the_last_partition_grows_on_a_bigger_disk_and_only_the_last() {
        let (p, f) = image("grow", 100);
        let mut g = Gpt::new(512, 100 << 20).unwrap();
        g.add(2048, 2048, ESP, [1; 16], "HEARTH-ESP").unwrap();
        g.add(4096, 20480, LINUX, [2; 16], "HEARTH-DATA").unwrap();
        g.write(&f, true).unwrap();
        f.set_len(1000 << 20).unwrap();
        let mut g = Gpt::read(&f).unwrap();
        assert_eq!(g.grow_last(1), None, "something comes after it");
        let n = g.grow_last(2).unwrap();
        assert!(n * 512 > 990 << 20);
        g.write(&f, false).unwrap();
        let mut g = Gpt::read(&f).unwrap();
        assert_eq!(g.parts()[1].sectors(), n);
        assert_eq!(g.grow_last(2), None, "done once");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn copies_that_differ_are_noticed_and_written_again() {
        let (path, f) = image("copies", 64);
        let mut g = Gpt::new(512, 64 << 20).unwrap();
        g.add(2048, 2048, ESP, new_guid().unwrap(), "one").unwrap();
        g.write(&f, true).unwrap();
        assert!(g.both_same(&f));
        // the power went after the spare copy was written, before the main one
        let mut main = vec![0u8; 34 * 512];
        f.read_exact_at(&mut main, 0).unwrap();
        let mut more = Gpt::read(&f).unwrap();
        more.add(4096, 2048, ESP, new_guid().unwrap(), "two").unwrap();
        more.write(&f, false).unwrap();
        f.write_all_at(&main, 0).unwrap();
        let now = Gpt::read(&f).unwrap();
        assert_eq!(now.parts().len(), 1);
        assert!(!now.both_same(&f));
        now.write(&f, false).unwrap();
        assert!(now.both_same(&f));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn names_and_guids() {
        assert_eq!(guid_text(&guid(ESP).unwrap()), ESP);
        assert_eq!(part_dev("/dev/nvme0n1", 2), "/dev/nvme0n1p2");
        assert_eq!(part_dev("/dev/sda", 2), "/dev/sda2");
    }
}
