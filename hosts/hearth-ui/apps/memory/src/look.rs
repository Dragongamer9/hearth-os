//! What this device's memory is doing, read without root from /proc and /sys (and nvidia-smi on an Nvidia PC): the
//! RAM, the graphics card's own memory or the shared memory of a handheld, how fast each way is, your other devices
//! (Hearth Link's `hearth-device-status devices`) and the games told the real amount (games.rs). Only reads.
//!
//! HEARTH_MEMORY_FIXTURE=<file.json>: a whole Look from that file (the CI pictures; nothing on the PC is read).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const GB: u64 = 1024 * 1024 * 1024;
const KB: u64 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Kind {
    /// a graphics card with its own memory (board 01)
    #[default]
    Card,
    /// one memory for the processor and the graphics: handhelds and built-in graphics (board 02)
    Shared,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Ram {
    pub total: u64,
    /// programs, games and the desktop
    pub apps: u64,
    /// files kept in memory, given back whenever it's needed
    pub cache: u64,
    /// the card's overflow kept in RAM (an AMD card's GTT; Nvidia's driver doesn't say)
    pub lent: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Card {
    pub name: String,
    pub vendor: String,
    pub total: u64,
    pub used: u64,
    pub games: u64,
    pub desktop: u64,
    /// the RAM's overflow kept on the card (Hearth Memory's helper, when it's on)
    pub lent: u64,
    /// the card's overflow in RAM is known (AMD); false: Nvidia's driver doesn't report it
    pub knows_overflow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shared {
    pub gpu: String,
    /// the BIOS's slice that games mistake for the VRAM
    pub bios: u64,
    pub graphics: u64,
    pub processor: u64,
    pub cache: u64,
    pub free: u64,
    /// how much graphics may use now (the BIOS slice plus Linux's limit)
    pub limit: u64,
    /// Linux's own limit when nothing sets it (half the memory)
    pub linux_limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Speed {
    pub what: String,
    pub how: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Event {
    pub title: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub letters: String,
    /// "RTX 5070 · its own 12 GB", "built-in Radeon · shared 16 GB"
    pub sub: String,
    pub own_card: bool,
    pub ram: u64,
    pub ram_used: u64,
    pub vram: u64,
    pub this: bool,
    pub online: bool,
    /// Wi-Fi 6E, 2.5 Gb Ethernet, Wi-Fi 6 · at work, through Tailscale
    pub link: String,
    /// "home server", "this device"
    pub role: String,
    /// LENDING, BORROWING or ""
    pub doing: String,
    /// what it lends, or the caches it keeps on another device
    pub note: String,
    pub lent: u64,
    /// "up to 10 of 16 GB", "the card and RAM lend"
    pub every: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Game {
    pub appid: String,
    pub name: String,
    pub letters: String,
    pub exe: String,
    pub before: String,
    pub now: String,
    pub fixed: bool,
    pub fine: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct NetItem {
    pub name: String,
    pub size: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LinkNow {
    pub to: String,
    pub speed: String,
    pub rtt: String,
    pub faster: String,
    pub slower: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Heavy {
    pub letters: String,
    pub name: String,
    pub line: String,
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Helper {
    /// Hearth Memory's helper (the card as overflow for the RAM) is on the system
    pub installed: bool,
    pub on: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Look {
    pub when: u64,
    pub device: String,
    pub kind: Kind,
    pub ram: Ram,
    pub card: Option<Card>,
    pub shared: Option<Shared>,
    /// the card's own memory, the PC's RAM, through the card's slot, the SSD (swap)
    pub speeds: Vec<Speed>,
    pub slot: String,
    pub ram_to_card: u64,
    pub card_to_ram: u64,
    pub events: Vec<Event>,
    pub devices: Vec<Device>,
    pub games: Vec<Game>,
    pub running: String,
    pub link_now: Option<LinkNow>,
    pub net: Vec<NetItem>,
    pub heavy: Vec<Heavy>,
    pub lan: Vec<Speed>,
    pub helper: Helper,
    /// this Hearth OS can set the graphics limit (a start-up setting): hearth-admin memory-limit
    pub limit_support: bool,
    /// the last 10 minutes, when a fixture gives them (RAM → card, card → RAM, in GB)
    pub history: Vec<(f32, f32)>,
    /// Hearth Memory's root helper's own status (system.rs; hearth-memory-root status), read live
    pub sys: serde_json::Value,
    /// the helper is on the system / older than this app's copy
    pub sys_installed: bool,
    pub sys_outdated: bool,
    /// Nvidia's driver version ("595.58"), when it's Nvidia's
    pub nvidia_driver: String,
    /// Hearth Link's memory.status (link.rs): Null when it hasn't answered
    pub hl: serde_json::Value,
}

impl Look {
    /// Why a part can't work on this device, in words ("" when it can): from the helper's live checks.
    pub fn card_why(&self) -> String {
        if self.sys["card"]["supported"] == true {
            String::new()
        } else {
            self.sys["card"]["why"].as_str().unwrap_or("Hearth Memory couldn't check this device's graphics card.").to_string()
        }
    }
    pub fn limit_why(&self) -> String {
        if self.sys["limit"]["supported"] == true {
            String::new()
        } else {
            self.sys["limit"]["why"].as_str().unwrap_or("Hearth Memory couldn't check how much the graphics may use here.").to_string()
        }
    }
    /// The card tier turned itself off: why (one tap turns it back on).
    pub fn card_paused(&self) -> String {
        self.sys["card"]["paused"].as_str().unwrap_or("").to_string()
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn home() -> PathBuf {
    hearth_oss_kit_a::home()
}

fn read(p: impl AsRef<Path>) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

fn read_u64(p: impl AsRef<Path>) -> u64 {
    read(p).trim().parse().unwrap_or(0)
}

fn sys() -> PathBuf {
    std::env::var_os("HEARTH_SYS").map(PathBuf::from).unwrap_or_else(|| "/sys".into())
}

fn proc_() -> PathBuf {
    std::env::var_os("HEARTH_PROC").map(PathBuf::from).unwrap_or_else(|| "/proc".into())
}

/// /proc/meminfo in bytes.
pub fn meminfo(text: &str) -> std::collections::HashMap<String, u64> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            let n: u64 = v.split_whitespace().next()?.parse().ok()?;
            Some((k.trim().to_string(), n * KB))
        })
        .collect()
}

pub fn letters(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let s: String = match words.len() {
        0 => "?".into(),
        1 => words[0].chars().take(2).collect(),
        _ => words.iter().take(2).filter_map(|w| w.chars().next()).collect(),
    };
    s.to_uppercase()
}

/// A card's memory speed by its name (makers' figures); None when it isn't known.
pub fn card_bandwidth(name: &str) -> Option<u32> {
    const T: &[(&str, u32)] = &[
        ("5090", 1792), ("5080", 960), ("5070 Ti", 896), ("5070", 672), ("5060 Ti", 448), ("5060", 448),
        ("4090", 1008), ("4080", 717), ("4070 Ti", 504), ("4070", 504), ("4060 Ti", 288), ("4060", 272),
        ("3090", 936), ("3080", 760), ("3070", 448), ("3060 Ti", 448), ("3060", 360), ("2080", 448), ("2070", 448), ("2060", 336),
        ("9070 XT", 640), ("9070", 640), ("9060 XT", 320), ("7900 XTX", 960), ("7900 XT", 800), ("7800 XT", 624), ("7700 XT", 432), ("7600", 288),
        ("6950 XT", 576), ("6900 XT", 512), ("6800 XT", 512), ("6800", 512), ("6700 XT", 384), ("6600", 224),
        ("A770", 560), ("A750", 512), ("B580", 456), ("B570", 380),
    ];
    T.iter().find(|(k, _)| name.contains(k)).map(|x| x.1)
}

/// A PCIe link's speed in GB/s, as it really goes (about 87% of the line rate): "16.0 GT/s PCIe" and a width.
pub fn link_gbs(speed: &str, width: u32) -> f64 {
    let gt: f64 = speed.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
    let enc = if gt >= 8.0 { 128.0 / 130.0 } else { 0.8 };
    gt * width as f64 * enc / 8.0 * 0.87
}

fn pcie_gen_gt(gen: u32) -> &'static str {
    match gen {
        1 => "2.5",
        2 => "5.0",
        3 => "8.0",
        4 => "16.0",
        5 => "32.0",
        _ => "64.0",
    }
}

fn pci_link(dev: &Path) -> Option<f64> {
    let s = read(dev.join("current_link_speed"));
    let w: u32 = read(dev.join("current_link_width")).trim().parse().ok()?;
    let g = link_gbs(s.trim(), w);
    (g > 0.0).then_some(g)
}

fn approx(gbs: f64) -> String {
    if gbs >= 100.0 { format!("~{:.0} GB/s", (gbs / 10.0).round() * 10.0) } else { format!("~{:.0} GB/s", gbs.round()) }
}

#[derive(Debug, Clone, Default)]
pub struct Gpu {
    pub vendor: String,
    pub name: String,
    pub dev: PathBuf,
    pub vram_total: u64,
    pub vram_used: u64,
    pub gtt_total: u64,
    pub gtt_used: u64,
    pub integrated: bool,
}

fn vendor_of(id: &str) -> &'static str {
    match id.trim() {
        "0x10de" => "nvidia",
        "0x1002" => "amd",
        "0x8086" => "intel",
        _ => "",
    }
}

/// The graphics on this device, from /sys/class/drm (and nvidia-smi for Nvidia's numbers).
pub fn gpus() -> Vec<Gpu> {
    let mut out = Vec::new();
    let drm = sys().join("class/drm");
    let mut names: Vec<String> = std::fs::read_dir(&drm).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("card") && !n.contains('-')).collect();
    names.sort();
    let smi = nvidia_smi();
    let mut ni = 0;
    for n in names {
        let dev = drm.join(&n).join("device");
        let v = vendor_of(&read(dev.join("vendor")));
        if v.is_empty() {
            continue;
        }
        let mut g = Gpu { vendor: v.into(), dev: dev.clone(), ..Default::default() };
        match v {
            "amd" => {
                g.vram_total = read_u64(dev.join("mem_info_vram_total"));
                g.vram_used = read_u64(dev.join("mem_info_vram_used"));
                g.gtt_total = read_u64(dev.join("mem_info_gtt_total"));
                g.gtt_used = read_u64(dev.join("mem_info_gtt_used"));
                // a card has its memory's maker; built-in graphics only has the BIOS's slice
                g.integrated = !dev.join("mem_info_vram_vendor").exists() || g.vram_total <= 2 * GB;
                g.name = if g.integrated { "built-in Radeon".into() } else { amd_name(&dev) };
            }
            "intel" => {
                g.integrated = !dev.join("mem_info_vram_total").exists() && read(dev.join("class")).trim().starts_with("0x0300") && !read(dev.join("device")).is_empty() && !is_arc(&dev);
                g.name = if g.integrated { "Intel graphics".into() } else { "Intel Arc".into() };
            }
            _ => {
                if let Some(s) = smi.get(ni) {
                    g.name = s.0.clone();
                    g.vram_total = s.1;
                    g.vram_used = s.2;
                }
                ni += 1;
            }
        }
        out.push(g);
    }
    out
}

fn is_arc(dev: &Path) -> bool {
    // Arc cards sit behind their own bridge with a wide link; built-in graphics is on the processor's own bus
    read(dev.join("current_link_width")).trim().parse::<u32>().map(|w| w >= 8).unwrap_or(false)
}

fn amd_name(dev: &Path) -> String {
    let id = read(dev.join("device"));
    let n = match id.trim() {
        "0x7550" => "RX 9070",
        "0x744c" => "RX 7900",
        "0x747e" => "RX 7800 XT",
        "0x7480" => "RX 7600",
        "0x73bf" => "RX 6800",
        "0x73df" => "RX 6700 XT",
        "0x73ff" => "RX 6600",
        _ => "Radeon card",
    };
    n.into()
}

/// nvidia-smi: (name, total, used) for each card, in bytes.
fn nvidia_smi() -> Vec<(String, u64, u64)> {
    let o = std::process::Command::new("nvidia-smi").args(["--query-gpu=name,memory.total,memory.used", "--format=csv,noheader,nounits"]).output();
    let Ok(o) = o else { return Vec::new() };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            (f.len() >= 3).then(|| (f[0].replace("NVIDIA GeForce ", "").replace("NVIDIA ", ""), f[1].parse::<u64>().unwrap_or(0) * 1024 * 1024, f[2].parse::<u64>().unwrap_or(0) * 1024 * 1024))
        })
        .collect()
}

/// What each program keeps on an Nvidia card (nvidia-smi's own table): the desktop's programs and everything else.
pub fn nvidia_split(table: &str) -> (u64, u64) {
    const DESKTOP: &[&str] = &["firebox", "labwc", "Xwayland", "mantel", "quickshell", "steamwebhelper", "hearth-", "firefox", "kwin", "gnome-shell", "Xorg", "electron", "chrome"];
    let (mut desk, mut games) = (0u64, 0u64);
    for l in table.lines() {
        let l = l.trim().trim_matches('|').trim();
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 5 || !f.last().map(|x| x.ends_with("MiB")).unwrap_or(false) {
            continue;
        }
        if !(f.contains(&"G") || f.contains(&"C") || f.contains(&"C+G")) {
            continue;
        }
        let mb: u64 = f.last().unwrap().trim_end_matches("MiB").parse().unwrap_or(0);
        let name = f[f.len() - 2];
        if DESKTOP.iter().any(|d| name.contains(d)) {
            desk += mb * 1024 * 1024;
        } else {
            games += mb * 1024 * 1024;
        }
    }
    (games, desk)
}

/// The drive the swap or the system is on: its link (NVMe), else a plain SATA figure.
fn ssd_speed() -> String {
    for n in std::fs::read_dir(sys().join("block")).into_iter().flatten().flatten() {
        let name = n.file_name().to_string_lossy().to_string();
        if name.starts_with("nvme") {
            if let Some(g) = pci_link(&n.path().join("device/device")) {
                return format!("~{:.0} GB/s", g.max(1.0));
            }
            return "~3 GB/s".into();
        }
    }
    "~0.5 GB/s".into()
}

/// RAM speed, measured once (a few threads reading 64 MB each) and kept in Hearth Memory's own notes; never while
/// memory is short.
fn ram_speed(avail: u64) -> Option<f64> {
    let f = state_dir().join("ram-speed.json");
    if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<f64>().ok()) {
        return Some(v);
    }
    if avail < 4 * GB || std::env::var_os("HEARTH_MEMORY_FIXTURE").is_some() {
        return None;
    }
    let threads = std::thread::available_parallelism().map(|n| n.get().min(8)).unwrap_or(4);
    let words = 8 * 1024 * 1024; // 64 MB of u64
    let start = std::time::Instant::now();
    let hs: Vec<_> = (0..threads)
        .map(|_| {
            std::thread::spawn(move || {
                let v: Vec<u64> = (0..words as u64).collect();
                let mut s = 0u64;
                for _ in 0..4 {
                    for x in v.iter() {
                        s = s.wrapping_add(*x);
                    }
                }
                std::hint::black_box(s)
            })
        })
        .collect();
    for h in hs {
        let _ = h.join();
    }
    let secs = start.elapsed().as_secs_f64();
    // each thread wrote its 64 MB once and read it four times
    let gbs = (threads as f64 * 64.0 * 5.0 / 1024.0) / secs.max(0.001);
    let _ = std::fs::create_dir_all(state_dir());
    let _ = hearth_ui::settings_file::write_text(&f, &format!("{gbs:.1}"));
    Some(gbs)
}

pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state")).join("hearth-memory")
}

fn hostname() -> String {
    let n = read("/etc/hostname").trim().to_string();
    if !n.is_empty() {
        return n;
    }
    read(proc_().join("sys/kernel/hostname")).trim().to_string()
}

/// The device's own name for people: its model when it's a handheld (DMI), else its name.
fn device_name() -> String {
    let model = read(sys().join("class/dmi/id/product_name")).trim().to_string();
    let known = [("RC71L", "ROG Ally"), ("RC72L", "ROG Ally X"), ("RC73", "ROG Xbox Ally"), ("83E1", "Legion Go"), ("83L3", "Legion Go S"), ("Jupiter", "Steam Deck"), ("Galileo", "Steam Deck OLED")];
    for (k, v) in known {
        if model.contains(k) {
            return v.into();
        }
    }
    hostname()
}

/// The game running now (Steam's reaper), by its name in Steam's manifests.
pub fn running_game() -> String {
    for e in std::fs::read_dir(proc_()).into_iter().flatten().flatten() {
        let cmd = read(e.path().join("cmdline"));
        if !cmd.contains("reaper") || !cmd.contains("SteamLaunch") {
            continue;
        }
        if let Some(id) = cmd.split('\0').find_map(|a| a.strip_prefix("AppId=")) {
            if let Some(n) = crate::games::steam_name(id) {
                return n;
            }
        }
    }
    String::new()
}

/// Hearth Memory's helper (system.rs): is it there, is the card tier on, and how much of the RAM's overflow is on the
/// card now (its swap device in /proc/swaps, as the helper reads it).
fn helper(sys: &serde_json::Value) -> (Helper, u64) {
    let c = &sys["card"];
    let note = if let Some(p) = c["paused"].as_str().filter(|p| !p.is_empty()) {
        format!("Turned itself off: {p}")
    } else if let Some(w) = c["waiting"].as_str().filter(|w| !w.is_empty()) {
        format!("Waiting: {w}")
    } else {
        String::new()
    };
    (Helper { installed: crate::system::installed(), on: c["running"] == true, note }, c["used"].as_u64().unwrap_or(0))
}

/// Your other devices, as Settings › Hearth Link › Your devices knows them (hearth-device-status devices).
fn devices(this: &Device) -> Vec<Device> {
    let mut out = vec![this.clone()];
    let bin = std::env::var("HEARTH_DEVICE_STATUS").unwrap_or_else(|_| "/usr/share/nimbus/desktop/shell/hearth-device-status".into());
    if !Path::new(&bin).exists() {
        return out;
    }
    let o = std::process::Command::new(&bin).arg("devices").output();
    let v: serde_json::Value = o.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
    let list = v.get("devices").and_then(|x| x.as_array()).or_else(|| v.as_array()).cloned().unwrap_or_default();
    for d in list {
        if d["relation"].as_str().map(|r| r != "mine").unwrap_or(false) {
            continue;
        }
        let st = if d["status"].is_object() { &d["status"] } else { &d };
        let name = d["name"].as_str().or_else(|| st["name"].as_str()).unwrap_or("A device").to_string();
        let ram = (st["ram"]["total"].as_f64().unwrap_or(0.0) * GB as f64) as u64;
        let used = (st["ram"]["used"].as_f64().unwrap_or(0.0) * GB as f64) as u64;
        let vendor = st["gpu"]["vendor"].as_str().unwrap_or("").to_lowercase();
        let vram = st["gpu"]["vramTotal"].as_u64().unwrap_or(0) * 1024 * 1024;
        let own = vendor == "nvidia" || (vram > 4 * GB);
        let sub = if own { format!("{} · its own {}", st["gpu"]["name"].as_str().unwrap_or(if vendor == "nvidia" { "Nvidia card" } else { "graphics card" }), gbw(vram)) } else { format!("built-in {} · shared {}", if vendor == "intel" { "Intel" } else { "Radeon" }, gbw(ram)) };
        out.push(Device {
            id: d["id"].as_str().unwrap_or(&name).into(),
            letters: letters(&name),
            name,
            sub,
            own_card: own,
            ram,
            ram_used: used,
            vram,
            online: d["online"].as_bool().unwrap_or(false),
            link: d["route"].as_str().unwrap_or("").into(),
            every: if own { "the card and RAM lend".into() } else { format!("up to {} of {}", gbw(ram.saturating_sub(if ram <= 8 * GB { 5 * GB } else { 6 * GB })), gbw(ram)) },
            ..Default::default()
        });
    }
    out
}

pub fn gbw(b: u64) -> String {
    let g = b as f64 / GB as f64;
    if g >= 10.0 || (g - g.round()).abs() < 0.05 { format!("{:.0} GB", g.round()) } else { format!("{g:.1} GB") }
}

/// One look at everything (off the window's thread).
pub fn look() -> Look {
    if let Some(f) = std::env::var_os("HEARTH_MEMORY_FIXTURE") {
        let mut l: Look = std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        l.when = now();
        return l;
    }
    let mi = meminfo(&read(proc_().join("meminfo")));
    let g = |k: &str| mi.get(k).copied().unwrap_or(0);
    let total = g("MemTotal");
    let cache = (g("Cached") + g("Buffers") + g("SReclaimable")).saturating_sub(g("Shmem"));
    let free = g("MemFree");
    let gpus = gpus();
    let card = gpus.iter().find(|x| !x.integrated && x.vram_total > 0).cloned();
    let igpu = gpus.iter().find(|x| x.integrated).cloned();
    let sys = crate::system::status();
    let (helper, on_card) = helper(&sys);
    let mut l = Look {
        when: now(),
        device: device_name(),
        helper,
        limit_support: sys["limit"]["supported"] == true,
        running: running_game(),
        sys_installed: crate::system::installed(),
        sys_outdated: crate::system::outdated(),
        nvidia_driver: sys["nvidiaDriver"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    };
    let mut speeds = Vec::new();
    if let Some(c) = card {
        l.kind = Kind::Card;
        let lent = c.gtt_used;
        let (games, desk) = if c.vendor == "nvidia" {
            let o = std::process::Command::new("nvidia-smi").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            nvidia_split(&o)
        } else {
            (c.vram_used.saturating_sub(c.vram_used / 10), c.vram_used / 10)
        };
        l.ram = Ram { total, apps: total.saturating_sub(free + cache + lent), cache, lent, free };
        l.card_to_ram = lent;
        l.ram_to_card = on_card;
        l.card = Some(Card { name: c.name.clone(), vendor: c.vendor.clone(), total: c.vram_total, used: c.vram_used, games, desktop: desk, lent: on_card, knows_overflow: c.vendor == "amd" });
        speeds.push(Speed { what: "Card's own memory".into(), how: card_bandwidth(&c.name).map(|b| format!("{b} GB/s")).unwrap_or_else(|| "—".into()) });
        speeds.push(Speed { what: "The PC's RAM".into(), how: ram_speed(g("MemAvailable")).map(approx).unwrap_or_else(|| "—".into()) });
        let slot = if c.vendor == "nvidia" { nvidia_link() } else { pci_link(&c.dev) };
        l.slot = slot.map(|s| format!("{:.0}", s)).unwrap_or_default();
        speeds.push(Speed { what: "Through the card's slot".into(), how: slot.map(approx).unwrap_or_else(|| "—".into()) });
    } else {
        l.kind = Kind::Shared;
        let mut i = igpu.unwrap_or_default();
        if i.name.is_empty() {
            i.name = "built-in graphics".into();
        }
        let graphics = i.vram_used + i.gtt_used;
        l.ram = Ram { total, apps: total.saturating_sub(free + cache), cache, lent: 0, free };
        l.shared = Some(Shared {
            gpu: i.name.clone(),
            bios: i.vram_total,
            graphics,
            processor: total.saturating_sub(free + cache + graphics + i.vram_total.saturating_sub(i.vram_used)),
            cache,
            free,
            limit: i.vram_total + i.gtt_total,
            linux_limit: total / 2,
        });
        speeds.push(Speed { what: "The shared memory".into(), how: ram_speed(g("MemAvailable")).map(approx).unwrap_or_else(|| "—".into()) });
    }
    speeds.push(Speed { what: "The SSD (swap)".into(), how: ssd_speed() });
    l.speeds = speeds;
    let me = Device {
        id: "this".into(),
        name: hostname(),
        letters: letters(&hostname()),
        sub: match (&l.card, &l.shared) {
            (Some(c), _) => format!("{} · its own {}", c.name, gbw(c.total)),
            (_, Some(s)) => format!("{} · shared {}", s.gpu, gbw(total)),
            _ => String::new(),
        },
        own_card: l.card.is_some(),
        ram: total,
        ram_used: total.saturating_sub(g("MemAvailable")),
        vram: l.card.as_ref().map(|c| c.total).unwrap_or(0),
        this: true,
        online: true,
        role: "this device".into(),
        every: if l.card.is_some() { "the card and RAM lend".into() } else { format!("up to {} of {}", gbw(total.saturating_sub(if total <= 8 * GB { 5 * GB } else { 6 * GB })), gbw(total)) },
        ..Default::default()
    };
    l.devices = devices(&me);
    let hl = crate::link::status();
    apply_link(&mut l, &hl);
    l.hl = hl;
    if l.kind == Kind::Shared {
        l.games = crate::games::list(l.shared.as_ref().map(|s| (s.bios, s.limit)).unwrap_or((0, 0)));
    }
    l.events = what_happened(&l, &sys);
    l.sys = sys;
    l.lan = vec![
        Speed { what: "RAM in the device".into(), how: "60,000+ MB/s".into() },
        Speed { what: "The device's own SSD".into(), how: "3,000–7,000 MB/s".into() },
        Speed { what: "2.5 Gb Ethernet".into(), how: "~290 MB/s".into() },
        Speed { what: "Wi-Fi".into(), how: "~50–150 MB/s".into() },
        Speed { what: "A microSD card".into(), how: "~100 MB/s".into() },
    ];
    l
}

/// "What happened": a game that wanted more than the card has (AMD's driver says how much went to RAM; its frames a
/// second from MangoHud's log when one is being written), each AI model split across the card and the RAM (Ollama's own
/// /api/ps), and what Hearth Memory's helper did (the card given back first, a limit that didn't start...). Newest first.
pub fn what_happened(l: &Look, sys: &serde_json::Value) -> Vec<Event> {
    let mut out = Vec::new();
    if let (Some(c), false) = (&l.card, l.running.is_empty()) {
        if c.knows_overflow && l.card_to_ram > GB / 4 {
            let fps = mangohud_now(&mangohud_folder(&home())).map(|x| format!(" It's running at {:.0} fps.", x.1)).unwrap_or_else(|| " (Its frames a second show here while Hearth Overlay keeps a log.)".to_string());
            out.push(Event {
                title: format!("{} wanted more than the card has", l.running),
                line: format!("{} of its graphics memory went to RAM instead of it stuttering or closing.{fps} When a game starts, the card gets its own memory back first.", gbw(l.card_to_ram)),
            });
        }
    }
    for (name, size, vram) in ai_splits() {
        if vram < size && vram > 0 {
            out.push(Event { title: format!("An AI model split across both: {name}"), line: format!("{} on the card and {} in RAM, so it runs although it's bigger than the card.", gbw(vram), gbw(size - vram)) });
        }
    }
    for e in sys["events"].as_array().cloned().unwrap_or_default().iter().take(4) {
        out.push(Event { title: e["title"].as_str().unwrap_or("").to_string(), line: e["line"].as_str().unwrap_or("").to_string() });
    }
    out
}

/// Ollama's models in memory now: (name, size, on the card), from its own /api/ps on this device (1 second at most).
pub fn ai_splits() -> Vec<(String, u64, u64)> {
    if std::env::var_os("HEARTH_MEMORY_FIXTURE").is_some() {
        return Vec::new();
    }
    let o = hearth_ui::run::blocking_here(&["curl".into(), "-s".into(), "-m".into(), "1".into(), "http://127.0.0.1:11434/api/ps".into()]);
    let v: serde_json::Value = serde_json::from_str(o.out.trim()).unwrap_or_default();
    v["models"].as_array().cloned().unwrap_or_default().iter().map(|m| (m["name"].as_str().unwrap_or("a model").to_string(), m["size"].as_u64().unwrap_or(0), m["size_vram"].as_u64().unwrap_or(0))).collect()
}

/// MangoHud's log folder (its output_folder; Hearth Overlay's ~/Hearth/Benchmarks when it doesn't say). The same as
/// Hearth Cooler Screen's (apps/cooler-screen/src/data.rs).
pub fn mangohud_folder(home: &Path) -> PathBuf {
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("MangoHud/MangoHud.conf");
    let said = std::fs::read_to_string(conf).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("output_folder").map(|r| r.trim_start_matches([' ', '=']).trim().to_string())));
    match said {
        Some(f) if f.starts_with("~/") => home.join(&f[2..]),
        Some(f) if !f.is_empty() => PathBuf::from(f),
        _ => home.join("Hearth/Benchmarks"),
    }
}

/// The frames a second on a MangoHud log's last line.
pub fn mangohud_last(text: &str) -> Option<f64> {
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    line.split(',').next()?.trim().parse::<f64>().ok().filter(|f| *f > 0.0 && *f < 2000.0)
}

/// The newest MangoHud log written in the last 5 seconds: (file, fps).
pub fn mangohud_now(folder: &Path) -> Option<(String, f64)> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(folder).ok()?.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("csv") {
            continue;
        }
        let Ok(m) = e.metadata().and_then(|m| m.modified()) else { continue };
        if m.elapsed().map(|d| d.as_secs() <= 5).unwrap_or(false) && best.as_ref().map(|b| m > b.0).unwrap_or(true) {
            best = Some((m, p));
        }
    }
    let (_, p) = best?;
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(&p).ok()?;
    let len = f.metadata().ok()?.len();
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(600)));
    let mut tail = String::new();
    let _ = f.read_to_string(&mut tail);
    Some((p.file_name()?.to_string_lossy().to_string(), mangohud_last(&tail)?))
}

fn nvidia_link() -> Option<f64> {
    let o = std::process::Command::new("nvidia-smi").args(["--query-gpu=pcie.link.gen.current,pcie.link.width.current", "--format=csv,noheader,nounits"]).output().ok()?;
    let s = String::from_utf8_lossy(&o.stdout);
    let f: Vec<u32> = s.lines().next()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    // at rest a card drops its link to save power: its fastest is what borrowing gets
    let max = std::process::Command::new("nvidia-smi").args(["--query-gpu=pcie.link.gen.max", "--format=csv,noheader,nounits"]).output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok());
    let gen = max.unwrap_or(*f.first()?);
    Some(link_gbs(pcie_gen_gt(gen), *f.get(1)?))
}

/// Hearth Link's answer on the page: what each device lends or keeps elsewhere, what goes over the network (with this
/// device's own sizes), the link now, overnight shader caches, and what happened.
pub fn apply_link(l: &mut Look, hl: &serde_json::Value) {
    if !hl.is_object() {
        return;
    }
    let me_name = l.devices.iter().find(|d| d.this).map(|d| d.name.clone()).unwrap_or_default();
    let keep = &hl["keep"];
    let to = keep["toName"].as_str().unwrap_or("").to_string();
    // what goes over the network: this device's own caches and their sizes
    let mut net: Vec<NetItem> = keep["mine"].as_array().cloned().unwrap_or_default().iter().map(|m| NetItem { name: m["name"].as_str().unwrap_or("").to_string(), size: gbw(m["size"].as_u64().unwrap_or(0)), ok: true }).collect();
    net.push(NetItem { name: "Running programs' memory".into(), size: "never: Wi-Fi drops would freeze the device".into(), ok: false });
    l.net = net;
    // kept on the keeper
    let held: u64 = keep["held"].as_array().map(|h| h.iter().map(|x| x["size"].as_u64().unwrap_or(0)).sum()).unwrap_or(0);
    if keep["on"] == true && !to.is_empty() {
        if let Some(d) = l.devices.iter_mut().find(|d| d.this) {
            d.doing = "BORROWING".into();
            d.note = if held > 0 { format!("Its caches kept on {to}: {}", gbw(held)) } else { format!("Its caches go to {to} when it's plugged in and not playing") };
        }
        if let Some(d) = l.devices.iter_mut().find(|d| !d.this && d.name == to) {
            let lends = keep["lender"]["lends"] == true;
            d.doing = if lends { "LENDING".into() } else { String::new() };
            d.note = if lends { format!("Lends up to {} GB to your devices", keep["lender"]["gb"].as_u64().unwrap_or(4)) } else { format!("Not lending now: {}", keep["lender"]["why"].as_str().unwrap_or("it didn't answer")) };
            d.lent = keep["lender"]["used"].as_u64().unwrap_or(0);
        }
    }
    // this device lending to others
    let lend = &hl["lend"];
    if lend["on"] == true {
        let used = lend["used"].as_u64().unwrap_or(0);
        if let Some(d) = l.devices.iter_mut().find(|d| d.this) {
            d.doing = "LENDING".into();
            d.lent = used;
            d.note = if lend["why"].as_str().unwrap_or("").is_empty() { format!("Lends up to {} GB of its {} to your devices", lend["gb"].as_u64().unwrap_or(4), gbw(d.ram)) } else { format!("Not lending now: {}", lend["why"].as_str().unwrap_or("")) };
        }
        for h in lend["held"].as_array().cloned().unwrap_or_default() {
            let name = h["name"].as_str().unwrap_or("").to_string();
            if let Some(d) = l.devices.iter_mut().find(|d| !d.this && d.name == name) {
                d.doing = "BORROWING".into();
                d.note = format!("Its caches kept on {me_name}: {}", gbw(h["size"].as_u64().unwrap_or(0)));
            }
        }
    }
    // the link now
    let lk = &hl["link"];
    if lk["online"] == true {
        let mb = crate::link::mbs(lk["downMbit"].as_f64().unwrap_or(0.0));
        let (faster, slower) = crate::link::compare(mb);
        l.link_now = Some(LinkNow { to: to.clone(), speed: if mb > 0.0 { format!("{mb:.0} MB/s") } else { "being measured".into() }, rtt: format!("{} ms", lk["rttMs"].as_f64().unwrap_or(0.0)), faster, slower });
    }
    // overnight shader caches from your devices with the same graphics
    if keep["on"] == true && !to.is_empty() {
        let sent = hl["events"].as_array().map(|e| e.iter().any(|x| x["title"] == "Shader caches for new games")).unwrap_or(false);
        l.heavy.push(Heavy { letters: "ST".into(), name: "Shader caches for new games".into(), line: format!("built on your devices with the same graphics, kept on {to}, copied here overnight"), tag: if sent { "SENT".into() } else { "TONIGHT".into() } });
    }
    for e in hl["events"].as_array().cloned().unwrap_or_default().iter().take(3) {
        l.events.push(Event { title: e["title"].as_str().unwrap_or("").to_string(), line: e["line"].as_str().unwrap_or("").to_string() });
    }
}

/// Points for the last 10 minutes: what moved each way, in GB.
pub fn point(l: &Look) -> (f32, f32) {
    ((l.ram_to_card as f64 / GB as f64) as f32, (l.card_to_ram as f64 / GB as f64) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_in_bytes() {
        let m = meminfo("MemTotal:       16000000 kB\nMemFree: 100 kB\n");
        assert_eq!(m["MemTotal"], 16_000_000 * 1024);
        assert_eq!(m["MemFree"], 102_400);
    }

    #[test]
    fn link_speeds() {
        // PCIe 5 x16 is 63 GB/s on paper, about 55 as it goes
        let g = link_gbs("32.0 GT/s PCIe", 16);
        assert!((54.0..56.0).contains(&g), "{g}");
        assert!(link_gbs("2.5 GT/s", 1) < 0.3);
    }

    #[test]
    fn nvidia_table() {
        let t = "|    0   N/A  N/A      2112      G   /usr/bin/labwc                       400MiB |\n|    0   N/A  N/A      9001    C+G   ...Cyberpunk2077.exe                8800MiB |\n";
        let (g, d) = nvidia_split(t);
        assert_eq!(g, 8800 * 1024 * 1024);
        assert_eq!(d, 400 * 1024 * 1024);
    }

    #[test]
    fn letters_of_names() {
        assert_eq!(letters("chris-hearth"), "CH");
        assert_eq!(letters("ROG Xbox Ally"), "RX");
        assert_eq!(letters("Forge"), "FO");
    }

    #[test]
    fn what_happened_from_the_helper_and_frames() {
        assert_eq!(mangohud_last("fps,frametime\n61.5,16.2\n"), Some(61.5));
        let sys = serde_json::json!({"events": [{"title": "A game started: the card got its memory back first", "line": "x"}]});
        let l = Look::default();
        let ev = what_happened(&l, &sys);
        assert!(ev.iter().any(|e| e.title.starts_with("A game started")));
        // why a part can't work, said in words when the helper doesn't know
        assert!(!l.card_why().is_empty() && !l.limit_why().is_empty());
    }

    #[test]
    fn hearth_links_answer_on_the_page() {
        let mut l = Look::default();
        l.devices = vec![Device { name: "ROG Xbox Ally".into(), this: true, ram: 16 * GB, ..Default::default() }, Device { name: "chris-hearth".into(), ..Default::default() }];
        let hl = serde_json::json!({"keep": {"on": true, "toName": "chris-hearth", "mine": [{"name": "Shader caches", "size": 1288490188u64}], "held": [{"size": 2040109465u64}], "lender": {"lends": true, "gb": 8, "used": 2040109465u64}},
                                    "lend": {"on": false}, "link": {"online": true, "rttMs": 3.0, "downMbit": 1136.0}, "events": []});
        apply_link(&mut l, &hl);
        assert_eq!(l.devices[0].doing, "BORROWING");
        assert_eq!(l.devices[0].note, "Its caches kept on chris-hearth: 1.9 GB");
        assert_eq!(l.devices[1].doing, "LENDING");
        assert_eq!(l.net.len(), 2);
        assert!(!l.net[1].ok, "running programs' memory never goes over the network");
        assert_eq!(l.link_now.as_ref().map(|x| x.speed.as_str()), Some("142 MB/s"));
        assert_eq!(l.heavy[0].tag, "TONIGHT");
    }

    #[test]
    fn bandwidth_table() {
        assert_eq!(card_bandwidth("RTX 5070"), Some(672));
        assert_eq!(card_bandwidth("RTX 5070 Ti"), Some(896));
        assert_eq!(card_bandwidth("Something"), None);
    }
}
