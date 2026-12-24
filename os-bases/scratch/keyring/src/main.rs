//! hearth-keyring: a second copy of your saved passwords. GNOME Keyring keeps them in ~/.local/share/keyrings, encrypted
//! with your sign-in password, and replaces a file only when the new one is written whole. This keeps NAME.keyring.bak
//! beside each one, so a file a failing drive broke comes back by itself.
//!
//!   hearth-keyring check    before the keyring starts (PAM, at sign-in): a broken file is set aside as NAME.keyring.broken and
//!                           its .bak takes its place. As root it first becomes the person signing in (PAM_USER).
//!   hearth-keyring keep     while you're signed in: copies each file to its .bak when it has changed and is whole
//!
//! It copies the encrypted files as they are: it can't read a password, and never writes anything but file names to a log.

use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::exit;

const MAGIC: &[u8; 16] = b"GnomeKeyring\n\r\0\n";

/// Reads GNOME Keyring's file from the front, as its own reader does (gkm-secret-binary.c).
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn num(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn text(&mut self) -> Option<()> {
        match self.num()? {
            0xffff_ffff => Some(()), // no text at all
            n => self.take(n as usize).map(|_| ()),
        }
    }
}

/// Nothing of the file is missing: every part it says it has is there, up to the end of the encrypted one.
fn whole(file: &[u8]) -> bool {
    if file.starts_with(b"[keyring]") {
        return true; // one its owner chose to keep without a password
    }
    let mut r = Reader(file);
    let mut walk = || -> Option<bool> {
        if r.take(16)? != MAGIC || r.take(4)? != [0, 0, 0, 0] {
            return Some(false);
        }
        r.text()?; // its name
        r.take(8 + 8 + 4 + 4 + 4 + 8 + 16)?; // made, changed, flags, lock time, rounds, salt, four spare numbers
        for _ in 0..r.num()? {
            r.take(8)?; // the item's number and kind
            for _ in 0..r.num()? {
                r.text()?;
                match r.num()? {
                    0 => r.text()?,
                    1 => r.take(4).map(|_| ())?,
                    _ => return Some(false),
                }
            }
        }
        let n = r.num()? as usize;
        Some(n > 0 && n % 16 == 0 && r.0.len() >= n)
    };
    walk().unwrap_or(false)
}

fn with(path: &Path, end: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(end);
    p.into()
}

/// Written whole beside it, onto the drive, then in its place.
fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    let new = with(path, ".new");
    let _ = fs::remove_file(&new);
    let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(&new, path)?;
    fs::File::open(path.parent().unwrap_or(Path::new("/")))?.sync_all()
}

fn keyrings(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "keyring") && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())).collect();
    v.sort();
    v
}

/// Puts back what's broken. What was found is never deleted. The names that came back.
fn check(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut back = vec![];
    for k in keyrings(dir) {
        if whole(&fs::read(&k)?) {
            continue;
        }
        let Some(good) = fs::read(with(&k, ".bak")).ok().filter(|b| whole(b)) else { continue };
        fs::copy(&k, with(&k, ".broken"))?;
        write(&k, &good)?;
        back.push(k);
    }
    Ok(back)
}

/// The second copies, where the file has changed and is whole.
fn copy(dir: &Path) -> io::Result<usize> {
    let mut n = 0;
    for k in keyrings(dir) {
        let Ok(now) = fs::read(&k) else { continue }; // it was replaced just now: that change is told too
        let bak = with(&k, ".bak");
        if whole(&now) && fs::read(&bak).map_or(true, |b| b != now) {
            write(&bak, &now)?;
            n += 1;
        }
    }
    Ok(n)
}

/// Copies at every change; waits for the next one without using the processor.
fn keep(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let path = CString::new(dir.as_os_str().as_bytes())?;
    unsafe {
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        if fd < 0 || libc::inotify_add_watch(fd, path.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_ONLYDIR) < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buf = [0u8; 4096];
        loop {
            if let Err(e) = copy(dir) {
                eprintln!("hearth-keyring: the second copy couldn't be made ({e}); trying again at the next change");
            }
            if libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return Err(io::Error::last_os_error());
            }
        }
    }
}

/// Root becomes the person signing in, for good, before it touches anything of theirs. Their home folder.
fn become_person() -> Option<PathBuf> {
    unsafe {
        if libc::getuid() != 0 {
            return std::env::var_os("HOME").map(PathBuf::from);
        }
        let name = CString::new(std::env::var("PAM_USER").ok()?).ok()?;
        let pw = libc::getpwnam(name.as_ptr());
        if pw.is_null() || (*pw).pw_uid == 0 {
            return None;
        }
        let (uid, gid) = ((*pw).pw_uid, (*pw).pw_gid);
        let home = PathBuf::from(std::ffi::OsStr::from_bytes(CStr::from_ptr((*pw).pw_dir).to_bytes()));
        if libc::initgroups(name.as_ptr(), gid) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 || libc::getuid() != uid || libc::geteuid() != uid {
            return None;
        }
        Some(home)
    }
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or_default();
    if what == "check" && std::env::var("PAM_TYPE").is_ok_and(|t| t != "open_session") {
        return;
    }
    if what != "check" && what != "keep" {
        eprintln!("usage: hearth-keyring check|keep");
        exit(2);
    }
    let Some(home) = become_person() else { exit(if what == "check" { 0 } else { 1 }) };
    let dir = home.join(".local/share/keyrings");
    if what == "check" {
        unsafe { libc::alarm(5) }; // somebody is waiting to sign in: a drive that doesn't answer ends this, not that
    }
    let r = if what == "keep" {
        keep(&dir)
    } else {
        check(&dir).map(|back| {
            for k in back {
                eprintln!("hearth-keyring: {} was broken: its second copy is back in place", k.display());
            }
        })
    };
    if let Err(e) = r {
        eprintln!("hearth-keyring: {what}: {e}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(v: &mut Vec<u8>, s: &str) {
        v.extend((s.len() as u32).to_be_bytes());
        v.extend(s.as_bytes());
    }

    /// A file as GNOME Keyring writes it, with one item and N encrypted bytes.
    fn sample(n: usize) -> Vec<u8> {
        let mut v = MAGIC.to_vec();
        v.extend([0; 4]);
        text(&mut v, "Login");
        v.extend([0; 52]);
        v.extend(1u32.to_be_bytes());
        v.extend([0; 8]);
        v.extend(2u32.to_be_bytes());
        text(&mut v, "app");
        v.extend(0u32.to_be_bytes());
        text(&mut v, "a hash");
        text(&mut v, "port");
        v.extend(1u32.to_be_bytes());
        v.extend([0; 4]);
        v.extend((n as u32).to_be_bytes());
        v.extend(vec![7; n]);
        v
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-keyring-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_cut_file_isnt_whole() {
        let s = sample(64);
        assert!(whole(&s) && whole(b"[keyring]\ndisplay-name=x\n"));
        for n in 0..s.len() {
            assert!(!whole(&s[..n]), "cut at {n}");
        }
        assert!(!whole(&vec![0; s.len()]) && !whole(&sample(0)));
    }

    #[test]
    fn a_broken_file_comes_back_and_is_kept_aside() {
        let d = folder("back");
        let k = d.join("login.keyring");
        fs::write(&k, sample(32)).unwrap();
        assert_eq!(copy(&d).unwrap(), 1);
        assert_eq!(copy(&d).unwrap(), 0, "nothing changed: nothing written");
        fs::write(&k, b"").unwrap();
        assert_eq!(copy(&d).unwrap(), 0, "a broken file never goes over the good copy");
        assert_eq!(check(&d).unwrap(), vec![k.clone()]);
        assert_eq!(fs::read(&k).unwrap(), sample(32));
        assert!(d.join("login.keyring.broken").exists());
        assert!(check(&d).unwrap().is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn without_a_good_copy_nothing_is_touched() {
        let d = folder("none");
        fs::write(d.join("login.keyring"), b"half").unwrap();
        fs::write(d.join("login.keyring.bak"), b"half too").unwrap();
        assert!(check(&d).unwrap().is_empty());
        assert_eq!(fs::read(d.join("login.keyring")).unwrap(), b"half");
        fs::remove_dir_all(d).unwrap();
    }
}
