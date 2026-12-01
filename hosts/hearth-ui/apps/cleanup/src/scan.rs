//! What fills the drives and what can go: everything Hearth Cleanup shows, worked out by looking only (nothing here
//! changes a file). The app runs `look()` off the window's thread; its last result is kept in scan.json so the window
//! shows it at once next time (and looks again when it's older than 30 minutes).
//!
//! HEARTH_CLEANUP_FIXTURE (CI's pictures only): a scan.json to show instead of looking.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const GB: u64 = 1_073_741_824;
const DAY: u64 = 86_400;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Drive {
    pub name: String,
    pub mount: String,
    /// "2 TB NVMe", "/mnt/games", "microSD card"
    pub kind: String,
    pub total: u64,
    pub free: u64,
    pub writable: bool,
}

impl Drive {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
    pub fn pct(&self) -> u32 {
        if self.total == 0 { 0 } else { (100 * self.used() / self.total) as u32 }
    }
}

/// One block of what fills the drive.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub size: u64,
    /// its parts, biggest first ("Steam 588", "Epic 74")
    pub parts: Vec<(String, u64)>,
    /// a short line under it ("can go", "this and the last version")
    pub note: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// caches that rebuild themselves: ticked
    #[default]
    Caches,
    Trash,
    /// left behind by removed apps and games: ticked only when nothing of yours is in it
    Left,
    /// bigger things you decide on: never ticked by Hearth
    Bigger,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Caches => "Caches that rebuild themselves",
            Group::Trash => "The Trash",
            Group::Left => "Left behind by removed apps and games",
            Group::Bigger => "Bigger things you decide on",
        }
    }
}

/// How an item goes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub enum How {
    /// removed at once (it's made again by itself)
    #[default]
    Remove,
    /// to the Trash for its days (yours, or left behind)
    Trash,
    /// a command (Debian's packages, Flatpak's runtimes, the journal, Docker, Ollama); `admin`: through pkexec
    Run { argv: Vec<String>, admin: bool },
    /// the Trash itself: emptied
    EmptyTrash,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub group: Group,
    pub label: String,
    pub size: u64,
    /// ticked by Hearth (the board: caches yes, saves no, bigger things never)
    pub ticked: bool,
    pub how: How,
    pub paths: Vec<String>,
    /// saves found inside it (a removed game's Proton prefix): Keep the saves copies these out first
    pub saves: Vec<String>,
    /// "up to" (the journal's older part can't be known before)
    pub up_to: bool,
}

/// A big file or folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Big {
    pub path: String,
    pub size: u64,
    /// seconds since 1970 it was last opened (or changed)
    pub opened: u64,
    pub is_dir: bool,
    pub files: u64,
}

/// Copies of the same file (same bytes).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Dup {
    pub name: String,
    pub size: u64,
    pub keep: String,
    pub others: Vec<String>,
    /// a big model file: link the others instead of removing them (both apps keep working)
    pub link: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Lately {
    pub name: String,
    pub grew: u64,
    pub mark: String,
}

/// An idea on the right: move games, move old recordings.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Idea {
    pub title: String,
    pub frees: u64,
    pub line: String,
    /// "games:<mount>" (Settings › Storage's mover, through Hearth's core) or "folder:<path>"
    pub what: String,
    /// game ids to move (games) / where to (folder)
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Scan {
    pub when: u64,
    pub device: String,
    pub drives: Vec<Drive>,
    pub blocks: Vec<Block>,
    pub items: Vec<Item>,
    pub big: Vec<Big>,
    pub dups: Vec<Dup>,
    pub lately: Vec<Lately>,
    /// bytes more used in the last 7 days, and days until full at that rate (0: not filling)
    pub week_grew: u64,
    pub days_left: u64,
    pub ideas: Vec<Idea>,
    /// the last cleanup: when, how much, by itself, what's still in the Trash from it and until when
    pub last: Option<Last>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Last {
    pub when: u64,
    pub freed: u64,
    pub auto: bool,
    pub in_trash: u64,
    pub trash_until: u64,
    /// the Trash's names of what went (Put them back)
    pub trashed: Vec<String>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn home() -> PathBuf {
    hearth_ui::paths::home()
}

pub fn own_dir() -> PathBuf {
    hearth_oss_kit_a::data_dir("cleanup")
}

fn mtime(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}
fn atime(m: &std::fs::Metadata) -> u64 {
    let a = m.accessed().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    a.max(mtime(m))
}

// ------------------------------------------------------------------ sizes

/// A folder's size, not following links nor crossing onto another drive, hard links once; `skip` left out.
pub fn size_of(p: &Path, skip: &[PathBuf]) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let Ok(top) = std::fs::symlink_metadata(p) else { return 0 };
    if !top.is_dir() {
        return top.len();
    }
    let dev = top.dev();
    let mut n = 0u64;
    let mut seen: HashSet<(u64, u64)> = HashSet::new();
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        if skip.iter().any(|s| s == &d) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_type().is_symlink() || m.dev() != dev {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else if m.nlink() > 1 {
                if seen.insert((m.dev(), m.ino())) {
                    n += m.blocks() * 512;
                }
            } else {
                n += (m.blocks() * 512).min(m.len().max(4096));
            }
        }
    }
    n
}

// ------------------------------------------------------------------ drives

fn statvfs(p: &str) -> Option<(u64, u64, bool)> {
    let c = std::ffi::CString::new(p).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let total = s.f_blocks as u64 * s.f_frsize as u64;
    let free = s.f_bavail as u64 * s.f_frsize as u64;
    Some((total, free, s.f_flag & libc::ST_RDONLY == 0))
}

/// "2 TB" from a size (drives are sold in round sizes).
fn round_size(b: u64) -> String {
    let tb = b as f64 / 1e12;
    if tb >= 0.9 { format!("{} TB", (tb + 0.15).round().max(1.0)) } else { format!("{} GB", ((b as f64 / 1e9) / 16.0).round() as u64 * 16) }
}

fn kind_of(dev: &str, mount: &str, total: u64) -> String {
    let d = dev.trim_start_matches("/dev/");
    let what = if d.starts_with("nvme") {
        "NVMe".to_string()
    } else if d.starts_with("mmcblk") {
        return "microSD card".into();
    } else if mount.starts_with("/run/media") || mount.starts_with("/media") {
        return "USB".into();
    } else if d.starts_with("sd") {
        "SSD".to_string()
    } else {
        String::new()
    };
    if mount == "/" || what.is_empty() { format!("{} {what}", round_size(total)).trim().to_string() } else { mount.to_string() }
}

/// Every drive worth showing: the one Hearth runs from ("This PC"), games drives, USB and SD cards. Memory file
/// systems, boot partitions and the image's read-only parts are left out; one entry per device.
pub fn drives() -> Vec<Drive> {
    let text = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let real = ["ext4", "btrfs", "xfs", "f2fs", "exfat", "vfat", "ntfs", "ntfs3", "fuseblk", "bcachefs"];
    let home = home();
    let mounts: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.len() >= 4 && real.contains(&f[2]) && f[0].starts_with("/dev/")).then(|| (f[0].to_string(), f[1].replace("\\040", " ")))
        })
        .collect();
    // the drive your home folder is on is This PC (the longest mount it's under)
    let home_dev = mounts.iter().filter(|(_, m)| home.starts_with(m)).max_by_key(|(_, m)| m.len()).map(|(d, _)| d.clone()).unwrap_or_default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<Drive> = Vec::new();
    // home's own mount first, so its device's entry is named for it
    let mut order = mounts.clone();
    order.sort_by_key(|(d, m)| (d != &home_dev || !home.starts_with(m), m.len()));
    for (dev, mount) in order {
        if mount.starts_with("/boot") || mount.starts_with("/efi") || mount.starts_with("/sysroot") || mount.starts_with("/var/lib") || mount.starts_with("/snap") || (mount.starts_with("/usr") && mount != "/usr") {
            continue;
        }
        if !seen.insert(dev.clone()) {
            continue;
        }
        let Some((total, free, writable)) = statvfs(&mount) else { continue };
        if total < 2 * GB {
            continue;
        }
        let name = if dev == home_dev {
            "This PC".to_string()
        } else if mount == "/" {
            "System".to_string()
        } else if mount.contains("games") {
            "Games".to_string()
        } else {
            let n = Path::new(&mount).file_name().map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_else(|| mount.clone());
            if mount.starts_with("/run/media") || mount.starts_with("/media") { format!("USB · {n}") } else { n }
        };
        out.push(Drive { name, kind: kind_of(&dev, &mount, total), mount, total, free, writable });
    }
    out.sort_by_key(|d| (d.name != "This PC", std::cmp::Reverse(d.total)));
    out
}

// ------------------------------------------------------------------ Steam

#[derive(Debug, Clone, Default)]
pub struct SteamGame {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub last_played: u64,
    pub library: PathBuf,
}

fn vdf_value(text: &str, key: &str) -> Option<String> {
    let k = format!("\"{key}\"");
    for l in text.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix(&k) {
            let v = rest.trim().trim_matches('"');
            return Some(v.to_string());
        }
    }
    None
}

/// Steam's libraries (its own folder and every library in libraryfolders.vdf).
pub fn steam_libraries() -> Vec<PathBuf> {
    let h = home();
    let mut v: Vec<PathBuf> = Vec::new();
    for root in [h.join(".local/share/Steam"), h.join(".steam/steam"), h.join(".var/app/com.valvesoftware.Steam/data/Steam")] {
        let vdf = root.join("steamapps/libraryfolders.vdf");
        if let Ok(t) = std::fs::read_to_string(&vdf) {
            for l in t.lines() {
                if let Some(p) = l.trim().strip_prefix("\"path\"") {
                    let p = PathBuf::from(p.trim().trim_matches('"'));
                    if p.join("steamapps").is_dir() {
                        v.push(p);
                    }
                }
            }
        }
        if root.join("steamapps").is_dir() {
            v.push(root);
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for p in v {
        let c = std::fs::canonicalize(&p).unwrap_or(p);
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn steam_games(libs: &[PathBuf]) -> Vec<SteamGame> {
    let mut v = Vec::new();
    for lib in libs {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(id) = n.strip_prefix("appmanifest_").and_then(|x| x.strip_suffix(".acf")) else { continue };
            let t = std::fs::read_to_string(e.path()).unwrap_or_default();
            v.push(SteamGame {
                id: id.to_string(),
                name: vdf_value(&t, "name").unwrap_or_else(|| format!("Steam game {id}")),
                size: vdf_value(&t, "SizeOnDisk").and_then(|x| x.parse().ok()).unwrap_or(0),
                last_played: vdf_value(&t, "LastPlayed").and_then(|x| x.parse().ok()).unwrap_or(0),
                library: lib.clone(),
            });
        }
    }
    v
}

/// Steam's own tools and runtimes: their prefixes are Steam's, never a removed game's.
const STEAM_TOOLS: [&str; 6] = ["0", "228980", "1070560", "1391110", "1628350", "1493710"];

/// Saves inside a Proton prefix: what a game writes where Windows games keep saves (left out: the folders every
/// prefix has).
pub fn saves_in(prefix: &Path) -> Vec<String> {
    let u = prefix.join("pfx/drive_c/users/steamuser");
    let mut out = Vec::new();
    for sub in ["Saved Games", "Documents/My Games", "Documents", "AppData/Local", "AppData/LocalLow", "AppData/Roaming"] {
        let Ok(rd) = std::fs::read_dir(u.join(sub)) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if ["Microsoft", "Temp", "My Games", "openvr", "CrashDumps", "D3DSCache", "desktop.ini", "Packages", "My Music", "My Pictures", "My Videos", "Downloads"].contains(&n.as_str()) || n.starts_with('.') {
                continue;
            }
            if e.path().is_dir() && size_of(&e.path(), &[]) > 0 {
                out.push(e.path().to_string_lossy().to_string());
            }
        }
    }
    out
}

// ------------------------------------------------------------------ the Trash

pub fn trash_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("Trash")
}

/// The Trash: its size, how many things, the oldest's date (seconds).
pub fn trash_status() -> (u64, usize, u64) {
    let t = trash_dir();
    let n = std::fs::read_dir(t.join("files")).map(|r| r.flatten().count()).unwrap_or(0);
    let mut oldest = 0u64;
    if let Ok(rd) = std::fs::read_dir(t.join("info")) {
        for e in rd.flatten() {
            if let Ok(m) = e.metadata() {
                let w = mtime(&m);
                if oldest == 0 || w < oldest {
                    oldest = w;
                }
            }
        }
    }
    (size_of(&t.join("files"), &[]), n, oldest)
}

// ------------------------------------------------------------------ commands

fn out(argv: &[&str]) -> Option<String> {
    let o = std::process::Command::new(argv[0]).args(&argv[1..]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}

/// "1.2G" / "340.5M" → bytes (journalctl, docker, ollama).
pub fn human_bytes(s: &str) -> u64 {
    let s = s.trim().trim_end_matches('B').trim();
    let (num, mult) = match s.chars().last() {
        Some('K') | Some('k') => (&s[..s.len() - 1], 1024f64),
        Some('M') => (&s[..s.len() - 1], 1024f64 * 1024.0),
        Some('G') => (&s[..s.len() - 1], 1024f64 * 1024.0 * 1024.0),
        Some('T') => (&s[..s.len() - 1], 1024f64.powi(4)),
        _ => (s, 1.0),
    };
    num.trim().parse::<f64>().map(|n| (n * mult) as u64).unwrap_or(0)
}

/// Programs running now (their names and command lines), for "nothing an open app or running game is using".
pub fn running() -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            if !e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Ok(c) = std::fs::read(e.path().join("cmdline")) {
                v.push(String::from_utf8_lossy(&c).replace('\0', " "));
            }
        }
    }
    v
}

/// A game is running (Steam's launch wrapper, gamescope's game, a Windows program under Proton or Wine).
pub fn game_running() -> bool {
    if std::env::var_os("HEARTH_CLEANUP_FIXTURE").is_some() {
        return false;
    }
    running().iter().any(|c| c.contains("SteamLaunch AppId=") || c.contains("steam-launch-wrapper") || (c.contains(".exe") && (c.contains("proton") || c.contains("wine"))))
}

/// Files open in any of this user's programs (the paths under `under`).
pub fn open_files(under: &Path) -> HashSet<PathBuf> {
    let mut s = HashSet::new();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            if let Ok(fds) = std::fs::read_dir(e.path().join("fd")) {
                for fd in fds.flatten() {
                    if let Ok(t) = std::fs::read_link(fd.path()) {
                        if t.starts_with(under) {
                            s.insert(t);
                        }
                    }
                }
            }
        }
    }
    s
}

// ------------------------------------------------------------------ settings

pub fn settings() -> serde_json::Value {
    hearth_oss_kit_a::read_settings("cleanup")
}

/// Folders left out of big files and copies (Settings › Leave out).
pub fn left_out(set: &serde_json::Value) -> Vec<PathBuf> {
    set["leaveOut"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|x| PathBuf::from(x.replacen('~', &home().to_string_lossy(), 1))).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ looking

/// Everything the window shows. Slow parts (folder sizes, copies) run here, off the window's thread.
pub fn look() -> Scan {
    if let Some(f) = std::env::var_os("HEARTH_CLEANUP_FIXTURE") {
        let mut s: Scan = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if s.when == 0 {
            s.when = now();
        }
        return s;
    }
    let h = home();
    let set = settings();
    let skip_user = left_out(&set);
    let drives = drives();
    let libs = steam_libraries();
    let games = steam_games(&libs);
    let home_dev = {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(&h).map(|m| m.dev()).unwrap_or(0)
    };
    let on_home = |p: &Path| {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(p).map(|m| m.dev() == home_dev).unwrap_or(false)
    };
    let mut items: Vec<Item> = Vec::new();
    let t60 = now().saturating_sub(60 * DAY);
    let steam_busy = running().iter().any(|c| c.contains("steamwebhelper") || c.ends_with("/steam ") || c.contains("ubuntu12_32/steam"));

    // ---- caches that rebuild themselves
    let installed: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
    let played: HashMap<String, u64> = games.iter().map(|g| (g.id.clone(), g.last_played)).collect();
    let mut shader: Vec<String> = Vec::new();
    let mut shader_size = 0u64;
    let mut dl: Vec<String> = Vec::new();
    let mut dl_size = 0u64;
    let mut prefixes_gone: Vec<(String, PathBuf)> = Vec::new();
    let mut compat_size = 0u64;
    for lib in &libs {
        if let Ok(rd) = std::fs::read_dir(lib.join("steamapps/shadercache")) {
            for e in rd.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                let old = !installed.contains(&id) || played.get(&id).map(|t| *t > 0 && *t < t60).unwrap_or(false);
                if old {
                    let n = size_of(&e.path(), &[]);
                    if n > 0 {
                        shader_size += n;
                        shader.push(e.path().to_string_lossy().to_string());
                    }
                }
            }
        }
        if !steam_busy {
            for sub in ["steamapps/downloading", "steamapps/temp"] {
                if let Ok(rd) = std::fs::read_dir(lib.join(sub)) {
                    for e in rd.flatten() {
                        let n = size_of(&e.path(), &[]);
                        if n > 0 {
                            dl_size += n;
                            dl.push(e.path().to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(lib.join("steamapps/compatdata")) {
            for e in rd.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                let n = size_of(&e.path(), &[]);
                compat_size += n;
                // a Steam game's own prefix (non-Steam shortcuts have ids past 2^31: those are Hearth's and Steam's)
                let steam_game = id.parse::<u64>().map(|v| v < 2_147_483_648).unwrap_or(false);
                if steam_game && !installed.contains(&id) && !STEAM_TOOLS.contains(&id.as_str()) && n > 0 {
                    prefixes_gone.push((id, e.path()));
                }
            }
        }
    }
    if shader_size > 0 {
        items.push(Item { id: "shader".into(), group: Group::Caches, label: "Shader caches of games you haven't played in 60 days".into(), size: shader_size, ticked: true, how: How::Remove, paths: shader, ..Default::default() });
    }
    if dl_size > 0 {
        items.push(Item { id: "steam-dl".into(), group: Group::Caches, label: "Steam's download leftovers".into(), size: dl_size, ticked: true, how: How::Remove, paths: dl, ..Default::default() });
    }
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| h.join(".cache"));
    let mut app_cache: Vec<String> = Vec::new();
    let mut app_cache_size = 0u64;
    let open = open_files(&cache);
    if let Ok(rd) = std::fs::read_dir(&cache) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            // thumbnails are their own row; Hearth's own caches stay (the Store's, Hearth's library pictures)
            if n == "thumbnails" || n.starts_with("hearth") || n.starts_with("nimbus") || n == "fontconfig" {
                continue;
            }
            let p = e.path();
            if open.iter().any(|o| o.starts_with(&p)) {
                continue;
            }
            let sz = size_of(&p, &[]);
            if sz > 0 {
                app_cache_size += sz;
                app_cache.push(p.to_string_lossy().to_string());
            }
        }
    }
    if app_cache_size > 0 {
        items.push(Item { id: "app-caches".into(), group: Group::Caches, label: "App caches (browser, Discord, Spotify…)".into(), size: app_cache_size, ticked: true, how: How::Remove, paths: app_cache, ..Default::default() });
    }
    let debs = size_of(Path::new("/var/cache/apt/archives"), &[]);
    if debs > 64 * 1024 * 1024 {
        items.push(Item { id: "debs".into(), group: Group::Caches, label: "Debian's downloaded packages".into(), size: debs, ticked: true, how: How::Run { argv: vec!["apt-get".into(), "clean".into()], admin: true }, ..Default::default() });
    }
    let unused = flatpak_unused();
    if unused > 0 {
        items.push(Item { id: "flatpak".into(), group: Group::Caches, label: "Unused Flatpak runtimes".into(), size: unused, ticked: true, how: How::Run { argv: vec!["flatpak".into(), "uninstall".into(), "--unused".into(), "--user".into(), "-y".into(), "--noninteractive".into()], admin: false }, ..Default::default() });
    }
    let thumbs = size_of(&cache.join("thumbnails"), &[]);
    if thumbs > 0 {
        items.push(Item { id: "thumbs".into(), group: Group::Caches, label: "Picture thumbnails".into(), size: thumbs, ticked: true, how: How::Remove, paths: vec![cache.join("thumbnails").to_string_lossy().to_string()], ..Default::default() });
    }
    if let Some(j) = out(&["journalctl", "--disk-usage"]) {
        // "Archived and active journals take up 812.0M in the file system."
        let n = j.split_whitespace().find(|w| w.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)).map(human_bytes).unwrap_or(0);
        if n > 128 * 1024 * 1024 {
            items.push(Item { id: "logs".into(), group: Group::Caches, label: "System logs older than 2 weeks (kept for Send logs till then)".into(), size: n, ticked: true, how: How::Run { argv: vec!["journalctl".into(), "--vacuum-time=2weeks".into()], admin: true }, up_to: true, ..Default::default() });
        }
    }

    // ---- the Trash
    let (tsize, tcount, toldest) = trash_status();
    if tcount > 0 {
        let label = if toldest > 0 { format!("{tcount} files, the oldest from {}", day(toldest)) } else { format!("{tcount} files") };
        items.push(Item { id: "trash".into(), group: Group::Trash, label, size: tsize, ticked: true, how: How::EmptyTrash, ..Default::default() });
    }

    // ---- left behind
    let mut nosave: Vec<String> = Vec::new();
    let mut nosave_size = 0u64;
    let mut nosave_n = 0;
    for (id, p) in &prefixes_gone {
        let saves = saves_in(p);
        let size = size_of(p, &[]);
        if saves.is_empty() {
            nosave_size += size;
            nosave_n += 1;
            nosave.push(p.to_string_lossy().to_string());
        } else {
            let when = std::fs::metadata(p).map(|m| mtime(&m)).unwrap_or(0);
            let name = game_name(id);
            items.push(Item { id: format!("prefix-{id}"), group: Group::Left, label: format!("Proton prefix of {name} (last used {}) · has saves", day(when)), size, ticked: false, how: How::Trash, paths: vec![p.to_string_lossy().to_string()], saves, ..Default::default() });
        }
    }
    if nosave_n > 0 {
        items.push(Item { id: "prefixes".into(), group: Group::Left, label: format!("Proton prefixes of {nosave_n} removed game{} · no saves", if nosave_n == 1 { "" } else { "s" }), size: nosave_size, ticked: true, how: How::Trash, paths: nosave, ..Default::default() });
    }
    for (id, name, dir) in removed_store_data() {
        let size = size_of(&dir, &[]);
        if size > 16 * 1024 * 1024 {
            items.push(Item { id: format!("data-{id}"), group: Group::Left, label: format!("{name}'s data (the app isn't here any more)"), size, ticked: false, how: How::Trash, paths: vec![dir.to_string_lossy().to_string()], ..Default::default() });
        }
    }
    let (olds, old_size) = old_store_versions();
    if old_size > 0 {
        items.push(Item { id: "old-versions".into(), group: Group::Left, label: "Old Store app versions kept as a fallback (each app keeps the last one)".into(), size: old_size, ticked: true, how: How::Remove, paths: olds, ..Default::default() });
    }

    // ---- bigger things you decide on
    if let Some(d) = docker_old() {
        items.push(d);
    }
    items.extend(ollama_models());
    let (snaps, snap_size) = bottles_snapshots();
    if snap_size > 0 {
        items.push(Item { id: "bottles".into(), group: Group::Bigger, label: "Bottles snapshots older than 30 days".into(), size: snap_size, ticked: false, how: How::Trash, paths: snaps, ..Default::default() });
    }

    // ---- what fills This PC
    let mut blocks: Vec<Block> = Vec::new();
    let steam_here: u64 = games.iter().filter(|g| on_home(&g.library)).map(|g| g.size).sum();
    let mut gparts: Vec<(String, u64)> = vec![("Steam".into(), steam_here)];
    for (name, dir) in [("Epic", h.join("Games/Heroic")), ("GOG", h.join("Games/GOG")), ("Lutris", h.join("Games/lutris")), ("Beacon", h.join(".local/share/beacon"))] {
        let n = size_of(&dir, &[dir.join("Prefixes")]);
        if n > 0 {
            gparts.push((name.into(), n));
        }
    }
    push_block(&mut blocks, "games", "Games", gparts, "");
    let mut files: Vec<(String, u64)> = Vec::new();
    let known_top = ["Games", "Hearth", "snap"];
    if let Ok(rd) = std::fs::read_dir(&h) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') || known_top.contains(&n.as_str()) || !e.path().is_dir() {
                continue;
            }
            let s = size_of(&e.path(), &[]);
            if s > 0 {
                files.push((n, s));
            }
        }
    }
    push_block(&mut blocks, "files", "Your files", files, "");
    let ai = vec![("Ollama".to_string(), size_of(&h.join(".ollama"), &[])), ("Colibri".to_string(), size_of(&h.join(".local/share/colibri"), &[]) + size_of(&cache.join("huggingface"), &[])), ("Forge".to_string(), size_of(&own_parent().join("forge"), &[]))];
    push_block(&mut blocks, "ai", "AI models", ai, "");
    let apps = vec![("Flatpak".to_string(), size_of(&h.join(".local/share/flatpak"), &[]) + size_of(Path::new("/var/lib/flatpak"), &[])), ("Store".to_string(), size_of(&own_parent().join("parts"), &[])), ("Bottles".to_string(), size_of(&h.join(".local/share/bottles"), &[]) + size_of(&h.join(".var/app/com.usebottles.bottles"), &[]))];
    push_block(&mut blocks, "apps", "Apps", apps, "");
    let caches_total: u64 = items.iter().filter(|i| i.group == Group::Caches).map(|i| i.size).sum();
    push_block(&mut blocks, "caches", "Caches", vec![("can go".into(), caches_total)], "can go");
    let os = size_of(Path::new("/usr"), &[]) + size_of(Path::new("/sysroot/ostree"), &[]);
    push_block(&mut blocks, "os", "Hearth OS", vec![("system".into(), os)], if Path::new("/sysroot/ostree").is_dir() { "this and the last version" } else { "the system" });
    let left: u64 = prefixes_gone.iter().map(|(_, p)| size_of(p, &[])).sum();
    push_block(&mut blocks, "proton", "Proton and Wine", vec![("prefixes".into(), compat_size + size_of(&h.join("Games/Heroic/Prefixes"), &[]))], &if left > 0 { format!("{} left from removed games", hearth_oss_kit_a::size_words(left)) } else { String::new() });
    push_block(&mut blocks, "trash", "Trash", vec![("Trash".into(), tsize)], "can go");
    let this = drives.iter().find(|d| d.name == "This PC").cloned().unwrap_or_default();
    let counted: u64 = blocks.iter().map(|b| b.size).sum();
    let mut other: Vec<(String, u64)> = Vec::new();
    if let Some(j) = items.iter().find(|i| i.id == "logs") {
        other.push(("logs".into(), j.size));
    }
    let docker = size_of(Path::new("/var/lib/docker"), &[]);
    if docker > 0 {
        other.push(("Docker".into(), docker));
    }
    let rest = this.used().saturating_sub(counted + other.iter().map(|x| x.1).sum::<u64>());
    other.push(("…".into(), rest));
    push_block(&mut blocks, "other", "Other", other, "");
    blocks.sort_by_key(|b| std::cmp::Reverse(b.size));

    // ---- big and old files, copies
    let mut skip: Vec<PathBuf> = skip_user.clone();
    skip.extend(libs.iter().cloned());
    for hidden in [".local", ".cache", ".var", ".steam", ".ollama", "Games"] {
        skip.push(h.join(hidden));
    }
    let (big, dups) = walk_big(&h, &skip);

    // ---- history: what grew, when it's full
    let mut things: BTreeMap<String, u64> = BTreeMap::new();
    for g in games.iter().filter(|g| on_home(&g.library)) {
        things.insert(format!("game:{}", g.name), g.size);
    }
    for b in &blocks {
        for (n, s) in &b.parts {
            things.insert(format!("{}:{}", b.id, n), *s);
        }
    }
    let (lately, week_grew, days_left) = history(this.used(), this.free, &things);

    // ---- ideas
    let mut ideas = Vec::new();
    if let Some(other_drive) = drives.iter().filter(|d| d.name != "This PC" && d.writable && !d.kind.contains("USB")).max_by_key(|d| d.free) {
        let mut cands: Vec<&SteamGame> = games.iter().filter(|g| on_home(&g.library) && g.last_played < now().saturating_sub(30 * DAY) && g.size > 5 * GB).collect();
        cands.sort_by_key(|g| std::cmp::Reverse(g.size));
        let pick: Vec<&SteamGame> = cands.into_iter().take(3).collect();
        let frees: u64 = pick.iter().map(|g| g.size).sum();
        if !pick.is_empty() && frees < other_drive.free {
            ideas.push(Idea { title: format!("Move {} game{} to {}", pick.len(), if pick.len() == 1 { "" } else { "s" }, other_drive.name), frees, line: format!("{} has {} free", other_drive.name, hearth_oss_kit_a::size_words(other_drive.free)), what: format!("games:{}", other_drive.mount), ids: pick.iter().map(|g| format!("steam:{}", g.id)).collect() });
        }
    }
    let rec = h.join("Videos/Capture");
    let old_rec: Vec<PathBuf> = std::fs::read_dir(&rec).map(|r| r.flatten().filter(|e| e.metadata().map(|m| mtime(&m) < now().saturating_sub(30 * DAY)).unwrap_or(false)).map(|e| e.path()).collect()).unwrap_or_default();
    let rec_size: u64 = old_rec.iter().map(|p| size_of(p, &[])).sum();
    if rec_size > GB {
        let to: Vec<String> = drives.iter().filter(|d| d.name != "This PC" && d.writable).map(|d| d.name.clone()).collect();
        ideas.push(Idea { title: "Recordings older than 30 days".into(), frees: rec_size, line: if to.is_empty() { "Move them to another drive or to Hearth Storage".into() } else { format!("Move to {}, or to Hearth Storage", to.join(", ")) }, what: format!("folder:{}", rec.display()), ids: old_rec.iter().map(|p| p.to_string_lossy().to_string()).collect() });
    }

    let last: Option<Last> = std::fs::read_to_string(own_dir().join("last.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    Scan { when: now(), device: device_name(), drives, blocks, items, big, dups, lately, week_grew, days_left, ideas, last }
}

fn own_parent() -> PathBuf {
    own_dir().parent().map(Path::to_path_buf).unwrap_or_else(|| home().join(".local/share/hearth"))
}

fn push_block(blocks: &mut Vec<Block>, id: &str, name: &str, mut parts: Vec<(String, u64)>, note: &str) {
    parts.retain(|p| p.1 > 0);
    parts.sort_by_key(|p| std::cmp::Reverse(p.1));
    let size: u64 = parts.iter().map(|p| p.1).sum();
    if size > 0 {
        blocks.push(Block { id: id.into(), name: name.into(), size, parts, note: note.into() });
    }
}

pub fn device_name() -> String {
    let p = |f: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{f}")).unwrap_or_default().trim().to_string();
    let n = p("product_name");
    if n.contains("RC7") {
        return "ROG Xbox Ally".into();
    }
    if n.is_empty() || n.contains("To be filled") || n.contains("System Product") { std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_string() } else { n }
}

/// "Nov 2" for a time.
pub fn day(t: u64) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (y, m, d) = civil(t / DAY);
    let this_year = civil(now() / DAY).0;
    if y == this_year { format!("{} {d}", M[(m - 1) as usize]) } else { format!("{} {y}", M[(m - 1) as usize]) }
}

/// Days since 1970 → (year, month, day).
pub fn civil(days: u64) -> (i64, u32, u32) {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

fn game_name(id: &str) -> String {
    // Hearth's library knows games that were removed (library.json), Steam's own cache sometimes
    let lib = hearth_ui::paths::home().join(".local/share/nimbus/library.json");
    if let Ok(t) = std::fs::read_to_string(lib) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            let want = format!("steam:{id}");
            for g in v["games"].as_array().or(v.as_array()).cloned().unwrap_or_default() {
                if g["id"] == want.as_str() || g["steamApp"].as_u64().map(|x| x.to_string()) == Some(id.to_string()) {
                    if let Some(n) = g["title"].as_str().or(g["name"].as_str()) {
                        return n.to_string();
                    }
                }
            }
        }
    }
    format!("Steam game {id}")
}

/// Store apps whose app is gone but whose data folder stays (~/.local/share/hearth/<id>).
fn removed_store_data() -> Vec<(String, String, PathBuf)> {
    let cat = std::fs::read_to_string("/usr/share/hearth/store/catalog.json").ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let parts = own_parent().join("parts");
    let mut v = Vec::new();
    for a in cat["apps"].as_array().cloned().unwrap_or_default() {
        if a["inImage"] != false {
            continue;
        }
        let (id, part, name) = (a["id"].as_str().unwrap_or(""), a["partId"].as_str().unwrap_or(""), a["name"].as_str().unwrap_or(""));
        if id.is_empty() || part.is_empty() || id == "cleanup" {
            continue;
        }
        let dir = own_parent().join(id);
        if dir.is_dir() && !parts.join(part).join("part.json").exists() {
            v.push((id.to_string(), name.to_string(), dir));
        }
    }
    v
}

/// Store apps' older versions: each part keeps the one in use and the one before it (the fallback).
fn old_store_versions() -> (Vec<String>, u64) {
    let parts = own_parent().join("parts");
    let mut out = Vec::new();
    let mut size = 0u64;
    let Ok(rd) = std::fs::read_dir(&parts) else { return (out, 0) };
    for e in rd.flatten() {
        let cur = std::fs::read_to_string(e.path().join("part.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["version"].as_str().map(str::to_string));
        let Some(cur) = cur else { continue };
        let mut vers: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(e.path()).map(|r| r.flatten().filter(|x| x.path().is_dir()).map(|x| (x.file_name().to_string_lossy().split(['.', '-']).filter_map(|n| n.parse().ok()).collect(), x.path())).collect()).unwrap_or_default();
        vers.sort();
        let cur_key: Vec<u64> = cur.split(['.', '-']).filter_map(|n| n.parse().ok()).collect();
        let older: Vec<&(Vec<u64>, PathBuf)> = vers.iter().filter(|v| v.0 < cur_key).collect();
        // all but the newest older one (the fallback), never the one in use
        for (_, p) in older.iter().rev().skip(1) {
            size += size_of(p, &[]);
            out.push(p.to_string_lossy().to_string());
        }
    }
    (out, size)
}

/// Flatpak runtimes no installed app uses (the size shown; flatpak's own --unused removes exactly those).
fn flatpak_unused() -> u64 {
    let Some(apps) = out(&["flatpak", "list", "--app", "--user", "--columns=runtime"]) else { return 0 };
    let used: HashSet<String> = apps.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let Some(rts) = out(&["flatpak", "list", "--runtime", "--user", "--columns=ref,size"]) else { return 0 };
    let mut n = 0u64;
    for l in rts.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 2 {
            continue;
        }
        let r = f[0].trim();
        // name/arch/branch → name//branch, as an app's runtime column says it
        let parts: Vec<&str> = r.split('/').collect();
        if parts.len() < 3 {
            continue;
        }
        let as_used = format!("{}/{}/{}", parts[0], parts[1], parts[2]);
        let base_used = used.iter().any(|u| {
            let up: Vec<&str> = u.split('/').collect();
            up.first().map(|b| parts[0].starts_with(b)).unwrap_or(false)
        });
        if !used.contains(&as_used) && !base_used {
            n += human_bytes(&f[1].replace('\u{a0}', "").replace(' ', ""));
        }
    }
    n
}

fn docker_old() -> Option<Item> {
    let t = out(&["docker", "image", "ls", "--format", "{{.ID}}\t{{.Size}}\t{{.CreatedSince}}"])?;
    let mut n = 0u64;
    for l in t.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() == 3 && (f[2].contains("months") || f[2].contains("years")) && !f[2].starts_with("2 months") {
            n += human_bytes(f[1]);
        }
    }
    (n > 0).then(|| Item { id: "docker".into(), group: Group::Bigger, label: "Docker images not used in 90 days".into(), size: n, ticked: false, how: How::Run { argv: "docker image prune -a -f --filter until=2160h".split(' ').map(str::to_string).collect(), admin: false }, ..Default::default() })
}

fn ollama_models() -> Vec<Item> {
    let Some(t) = out(&["ollama", "list"]) else { return Vec::new() };
    let mut v = Vec::new();
    for l in t.lines().skip(1) {
        // NAME  ID  SIZE  MODIFIED  ("llama3:70b  786f…  39 GB  3 months ago")
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 5 {
            continue;
        }
        let size = human_bytes(&format!("{}{}", f[2], f[3].trim_end_matches('B')));
        let old = l.contains("months ago") || l.contains("year");
        if old && size > 0 {
            v.push(Item { id: format!("ollama-{}", f[0]), group: Group::Bigger, label: format!("Ollama model not used in 60 days ({})", f[0]), size, ticked: false, how: How::Run { argv: vec!["ollama".into(), "rm".into(), f[0].into()], admin: false }, ..Default::default() });
        }
    }
    v
}

fn bottles_snapshots() -> (Vec<String>, u64) {
    let h = home();
    let mut out = Vec::new();
    let mut n = 0u64;
    let cut = now().saturating_sub(30 * DAY);
    for root in [h.join(".local/share/bottles/bottles"), h.join(".var/app/com.usebottles.bottles/data/bottles/bottles")] {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for b in rd.flatten() {
            let Ok(states) = std::fs::read_dir(b.path().join("states")) else { continue };
            for s in states.flatten() {
                let old = s.metadata().map(|m| mtime(&m) < cut).unwrap_or(false);
                if old && s.path().is_dir() {
                    n += size_of(&s.path(), &[]);
                    out.push(s.path().to_string_lossy().to_string());
                }
            }
        }
    }
    (out, n)
}

// ------------------------------------------------------------------ big files and copies

const BIG_FILE: u64 = 500 * 1024 * 1024;
const BIG_DIR: u64 = 2 * GB;
const DUP_MIN: u64 = 50 * 1024 * 1024;

/// Big files (≥ 500 MB) and big folders (≥ 2 GB, two levels down your folders), and copies of the same file (≥ 50 MB).
pub fn walk_big(root: &Path, skip: &[PathBuf]) -> (Vec<Big>, Vec<Dup>) {
    let mut files: Vec<(PathBuf, u64, u64)> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    while let Some(d) = stack.pop() {
        if skip.iter().any(|s| d.starts_with(s)) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 1_500_000 {
                break;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            let p = e.path();
            if m.is_dir() {
                let n = e.file_name();
                let n = n.to_string_lossy();
                // hidden folders under your own folders are apps' (.git, node_modules stay as whole folders below)
                if !(n.starts_with('.') && d == root) {
                    stack.push(p);
                }
            } else if m.len() >= DUP_MIN {
                files.push((p, m.len(), atime(&m)));
            }
        }
    }
    let mut big: Vec<Big> = files.iter().filter(|f| f.1 >= BIG_FILE).map(|f| Big { path: f.0.to_string_lossy().to_string(), size: f.1, opened: f.2, is_dir: false, files: 1 }).collect();
    // folders two levels down (~/Projects/<x>, ~/Videos/Capture/<x>) big as a whole
    if let Ok(top) = std::fs::read_dir(root) {
        for t in top.flatten() {
            if t.file_name().to_string_lossy().starts_with('.') || !t.path().is_dir() || skip.iter().any(|s| t.path().starts_with(s)) {
                continue;
            }
            let Ok(sub) = std::fs::read_dir(t.path()) else { continue };
            for s in sub.flatten() {
                let p = s.path();
                if !p.is_dir() || skip.iter().any(|x| p.starts_with(x)) {
                    continue;
                }
                let (size, opened, n) = dir_stats(&p);
                if size >= BIG_DIR {
                    // its own big files are shown inside it
                    big.retain(|b| !Path::new(&b.path).starts_with(&p));
                    big.push(Big { path: p.to_string_lossy().to_string(), size, opened, is_dir: true, files: n });
                }
            }
        }
    }
    big.sort_by_key(|b| std::cmp::Reverse(b.size));
    big.truncate(200);
    (big, dups(&files))
}

fn dir_stats(p: &Path) -> (u64, u64, u64) {
    let (mut size, mut newest, mut n) = (0u64, 0u64, 0u64);
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else {
                size += m.len();
                newest = newest.max(atime(&m));
                n += 1;
            }
        }
    }
    (size, newest, n)
}

fn hash_file(p: &Path, limit: Option<u64>) -> Option<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = limit.unwrap_or(u64::MAX);
    while left > 0 {
        let take = left.min(buf.len() as u64) as usize;
        let n = f.read(&mut buf[..take]).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        left -= n as u64;
    }
    Some(h.finalize().into())
}

/// Same size, then the same first 1 MB, then the same bytes all through (SHA-256 of the whole file).
fn dups(files: &[(PathBuf, u64, u64)]) -> Vec<Dup> {
    use std::os::unix::fs::MetadataExt;
    let mut by_size: BTreeMap<u64, Vec<&PathBuf>> = BTreeMap::new();
    for f in files {
        by_size.entry(f.1).or_default().push(&f.0);
    }
    let mut out = Vec::new();
    for (size, ps) in by_size.into_iter().rev() {
        if ps.len() < 2 {
            continue;
        }
        // hard links of one file aren't copies
        let mut inos: HashSet<(u64, u64)> = HashSet::new();
        let ps: Vec<&PathBuf> = ps.into_iter().filter(|p| std::fs::metadata(p).map(|m| inos.insert((m.dev(), m.ino()))).unwrap_or(false)).collect();
        let mut by_head: HashMap<[u8; 32], Vec<&PathBuf>> = HashMap::new();
        for p in ps {
            if let Some(h) = hash_file(p, Some(1 << 20)) {
                by_head.entry(h).or_default().push(p);
            }
        }
        for (_, ps) in by_head {
            if ps.len() < 2 {
                continue;
            }
            let mut by_all: HashMap<[u8; 32], Vec<&PathBuf>> = HashMap::new();
            for p in ps {
                if let Some(h) = hash_file(p, None) {
                    by_all.entry(h).or_default().push(p);
                }
            }
            for (_, mut ps) in by_all {
                if ps.len() < 2 {
                    continue;
                }
                // keep: not in Downloads, then the shortest path, then the oldest
                ps.sort_by_key(|p| (p.to_string_lossy().contains("/Downloads/"), p.components().count(), std::fs::metadata(p).map(|m| mtime(&m)).unwrap_or(0)));
                let keep = ps[0].to_string_lossy().to_string();
                let name = ps[0].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let link = [".gguf", ".safetensors", ".bin", ".ckpt", ".pt", ".onnx"].iter().any(|e| name.ends_with(e));
                out.push(Dup { name, size, keep, others: ps[1..].iter().map(|p| p.to_string_lossy().to_string()).collect(), link });
            }
        }
    }
    out.sort_by_key(|d| std::cmp::Reverse(d.size * d.others.len() as u64));
    out.truncate(40);
    out
}

// ------------------------------------------------------------------ history

/// Keeps one record a day (history.json: used, free, and each thing's size) and says what grew in the last 7 days,
/// how much more is used, and in how many days the drive is full at that rate.
pub fn history(used: u64, free: u64, things: &BTreeMap<String, u64>) -> (Vec<Lately>, u64, u64) {
    let f = own_dir().join("history.json");
    let mut h: Vec<serde_json::Value> = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let today = now() / DAY;
    h.retain(|r| r["day"].as_u64().map(|d| d + 60 > today).unwrap_or(false));
    h.retain(|r| r["day"].as_u64() != Some(today));
    h.push(serde_json::json!({"day": today, "used": used, "free": free, "things": things}));
    let _ = std::fs::create_dir_all(own_dir());
    let _ = hearth_ui::settings_file::write_text(&f, &serde_json::to_string(&h).unwrap_or_default());
    lately_from(&h, today)
}

pub fn lately_from(h: &[serde_json::Value], today: u64) -> (Vec<Lately>, u64, u64) {
    let week = h.iter().filter(|r| r["day"].as_u64().map(|d| d + 7 >= today).unwrap_or(false)).min_by_key(|r| r["day"].as_u64().unwrap_or(0));
    let Some(week) = week else { return (Vec::new(), 0, 0) };
    let Some(now_r) = h.iter().max_by_key(|r| r["day"].as_u64().unwrap_or(0)) else { return (Vec::new(), 0, 0) };
    let grew = now_r["used"].as_u64().unwrap_or(0).saturating_sub(week["used"].as_u64().unwrap_or(0));
    let days = now_r["day"].as_u64().unwrap_or(0).saturating_sub(week["day"].as_u64().unwrap_or(0)).max(1);
    let rate = grew / days;
    let free = now_r["free"].as_u64().unwrap_or(0);
    let days_left = if rate > 0 { free / rate } else { 0 };
    let mut lately: Vec<Lately> = Vec::new();
    if let (Some(a), Some(b)) = (week["things"].as_object(), now_r["things"].as_object()) {
        for (k, v) in b {
            let was = a.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
            let is = v.as_u64().unwrap_or(0);
            if is > was + 512 * 1024 * 1024 {
                let (kind, name) = k.split_once(':').unwrap_or(("", k.as_str()));
                let name = match kind {
                    "game" if was > 0 => format!("{name} update"),
                    "ai" => format!("A new {name} model"),
                    "caches" => "Shader caches".into(),
                    _ => name.to_string(),
                };
                lately.push(Lately { mark: name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase(), name, grew: is - was });
            }
        }
    }
    lately.sort_by_key(|l| std::cmp::Reverse(l.grew));
    lately.truncate(4);
    (lately, grew, days_left)
}

#[allow(dead_code)]
pub fn age(t: u64) -> Duration {
    Duration::from_secs(now().saturating_sub(t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_in_words_read_back() {
        assert_eq!(human_bytes("1.5G"), (1.5 * GB as f64) as u64);
        assert_eq!(human_bytes("812.0M"), (812.0 * 1024.0 * 1024.0) as u64);
        assert_eq!(human_bytes("39GB"), 39 * GB);
        assert_eq!(human_bytes("nothing"), 0);
    }

    #[test]
    fn days_are_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_423), (2025, 12, 1));
    }

    #[test]
    fn copies_are_the_same_bytes_and_one_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let big = vec![7u8; (DUP_MIN + 10) as usize];
        std::fs::create_dir_all(t.path().join("Downloads")).unwrap();
        std::fs::create_dir_all(t.path().join("Pictures")).unwrap();
        std::fs::write(t.path().join("Downloads/a.mov"), &big).unwrap();
        std::fs::write(t.path().join("Pictures/a.mov"), &big).unwrap();
        let mut other = big.clone();
        *other.last_mut().unwrap() = 8;
        std::fs::write(t.path().join("Pictures/b.mov"), &other).unwrap();
        let (_, d) = walk_big(t.path(), &[]);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].keep.ends_with("Pictures/a.mov"));
        assert_eq!(d[0].others.len(), 1);
        assert!(d[0].others[0].ends_with("Downloads/a.mov"));
    }

    #[test]
    fn a_prefix_with_saves_says_so() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("1245620");
        std::fs::create_dir_all(p.join("pfx/drive_c/users/steamuser/AppData/Roaming/Microsoft")).unwrap();
        assert!(saves_in(&p).is_empty());
        std::fs::create_dir_all(p.join("pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing")).unwrap();
        std::fs::write(p.join("pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing/ER0000.sl2"), b"save").unwrap();
        assert_eq!(saves_in(&p).len(), 1);
    }

    #[test]
    fn what_grew_this_week() {
        let d = 20_000u64;
        let h = vec![
            serde_json::json!({"day": d - 7, "used": 100 * GB, "free": 100 * GB, "things": {"game:Cyberpunk 2077": 60 * GB, "ai:Ollama": 10 * GB}}),
            serde_json::json!({"day": d, "used": 170 * GB, "free": 30 * GB, "things": {"game:Cyberpunk 2077": 98 * GB, "ai:Ollama": 29 * GB}}),
        ];
        let (l, grew, left) = lately_from(&h, d);
        assert_eq!(grew, 70 * GB);
        assert_eq!(left, 3);
        assert_eq!(l[0].name, "Cyberpunk 2077 update");
        assert_eq!(l[1].name, "A new Ollama model");
    }
}
