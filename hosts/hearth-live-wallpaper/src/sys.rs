//! What the PC says: battery or mains, and how much memory and processor time a player uses.
use std::path::Path;

/// On battery: a battery is running down, and no charger or mains is connected. A mouse's or controller's own battery
/// ("Device") doesn't count, and a PC without a battery never is.
pub fn on_battery() -> bool {
    let root = std::env::var("HEARTH_POWER_SUPPLY").unwrap_or_else(|_| "/sys/class/power_supply".into());
    on_battery_in(Path::new(&root))
}
pub fn on_battery_in(root: &Path) -> bool {
    let read = |p: &Path, f: &str| std::fs::read_to_string(p.join(f)).unwrap_or_default().trim().to_string();
    let (mut mains, mut draining) = (false, false);
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let p = e.path();
        match read(&p, "type").as_str() {
            "Battery" => draining |= read(&p, "scope") != "Device" && read(&p, "status") == "Discharging",
            "Mains" | "USB" | "Wireless" => mains |= read(&p, "scope") != "Device" && matches!(read(&p, "online").as_str(), "1" | "2"),
            _ => {}
        }
    }
    draining && !mains
}

/// The parent and the processor time (clock ticks) in a /proc/PID/stat line. The name in it can hold anything.
fn stat(line: &str) -> Option<(u32, u64)> {
    let rest = line.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some((f.get(1)?.parse().ok()?, f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?))
}
/// The graphics card time (nanoseconds) in a /proc/PID/fdinfo file, with whose it is: AMD's and Intel's drivers write it.
fn graphics(text: &str) -> Option<(String, u64)> {
    let v = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
    let who = format!("{} {}", v("drm-pdev:").unwrap_or(""), v("drm-client-id:")?);
    let engines: Vec<u64> = text.lines().filter(|l| l.starts_with("drm-engine-") && !l.starts_with("drm-engine-capacity")).filter_map(|l| l.split_once(':')?.1.trim().strip_suffix("ns")?.trim().parse().ok()).collect();
    (!engines.is_empty()).then(|| (who, engines.iter().sum()))
}
pub struct Usage { pub memory: u64, pub cpu: f64, /** None: this graphics driver doesn't say. */ pub gpu: Option<f64> }
/// Memory (bytes, shared parts split fairly), processor and graphics card time (seconds) of a process and all it started.
pub fn usage(root: u32) -> Usage {
    let mut all = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        if let Some((parent, ticks)) = std::fs::read_to_string(e.path().join("stat")).ok().and_then(|s| stat(&s)) { all.push((pid, parent, ticks)); }
    }
    let mut tree = vec![root];
    let mut i = 0;
    while i < tree.len() {
        for (pid, parent, _) in &all { if *parent == tree[i] && !tree.contains(pid) { tree.push(*pid); } }
        i += 1;
    }
    let mut bytes = 0;
    let mut cards = std::collections::HashMap::new();
    for pid in &tree {
        let text = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
        bytes += text.lines().find_map(|l| l.strip_prefix("Pss:")).and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok()).unwrap_or(0) * 1024;
        for f in std::fs::read_dir(format!("/proc/{pid}/fdinfo")).into_iter().flatten().flatten() {
            // (one open card can have many descriptors: each counted once)
            if let Some((who, ns)) = std::fs::read_to_string(f.path()).ok().and_then(|t| graphics(&t)) { cards.insert(who, ns); }
        }
    }
    // SAFETY: sysconf only reads a constant of the system.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let ticks: u64 = all.iter().filter(|(p, _, _)| tree.contains(p)).map(|x| x.2).sum();
    Usage { memory: bytes, cpu: ticks as f64 / hz, gpu: (!cards.is_empty()).then(|| cards.values().sum::<u64>() as f64 / 1e9) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn battery_counts_only_the_pcs_own() {
        let d = std::env::temp_dir().join(format!("hlw-power-{}", std::process::id()));
        let put = |n: &str, f: &[(&str, &str)]| { let p = d.join(n); std::fs::create_dir_all(&p).unwrap(); for (k, v) in f { std::fs::write(p.join(k), v).unwrap(); } };
        assert!(!on_battery_in(&d), "no power supplies at all: a desktop PC");
        put("mouse", &[("type", "Battery\n"), ("scope", "Device\n"), ("status", "Discharging\n")]);
        assert!(!on_battery_in(&d), "a mouse's battery isn't the PC's");
        put("BAT0", &[("type", "Battery\n"), ("status", "Discharging\n")]);
        assert!(on_battery_in(&d));
        put("AC", &[("type", "Mains\n"), ("online", "1\n")]);
        assert!(!on_battery_in(&d));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn a_process_name_cant_confuse_the_numbers() {
        assert_eq!(stat("12 (a) b (c)) S 7 1 1 0 -1 0 0 0 0 0 30 12 0 0 20 0"), Some((7, 42)));
        assert_eq!(stat("rubbish"), None);
        assert!(usage(std::process::id()).memory > 0);
        let t = "pos:\t0\ndrm-driver:\tamdgpu\ndrm-pdev:\t0000:03:00.0\ndrm-client-id:\t9\ndrm-engine-gfx:\t1500 ns\ndrm-engine-dec:\t500 ns\n";
        assert_eq!(graphics(t), Some(("0000:03:00.0 9".into(), 2000)));
        assert_eq!(graphics("pos:\t0\n"), None);
    }
}
