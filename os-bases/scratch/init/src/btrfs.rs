//! The few things the move from Hearth OS on Debian asks of btrfs (moving.rs), by the kernel's own calls: a folder of its own (a
//! subvolume), a picture of one as it is now (a snapshot), taking one out, another size, and whether the drive had errors.

use std::fs::File;
use std::io::{Error, Result};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::path::Path;

const RESIZE: u64 = 0x5000_9403;
const CREATE: u64 = 0x5000_940e;
const DESTROY: u64 = 0x5000_940f;
const SNAPSHOT: u64 = 0x5000_9417;
const DEV_STATS: u64 = 0xc408_9434;
const SCRUB: u64 = 0xc400_941b;
const FICLONE: u64 = 0x4004_9409;

/// What its first block says (at 64 KiB).
#[derive(Clone, Debug, PartialEq)]
pub struct Super {
    pub uuid: String,
    /// Its size, in bytes: never more than its partition's.
    pub total: u64,
    pub used: u64,
    /// How many drives it's on.
    pub devices: u64,
}

pub fn read_super(b: &[u8]) -> Option<Super> {
    let n = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    if b.get(0x40..0x48)? != b"_BHRfS_M" {
        return None;
    }
    let h: String = b[0x20..0x30].iter().map(|x| format!("{x:02x}")).collect();
    let uuid = format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]);
    Some(Super { uuid, total: n(0x70)?, used: n(0x78)?, devices: n(0x88)? })
}

pub fn superblock(dev: &str) -> Option<Super> {
    let mut b = vec![0u8; 4096];
    File::open(dev).ok()?.read_exact_at(&mut b, 0x10000).ok()?;
    read_super(&b)
}

fn call(f: &File, what: u64, arg: *mut libc::c_void) -> Result<()> {
    if unsafe { libc::ioctl(f.as_raw_fd(), what as _, arg) } < 0 { Err(Error::last_os_error()) } else { Ok(()) }
}

/// A folder and a name in it, as the kernel wants them: the folder open, and 4096 bytes with the name at `at`.
fn named(path: &Path, at: usize) -> Result<(File, Vec<u8>)> {
    let bad = || Error::from(std::io::ErrorKind::InvalidInput);
    let (dir, name) = (path.parent().ok_or_else(bad)?, path.file_name().ok_or_else(bad)?.as_bytes());
    if name.len() > 255 {
        return Err(bad());
    }
    let mut b = vec![0u8; 4096];
    b[at..at + name.len()].copy_from_slice(name);
    Ok((File::open(dir)?, b))
}

pub fn create(path: &Path) -> Result<()> {
    let (dir, mut b) = named(path, 8)?;
    call(&dir, CREATE, b.as_mut_ptr().cast())
}

/// `to` becomes `from` as it is at this moment, read-only.
pub fn snapshot(from: &Path, to: &Path) -> Result<()> {
    let (dir, mut b) = named(to, 56)?;
    let f = File::open(from)?;
    b[0..8].copy_from_slice(&(f.as_raw_fd() as i64).to_le_bytes());
    b[16..24].copy_from_slice(&2u64.to_le_bytes()); // read-only
    call(&dir, SNAPSHOT, b.as_mut_ptr().cast())?;
    sync(&dir)
}

/// Takes a subvolume out, with everything in it (not with another subvolume in it: the kernel refuses that).
pub fn destroy(path: &Path) -> Result<()> {
    let (dir, mut b) = named(path, 8)?;
    call(&dir, DESTROY, b.as_mut_ptr().cast())?;
    sync(&dir)
}

/// Is this folder a subvolume's top? (Their number is always 256.)
pub fn is_subvolume(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && m.ino() == 256)
}

/// Makes it `bytes` big (None: as big as its partition). Smaller: what's at its end is moved first, and when there's no room for
/// that it stays as big as it was.
pub fn resize(at: &Path, bytes: Option<u64>) -> Result<()> {
    let f = File::open(at)?;
    let mut b = vec![0u8; 4096];
    let t = format!("1:{}", bytes.map_or("max".into(), |n| n.to_string()));
    b[8..8 + t.len()].copy_from_slice(t.as_bytes());
    call(&f, RESIZE, b.as_mut_ptr().cast())?;
    sync(&f)
}

/// Bytes that can still be used on it. The kernel's own answer leaves out the emptied parts of a drive it may only read (a stick's locked
/// ones), so it's counted from what's used: everything twice that's kept twice, and a little kept for btrfs itself.
pub fn free(at: &Path, total: u64) -> Result<u64> {
    let f = File::open(at)?;
    let mut b = vec![0u64; 2 + 3 * 64];
    b[0] = 64;
    call(&f, 0xc010_9414, b.as_mut_ptr().cast())?;
    Ok(free_of(total, &b[2..2 + 3 * (b[1].min(64) as usize)]))
}

/// `spaces`: (flags, size, used) of each kind of space.
fn free_of(total: u64, spaces: &[u64]) -> u64 {
    // GLOBAL_RSV (1 << 49) is part of the metadata; RAID1 (1 << 4) and DUP (1 << 5) are there twice
    let used: u64 = spaces.chunks_exact(3).filter(|s| s[0] & (1 << 49) == 0).map(|s| s[2] * if s[0] & (3 << 4) != 0 { 2 } else { 1 }).sum();
    total.saturating_sub(used + (1 << 30))
}

/// Everything written so far is on the drive.
pub fn sync(f: &File) -> Result<()> {
    if unsafe { libc::syncfs(f.as_raw_fd()) } == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

/// The faults seen so far, as btrfs counts them: the drive's own (writes, reads, flushes, lost writes), and blocks that were damaged when they were read.
/// Nothing ever takes one off the count, also when what was damaged is long gone.
pub fn faults(at: &Path) -> Result<(u64, u64)> {
    let mut b = [0u64; 129];
    (b[0], b[1]) = (1, 5);
    call(&File::open(at)?, DEV_STATS, b.as_mut_ptr().cast())?;
    Ok((b[3] + b[4] + b[5] + b[7], b[6]))
}

/// Reads all of it and compares it with its checksums, changing nothing. How many blocks were wrong.
pub fn read_all(at: &Path) -> Result<Vec<(&'static str, u64)>> {
    let mut b = [0u64; 128];
    (b[0], b[2], b[3]) = (1, u64::MAX, 1); // drive 1, to its end, read-only
    match call(&File::open(at)?, SCRUB, b.as_mut_ptr().cast()) {
        // A drive that may only be read (a stick's locked ones) has no such check: every file is read instead, which compares the same checksums.
        Err(e) if e.raw_os_error() == Some(libc::EROFS) => {
            let mut bad = 0;
            read_files(at, &mut vec![0; 4 << 20], &mut bad)?;
            return Ok([("files", bad)].into_iter().filter(|e| e.1 > 0).collect());
        }
        r => r?,
    }
    let p = &b[4..];
    Ok([("reading", p[4]), ("checksums", p[5]), ("headers", p[6]), ("first blocks", p[9]), ("beyond repair", p[11])].into_iter().filter(|e| e.1 > 0).collect())
}

/// Reads every file in a folder to its end; `bad`: how many files and folders couldn't be. An error that isn't the drive's stops it.
fn read_files(at: &Path, buf: &mut [u8], bad: &mut u64) -> Result<()> {
    use std::io::Read;
    let damaged = |e: &Error| matches!(e.raw_os_error(), Some(libc::EIO | libc::EUCLEAN));
    let list = match std::fs::read_dir(at) {
        Err(e) if damaged(&e) => {
            *bad += 1;
            return Ok(());
        }
        r => r?,
    };
    for e in list {
        let Ok(e) = e else {
            *bad += 1;
            continue;
        };
        let r = e.file_type().and_then(|t| {
            if t.is_dir() {
                return read_files(&e.path(), buf, bad);
            }
            if t.is_file() {
                let mut f = File::open(e.path())?;
                while f.read(buf)? > 0 {}
            }
            Ok(())
        });
        match r {
            Err(e) if damaged(&e) => *bad += 1,
            r => r?,
        }
    }
    Ok(())
}

/// `to` (new, empty) gets the same content as `from` without copying it: both use the same blocks until one is changed.
pub fn same_blocks(from: &File, to: &File) -> Result<()> {
    if unsafe { libc::ioctl(to.as_raw_fd(), FICLONE as _, from.as_raw_fd()) } < 0 { Err(Error::last_os_error()) } else { Ok(()) }
}

/// Makes the folder `to` with the owner, permissions and the rest that `from` has, without what's in it. Fine when it's there.
pub fn folder_like(from: &Path, to: &Path) -> Result<()> {
    if !to.is_dir() {
        std::fs::create_dir(to)?;
        as_it_was(from, to, &std::fs::symlink_metadata(from)?)?;
    }
    Ok(())
}

/// Copies a folder and all in it, as it is: owners, permissions, times, links, names shared by several (hard links), extra attributes.
/// Files share their blocks with the ones they came from. What isn't a file, folder or link (sockets) stays behind.
pub fn copy_tree(from: &Path, to: &Path) -> Result<u64> {
    let mut names = std::collections::HashMap::new();
    let mut n = 0;
    copy_in(from, to, &mut names, &mut n)?;
    Ok(n)
}

fn copy_in(from: &Path, to: &Path, names: &mut std::collections::HashMap<(u64, u64), std::path::PathBuf>, n: &mut u64) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(from)?;
    let t = m.file_type();
    if t.is_dir() {
        // (the top one may be there: a new subvolume)
        if !to.is_dir() {
            std::fs::create_dir(to)?;
        }
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_in(&e.path(), &to.join(e.file_name()), names, n)?;
        }
    } else if t.is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(from)?, to)?;
    } else if t.is_file() {
        if m.nlink() > 1 {
            if let Some(first) = names.get(&(m.dev(), m.ino())) {
                return std::fs::hard_link(first, to);
            }
            names.insert((m.dev(), m.ino()), to.to_path_buf());
        }
        let (mut a, mut b) = (File::open(from)?, File::options().write(true).create_new(true).open(to)?);
        if m.len() > 0 && same_blocks(&a, &b).is_err() {
            std::io::copy(&mut a, &mut b)?;
        }
    } else {
        return Ok(());
    }
    *n += 1;
    as_it_was(from, to, &m)
}

fn as_it_was(from: &Path, to: &Path, m: &std::fs::Metadata) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(Error::other);
    let (a, b) = (c(from)?, c(to)?);
    std::os::unix::fs::lchown(to, Some(m.uid()), Some(m.gid()))?;
    if !m.is_symlink() {
        std::fs::set_permissions(to, std::fs::Permissions::from_mode(m.mode() & 0o7777))?;
    }
    let mut list = vec![0u8; 65536];
    let n = unsafe { libc::llistxattr(a.as_ptr(), list.as_mut_ptr().cast(), list.len()) };
    for k in list[..n.max(0) as usize].split(|x| *x == 0).filter(|k| !k.is_empty()) {
        let k = std::ffi::CString::new(k).map_err(Error::other)?;
        let mut v = vec![0u8; 65536];
        let len = unsafe { libc::lgetxattr(a.as_ptr(), k.as_ptr(), v.as_mut_ptr().cast(), v.len()) };
        if len < 0 || unsafe { libc::lsetxattr(b.as_ptr(), k.as_ptr(), v.as_ptr().cast(), len as usize, 0) } != 0 {
            // (Debian's SELinux-style names mean nothing here; the ones programs keep, user.*, have to come along)
            if k.as_bytes().starts_with(b"user.") {
                return Err(Error::last_os_error());
            }
        }
    }
    let ts = |s: i64, n: i64| libc::timespec { tv_sec: s, tv_nsec: n as _ };
    let times = [ts(m.atime(), m.atime_nsec()), ts(m.mtime(), m.mtime_nsec())];
    if unsafe { libc::utimensat(libc::AT_FDCWD, b.as_ptr(), times.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) } != 0 {
        return Err(Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_block_is_read() {
        let mut b = vec![0u8; 4096];
        assert_eq!(read_super(&b), None);
        b[0x40..0x48].copy_from_slice(b"_BHRfS_M");
        b[0x20..0x30].copy_from_slice(&[0x0f, 0x0e, 0x0d, 0x0c, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        b[0x70..0x78].copy_from_slice(&(40u64 << 30).to_le_bytes());
        b[0x88] = 1;
        let s = read_super(&b).unwrap();
        assert_eq!((s.uuid.as_str(), s.total, s.used, s.devices), ("0f0e0d0c-0102-0304-0506-0708090a0b0c", 40 << 30, 0, 1));
        assert_eq!(read_super(&b[..100]), None);
    }

    #[test]
    fn room_is_counted_from_what_is_used() {
        const G: u64 = 1 << 30;
        // data once, metadata twice, and the reserve that's in the metadata
        assert_eq!(free_of(100 * G, &[1, 60 * G, 10 * G, 4 | 1 << 5, 2 * G, G, 1 << 49, G, G]), 87 * G);
        assert_eq!(free_of(G, &[1, G, G]), 0);
    }

    #[test]
    fn a_folder_is_copied_as_it_is() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let d = std::env::temp_dir().join(format!("hearth-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("a/in")).unwrap();
        std::fs::write(d.join("a/in/x"), "hello").unwrap();
        std::fs::set_permissions(d.join("a/in/x"), std::fs::Permissions::from_mode(0o750)).unwrap();
        std::fs::hard_link(d.join("a/in/x"), d.join("a/y")).unwrap();
        std::os::unix::fs::symlink("in/x", d.join("a/l")).unwrap();
        copy_tree(&d.join("a"), &d.join("b")).unwrap();
        let m = |p: &str| std::fs::symlink_metadata(d.join(p)).unwrap();
        assert_eq!(std::fs::read(d.join("b/l")).unwrap(), b"hello");
        assert_eq!((m("b/in/x").mode(), m("b/in/x").mtime_nsec()), (m("a/in/x").mode(), m("a/in/x").mtime_nsec()));
        assert_eq!(m("b/in/x").ino(), m("b/y").ino(), "still one file with two names");
        assert_eq!(m("b/in").mtime(), m("a/in").mtime());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
