//! The `.brackhorn` package (../apps/BRACKHORN-PACKAGE.md): one file with an app in it, signed by whoever made it.
//!
//!   "BRKHORN" 0x01          what this is, and the format's version
//!   u32, little-endian      how long the manifest is (at most 1 MiB)
//!   the manifest            JSON
//!   u16                     how many signatures; each: the key (32 bytes), its Ed25519 signature (64 bytes)
//!   zeros                   up to the next 4,096 bytes
//!   the packs               squashfs files, one after the other, each from a place that's a multiple of 4,096
//!
//! A signature is over `SIGNED` and the manifest's exact bytes. The manifest has every pack's size and SHA-256, so one signature vouches for
//! all of it. Packs are laid over each other, the last one on top: an update only brings a pack with what changed.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub mod make;

pub type R<T> = Result<T, String>;
pub const MAGIC: &[u8; 8] = b"BRKHORN\x01";
pub const SIGNED: &[u8] = b"brackhorn-package-1\0";
pub const BLOCK: u64 = 4096;
const MOST: usize = 1 << 20;
/// More would make every file that's opened slower to find.
pub const MOST_PACKS: usize = 12;

pub fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()).flatten()
}

/// A name that can be a file's or a folder's: an app's id, a version, a command.
pub fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.+".contains(&c))
}

/// A place inside the package, never out of it.
pub fn inside(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.chars().any(char::is_control) && !p.split('/').any(|x| x.is_empty() || x == ".." || x == ".")
}

/// What an app may ask for, and how the install window says it.
pub const MAY: [(&str, &str); 7] = [
    ("files", "Use your files"),
    ("internet", "Use the internet"),
    ("network", "Let other devices reach it"),
    ("background", "Run something in the background"),
    ("camera", "Use the camera"),
    ("microphone", "Use the microphone"),
    ("full", "Run a part with full rights over this PC"),
];

const WORDS: [&str; 24] = [
    "id", "name", "version", "channel", "maker", "site", "licence", "about", "for", "installed", "packs", "commands", "menu", "services", "user-services", "start", "may", "why", "needs", "keeps", "data", "check", "new",
    "icon",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    pub v: Value,
    pub packs: Vec<Pack>,
}

impl Manifest {
    /// Strict: a word this system doesn't know is refused, never passed over. An older one must not install something and leave out a warning.
    pub fn read(text: &[u8]) -> R<Manifest> {
        let v: Value = serde_json::from_slice(text).map_err(|e| format!("what it says about itself can't be read ({e})"))?;
        let o = v.as_object().ok_or("what it says about itself isn't a list of things")?;
        if let Some(w) = o.keys().find(|k| !WORDS.contains(&k.as_str())) {
            return Err(format!("it asks for something this system doesn't know yet ({w}): update Brackhorn first"));
        }
        let s = |k: &str| v[k].as_str().unwrap_or("");
        for k in ["id", "version"] {
            if !name_ok(s(k)) {
                return Err(format!("its {k} can only have letters, numbers and - _ . +, at most 64"));
            }
        }
        for (k, most) in [("name", 80), ("maker", 80), ("licence", 120), ("about", 4000)] {
            if s(k).trim().is_empty() || s(k).len() > most || s(k).chars().any(|c| c.is_control() && !(k == "about" && c == '\n')) {
                return Err(format!("it doesn't say its {k} in a way that can be shown"));
            }
        }
        if !["", "main", "test"].contains(&s("channel")) {
            return Err("its channel is main or test".into());
        }
        if !v["site"].is_null() && !s("site").starts_with("https://") {
            return Err("its site has to start with https://".into());
        }
        let map = |k: &str| v[k].as_object().cloned().unwrap_or_default();
        for k in ["commands", "menu", "services", "user-services", "why", "needs"] {
            if !v[k].is_null() && !v[k].is_object() {
                return Err(format!("its {k} can't be read"));
            }
        }
        if map("commands").is_empty() {
            return Err("it has no command: what would start it?".into());
        }
        for (n, c) in map("commands") {
            let run = c.as_str().or_else(|| c["run"].as_str()).unwrap_or("");
            if !name_ok(&n) || !inside(run) {
                return Err(format!("its command {n} isn't a file in it"));
            }
        }
        for (n, m) in map("menu") {
            let started = m["run"].as_str().unwrap_or("").split(' ').next().unwrap_or("").to_string();
            if !name_ok(&n) || m["name"].as_str().unwrap_or("").trim().is_empty() || !map("commands").contains_key(&started) {
                return Err(format!("its menu entry {n} needs a name, and to start one of its commands"));
            }
            if ["name", "run", "icon", "about"].iter().any(|k| m[*k].as_str().is_some_and(|t| t.chars().any(char::is_control))) || m["icon"].as_str().is_some_and(|i| !inside(i)) {
                return Err(format!("its menu entry {n} can't be read"));
            }
        }
        for k in ["services", "user-services"] {
            if map(k).iter().any(|(n, t)| !name_ok(n) || !(n.ends_with(".service") || n.ends_with(".timer")) || !t.is_string()) {
                return Err(format!("one of its {k} can't be read"));
            }
        }
        let may: Vec<&str> = v["may"].as_array().into_iter().flatten().map(|m| m.as_str().unwrap_or("?")).collect();
        if let Some(w) = may.iter().find(|m| !MAY.iter().any(|(k, _)| k == *m)) {
            return Err(format!("it wants something this system doesn't know ({w}): update Brackhorn first"));
        }
        if !map("services").is_empty() && !(may.contains(&"full") && v["why"]["full"].as_str().is_some_and(|w| !w.trim().is_empty())) {
            return Err("it runs a part for the whole PC and doesn't say so (may: full), or not why".into());
        }
        if !map("user-services").is_empty() && !may.contains(&"background") {
            return Err("it runs something in the background and doesn't say so (may: background)".into());
        }
        if v["data"].as_array().into_iter().flatten().any(|d| !d.as_str().and_then(|d| d.strip_prefix("/var/lib/")).is_some_and(name_ok)) {
            return Err("what it keeps for the whole PC has to be a folder of its own in /var/lib".into());
        }
        if v["keeps"].as_array().into_iter().flatten().any(|d| !d.as_str().and_then(|d| d.strip_prefix("~/")).is_some_and(inside)) {
            return Err("what it keeps for a person has to be in their own folder (~/...)".into());
        }
        let packs: Vec<Pack> = v["packs"].as_array().into_iter().flatten().filter_map(|p| Some(Pack { sha256: p["sha256"].as_str()?.to_lowercase(), size: p["size"].as_u64()? })).collect();
        if packs.is_empty() || packs.len() > MOST_PACKS || Some(packs.len()) != v["packs"].as_array().map(Vec::len) || packs.iter().any(|p| p.size == 0 || p.size % BLOCK != 0 || p.sha256.len() != 64 || unhex(&p.sha256).is_none()) {
            return Err("its packs can't be read".into());
        }
        Ok(Manifest { v, packs })
    }

    pub fn s(&self, k: &str) -> &str {
        self.v[k].as_str().unwrap_or("")
    }

    pub fn size(&self) -> u64 {
        self.packs.iter().map(|p| p.size).sum()
    }

    /// What the install window says it may do; `true`: in red. An app's own words for why come after it.
    pub fn may(&self) -> Vec<(String, String, bool)> {
        MAY.iter().filter(|(k, _)| self.v["may"].as_array().into_iter().flatten().any(|m| m == k)).map(|(k, t)| (t.to_string(), self.v["why"][*k].as_str().unwrap_or("").to_string(), *k == "full")).collect()
    }

    /// The same as what the Store's list says about a program for the whole PC (init/src/extras.rs, `put`).
    pub fn put(&self) -> Value {
        let menu: serde_json::Map<String, Value> = self.v["menu"].as_object().into_iter().flatten().map(|(n, m)| (format!("{n}.desktop"), desktop(m).into())).collect();
        let mut p = json!({"commands": self.v["commands"], "menu": menu});
        for k in ["services", "user-services", "start", "data", "check"] {
            if !self.v[k].is_null() {
                p[k] = self.v[k].clone();
            }
        }
        p
    }
}

/// A menu entry. `@here@` is where the app's files are.
fn desktop(m: &Value) -> String {
    let s = |k: &str| m[k].as_str().unwrap_or("");
    let list = |k: &str| m[k].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|x| !x.contains([';', '\n'])).map(|x| format!("{x};")).collect::<String>();
    let mut t = format!("[Desktop Entry]\nType=Application\nName={}\nExec=/run/hearth/extras/bin/{}\n", s("name"), s("run"));
    for (k, v) in [("Comment", s("about").to_string()), ("Icon", if s("icon").is_empty() { String::new() } else { format!("@here@/{}", s("icon")) }), ("MimeType", list("opens")), ("Categories", list("categories")), ("Keywords", list("words"))] {
        if !v.is_empty() {
            t.push_str(&format!("{k}={v}\n"));
        }
    }
    if m["terminal"] == true {
        t.push_str("Terminal=true\n");
    }
    t
}

/// The front of a package: who made it and what it is, before the big part is looked at.
#[derive(Clone, Debug)]
pub struct Head {
    pub text: Vec<u8>,
    pub manifest: Manifest,
    /// The keys that signed it. Every signature in the file was right.
    pub keys: Vec<[u8; 32]>,
    /// Where the first pack is.
    pub packs_at: u64,
}

fn up(n: u64) -> u64 {
    n.div_ceil(BLOCK) * BLOCK
}

pub fn read_head(f: &mut impl Read) -> R<Head> {
    let mut m = [0; 12];
    f.read_exact(&mut m).map_err(|_| "it isn't a .brackhorn file")?;
    if m[..7] != MAGIC[..7] {
        return Err("it isn't a .brackhorn file".into());
    }
    if m[7] != MAGIC[7] {
        return Err("it's made for a newer Brackhorn: update this one first".into());
    }
    let long = u32::from_le_bytes([m[8], m[9], m[10], m[11]]) as usize;
    if long == 0 || long > MOST {
        return Err("it's damaged".into());
    }
    let mut text = vec![0; long];
    f.read_exact(&mut text).map_err(|_| "it isn't all here: get it again")?;
    let mut n = [0; 2];
    f.read_exact(&mut n).map_err(|_| "it isn't all here: get it again")?;
    let n = u16::from_le_bytes(n) as usize;
    if n == 0 {
        return Err("nobody signed it, so nobody can tell whether it was changed".into());
    }
    if n > 8 {
        return Err("it's damaged".into());
    }
    let said = [SIGNED, &text].concat();
    let mut keys = Vec::new();
    for _ in 0..n {
        let (mut k, mut s) = ([0; 32], [0; 64]);
        f.read_exact(&mut k).and_then(|()| f.read_exact(&mut s)).map_err(|_| "it isn't all here: get it again")?;
        if !VerifyingKey::from_bytes(&k).is_ok_and(|v| v.verify_strict(&said, &Signature::from_bytes(&s)).is_ok()) {
            return Err("it was changed after it was signed".into());
        }
        keys.push(k);
    }
    let manifest = Manifest::read(&text)?;
    Ok(Head { packs_at: up(12 + long as u64 + 2 + 96 * n as u64), text, manifest, keys })
}

/// Checks a pack as it's copied out. Nothing that isn't what was signed is ever left behind.
pub fn take_pack(from: &mut (impl Read + Seek), at: u64, p: &Pack, to: &Path) -> R<()> {
    from.seek(SeekFrom::Start(at)).map_err(e2s)?;
    let half = to.with_extension("half");
    let mut out = std::fs::File::create(&half).map_err(e2s)?;
    let r = copy_checked(from, p, &mut out).and_then(|()| out.sync_all().map_err(e2s)).and_then(|()| std::fs::rename(&half, to).map_err(e2s));
    if r.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    r
}

pub fn copy_checked(from: &mut impl Read, p: &Pack, out: &mut impl Write) -> R<()> {
    let (mut left, mut sum, mut b) = (p.size, Sha256::new(), vec![0; 1 << 20]);
    while left > 0 {
        let want = (b.len() as u64).min(left) as usize;
        let n = from.read(&mut b[..want]).map_err(e2s)?;
        if n == 0 {
            return Err("it isn't all here: get it again".into());
        }
        sum.update(&b[..n]);
        out.write_all(&b[..n]).map_err(e2s)?;
        left -= n as u64;
    }
    if hex(&sum.finalize()) != p.sha256 {
        return Err("a part of it was changed or damaged: get it again".into());
    }
    Ok(())
}

/// The front of a package with these packs, signed.
pub fn head_bytes(manifest: &Value, keys: &[SigningKey]) -> R<Vec<u8>> {
    let text = serde_json::to_vec(manifest).map_err(e2s)?;
    Manifest::read(&text)?;
    if text.len() > MOST || keys.is_empty() || keys.len() > 8 {
        return Err("it says too much about itself, or nobody signs it".into());
    }
    let said = [SIGNED, &text].concat();
    let mut b = [&MAGIC[..], &(text.len() as u32).to_le_bytes(), &text, &(keys.len() as u16).to_le_bytes()].concat();
    for k in keys {
        b.extend(k.verifying_key().to_bytes());
        b.extend(k.sign(&said).to_bytes());
    }
    b.resize(up(b.len() as u64) as usize, 0);
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn said(packs: &[&[u8]]) -> Value {
        json!({"id": "lantern", "name": "Lantern", "version": "2.1", "maker": "Lantern Works", "licence": "MIT", "about": "Notes", "commands": {"lantern": "bin/lantern"},
            "menu": {"lantern": {"name": "Lantern", "run": "lantern %F", "icon": "icon.png", "opens": ["text/plain"]}}, "may": ["files", "internet"], "why": {"internet": "To keep notes the same"},
            "packs": packs.iter().map(|p| json!({"size": p.len(), "sha256": hex(&Sha256::digest(p))})).collect::<Vec<_>>()})
    }

    fn whole(v: &Value, packs: &[&[u8]], k: &SigningKey) -> Vec<u8> {
        let mut b = head_bytes(v, std::slice::from_ref(k)).unwrap();
        packs.iter().for_each(|p| b.extend(*p));
        b
    }

    #[test]
    fn one_that_was_made_is_read_and_one_that_was_changed_isnt() {
        let (k, a, b) = (SigningKey::from_bytes(&[7; 32]), vec![1; 8192], vec![2; 4096]);
        let f = whole(&said(&[&a, &b]), &[&a, &b], &k);
        let h = read_head(&mut &f[..]).unwrap();
        assert_eq!((h.keys[0], h.manifest.s("name"), h.manifest.size(), h.packs_at % BLOCK), (k.verifying_key().to_bytes(), "Lantern", 12288, 0));
        let d = std::env::temp_dir().join(format!("brackhorn-package-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut c = std::io::Cursor::new(f.clone());
        take_pack(&mut c, h.packs_at + 8192, &h.manifest.packs[1], &d.join("two")).unwrap();
        assert_eq!(std::fs::read(d.join("two")).unwrap(), b);
        // any byte of it, anywhere
        for at in [0, 9, 40, h.text.len() + 20, h.packs_at as usize + 5] {
            let mut x = f.clone();
            x[at] ^= 1;
            let r = read_head(&mut &x[..]).and_then(|h| take_pack(&mut std::io::Cursor::new(x.clone()), h.packs_at, &h.manifest.packs[0], &d.join("one")));
            assert!(r.is_err() && !d.join("one").exists() && !d.join("one.half").exists(), "{at}");
        }
        assert!(read_head(&mut &f[..60]).unwrap_err().contains("isn't all here"));
        assert!(read_head(&mut &b"PK\x03\x04 and more of a zip"[..]).unwrap_err().contains("isn't a .brackhorn"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_it_doesnt_say_or_this_system_doesnt_know_is_refused() {
        let a = vec![1; 4096];
        let no = |change: &dyn Fn(&mut Value), why: &str| {
            let mut v = said(&[&a]);
            change(&mut v);
            let e = Manifest::read(&serde_json::to_vec(&v).unwrap()).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        no(&|v| v["script"] = "rm".into(), "doesn't know yet (script)");
        no(&|v| v["may"] = json!(["your bank"]), "doesn't know");
        no(&|v| v["id"] = "../x".into(), "its id");
        no(&|v| v["commands"] = json!({"x": "../../bin/sh"}), "isn't a file in it");
        no(&|v| v["menu"]["lantern"]["run"] = "sh -c x".into(), "menu entry");
        no(&|v| v["services"] = json!({"x.service": "[Service]\n"}), "for the whole PC");
        no(&|v| v["user-services"] = json!({"x.service": "[Service]\n"}), "background");
        no(&|v| v["data"] = json!(["/etc"]), "/var/lib");
        no(&|v| v["keeps"] = json!(["~/../other"]), "their own folder");
        no(&|v| v["packs"] = json!([]), "packs");
        no(&|v| v["name"] = "a\nb".into(), "its name");
    }

    #[test]
    fn what_the_window_and_the_menu_say() {
        let m = Manifest::read(&serde_json::to_vec(&said(&[&[1; 4096]])).unwrap()).unwrap();
        assert_eq!(m.may(), [("Use your files".into(), String::new(), false), ("Use the internet".into(), "To keep notes the same".into(), false)]);
        let put = m.put();
        let d = put["menu"]["lantern.desktop"].as_str().unwrap();
        assert!(d.contains("Exec=/run/hearth/extras/bin/lantern %F\n") && d.contains("Icon=@here@/icon.png\n") && d.contains("MimeType=text/plain;\n"), "{d}");
    }
}
