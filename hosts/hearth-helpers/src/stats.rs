//! hearth-stats: processor, graphics, memory, temperatures, watts and FPS for Mantel's dashboard and performance island. Only
//! reads /proc and /sys; what can't be read is left out.

use crate::common::{busy, digits, files, json::dumps, monotonic, py_round, round_to, run, starting};
use crate::out;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const FPS_FRESH: f64 = 5.0;   // s: an older MangoHud log means the game isn't running any more
const GPUS: [&str; 5] = ["amdgpu", "nouveau", "radeon", "xe", "i915"];

pub fn stays(a: &[String]) -> bool { a.len() > 1 && a[0] == "--watch" }

fn read(p: impl AsRef<Path>) -> String { files::read(p).unwrap_or_default() }
fn number(p: impl AsRef<Path>) -> Option<f64> { Some(read(p)).filter(|t| digits(t)).and_then(|t| t.parse().ok()) }

/// (busy, total) from the first line of /proc/stat.
fn cpu_times(t: &str) -> Option<(i64, i64)> {
    let v: Vec<i64> = t.lines().find(|l| l.starts_with("cpu "))?.split_whitespace().skip(1).filter(|x| digits(x)).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 4 { return None; }
    let (sum, idle) = (v.iter().sum::<i64>(), v[3] + v.get(4).unwrap_or(&0));
    Some((sum - idle, sum))
}
fn cpu_percent(a: Option<(i64, i64)>, b: Option<(i64, i64)>) -> Option<i64> {
    let (a, b) = (a?, b?);
    (b.1 > a.1).then(|| py_round(100.0 * (b.0 - a.0) as f64 / (b.1 - a.1) as f64).clamp(0, 100))
}
/// (in use, all) in GB. In use as Windows counts it: total − free − cache.
fn memory(t: &str) -> Option<(f64, f64)> {
    let kb = |name: &str| t.lines().filter_map(|l| l.split_once(':')).filter(|l| l.0 == name).last().and_then(|l| l.1.split_whitespace().next()?.parse::<i64>().ok());
    let (total, free) = (kb("MemTotal")?, kb("MemFree")?);
    let or0 = |n| kb(n).unwrap_or(0);
    let cache = or0("Cached") + or0("Buffers") + or0("SReclaimable") - or0("Shmem");
    let gb = |k: i64| round_to(k as f64 / (1024.0 * 1024.0), 1);
    Some((gb((total - free - cache.max(0)).max(0)), gb(total)))
}
fn gpu_busy() -> Option<i64> {
    starting("/sys/class/drm", "card").into_iter().find_map(|d| number(d.join("device/gpu_busy_percent"))).map(|v| (v as i64).clamp(0, 100))
}
/// Degrees from the sensors by name; the board's own only when the processor has none.
fn temps() -> (Option<i64>, Option<i64>) {
    let (mut cpu, mut gpu, mut board) = (None, None, None);
    for d in starting("/sys/class/hwmon", "hwmon") {
        let t = read(d.join("temp1_input"));
        if !digits(t.trim_start_matches('-')) { continue; }
        let c = Some(py_round(t.parse::<f64>().unwrap_or(0.0) / 1000.0));
        match read(d.join("name")).as_str() {
            "k10temp" | "zenpower" | "coretemp" | "cpu_thermal" => cpu = cpu.or(c),
            n if GPUS.contains(&n) => gpu = gpu.or(c),
            "acpitz" => board = board.or(c),
            _ => {}
        }
    }
    (cpu.or(board), gpu)
}

/// os.path.expanduser, for your own home folder.
fn expand(p: &str) -> PathBuf {
    match p.strip_prefix('~') { Some("") => files::home(), Some(r) if r.starts_with('/') => files::home().join(&r[1..]), _ => p.into() }
}

fn mangohud_folders() -> Vec<PathBuf> {
    let home = files::home();
    let mut v: Vec<PathBuf> = read(home.join(".config/MangoHud/MangoHud.conf")).lines()
        .filter_map(|l| l.trim().strip_prefix("output_folder")?.trim_start().strip_prefix('=').map(str::trim).filter(|f| !f.is_empty()).map(expand)).collect();
    let env = std::env::var("MANGOHUD_CONFIG").unwrap_or_default();
    if let Some(f) = env.split_once("output_folder=").and_then(|x| x.1.split(',').next()).filter(|f| !f.is_empty()) { v.push(expand(f)); }
    v.push(home.join(".local/share/MangoHud"));
    v
}
/// The frame rate on the last line of a MangoHud log (its first column).
fn last_fps(t: &str) -> Option<i64> {
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.iter().rev().take(3).filter_map(|l| l.split(',').next()?.trim().parse::<f64>().ok()).find(|v| *v > 0.0 && *v < 2000.0).map(py_round)
}
/// The game's frame rate, only when MangoHud wrote its log in the last few seconds.
pub fn fps() -> Option<i64> {
    use std::io::{Read, Seek, SeekFrom};
    let newest = mangohud_folders().into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten()).map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.ends_with(".csv") && !n.starts_with('.') }))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).reduce(|a, b| if b.0 > a.0 { b } else { a })?;
    if newest.0.elapsed().map(|a| a.as_secs_f64()).unwrap_or(0.0) > FPS_FRESH { return None; }
    let mut f = std::fs::File::open(newest.1).ok()?;
    let end = f.seek(SeekFrom::End(0)).ok()?;
    f.seek(SeekFrom::Start(end.saturating_sub(4096))).ok()?;
    let mut b = Vec::new();
    f.read_to_end(&mut b).ok()?;
    last_fps(&String::from_utf8_lossy(&b))
}

fn gpu_watts() -> Option<f64> {
    for d in starting("/sys/class/hwmon", "hwmon") {
        if !GPUS.contains(&read(d.join("name")).as_str()) { continue; }
        if let Some(v) = ["power1_average", "power1_input"].iter().filter_map(|f| number(d.join(f))).find(|v| *v > 0.0) { return Some(round_to(v / 1e6, 1)); }
    }
    let nv = run::which("nvidia-smi")?;
    let r = run::run(&[nv.as_os_str(), "--query-gpu=power.draw".as_ref(), "--format=csv,noheader,nounits".as_ref()], 2.0).ok()?;
    r.out.trim().lines().next()?.trim().parse::<f64>().ok().filter(|v| *v > 0.0).map(|v| round_to(v, 1))
}
/// The processor's power from its energy counter since the last look; None the first time, or when it can't be read.
fn cpu_watts(before: &mut Option<(f64, f64)>) -> Option<f64> {
    let d = std::fs::read_dir("/sys/class/powercap").ok()?.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with("rapl:0") && p.join("energy_uj").is_file()).min()?;
    let (v, now) = (number(d.join("energy_uj"))?, monotonic());
    let was = before.replace((v, now))?;
    (now > was.1 && v >= was.0).then(|| round_to((v - was.0) / 1e6 / (now - was.1), 1))
}
/// What the whole device draws while it's on battery.
fn battery_watts() -> Option<f64> {
    starting("/sys/class/power_supply", "BAT").into_iter().filter(|d| read(d.join("status")) == "Discharging").find_map(|d| {
        if let Some(p) = number(d.join("power_now")).filter(|p| *p > 0.0) { return Some(round_to(p / 1e6, 1)); }
        let (c, u) = (number(d.join("current_now"))?, number(d.join("voltage_now"))?);
        (c > 0.0).then(|| round_to(c * u / 1e12, 1))
    })
}

pub fn run(a: &[String]) -> i32 {
    let every = stays(a).then(|| a[1].trim().parse::<f64>().map(|n| n.max(1.0)).unwrap_or(2.0));
    let mut cpu = cpu_times(&read("/proc/stat"));
    let mut energy = None;
    std::thread::sleep(std::time::Duration::from_millis(500));
    loop {
        if every.is_some() { busy::busy(); }
        let now = cpu_times(&read("/proc/stat"));
        let mut o = Map::new();
        let mut put = |k: &str, v: Option<Value>| if let Some(v) = v { o.insert(k.into(), v); };
        put("cpu", cpu_percent(cpu, now).map(Value::from));
        cpu = now;
        let m = memory(&read("/proc/meminfo"));
        put("ram", m.map(|m| json!(m.0)));
        put("ramTotal", m.map(|m| json!(m.1)));
        put("gpu", gpu_busy().map(Value::from));
        let (c, g) = temps();
        put("cpuTemp", c.map(Value::from));
        put("gpuTemp", g.map(Value::from));
        put("fps", fps().map(Value::from));
        put("gpuWatts", gpu_watts().map(Value::from));
        put("cpuWatts", cpu_watts(&mut energy).map(Value::from));
        put("batteryWatts", battery_watts().map(Value::from));
        out!("{}", dumps(&Value::Object(o)));
        let Some(n) = every else { return 0 };
        busy::idle();
        std::thread::sleep(std::time::Duration::from_secs_f64(n.min(1e9)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_from_the_kernels_text() {
        assert_eq!(cpu_times("cpu  10 0 10 70 10 0 0 0\ncpu0 1 1 1 1"), Some((20, 100)));
        assert_eq!(cpu_percent(Some((20, 100)), Some((45, 200))), Some(25));
        assert_eq!(cpu_percent(Some((20, 100)), Some((20, 100))), None);
        assert_eq!(memory("MemTotal: 16777216 kB\nMemFree: 8388608 kB\nCached: 4194304 kB\nBuffers: 0 kB\nShmem: 1048576 kB\n"), Some((5.0, 16.0)));
        assert_eq!(memory("MemTotal: 5 kB"), None);
        assert_eq!(last_fps("fps,x\n60.4,1\n\n143.6,2\n"), Some(144));
        assert_eq!(last_fps("fps,frametime\n"), None);
    }
}
