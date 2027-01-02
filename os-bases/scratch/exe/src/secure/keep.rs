//! CryptProtectData: how a program keeps a password or a key of yours in a file without it standing there to be read.
//!
//! Each program space has a key of its own, 32 random bytes in `keys/yours`, which only your account on this PC may read. What's kept is encrypted with it
//! (AES-256-GCM), so it can't be read without that file, and a change to it is noticed. README.md says what that's good against and what not.
use std::{io::Write, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt}, path::{Path, PathBuf}};

use ring::{aead, hkdf, rand::{SecureRandom, SystemRandom}};

use super::room::{self, slice, text_w, Is};
use crate::{facts::*, k32, path, win::*};

const MARK: &[u8; 8] = b"BrackKp1";
fn place() -> PathBuf { path::real("C:\\").parent().unwrap_or(Path::new("/")).join("keys/yours") }

/// The space's key: made the first time it's needed. One that's there and isn't right is never written over, or all that was kept with it would be lost.
fn key(p: &Path, make: bool) -> Result<[u8; 32], u32> {
    for _ in 0..2 {
        match std::fs::read(p) {
            Ok(b) => {
                let m = std::fs::symlink_metadata(p).map_err(|e| from_io(&e))?;
                // (somebody else's, or one that others can read, keeps nothing)
                if !m.is_file() || m.uid() != unsafe { libc::getuid() } || m.mode() & 0o077 != 0 { return Err(ERROR_ACCESS_DENIED) }
                return b.try_into().map_err(|_| ERROR_FILE_CORRUPT)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && make => {}
            Err(e) => return Err(from_io(&e)),
        }
        let d = p.parent().unwrap_or(Path::new("/"));
        std::fs::create_dir_all(d).map_err(|e| from_io(&e))?;
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| from_io(&e))?;
        let mut b = [0u8; 32];
        SystemRandom::new().fill(&mut b).map_err(|_| ERROR_GEN_FAILURE)?;
        let new = d.join(format!("new-{}", std::process::id()));
        let _ = std::fs::remove_file(&new);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new).map_err(|e| from_io(&e))?;
        let done = f.write_all(&b).and_then(|_| f.sync_all()).map_err(|e| from_io(&e));
        // (put in its place only if there's none: two programs can begin at the same moment, and then the first one's counts)
        if done.is_ok() { let _ = std::fs::hard_link(&new, p); }
        let _ = std::fs::remove_file(&new);
        done?;
    }
    Err(ERROR_ACCESS_DENIED)
}

struct Long;
impl hkdf::KeyType for Long { fn len(&self) -> usize { 32 } }
/// A key for this one piece only: from the space's, what the program adds of its own, and a number that's never used twice.
fn for_one(key: &[u8; 32], own: &[u8], salt: &[u8]) -> Option<aead::LessSafeKey> {
    let mut k = [0u8; 32];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(key).expand(&[b"kept for a program", own], Long).ok()?.fill(&mut k).ok()?;
    Some(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, &k).ok()?))
}
/// mark (8), salt (32), how long the description is (4), the description, and then what's secret. All that's before the secret is checked along with it.
fn kept(key: &[u8; 32], secret: &[u8], own: &[u8], about: &[u8]) -> Option<Vec<u8>> {
    let mut salt = [0u8; 32];
    SystemRandom::new().fill(&mut salt).ok()?;
    let mut o = MARK.to_vec();
    o.extend(salt);
    o.extend((about.len() as u32).to_le_bytes());
    o.extend(about);
    let mut b = secret.to_vec();
    // (the key is for this piece alone, so the count within it can begin at 0)
    for_one(key, own, &salt)?.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key([0; 12]), aead::Aad::from(&o[..]), &mut b).ok()?;
    o.extend(b);
    Some(o)
}
fn opened(key: &[u8; 32], all: &[u8], own: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if !all.starts_with(MARK) { return None }
    let n = 44usize.checked_add(u32::from_le_bytes(all.get(40..44)?.try_into().ok()?) as usize)?;
    let about = all.get(44..n)?;
    let (head, rest) = all.split_at(n);
    let mut b = rest.to_vec();
    let k = for_one(key, own, &all[8..40])?.open_in_place(aead::Nonce::assume_unique_for_key([0; 12]), aead::Aad::from(head), &mut b).ok()?.len();
    b.truncate(k);
    Some((b, about.to_vec()))
}

unsafe fn blob(at: usize) -> Vec<u8> { if at == 0 { return Vec::new() } let b = Is(at, "CRYPT_INTEGER_BLOB"); slice(b.word("pbData"), b.four("cbData") as usize).to_vec() }
/// Memory the program gives back with LocalFree.
unsafe fn handed(b: &[u8]) -> usize { let p = k32::LocalAlloc(0, b.len().max(1)); std::ptr::copy_nonoverlapping(b.as_ptr(), p as *mut u8, b.len()); p }
/// Asking the person each time isn't here: then it isn't kept as if it did.
unsafe fn asks(p: usize) -> bool { p != 0 && Is(p, "CRYPTPROTECT_PROMPTSTRUCT").four("dwPromptFlags") != 0 }

win! {
    fn CryptProtectData(from: usize, about: usize, own: usize, x: usize, prompt: usize, flags: u32, to: usize) -> i32 {
        if from == 0 || to == 0 { set_error(ERROR_INVALID_PARAMETER); return 0 }
        if asks(prompt) { set_error(ERROR_NOT_SUPPORTED); return 0 }
        let about: Vec<u8> = if about == 0 { Vec::new() } else { w(&text_w(about, u32::MAX)).into_iter().chain([0]).flat_map(u16::to_le_bytes).collect() };
        let k = match key(&place(), true) { Ok(k) => k, Err(e) => { set_error(e); return 0 } };
        let Some(b) = kept(&k, &blob(from), &blob(own), &about) else { set_error(ERROR_GEN_FAILURE); return 0 };
        Is(to, "CRYPT_INTEGER_BLOB").set_blob(b.len(), handed(&b));
        1
    }
    fn CryptUnprotectData(from: usize, about: usize, own: usize, x: usize, prompt: usize, flags: u32, to: usize) -> i32 {
        if from == 0 || to == 0 { set_error(ERROR_INVALID_PARAMETER); return 0 }
        // (without a key nothing was ever kept here: what it has is from somewhere else)
        let k = match key(&place(), false) { Ok(k) => k, Err(ERROR_FILE_NOT_FOUND) => { set_error(ERROR_INVALID_DATA); return 0 } Err(e) => { set_error(e); return 0 } };
        let Some((b, t)) = opened(&k, &blob(from), &blob(own)) else { set_error(ERROR_INVALID_DATA); return 0 };
        Is(to, "CRYPT_INTEGER_BLOB").set_blob(b.len(), handed(&b));
        if about != 0 { room::set(about, handed(if t.is_empty() { &[0, 0] } else { &t })); }
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_right_key_opens_it() {
        let (a, b) = ([7u8; 32], [8u8; 32]);
        let x = kept(&a, b"a password", b"salt", b"d\0").unwrap();
        assert_eq!(opened(&a, &x, b"salt").unwrap(), (b"a password".to_vec(), b"d\0".to_vec()));
        assert!(opened(&b, &x, b"salt").is_none() && opened(&a, &x, b"").is_none() && opened(&a, b"something else", b"").is_none() && opened(&a, &x[..50], b"salt").is_none());
        assert!(!x.windows(8).any(|w| w == b"password") && x != kept(&a, b"a password", b"salt", b"d\0").unwrap());
        // (each part of it counts, the description too)
        for i in 0..x.len() { let mut y = x.clone(); y[i] ^= 1; assert!(opened(&a, &y, b"salt").is_none(), "{i}"); }
        assert!(opened(&a, &kept(&a, b"", b"", b"").unwrap(), b"").unwrap().0.is_empty());
    }
    #[test]
    fn the_key_is_made_once_and_never_written_over() {
        let d = std::env::temp_dir().join(format!("brackhorn-keys-{}", std::process::id()));
        let p = d.join("keys/yours");
        assert_eq!(key(&p, false), Err(ERROR_FILE_NOT_FOUND));
        let k = key(&p, true).unwrap();
        assert!(key(&p, true) == Ok(k) && key(&p, false) == Ok(k) && std::fs::metadata(&p).unwrap().mode() & 0o777 == 0o600);
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(key(&p, true), Err(ERROR_ACCESS_DENIED));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::write(&p, b"half").unwrap();
        assert!(key(&p, true) == Err(ERROR_FILE_CORRUPT) && std::fs::read(&p).unwrap() == b"half");
        std::fs::remove_file(&p).unwrap();
        let _ = std::fs::remove_dir(d.join("keys"));
        let _ = std::fs::remove_dir(&d);
    }
}
