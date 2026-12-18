//! What the faces show, read live and cheaply (red flag 18: never a saved guess; a value the PC doesn't report is
//! None, and the face says so instead of making one up):
//!
//! * the CPU's and the graphics card's heat and use, fans and the weather: the G15's readers (hearth_g15::values);
//! * the cooler's coolant temperature and pump speed: the kernel's sensors (hwmon) that name them ("Coolant",
//!   "Water_In", "AIO Pump"…). A cooler wired only to the motherboard's fan headers reports no coolant temperature, and
//!   a pump header the board doesn't name can't be told from a fan: both then read "not reported";
//! * graphics memory: the card's own files (AMD, Intel) or nvidia-smi (at most every 5 s);
//! * the drive's heat: the NVMe drive's sensor;
//! * the game running: Steam's RunningAppID, Hearth's Game Mode, or a MangoHud log being written (its frames a second);
//! * the song: playerctl (MPRIS), only while Now playing is one of the faces;
//! * Ithil: what Hearth AI last left for the cooler's screen ($XDG_RUNTIME_DIR/hearth/ithil-says.json), else the last
//!   thing she said in her own chat (~/HearthAI/chat.jsonl), for 2 minutes; whether her app runs, sleeps, and what
//!   she's busy with (~/HearthAI/state.json, read only, the same files Server mode's Ithil tile reads: hearth_ithil.py).
//!
//! HEARTH_COOLER_FIXTURE=FILE.json: pretend readings (CI's pictures and the tests), as they are.

use hearth_g15::root::Root;
use hearth_g15::values::Sampler;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Game {
    pub name: String,
    /// when it started (seconds since 1970)
    pub since: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// seconds
    pub pos: f64,
    pub len: f64,
    pub playing: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Data {
    /// °C
    pub cpu_t: Option<f64>,
    pub gpu_t: Option<f64>,
    pub coolant_t: Option<f64>,
    pub drive_t: Option<f64>,
    /// RPM
    pub fans: Option<f64>,
    pub pump: Option<f64>,
    /// %
    pub cpu_use: Option<f64>,
    pub gpu_use: Option<f64>,
    /// GB used, GB in all
    pub vram: Option<(f64, f64)>,
    pub fps: Option<f64>,
    pub game: Option<Game>,
    /// "on the TV"
    pub screen_word: String,
    pub song: Option<Song>,
    /// °C
    pub weather: Option<f64>,
    pub ithil: Option<String>,
    /// when she said it (ms since 1970)
    pub ithil_at: i64,
    /// Hearth AI: None when it isn't on this PC, else "off" (not running), "asleep" or "awake"
    pub ithil_state: Option<String>,
    /// what she's busy with, as her app says ("Fix the Store list")
    pub ithil_doing: Option<String>,
    /// seconds since 1970, and the local offset in minutes
    pub now: i64,
    pub offset_min: i64,
}

impl Data {
    /// A value by the ids the conf uses (°C, RPM, %).
    pub fn value(&self, id: &str) -> Option<f64> {
        match id {
            "cpu.temp" => self.cpu_t,
            "gpu.temp" => self.gpu_t,
            "coolant" => self.coolant_t,
            "drive" => self.drive_t,
            "fans" => self.fans,
            "pump" => self.pump,
            "cpu.use" => self.cpu_use,
            "gpu.use" => self.gpu_use,
            "fps" => self.fps,
            _ => None,
        }
    }
    /// The local hour and minute.
    pub fn local(&self) -> (u32, u32) {
        let mins = ((self.now + self.offset_min * 60).rem_euclid(86400) / 60) as u32;
        (mins / 60, mins % 60)
    }
    /// "Sunday, December 6"
    pub fn date_words(&self) -> String {
        let days = (self.now + self.offset_min * 60).div_euclid(86400);
        let wd = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"][days.rem_euclid(7) as usize];
        // days since 1970-01-01 to a date (Howard Hinnant's civil_from_days)
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let month = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][(m - 1) as usize];
        format!("{wd}, {month} {d}")
    }
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn fixture() -> Option<PathBuf> {
    std::env::var_os("HEARTH_COOLER_FIXTURE").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Pretend readings, as they are in the file (CI's pictures).
pub fn from_fixture(v: &Value) -> Data {
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64());
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let now = v.get("now").and_then(|x| x.as_i64()).unwrap_or_else(now_secs);
    Data {
        cpu_t: f("cpu"),
        gpu_t: f("gpu"),
        coolant_t: f("coolant"),
        drive_t: f("drive"),
        fans: f("fans"),
        pump: f("pump"),
        cpu_use: f("cpuUse"),
        gpu_use: f("gpuUse"),
        vram: match (f("vramUsed"), f("vramTotal")) {
            (Some(u), Some(t)) => Some((u, t)),
            _ => None,
        },
        fps: f("fps"),
        game: s("game").map(|name| Game { name, since: (now - f("playedMin").unwrap_or(0.0) as i64 * 60).max(0) as u64 }),
        screen_word: s("screenWord").unwrap_or_default(),
        song: s("songTitle").map(|title| Song { title, artist: s("songArtist").unwrap_or_default(), pos: f("songPos").unwrap_or(0.0), len: f("songLen").unwrap_or(0.0), playing: true }),
        weather: f("weather"),
        ithil: s("ithil"),
        // pretend words were said just now unless the fixture says when
        ithil_at: v.get("ithilAt").and_then(|x| x.as_i64()).unwrap_or(now * 1000),
        ithil_state: s("ithilState"),
        ithil_doing: s("ithilDoing"),
        now,
        offset_min: v.get("offsetMin").and_then(|x| x.as_i64()).unwrap_or(0),
    }
}

// ------------------------------------------------------------------ the kernel's sensors

/// One hwmon folder's labelled readings: (name, [(label, °C)], [(label, RPM)]).
pub type Mon = (String, Vec<(String, f64)>, Vec<(String, f64)>);

pub fn read_mons(sys: &Path) -> Vec<Mon> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(sys.join("class/hwmon")) else { return out };
    let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    dirs.sort();
    for d in dirs {
        let name = std::fs::read_to_string(d.join("name")).map(|s| s.trim().to_string()).unwrap_or_default();
        let (mut temps, mut fans) = (Vec::new(), Vec::new());
        for i in 1..=16 {
            let lab = |kind: &str| std::fs::read_to_string(d.join(format!("{kind}{i}_label"))).map(|s| s.trim().to_string()).unwrap_or_else(|_| format!("{kind}{i}"));
            if let Some(v) = std::fs::read_to_string(d.join(format!("temp{i}_input"))).ok().and_then(|s| s.trim().parse::<f64>().ok()) {
                temps.push((lab("temp"), v / 1000.0));
            }
            if let Some(v) = std::fs::read_to_string(d.join(format!("fan{i}_input"))).ok().and_then(|s| s.trim().parse::<f64>().ok()) {
                fans.push((lab("fan"), v));
            }
        }
        out.push((name, temps, fans));
    }
    out
}

fn is_coolant(label: &str) -> bool {
    let l = label.to_lowercase();
    l.contains("coolant") || l.contains("liquid") || l.contains("water")
}
fn is_pump(label: &str) -> bool {
    let l = label.to_lowercase();
    l.contains("pump")
}

/// The cooler's readings from the sensors: (coolant °C, fans RPM, pump RPM, drive °C). Fans: the spinning fans'
/// average, the pump left out; a header the board doesn't name as the pump counts as a fan.
pub fn cooler_of(mons: &[Mon]) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    let coolant = mons.iter().flat_map(|m| m.1.iter()).find(|(l, v)| is_coolant(l) && *v > 0.0 && *v < 110.0).map(|x| x.1);
    let pump = mons.iter().flat_map(|m| m.2.iter()).find(|(l, _)| is_pump(l)).map(|x| x.1);
    let spinning: Vec<f64> = mons.iter().flat_map(|m| m.2.iter()).filter(|(l, v)| !is_pump(l) && *v > 0.0).map(|x| x.1).collect();
    let fans = (!spinning.is_empty()).then(|| spinning.iter().sum::<f64>() / spinning.len() as f64);
    let drive = mons.iter().filter(|m| m.0 == "nvme").flat_map(|m| m.1.first()).map(|x| x.1).fold(None, |a: Option<f64>, v| Some(a.map_or(v, |a| a.max(v))));
    (coolant, fans, pump, drive)
}

// ------------------------------------------------------------------ games and frames a second

/// MangoHud's log folder (its output_folder; Hearth Overlay's ~/Hearth/Benchmarks when it doesn't say).
pub fn mangohud_folder(home: &Path) -> PathBuf {
    let conf = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("MangoHud/MangoHud.conf");
    let said = std::fs::read_to_string(conf).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("output_folder").map(|r| r.trim_start_matches([' ', '=']).trim().to_string())));
    match said {
        Some(f) if f.starts_with("~/") => home.join(&f[2..]),
        Some(f) if !f.is_empty() => PathBuf::from(f),
        _ => home.join("Hearth/Benchmarks"),
    }
}

/// The frames a second on a MangoHud log's last line (its rows start with fps), and the game's name from the file's
/// ("Iron Horizon_2026-12-06_11-02-03.csv" → "Iron Horizon").
pub fn mangohud_last(text: &str) -> Option<f64> {
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    line.split(',').next()?.trim().parse::<f64>().ok().filter(|f| *f > 0.0 && *f < 2000.0)
}
pub fn mangohud_name(file: &str) -> String {
    let stem = file.trim_end_matches(".csv");
    let parts: Vec<&str> = stem.split('_').collect();
    // the last two parts are the date and the time MangoHud adds
    let n = if parts.len() > 2 { parts[..parts.len() - 2].join(" ") } else { stem.to_string() };
    n.replace(['-', '.'], " ").trim().to_string()
}

/// The newest MangoHud log written in the last 5 seconds: (name, fps).
pub fn mangohud_now(folder: &Path) -> Option<(String, f64)> {
    let rd = std::fs::read_dir(folder).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in rd.filter_map(|e| e.ok()) {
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
    let fps = mangohud_last(&tail)?;
    Some((mangohud_name(&p.file_name()?.to_string_lossy()), fps))
}

/// Hearth AI's line for the cooler's screen, when it's 2 minutes old or newer.
pub fn ithil_says(run: &Path, now_ms: i64) -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(run.join("hearth/ithil-says.json")).ok()?).ok()?;
    let at = v.get("at").and_then(|x| x.as_i64())?;
    let text = v.get("text").and_then(|x| x.as_str())?.trim().to_string();
    (now_ms - at <= 120_000 && now_ms >= at - 5_000 && !text.is_empty()).then_some(text)
}

/// The last thing Ithil said in her own chat (her app's chat.jsonl: {"role": "ithil", "text", "at"}), when it's 2
/// minutes old or newer: (words, ms).
pub fn ithil_chat(hearth_ai: &Path, now_ms: i64) -> Option<(String, i64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(hearth_ai.join("chat.jsonl")).ok()?;
    // only the end: her whole life's chat can be long
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(64 * 1024))).ok()?;
    let mut tail = String::new();
    f.read_to_string(&mut tail).ok()?;
    let m = tail.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|m| m.get("role").and_then(|r| r.as_str()) == Some("ithil") && m.get("error").map(|e| e.is_null() || e == false || e.as_str() == Some("")).unwrap_or(true))?;
    let at = m.get("at").and_then(|x| x.as_i64())?;
    let text = ["text", "content", "message"].iter().find_map(|k| m.get(*k).and_then(|x| x.as_str()))?.trim().to_string();
    (now_ms - at <= 120_000 && now_ms >= at - 5_000 && !text.is_empty()).then_some((text, at))
}

/// Hearth AI on this PC: its state ("off", "asleep", "awake") and what she's busy with, or None when it isn't here.
pub fn ithil_state(hearth_ai: &Path, running: bool) -> (Option<String>, Option<String>) {
    let st: Option<Value> = std::fs::read_to_string(hearth_ai.join("state.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    let installed = st.is_some() || ["/opt/Hearth AI/hearth-ai", "/usr/bin/hearth-ai", "/usr/local/bin/hearth-ai"].iter().any(|p| Path::new(p).is_file());
    if !installed {
        return (None, None);
    }
    let st = st.unwrap_or(Value::Null);
    let asleep = st.get("status").and_then(|x| x.as_str()) == Some("sleeping");
    let state = if !running { "off" } else if asleep { "asleep" } else { "awake" };
    let doing = st.get("spotlight").and_then(|x| x.get("label")).and_then(|x| x.as_str()).or_else(|| st.get("current").and_then(|x| x.get("wants")).and_then(|x| x.as_str())).map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && running);
    (Some(state.to_string()), doing)
}

/// Is Hearth AI's app running (a program called hearth-ai, never the AI Command Center)?
fn hearth_ai_running() -> bool {
    let Ok(rd) = std::fs::read_dir("/proc") else { return false };
    rd.filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| {
        std::fs::read(e.path().join("cmdline")).ok().map(|c| {
            let argv0 = c.split(|b| *b == 0).next().map(|a| String::from_utf8_lossy(a).to_string()).unwrap_or_default();
            argv0.rsplit('/').next() == Some("hearth-ai")
        }).unwrap_or(false)
    })
}

/// One playerctl line: status, position (µs), length (µs), artist, title.
pub fn parse_song(line: &str) -> Option<Song> {
    let f: Vec<&str> = line.trim_end_matches('\n').split('\t').collect();
    if f.len() < 5 || f[4].trim().is_empty() {
        return None;
    }
    let us = |s: &str| s.trim().parse::<f64>().unwrap_or(0.0) / 1e6;
    Some(Song { playing: f[0].trim() == "Playing", pos: us(f[1]), len: us(f[2]), artist: f[3].trim().to_string(), title: f[4].trim().to_string() })
}

// ------------------------------------------------------------------ the reader

pub struct Reader {
    root: Root,
    sampler: Sampler,
    home: PathBuf,
    run: PathBuf,
    vram_at: Option<Instant>,
    vram: Option<(f64, f64)>,
    game: Option<Game>,
    screen_word: Option<String>,
}

impl Default for Reader {
    fn default() -> Self {
        Reader::new()
    }
}

impl Reader {
    pub fn new() -> Reader {
        let home = hearth_ui::paths::home();
        let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        Reader { root: Root::real(), sampler: Sampler::default(), home, run, vram_at: None, vram: None, game: None, screen_word: None }
    }

    /// Reads what the faces in `faces` need (fewer reads when fewer faces show).
    pub fn read(&mut self, faces: &[&str]) -> Data {
        if let Some(f) = fixture() {
            let v: Value = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            return from_fixture(&v);
        }
        let want = |f: &str| faces.contains(&f);
        let mut wanted: Vec<String> = vec!["cpu.use".into(), "cpu.temp".into(), "gpu.use".into(), "gpu.temp".into()];
        if want("clock") {
            wanted.push("weather".into());
        }
        let r = self.sampler.sample(&self.root, &wanted);
        let mons = read_mons(&self.root.sys);
        let (coolant_t, fans, pump, drive_t) = cooler_of(&mons);
        let now = now_secs();
        let mut d = Data {
            cpu_t: r.num("cpu.temp"),
            gpu_t: r.num("gpu.temp"),
            coolant_t,
            drive_t,
            fans: fans.or(r.num("fan")),
            pump,
            cpu_use: r.num("cpu.use"),
            gpu_use: r.num("gpu.use"),
            now,
            offset_min: hearth_g15::lights_auto::local_parts(now).3,
            ..Data::default()
        };
        if let Some(t) = r.num("weather.temp") {
            let unit = r.text("weather.unit");
            d.weather = Some(if unit.contains('F') { (t - 32.0) * 5.0 / 9.0 } else { t });
        }
        // the game, and its frames a second
        let mango = mangohud_now(&mangohud_folder(&self.home));
        let steam = std::fs::read_to_string(self.home.join(".steam/registry.vdf")).ok().and_then(|t| hearth_g15::running::steam_running(&t)).map(|id| hearth_g15::running::steam_name(&self.home, id).unwrap_or_else(|| "A Steam game".into()));
        let hearth = std::fs::read_to_string(self.run.join("hearth-playing")).ok().map(|t| t.trim().to_string()).map(|t| if t.is_empty() { "A game".to_string() } else { t });
        let name = steam.or(hearth).or_else(|| mango.as_ref().map(|m| m.0.clone()));
        self.game = match (name, self.game.take()) {
            (Some(n), Some(g)) if g.name == n => Some(g),
            (Some(n), _) => Some(Game { name: n, since: now.max(0) as u64 }),
            (None, _) => None,
        };
        d.game = self.game.clone();
        d.fps = mango.map(|m| m.1);
        if d.game.is_some() || want("game") {
            d.vram = self.vram();
            d.screen_word = self.screen_word();
        }
        if want("music") {
            d.song = hearth_g15::run_out(&["playerctl", "metadata", "--format", "{{status}}\t{{position}}\t{{mpris:length}}\t{{artist}}\t{{title}}"], 1).and_then(|o| o.lines().next().and_then(parse_song)).filter(|s| s.playing);
        }
        if want("ithil") {
            let ai = std::env::var_os("HEARTH_AI_HOME").map(PathBuf::from).unwrap_or_else(|| self.home.join("HearthAI"));
            match ithil_says(&self.run, now * 1000) {
                Some(t) => {
                    d.ithil = Some(t);
                    d.ithil_at = std::fs::read_to_string(self.run.join("hearth/ithil-says.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.get("at").and_then(|x| x.as_i64())).unwrap_or(now * 1000);
                }
                None => {
                    if let Some((t, at)) = ithil_chat(&ai, now * 1000) {
                        d.ithil = Some(t);
                        d.ithil_at = at;
                    }
                }
            }
            (d.ithil_state, d.ithil_doing) = ithil_state(&ai, hearth_ai_running());
        }
        d
    }

    /// Graphics memory: the card's own files, else nvidia-smi at most every 5 s.
    fn vram(&mut self) -> Option<(f64, f64)> {
        for i in 0..4 {
            let dev = self.root.sys.join(format!("class/drm/card{i}/device"));
            let rd = |n: &str| std::fs::read_to_string(dev.join(n)).ok().and_then(|s| s.trim().parse::<f64>().ok());
            if let (Some(u), Some(t)) = (rd("mem_info_vram_used"), rd("mem_info_vram_total")) {
                if t > 0.0 {
                    return Some((u / 1073741824.0, t / 1073741824.0));
                }
            }
        }
        if self.vram_at.map(|t| t.elapsed().as_secs() < 5).unwrap_or(false) {
            return self.vram;
        }
        self.vram_at = Some(Instant::now());
        self.vram = hearth_g15::run_out(&["nvidia-smi", "--query-gpu=memory.used,memory.total", "--format=csv,noheader,nounits"], 3).and_then(|o| {
            let f: Vec<f64> = o.lines().next()?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (f.len() >= 2 && f[1] > 0.0).then(|| (f[0] / 1024.0, f[1] / 1024.0))
        });
        self.vram
    }

    /// "on the TV" (the main screen is a TV: 28 in or wider), else "on <its name>"; read once.
    fn screen_word(&mut self) -> String {
        if let Some(w) = &self.screen_word {
            return w.clone();
        }
        let outs = crate::screen::outputs();
        let w = outs.iter().find(|o| o.main).or_else(|| outs.iter().find(|o| !o.cooler && o.enabled)).map(|o| if o.width_mm >= 620 || o.model.to_lowercase().contains("tv") { "on the TV".to_string() } else if o.model.is_empty() { String::new() } else { format!("on {}", o.model) }).unwrap_or_default();
        self.screen_word = Some(w.clone());
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cooler_from_named_sensors_only() {
        let mons: Vec<Mon> = vec![
            ("k10temp".into(), vec![("Tctl".into(), 42.0)], vec![]),
            ("asusec".into(), vec![("Water_In".into(), 30.0)], vec![("CPU_Opt".into(), 1100.0), ("AIO Pump".into(), 2400.0)]),
            ("nct6798".into(), vec![], vec![("fan1".into(), 1200.0), ("fan2".into(), 0.0)]),
            ("nvme".into(), vec![("Composite".into(), 38.9)], vec![]),
        ];
        let (c, f, p, d) = cooler_of(&mons);
        assert_eq!(c, Some(30.0));
        assert_eq!(p, Some(2400.0), "only a header named as the pump");
        assert_eq!(f, Some(1150.0), "the spinning fans' average, without the pump");
        assert_eq!(d, Some(38.9));
        let (c, _, p, _) = cooler_of(&[("nct6798".into(), vec![("SYSTIN".into(), 33.0)], vec![("fan2".into(), 2500.0)])]);
        assert_eq!((c, p), (None, None), "not reported, never guessed (red flag 18)");
    }

    #[test]
    fn mangohud_logs() {
        let t = "os,cpu,gpu\nDebian,R7,RTX 5070\nfps,frametime,cpu_load\n143.2,6.9,40\n144.1,6.94,41\n";
        assert_eq!(mangohud_last(t), Some(144.1));
        assert_eq!(mangohud_last("fps,frametime\n"), None);
        assert_eq!(mangohud_name("Iron Horizon_2026-12-06_11-02-03.csv"), "Iron Horizon");
        assert_eq!(mangohud_name("factorio_2026-12-06_11-02-03.csv"), "factorio");
    }

    #[test]
    fn ithil_from_her_own_chat_and_state() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("chat.jsonl"), concat!(
            r#"{"role": "owner", "text": "hi", "at": 1000000}"#, "\n",
            r#"{"role": "ithil", "text": "Morning! Tea's on.", "at": 1001000}"#, "\n",
            r#"{"role": "ithil", "text": "oops", "at": 1002000, "error": "timed out"}"#, "\n")).unwrap();
        assert_eq!(ithil_chat(d.path(), 1_060_000), Some(("Morning! Tea's on.".to_string(), 1_001_000)), "her last reply, never an error");
        assert_eq!(ithil_chat(d.path(), 1_200_000), None, "2 minutes, then she's quiet again");
        assert_eq!(ithil_state(d.path(), true), (None, None), "no state.json and no app: Hearth AI isn't on this PC");
        std::fs::write(d.path().join("state.json"), r#"{"status": "awake", "spotlight": {"label": "Fix the Store list"}}"#).unwrap();
        assert_eq!(ithil_state(d.path(), true), (Some("awake".into()), Some("Fix the Store list".into())));
        assert_eq!(ithil_state(d.path(), false), (Some("off".into()), None), "not running: no made-up job");
        std::fs::write(d.path().join("state.json"), r#"{"status": "sleeping", "current": {"wants": "rest"}}"#).unwrap();
        assert_eq!(ithil_state(d.path(), true).0.as_deref(), Some("asleep"));
    }

    #[test]
    fn ithil_only_when_fresh() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("hearth")).unwrap();
        std::fs::write(d.path().join("hearth/ithil-says.json"), r#"{"text": "The coolant's a calm 86°F.", "at": 1000000}"#).unwrap();
        assert_eq!(ithil_says(d.path(), 1_060_000).as_deref(), Some("The coolant's a calm 86°F."));
        assert_eq!(ithil_says(d.path(), 1_200_001), None);
    }

    #[test]
    fn a_song_from_playerctl() {
        let s = parse_song("Playing\t84000000\t221000000\tHearth\tEmbers").unwrap();
        assert_eq!((s.title.as_str(), s.pos.round(), s.len.round(), s.playing), ("Embers", 84.0, 221.0, true));
        assert!(parse_song("Stopped\t0\t0\t\t").is_none());
    }

    #[test]
    fn fixture_readings() {
        let d = from_fixture(&serde_json::json!({"cpu": 42.2, "game": "Iron Horizon", "playedMin": 72, "now": 100000}));
        assert_eq!(d.cpu_t, Some(42.2));
        assert_eq!(d.game.unwrap().since, 100000 - 72 * 60);
        // Sunday, December 6, 2026, 10:53 in the morning
        let d = from_fixture(&serde_json::json!({"now": 1796554380, "offsetMin": 0}));
        assert_eq!(d.local(), (10, 53));
        assert_eq!(d.date_words(), "Sunday, December 6");
    }
}
