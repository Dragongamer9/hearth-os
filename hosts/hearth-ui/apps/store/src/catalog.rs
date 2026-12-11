//! The list of apps (docs/HEARTH-STORE.md, "The list of apps").
//!
//! The owner (Nov 19): "Build it to where it's built into Hearth OS and not available elsewhere." So the list is
//! Hearth OS's own: /usr/share/hearth/store/catalog.json, in the image, updated with each Hearth OS release. Between
//! releases it may be refreshed from Hearth's own place, hearthos.fun/store/catalog.json, but only when that file is
//! signed (catalog.json.sig, Ed25519) by the owner's key, whose public half is built into the image
//! (/usr/share/hearth/store/catalog-key.pub), and only when it's newer (its "serial") than the one in use. Anything
//! else is ignored and the built-in list stays. Without a key in the image no refresh is ever asked for.
//!
//! The owner's private apps (Hearth OS CAD, the Trains 2010 remake: "Only on my own devices") are never in either
//! list: they come from ~/.config/nimbus/store-private.json, a file only the owner adds on his own devices.

use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Installed by the Store (an AppImage from the app's GitHub releases).
    Install,
    /// Part of Hearth OS: shown with "Built in", updates with Hearth.
    BuiltIn,
    /// One of Hearth's own apps that isn't in this Hearth OS (the owner, Nov 27: "Forge isn't a built in app"; "just
    /// because we add apps don't make them built in or installed by default"): you Get it from the Store, which puts
    /// its Store copy in your home folder (hearth-part, as a quick update), and then it opens, updates and uninstalls
    /// like any app. Its entry is "kind": "app" with a "part"; an older entry that says "builtin" counts too when its
    /// program isn't on this PC (settle).
    Store,
    /// Not out yet.
    Coming,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// The name on small tiles ("AI Command Center").
    pub short: String,
    /// One line under the name on its page.
    pub tagline: String,
    /// One line on its tile.
    pub card: String,
    pub about: String,
    pub author: String,
    /// Its icon: letters and two colours (top left to bottom right).
    pub icon: String,
    pub from: String,
    pub to: String,
    pub kind: Kind,
    /// owner/repo on GitHub, the AppImage's name ends with `asset`, the release's checksums are in `sums`.
    pub github: String,
    pub asset: String,
    pub sums: String,
    /// What the AppImage is called in its folder (no version in it: an app's own updater replaces it in place).
    pub file: String,
    /// The app updates itself (Command Center): the Store installs it once and never replaces its files.
    pub self_updates: bool,
    /// The app moved to the Store's numbers (MAJOR.SMALL.N) after this old number ("oldNumbersUpTo": "3.16.0" for
    /// the Command Center, whose 1.18.1 comes after 3.16): see `crate::app_newer`. Empty for every other app.
    pub old_numbers_up_to: String,
    /// The app's own folders (kept by default when it's uninstalled; to the Trash otherwise).
    pub data: Vec<String>,
    /// Uninstall's switch, the line under it ("Her memories, settings and chats stay in your home folder").
    pub keep_note: String,
    /// What its own folders hold, in words ("Your settings, chats and sign-ins").
    pub data_note: String,
    /// Update's last step ("Update the menu entry and open her again").
    pub reopen_title: String,
    /// Update's steps: closing it ("She saves her memories first"), opening it again ("Hearth AI opens where you left
    /// her"), and the line under its update ("Her memories and settings stay as they are…").
    pub close_note: String,
    pub reopen_note: String,
    pub update_note: String,
    /// The home page's featured text for a new version (else what's new's first line).
    pub hero: String,
    /// The controller look's line for it ("Colibri is her brain now").
    pub hero_short: String,
    /// Built-in apps: the program that opens it, and how it's said ("Comes with Hearth OS").
    pub open: String,
    /// Pictures of it (https links; kept in the cache once seen).
    pub pictures: Vec<String>,
    /// On the owner's devices only (store-private.json).
    pub private: bool,
    /// The release the Store offers may be pinned here (the owner's okay): version, link, SHA-256, size. When it's
    /// set, the Store uses it instead of asking GitHub for the newest.
    pub pin: Option<Pin>,
    /// A quick update for one of Hearth's own apps or Mantel (parts.rs, hearth-part): its newer copy, for the Hearth
    /// OS it names, with the SHA-256 this signed list vouches for.
    pub part: Option<Part>,
    /// A test version (Mantel in Rust): shown only with "Get test versions" on (or while it's installed), got and
    /// removed by hand, never offered as an update to a built-in app.
    pub test: bool,
    /// A mark shown with its name: "rust" for Mantel in Rust (the owner, Nov 23: "have the Rust Version marked with
    /// rust so its not a test version any more").
    pub tag: String,
    /// Where it sits on the Hearth parts page (store-everything/store-1): "desktop", "apps", "gamemode", "services" or
    /// "looks". Empty: worked out from what it is (group_of).
    pub group: String,
    /// It updates with something else rather than on its own (shown as the chip "with …"): "system" (anything that
    /// touches starting the PC: the boot menu, Recovery, Safe start), or the id of the part that carries it ("mantel":
    /// the looks, sounds and AI engines are in Mantel's folder).
    pub with: String,
    /// A Decky plugin (its folder, "decky-hearth-sync"): updated through Hearth's plugin updates (hearth-decky
    /// plugins-update, docs/PLUGIN-UPDATES.md), as you, between Hearth OS updates.
    pub decky: String,
    /// The list's "inImage" (false: one of Hearth's apps that isn't in the Hearth OS image, a Store app). Only a hint:
    /// whether its program is really on this PC decides (settle).
    pub in_image: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// hearth-part's name for it: "mantel" or the program's ("hearth-files-app").
    pub id: String,
    pub version: String,
    /// The Hearth OS it's made for ("1.17": 1.17 and 1.17.x).
    pub os: String,
    /// Inside the download: the program, or Mantel's folder.
    pub path: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub notes: Vec<String>,
    /// A test version's "Not in it yet" (store-w11-5), one line each.
    pub missing: Vec<String>,
    /// A system part (one of Hearth's helpers that run as root): installed root-owned by hearth-system-part, with the
    /// admin password, never into your home folder (docs/STORE-SYSTEM-PARTS.md).
    pub system: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn list(v: &Value, k: &str) -> Vec<String> {
    v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A file name the Store may write in an app's folder (no slashes, no dots in front).
fn safe_file(f: &str) -> bool {
    !f.is_empty() && !f.starts_with('.') && !f.contains('/') && !f.contains('\0') && f.len() <= 128
}

impl Entry {
    pub fn from_json(v: &Value, private: bool) -> Option<Entry> {
        let id = s(v, "id");
        if !safe_id(&id) {
            return None;
        }
        let name = s(v, "name");
        if name.is_empty() {
            return None;
        }
        let kind = match s(v, "kind").as_str() {
            "builtin" | "built-in" => Kind::BuiltIn,
            "coming" => Kind::Coming,
            // A Hearth app from the Store: without a part (none out yet) it's coming.
            "app" | "store" => if v.get("part").map(|p| p.is_object()).unwrap_or(false) { Kind::Store } else { Kind::Coming },
            _ => Kind::Install,
        };
        let mut file = s(v, "file");
        if !safe_file(&file) {
            file = format!("{}.AppImage", name.replace(' ', "-"));
        }
        let pin = v.get("pin").and_then(|p| {
            let sha = s(p, "sha256").to_lowercase();
            let url = s(p, "url");
            (sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()) && url.starts_with("https://")).then(|| Pin { version: s(p, "version"), url, sha256: sha, size: p.get("size").and_then(Value::as_u64).unwrap_or(0) })
        });
        let part = v.get("part").and_then(|p| {
            let sha = s(p, "sha256").to_lowercase();
            let (pid, version, os, path, url) = (s(p, "id"), s(p, "version"), s(p, "os"), s(p, "path"), s(p, "url"));
            let ok_name = |x: &str| !x.is_empty() && x.len() <= 64 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') && !x.starts_with('.');
            (sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()) && url.starts_with("https://") && ok_name(&pid) && ok_name(&version) && !os.is_empty()
                && !path.is_empty() && !path.split('/').any(|x| x == ".." || x.is_empty()))
            .then(|| Part { id: pid, version, os, path, url, sha256: sha, size: p.get("size").and_then(Value::as_u64).unwrap_or(0), notes: list(p, "notes"), missing: list(p, "missing"), system: p.get("system").and_then(Value::as_bool).unwrap_or(false) })
        });
        let short = s(v, "short");
        Some(Entry {
            in_image: v.get("inImage").and_then(Value::as_bool),
            group: s(v, "group"),
            with: s(v, "with"),
            decky: { let d = s(v, "decky"); if d.starts_with("decky-hearth-") && d.len() <= 60 && d.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { d } else { String::new() } },
            tag: { let t = s(v, "tag"); if t.is_empty() && v.get("part").and_then(|p| p.get("id")).and_then(Value::as_str) == Some("mantel-rust") { "rust".into() } else { t } },
            test: v.get("test").and_then(Value::as_bool).unwrap_or(false) || v.get("part").and_then(|x| x.get("test")).and_then(Value::as_bool).unwrap_or(false),
            part,
            short: if short.is_empty() { name.clone() } else { short },
            tagline: s(v, "tagline"),
            card: s(v, "card"),
            about: s(v, "about"),
            author: { let a = s(v, "author"); if a.is_empty() { "Dragongamer9".into() } else { a } },
            icon: s(v, "icon"),
            from: s(v, "from"),
            to: s(v, "to"),
            kind,
            github: s(v, "github"),
            asset: { let a = s(v, "asset"); if a.is_empty() { "x86_64.AppImage".into() } else { a } },
            sums: { let a = s(v, "sums"); if a.is_empty() { "SHA256SUMS.txt".into() } else { a } },
            file,
            self_updates: v.get("selfUpdates").and_then(Value::as_bool).unwrap_or(false),
            old_numbers_up_to: { let o = s(v, "oldNumbersUpTo"); if o.len() <= 20 && o.chars().all(|c| c.is_ascii_digit() || c == '.') { o } else { String::new() } },
            data: list(v, "data"),
            keep_note: s(v, "keepNote"),
            data_note: s(v, "dataNote"),
            reopen_title: s(v, "reopenTitle"),
            close_note: s(v, "closeNote"),
            reopen_note: s(v, "reopenNote"),
            update_note: s(v, "updateNote"),
            hero: s(v, "hero"),
            hero_short: s(v, "heroShort"),
            open: s(v, "open"),
            pictures: list(v, "pictures").into_iter().filter(|u| u.starts_with("https://") || u.starts_with("file://")).collect(),
            private,
            pin,
            id,
            name,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub apps: Vec<Entry>,
    /// The list's own number (a refresh is used only when it's higher).
    pub serial: u64,
    /// Where it came from: "built-in", or "hearthos.fun" (signed), with when it was checked (unix time).
    pub source: String,
    pub signed_at: i64,
    /// Private apps were added from the owner's list.
    pub private: usize,
    /// The system update on offer, as the signed list describes it (its "system"; system.rs).
    pub system: Option<crate::system::SysInfo>,
}

impl Entry {
    /// Its place on the Hearth parts page (store-1): its own "group", else what it is.
    pub fn group_of(&self) -> &str {
        if !self.group.is_empty() {
            return &self.group;
        }
        let pid = self.part.as_ref().map(|p| p.id.as_str()).unwrap_or("");
        if !self.decky.is_empty() {
            "gamemode"
        } else if pid == "mantel" || pid == "mantel-rust" || self.id == "mantel" {
            "desktop"
        } else if self.part.as_ref().map(|p| p.system).unwrap_or(false) {
            "services"
        } else {
            "apps"
        }
    }
    /// A Hearth part (on the Hearth parts page): built into Hearth OS, updated from the Store or with something else.
    pub fn is_hearth_part(&self) -> bool {
        self.kind != Kind::Store && !self.test && (self.kind == Kind::BuiltIn || self.part.is_some() || !self.decky.is_empty() || !self.with.is_empty())
    }
}

impl Entry {
    /// One of Hearth's own apps with a Store copy to get (a part that isn't a system part, a Decky plugin, a test
    /// version or a desktop, and that opens a program).
    pub fn could_be_store_app(&self) -> bool {
        matches!(self.kind, Kind::BuiltIn | Kind::Store)
            && !self.test
            && self.decky.is_empty()
            && !self.open.trim().is_empty()
            && self.part.as_ref().map(|p| !p.system).unwrap_or(false)
    }
    /// The program it opens, by name ("hearth-forge-app").
    pub fn program(&self) -> String {
        let first = self.open.split_whitespace().next().unwrap_or("");
        first.rsplit('/').next().unwrap_or("").to_string()
    }
}

/// Whether an app's program is in this Hearth OS (the image): /usr/libexec/hearth/apps/<it> or /usr/bin/<it>, never
/// anything in the home folder (a Store copy isn't "in the image"). CI's pretend world lists the programs it leaves
/// out in its "not-in-image" file instead.
pub fn in_image(e: &Entry) -> bool {
    let prog = e.program();
    let pid = e.part.as_ref().map(|p| p.id.clone()).unwrap_or_default();
    if let Some(f) = crate::paths::fixture() {
        let out = std::fs::read_to_string(f.join("not-in-image")).unwrap_or_default();
        return !out.lines().map(str::trim).any(|l| !l.is_empty() && (l == prog || l == pid));
    }
    if prog.is_empty() {
        return false;
    }
    let first = e.open.split_whitespace().next().unwrap_or("");
    let sys = |n: &str| !n.is_empty() && !n.contains("..") && ["/usr/libexec/hearth/apps", "/usr/bin", "/usr/local/bin", "/usr/games"].iter().any(|d| Path::new(d).join(n).exists());
    (first.starts_with("/usr/") && Path::new(first).exists()) || sys(&prog) || sys(&pid)
}

/// What each entry is on this PC: one of Hearth's apps whose program isn't in this Hearth OS is a Store app to Get
/// (whatever its entry says); one whose program is here is built in, as before.
pub fn settle(apps: &mut [Entry], present: impl Fn(&Entry) -> bool) {
    for e in apps.iter_mut() {
        if e.could_be_store_app() {
            e.kind = if present(e) { Kind::BuiltIn } else { Kind::Store };
        }
    }
}

pub fn parse(text: &[u8]) -> Option<(u64, Vec<Entry>)> {
    let v: Value = serde_json::from_slice(text).ok()?;
    let serial = v.get("serial").and_then(Value::as_u64).unwrap_or(0);
    let mut apps: Vec<Entry> = v.get("apps")?.as_array()?.iter().filter_map(|a| Entry::from_json(a, false)).collect();
    // Test versions (Mantel in Rust) are in their own list, "tests": a Store from before 1.17.1 only reads "apps", so it
    // can never show a test version to everyone as an ordinary update.
    if let Some(t) = v.get("tests").and_then(Value::as_array) {
        for e in t.iter().filter_map(|a| Entry::from_json(a, false)) {
            if !apps.iter().any(|x| x.id == e.id) {
                apps.push(Entry { test: true, ..e });
            }
        }
    }
    Some((serial, apps))
}

/// The list's "system": what the system update on offer brings (system.rs).
pub fn parse_system(text: &[u8]) -> Option<crate::system::SysInfo> {
    let v: Value = serde_json::from_slice(text).ok()?;
    crate::system::parse_info(v.get("system"))
}

#[cfg(test)]
mod store_apps {
    use super::*;

    const LIST: &[u8] = br#"{"serial": 47, "apps": [
        {"id": "files", "name": "Hearth Files", "kind": "builtin", "open": "hearth-files-app",
         "part": {"id": "hearth-files-app", "version": "1.18.2", "os": "1.18", "path": "hearth-files-app", "url": "https://x/f", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
        {"id": "part-hearth-forge-app", "name": "Hearth Forge", "kind": "builtin", "open": "hearth-forge-app", "group": "apps",
         "part": {"id": "hearth-forge-app", "version": "1.18.1", "os": "1.18", "path": "hearth-forge-app", "url": "https://x/y", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
        {"id": "game-fixer", "name": "Hearth Game Fixer", "kind": "app", "inImage": false, "open": "hearth-game-fixer",
         "part": {"id": "hearth-game-fixer", "version": "1.18.1", "os": "1.18", "path": "hearth-game-fixer", "url": "https://x/z", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
        {"id": "imagine", "name": "Hearth Imagine", "kind": "app", "inImage": false, "open": "hearth-imagine-app"},
        {"id": "mantel", "name": "Mantel", "kind": "builtin",
         "part": {"id": "mantel", "version": "1.18.2", "os": "1.18", "path": "shell", "url": "https://x/m", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
        {"id": "helper", "name": "Home server helper", "kind": "builtin", "open": "x",
         "part": {"id": "hearth-home-server-helper", "version": "1.18.1", "os": "1.18", "path": "h", "system": true, "url": "https://x/h", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}}
    ]}"#;

    fn kind(apps: &[Entry], id: &str) -> Kind {
        apps.iter().find(|e| e.id == id).unwrap().kind
    }

    #[test]
    fn an_app_thats_not_in_the_image_is_a_store_app() {
        let (_, mut apps) = parse(LIST).unwrap();
        assert_eq!(kind(&apps, "game-fixer"), Kind::Store, "kind app with a part");
        assert_eq!(apps.iter().find(|e| e.id == "game-fixer").unwrap().in_image, Some(false));
        assert_eq!(kind(&apps, "imagine"), Kind::Coming, "kind app without a part yet: coming, never built in");
        // On a 1.18 PC only Hearth Files' program is in the image.
        settle(&mut apps, |e| e.program() == "hearth-files-app");
        assert_eq!(kind(&apps, "files"), Kind::BuiltIn, "in the image: exactly as before");
        assert_eq!(kind(&apps, "part-hearth-forge-app"), Kind::Store, "an older entry saying builtin, program not here");
        assert_eq!(kind(&apps, "game-fixer"), Kind::Store);
        assert_eq!(kind(&apps, "mantel"), Kind::BuiltIn, "Mantel is a desktop, not an app to get");
        assert_eq!(kind(&apps, "helper"), Kind::BuiltIn, "system parts stay as they are");
        assert!(!apps.iter().find(|e| e.id == "part-hearth-forge-app").unwrap().is_hearth_part(), "not on the Hearth parts page");
        assert!(apps.iter().find(|e| e.id == "files").unwrap().is_hearth_part());
    }

    #[test]
    fn its_program_on_this_pc_wins_over_the_hint() {
        let (_, mut apps) = parse(LIST).unwrap();
        settle(&mut apps, |_| true);
        assert_eq!(kind(&apps, "game-fixer"), Kind::BuiltIn, "inImage false but the program is in this image: built in");
        assert_eq!(kind(&apps, "part-hearth-forge-app"), Kind::BuiltIn);
    }
}

#[cfg(test)]
mod test_versions {
    #[test]
    fn test_versions_come_from_their_own_list() {
        let j = br#"{"serial": 3, "apps": [{"id": "hearth-files", "name": "Hearth Files", "kind": "builtin"}],
            "tests": [{"id": "part-mantel-rust", "name": "Mantel in Rust (test)", "kind": "builtin",
                       "part": {"id": "mantel-rust", "version": "1.17.1", "os": "1.17", "path": "mantel-rust", "url": "https://x/y", "sha256": "00"}}]}"#;
        let (_, apps) = super::parse(j).unwrap();
        let t = apps.iter().find(|e| e.id == "part-mantel-rust").unwrap();
        assert!(t.test, "an entry from tests is a test version");
        assert!(!apps.iter().find(|e| e.id == "hearth-files").unwrap().test);
    }
}

/// The private list (only on the owner's devices). Its apps never replace a public one with the same id.
pub fn private_apps(path: &Path) -> Vec<Entry> {
    let Ok(b) = std::fs::read(path) else { return Vec::new() };
    let Ok(v) = serde_json::from_slice::<Value>(&b) else { return Vec::new() };
    v.get("apps").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| Entry::from_json(x, true)).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ the signature
/// Hex (the key file, the .sig file) to bytes.
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// The key built into Hearth OS, or None (then no list from the web is used).
pub fn built_in_key(path: &Path) -> Option<[u8; 32]> {
    let t = std::fs::read_to_string(path).ok()?;
    let line = t.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    unhex(line)?.try_into().ok()
}

/// Whether `sig` (64 bytes, as hex text) is the owner's signature of exactly these bytes.
pub fn verify(key: &[u8; 32], text: &[u8], sig_hex: &str) -> bool {
    use ed25519_dalek::{Signature, VerifyingKey};
    let Some(sig) = unhex(sig_hex.trim()) else { return false };
    let Ok(sig): Result<[u8; 64], _> = sig.try_into() else { return false };
    let Ok(vk) = VerifyingKey::from_bytes(key) else { return false };
    vk.verify_strict(text, &Signature::from_bytes(&sig)).is_ok()
}

/// The refreshed list kept in the cache (what hearthos.fun gave, checked again each time it's read).
pub fn cached_paths() -> (std::path::PathBuf, std::path::PathBuf) {
    let c = crate::paths::cache();
    (c.join("catalog.json"), c.join("catalog.json.sig"))
}

/// The list in use: the built-in one, or the cached refresh when it's signed by the built-in key and newer; then the
/// private apps after the public ones. Reads only.
pub fn load() -> Catalog {
    let mut cat = Catalog { source: "built-in".into(), ..Default::default() };
    if let Ok(b) = std::fs::read(crate::paths::system_catalog()) {
        if let Some((serial, apps)) = parse(&b) {
            cat.serial = serial;
            cat.apps = apps;
            cat.system = parse_system(&b);
        }
    }
    if let Some(key) = built_in_key(&crate::paths::signing_key()) {
        let (cj, cs) = cached_paths();
        if let (Ok(b), Ok(sig)) = (std::fs::read(&cj), std::fs::read_to_string(&cs)) {
            if verify(&key, &b, &sig) {
                if let Some((serial, apps)) = parse(&b) {
                    if serial > cat.serial && !apps.is_empty() {
                        cat.serial = serial;
                        cat.apps = apps;
                        cat.system = parse_system(&b).or(cat.system.take());
                        cat.source = "hearthos.fun".into();
                        cat.signed_at = std::fs::metadata(&cj).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
                    }
                }
            }
        }
    }
    for e in private_apps(&crate::paths::private_list()) {
        if !cat.apps.iter().any(|a| a.id == e.id) {
            cat.private += 1;
            cat.apps.push(e);
        }
    }
    // Hearth's apps that aren't in this Hearth OS: Store apps to Get, never "built in" (the owner, Nov 27).
    settle(&mut cat.apps, in_image);
    // Test versions: only with "Get test versions" on, or while one is installed (so it can be removed).
    let test = crate::prefs::load().test;
    cat.apps.retain(|e| !e.test || test || e.part.as_ref().map(|p| crate::parts::have(&p.id).is_some()).unwrap_or(false));
    cat
}

/// A list from hearthos.fun: kept in the cache only if it's signed and newer than `serial`. True: kept.
pub fn accept_refresh(key: &[u8; 32], text: &[u8], sig: &str, serial: u64) -> std::io::Result<bool> {
    if !verify(key, text, sig) {
        return Ok(false);
    }
    match parse(text) {
        Some((n, apps)) if n > serial && !apps.is_empty() => {}
        _ => return Ok(false),
    }
    let (cj, cs) = cached_paths();
    std::fs::create_dir_all(crate::paths::cache())?;
    crate::files::write_atomic(&cs, sig.trim().as_bytes())?;
    crate::files::write_atomic(&cj, text)?;
    Ok(true)
}

pub fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn entries_read_and_bad_ones_are_left_out() {
        let t = br#"{"serial": 3, "apps": [
            {"id": "command-center", "name": "Hearth AI Command Center", "short": "AI Command Center", "github": "Hearth-Organization/hearth-ai-command-center", "selfUpdates": true, "file": "Hearth-AI-Command-Center.AppImage"},
            {"id": "../etc", "name": "Bad"},
            {"id": "usb", "name": "Hearth USB maker", "kind": "builtin"},
            {"id": "x", "name": "X", "file": "../../.bashrc", "pin": {"version": "1", "url": "http://plain", "sha256": "00"}}
        ]}"#;
        let (serial, apps) = parse(t).unwrap();
        assert_eq!(serial, 3);
        assert_eq!(apps.len(), 3);
        assert!(apps[0].self_updates);
        assert_eq!(apps[0].asset, "x86_64.AppImage");
        assert_eq!(apps[1].kind, Kind::BuiltIn);
        assert_eq!(apps[2].file, "X.AppImage");
        assert!(apps[2].pin.is_none(), "a pin over plain http or without a full SHA-256 is ignored");
    }

    #[test]
    fn only_the_owners_signature_counts() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let key = sk.verifying_key().to_bytes();
        let text = br#"{"serial": 9, "apps": [{"id": "a", "name": "A"}]}"#;
        let sig = hex(&sk.sign(text).to_bytes());
        assert!(verify(&key, text, &sig));
        assert!(!verify(&key, br#"{"serial": 9, "apps": [{"id": "b", "name": "B"}]}"#, &sig), "a changed list is refused");
        let other = SigningKey::from_bytes(&[8u8; 32]);
        assert!(!verify(&key, text, &hex(&other.sign(text).to_bytes())), "someone else's signature is refused");
        assert!(!verify(&key, text, "zz"));
        assert!(!verify(&key, text, ""));
    }

    #[test]
    fn a_refresh_is_kept_only_when_signed_and_newer() {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("XDG_CACHE_HOME", d.path());
        let sk = SigningKey::from_bytes(&[5u8; 32]);
        let key = sk.verifying_key().to_bytes();
        let text = br#"{"serial": 4, "apps": [{"id": "a", "name": "A"}]}"#;
        let sig = hex(&sk.sign(text).to_bytes());
        assert!(!accept_refresh(&key, text, &sig, 4).unwrap(), "not newer");
        assert!(!accept_refresh(&key, b"{}", &sig, 0).unwrap(), "not signed");
        assert!(accept_refresh(&key, text, &sig, 3).unwrap());
        let (cj, cs) = cached_paths();
        assert_eq!(std::fs::read(cj).unwrap(), text);
        assert!(verify(&key, text, &std::fs::read_to_string(cs).unwrap()));
        std::env::remove_var("XDG_CACHE_HOME");
    }

    #[test]
    fn the_key_file_is_hex_with_comments() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("k.pub");
        std::fs::write(&p, format!("# Hearth Store signing key\n{}\n", "ab".repeat(32))).unwrap();
        assert_eq!(built_in_key(&p), Some([0xab; 32]));
        std::fs::write(&p, "abcd\n").unwrap();
        assert_eq!(built_in_key(&p), None);
        assert_eq!(built_in_key(&d.path().join("none")), None);
    }

    #[test]
    fn private_apps_are_marked_and_never_replace_public_ones() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("store-private.json");
        std::fs::write(&p, r#"{"apps": [{"id": "hearth-cad", "name": "Hearth OS CAD", "kind": "coming"}]}"#).unwrap();
        let a = private_apps(&p);
        assert_eq!(a.len(), 1);
        assert!(a[0].private);
        assert_eq!(a[0].kind, Kind::Coming);
        std::fs::write(&p, "not json").unwrap();
        assert!(private_apps(&p).is_empty());
    }
}
