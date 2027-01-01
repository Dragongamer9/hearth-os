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
    /// Steam, on a Hearth that doesn't come with it: got from Valve by `hearth-steam` (steam.rs). Never in a list from outside.
    Steam,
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
    /// It comes only as a .deb (deb.rs). The list says so beside `asset`, which goes on naming the AppImage, so a Store
    /// from before finds nothing to install instead of taking the .deb for one.
    pub deb: Option<Deb>,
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
    /// Hearth's name for its program or part ("partId" in the image's list, else its part's id): what's looked for on
    /// this PC when it has no program to open (a service like Hearth Link, a helper).
    pub part_id: String,
    /// The Settings page that is its own (Hearth Link: "link", Settings › Hearth › Your devices): what its button
    /// opens when it has no window. The list's "settings", else `default_settings_page`.
    pub settings: String,
    /// Whether it's really on this PC, looked at live when the list is read (`look_here`); never the list's word.
    pub here: Here,
    /// Why it can't be got or used on this Hearth, and what to use instead (Hearth from scratch: parts::also, or a copy
    /// hearth-part found can't run there). Empty: it can.
    pub cant: String,
}

/// Whether a built-in entry is on this PC, looked at on this PC (red flag 18): its program, its service, its folder.
/// Unknown: nothing to look for (the Store says it can't tell, and never "Open").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    Yes,
    No,
    Unknown,
}

/// What a built-in entry's button does on this PC (red flag 17: never a button that does nothing or says something
/// untrue).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Open its program (it has a window, and it's here).
    Open,
    /// Open its own page in Settings (a service or a part with no window of its own, like Hearth Link).
    Settings(String),
    /// It isn't on this PC: Settings › Updates & recovery, where Hearth OS updates bring it.
    Updates,
    /// Nothing to open (no window and no Settings page of its own): no button at all.
    Nothing,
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

/// The list's "deb": {"package": "hearth-ai", "asset": "amd64.deb", "exe": "/opt/Hearth AI/hearth-ai"}.
#[derive(Debug, Clone, PartialEq)]
pub struct Deb {
    pub package: String,
    /// The .deb's name in the release ends with this.
    pub asset: String,
    /// The program it installs.
    pub exe: String,
}

impl Deb {
    fn from_json(v: &Value) -> Option<Deb> {
        let (package, asset, exe) = (s(v, "package"), s(v, "asset"), s(v, "exe"));
        let name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.');
        let ok = package.len() >= 2 && package.len() <= 100 && package.chars().all(name) && package.starts_with(|c: char| c.is_ascii_alphanumeric())
            && asset.ends_with(".deb") && !asset.contains('/')
            && (exe.starts_with("/opt/") || exe.starts_with("/usr/")) && !exe.ends_with('/') && !exe.split('/').any(|x| x == "..") && !exe.contains('\0');
        ok.then_some(Deb { package, asset, exe })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pin {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// A text people read, with the system's name in it.
fn w(v: &Value, k: &str) -> String {
    crate::called::said(s(v, k))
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
            .then(|| Part { os: crate::parts::made_for_part(&pid, os, p.get("runsOn"), crate::parts::also()), id: pid, version, path, url, sha256: sha, size: p.get("size").and_then(Value::as_u64).unwrap_or(0), notes: list(p, "notes"), missing: list(p, "missing"), system: p.get("system").and_then(Value::as_bool).unwrap_or(false) })
        });
        let short = w(v, "short");
        let part_id = {
            let p = v.get("part").and_then(|p| p.get("id")).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| s(v, "partId"));
            if p.len() <= 64 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { p } else { String::new() }
        };
        let settings = {
            let p = s(v, "settings");
            let p = if p.is_empty() { default_settings_page(&id, &part_id).to_string() } else { p };
            if p.len() <= 48 && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { p } else { String::new() }
        };
        let session = part_id == "hearth-session";
        Some(Entry {
            part_id,
            settings,
            here: Here::Unknown,
            cant: String::new(),
            in_image: v.get("inImage").and_then(Value::as_bool),
            group: s(v, "group"),
            with: s(v, "with"),
            decky: { let d = s(v, "decky"); if d.starts_with("decky-hearth-") && d.len() <= 60 && d.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') { d } else { String::new() } },
            tag: { let t = s(v, "tag"); if t.is_empty() && v.get("part").and_then(|p| p.get("id")).and_then(Value::as_str) == Some("mantel-rust") { "rust".into() } else { t } },
            test: v.get("test").and_then(Value::as_bool).unwrap_or(false) || v.get("part").and_then(|x| x.get("test")).and_then(Value::as_bool).unwrap_or(false),
            part,
            short: if short.is_empty() { crate::called::said(name.clone()) } else { short },
            tagline: w(v, "tagline"),
            card: w(v, "card"),
            about: w(v, "about"),
            author: { let a = s(v, "author"); if a.is_empty() { "Dragongamer9".into() } else { a } },
            icon: s(v, "icon"),
            from: s(v, "from"),
            to: s(v, "to"),
            kind,
            github: s(v, "github"),
            asset: { let a = s(v, "asset"); if a.is_empty() { "x86_64.AppImage".into() } else { a } },
            deb: if kind == Kind::Install { v.get("deb").and_then(Deb::from_json) } else { None },
            sums: { let a = s(v, "sums"); if a.is_empty() { "SHA256SUMS.txt".into() } else { a } },
            file,
            self_updates: v.get("selfUpdates").and_then(Value::as_bool).unwrap_or(false),
            old_numbers_up_to: { let o = s(v, "oldNumbersUpTo"); if o.len() <= 20 && o.chars().all(|c| c.is_ascii_digit() || c == '.') { o } else { String::new() } },
            data: list(v, "data"),
            keep_note: w(v, "keepNote"),
            data_note: w(v, "dataNote"),
            reopen_title: w(v, "reopenTitle"),
            close_note: w(v, "closeNote"),
            reopen_note: w(v, "reopenNote"),
            update_note: w(v, "updateNote"),
            hero: w(v, "hero"),
            hero_short: w(v, "heroShort"),
            // Session is what signing in starts, never an app: "Open" started a second desktop inside this one (an HP
            // Chromebook, Dec 24, 2026: "labwc - WL-1"), whatever the list says.
            open: if session { String::new() } else { s(v, "open") },
            pictures: list(v, "pictures").into_iter().filter(|u| u.starts_with("https://") || u.starts_with("file://")).collect(),
            private,
            pin,
            id,
            name: crate::called::said(name),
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
    // (a two-line start whose program was left out of the image doesn't count: real_program_or_copy)
    let root = Path::new("/");
    let sys = |n: &str| !n.is_empty() && !n.contains("..") && ["/usr/libexec/hearth/apps", "/usr/bin", "/usr/local/bin", "/usr/games"].iter().any(|d| real_program_or_copy(&Path::new(d).join(n), root, &pid, false));
    (first.starts_with("/usr/") && real_program_or_copy(Path::new(first), root, &pid, false)) || sys(&prog) || sys(&pid)
}

/// The Settings page that is a windowless built-in part's own (pages_list.rs ids in hosts/hearth-ui/apps/settings):
/// Hearth Link's is Settings › Hearth › Your devices ("link"). Empty: it has none.
pub fn default_settings_page(id: &str, pid: &str) -> &'static str {
    match (id, pid) {
        ("hearth-link", _) | (_, "hearth-link") => "link",
        ("mantel", _) | (_, "mantel") | (_, "mantel-rust") => "desktop-layout",
        ("home-server-helper", _) | (_, "hearth-home-server-helper") => "hs-overview",
        ("storage-helper", _) | (_, "hearth-storage-helper") => "hs-shares",
        ("ai-share-helper", _) | (_, "hearth-ai-share-helper") => "hs-aidevices",
        ("ai-engines", _) => "hs-aiengine",
        ("game-mode", _) | (_, "hearth-game-mode") | ("hearth-core", _) => "game-mode",
        ("steam-engine", _) | (_, "hearth-steam") => "steam",
        ("controller", _) | (_, "hearth-pad-host") => "controller",
        ("desktop-layouts", _) | (_, "hearth-layout") => "desktop-layout",
        ("colour-filter", _) | (_, "hearth-gamma") => "accessibility",
        ("looks", _) => "my-looks",
        ("sounds", _) => "sounds",
        ("recovery", _) => "updates",
        (_, "hearth-session") => "firebox",
        (_, p) if p.starts_with("decky-hearth-") => "steam",
        (i, _) if i.starts_with("decky-hearth-") => "steam",
        _ => "",
    }
}

/// A program that's really there: a file, and when it's one of Hearth's two-line starts (/usr/bin/<app> that runs
/// hearth-part, else `exec <the built-in program>`), only when the program it starts is there too or the Store's copy
/// of it can run. A start whose program was left out of the image is not the app.
fn real_program(f: &Path, root: &Path, pid: &str) -> bool {
    real_program_or_copy(f, root, pid, true)
}

/// The same; `copies`: the Store's copy counts too (false: only what's in the image).
fn real_program_or_copy(f: &Path, root: &Path, pid: &str, copies: bool) -> bool {
    if !f.is_file() {
        return false;
    }
    let mut head = vec![0u8; 2048];
    let n = std::fs::File::open(f).and_then(|mut x| std::io::Read::read(&mut x, &mut head)).unwrap_or(0);
    let text = String::from_utf8_lossy(&head[..n]);
    if !text.starts_with("#!") || !text.contains("hearth-part") {
        return true;
    }
    let target = text.lines().rev().find_map(|l| l.trim().strip_prefix("exec ")).and_then(|r| r.split_whitespace().next()).unwrap_or("");
    let target = target.trim_matches('"');
    if target.starts_with('/') && !target.contains("hearth-part") {
        if under(root, target).exists() {
            return true;
        }
    } else if !target.is_empty() {
        // a start we can't read: it's there, as it always was
        return true;
    }
    let p = f.file_name().and_then(|x| x.to_str()).unwrap_or("");
    copies && (crate::parts::usable(if pid.is_empty() { p } else { pid }) || (!pid.is_empty() && crate::parts::usable(p)))
}

/// A system path inside `root` ("/" on a PC; a folder in the tests).
fn under(root: &Path, abs: &str) -> std::path::PathBuf {
    root.join(abs.trim_start_matches('/'))
}

/// Whether a built-in entry is on this PC: `root` is "/" on a PC, `path` the PATH's folders (looked in only on a PC),
/// `all` the whole list (looks and sounds are Mantel's, Hearth Core is Game Mode's).
pub fn here_at(e: &Entry, root: &Path, path: &[std::path::PathBuf], all: &[Entry]) -> Here {
    here_depth(e, root, path, all, 0)
}

fn here_depth(e: &Entry, root: &Path, path: &[std::path::PathBuf], all: &[Entry], depth: u8) -> Here {
    let yes = |b: bool| if b { Here::Yes } else { Here::No };
    let pid = e.part_id.as_str();
    let safe = |n: &str| !n.is_empty() && !n.contains("..") && !n.contains('/');
    // A Decky plugin: the image keeps it in /usr/share/hearth/<folder> (hearth-decky's built-in ones).
    if !e.decky.is_empty() {
        return yes(under(root, "/usr/share/hearth").join(&e.decky).is_dir());
    }
    // Something with a window: its program.
    let first = e.open.split_whitespace().next().unwrap_or("");
    if !first.is_empty() {
        if first.starts_with('/') {
            return yes(!first.contains("..") && real_program(&under(root, first), root, pid));
        }
        if !safe(first) {
            return Here::No;
        }
        let sys = ["/usr/libexec/hearth/apps", "/usr/bin", "/usr/local/bin", "/usr/games", "/bin"];
        let found = sys.iter().any(|d| real_program(&under(root, d).join(first), root, pid)) || path.iter().any(|d| real_program(&d.join(first), root, pid));
        return yes(found || crate::parts::usable(first) || (safe(pid) && crate::parts::usable(pid)));
    }
    // Mantel: its desktop (Quickshell and its shell, or Mantel's own start).
    if e.id == "mantel" || pid == "mantel" {
        let q = ["/usr/bin/quickshell", "/usr/bin/hearth-mantel", "/usr/libexec/hearth/apps/hearth-mantel"].iter().any(|f| under(root, f).is_file())
            || path.iter().any(|d| d.join("quickshell").is_file());
        return yes(q || under(root, "/usr/share/nimbus/desktop/shell").is_dir() || crate::parts::usable("mantel"));
    }
    // It comes with something else (the looks and sounds are Mantel's): it's here when that is.
    if !e.with.is_empty() && e.with != "system" && depth < 3 {
        if let Some(c) = all.iter().find(|x| x.id != e.id && (x.id == e.with || x.part_id == e.with)) {
            return here_depth(c, root, path, all, depth + 1);
        }
    }
    if pid == "hearth-session" {
        return yes(under(root, "/usr/bin/nimbus-session").is_file() || crate::parts::usable(pid));
    }
    // Boot checks (hearth-boot-checks): the image's own boot check, which the Store's copy is a fix for.
    if pid == "hearth-boot-checks" {
        return yes(under(root, "/usr/lib/systemd/system-generators/hearth-etc-guard").is_file());
    }
    // A service or helper with no window (Hearth Link, the home server helper): its program or its service.
    let pid = if pid.is_empty() && e.id == "recovery" { "hearth-recovery" } else { pid };
    if safe(pid) {
        let files = ["/usr/bin", "/usr/libexec/hearth/apps", "/usr/libexec/hearth", "/usr/libexec/nimbus", "/usr/local/bin"];
        if files.iter().any(|d| real_program(&under(root, d).join(pid), root, pid)) {
            return Here::Yes;
        }
        let dirs = ["/usr/lib", "/usr/share/nimbus/desktop/shell", "/usr/share/hearth"];
        if dirs.iter().any(|d| under(root, d).join(pid).exists()) {
            return Here::Yes;
        }
        // (a service's unit alone isn't it: Hearth Link's unit stays in the image when its program was left out)
        return yes(crate::parts::usable(pid));
    }
    Here::Unknown
}

/// Whether each built-in entry is on this PC, looked at now (CI's pretend world: everything is, except what its
/// "not-in-image" or "not-on-pc" files name).
pub fn look_here(apps: &mut [Entry]) {
    let fixture = crate::paths::fixture();
    let all: Vec<Entry> = apps.to_vec();
    let path: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let root = std::env::var_os("HEARTH_STORE_SYSROOT").filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    for e in apps.iter_mut() {
        if e.kind != Kind::BuiltIn {
            continue;
        }
        e.here = match (&root, &fixture) {
            (Some(r), _) => here_at(e, r, &[], &all),
            (None, Some(f)) => {
                let out = [f.join("not-in-image"), f.join("not-on-pc")].iter().map(|p| std::fs::read_to_string(p).unwrap_or_default()).collect::<Vec<_>>().join("\n");
                let prog = e.program();
                if out.lines().map(str::trim).any(|l| !l.is_empty() && (l == e.id || l == prog || l == e.part_id)) { Here::No } else { Here::Yes }
            }
            (None, None) => here_at(e, Path::new("/"), &path, &all),
        };
    }
}

/// What a built-in entry's button does here: Open when its program is here, its own Settings page when it has no
/// window (Hearth Link: Settings › Hearth › Your devices), Updates when it isn't on this PC, else no button.
pub fn act(e: &Entry) -> Act {
    match e.here {
        Here::No => Act::Updates,
        _ if !e.open.trim().is_empty() && e.here == Here::Yes => Act::Open,
        _ if !e.settings.is_empty() => Act::Settings(e.settings.clone()),
        _ => Act::Nothing,
    }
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
    fn programs_for_the_whole_pc_are_store_apps_and_what_cant_work_says_so() {
        // the lists of Hearth from scratch themselves
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../os-bases/scratch/apps");
        let own = std::fs::read(here.join("extras.json")).unwrap();
        let (_, mut apps) = parse(br#"{"serial": 1, "apps": [{"id": "hearth-ai", "name": "Hearth AI", "github": "a/b"}, {"id": "beacon", "name": "Beacon", "kind": "builtin", "open": "beacon-app"},
            {"id": "x", "name": "X", "kind": "builtin", "partId": "hearth-session"}, {"id": "console-remote-play", "name": "C", "github": "a/b"}]}"#).unwrap();
        let newer = br#"{"extras": [{"id": "restic", "name": "restic", "kind": "app", "settings": "hs-backups", "part": {"id": "restic", "version": "99.1", "os": "scratch", "path": "restic", "system": true, "url": "https://x/r", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
            {"id": "rclone", "name": "rclone", "kind": "app", "part": {"id": "rclone", "version": "99.1", "os": "1.18", "path": "rclone", "system": true, "url": "https://x/r", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}}]}"#;
        add_extras(&mut apps, &own, Some(newer), "scratch");
        let later = br#"{"extras": [{"id": "later", "name": "Later", "kind": "app", "part": {"id": "later", "version": "1", "os": "scratch", "path": "later", "system": true, "url": "https://x/r", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}},
            {"id": "elsewhere", "name": "Elsewhere", "kind": "app", "part": {"id": "elsewhere", "version": "1", "os": "7", "path": "e", "system": true, "url": "https://x/r", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}}]}"#;
        let mut more = Vec::new();
        add_extras(&mut more, &own, Some(later), "scratch");
        assert!(more.iter().any(|e| e.id == "later") && !more.iter().any(|e| e.id == "elsewhere"), "new ones of the signed list, for this system");
        settle(&mut apps, |_| false);
        let e = |id: &str| apps.iter().find(|e| e.id == id).unwrap().clone();
        assert!(["tailscale", "podman", "syncthing", "ludusavi", "restic", "rclone"].iter().all(|i| e(i).kind == Kind::Store && e(i).part.unwrap().system && !e(i).settings.is_empty()));
        assert_eq!((e("restic").part.unwrap().version.as_str(), e("rclone").part.unwrap().version == "99.1"), ("99.1", false), "a newer one from the signed list, for this Hearth only");
        assert_eq!((e("hearth-ai").kind, e("hearth-ai").open.as_str()), (Kind::Store, "hearth-ai"), "in place of the Debian package");
        let also = crate::parts::also_from(&serde_json::from_slice(&std::fs::read(here.join("also-for.json")).unwrap()).unwrap());
        assert_eq!(also.os, ["1.18"]);
        assert!(crate::newer(&also.built_in["hearth-store-app"], "1.18"));
        not_here(&mut apps, &also);
        let e = |id: &str| apps.iter().find(|e| e.id == id).unwrap().clone();
        assert!(e("beacon").kind == Kind::Coming && e("beacon").cant.contains("Debian package"));
        assert!(e("x").kind == Kind::Coming && !e("x").cant.is_empty(), "by its part's name");
        assert!(e("console-remote-play").kind == Kind::Install && !e("console-remote-play").cant.is_empty(), "until a version that can");
        assert!(e("tailscale").cant.is_empty());
        // Hearth OS on Debian has neither file: nothing is different
        assert!(crate::parts::also().os.is_empty() && !crate::parts::fits("1.18", "scratch"));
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
/// Hearth from scratch: the programs for the whole PC that Debian's image has built in and that system doesn't (Tailscale, Podman,
/// Syncthing...), to Get like an app. The list is the system's own; the signed list's "extras" brings newer versions.
fn add_extras(apps: &mut Vec<Entry>, own: &[u8], signed: Option<&[u8]>, hearth: &str) {
    let read = |b: &[u8]| -> Vec<Entry> {
        let v: Value = serde_json::from_slice(b).unwrap_or(Value::Null);
        v.get("extras").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| Entry::from_json(x, false)).filter(|e| e.kind == Kind::Store && e.part.as_ref().is_some_and(|p| p.system)).collect()).unwrap_or_default()
    };
    let (mut own, new) = (read(own), signed.map(read).unwrap_or_default());
    // One that came after this system did (Developer tools, Jan 1, 2027) is there to Get as well.
    let later: Vec<Entry> = new.iter().filter(|n| !own.iter().any(|o| o.id == n.id) && n.part.as_ref().is_some_and(|p| crate::parts::fits(&p.os, hearth))).cloned().collect();
    own.extend(later);
    for e in own {
        let version = |e: &Entry| e.part.as_ref().map(|p| p.version.clone()).unwrap_or_default();
        let e = new.iter().find(|n| n.id == e.id && crate::newer(&version(n), &version(&e)) && n.part.as_ref().is_some_and(|p| crate::parts::fits(&p.os, hearth))).cloned().unwrap_or(e);
        // (Hearth AI is in the usual list too, as the Debian package this Hearth can't install)
        match apps.iter_mut().find(|a| a.id == e.id) {
            Some(a) => *a = e,
            None => apps.push(e),
        }
    }
}

/// What can't work on this Hearth is never something to Get or Open: it says why, and what to use instead, on its page.
pub fn not_here(apps: &mut [Entry], also: &crate::parts::Also) {
    for e in apps.iter_mut() {
        let pid = e.part.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| e.part_id.clone());
        if let Some(why) = also.not_here.get(&e.id).or_else(|| also.not_here.get(&pid)) {
            e.kind = Kind::Coming;
            e.cant = why.clone();
        } else if let Some((_, why)) = also.not_yet.get(&e.id) {
            e.cant = why.clone(); // (shown while its newest is that version: App::state)
        }
    }
}

pub fn load() -> Catalog {
    let mut cat = Catalog { source: "built-in".into(), ..Default::default() };
    let mut signed = None;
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
                signed = Some(b.clone());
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
    if let Ok(own) = std::fs::read("/usr/share/hearth/store/extras.json") {
        add_extras(&mut cat.apps, &own, signed.as_deref(), &std::fs::read_to_string("/usr/share/nimbus/version").unwrap_or_default());
    }
    // Hearth's apps that aren't in this Hearth OS: Store apps to Get, never "built in" (the owner, Nov 27).
    settle(&mut cat.apps, in_image);
    not_here(&mut cat.apps, crate::parts::also());
    // Each built-in one: is it really on this PC (the owner, Dec 10: "IF AN APP ISNT INSTALLED ON THE PC IS SHOULD NOT
    // SHOW ITS INSTALLED")?
    look_here(&mut cat.apps);
    // Steam, where it isn't part of the system (Hearth from scratch).
    if let Some(e) = crate::steam::entry().filter(|e| !cat.apps.iter().any(|a| a.id == e.id)) {
        cat.apps.push(e);
    }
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

/// Built-in entries are shown as on this PC only when they really are (the owner, Dec 10, 2026: "IF AN APP ISNT
/// INSTALLED ON THE PC IS SHOULD NOT SHOW ITS INSTALLED"; red flags 17, 18 and 23). Every case is looked at in a
/// pretend system folder (`root`), never this PC's.
#[cfg(test)]
mod on_this_pc {
    use super::*;
    use std::path::PathBuf;

    fn entry(j: serde_json::Value) -> Entry {
        Entry::from_json(&j, false).unwrap()
    }
    fn file(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel.trim_start_matches('/'));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, body).unwrap();
    }
    /// No Store copies anywhere (HEARTH_PARTS in a folder of its own, empty; set back when it's dropped).
    struct Copies(tempfile::TempDir);
    impl Copies {
        fn path(&self) -> &Path {
            self.0.path()
        }
    }
    impl Drop for Copies {
        fn drop(&mut self) {
            std::env::remove_var("HEARTH_PARTS");
            std::env::remove_var("HEARTH_PARTS_STATE");
        }
    }
    fn no_copies() -> Copies {
        let d = tempfile::tempdir().unwrap();
        std::env::set_var("HEARTH_PARTS", d.path());
        std::env::set_var("HEARTH_PARTS_STATE", d.path().join("state"));
        Copies(d)
    }
    /// Hearth Link's entry exactly as the signed list on hearthos.fun has it (Dec 10, 2026).
    fn hearth_link() -> Entry {
        entry(serde_json::json!({"id": "hearth-link", "name": "Hearth Link", "card": "pairing, sharing AI and files", "partId": "hearth-link", "group": "services", "kind": "builtin",
            "part": {"id": "hearth-link", "version": "1.18.6", "os": "1.18", "path": "hearth-link", "size": 10491817, "notes": ["The Hearth network"],
                     "url": "https://github.com/Dragongamer9/hearth-os/releases/download/part-hearth-link-1.18.6/hearth-link-1.18.6.tar.gz", "sha256": "a32fa5590f7c11faa2951dc887fb1ca87174f4f4441e7a587150e8b78d838a4c"}}))
    }

    #[test]
    fn hearth_link_on_this_pc_opens_its_settings_page_never_a_failing_open() {
        // The owner's screenshot (Dec 10): Hearth Link's page said "Built into Hearth OS" with "Open", and Open said
        // "Hearth Link isn't on this PC." although it is (a background service with no window).
        let _c = no_copies();
        let root = tempfile::tempdir().unwrap();
        file(root.path(), "/usr/bin/hearth-link", "\x7fELF");
        file(root.path(), "/usr/lib/systemd/user/hearth-link.service", "[Service]\nExecStart=/usr/bin/hearth-link serve\n");
        let mut e = hearth_link();
        assert_eq!(e.kind, Kind::BuiltIn);
        assert_eq!(e.part_id, "hearth-link");
        assert_eq!(e.settings, "link", "Settings › Hearth › Your devices");
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(e.here, Here::Yes, "its program is here, so it's on this PC");
        assert_eq!(act(&e), Act::Settings("link".into()), "no window: its button opens its Settings page, never Open");
        assert_ne!(act(&e), Act::Open);
    }

    /// An HP Chromebook, Dec 24, 2026: "Open" on Session's page started a second desktop inside the first.
    #[test]
    fn session_never_opens() {
        let _c = no_copies();
        let root = tempfile::tempdir().unwrap();
        file(root.path(), "/usr/bin/nimbus-session", "#!/bin/sh\n");
        let mut e = entry(serde_json::json!({"id": "part-hearth-session", "name": "Session", "kind": "builtin", "open": "hearth-session", "partId": "hearth-session"}));
        assert!(e.open.is_empty());
        assert!(!e.could_be_store_app());
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(act(&e), Act::Settings("firebox".into()));
    }

    #[test]
    fn hearth_link_not_on_this_pc_says_so() {
        let _c = no_copies();
        let root = tempfile::tempdir().unwrap();
        // its service file alone isn't Hearth Link (the image keeps it when the program was left out)
        file(root.path(), "/usr/lib/systemd/user/hearth-link.service", "[Service]\nExecStart=/usr/bin/hearth-link serve\n");
        let mut e = hearth_link();
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(e.here, Here::No);
        assert_eq!(act(&e), Act::Updates, "not here: Hearth OS updates, not Open and not its Settings page");
    }

    #[test]
    fn a_built_in_app_whose_program_is_missing_is_not_installed() {
        let _c = no_copies();
        let root = tempfile::tempdir().unwrap();
        let mut e = entry(serde_json::json!({"id": "calendar", "name": "Calendar", "kind": "builtin", "open": "hearth-calendar", "inImage": true}));
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(e.here, Here::No, "the list says built in, but its program isn't on this PC");
        assert_eq!(act(&e), Act::Updates);
        file(root.path(), "/usr/bin/hearth-calendar", "\x7fELF");
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(e.here, Here::Yes);
        assert_eq!(act(&e), Act::Open, "here and has a window: Open");
        // a program with arguments, and one found only on the PATH
        let mut d = entry(serde_json::json!({"id": "disk-usage", "name": "Disk usage", "kind": "builtin", "open": "hearth-tools --app disk-usage"}));
        d.here = here_at(&d, root.path(), &[], &[]);
        assert_eq!(d.here, Here::No);
        let bin = tempfile::tempdir().unwrap();
        file(bin.path(), "/hearth-tools", "#!/bin/sh\n");
        d.here = here_at(&d, root.path(), &[bin.path().to_path_buf()], &[]);
        assert_eq!(d.here, Here::Yes);
    }

    #[test]
    fn a_two_line_start_whose_program_was_left_out_is_not_the_app() {
        // /usr/bin/<app> is Hearth's start (hearth-part, else exec the built-in program); build.sh leaves the program
        // out when it can't run: the start alone isn't the app.
        let c = no_copies();
        let root = tempfile::tempdir().unwrap();
        let start = "#!/bin/sh\n# Hearth hearth-files-app: the Hearth Store's newer copy when one is installed (hearth-part), else the built-in program.\n[ -n \"$HOME\" ] && [ -e \"$HOME/.local/share/hearth/parts/hearth-files-app/part.json\" ] && [ -x /usr/libexec/hearth/hearth-part ] && exec /usr/libexec/hearth/hearth-part run hearth-files-app /usr/libexec/hearth/apps/hearth-files-app \"$@\"\nexec /usr/libexec/hearth/apps/hearth-files-app \"$@\"\n";
        file(root.path(), "/usr/bin/hearth-files-app", start);
        let mut e = entry(serde_json::json!({"id": "files", "name": "Hearth Files", "kind": "builtin", "open": "hearth-files-app"}));
        e.here = here_at(&e, root.path(), &[], &[]);
        assert_eq!(e.here, Here::No, "the start is there, its program isn't");
        // its Store copy (as hearth-part leaves it) makes it here
        let v = c.path().join("hearth-files-app/1.18.2");
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("hearth-files-app"), "#!/bin/sh\n").unwrap();
        std::fs::write(c.path().join("hearth-files-app/part.json"), r#"{"id": "hearth-files-app", "version": "1.18.2", "os": "1.18", "path": "hearth-files-app"}"#).unwrap();
        assert_eq!(here_at(&e, root.path(), &[], &[]), Here::Yes, "the Store's copy runs");
        std::fs::remove_file(v.join("hearth-files-app")).unwrap();
        assert_eq!(here_at(&e, root.path(), &[], &[]), Here::No, "a part.json without its program is nothing");
        file(root.path(), "/usr/libexec/hearth/apps/hearth-files-app", "\x7fELF");
        assert_eq!(here_at(&e, root.path(), &[], &[]), Here::Yes, "the built-in program is here");
    }

    #[test]
    fn services_desktops_and_plugins_are_looked_for_where_the_image_puts_them() {
        let _c = no_copies();
        let root = tempfile::tempdir().unwrap();
        let mantel = entry(serde_json::json!({"id": "mantel", "name": "Mantel", "kind": "builtin", "partId": "mantel", "group": "desktop"}));
        let looks = entry(serde_json::json!({"id": "looks", "name": "Looks", "kind": "builtin", "with": "mantel"}));
        let helper = entry(serde_json::json!({"id": "home-server-helper", "name": "Home server helper", "kind": "builtin", "partId": "hearth-home-server-helper"}));
        let sync = entry(serde_json::json!({"id": "decky-hearth-sync", "name": "Hearth Sync", "kind": "builtin", "decky": "decky-hearth-sync"}));
        let recovery = entry(serde_json::json!({"id": "recovery", "name": "Recovery", "kind": "builtin", "with": "system"}));
        let all = vec![mantel.clone(), looks.clone(), helper.clone(), sync.clone(), recovery.clone()];
        for e in &all {
            assert_eq!(here_at(e, root.path(), &[], &all), Here::No, "{} isn't in an empty system", e.id);
        }
        file(root.path(), "/usr/bin/quickshell", "\x7fELF");
        file(root.path(), "/usr/libexec/nimbus/hearth-home-server-helper", "#!/usr/bin/python3\n");
        file(root.path(), "/usr/share/hearth/decky-hearth-sync/plugin.json", "{}");
        file(root.path(), "/usr/libexec/nimbus/hearth-recovery", "#!/bin/sh\n");
        for e in &all {
            assert_eq!(here_at(e, root.path(), &[], &all), Here::Yes, "{} is here", e.id);
        }
        // each one's button: its own Settings page (no window of its own)
        let with_here = |e: &Entry| Entry { here: Here::Yes, ..e.clone() };
        assert_eq!(act(&with_here(&mantel)), Act::Settings("desktop-layout".into()));
        assert_eq!(act(&with_here(&helper)), Act::Settings("hs-overview".into()));
        assert_eq!(act(&with_here(&sync)), Act::Settings("steam".into()));
        // nothing to look for and no page: no button at all (never a dead one)
        let odd = entry(serde_json::json!({"id": "something", "name": "Something", "kind": "builtin"}));
        assert_eq!(here_at(&odd, root.path(), &[], &all), Here::Unknown);
        assert_eq!(act(&odd), Act::Nothing);
    }

    /// Units and names where parts meet: every Settings page a built-in entry opens is a real page of Settings
    /// (hosts/hearth-ui/apps/settings/src/pages_list.rs), and no built-in part without a window says "Open".
    #[test]
    fn every_built_in_entry_in_the_image_has_a_working_button() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let list = std::fs::read(dir.join("../../../../os/system_files/usr/share/hearth/store/catalog.json")).unwrap();
        let pages = std::fs::read_to_string(dir.join("../settings/src/pages_list.rs")).unwrap();
        let (_, apps) = parse(&list).unwrap();
        let mut checked = 0;
        for e in apps.iter().filter(|e| e.kind == Kind::BuiltIn) {
            if !e.settings.is_empty() {
                assert!(pages.contains(&format!("id: \"{}\"", e.settings)), "{}: Settings has no page {:?}", e.id, e.settings);
            }
            let here = Entry { here: Here::Yes, ..e.clone() };
            if e.open.trim().is_empty() {
                assert_ne!(act(&here), Act::Open, "{} has no window: never Open", e.id);
            } else {
                assert_eq!(act(&here), Act::Open, "{} has a window", e.id);
            }
            assert_eq!(act(&Entry { here: Here::No, ..e.clone() }), Act::Updates, "{} not on this PC: never Open", e.id);
            checked += 1;
        }
        assert!(checked > 20);
        let link = apps.iter().find(|e| e.id == "hearth-link").unwrap();
        assert_eq!(link.settings, "link");
    }
}
