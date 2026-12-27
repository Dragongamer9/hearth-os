//! The partition people's files are on (HEARTH-DATA): ext4, or Btrfs on a PC that was installed with it. Every start looks which it is and opens
//! that one, for good; neither is ever turned into the other (os-bases/scratch/BTRFS.md).
//!
//! ext4 mends itself at a start (e2fsck, early.rs). Btrfs is opened in steps instead, the first that works: as it is; from its records of a moment
//! before; only to read. `btrfs check --repair` is never run by itself: it can make things worse. Opened only to read, everything can be seen, and
//! what's changed is kept in memory until the PC turns off.

use std::io::{Error, Result};
use std::os::unix::fs::FileExt;
use std::path::Path;

use crate::{btrfs, drives, early};

/// Which kinds this system opens, one a line: an update, going back and Recovery look here before a system goes on a PC (slots stay startable).
pub const OPENS: &str = "/usr/share/hearth/files-kinds";
/// On the start-up partition: which kind the installer made. Only needed when the partition itself can't say it any more.
pub const NOTE: &str = "hearth/files";
/// There while the files can only be read, with why.
pub const READ_ONLY: &str = "/run/hearth/files-read-only";
/// On the start-up partition, while this PC's files can only be read (Recovery says it too: an open drive looks fine to it otherwise).
pub const TROUBLE: &str = "hearth/files-trouble";
/// What a start found wrong with people's files, for the desktop: a word for it, then the sentence.
pub const SAID: &str = "/run/hearth/files-said";
/// Where they're opened then, under what's kept in memory.
pub const BENEATH: &str = "/run/hearth/files";
/// Btrfs is made this much smaller than its partition: what it grows into when it's completely full.
pub const KEPT_BACK: u64 = 2 << 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ext4,
    Btrfs,
}

/// What the partition says: its kind, and whether its first block is whole. None: it doesn't say, and it may be a Btrfs that lost its first
/// block, so nothing that writes to an ext4 may be run on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Says {
    Is(Kind),
    /// A Btrfs whose first block is damaged, with a good copy of it further on.
    Damaged,
    Unknown,
}

/// `first`: the first 72 KiB; `copy`: Btrfs' second copy of its first block (at 64 MiB); `note`: what the installer wrote down.
pub fn look(first: &[u8], copy: &[u8], note: Option<&str>) -> Says {
    let btrfs_first = first.get(0x10000..0x11000).unwrap_or(&[]);
    let btrfs = note.map(str::trim) == Some("btrfs");
    match drives::probe(first).map(|f| f.kind) {
        Some("btrfs") if btrfs::whole(btrfs_first) || !btrfs::whole(copy) => Says::Is(Kind::Btrfs),
        Some("btrfs") => Says::Damaged,
        // (What an earlier ext4 left behind is no proof on a partition that was made a Btrfs.)
        Some("ext4") if !btrfs => Says::Is(Kind::Ext4),
        _ if btrfs && btrfs::whole(copy) => Says::Damaged,
        _ if btrfs => Says::Is(Kind::Btrfs),
        // Without the installer's note: a whole copy of a Btrfs' first block may be an older one's, or this one's.
        _ if btrfs::whole(copy) => Says::Unknown,
        _ => Says::Is(Kind::Ext4),
    }
}

pub fn says(dev: &str, note: &Path) -> Says {
    let read = |at: u64, n: usize| {
        let mut b = vec![0u8; n];
        std::fs::File::open(dev).and_then(|f| f.read_exact_at(&mut b, at)).map(|_| b).unwrap_or_default()
    };
    look(&read(0, 72 << 10), &read(64 << 20, 4096), std::fs::read_to_string(note).ok().as_deref())
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Ext4 => "ext4",
            Kind::Btrfs => "btrfs",
        }
    }
}

/// What an open folder is on. None: neither of the two.
pub fn kind_at(p: &Path) -> Option<Kind> {
    let c = std::ffi::CString::new(p.to_string_lossy().as_bytes()).ok()?;
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    match s.f_type as u64 & 0xffff_ffff {
        0x9123_683E => Some(Kind::Btrfs),
        0xEF53 => Some(Kind::Ext4),
        _ => None,
    }
}

/// Whether the system in `root` opens that kind. One from before there was a choice says nothing, and knows only ext4.
pub fn opens(root: &Path, kind: Kind) -> bool {
    let list = std::fs::read_to_string(root.join(OPENS.trim_start_matches('/'))).unwrap_or("ext4".into());
    list.lines().any(|l| l.trim() == kind.name())
}

/// Before anything is changed for keeps: while the files can only be read, it would be gone at the next start.
pub fn can_keep() -> std::result::Result<(), String> {
    if Path::new(READ_ONLY).exists() {
        return Err("your files' partition is damaged and can only be read, so nothing can be put in now. Copy what matters to another drive, then start Hearth's USB stick and pick Recovery. Nothing was changed".into());
    }
    Ok(())
}

/// How a Btrfs could be opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Opened {
    Whole,
    /// Its newest records were damaged: opened from those of a moment before.
    Older,
    /// Only to read.
    ToRead,
}

/// Built-in storage and SD cards are slow at being told what's free, all the time; the weekly trim does it there.
pub fn options(dev: &str) -> String {
    format!("compress=zstd:1{}", if dev.starts_with("/dev/mmcblk") { ",nodiscard" } else { "" })
}

/// Asks `mount` for its records of a moment before, to write.
pub const OLDER: libc::c_ulong = libc::MS_NOATIME | libc::MS_REMOUNT;

/// One step's mount at `at`. The kernel looks for its older records only when it's opened to read; once they're found it can be opened to write
/// too, and nothing is written before that. When it can't be, it's closed again.
pub fn step(dev: &str, at: &str, flags: libc::c_ulong, options: &str) -> Result<()> {
    if flags & libc::MS_REMOUNT == 0 {
        return early::mount(dev, at, "btrfs", flags, options);
    }
    let flags = flags & !libc::MS_REMOUNT;
    early::mount(dev, at, "btrfs", flags | libc::MS_RDONLY, &format!("{options},rescue=usebackuproot"))?;
    early::mount(dev, at, "btrfs", flags | libc::MS_REMOUNT, options).inspect_err(|_| {
        if let Ok(c) = std::ffi::CString::new(at) {
            unsafe { libc::umount2(c.as_ptr(), 0) };
        }
    })
}

/// The steps. `mount` tries one (flags, options); `mend` puts a damaged first block right from its copy.
pub fn open(says: Says, options: &str, mount: &mut dyn FnMut(libc::c_ulong, &str) -> Result<()>, mend: &mut dyn FnMut() -> bool) -> Result<Opened> {
    if says == Says::Damaged {
        mend();
    }
    let first = match mount(libc::MS_NOATIME, options) {
        Ok(()) => return Ok(Opened::Whole),
        Err(e) => e,
    };
    if mount(OLDER, options).is_ok() {
        return Ok(Opened::Older);
    }
    for o in ["rescue=nologreplay", "rescue=usebackuproot,rescue=nologreplay", "rescue=usebackuproot,rescue=all"] {
        if mount(libc::MS_NOATIME | libc::MS_RDONLY, o).is_ok() {
            return Ok(Opened::ToRead);
        }
    }
    Err(first)
}

/// Its folders with a life of their own (subvolumes): a snapshot of people's files doesn't hold games, apps or what the system keeps.
pub const APART: [&str; 5] = ["home", "games", "apps", "programdata", "system"];
/// In a new person's folder, the same: Steam's games and what programs can make again.
pub const APART_OF_A_PERSON: [&str; 2] = ["AppData/Local/Steam", "AppData/Local/Temp"];

pub fn tool() -> &'static str {
    ["/usr/sbin/btrfs", "/sbin/btrfs", "/usr/bin/btrfs"].into_iter().find(|p| Path::new(p).exists()).unwrap_or("/bin/btrfs")
}

/// How the installer makes one: smaller than its partition (KEPT_BACK), its own records twice. Built-in storage isn't told first that all of it
/// is free (install.rs, ext4_options).
pub fn make_words(dev: &str, all: u64) -> Vec<String> {
    let mut v: Vec<String> = ["-q", "-f", "-L", "HEARTH-DATA", "-d", "single", "-m", "dup", "--byte-count"].map(String::from).into();
    v.push(((all - KEPT_BACK.min(all / 8)) >> 16 << 16).to_string());
    if dev.starts_with("/dev/mmcblk") {
        v.push("-K".into());
    }
    v.push(dev.into());
    v
}

/// Makes a folder that a snapshot of the one it's in stops at: a subvolume on Btrfs, an ordinary folder anywhere else. Fine when it's there.
pub fn apart(p: &Path) -> Result<()> {
    if p.is_dir() {
        return Ok(());
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    btrfs::create(p).or_else(|_| std::fs::create_dir_all(p))
}

/// A partition's size, in bytes.
pub fn size(dev: &str) -> Option<u64> {
    std::fs::read_to_string(format!("/sys/class/block/{}/size", dev.trim_start_matches("/dev/"))).ok()?.trim().parse::<u64>().ok().map(|n| n * 512)
}

/// Completely full, or nearly: lets it grow into what was kept back. What was done, in words.
pub fn make_room(at: &Path, dev: &str) -> Result<Option<String>> {
    if !btrfs::room(at, dev)?.low() {
        return Ok(None);
    }
    let all = size(dev).ok_or_else(|| Error::from(std::io::ErrorKind::NotFound))?;
    Ok(match btrfs::grow_when_full(at, dev, all)? {
        0 => None,
        n => Some(format!("your drive is full: the {} MB kept aside for that are used now, so you can sign in and delete what you don't need", n >> 20)),
    })
}

/// Once there's plenty of room again, the same amount is kept back for the next time.
pub fn keep_back(at: &Path, dev: &str) -> Result<bool> {
    let all = size(dev).ok_or_else(|| Error::from(std::io::ErrorKind::NotFound))?;
    let r = btrfs::room(at, dev)?;
    if all < 8 * KEPT_BACK || r.total <= all - KEPT_BACK || r.unallocated < 4 * KEPT_BACK {
        return Ok(false);
    }
    btrfs::resize(at, Some((all - KEPT_BACK) >> 16 << 16))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_block(good: bool) -> Vec<u8> {
        let mut b = vec![0u8; 4096];
        b[0x40..0x48].copy_from_slice(b"_BHRfS_M");
        b[0x70] = 1;
        let c = btrfs::crc32c(&b[0x20..]);
        b[..4].copy_from_slice(&(if good { c } else { !c }).to_le_bytes());
        b
    }

    fn start(ext4: bool, btrfs: Option<bool>) -> Vec<u8> {
        let mut b = vec![0u8; 72 << 10];
        if ext4 {
            (b[1080], b[1081]) = (0x53, 0xEF);
        }
        if let Some(good) = btrfs {
            b[0x10000..0x11000].copy_from_slice(&first_block(good));
        }
        b
    }

    #[test]
    fn a_partition_says_which_kind_it_is() {
        let (good, bad, none) = (first_block(true), first_block(false), vec![0u8; 4096]);
        assert_eq!(look(&start(true, None), &none, None), Says::Is(Kind::Ext4));
        assert_eq!(look(&start(false, Some(true)), &good, Some("btrfs\n")), Says::Is(Kind::Btrfs));
        assert_eq!(look(&start(false, Some(true)), &good, None), Says::Is(Kind::Btrfs), "the note isn't needed");
        assert_eq!(look(&start(false, Some(false)), &good, None), Says::Damaged);
        assert_eq!(look(&start(false, None), &good, Some("btrfs")), Says::Damaged);
        assert_eq!(look(&start(false, Some(false)), &bad, None), Says::Is(Kind::Btrfs), "both damaged: the steps say what can be done");
        assert_eq!(look(&[], &[], None), Says::Is(Kind::Ext4), "as before: a partition that can't be read at all");
    }

    #[test]
    fn an_older_system_never_goes_on_a_pc_it_cant_open() {
        let d = std::env::temp_dir().join(format!("hearth-held-{}", std::process::id()));
        std::fs::create_dir_all(d.join("usr/share/hearth")).unwrap();
        assert!(opens(&d, Kind::Ext4) && !opens(&d, Kind::Btrfs), "it says nothing: from before");
        std::fs::write(d.join("usr/share/hearth/files-kinds"), "ext4\nbtrfs\n").unwrap();
        assert!(opens(&d, Kind::Ext4) && opens(&d, Kind::Btrfs));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn ext4s_repair_never_runs_on_a_btrfs() {
        let (good, none) = (first_block(true), vec![0u8; 4096]);
        // what an ext4 that was there before left behind
        assert_eq!(look(&start(true, None), &good, Some("btrfs")), Says::Damaged);
        assert_eq!(look(&start(true, None), &none, Some("btrfs")), Says::Is(Kind::Btrfs));
        // nothing says what it is, and there's a Btrfs' first block further on
        assert_eq!(look(&start(false, None), &good, None), Says::Unknown);
        // an ext4 where a Btrfs was before: the ext4 says so itself
        assert_eq!(look(&start(true, None), &good, None), Says::Is(Kind::Ext4));
    }

    #[test]
    fn it_is_opened_by_the_first_step_that_works() {
        let run = |works: &dyn Fn(bool, &str) -> bool, says: Says| {
            let (mut tried, mut mended) = (Vec::new(), 0);
            let r = open(says, "compress=zstd:1", &mut |f, o| {
                let o = if f == OLDER { "older" } else { o };
                tried.push((f & libc::MS_RDONLY != 0, o.to_string()));
                if works(f & libc::MS_RDONLY != 0, o) { Ok(()) } else { Err(Error::from_raw_os_error(libc::EIO)) }
            }, &mut || { mended += 1; true });
            (r.ok(), tried, mended)
        };
        let is = Says::Is(Kind::Btrfs);
        assert_eq!(run(&|_, _| true, is), (Some(Opened::Whole), vec![(false, "compress=zstd:1".into())], 0));
        assert_eq!(run(&|_, _| true, Says::Damaged).2, 1);
        assert_eq!(run(&|_, o| o == "older", is).0, Some(Opened::Older));
        assert_eq!(run(&|ro, o| ro && o == "rescue=nologreplay", is).0, Some(Opened::ToRead));
        let (r, tried, _) = run(&|ro, o| ro && o == "rescue=usebackuproot,rescue=all", is);
        assert_eq!((r, tried.len()), (Some(Opened::ToRead), 5));
        assert!(tried[2..].iter().all(|t| t.0), "the last three write nothing");
        assert_eq!(run(&|_, _| false, is).0, None);
        let w = make_words("/dev/mmcblk0p4", 60 << 30);
        assert_eq!((w[9].as_str(), w[10].as_str(), w.len()), ("62277025792", "-K", 12));
        assert_eq!(make_words("/dev/sda4", 60 << 30).len(), 11);
        assert_eq!((options("/dev/nvme0n1p4"), options("/dev/mmcblk0p4")), ("compress=zstd:1".into(), "compress=zstd:1,nodiscard".into()));
    }
}
