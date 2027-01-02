//! A PC moves here from Hearth OS on Debian (../../MOVE-FROM-DEBIAN.md): Brackhorn goes beside it on the same drive, both use the same
//! home folders where they lie, and Debian goes on being what starts until the person says otherwise. hearth-move's commands:
//!
//!   look   what's there, what comes along, what doesn't, and what's in the way. Changes nothing.
//!   run    makes room at the end of Debian's btrfs, puts Brackhorn there, and has the PC start it once (from the USB stick)
//!   clear  Hearth OS on Debian is taken off for good, people's folders stay (from Brackhorn, once it's kept)
//!   keep   Brackhorn starts first from now on;  back: Debian does again (from Brackhorn)
//!   undo   takes Brackhorn out again and gives Debian its room back (from the stick, or from Debian)
//!
//! How far a move got is never written down and believed: it's read from the drive each time (is the snapshot there, how big are the
//! file system and its partition, are Hearth's partitions finished). So `run` after a power cut goes on, and `undo` works from anywhere.
//! At every moment in between Debian starts: what's its own is only ever moved by btrfs itself (which can lose the power at any time),
//! and a partition that's bigger than the file system in it is harmless. The file system always gets smaller first, and bigger last.

use std::fs::File;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::early::mount;
use crate::gpt::{self, Gpt, Part};
use crate::home::{self, Elsewhere};
use crate::install::{self, e2s, Account, R, UNFINISHED};
use crate::server::Server;
use crate::update::stage;
use crate::{btrfs, keep, slots};

const GIB: u64 = 1 << 30;
const MIB: u64 = 1 << 20;
/// Room for what isn't in the home folders: programs from the Store, updates, logs.
pub const FILES: u64 = 8 * GIB;
/// The room Brackhorn is given beside the other, and the least it can do with.
const ROOM: u64 = 34 * GIB;
const LEAST: u64 = 18 * GIB;
/// What the start-up partition and the two systems take of it, at least.
const SYSTEMS: u64 = 9 * GIB;
/// What Debian's file system keeps free after that.
const LEFT: u64 = 10 * GIB;

/// Without a USB stick: the setup starts from the drive, in memory.
pub mod memory;
/// What the app on Hearth OS asks for, as root.
pub mod desk;

/// The system whose programs decide what comes along: the one this runs in, or (on Hearth OS, before Brackhorn is there) a list of Brackhorn's own.
static HAS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
fn brackhorns() -> &'static Path {
    HAS.get().map_or(Path::new("/"), PathBuf::as_path)
}

const AT: &str = "/run/hearth/move";
/// At the top of the btrfs, where neither system looks: the picture of the home folders from before, and how the drive was.
const OURS: &str = ".hearth-move";
const BEFORE: &str = "before.json";
const HOME_BEFORE: &str = "home-before";
/// There once Hearth OS on Debian was taken off for good (`clear`): what's left of it is people's folders, and nothing may count on it any more.
const CLEARED: &str = "cleared";
/// This Hearth's own copy of the apps from Flathub that were on Debian (they share their blocks with Debian's).
const FLATPAK: &str = "hearth-flatpak";
/// ... and of what a home server's apps keep (home.rs, `SERVER_DATA`).
const SERVER: &str = "hearth-server";
const DEPLOY: &str = "root/ostree/deploy/default";

// ------------------------------------------------------------------ finding it

/// Hearth OS on Debian on one of the PC's drives.
struct Old {
    /// "nvme0n1", and its partition's device.
    disk: String,
    dev: String,
    part: Part,
    table: Gpt,
    sup: btrfs::Super,
    /// The partition with its kernels.
    boot: Option<String>,
}

fn olds() -> Vec<Old> {
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|d| !install::not_a_drive(d)).collect();
    names.sort();
    let mut out = Vec::new();
    for disk in names {
        let path = format!("/dev/{disk}");
        let Some(table) = File::open(&path).ok().and_then(|f| Gpt::read(&f).ok()) else { continue };
        let parts = table.parts();
        let on = |p: &Part| gpt::part_dev(&path, p.number);
        for part in parts.iter().filter(|p| !p.name.starts_with("HEARTH-")) {
            let dev = on(part);
            let Some(sup) = btrfs::superblock(&dev) else { continue };
            // By its name, or by what's in it: the first Hearth OS was put on by Fedora's installer, which names its partitions otherwise or not at all.
            if part.name != "hearth" && !Open::top(&dev, false).is_ok_and(|t| hearth_in(&t.0)) {
                continue;
            }
            let boot = parts.iter().find(|p| p.name == "boot").map(on).or_else(|| parts.iter().filter(|p| p.number != part.number).map(on).find(|d| ext4(d) && Open::boot(d).is_ok_and(|b| kernels_in(&b.0))));
            out.push(Old { disk: disk.clone(), dev, part: part.clone(), table: table.clone(), sup, boot });
        }
    }
    out
}

/// A Hearth OS as its images are put on a drive, whatever its partition is called.
fn hearth_in(top: &Path) -> bool {
    std::fs::read_dir(top.join(DEPLOY).join("deploy")).into_iter().flatten().flatten().any(|v| v.path().join("usr/share/nimbus").is_dir())
}

fn fedora(release: &str) -> bool {
    let r = release.to_lowercase();
    r.contains("fedora") && !r.contains("debian")
}

/// The list of versions that start.
fn kernels_in(boot: &Path) -> bool {
    std::fs::read_dir(boot.join("loader/entries")).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("ostree=/")))
}

fn ext4(dev: &str) -> bool {
    crate::drives::read_start(dev).is_some_and(|b| crate::drives::probe(&b).is_some_and(|f| f.kind == "ext4"))
}

/// Debian's /var, from the btrfs' top: in the system's own folder, or a subvolume of its own (Fedora's installer makes one).
fn var_of(top: &Path) -> PathBuf {
    let (within, own) = (top.join(DEPLOY).join("var"), top.join("var"));
    if !within.join("lib").is_dir() && own.join("lib").is_dir() { own } else { within }
}

/// Where a device is already open, if it is (when this runs on the system that's on it).
pub(crate) fn opened(dev: &str) -> Option<String> {
    let real = |d: &str| std::fs::canonicalize(d).unwrap_or_else(|_| d.into());
    let mounts = std::fs::read_to_string("/proc/self/mounts").ok()?;
    mounts.lines().map(|l| l.split(' ').collect::<Vec<_>>()).find(|f| f.len() > 2 && f[0].starts_with("/dev/") && real(f[0]) == real(dev)).map(|f| f[1].replace("\\040", " "))
}

/// A file system opened for as long as this is kept.
struct Open(PathBuf, bool);

impl Drop for Open {
    fn drop(&mut self) {
        if self.1 {
            if let Ok(c) = std::ffi::CString::new(self.0.to_string_lossy().as_bytes()) {
                unsafe { libc::umount2(c.as_ptr(), 0) };
            }
        }
    }
}

impl Open {
    /// All of the btrfs, from its top. `write`: to change it; otherwise in a way that changes nothing.
    fn top(dev: &str, write: bool) -> R<Open> {
        let at = Path::new(AT).join("top");
        std::fs::create_dir_all(&at).map_err(e2s)?;
        let to = at.to_string_lossy();
        let r = match (write, opened(dev).is_some()) {
            (true, _) => mount(dev, &to, "btrfs", libc::MS_NOATIME | libc::MS_NODEV | libc::MS_NOSUID, "subvolid=5"),
            (false, true) => mount(dev, &to, "btrfs", libc::MS_RDONLY, "subvolid=5"),
            (false, false) => mount(dev, &to, "btrfs", libc::MS_RDONLY, &format!("subvolid=5,{}", keep::leave_alone("btrfs"))),
        };
        r.map_err(|e| format!("the drive Hearth OS is on can't be opened ({e})"))?;
        Ok(Open(at, true))
    }

    fn boot(dev: &str) -> R<Open> {
        if let Some(at) = opened(dev) {
            return Ok(Open(at.into(), false));
        }
        let at = Path::new(AT).join("boot");
        std::fs::create_dir_all(&at).map_err(e2s)?;
        mount(dev, &at.to_string_lossy(), "ext4", libc::MS_RDONLY, keep::leave_alone("ext4")).map_err(|e| format!("the partition with Debian's kernels can't be opened ({e})"))?;
        Ok(Open(at, true))
    }
}

/// The folder (from the btrfs' top) of the version of Debian's system that starts: what the newest of its start-up entries says.
fn running_version(boot: &Path, top: &Path) -> R<PathBuf> {
    let mut best: Option<(u32, String)> = None;
    for e in std::fs::read_dir(boot.join("loader/entries")).map_err(|_| "Debian's list of its versions isn't there")?.flatten() {
        let t = std::fs::read_to_string(e.path()).unwrap_or_default();
        let word = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k).filter(|r| r.starts_with([' ', '\t']))).map(str::trim);
        let Some(o) = word("options").and_then(|o| o.split_whitespace().find_map(|w| w.strip_prefix("ostree=/"))) else { continue };
        let n = word("version").and_then(|v| v.parse().ok()).unwrap_or(0);
        if best.as_ref().is_none_or(|b| n > b.0) {
            best = Some((n, o.to_string()));
        }
    }
    let (_, link) = best.ok_or("Debian's list of its versions can't be read")?;
    let root = std::fs::canonicalize(top.join("root")).map_err(e2s)?;
    let dep = std::fs::canonicalize(root.join(&link)).map_err(|_| "the version of Debian that starts can't be found")?;
    if !dep.starts_with(&root) || !dep.join("etc/passwd").is_file() {
        return Err("the version of Debian that starts can't be found".into());
    }
    Ok(dep)
}

// ------------------------------------------------------------------ what comes along

/// What's brought over once from Debian. It's read only, and this list is all of it: nothing else sneaks in.
#[derive(Clone, Debug, Default)]
pub struct Brought {
    pub people: Vec<Account>,
    pub host: String,
    pub timezone: String,
    pub signin: String,
    /// Apps that keep their version until the person has chosen.
    held: Vec<String>,
    keyboard: Option<String>,
    /// Files for Brackhorn's /etc and /var/lib (from the data partition's top), with their permissions and group.
    files: Vec<(PathBuf, Vec<u8>, u32, &'static str)>,
    home: Option<Elsewhere>,
    /// A home server's own things, and the partition they're on.
    server: Server,
    /// Debian's /etc, while it's looked at.
    etc: PathBuf,
    /// What it still needs at the first start.
    finish: Option<Value>,
    dev: String,
    wifi: usize,
    bluetooth: usize,
    printers: usize,
}

fn lines(etc: &Path, f: &str) -> R<Vec<Vec<String>>> {
    let t = std::fs::read_to_string(etc.join(f)).map_err(|_| format!("Debian's accounts can't be read ({f})"))?;
    Ok(t.lines().map(|l| l.split(':').map(str::to_string).collect()).collect())
}

/// Debian's people, as accounts here: the same name, number, password and containers' numbers.
fn people(etc: &Path) -> R<Vec<Account>> {
    let (passwd, shadow, group) = (lines(etc, "passwd")?, lines(etc, "shadow")?, lines(etc, "group")?);
    let sub = |f: &str, n: &str| lines(etc, f).ok().and_then(|v| v.into_iter().find(|l| l.len() == 3 && l[0] == n)).map(|l| format!("{}:{}", l[1], l[2]));
    let mut out = Vec::new();
    for l in passwd.iter().filter(|l| l.len() >= 7) {
        let (Ok(uid), Ok(gid)) = (l[2].parse::<u32>(), l[3].parse::<u32>()) else { continue };
        if !(1000..60000).contains(&uid) || l[6].ends_with("nologin") || l[6].ends_with("/false") {
            continue;
        }
        let name = l[0].clone();
        if name == crate::accounts::STAND_IN {
            return Err("somebody's account here is called \"hearth\", which Brackhorn uses itself".into());
        }
        if l[5] != format!("/var/home/{name}") && l[5] != format!("/home/{name}") {
            return Err(format!("{name}'s folder isn't in the usual place ({})", l[5]));
        }
        let secret = shadow.iter().find(|s| s[0] == name).map(|s| s[1..].join(":")).ok_or_else(|| format!("{name}'s password can't be read"))?;
        let admin = group.iter().any(|g| g.len() > 3 && ["wheel", "sudo"].contains(&g[0].as_str()) && g[3].split(',').any(|m| m == name));
        let own = |f| sub(f, &name).unwrap_or_else(|| format!("{}:65536", 524288 + (uid as u64 - 1000) * 65536));
        out.push(Account { sub: [own("subuid"), own("subgid")], full: l[4].split(',').next().unwrap_or("").to_string(), name, uid, gid, secret, admin });
    }
    if out.is_empty() {
        return Err("there's nobody with an account on it".into());
    }
    Ok(out)
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => v.extend(files_in(&e.path())),
            Ok(t) if t.is_file() => v.push(e.path()),
            _ => {}
        }
    }
    v.sort();
    v
}

/// Reads all of it. `dep`: Debian's system, `var`: its /var.
fn bring(dep: &Path, var: &Path, home: Elsewhere) -> R<Brought> {
    let etc = dep.join("etc");
    let text = |f: &str| std::fs::read_to_string(etc.join(f)).unwrap_or_default();
    let people = people(&etc)?;
    let host = Some(text("hostname").trim().to_string()).filter(|h| !h.is_empty()).unwrap_or("brackhorn".into());
    let timezone = std::fs::read_link(etc.join("localtime")).ok().and_then(|l| l.to_string_lossy().split_once("zoneinfo/").map(|z| z.1.to_string())).unwrap_or("UTC".into());
    let first = people.iter().find(|p| p.uid == 1000).unwrap_or(&people[0]).name.clone();
    let mode = if etc.join("nimbus/no-autologin").exists() { "start" } else { "auto" };
    let mut b = Brought { signin: json!({"mode": mode, "user": first}).to_string() + "\n", people, host, timezone, home: Some(home), ..Default::default() };
    b.held = installed_apps(&var.join("lib/flatpak"));
    b.keyboard = Some(text("default/keyboard")).filter(|t| t.contains("XKBLAYOUT"));
    let up = Path::new("system/etc/upper");
    let mut take = |from: &Path, to: PathBuf, mode: u32, group: &'static str| -> R<bool> {
        match std::fs::read(from) {
            Ok(t) => {
                b.files.push((to, t, mode, group));
                Ok(true)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("{} can't be read ({e})", from.display())),
        }
    };
    let (mut wifi, mut bluetooth, mut printers) = (0, 0, 0);
    for f in files_in(&etc.join("NetworkManager/system-connections")).iter().filter(|f| f.extension().is_some_and(|x| x == "nmconnection")) {
        let to = up.join("NetworkManager/system-connections").join(f.file_name().unwrap_or_default());
        wifi += take(f, to, 0o600, "root")? as usize;
    }
    // A folder for each Bluetooth part of the PC, and in it one for each device with the key they agreed on.
    for f in files_in(&var.join("lib/bluetooth")) {
        bluetooth += (take(&f, Path::new("programdata/bluetooth").join(f.strip_prefix(var.join("lib/bluetooth")).map_err(e2s)?), 0o600, "root")? && f.ends_with("info")) as usize;
    }
    let list = text("cups/printers.conf");
    if take(&etc.join("cups/printers.conf"), up.join("cups/printers.conf"), 0o600, "lp")? {
        printers = list.lines().filter(|l| l.starts_with("<Printer ") || l.starts_with("<DefaultPrinter ")).count();
        for f in files_in(&etc.join("cups/ppd")).iter().filter(|f| f.extension().is_some_and(|x| x == "ppd")) {
            take(f, up.join("cups/ppd").join(f.file_name().unwrap_or_default()), 0o640, "lp")?;
        }
    }
    (b.wifi, b.bluetooth, b.printers) = (wifi, bluetooth, printers);
    Ok(b)
}

impl Brought {
    /// This Hearth's account files: Debian's people, and the ones who only open shared folders.
    pub fn accounts(&self, own: &std::collections::BTreeMap<&str, String>, days: u64) -> R<Vec<(&'static str, String, u32)>> {
        let mut files = install::accounts_of(&self.people, own, days);
        let mut text = ["passwd", "group", "shadow"].map(|n| files.iter().find(|f| f.0 == n).map(|f| f.1.clone()).unwrap_or_default());
        let [p, g, s] = &mut text;
        self.server.accounts(p, g, s)?;
        for (n, t) in ["passwd", "group", "shadow"].into_iter().zip(text) {
            if let Some(f) = files.iter_mut().find(|f| f.0 == n) {
                f.1 = t;
            }
        }
        Ok(files)
    }

    /// Writes it on the new data partition. `groups`: this system's own group file.
    pub fn put(&self, data: &Path, groups: &str) -> R<()> {
        use std::os::unix::fs::{chown, PermissionsExt};
        let upper = data.join("system/etc/upper");
        let folder = |p: &Path, mode: u32| std::fs::create_dir_all(p).and_then(|()| std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))).map_err(e2s);
        for (d, mode) in [("NetworkManager", 0o755), ("NetworkManager/system-connections", 0o700), ("hearth", 0o755), ("default", 0o755), ("cups", 0o755), ("cups/ppd", 0o755)] {
            folder(&upper.join(d), mode)?;
        }
        let write = |to: &Path, t: &[u8], mode: u32, group: &str| -> R<()> {
            if let Some(d) = to.parent().filter(|d| !d.is_dir()) {
                folder(d, 0o700)?;
            }
            std::fs::write(to, t).and_then(|()| std::fs::set_permissions(to, std::fs::Permissions::from_mode(mode))).map_err(|e| format!("can't write {}: {e}", to.display()))?;
            let gid = groups.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|g| g[0] == group).and_then(|g| g.get(2)?.parse().ok()).unwrap_or(0);
            chown(to, Some(0), Some(gid)).map_err(e2s)
        };
        for (to, t, mode, group) in &self.files {
            write(&data.join(to), t, *mode, group)?;
        }
        if let Some(k) = &self.keyboard {
            write(&upper.join("default/keyboard"), k.as_bytes(), 0o644, "root")?;
        }
        write(&upper.join("hearth/signin.json"), self.signin.as_bytes(), 0o644, "root")?;
        write(&data.join(HELD.trim_start_matches("/data/")), (json!(self.held).to_string() + "\n").as_bytes(), 0o644, "root")?;
        if !self.server.is_empty() {
            stage("own", 90.0, "Bringing the home server's own files");
            let top = Open::top(&self.dev, false)?;
            self.server.put(&top.0, data)?;
        }
        if let Some(f) = &self.finish {
            write(&data.join(crate::finish::NOTE.trim_start_matches("/data/")), (f.to_string() + "\n").as_bytes(), 0o644, "root")?;
        }
        let home = self.home.as_ref().ok_or("where the home folders are isn't known")?;
        write(&data.join("system/home.json"), (home.json().to_string() + "\n").as_bytes(), 0o644, "root")
    }
}

// ------------------------------------------------------------------ the look

/// What of a home server was seen to work here after a move, with its data (tests.d/86, 87, 91, 92). What isn't here isn't said to start.
const SERVER_TRIED: [&str; 5] = ["Shared folders", "Jellyfin", "oss:vaultwarden", "oss:nextcloud", "app:immich"];

/// What a page calls it: "app:ID" (Settings' Server apps), "oss:NAME" (Hearth's open-source servers), or a container's own name.
pub fn server_name(key: &str) -> String {
    let id = key.split_once(':').map_or(key, |k| k.1);
    match id {
        "ntfy" => "ntfy".into(),
        "urbackup" => "UrBackup".into(),
        "homeassistant" => "Home Assistant".into(),
        _ if !key.contains(':') => id.into(),
        _ => id[..1].to_uppercase() + &id[1..],
    }
}

/// What's on a page as staying behind: "mid" something to do again, "no" it isn't in Brackhorn.
fn stay(kind: &str, title: impl Into<String>, text: impl Into<String>) -> Value {
    json!({"kind": kind, "title": title.into(), "text": text.into()})
}

/// Can containers run here? The system's own Podman, or the Hearth Store's, which a moved home server gets by itself (finish.rs).
fn podman(sys: &Path) -> bool {
    has(sys, &["usr/bin/podman"]) || std::fs::read_to_string(sys.join("usr/share/hearth/store/extras.json")).is_ok_and(|t| t.contains("\"podman\""))
}

/// The server apps that are on in somebody's Settings (server-apps.json), and containers they start themselves. A list that can't be
/// read is said as one: never "none".
fn server_apps(home: &Path) -> Vec<String> {
    let mut v = Vec::new();
    match std::fs::read(home.join(".config/nimbus/server-apps.json")) {
        Ok(b) => match serde_json::from_slice::<Value>(&b) {
            Ok(j) => v.extend(j["apps"].as_object().into_iter().flatten().filter(|(_, a)| a["on"] == true).map(|(k, _)| format!("app:{k}"))),
            Err(_) => v.push("server apps (their list can't be read)".into()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => v.push("server apps (their list can't be read)".into()),
    }
    for e in std::fs::read_dir(home.join(".config/containers/systemd")).into_iter().flatten().flatten() {
        if let Some(n) = e.file_name().to_string_lossy().strip_suffix(".container") {
            v.push(n.to_string());
        }
    }
    v.extend(crate::finish::containers(home).into_iter().filter(|c| c.starts_with("oss:")));
    v.sort();
    v.dedup();
    v
}

/// What each part of a home server does here: starts, or why not. `can`: containers run here.
pub fn server_words(parts: &[&str], apps: &[String], can: bool) -> Vec<Value> {
    let word = |key: &str, can: bool| {
        let ok = can && SERVER_TRIED.contains(&key);
        let why = if ok { "" } else if can { "Not tried on Brackhorn yet" } else { "Nothing on Brackhorn runs containers yet" };
        json!({"id": key, "name": server_name(key), "starts": ok, "why": why})
    };
    parts.iter().map(|p| word(p, true)).chain(apps.iter().map(|a| word(a, can))).collect()
}

/// How the reason begins that a home server isn't moved by itself: only when somebody said so after reading what starts and what doesn't.
const IS_SERVER: &str = "This PC is a home server";

/// "Put Brackhorn beside it anyway" was picked on a home server (the owner, Jan 1, 2027: "Yes that's fine"). A plan that doesn't say it is refused.
fn said_anyway(plan: &Value) -> bool {
    plan["homeServer"] == "anyway"
}

/// What the server apps keep in these homes, as (folders there, folders that are really on another drive, as (which, where)).
fn server_data(homes: &[PathBuf]) -> (Vec<(PathBuf, &'static str)>, Vec<(String, String)>) {
    let (mut kept, mut away) = (Vec::new(), Vec::new());
    for h in homes {
        for f in home::SERVER_DATA {
            // (a link anywhere on the way there leads out of the home folder)
            let mut at = h.clone();
            let link = f.split('/').find_map(|part| {
                at.push(part);
                std::fs::read_link(&at).ok()
            });
            match link {
                Some(to) => away.push((f.to_string(), to.display().to_string())),
                None if h.join(f).is_dir() => kept.push((h.clone(), f)),
                None => {}
            }
        }
    }
    (kept, away)
}

/// UrBackup's backups can be on a drive somebody picked; its list of them is in its database, and that's a copy here.
fn backups_elsewhere(home: &Path) -> Option<Value> {
    let j: Value = serde_json::from_slice(&std::fs::read(home.join(".config/nimbus/server-apps.json")).ok()?).ok()?;
    let a = &j["apps"]["urbackup"];
    let store = a["opts"]["store"].as_str().filter(|s| a["on"] == true && !s.starts_with("~/Server apps/") && !s.contains("/Server apps/"))?;
    Some(stay("mid", "UrBackup's list of new backups", format!("Both write to {store}; if you go back, the list there doesn't know the ones made here")))
}

/// The packages somebody added to Debian's own system (hearth-unlock's record), by name.
fn added_packages(record: std::io::Result<Vec<u8>>) -> Option<Value> {
    let unread = || stay("no", "Packages you added (.deb)", "Their list can't be read");
    let b = match record {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => return Some(unread()),
    };
    let Ok(v) = serde_json::from_slice::<Value>(&b) else { return Some(unread()) };
    let names: Vec<&str> = v["manual"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    (!names.is_empty()).then(|| stay("no", if names.len() == 1 { "1 package you added (.deb)".into() } else { format!("{} packages you added (.deb)", names.len()) }, names.join(", ")))
}

/// Whether a program is in this system (`sys`: `/`; the stick's is the one that's put on the drive). Read from it, never from a list made by hand.
fn has(sys: &Path, places: &[&str]) -> bool {
    places.iter().any(|p| sys.join(p).exists())
}

/// The Hearth Store's apps in somebody's folder (`.local/share/hearth/parts`), as (how many are in Brackhorn too, the names of those to get
/// again). Each system has its own copies of them (home.rs, `OWN`). A copy that's a folder is a piece of Hearth itself, not an app.
fn store_apps(home: &Path, sys: &Path) -> (usize, Vec<String>) {
    let (mut here, mut again) = (0, Vec::new());
    for e in std::fs::read_dir(home.join(home::OWN[0])).into_iter().flatten().flatten() {
        let (id, at) = (e.file_name().to_string_lossy().into_owned(), e.path());
        let Some(j) = std::fs::read(at.join("part.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
        let (Some(version), Some(path)) = (j["version"].as_str(), j["path"].as_str().map(|p| p.trim_matches('/'))) else { continue };
        let copy = at.join(version);
        if path.is_empty() || !copy.join(path).is_file() {
            continue;
        }
        let program = path.rsplit('/').next().unwrap_or(path);
        if has(sys, &["bin", "usr/bin", "usr/libexec/hearth/apps"].map(|d| format!("{d}/{program}")).each_ref().map(String::as_str)) {
            here += 1;
            continue;
        }
        let menu = files_in(&copy.join("share/applications")).into_iter().find(|f| f.extension().is_some_and(|x| x == "desktop"));
        let name = menu.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| t.lines().find_map(|l| l.strip_prefix("Name=").map(|n| n.trim().to_string())));
        again.push(name.filter(|n| !n.is_empty()).unwrap_or(id));
    }
    again.sort();
    (here, again)
}

/// Decky's plugins in a person's folder (`homebrew/plugins`; both systems use the same).
fn plugins(home: &Path) -> usize {
    std::fs::read_dir(home.join("homebrew/plugins")).map_or(0, |d| d.flatten().filter(|e| e.path().is_dir()).count())
}

const DECKY: &str = "usr/lib/hearth-decky/PluginLoader";

/// Things on it that Brackhorn has nothing for yet, as (what's in the way, what only doesn't come along, the server apps).
fn what_stays(top: &Path, var: &Path, b: &Brought) -> (Vec<String>, Vec<Value>, Vec<Value>) {
    let sys = brackhorns();
    let (mut stops, mut stays) = (Vec::new(), Vec::new());
    let some = |p: PathBuf| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());
    let (mut server, mut apps) = (Vec::new(), Vec::new());
    for p in &b.people {
        let h = top.join("home").join(&p.name);
        let own = server_apps(&h);
        if own.is_empty() && some(h.join(".local/share/containers/storage/overlay-images")) {
            stays.push(stay("no", format!("{}'s own containers", if p.full.is_empty() { &p.name } else { &p.full }), "They and their files stay on the Hearth you have now"));
        }
        apps.extend(own);
    }
    if !apps.is_empty() {
        server.push(format!("server apps ({})", apps.iter().map(|a| server_name(a)).collect::<Vec<_>>().join(", ")));
    }
    // (the folder itself, with its lock, is on every Hearth OS on Debian: a container has a folder of its own in it)
    if std::fs::read_dir(var.join("lib/containers/storage/overlay-containers")).is_ok_and(|d| d.flatten().any(|e| e.path().is_dir())) {
        server.push("containers of the whole PC".into());
    }
    // (AI models alone are for the one at the PC: the owner's laptop was called a home server for them, and left as it was)
    if std::fs::read_dir(var.join("lib/hearth/apps")).is_ok_and(|d| d.flatten().any(|a| a.file_name() != "ollama")) || var.join("lib/hearth/home-server-backups.json").exists() {
        server.push("the home server (shared folders, backups, its apps)".into());
    }
    if !server.is_empty() {
        stops.push(format!("{IS_SERVER}: {}. Not all of that is known to work on Brackhorn yet, so it could stop while Brackhorn is on.", server.join(", ")));
    }
    if some(var.join("lib/fprint")) {
        stays.push(if has(sys, &["usr/libexec/fprintd"]) { stay("mid", "Your fingerprints", "Put your finger in again on Brackhorn") } else { stay("no", "Your fingerprints", "Brackhorn can't use the reader yet") });
    }
    let homes = || b.people.iter().map(|p| top.join("home").join(&p.name));
    if !has(sys, &[DECKY]) && homes().any(|h| h.join("homebrew/plugins").is_dir()) {
        stays.push(stay("no", "Decky and its plugins", "Not in Brackhorn yet"));
    }
    stays.extend(added_packages(std::fs::read(var.join("lib/hearth/unlock/record.json"))));
    let mut again: Vec<String> = homes().flat_map(|h| store_apps(&h, sys).1).collect();
    again.sort();
    again.dedup();
    if !again.is_empty() {
        let (n, one) = (again.len(), again.len() == 1);
        stays.push(stay("mid", if one { "1 app from the Store".into() } else { format!("{n} apps from the Store") }, format!("Get {} again: {}. {} settings are there.", if one { "it" } else { "them" }, again.join(", "), if one { "Its" } else { "Their" })));
    }
    let parts: Vec<&str> = ["Shared folders", "Backups", "Jellyfin", "AI models", "The home's DNS and game cache"].into_iter().filter(|p| b.server.has(p)).collect();
    let mut words = if server.is_empty() { Vec::new() } else { server_words(&parts, &apps, podman(sys)) };
    if server.is_empty() && b.server.has("AI models") {
        stays.push(stay("mid", "Your AI models", "They come along, but weren't tried on Brackhorn yet"));
    }
    let ups = std::fs::read(b.etc.join("hearth/home-server.json")).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).is_some_and(|v| v["power"]["ups"] == true);
    if ups && !has(sys, &["usr/sbin/upsd", "usr/bin/upsd", "bin/upsd"]) {
        words.push(json!({"id": "ups", "name": "Your UPS", "starts": false, "why": "Not in Brackhorn yet: only the one you have now turns off in time"}));
    }
    (stops, stays, words)
}

/// What the start-up partition and the two systems take of this much room (install.rs, `divide`).
fn systems(room: u64) -> u64 {
    match room {
        r if r >= 120 * GIB => 25 * GIB,
        r if r >= 64 * GIB => 17 * GIB,
        _ => SYSTEMS,
    }
}

/// Does what a home server keeps outside the home folders fit in this much room, beside Brackhorn's own?
fn fits(room: u64, server: u64) -> bool {
    room.saturating_sub(systems(room) + FILES / 2) >= server
}

/// The room Brackhorn is given: what it always gets, and what a home server keeps with a quarter more, to grow in.
fn wanted(server: u64) -> u64 {
    let more = ROOM + (server + server / 4).div_ceil(GIB) * GIB;
    more + systems(more + 16 * GIB) - SYSTEMS
}

/// How much of the file system's end is asked for. None: there isn't enough room.
pub fn how_much(free: u64, server: u64) -> Option<u64> {
    match free.checked_sub(LEFT)? {
        r if r >= wanted(server) => Some(wanted(server)),
        r if r >= LEAST => Some(r / GIB * GIB),
        _ => None,
    }
}

/// How far a move got, from what's on the drive.
fn how_far(o: &Old, top: &Path) -> &'static str {
    let parts = o.table.parts();
    match () {
        _ if parts.iter().any(|p| p.name == "HEARTH-DATA") => "beside",
        _ if parts.iter().any(|p| p.name.starts_with(UNFINISHED)) => "stopped",
        _ if top.join(OURS).join(BEFORE).exists() => "stopped",
        _ => "new",
    }
}

/// Bytes at the end of its partition that the file system doesn't use.
fn slack(o: &Old) -> u64 {
    (o.part.sectors() * o.table.sector).saturating_sub(o.sup.total)
}

/// The biggest stretch of the drive that no partition uses, with what an unfinished move left out of the way.
fn free_beside(o: &Old) -> u64 {
    let mut t = o.table.clone();
    for p in t.parts().iter().filter(|p| p.name.starts_with(UNFINISHED)) {
        t.remove(p.number);
    }
    t.free().first().map_or(0, |r| r.1 * t.sector)
}

fn look_at(o: &Old, all: bool) -> (Value, R<Brought>) {
    let mut v = json!({"model": install::model(&o.disk), "disk": format!("/dev/{}", o.disk), "id": install::id_of(&o.disk), "part": o.dev, "uuid": o.sup.uuid, "size": o.part.sectors() * o.table.sector});
    let (mut stops, mut stays): (Vec<String>, Vec<Value>) = Default::default();
    let mut brought = Err("not looked at".to_string());
    if o.sup.devices != 1 {
        stops.push("Hearth OS is spread over more than one drive there.".into());
    }
    if o.boot.is_none() {
        stops.push("The partition with Debian's kernels isn't on the same drive.".into());
    }
    if !Path::new("/sys/firmware/efi").is_dir() {
        stops.push("This PC started in legacy (BIOS) mode: Brackhorn needs UEFI.".into());
    } else if install::secure_boot() {
        stops.push("Secure Boot is on: Brackhorn can't start with it yet. It can be turned off in the PC's own settings (BIOS).".into());
    }
    match Open::top(&o.dev, false) {
        Err(e) => stops.push(format!("{}{}.", e[..1].to_uppercase(), &e[1..])),
        Ok(top) => {
            let at = top.0.as_path();
            v["state"] = how_far(o, at).into();
            if home::asleep(at) {
                stops.push("Hearth OS on it is asleep, with what's open kept on the drive. Start it, and turn it off (not sleep).".into());
            }
            match btrfs::faults(at) {
                Ok((0, 0)) => {}
                // (damaged once, and maybe long gone: the move reads all of the drive before it changes anything. The owner's laptop had 173 of those, and not one left)
                Ok((0, n)) => v["damagedOnce"] = n.into(),
                Ok((n, _)) => stops.push(format!("The drive has failed {n} times reading or writing so far. Back up what matters: a new drive comes first.")),
                Err(e) => stops.push(format!("The drive's mistakes can't be counted ({e}).")),
            }
            if all && stops.is_empty() {
                match btrfs::read_all(at) {
                    Ok(e) if e.is_empty() => v["readAll"] = true.into(),
                    Ok(e) => stops.push(format!("Some of what's on the drive is damaged ({}). Back up what matters: a new drive comes first.", e.iter().map(|x| format!("{}: {}", x.0, x.1)).collect::<Vec<_>>().join(", "))),
                    Err(e) => stops.push(format!("Not all of the drive can be read ({e}).")),
                }
            }
            let free = btrfs::free(at, o.sup.total).unwrap_or(0);
            let there = free_beside(o).max(slack(o));
            v["free"] = free.into();
            v["take"] = match (there >= LEAST, how_much(free, 0)) {
                (true, _) => 0u64.into(),
                (_, Some(n)) => n.into(),
                _ => {
                    stops.push(format!("There isn't enough room: {} GB more has to be free on it.", (LEAST + LEFT).saturating_sub(free).div_ceil(1_000_000_000)));
                    Value::Null
                }
            };
            let var = var_of(at);
            let elsewhere = Elsewhere { uuid: o.sup.uuid.clone(), folder: "home".into(), flatpak: var.join("lib/flatpak/repo").is_dir().then(|| FLATPAK.to_string()), server: None };
            let got = o.boot.as_deref().ok_or("no kernels".to_string()).and_then(Open::boot).and_then(|boot| running_version(&boot.0, at)).and_then(|dep| {
                if fedora(&std::fs::read_to_string(dep.join("usr/lib/os-release")).unwrap_or_default()) {
                    return Err("this Hearth OS is still the one on Fedora: start it once with the internet on, so it moves to Debian by itself, and look again".into());
                }
                let mut b = bring(&dep, &var, elsewhere)?;
                b.server = crate::server::read(at, &dep, &var)?;
                b.dev = o.dev.clone();
                b.etc = dep.join("etc");
                v["server"] = b.server.names().into_iter().map(|(n, bytes)| json!({"name": n, "bytes": bytes})).collect();
                // (what Brackhorn itself has under those numbers is said before anything is changed)
                let mut own = ["passwd", "group", "shadow"].map(|f| std::fs::read_to_string(brackhorns().join("etc").join(f)).unwrap_or_default());
                let [p, g, s] = &mut own;
                if let Err(e) = b.server.accounts(p, g, s) {
                    stops.push(format!("{e}."));
                }
                // (the owner's own PC: 46 GB of them and 492 GB free, and it was sent away because the room asked for was always the same)
                if let (Some(1..), Some(n)) = (v["take"].as_u64(), how_much(free, b.server.bytes())) {
                    v["take"] = n.into();
                }
                if !fits(v["take"].as_u64().unwrap_or(0).max(there), b.server.bytes()) {
                    stops.push(format!("The home server's own files ({} GB, outside your folders) don't fit in the room Brackhorn would get: {} GB more has to be free on it.", b.server.bytes().div_ceil(1_000_000_000), (wanted(b.server.bytes()) + LEFT).saturating_sub(free).div_ceil(1_000_000_000).max(1)));
                }
                let (st, sy, apps) = what_stays(at, &var, &b);
                let mut sy_more = Vec::new();
                v["serverApps"] = apps.into();
                if st.iter().any(|s| s.starts_with(IS_SERVER)) {
                    if let Some(h) = &mut b.home {
                        h.server = Some(SERVER.into());
                    }
                    let first = b.people[0].name.clone();
                    let mut programs = crate::finish::programs(&at.join("home").join(&first), b.server.has("Tailscale"));
                    let was = crate::finish::open_on_debian(&dep.join("etc"))?;
                    if was["timers"].as_array().is_some_and(|t| t.iter().any(|t| t == "hearth-server-dns.timer")) && !programs.contains(&"podman") {
                        programs.push("podman");
                    }
                    v["programs"] = json!(programs);
                    // (said before the yes that also is the yes for this: finish.rs)
                    v["serverStarts"] = "Your home server starts here too, with the same settings. Nothing is open to your network that isn't open now.".into();
                    b.finish = Some(crate::finish::note(&first, &programs, &crate::finish::containers(&at.join("home").join(&first)), was));
                    let homes: Vec<PathBuf> = b.people.iter().map(|p| at.join("home").join(&p.name)).collect();
                    let (kept, away) = server_data(&homes);
                    if let (false, Some(l)) = (kept.is_empty(), v["server"].as_array_mut()) {
                        let bytes: u64 = kept.iter().map(|(h, f)| crate::server::size(&h.join(f)).unwrap_or(0)).sum();
                        let why = format!("It takes hardly any room at first, and up to {} GB more as it changes. What's saved here isn't on Hearth OS on Debian if you go back", bytes.div_ceil(1_000_000_000));
                        l.push(json!({"name": "What the server apps keep, as a copy", "bytes": bytes, "why": why}));
                    }
                    stops.extend(away.iter().map(|(f, to)| format!("What the server apps keep ({f}) is on another drive ({to}), and two systems can't share a database.")));
                    sy_more.extend(homes.iter().filter_map(|h| backups_elsewhere(h)));
                }
                stops.extend(st);
                stays.extend(sy);
                stays.extend(sy_more);
                stays.extend(b.server.unplaced.iter().map(|d| stay("mid", format!("The place of a drive ({d})"), "It's written down by the drive's order, not its own number, and that can change")));
                for p in &b.people {
                    if !at.join("home").join(&p.name).is_dir() {
                        return Err(format!("{}'s folder isn't there", p.name));
                    }
                }
                Ok(b)
            });
            match &got {
                Ok(b) => {
                    v["people"] = b.people.iter().map(|p| json!({"name": p.name, "full": p.full, "admin": p.admin})).collect();
                    let homes = || b.people.iter().map(|p| at.join("home").join(&p.name));
                    let decky = if has(brackhorns(), &[DECKY]) { homes().map(|h| plugins(&h)).sum() } else { 0 };
                    let apps: usize = homes().map(|h| store_apps(&h, brackhorns()).0).sum();
                    v["comes"] = json!({"deckyPlugins": decky, "storeApps": apps, "name": b.host, "timezone": b.timezone, "networks": b.wifi, "bluetooth": b.bluetooth, "printers": b.printers, "flathubApps": b.held.len(), "browser": homes().any(|h| h.join(".local/share/nimbus/hearth-browser").is_dir()), "flathub": b.home.as_ref().is_some_and(|h| h.flatpak.is_some()), "files": true});
                }
                Err(e) => stops.push(format!("{}{}.", e[..1].to_uppercase(), &e[1..])),
            }
            brought = got;
        }
    }
    v["stops"] = stops.into();
    v["stays"] = stays.into();
    (v, brought)
}

/// Every Hearth OS on Debian on this PC, and what a move of it would be. `all`: also reads the whole drive (minutes).
pub fn look(all: bool) -> Value {
    json!({"needs": LEAST, "systems": olds().iter().filter(|o| !cleared(o)).map(|o| look_at(o, all).0).collect::<Vec<_>>()})
}

// ------------------------------------------------------------------ the move

/// The one that's meant: by its drive's id and its file system's number, as `look` said them.
fn the_one(v: &Value) -> R<Old> {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let o = olds().into_iter().find(|o| format!("/dev/{}", o.disk) == s("disk") && o.sup.uuid == s("uuid"));
    o.filter(|o| !s("id").is_empty() && install::id_of(&o.disk) == s("id")).ok_or("that Hearth OS isn't there any more (was a drive plugged in or taken out?). Nothing was changed: look again".into())
}

fn whole_disk(o: &Old) -> R<File> {
    File::options().read(true).write(true).open(format!("/dev/{}", o.disk)).map_err(|e| format!("the drive can't be written to ({e})"))
}

/// Marks a folder's change as done on the drive.
fn done(dir: &Path) -> R<()> {
    btrfs::sync(&File::open(dir).map_err(e2s)?).map_err(e2s)
}

/// The apps (from Flathub, or another place) installed for everybody in an installation.
fn installed_apps(installation: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(installation.join("app")).into_iter().flatten().flatten().filter(|e| e.path().join("current").symlink_metadata().is_ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// A command's end, or an error when it takes longer than `most`: nothing here may wait for ever for a program that doesn't answer.
/// (For programs that say little and leave nothing running.)
fn within(c: &mut std::process::Command, most: std::time::Duration) -> R<std::process::Output> {
    use std::process::Stdio;
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("it doesn't start ({e})"))?;
    let end = std::time::Instant::now() + most;
    while child.try_wait().map_err(e2s)?.is_none() {
        if std::time::Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("it didn't answer in {} seconds", most.as_secs()));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    child.wait_with_output().map_err(e2s)
}

/// Apps that came along stay in the version Debian has while both systems use their data: an older app may not be able to read what a newer one
/// wrote. Flatpak's own way for it (a mask): `flatpak update` and the Store leave them alone, on this system only. `on` false: they
/// update again. Nothing of it needs the internet.
fn hold(installation: &Path, apps: &[String], on: bool) -> R<()> {
    let run = |args: &[&str]| within(std::process::Command::new("flatpak").args(args).env("FLATPAK_SYSTEM_DIR", installation).env("LC_ALL", "C"), std::time::Duration::from_secs(30)).map_err(|e| format!("flatpak: {e}"));
    let have = run(&["mask", "--system"])?;
    if !have.status.success() {
        return Err(format!("flatpak: {}", String::from_utf8_lossy(&have.stderr).trim()));
    }
    let have = String::from_utf8_lossy(&have.stdout).into_owned();
    let held = |a: &str| have.lines().any(|l| l.trim().trim_start_matches("app/").trim_end_matches("/*") == a || l.contains(a));
    for a in apps.iter().filter(|a| held(a) != on) {
        let o = if on { run(&["mask", "--system", a])? } else { run(&["mask", "--system", "--remove", a])? };
        if !o.status.success() {
            return Err(format!("{a}: {}", String::from_utf8_lossy(&o.stderr).trim()));
        }
    }
    Ok(())
}

/// Which apps are held in Brackhorn (kept on its data partition, so "keep" lets go of exactly these).
const HELD: &str = "/data/system/apps-held.json";

fn held() -> Vec<String> {
    std::fs::read(HELD).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()).unwrap_or_default()
}

/// Those of them that really are held now, as Flatpak's own settings say it.
fn really_held(installation: &Path, apps: Vec<String>) -> Vec<String> {
    let set = std::fs::read_to_string(installation.join("repo/config")).unwrap_or_default();
    let masked: Vec<&str> = set.lines().filter_map(|l| l.trim().strip_prefix("xa.masked")).flat_map(|l| l.split(['=', ';', '/', ' '])).collect();
    apps.into_iter().filter(|a| masked.contains(&a.as_str())).collect()
}

/// What only has to be there: the picture of the home folders, how the drive was, and Brackhorn's copy of the apps from Flathub.
/// The answer: what the person should know that didn't stop it. `server`: the people whose server apps' data gets a copy.
fn put_aside(o: &Old, top: &Path, flatpak: bool, server: &[String]) -> R<Option<String>> {
    let ours = top.join(OURS);
    std::fs::create_dir_all(&ours).map_err(e2s)?;
    let note = ours.join(BEFORE);
    if !note.exists() {
        let had: Vec<String> = o.table.parts().into_iter().filter(|p| !p.name.starts_with(UNFINISHED)).map(|p| p.id).collect();
        let text = json!({"part": o.part.id, "first": o.part.first, "last": o.part.last, "had": had}).to_string() + "\n";
        crate::etc::replace(&note, &text, 0o600).map_err(e2s)?;
        done(&ours)?;
    }
    let was = ours.join(HOME_BEFORE);
    if !was.exists() {
        stage("snapshot", 2.0, "Keeping your files as they are now");
        btrfs::snapshot(&top.join("home"), &was).map_err(|e| format!("a picture of the home folders can't be made ({e})"))?;
    }
    let (apps, mut note) = (top.join(FLATPAK), None);
    if !server.is_empty() && !top.join(SERVER).exists() {
        stage("server", 3.0, "A copy of what the server apps keep");
        let half = top.join(format!("{SERVER}.half"));
        if half.exists() {
            btrfs::destroy(&half).map_err(e2s)?;
        }
        btrfs::create(&half).map_err(e2s)?;
        let homes: Vec<PathBuf> = server.iter().map(|n| top.join("home").join(n)).collect();
        for (h, f) in server_data(&homes).0 {
            // (the folders above it as they are there: whose, and who may look in)
            let person = half.join(h.file_name().unwrap_or_default());
            let (mut from, mut to) = (h.clone(), person);
            btrfs::folder_like(&from, &to).map_err(e2s)?;
            let mut parts: Vec<&str> = f.split('/').collect();
            let last = parts.pop().unwrap_or(f);
            for part in parts {
                from.push(part);
                to.push(part);
                btrfs::folder_like(&from, &to).map_err(e2s)?;
            }
            btrfs::copy_tree(&from.join(last), &to.join(last)).map_err(|e| format!("what the server apps keep can't be copied ({e}). Nothing of yours was changed"))?;
        }
        done(&half)?;
        std::fs::rename(&half, top.join(SERVER)).map_err(e2s)?;
    }
    if flatpak && !apps.exists() {
        stage("apps", 4.0, "Bringing your apps from Flathub");
        // Under another name until all of it is there: a power cut leaves half of one.
        let half = top.join(format!("{FLATPAK}.half"));
        if half.exists() {
            btrfs::destroy(&half).map_err(e2s)?;
        }
        btrfs::create(&half).map_err(e2s)?;
        btrfs::copy_tree(&var_of(top).join("lib/flatpak"), &half).map_err(|e| format!("the apps from Flathub can't be brought along ({e})"))?;
        if let Err(e) = hold(&half, &installed_apps(&half), true) {
            note = Some(format!("Your apps from Flathub came along, but they aren't held in the version they have ({e}). Don't update them until you've chosen which Hearth to keep"));
        }
        done(&half)?;
        std::fs::rename(&half, &apps).map_err(e2s)?;
    }
    done(top)?;
    Ok(note)
}

/// Makes room at the end of Debian's partition. The file system gets smaller first, then its partition.
fn make_room(o: &Old, top: Open, server: u64) -> R<()> {
    let (ss, mut total) = (o.table.sector, o.sup.total);
    if free_beside(o) >= LEAST {
        return Ok(());
    }
    if slack(o) < LEAST {
        let free = btrfs::free(&top.0, o.sup.total).unwrap_or(0);
        let mut take = how_much(free, server).ok_or("there isn't enough room on the drive")?;
        stage("room", 8.0, "Making room beside Hearth OS on Debian");
        loop {
            let to = (total - take) / MIB * MIB;
            match btrfs::resize(&top.0, Some(to)) {
                Ok(()) => {
                    total = to;
                    break;
                }
                // What's at the end doesn't fit in front of it: with less asked for, it may.
                Err(e) if e.raw_os_error() == Some(libc::ENOSPC) && take > LEAST && fits(LEAST.max(take - 4 * GIB), server) => take = LEAST.max(take - 4 * GIB),
                Err(e) if e.raw_os_error() == Some(libc::ENOSPC) => return Err("what's on the drive can't be moved together enough to make room. Nothing of yours was changed; with more free space on it, it works".into()),
                Err(e) => return Err(format!("room can't be made on the drive ({e}). Nothing of yours was changed")),
            }
        }
    }
    drop(top);
    if opened(&o.dev).is_some() {
        return Err("Hearth OS' drive is still in use".into());
    }
    let sup = btrfs::superblock(&o.dev).ok_or("the drive can't be read again")?;
    if sup.total != total {
        return Err(format!("the file system says it's {} bytes big, not {total}: its partition stays as it is", sup.total));
    }
    let f = whole_disk(o)?;
    let mut g = Gpt::read(&f).map_err(e2s)?;
    let p = g.ends_at(o.part.number, o.part.first + total.div_ceil(MIB) * MIB / ss - 1).map_err(e2s)?;
    g.write(&f, false).map_err(|e| format!("the drive's partitions can't be written: {e}"))?;
    gpt::tell_kernel(&f, gpt::Tell::Resize, ss, &p).map_err(|e| format!("the drive's partitions can't be used yet ({e}): restart and try again"))
}

/// The whole move, from the USB stick. `v`: "disk", "id" and "uuid" as `look` said them.
pub fn run(v: &Value) -> R<Value> {
    if !Path::new("/sys/firmware/efi").is_dir() {
        return Err("this PC started in legacy (BIOS) mode: pick the USB stick's UEFI entry in the PC's boot menu".into());
    }
    let o = the_one(v)?;
    if slots::our_disk().is_none_or(|d| d == o.disk) {
        return Err("a move is started from the Hearth USB stick".into());
    }
    let src = install::source()?;
    let _ = std::fs::write(install::BUSY, &o.disk);
    let r = keep::Unlocked::new(&o.disk).map_err(|e| format!("that drive can't be unlocked ({e}). Nothing was changed")).and_then(|_open| {
        let r = go(&o, v, &src);
        install::close_all();
        unsafe { libc::sync() };
        r
    });
    let _ = std::fs::remove_file(install::BUSY);
    r
}

fn go(o: &Old, v: &Value, src: &install::Source) -> R<Value> {
    // hearth-drives looks every second: give it the time to notice it's to leave this drive alone
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let disk = format!("/dev/{}", o.disk);
    install::release(&disk)?;
    let (mut seen, mut brought) = look_at(o, false);
    if seen["state"] == "beside" {
        return once_more(o);
    }
    if seen["damagedOnce"].is_u64() && seen["stops"].as_array().is_none_or(|s| s.is_empty()) {
        stage("read", 1.0, "Something on this drive was damaged once: reading all of it first. This can take a while");
        (seen, brought) = look_at(o, true);
    }
    let anyway = said_anyway(v);
    if let Some(s) = seen["stops"].as_array().and_then(|s| s.iter().find(|s| !(anyway && s.as_str().is_some_and(|s| s.starts_with(IS_SERVER))))) {
        return Err(s.as_str().unwrap_or_default().trim_end_matches('.').to_string());
    }
    let b = brought?;
    // The installer's own checks, with what Debian says instead of a person's answers.
    let first = &b.people[0];
    let plan = json!({"mode": "beside", "disk": disk, "id": v["id"], "user": {"name": first.name, "full": first.full, "nopassword": true}, "hostname": b.host, "timezone": b.timezone, "kargs": v["kargs"]});
    let mut p = install::check_plan(&plan)?;
    if !Path::new("/usr/share/zoneinfo").join(&p.timezone).is_file() {
        return Err(format!("Brackhorn doesn't know the time zone {}. Nothing was changed", p.timezone));
    }
    install::divide(LEAST, src.size, FILES)?;
    let note = {
        let _held = install::hold(&disk);
        let top = Open::top(&o.dev, true)?;
        let note = put_aside(o, &top.0, b.home.as_ref().is_some_and(|h| h.flatpak.is_some()), &if b.home.as_ref().is_some_and(|h| h.server.is_some()) { b.people.iter().map(|p| p.name.clone()).collect() } else { Vec::new() })?;
        make_room(o, top, b.server.bytes())?;
        note
    };
    p.from = Some(b);
    let mut done = install::put_on(&p, src)?;
    old_goes_on(o);
    if let Some(n) = note {
        println!("log: {n}");
        done["note"] = n.into();
    }
    Ok(done)
}

/// It's all there already (the power went at the very end, or the person wants to try it again): the next start is Brackhorn's.
fn once_more(o: &Old) -> R<Value> {
    let esp = o.table.parts().into_iter().find(|p| p.name == "HEARTH-ESP").ok_or("Brackhorn's start-up partition can't be found")?;
    let id = gpt::guid(&esp.id).ok_or("its number can't be read")?;
    let entry = match install::entries_on(&id).first() {
        None => install::boot_entry(&esp, &id, o.table.sector, true),
        Some(n) => install::firmware_open().and_then(|()| install::firmware_set("BootNext", &n.to_le_bytes())),
    };
    if let Err(e) = &entry {
        println!("log: the PC's start-up list wasn't changed: {e}");
    }
    old_goes_on(o);
    Ok(json!({"disk": format!("/dev/{}", o.disk), "again": true, "entry": entry.is_ok()}))
}

// ------------------------------------------------------------------ which one starts

/// What a line of the PC's start-up list starts.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Starts {
    /// A program on a partition, as an installed system's line does.
    Program,
    /// A USB stick or drive, by a line the firmware made up.
    Usb,
    /// Something of the firmware's own that isn't started by itself (its settings).
    Own,
    /// Anything else the firmware made up: a whole drive, the network, a shell.
    Other,
}

fn starts(option: &[u8]) -> Starts {
    // (LOAD_OPTION_CATEGORY_APP: in the list, never started by its order)
    if option.get(..4).is_some_and(|a| u32::from_le_bytes([a[0], a[1], a[2], a[3]]) & 0x1f00 == 0x100) {
        return Starts::Own;
    }
    let mut at = 6;
    while option.get(at..at + 2).is_some_and(|c| c != [0, 0]) {
        at += 2;
    }
    at += 2;
    let (mut part, mut file, mut usb) = (false, false, false);
    while let Some(h) = option.get(at..at + 4) {
        let len = usize::from(u16::from_le_bytes([h[2], h[3]]));
        if len < 4 || h[0] == 0x7f {
            break;
        }
        part |= h[0] == 4 && h[1] == 1;
        file |= h[0] == 4 && h[1] == 4;
        // (by its plug, by its kind, by its number)
        usb |= h[0] == 3 && [5, 15, 16].contains(&h[1]);
        at += len;
    }
    match (part && file, usb) {
        (true, _) => Starts::Program,
        (_, true) => Starts::Usb,
        _ => Starts::Other,
    }
}

/// Where the line of the Hearth from before goes when the list has none for it: behind the installed systems and the USB sticks that go before it now, and before
/// everything else the firmware made up by itself. `n` is its number, `ours` Brackhorn's, `before` says what stays in front of it. `kept`: the person said "keep
/// using this one", so it goes right behind Brackhorn.
fn with_the_old(order: &[u16], n: u16, ours: &[u16], kept: bool, before: impl Fn(u16) -> bool) -> Vec<u16> {
    let mut v: Vec<u16> = order.iter().copied().filter(|x| *x != n).collect();
    let at = match v.iter().position(|x| ours.contains(x)).filter(|_| kept) {
        Some(at) => at + 1,
        None => v.iter().position(|x| ours.contains(x) || !before(*x)).unwrap_or(v.len()),
    };
    v.insert(at, n);
    v
}

/// The Hearth from before has a line of its own in the PC's list, that's in its order. Debian's installer makes one; but some firmware forgets those (a battery, an
/// update of its own) and starts a drive by a line it made up, which it may throw away and put behind the network's at any time. Then Brackhorn's own
/// line would be the only one that counts. So before Brackhorn can be started even once, the other one's is made sure of. A line that's there is never touched.
/// true: something had to be done.
fn make_sure_of(o: &Old) -> R<bool> {
    let esp = o.table.parts().into_iter().find(|p| p.kind == gpt::ESP && !p.name.starts_with("HEARTH-")).ok_or("the start-up partition of Hearth OS on Debian can't be found")?;
    let id = gpt::guid(&esp.id).ok_or("its number can't be read")?;
    let ours: Vec<u16> = o.table.parts().iter().filter(|p| p.kind == gpt::ESP && p.name.starts_with("HEARTH-")).filter_map(|p| gpt::guid(&p.id)).flat_map(|i| install::entries_on(&i)).collect();
    let option = |n: u16| install::firmware_get(&format!("Boot{n:04X}")).unwrap_or_default();
    // (the setup's own line, when it's there, is on that partition too and starts only once)
    let (theirs, order) = (install::entries_on(&id).into_iter().filter(|n| !memory::is_setup(&option(*n))).collect::<Vec<_>>(), install::boot_order());
    // (a line can be switched off: the first bit)
    if theirs.iter().any(|n| order.contains(n) && option(*n).first().is_some_and(|b| b & 1 == 1)) {
        return Ok(false);
    }
    install::firmware_open()?;
    let n = match theirs.iter().find(|n| option(**n).first().is_some_and(|b| b & 1 == 1)) {
        Some(n) => *n,
        None => {
            let at = "/run/hearth/look-esp";
            std::fs::create_dir_all(at).map_err(e2s)?;
            mount(&gpt::part_dev(&format!("/dev/{}", o.disk), esp.number), at, "vfat", libc::MS_RDONLY, "").map_err(|e| format!("its start-up partition doesn't open ({e})"))?;
            let file = ["EFI/debian/shimx64.efi", "EFI/BOOT/BOOTX64.EFI"].into_iter().find(|f| Path::new(at).join(f).is_file());
            let c = std::ffi::CString::new(at).map_err(e2s)?;
            unsafe { libc::umount2(c.as_ptr(), 0) };
            install::add_option("Hearth OS (Debian)", &esp, &id, &format!("\\{}", file.ok_or("nothing to start is on its start-up partition")?.replace('/', "\\")))?
        }
    };
    // (the stick this was started from, whatever the firmware calls it)
    let stick = keep::from_stick().then(|| install::firmware_get("BootCurrent")).flatten().and_then(|b| install::numbers(&b).first().copied());
    install::set_boot_order(&with_the_old(&order, n, &ours, Path::new(KEPT).exists(), |x| stick == Some(x) || starts(&option(x)) != Starts::Other))?;
    Ok(true)
}

/// There while the person has said "keep using this one". What the PC's list says can be the firmware's doing.
const KEPT: &str = "/data/system/move-kept";

/// At each start of Brackhorn (services/move-list.service): a firmware that forgot the line of the Hearth from before, and has this one's, would never start
/// that one again by itself. It's put in again; with everything there, nothing is touched.
pub fn sure() -> R<()> {
    if keep::from_stick() || !matches!(home::read(Path::new(home::FILE)), Ok(Some(_)) | Err(_)) {
        return Ok(());
    }
    let olds = olds();
    if let Some(o) = olds.iter().find(|o| slots::our_disk().is_some_and(|d| d == o.disk) || olds.len() == 1).filter(|o| !cleared(o)) {
        old_goes_on(o);
    }
    Ok(())
}

fn old_goes_on(o: &Old) {
    match make_sure_of(o) {
        Ok(false) => {}
        Ok(true) => println!("log: the PC's start-up list had no line of its own for Hearth OS on Debian: it has one now, so that one goes on starting"),
        Err(e) => println!("log: the line of Hearth OS on Debian in the PC's start-up list couldn't be made sure of: {e}"),
    }
}

/// The number (GUID) of Brackhorn's start-up partition.
fn our_esp() -> R<[u8; 16]> {
    let disk = slots::our_disk().ok_or("Brackhorn didn't start from a drive")?;
    let g = File::open(format!("/dev/{disk}")).and_then(|f| Gpt::read(&f)).map_err(e2s)?;
    let p = g.parts().into_iter().find(|p| p.name == "HEARTH-ESP").ok_or("Brackhorn's start-up partition can't be found")?;
    gpt::guid(&p.id).ok_or("its number can't be read".into())
}

/// The order with ours first, or last.
pub fn ordered(order: &[u16], ours: &[u16], first: bool) -> Vec<u16> {
    let rest = order.iter().copied().filter(|n| !ours.contains(n));
    if first { ours.iter().copied().chain(rest).collect() } else { rest.chain(ours.iter().copied()).collect() }
}

/// The PC's own start-up list in words, for a log: what started now, what starts next and once, the order, and each line (* = switched on).
pub fn list() -> String {
    let num = |n: &str| install::firmware_get(n).map_or("-".into(), |b| install::numbers(&b).iter().map(|n| format!("{n:04X}")).collect::<Vec<_>>().join(","));
    let current = num("BootCurrent");
    let mut v = vec![format!("current {current} next {} order {}", num("BootNext"), num("BootOrder"))];
    for n in install::entries() {
        let b = install::firmware_get(&format!("Boot{n:04X}")).unwrap_or_default();
        let units: Vec<u16> = b.get(6..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        v.push(format!("{n:04X}{} {}{}", if b.first().is_some_and(|b| b & 1 == 1) { "*" } else { "" }, String::from_utf16_lossy(&units), if starts(&b) == Starts::Program { " (a program)" } else { "" }));
    }
    v.join(" | ")
}

/// Is this a Hearth beside another one, and which of the two starts first? As the PC's own list says it now.
pub fn status() -> Value {
    let both = matches!(home::read(Path::new(home::FILE)), Ok(Some(_)) | Err(_));
    let first = our_esp().ok().map(|id| install::entries_on(&id)).and_then(|ours| install::boot_order().first().map(|n| ours.contains(n)));
    let gone = both && !keep::from_stick() && ours_was().is_some_and(|o| cleared(&o));
    let mut v = json!({"beside": both && !gone && !keep::from_stick(), "first": first, "homes": !Path::new(home::MISSING).exists(), "heldApps": if first == Some(true) { Vec::new() } else { really_held(Path::new("/var/lib/flatpak"), held()) }});
    if gone {
        v["cleared"] = true.into();
    }
    v
}

/// `first`: Brackhorn starts from now on. Otherwise the one from before does again.
/// Going back says what happens to what was done here: how many files both use were changed (`hearth-move changed` names them, `restore`
/// puts one back as it was), and what stays in Brackhorn only.
pub fn put_first(first: bool) -> R<Value> {
    if keep::from_stick() {
        return Err("this is for the Hearth on the PC, not the USB stick".into());
    }
    if home::read(Path::new(home::FILE)).is_ok_and(|h| h.is_none()) {
        return Err("there's no other Hearth beside this one".into());
    }
    if first && Path::new(home::MISSING).exists() {
        return Err("your files can't be opened from Brackhorn right now, so the one from before stays first".into());
    }
    install::firmware_open()?;
    // (some firmware forgets the lines of its list: the two are put in again)
    let mine = our_esp()?;
    let olds = olds();
    let old = olds.iter().find(|o| slots::our_disk().is_some_and(|d| d == o.disk) || olds.len() == 1);
    let gone = old.is_some_and(cleared);
    if gone && !first {
        return Err("Hearth OS was taken off this PC: there's nothing to go back to".into());
    }
    if let Some(o) = old.filter(|_| !gone) {
        old_goes_on(o);
    }
    if install::entries_on(&mine).is_empty() {
        if let Some((o, esp)) = old.and_then(|o| Some((o, o.table.parts().into_iter().find(|p| gpt::guid(&p.id) == Some(mine))?))) {
            let n = install::add_option("Brackhorn", &esp, &mine, "\\EFI\\Hearth\\hearth-boot.efi")?;
            install::set_boot_order(&install::boot_order().into_iter().filter(|x| *x != n).chain([n]).collect::<Vec<_>>())?;
            println!("log: Brackhorn is in the PC's start-up list again (it was on {})", o.disk);
        }
    }
    let ours = install::entries_on(&mine);
    if ours.is_empty() {
        return Err("Brackhorn isn't in the PC's own start-up list. Pick what starts first in the PC's own settings (BIOS)".into());
    }
    let order = install::boot_order();
    let want = ordered(&order, &ours, first);
    if !first && want.first().is_none_or(|n| ours.contains(n)) {
        return Err("the Hearth from before isn't in the PC's own start-up list. Pick it in the PC's own start menu".into());
    }
    // (going back: held again before Debian is the one that starts; keeping: they're let go once this one is)
    let apps = held();
    let there = Path::new("/var/lib/flatpak/repo").is_dir() && !apps.is_empty();
    if there && !first {
        // (never in the way of going back)
        if let Err(e) = hold(Path::new("/var/lib/flatpak"), &apps, true) {
            println!("log: the apps from Flathub aren't held in their version: {e}");
        }
    }
    if want != order {
        install::set_boot_order(&want)?;
    }
    if there && first {
        if let Err(e) = hold(Path::new("/var/lib/flatpak"), &apps, false) {
            println!("log: the apps from Flathub still wait with their updates: {e}");
        }
    }
    if first {
        // (without it a firmware that forgets lines gets the other Hearth first again: the careful way round)
        if let Err(e) = crate::etc::replace(Path::new(KEPT), "", 0o644) {
            println!("log: that it was kept isn't written down: {e}");
        }
    } else {
        let _ = std::fs::remove_file(KEPT);
    }
    let said = || {
        if first {
            return json!({"first": true});
        }
        let n = changed().ok().and_then(|v| v["changed"].as_array().map(Vec::len));
        let mut stays = vec!["the browser's own: pages, bookmarks and passwords from here", "apps got from the Store or Flathub here", "the system's settings made here (networks, printers, accounts)"];
        if matches!(home::read(Path::new(home::FILE)), Ok(Some(e)) if e.server.is_some()) {
            stays.push("what the server apps saved here: vaults, photos, worlds and the like");
        }
        json!({"first": false, "changed": n, "staysHere": stays})
    };
    if install::boot_order() == want { Ok(said()) } else { Err("the PC didn't keep the new order. Pick what starts first in the PC's own settings (BIOS)".into()) }
}

// ------------------------------------------------------------------ what changed in people's folders since

/// Compares two folders: every file that's in only one of them, or not the same size, time or owner. "+" new, "-" gone, "*" changed.
/// What can be made again (caches) is left out.
fn differences(was: &Path, now: &Path, rel: &str, out: &mut Vec<String>) {
    use std::os::unix::fs::MetadataExt;
    let names = |d: &Path| -> std::collections::BTreeSet<std::ffi::OsString> { std::fs::read_dir(d.join(rel)).into_iter().flatten().flatten().map(|e| e.file_name()).collect() };
    for n in names(was).union(&names(now)) {
        let r = if rel.is_empty() { n.to_string_lossy().into_owned() } else { format!("{rel}/{}", n.to_string_lossy()) };
        // (each person's folder first: sam/.cache)
        if r.split_once('/').is_some_and(|x| crate::recovery::only_a_cache(x.1)) {
            continue;
        }
        let m = |d: &Path| std::fs::symlink_metadata(d.join(&r)).ok();
        match (m(was), m(now)) {
            (Some(a), Some(b)) if a.is_dir() && b.is_dir() => differences(was, now, &r, out),
            (Some(a), Some(b)) if a.file_type() == b.file_type() && (a.len(), a.mtime(), a.mtime_nsec(), a.uid(), a.gid(), a.mode()) == (b.len(), b.mtime(), b.mtime_nsec(), b.uid(), b.gid(), b.mode()) => {}
            (Some(_), Some(_)) => out.push(format!("*{r}")),
            (None, Some(b)) => {
                out.push(format!("+{r}"));
                if b.is_dir() {
                    differences(was, now, &r, out);
                }
            }
            (Some(_), None) => out.push(format!("-{r}")),
            (None, None) => {}
        }
    }
}

/// Every file in people's folders that isn't what it was before the move (the snapshot of then is still there). Changes nothing.
pub fn changed() -> R<Value> {
    let o = olds().into_iter().find(|o| Open::top(&o.dev, false).is_ok_and(|t| t.0.join(OURS).join(HOME_BEFORE).is_dir())).ok_or("nothing was moved on this PC, or how the folders were then isn't kept any more")?;
    let top = Open::top(&o.dev, false)?;
    let mut out = Vec::new();
    differences(&top.0.join(OURS).join(HOME_BEFORE), &top.0.join("home"), "", &mut out);
    Ok(json!({"changed": out}))
}

/// A file or folder of somebody's as it was before the move ("sam/.config/x"), back in its place. What's there now isn't lost: it stays
/// beside it, with a name that says where it's from.
pub fn restore(rel: &str) -> R<Value> {
    let plain = !rel.is_empty() && rel.contains('/') && rel.split('/').all(|p| !p.is_empty() && p != "." && p != "..");
    if !plain {
        return Err("which file? As \"sam/.config/x\"".into());
    }
    if keep::from_stick() {
        return Err("this is for the PC's own systems, not the USB stick".into());
    }
    let o = olds().into_iter().find(|o| Open::top(&o.dev, false).is_ok_and(|t| t.0.join(OURS).join(HOME_BEFORE).is_dir())).ok_or("nothing was moved on this PC, or how the folders were then isn't kept any more")?;
    let top = Open::top(&o.dev, true)?;
    put_back(&top.0.join(OURS).join(HOME_BEFORE), &top.0.join("home"), rel)
}

fn put_back(was: &Path, now: &Path, rel: &str) -> R<Value> {
    // Never through a link somebody made: root would write where it leads.
    let mut at = now.to_path_buf();
    for p in Path::new(rel).parent().into_iter().flat_map(|p| p.components()) {
        at.push(p);
        if !std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_dir()) {
            return Err(format!("{} isn't a folder there", at.strip_prefix(now).unwrap_or(&at).display()));
        }
    }
    let (from, to) = (was.join(rel), now.join(rel));
    if from.symlink_metadata().is_err() {
        return Err("that wasn't there before the move".into());
    }
    let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let new = to.with_file_name(format!(".{name}.being-put-back"));
    let gone = |p: &Path| if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    if new.symlink_metadata().is_ok() {
        gone(&new).map_err(e2s)?;
    }
    btrfs::copy_tree(&from, &new).map_err(|e| format!("it can't be put back ({e}). Nothing was changed"))?;
    let mut kept = Value::Null;
    if to.symlink_metadata().is_ok() {
        let aside = (1..).map(|n| to.with_file_name(format!("{name}.from-the-new-hearth{}", if n == 1 { String::new() } else { format!("-{n}") }))).find(|p| p.symlink_metadata().is_err()).unwrap_or(to.clone());
        std::fs::rename(&to, &aside).map_err(e2s)?;
        kept = aside.strip_prefix(now).unwrap_or(&aside).display().to_string().into();
    }
    std::fs::rename(&new, &to).map_err(e2s)?;
    done(now)?;
    Ok(json!({"back": rel, "kept": kept}))
}

// ------------------------------------------------------------------ and all of it back

/// Takes out what a move put on the drive, from wherever it got to, and gives Debian its room back. Home folders aren't touched:
/// what was made or changed in them since then stays.
pub fn undo(v: &Value) -> R<Value> {
    let o = the_one(v)?;
    if slots::our_disk().as_deref() == Some(o.disk.as_str()) {
        return Err("Brackhorn can't take itself out while it's running: start the one from before, or the USB stick".into());
    }
    let _ = std::fs::write(install::BUSY, &o.disk);
    let r = keep::Unlocked::new(&o.disk).map_err(|e| format!("that drive can't be unlocked ({e}). Nothing was changed")).and_then(|_open| {
        let r = take_back(&o);
        unsafe { libc::sync() };
        r
    });
    let _ = std::fs::remove_file(install::BUSY);
    r
}

fn take_back(o: &Old) -> R<Value> {
    let disk = format!("/dev/{}", o.disk);
    // (on Debian its own partition is open, of course)
    let own = opened(&o.dev).is_some() && slots::our_disk().is_none();
    if !own {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        install::release(&disk)?;
    }
    let top = Open::top(&o.dev, true)?;
    if home::asleep(&top.0) && !own {
        return Err("Hearth OS on it is asleep. Start it, and turn it off (not sleep)".into());
    }
    let ours = top.0.join(OURS);
    if ours.join(CLEARED).exists() {
        return Err("Hearth OS was taken off this PC for good, and people's folders are used by Brackhorn: without it nothing would start. Nothing was changed".into());
    }
    let was: Value = std::fs::read(ours.join(BEFORE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("nothing was moved on this drive, or the note of how it was is damaged. Nothing was changed")?;
    let had: Vec<&str> = was["had"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let last = was["last"].as_u64().filter(|_| was["part"] == o.part.id.as_str() && was["first"] == o.part.first).ok_or("the note of how the drive was is about another partition. Nothing was changed")?;
    let _held = if own { None } else { install::hold(&disk) };
    let f = whole_disk(o)?;
    let mut g = Gpt::read(&f).map_err(e2s)?;
    let out: Vec<Part> = g.parts().into_iter().filter(|p| p.name.starts_with("HEARTH-") && !had.contains(&p.id.as_str())).collect();
    if let Some(p) = out.iter().find(|p| opened(&gpt::part_dev(&disk, p.number)).is_some()) {
        return Err(format!("{} is in use: close what's open from it and try again. Nothing was changed", p.name));
    }
    stage("undo", 10.0, "Taking Brackhorn out");
    // The PC's own list first: nothing may be started from partitions that are about to go.
    let list = install::firmware_open().and_then(|()| {
        let gone: Vec<u16> = out.iter().filter(|p| p.kind == gpt::ESP).filter_map(|p| gpt::guid(&p.id)).flat_map(|id| install::entries_on(&id)).collect();
        if gone.is_empty() {
            return Ok(());
        }
        let order: Vec<u16> = install::boot_order().into_iter().filter(|n| !gone.contains(n)).collect();
        install::set_boot_order(&order)?;
        if install::firmware_get("BootNext").is_some_and(|b| install::numbers(&b).iter().any(|n| gone.contains(n))) {
            install::firmware_forget("BootNext");
        }
        gone.iter().for_each(|n| install::firmware_forget(&format!("Boot{n:04X}")));
        Ok(())
    });
    if let Err(e) = &list {
        println!("log: the PC's start-up list wasn't changed: {e}");
    }
    for p in &out {
        g.remove(p.number);
    }
    let p = g.ends_at(o.part.number, last.max(o.part.last)).map_err(|e| format!("Debian's partition can't have its room back ({e}). Nothing was changed"))?;
    // (also when only one of the table's two copies was written before the power went)
    if !out.is_empty() || p.last != o.part.last || !g.both_same(&f) {
        g.write(&f, false).map_err(|e| format!("the drive's partitions can't be written: {e}"))?;
        for q in &out {
            let _ = gpt::tell_kernel(&f, gpt::Tell::Remove, g.sector, q);
        }
        gpt::tell_kernel(&f, gpt::Tell::Resize, g.sector, &p).map_err(|e| format!("Debian has its partition back, but not its room yet ({e}): restart, and undo once more"))?;
    }
    stage("undo", 60.0, "Giving Hearth OS on Debian its room back");
    btrfs::resize(&top.0, None).map_err(|e| format!("Debian's file system can't have its room back yet ({e}): undo once more"))?;
    for s in [top.0.join(FLATPAK), top.0.join(format!("{FLATPAK}.half")), top.0.join(SERVER), top.0.join(format!("{SERVER}.half")), ours.join(HOME_BEFORE)] {
        if btrfs::is_subvolume(&s) {
            btrfs::destroy(&s).map_err(|e| format!("{} can't be taken out ({e}): undo once more", s.display()))?;
        }
    }
    // The note last: until it's gone, this can be done again.
    std::fs::remove_dir_all(&ours).map_err(e2s)?;
    done(&top.0)?;
    stage("done", 100.0, "Everything is as it was");
    Ok(json!({"disk": disk, "took": out.len()}))
}

// ------------------------------------------------------------------ the old one for good

fn cleared(o: &Old) -> bool {
    Open::top(&o.dev, false).is_ok_and(|t| t.0.join(OURS).join(CLEARED).exists())
}

/// The Hearth OS this Brackhorn was put beside: the one whose `home` it uses, on its own drive.
fn ours_was() -> Option<Old> {
    let (uuid, disk) = (home::read(Path::new(home::FILE)).ok()??.uuid, slots::our_disk()?);
    olds().into_iter().find(|o| o.disk == disk && o.sup.uuid.eq_ignore_ascii_case(&uuid))
}

/// Subvolumes in a folder, the deepest first: one with another in it can't be taken out.
fn subvolumes_in(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let p = e.path();
        subvolumes_in(&p, out);
        if btrfs::is_subvolume(&p) {
            out.push(p);
        }
    }
}

fn empty(dir: &Path) -> R<()> {
    for e in std::fs::read_dir(dir).map_err(e2s)?.flatten() {
        let gone = if e.file_type().is_ok_and(|t| t.is_dir()) { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
        gone.map_err(|x| format!("{} can't be taken out ({x})", e.path().display()))?;
    }
    Ok(())
}

/// Takes Hearth OS on Debian off this PC for good, from the Brackhorn that was put beside it. People's folders (and the copies made for Brackhorn beside them)
/// stay where they are: they're on the same partition, so that partition stays. It can't be undone, so it's only done once Brackhorn was kept, and is the
/// one that's running and first in the PC's own list. After a power cut at any point Brackhorn starts as before, and it can be said again.
/// `go`: without it, only whether it can be done.
pub fn clear(go: bool) -> R<Value> {
    if keep::from_stick() {
        return Err("this is for the Brackhorn on the PC, not the USB stick".into());
    }
    let o = ours_was().ok_or("there's no Hearth OS beside this Brackhorn")?;
    if Path::new(home::MISSING).exists() {
        return Err("your files can't be opened from Brackhorn right now, so nothing is taken off".into());
    }
    let (ours, order) = (install::entries_on(&our_esp()?), install::boot_order());
    let started = install::firmware_get("BootCurrent").and_then(|b| install::numbers(&b).first().copied());
    if !Path::new(KEPT).exists() || order.first().is_none_or(|n| !ours.contains(n)) || started.is_none_or(|n| !ours.contains(&n)) {
        return Err("Brackhorn has to start first on this PC before Hearth OS can go: choose \"Keep using this one\" (hearth-move keep), restart, and try again".into());
    }
    let top = Open::top(&o.dev, go)?;
    if home::asleep(&top.0) {
        return Err("Hearth OS is asleep, with what's open kept on the drive. Start it, and turn it off (not sleep)".into());
    }
    if !top.0.join("home").is_dir() {
        return Err("people's folders aren't where they should be on that partition, so nothing is taken off".into());
    }
    // (its system, and /var where that has a place of its own)
    let systems: Vec<PathBuf> = ["root", "var"].iter().map(|n| top.0.join(n)).filter(|p| p.symlink_metadata().is_ok()).collect();
    if let Some(p) = systems.iter().find(|p| !btrfs::is_subvolume(p)) {
        return Err(format!("{} isn't made as Hearth OS's installers make it, so nothing is taken off", p.strip_prefix(&top.0).unwrap_or(p).display()));
    }
    if !go {
        return Ok(json!({"can": true, "free": btrfs::free(&top.0, o.sup.total).ok(), "goes": ["Hearth OS, its apps (.deb) and its own settings", "how your files were before the move"], "stays": ["your files, games and settings", "Brackhorn"]}));
    }
    stage("clear", 5.0, "Taking Hearth OS off this PC");
    let note = top.0.join(OURS);
    std::fs::create_dir_all(&note).map_err(e2s)?;
    crate::etc::replace(&note.join(CLEARED), "", 0o600).map_err(e2s)?;
    done(&note)?;
    // The PC's own list first: nothing may be started that's about to go.
    let esp = o.table.parts().into_iter().find(|p| p.kind == gpt::ESP && !p.name.starts_with("HEARTH-"));
    let disk = format!("/dev/{}", o.disk);
    if let Some((esp, id)) = esp.as_ref().and_then(|p| Some((p, gpt::guid(&p.id)?))) {
        let at = Path::new(AT).join("esp");
        std::fs::create_dir_all(&at).map_err(e2s)?;
        mount(&gpt::part_dev(&disk, esp.number), &at.to_string_lossy(), "vfat", libc::MS_NODEV | libc::MS_NOSUID, "").map_err(|e| format!("Hearth OS's start-up partition doesn't open ({e})"))?;
        let at = Open(at, true);
        // (another system can have its own things on it: then only Hearth OS's go)
        let efi = at.0.join("EFI");
        let others = std::fs::read_dir(&efi).into_iter().flatten().flatten().any(|e| !["boot", "debian", "fedora", "hearth"].contains(&e.file_name().to_string_lossy().to_lowercase().as_str()));
        if others {
            let _ = std::fs::remove_dir_all(efi.join("debian"));
        } else {
            install::firmware_open()?;
            let gone = install::entries_on(&id);
            let left: Vec<u16> = order.iter().copied().filter(|n| !gone.contains(n)).collect();
            if left != order {
                install::set_boot_order(&left)?;
            }
            gone.iter().for_each(|n| install::firmware_forget(&format!("Boot{n:04X}")));
            empty(&at.0)?;
        }
        done(&at.0)?;
    }
    stage("clear", 15.0, "Its kernels");
    if let Some(b) = &o.boot {
        let at = Path::new(AT).join("boot");
        std::fs::create_dir_all(&at).map_err(e2s)?;
        mount(b, &at.to_string_lossy(), "ext4", libc::MS_NODEV | libc::MS_NOSUID, "").map_err(|e| format!("the partition with its kernels doesn't open ({e})"))?;
        let at = Open(at, true);
        if kernels_in(&at.0) {
            empty(&at.0)?;
            done(&at.0)?;
        }
    }
    stage("clear", 25.0, "Its system and apps");
    let mut out = Vec::new();
    for s in &systems {
        subvolumes_in(s, &mut out);
        out.push(s.clone());
    }
    out.extend([note.join(HOME_BEFORE)].into_iter().filter(|p| btrfs::is_subvolume(p)));
    for s in &out {
        btrfs::destroy(s).map_err(|e| format!("{} can't be taken out yet ({e}): say it once more", s.strip_prefix(&top.0).unwrap_or(s).display()))?;
    }
    done(&top.0)?;
    stage("done", 100.0, "Hearth OS is off this PC");
    Ok(json!({"cleared": true}))
}

/// Which Hearth OS on Debian is this PC's, for the commands that aren't told: the only one there is.
pub fn only_one() -> R<Value> {
    let v = olds();
    match v.as_slice() {
        [o] => Ok(json!({"disk": format!("/dev/{}", o.disk), "id": install::id_of(&o.disk), "uuid": o.sup.uuid})),
        [] => Err("there's no Hearth OS on Debian on this PC".into()),
        _ => Err("there's more than one Hearth OS on Debian on this PC: say which".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hearth-move-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(d: &Path, f: &str, t: &str) {
        std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
        std::fs::write(d.join(f), t).unwrap();
    }

    #[test]
    fn the_newest_version_of_debian_is_the_one_that_starts() {
        let d = folder("version");
        for (n, sum) in [(1, "old"), (2, "new")] {
            put(&d, &format!("boot/loader/entries/ostree-{n}.conf"), &format!("title x\nversion {n}\noptions root=UUID=1 rw ostree=/ostree/boot.1/default/{sum}/0 quiet\n"));
            put(&d, &format!("root/ostree/deploy/default/deploy/{sum}.0/etc/passwd"), "x");
            std::fs::create_dir_all(d.join(format!("root/ostree/boot.1/default/{sum}"))).unwrap();
            std::os::unix::fs::symlink(format!("../../../deploy/default/deploy/{sum}.0"), d.join(format!("root/ostree/boot.1/default/{sum}/0"))).unwrap();
        }
        assert!(running_version(&d.join("boot"), &d).unwrap().ends_with("deploy/new.0"));
        std::fs::remove_file(d.join("root/ostree/boot.1/default/new/0")).unwrap();
        assert!(running_version(&d.join("boot"), &d).is_err(), "never another version instead");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn people_keep_their_number_password_and_containers() {
        let d = folder("people");
        put(&d, "passwd", "root:x:0:0::/root:/bin/bash\nsam:x:1000:1000:Sam Smith,,,:/var/home/sam:/bin/bash\nkid:x:1003:1004::/home/kid:/bin/bash\nnobody:x:65534:65534::/:/usr/sbin/nologin\n");
        put(&d, "shadow", "root:!:1::::::\nsam:$y$j9T$a$b:20000:0:99999:7:::\nkid::20000:0:99999:7:::\n");
        put(&d, "group", "wheel:x:10:sam\nsam:x:1000:\nkid:x:1004:\n");
        put(&d, "subuid", "sam:600000:65536\n");
        let p = people(&d).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].name.as_str(), p[0].full.as_str(), p[0].admin, p[0].sub[0].as_str()), ("sam", "Sam Smith", true, "600000:65536"));
        assert_eq!(p[0].secret, "$y$j9T$a$b:20000:0:99999:7:::");
        assert_eq!((p[1].uid, p[1].gid, p[1].admin, p[1].secret.as_str()), (1003, 1004, false, ":20000:0:99999:7:::"));
        let etc = std::collections::BTreeMap::from([("passwd", "root:x:0:0::/root:/bin/sh\nhearth:x:1000:1000::/home/hearth:/bin/hsh\n".to_string()), ("group", "video:x:44:hearth\nwheel:x:10:hearth\n".into()), ("shadow", "root:!:1::::::\n".into())]);
        let out = install::accounts_of(&p, &etc, 20001);
        let f = |n: &str| out.iter().find(|x| x.0 == n).unwrap().1.clone();
        assert!(f("passwd").contains("sam:x:1000:1000:Sam Smith:/home/sam:/bin/hsh\nkid:x:1003:1004::/home/kid:/bin/hsh\n"));
        assert!(f("group").contains("video:x:44:sam,kid\nwheel:x:10:sam\n"), "{}", f("group"));
        assert!(f("shadow").contains("sam:$y$j9T$a$b:20000:0:99999:7:::\nkid::20000:"));
        put(&d, "passwd", "hearth:x:1000:1000::/var/home/hearth:/bin/bash\n");
        assert!(people(&d).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_goes_back_and_the_newer_one_is_kept() {
        let d = folder("restore");
        put(&d, "was/sam/.config/a.json", "old");
        put(&d, "now/sam/.config/a.json", "new");
        let r = put_back(&d.join("was"), &d.join("now"), "sam/.config/a.json").unwrap();
        assert_eq!(r["kept"], "sam/.config/a.json.from-the-new-hearth");
        let t = |f: &str| std::fs::read_to_string(d.join("now/sam/.config").join(f)).unwrap();
        assert_eq!((t("a.json").as_str(), t("a.json.from-the-new-hearth").as_str()), ("old", "new"));
        put_back(&d.join("was"), &d.join("now"), "sam/.config/a.json").unwrap();
        assert_eq!(t("a.json.from-the-new-hearth-2"), "old", "never over one that's kept");
        assert!(put_back(&d.join("was"), &d.join("now"), "sam/.config/b").is_err());
        std::fs::remove_dir_all(d.join("now/sam/.config")).unwrap();
        std::os::unix::fs::symlink("/tmp", d.join("now/sam/.config")).unwrap();
        assert!(put_back(&d.join("was"), &d.join("now"), "sam/.config/a.json").is_err(), "never through a link");
        assert!(restore("../etc/passwd").is_err() && restore("sam").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn hearth_os_is_known_by_what_is_in_it() {
        let d = folder("known");
        assert!(!hearth_in(&d) && !kernels_in(&d));
        put(&d, "root/ostree/deploy/default/deploy/x.0/usr/share/something/a", "x");
        assert!(!hearth_in(&d), "somebody else's Linux made the same way isn't ours");
        put(&d, "root/ostree/deploy/default/deploy/y.0/usr/share/nimbus/a", "x");
        assert!(hearth_in(&d));
        put(&d, "loader/entries/other.conf", "options root=UUID=1 quiet\n");
        assert!(!kernels_in(&d));
        put(&d, "loader/entries/ostree-1.conf", "options root=UUID=1 ostree=/ostree/boot.1/default/y/0\n");
        assert!(kernels_in(&d));
        assert_eq!(var_of(&d), d.join("root/ostree/deploy/default/var"));
        put(&d, "var/lib/a", "x");
        assert_eq!(var_of(&d), d.join("var"));
        put(&d, "root/ostree/deploy/default/var/lib/a", "x");
        assert_eq!(var_of(&d), d.join("root/ostree/deploy/default/var"));
        assert!(fedora("NAME=\"Hearth OS\"\nID=fedora\n") && !fedora("PRETTY_NAME=\"Hearth OS (Debian)\"\nID=debian\n") && !fedora(""));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_changed_is_named() {
        let d = folder("changed");
        for f in ["was/sam/a", "was/sam/b", "was/sam/gone", "was/sam/.cache/x"] {
            put(&d, f, "1");
        }
        btrfs::copy_tree(&d.join("was"), &d.join("now")).unwrap();
        put(&d, "now/sam/b", "22");
        put(&d, "now/sam/new/c", "3");
        put(&d, "now/sam/.cache/y", "4");
        std::fs::remove_file(d.join("now/sam/gone")).unwrap();
        let mut out = Vec::new();
        differences(&d.join("was"), &d.join("now"), "", &mut out);
        assert_eq!(out, ["*sam/b", "-sam/gone", "+sam/new", "+sam/new/c"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_program_that_never_answers_is_not_waited_for() {
        let t = std::time::Instant::now();
        let e = within(std::process::Command::new("sleep").arg("60"), std::time::Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("didn't answer") && t.elapsed().as_secs() < 10, "{e}");
        assert_eq!(within(std::process::Command::new("echo").arg("yes"), std::time::Duration::from_secs(20)).unwrap().stdout, b"yes\n");
        assert!(within(&mut std::process::Command::new("no-such-program-here"), std::time::Duration::from_secs(1)).is_err());
    }

    #[test]
    fn only_apps_that_are_held_are_said_to_be() {
        let d = std::env::temp_dir().join(format!("hearth-held-{}", std::process::id()));
        std::fs::create_dir_all(d.join("repo")).unwrap();
        let apps = || vec!["org.example.App".to_string(), "org.example.Ap".to_string()];
        assert!(really_held(&d, apps()).is_empty());
        std::fs::write(d.join("repo/config"), "[core]\nmode=bare-user-only\nxa.masked=app/org.example.App/*;\n[remote \"x\"]\nurl=org.example.Ap\n").unwrap();
        assert_eq!(really_held(&d, apps()), ["org.example.App"]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_is_here_is_read_from_the_system() {
        let d = std::env::temp_dir().join(format!("hearth-here-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (home, sys) = (d.join("sam"), d.join("sys"));
        let part = |id: &str, path: &str, menu: &str| {
            let at = home.join(home::OWN[0]).join(id);
            std::fs::create_dir_all(at.join("9/share/applications")).unwrap();
            std::fs::write(at.join("part.json"), json!({"version": "9", "path": path}).to_string()).unwrap();
            if !path.is_empty() {
                std::fs::write(at.join("9").join(path), "x").unwrap();
            }
            if !menu.is_empty() {
                std::fs::write(at.join("9/share/applications/a.desktop"), format!("[Desktop Entry]\nName={menu}\n")).unwrap();
            }
        };
        part("hearth-text", "hearth-text", "Hearth Text");
        part("hearth-cad", "hearth-cad", "Hearth CAD");
        part("hearth-odd", "hearth-odd", "");
        part("mantel", "", "");
        std::fs::create_dir_all(sys.join("usr/bin")).unwrap();
        std::fs::write(sys.join("usr/bin/hearth-text"), "x").unwrap();
        assert_eq!(store_apps(&home, &sys), (1, vec!["Hearth CAD".to_string(), "hearth-odd".to_string()]));
        assert_eq!(store_apps(&d.join("nobody"), &sys), (0, vec![]));
        assert_eq!(plugins(&home), 0);
        std::fs::create_dir_all(home.join("homebrew/plugins/one")).unwrap();
        assert_eq!(plugins(&home), 1);
        assert!(!has(&sys, &[DECKY]));
        std::fs::create_dir_all(sys.join("usr/lib/hearth-decky")).unwrap();
        std::fs::write(sys.join(DECKY), "x").unwrap();
        assert!(has(&sys, &[DECKY]));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn server_apps_data_is_copied_from_the_home_folder_and_never_through_a_link() {
        let d = std::env::temp_dir().join(format!("hearth-server-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let h = d.join("sam");
        std::fs::create_dir_all(h.join("Server apps/Immich/database")).unwrap();
        std::fs::create_dir_all(h.join(".local/share/hearth")).unwrap();
        std::fs::create_dir_all(h.join(".config/nimbus")).unwrap();
        let homes = [h.clone()];
        assert_eq!(server_data(&homes), (vec![(h.clone(), "Server apps")], vec![]));
        std::os::unix::fs::symlink("/var/mnt/Big/cloud", h.join(".local/share/hearth/nextcloud")).unwrap();
        assert_eq!(server_data(&homes).1, [(".local/share/hearth/nextcloud".to_string(), "/var/mnt/Big/cloud".to_string())]);
        let set = |store: &str| std::fs::write(h.join(".config/nimbus/server-apps.json"), json!({"apps": {"urbackup": {"on": true, "opts": {"store": store}}}}).to_string()).unwrap();
        assert_eq!(backups_elsewhere(&h), None);
        set("~/Server apps/UrBackup/Backups");
        assert_eq!(backups_elsewhere(&h), None);
        set("/var/mnt/Big/pcs");
        assert!(backups_elsewhere(&h).unwrap()["text"].as_str().unwrap().contains("/var/mnt/Big/pcs"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn added_packages_are_named() {
        assert_eq!(added_packages(Err(std::io::ErrorKind::NotFound.into())), None);
        assert_eq!(added_packages(Ok(br#"{"manual": [], "removed": ["x"]}"#.to_vec())), None);
        assert_eq!(added_packages(Ok(br#"{"manual": ["htop", "vlc"]}"#.to_vec())).unwrap(), stay("no", "2 packages you added (.deb)", "htop, vlc"));
        assert!(added_packages(Ok(b"{".to_vec())).unwrap()["text"].as_str().unwrap().contains("can't be read"));
    }

    #[test]
    fn a_server_app_is_never_said_to_start_untried() {
        let d = folder("server");
        assert!(server_apps(&d).is_empty());
        put(&d, ".config/nimbus/server-apps.json", r#"{"apps": {"immich": {"on": true}, "ntfy": {"on": false}}}"#);
        put(&d, ".config/containers/systemd/mine.container", "[Container]");
        assert_eq!(server_apps(&d), ["app:immich", "mine"]);
        let w = server_words(&[], &server_apps(&d), false);
        assert!(w.iter().all(|a| a["starts"] == false && a["why"].as_str().unwrap().contains("containers")));
        let w = server_words(&["Shared folders", "Jellyfin"], &["app:immich".into(), "oss:vaultwarden".into(), "app:vaultwarden".into()], true);
        assert_eq!(w.iter().map(|a| (a["name"].as_str().unwrap(), a["starts"] == true)).collect::<Vec<_>>(), [("Shared folders", true), ("Jellyfin", true), ("Immich", true), ("Vaultwarden", true), ("Vaultwarden", false)]);
        assert!(w[4]["why"].as_str().unwrap().contains("Not tried"));
        put(&d, ".config/nimbus/server-apps.json", "{");
        assert_eq!(server_apps(&d).len(), 2, "a list that can't be read isn't none");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn room_is_asked_for_only_when_debian_keeps_enough() {
        assert_eq!(how_much(500 * GIB, 0), Some(ROOM));
        assert_eq!(how_much(LEFT + LEAST, 0), Some(LEAST));
        assert_eq!(how_much(LEFT + LEAST - 1, 0), None);
        assert_eq!(how_much(0, 0), None);
        install::divide(LEAST, 1300 * MIB, FILES).unwrap();
        install::divide(ROOM, 1300 * MIB, FILES).unwrap();
    }

    #[test]
    fn a_home_server_is_only_moved_when_somebody_said_so() {
        assert!(said_anyway(&json!({"homeServer": "anyway"})));
        for no in [json!({}), json!({"homeServer": true}), json!({"homeServer": ""}), json!({"home": "anyway"})] { assert!(!said_anyway(&no)); }
    }

    #[test]
    fn a_home_server_gets_room_for_what_it_keeps() {
        for gb in [1u64, 5, 20, 46, 60, 100, 400] {
            let server = gb * 1_000_000_000;
            let take = how_much(2000 * GIB, server).unwrap();
            let data = install::divide(take, 1300 * MIB, FILES).unwrap().2;
            assert!(fits(take, server) && data >= server + server / 4 + FILES, "{gb} GB in {take}: {data}");
        }
        // His PC, Jan 1, 2027: 492 GB free, 46 of them the server's.
        assert!(fits(how_much(492_000_000_000, 46_000_000_000).unwrap(), 46_000_000_000));
        // Too little is said, never squeezed.
        assert!(!fits(how_much(60 * GIB, 46_000_000_000).unwrap(), 46_000_000_000));
        assert_eq!(wanted(0), ROOM);
    }

    #[test]
    fn the_hearth_from_before_goes_before_what_the_firmware_made_up() {
        // 1, 2: installed systems; 7: Brackhorn; 5, 6: a stick and the network
        let sys = |n: u16| [1, 2, 7].contains(&n);
        assert_eq!(with_the_old(&[5, 6, 7], 9, &[7], false, sys), [9, 5, 6, 7]);
        assert_eq!(with_the_old(&[1, 5, 7], 9, &[7], false, sys), [1, 9, 5, 7], "Windows went first, and still does");
        assert_eq!(with_the_old(&[7], 9, &[7], false, sys), [9, 7], "a list that was empty");
        assert_eq!(with_the_old(&[1, 7, 5], 9, &[7], false, sys), [1, 9, 7, 5]);
        assert_eq!(with_the_old(&[], 9, &[], false, sys), [9]);
        assert_eq!(with_the_old(&[7, 5], 9, &[7], true, sys), [7, 9, 5], "kept: this one goes on starting first");
        assert_eq!(with_the_old(&[5], 9, &[7], true, sys), [9, 5]);
        let mut g = Gpt::new(512, 100 << 30).unwrap();
        let p = g.add(2048, 1 << 20, gpt::ESP, [3; 16], "EFI System").unwrap();
        let o = install::load_option("Hearth OS", &p, &gpt::guid(&p.id).unwrap(), 512, "\\EFI\\BOOT\\BOOTX64.EFI");
        assert_eq!(starts(&o), Starts::Program);
        // what OVMF makes for a drive: PciRoot(0)/Pci(0x10,0)
        let mut m = 1u32.to_le_bytes().to_vec();
        m.extend([22, 0]);
        m.extend("UEFI Misc Device\0".encode_utf16().flat_map(u16::to_le_bytes));
        m.extend([2, 1, 12, 0, 0xd0, 0x41, 3, 0x0a, 0, 0, 0, 0, 1, 1, 6, 0, 0, 0x10, 0x7f, 0xff, 4, 0]);
        assert_eq!((starts(&m), starts(&[]), starts(&[1, 0, 0, 0])), (Starts::Other, Starts::Other, Starts::Other));
        // a stick: ... /USB(2,0)
        let mut u = m[..m.len() - 4].to_vec();
        u.extend([3, 5, 6, 0, 2, 0, 0x7f, 0xff, 4, 0]);
        assert_eq!(starts(&u), Starts::Usb);
        // the firmware's settings, which are first in OVMF's list
        m[1] = 1;
        assert_eq!(starts(&m), Starts::Own);
        // 0: those settings, 5: the stick. They stay in front; the network doesn't
        assert_eq!(with_the_old(&[0, 5, 6, 7], 9, &[7], false, |n| [0, 5].contains(&n)), [0, 5, 9, 6, 7]);
    }

    #[test]
    fn the_order_only_changes_where_ours_are() {
        assert_eq!(ordered(&[1, 0, 5, 2], &[5], true), [5, 1, 0, 2]);
        assert_eq!(ordered(&[5, 1, 0, 2], &[5], false), [1, 0, 2, 5]);
        assert_eq!(ordered(&[1, 5], &[5], false), [1, 5]);
        assert_eq!(ordered(&[1], &[5], true), [5, 1], "one the list had forgotten");
    }

    #[test]
    fn a_partition_gets_smaller_and_its_size_back() {
        let mut g = Gpt::new(512, 100 << 30).unwrap();
        let p = g.add(2048, 1 << 20, gpt::LINUX, [3; 16], "hearth").unwrap();
        let q = g.add(2048 + (1 << 20), 4096, gpt::LINUX, [4; 16], "after").unwrap();
        assert!(g.ends_at(p.number, q.first).is_err(), "never over the next one");
        let s = g.ends_at(p.number, p.last - 8192).unwrap();
        assert_eq!((s.first, s.id.as_str(), s.name.as_str()), (p.first, p.id.as_str(), "hearth"));
        assert_eq!(g.ends_at(p.number, p.last).unwrap(), p);
        assert_eq!(g.parts(), [p, q]);
    }
}
