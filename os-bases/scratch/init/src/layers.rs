//! Hearth Store updates of the system itself: the kernel, the graphics drivers, firmware, the compositor, Mantel, the
//! C library... Each is a *layer*: one squashfs file with the part's files at their usual places (/usr/lib/...), kept
//! on the data partition. What starts together is a *set*, named like the entry hearth-boot starts it by (g1, g2...):
//! a system slot with its layers on top, newest last. Nothing in the slot itself is ever changed.
//!
//!   /data/system/layers/<id>-<version>.sqfs    the files
//!   /data/system/sets/g3.json                  {"entry": "g3", "slot": "a", "title": "...", "made": 1766500000,
//!                                               "layers": [{"id", "version", "file", "sha256", "size", "restart"}]}
//!
//! A set never changes once it's written: an update makes a new one, tried once at the next start (../state). So
//! going back is starting the old one, whatever the new one brought, its kernel included.

use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const SYSTEM: &str = "/data/system";

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: String,
    pub version: String,
    /// Its file's name in the layers folder.
    pub file: String,
    pub sha256: String,
    pub size: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub entry: String,
    pub slot: String,
    pub title: String,
    pub made: u64,
    pub layers: Vec<Layer>,
}

/// Names that can be part of a file name.
pub fn safe(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.+".contains(&c))
}

impl Layer {
    pub fn from_json(v: &Value) -> Option<Layer> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let (id, version) = (s("id")?, s("version")?);
        let l = Layer { file: s("file").unwrap_or_else(|| format!("{id}-{version}.sqfs")), sha256: s("sha256")?.to_lowercase(), size: v.get("size")?.as_u64()?, name: s("name").unwrap_or_else(|| id.clone()), id, version };
        (safe(&l.id) && safe(&l.version) && safe(&l.file) && l.sha256.len() == 64).then_some(l)
    }

    pub fn json(&self) -> Value {
        json!({"id": self.id, "version": self.version, "file": self.file, "sha256": self.sha256, "size": self.size, "name": self.name})
    }
}

impl Set {
    pub fn file(system: &Path, entry: &str) -> PathBuf {
        system.join("sets").join(format!("{entry}.json"))
    }

    pub fn read(system: &Path, entry: &str) -> Result<Set, String> {
        if !crate::slots::is_entry(entry) {
            return Err(format!("{entry} isn't a set's name"));
        }
        let f = Set::file(system, entry);
        let t = std::fs::read_to_string(&f).map_err(|e| format!("can't read {}: {e}", f.display()))?;
        let v: Value = serde_json::from_str(&t).map_err(|e| format!("{} is damaged: {e}", f.display()))?;
        let slot = v["slot"].as_str().filter(|s| *s == "a" || *s == "b").ok_or("the set doesn't say its slot")?;
        let layers = v["layers"].as_array().ok_or("the set has no list")?;
        let read: Vec<Layer> = layers.iter().filter_map(Layer::from_json).collect();
        if read.len() != layers.len() {
            return Err(format!("{} has a part that can't be read", f.display()));
        }
        Ok(Set { entry: entry.into(), slot: slot.into(), title: v["title"].as_str().unwrap_or("").into(), made: v["made"].as_u64().unwrap_or(0), layers: read })
    }

    pub fn write(&self, system: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(system.join("sets"))?;
        let v = json!({"entry": self.entry, "slot": self.slot, "title": self.title, "made": self.made, "layers": self.layers.iter().map(Layer::json).collect::<Vec<_>>()});
        crate::etc::replace(&Set::file(system, &self.entry), &(serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"), 0o644)
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256_of(f: &Path) -> std::io::Result<String> {
    let mut h = Sha256::new();
    let mut r = std::fs::File::open(f)?;
    let mut b = vec![0u8; 1 << 20];
    loop {
        match r.read(&mut b)? {
            0 => return Ok(hex(&h.finalize())),
            n => h.update(&b[..n]),
        }
    }
}

/// How many bytes of a squashfs file or partition are the file system (the rest is padding); None if it isn't one.
pub fn squashfs_size(start: &[u8]) -> Option<u64> {
    (start.len() >= 96 && &start[0..4] == b"hsqs").then(|| u64::from_le_bytes(start[40..48].try_into().unwrap()))
}

/// Whether a layer's file is what the set says: always its size and that it's a squashfs; its SHA-256 too when
/// `whole` (the first start with it).
pub fn check(system: &Path, l: &Layer, whole: bool) -> Result<PathBuf, String> {
    let f = system.join("layers").join(&l.file);
    let len = std::fs::metadata(&f).map_err(|e| format!("{} {}: its file can't be read ({e})", l.name, l.version))?.len();
    let mut head = [0u8; 96];
    let sq = std::fs::File::open(&f).and_then(|mut h| h.read_exact(&mut head)).ok().and_then(|_| squashfs_size(&head));
    if len != l.size || sq.is_none_or(|n| n > len) {
        return Err(format!("{} {}: its file is damaged", l.name, l.version));
    }
    if whole && sha256_of(&f).map_err(|e| e.to_string())? != l.sha256 {
        return Err(format!("{} {}: its file isn't what the Store sent", l.name, l.version));
    }
    Ok(f)
}

#[repr(C)]
struct LoopInfo64 {
    device: u64,
    inode: u64,
    rdevice: u64,
    offset: u64,
    sizelimit: u64,
    number: u32,
    encrypt_type: u32,
    encrypt_key_size: u32,
    flags: u32,
    file_name: [u8; 64],
    crypt_name: [u8; 64],
    encrypt_key: [u8; 32],
    init: [u64; 2],
}

#[repr(C)]
struct LoopConfig {
    fd: u32,
    block_size: u32,
    info: LoopInfo64,
    reserved: [u64; 8],
}

/// Gives a file a loop device, read-only, which goes away by itself when it's unmounted.
pub fn loop_device(file: &Path) -> std::io::Result<(std::fs::File, String)> {
    let back = std::fs::File::open(file)?;
    let control = std::fs::File::options().read(true).write(true).open("/dev/loop-control")?;
    for _ in 0..16 {
        let n = unsafe { libc::ioctl(control.as_raw_fd(), 0x4C82 as _) }; // LOOP_CTL_GET_FREE
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let path = format!("/dev/loop{n}");
        crate::gpt::wait_for(&path);
        let dev = std::fs::File::open(&path)?;
        let mut c: LoopConfig = unsafe { std::mem::zeroed() };
        c.fd = back.as_raw_fd() as u32;
        c.info.flags = 1 | 4; // read-only, goes away by itself
        if unsafe { libc::ioctl(dev.as_raw_fd(), 0x4C0A as _, &c) } == 0 { // LOOP_CONFIGURE
            return Ok((dev, path));
        }
        let e = std::io::Error::last_os_error();
        // another program took it first: the next one
        if e.raw_os_error() != Some(libc::EBUSY) {
            return Err(e);
        }
    }
    Err(std::io::ErrorKind::ResourceBusy.into())
}

/// The versions a system came with (/usr/share/hearth/parts.json: {"mesa": "25.3.2", ...}).
pub fn built_in(root: &Path) -> std::collections::BTreeMap<String, String> {
    let v: Value = std::fs::read(root.join("usr/share/hearth/parts.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    v.as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default()
}

/// Whether version `a` is newer than `b` (numbers compared as numbers: 1.10 is newer than 1.9).
pub fn newer(a: &str, b: &str) -> bool {
    let split = |s: &str| -> Vec<(u64, String)> {
        s.split(['.', '-', '_', '+'])
            .map(|p| {
                let n = p.find(|c: char| !c.is_ascii_digit()).unwrap_or(p.len());
                (p[..n].parse().unwrap_or(0), p[n..].to_string())
            })
            .collect()
    };
    split(a) > split(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("1.10", "1.9") && newer("25.3.3", "25.3.2") && newer("1.18.1", "1.18"));
        assert!(!newer("1.9", "1.9") && !newer("1.9", "1.10"));
    }

    #[test]
    fn a_set_is_read_back_and_a_damaged_one_refused() {
        let d = std::env::temp_dir().join(format!("hearth-sets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("layers")).unwrap();
        let mut body = vec![0u8; 5000];
        body[..4].copy_from_slice(b"hsqs");
        body[40..48].copy_from_slice(&4096u64.to_le_bytes());
        std::fs::write(d.join("layers/mesa-2.sqfs"), &body).unwrap();
        let sha = sha256_of(&d.join("layers/mesa-2.sqfs")).unwrap();
        let l = Layer { id: "mesa".into(), version: "2".into(), file: "mesa-2.sqfs".into(), sha256: sha, size: 5000, name: "Graphics drivers".into() };
        let s = Set { entry: "g1".into(), slot: "a".into(), title: "t".into(), made: 5, layers: vec![l.clone()] };
        s.write(&d).unwrap();
        assert_eq!(Set::read(&d, "g1").unwrap(), s);
        assert!(Set::read(&d, "../g1").is_err());
        assert!(check(&d, &l, true).is_ok());
        // one byte changed: the first start with it finds out
        body[3000] = 1;
        std::fs::write(d.join("layers/mesa-2.sqfs"), &body).unwrap();
        assert!(check(&d, &l, true).unwrap_err().contains("isn't what the Store sent"));
        // cut off: every start does
        std::fs::write(d.join("layers/mesa-2.sqfs"), &body[..3000]).unwrap();
        assert!(check(&d, &l, false).unwrap_err().contains("damaged"));
        assert!(Layer::from_json(&json!({"id": "../x", "version": "1", "sha256": "a".repeat(64), "size": 1})).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
