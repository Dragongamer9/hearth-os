//! The graphics in this PC, as their drivers say it under /sys.

use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

pub const GB: u64 = 1 << 30;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub maker: &'static str,
    /// Built in: its memory is a part of the PC's.
    pub built_in: bool,
    /// Its own memory; with built-in graphics, the part the PC's firmware set aside.
    pub own: u64,
    /// How much of the PC's memory it may use, and uses (AMD).
    pub may: u64,
    pub uses: u64,
}

fn text(f: PathBuf) -> String {
    std::fs::read_to_string(f).unwrap_or_default().trim().to_string()
}
fn num(f: PathBuf) -> u64 {
    text(f).parse().unwrap_or(0)
}

/// What the driver itself says: is this AMD's built-in graphics? (amdgpu_drm.h: AMDGPU_INFO_DEV_INFO, ids_flags at 136, its first bit)
fn amd_built_in(dev: &Path) -> Option<bool> {
    #[repr(C)]
    struct Ask {
        to: u64,
        size: u32,
        what: u32,
        more: [u32; 4],
    }
    let node = std::fs::read_dir(dev.join("drm")).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).find(|n| n.starts_with("renderD"))?;
    let f = std::fs::OpenOptions::new().read(true).write(true).open(format!("/dev/dri/{node}")).ok()?;
    let mut b = [0u64; 64];
    let a = Ask { to: b.as_mut_ptr() as u64, size: 512, what: 0x16, more: [0; 4] };
    (unsafe { libc::ioctl(f.as_raw_fd(), 0x4020_6445 as _, &a) } == 0).then(|| b[17] & 1 != 0)
}

pub fn in_folder(sys: &Path) -> Vec<Gpu> {
    let mut v: Vec<(String, Gpu)> = vec![];
    for e in std::fs::read_dir(sys.join("class/drm")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !n.starts_with("card") || n.contains('-') {
            continue;
        }
        let d = e.path().join("device");
        let own = num(d.join("mem_info_vram_total"));
        let (maker, built_in) = match text(d.join("vendor")).as_str() {
            "0x10de" => ("nvidia", false),
            // (without an answer: a card says who made its memory chips)
            "0x1002" => ("amd", amd_built_in(&d).unwrap_or_else(|| text(d.join("mem_info_vram_vendor")).is_empty() || own <= 2 * GB)),
            "0x8086" => ("intel", own == 0),
            _ => continue,
        };
        v.push((n, Gpu { maker, built_in, own, may: num(d.join("mem_info_gtt_total")), uses: num(d.join("mem_info_gtt_used")) }));
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v.into_iter().map(|x| x.1).collect()
}

pub fn all() -> Vec<Gpu> {
    in_folder(Path::new("/sys"))
}

pub fn nvidia_driver() -> String {
    let t = text("/proc/driver/nvidia/version".into());
    t.split_whitespace().find(|w| w.contains('.') && w.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).unwrap_or("").into()
}

/// The PC's memory: (all of it, what's free for programs), in bytes.
pub fn memory() -> (u64, u64) {
    let t = text("/proc/meminfo".into());
    let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024;
    (g("MemTotal:"), g("MemAvailable:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_card_and_built_in_graphics() {
        let d = std::env::temp_dir().join(format!("bm-gpu-{}", std::process::id()));
        let put = |p: &str, t: &str| {
            let f = d.join("class/drm").join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        };
        put("card0/device/vendor", "0x1002\n");
        put("card0/device/mem_info_vram_total", "4294967296\n");
        put("card0/device/mem_info_gtt_total", "6090000000\n");
        put("card0-eDP-1/device/vendor", "0x1002\n");
        put("card1/device/vendor", "0x10de\n");
        let v = in_folder(&d);
        assert_eq!((v.len(), v[0].built_in, v[0].own, v[1].maker, v[1].built_in), (2, true, 4 * GB, "nvidia", false));
        let _ = std::fs::remove_dir_all(&d);
    }
}
