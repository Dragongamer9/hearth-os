//! One `.hearth` file (../../apps/HEARTH-PACKAGE.md, "The file"): written, signed, and read again with everything about it checked.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use backhand::{compression::Compressor, FilesystemCompressor, FilesystemWriter, NodeHeader};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

type R<T> = Result<T, String>;

const MAGIC: &[u8; 8] = b"HEARTH\0\x01";
const MOST: usize = 1 << 20;
const PAGE: u64 = 4096;

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// This PC's own key, made when it's first needed. It signs what was converted here, and never leaves.
pub fn own_key(at: &Path) -> R<SigningKey> {
    if let Ok(b) = std::fs::read(at) {
        return Ok(SigningKey::from_bytes(&b.try_into().map_err(|_| "this PC's own key is damaged")?));
    }
    let mut k = [0u8; 32];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut k)).map_err(e2s)?;
    use std::os::unix::fs::OpenOptionsExt;
    let new = at.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let mut f = File::options().write(true).create_new(true).mode(0o600).open(&new).map_err(e2s)?;
    f.write_all(&k).and_then(|()| f.sync_all()).and_then(|()| std::fs::rename(&new, at)).map_err(e2s)?;
    Ok(SigningKey::from_bytes(&k))
}

/// A file opened when it's read and closed at its end: a system has more files than may be open.
struct Later(PathBuf, Option<File>, bool);

impl Read for Later {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.2 {
            return Ok(0);
        }
        if self.1.is_none() {
            self.1 = Some(File::open(&self.0)?);
        }
        let n = self.1.as_mut().unwrap().read(b)?;
        if n == 0 && !b.is_empty() {
            self.1 = None;
            self.2 = true;
        }
        Ok(n)
    }
}

/// A squashfs of these folders, one after the other in one tree (where each goes in it). All of it is root's, with no more rights than a
/// file needs. `over`: what the tree will lie over: a folder that hides what was there says so file by file.
pub fn squash(trees: &[(PathBuf, String)], over: &[PathBuf], to: &mut (impl Write + Seek)) -> R<()> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let mut w = FilesystemWriter::default();
    w.set_compressor(FilesystemCompressor::new(Compressor::Zstd, None).map_err(e2s)?);
    w.set_root_mode(0o755);
    let head = |mode: u32| NodeHeader { permissions: (mode & 0o755) as u16, uid: 0, gid: 0, mtime: 0 };
    let mut made = std::collections::BTreeSet::new();
    for (tree, at) in trees {
        let mut todo = vec![PathBuf::new()];
        // (one that's a single file, as some of Nix's are, is no folder itself)
        let single = tree.symlink_metadata().is_ok_and(|m| !m.is_dir());
        for p in Path::new(at).ancestors().skip(single as usize).collect::<Vec<_>>().into_iter().rev().filter(|p| p.components().count() > 0) {
            if made.insert(p.to_path_buf()) {
                w.push_dir(p, head(0o755)).map_err(e2s)?;
            }
        }
        while let Some(d) = todo.pop() {
            // (nothing added is the tree itself: joined, it would end in a "/", which no file does)
            let (full, there) = if d.as_os_str().is_empty() { (tree.clone(), PathBuf::from(at)) } else { (tree.join(&d), Path::new(at).join(&d)) };
            if full.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
                // (one file on its own: Nix has those)
                put(&mut w, &full, &there, &head)?;
                continue;
            }
            let mut l: Vec<_> = std::fs::read_dir(&full).map_err(|e| format!("{}: {e}", full.display()))?.flatten().map(|e| e.file_name()).collect();
            l.sort();
            if hides(&full) {
                for o in over {
                    for e in std::fs::read_dir(o.join(&d)).into_iter().flatten().flatten().filter(|e| !l.contains(&e.file_name())) {
                        let gone = Path::new(at).join(&d).join(e.file_name());
                        if made.insert(gone.clone()) {
                            w.push_char_device(0, &gone, head(0)).map_err(e2s)?;
                        }
                    }
                }
            }
            for n in l {
                let (p, to) = (d.join(&n), Path::new(at).join(&d).join(&n));
                let m = tree.join(&p).symlink_metadata().map_err(e2s)?;
                if m.is_dir() {
                    if made.insert(to.clone()) {
                        w.push_dir(&to, head(m.mode() | 0o555)).map_err(e2s)?;
                    }
                    todo.push(p);
                } else if m.file_type().is_char_device() && m.rdev() == 0 {
                    w.push_char_device(0, &to, head(0)).map_err(e2s)?;
                } else {
                    put(&mut w, &tree.join(&p), &to, &head)?;
                }
            }
        }
    }
    w.write(to).map_err(e2s)?;
    Ok(())
}

fn put<'a>(w: &mut FilesystemWriter<'a, 'a, 'a>, from: &Path, to: &Path, head: &dyn Fn(u32) -> NodeHeader) -> R<()> {
    use std::os::unix::fs::MetadataExt;
    let m = from.symlink_metadata().map_err(e2s)?;
    if m.is_symlink() {
        w.push_symlink(std::fs::read_link(from).map_err(e2s)?, to, head(0o755)).map_err(e2s)
    } else if m.is_file() {
        w.push_file(Later(from.into(), None, false), to, head(m.mode() | 0o444)).map_err(e2s)
    } else {
        Ok(()) // a socket, a pipe: nothing of a package
    }
}

/// A folder made anew in a layer, that hides what the layers under it had there.
fn hides(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let (Ok(p), mut b) = (std::ffi::CString::new(p.as_os_str().as_bytes()), [0u8; 4]) else { return false };
    let n = unsafe { libc::lgetxattr(p.as_ptr(), c"user.overlay.opaque".as_ptr(), b.as_mut_ptr().cast(), b.len()) };
    n > 0 && b[0] == b'y'
}

fn signed(manifest: &[u8]) -> Vec<u8> {
    [b"hearth-package-1\0", manifest].concat()
}

/// Writes a package: the manifest gets the size and SHA-256 of its files, and the key's signature goes over it.
pub fn write(to: &Path, mut manifest: Value, trees: &[(PathBuf, String)], over: &[PathBuf], key: &SigningKey) -> R<Value> {
    let half = to.with_extension("half");
    let files = to.with_extension("files");
    let mut f = File::options().read(true).write(true).create(true).truncate(true).open(&files).map_err(e2s)?;
    squash(trees, over, &mut f)?;
    let (size, sum) = sum_from(&mut f, 0)?;
    manifest["files"] = serde_json::json!({"size": size, "sha256": sum});
    let text = serde_json::to_vec(&manifest).map_err(e2s)?;
    if text.len() > MOST {
        return Err("what it says about itself is too long".into());
    }
    let mut out = File::create(&half).map_err(e2s)?;
    let mut head = MAGIC.to_vec();
    head.extend((text.len() as u32).to_le_bytes());
    head.extend(&text);
    head.extend(1u16.to_le_bytes());
    head.extend(key.verifying_key().to_bytes());
    head.extend(key.sign(&signed(&text)).to_bytes());
    head.resize(head.len().div_ceil(PAGE as usize) * PAGE as usize, 0);
    f.seek(SeekFrom::Start(0)).map_err(e2s)?;
    out.write_all(&head).and_then(|()| io::copy(&mut f, &mut out)).and_then(|_| out.sync_all()).map_err(e2s)?;
    let _ = std::fs::remove_file(&files);
    std::fs::rename(&half, to).map_err(e2s)?;
    Ok(manifest)
}

fn sum_from(f: &mut File, at: u64) -> R<(u64, String)> {
    f.seek(SeekFrom::Start(at)).map_err(e2s)?;
    let mut h = Sha256::new();
    let n = io::copy(f, &mut h).map_err(e2s)?;
    Ok((n, hex(&h.finalize())))
}

#[derive(Debug)]
pub struct Opened {
    pub manifest: Value,
    /// Whose signatures are on it, each one right.
    pub keys: Vec<[u8; 32]>,
    /// Where its files (a squashfs) begin.
    pub files_at: u64,
}

const MAY: [&str; 2] = ["your files", "the internet"];

/// Reads a package and checks all of it. One that isn't signed, isn't whole, was changed, or says a word Hearth doesn't know isn't opened.
pub fn open(p: &Path) -> R<Opened> {
    const NOT: &str = "this file isn't whole, or isn't a .hearth";
    let mut f = File::open(p).map_err(e2s)?;
    let mut b = [0u8; 12];
    f.read_exact(&mut b).map_err(|_| NOT)?;
    let n = u32::from_le_bytes(b[8..].try_into().unwrap()) as usize;
    if &b[..8] != MAGIC || n > MOST {
        return Err(NOT.into());
    }
    let mut text = vec![0; n];
    f.read_exact(&mut text).map_err(|_| NOT)?;
    let mut c = [0u8; 2];
    f.read_exact(&mut c).map_err(|_| NOT)?;
    let mut keys = Vec::new();
    for _ in 0..u16::from_le_bytes(c).min(16) {
        let (mut k, mut s) = ([0u8; 32], [0u8; 64]);
        f.read_exact(&mut k).and_then(|()| f.read_exact(&mut s)).map_err(|_| NOT)?;
        VerifyingKey::from_bytes(&k).and_then(|v| v.verify_strict(&signed(&text), &Signature::from_bytes(&s))).map_err(|_| "somebody changed this file after it was made: it isn't installed")?;
        keys.push(k);
    }
    if keys.is_empty() {
        return Err("nobody signed this file: it isn't installed".into());
    }
    let manifest: Value = serde_json::from_slice(&text).map_err(|_| NOT)?;
    let files_at = f.stream_position().map_err(e2s)?.div_ceil(PAGE) * PAGE;
    let (size, sum) = sum_from(&mut f, files_at)?;
    if manifest["files"]["size"] != size || manifest["files"]["sha256"] != sum {
        return Err("its files aren't what its maker signed: it isn't installed".into());
    }
    let id = manifest["id"].as_str().unwrap_or("");
    let version = manifest["version"].as_str().unwrap_or("");
    let plain = |s: &str| !s.is_empty() && s.len() < 200 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || ".+-_~:".contains(c));
    if !plain(id) || !plain(version) {
        return Err("it has no name or version Hearth can use".into());
    }
    if let Some(w) = manifest["may"].as_array().into_iter().flatten().find(|w| !MAY.contains(&w.as_str().unwrap_or(""))) {
        return Err(format!("it wants something this Hearth doesn't know ({w}): it isn't installed"));
    }
    Ok(Opened { manifest, keys, files_at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn written_read_and_every_change_is_seen() {
        let d = std::env::temp_dir().join(format!("hearth-package-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("t/usr/bin")).unwrap();
        std::fs::write(d.join("t/usr/bin/x"), "hello").unwrap();
        std::os::unix::fs::symlink("x", d.join("t/usr/bin/y")).unwrap();
        let key = own_key(&d.join("key")).unwrap();
        assert_eq!(own_key(&d.join("key")).unwrap().to_bytes(), key.to_bytes(), "made once");
        let p = d.join("x.hearth");
        write(&p, json!({"id": "test.x", "version": "1", "may": ["your files"]}), &[(d.join("t"), "".into())], &[], &key).unwrap();
        let o = open(&p).unwrap();
        assert_eq!((o.manifest["id"].as_str(), o.keys.len(), o.files_at % 4096), (Some("test.x"), 1, 0));
        let whole = std::fs::read(&p).unwrap();
        assert_eq!(&whole[o.files_at as usize..][..4], b"hsqs");
        // the same folder gives the same bytes
        write(&d.join("again.hearth"), json!({"id": "test.x", "version": "1", "may": ["your files"]}), &[(d.join("t"), "".into())], &[], &key).unwrap();
        assert_eq!(whole, std::fs::read(d.join("again.hearth")).unwrap());
        // Nix's: one part is a folder, one a single file, one a link, each in its own place
        let parts = [("t", "nix/store/a"), ("t/usr/bin/x", "nix/store/b.sh"), ("t/usr/bin/y", "nix/store/c")].map(|(f, t)| (d.join(f), t.to_string()));
        write(&d.join("nix.hearth"), json!({"id": "test.nix", "version": "1"}), &parts, &[], &key).unwrap();
        assert!(open(&d.join("nix.hearth")).is_ok());
        // one byte anywhere that counts
        for at in [0, 9, 20, 12 + o.manifest.to_string().len() + 40, o.files_at as usize + 100, whole.len() - 1] {
            let mut b = whole.clone();
            b[at] ^= 1;
            std::fs::write(&p, &b).unwrap();
            assert!(open(&p).is_err(), "byte {at}");
        }
        std::fs::write(&p, &whole[..whole.len() - 4096]).unwrap();
        assert!(open(&p).is_err(), "cut off");
        write(&p, json!({"id": "test.x", "version": "1", "may": ["your bank"]}), &[(d.join("t"), "".into())], &[], &key).unwrap();
        assert!(open(&p).unwrap_err().contains("doesn't know"));
        write(&p, json!({"id": "../x", "version": "1"}), &[(d.join("t"), "".into())], &[], &key).unwrap();
        assert!(open(&p).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
