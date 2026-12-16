//! The game brain (boards "Playing" and "Settings" › Game brain): NVIDIA's NitroGen, a model that looks at a game and
//! plans the next controller moves, run on this PC's graphics card so real-time games can be played: it sees the game
//! many times a second and the moves go to the virtual controller as it plans them (game.rs). The person downloads it
//! in Settings › Game brain, after reading what NVIDIA's license allows (non-commercial use only). Nothing is installed
//! on the system: everything goes in ~/.local/share/hearth/pilot/brain, and Remove takes it all away.
//!
//! What's downloaded, each checked before it's kept:
//!   the model     huggingface.co/nvidia/NitroGen, ng.pt (about 2 GB), checked against its SHA-256
//!   its code      github.com/MineDojo/NitroGen at one commit; each file used is checked against its SHA-256
//!   PyTorch       for the graphics card (about 3 GB), into a Python of its own (python3 -m venv), as Hearth Forge does
//! The model runs in nitro.py (built into this program), which answers on a socket only this user can open.

use crate::pad::{self, State};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SCRIPT: &str = include_str!("nitro.py");
pub const MODEL_URL: &str = "https://huggingface.co/nvidia/NitroGen/resolve/584c8dded734d032f07a4bcc0ccb330e703298c4/ng.pt";
pub const MODEL_SHA256: &str = "a266f5fb9c7dbdcdf97216558d2d82075a9a994b824cda69afa9fd3280260a81";
pub const MODEL_BYTES: u64 = 1_974_723_762;
pub const CODE_URL: &str = "https://github.com/MineDojo/NitroGen/archive/32608444660950ffda95e1e57c79632ad65bea10.tar.gz";
/// The files of NitroGen's code that are used, at that commit.
pub const CODE_FILES: [(&str, &str); 5] = [
    ("nitrogen/cfg.py", "6f1f29c42f902557bea3c183e07908c9f04ae3d4a7da6abf3ce48220d7a14fe5"),
    ("nitrogen/mm_tokenizers.py", "4503c4b4a227ad5e8c21280b53acd3d0e0614b9beb9ffef208b87806b8f17e7c"),
    ("nitrogen/shared.py", "2094c335790ad2909ed8f6e5ead250b68decc57a0e439affa44a42411fb7370d"),
    ("nitrogen/flow_matching_transformer/nitrogen.py", "9c7b2af3165f3d7accf0c89eeeab48e1c752a17e6ac746b8d6b4b46521f62157"),
    ("nitrogen/flow_matching_transformer/modules.py", "93fe4df063f4b1d2d284fdc65e1619bf81e0b7fbe278a25095a6c5c5e4ee21c8"),
];
pub const LICENSE_PAGE: &str = "https://huggingface.co/nvidia/NitroGen";
const TORCH_CARD: &str = "https://download.pytorch.org/whl/cu128";
const TORCH_CPU: &str = "https://download.pytorch.org/whl/cpu";
/// What NitroGen's own code imports, besides PyTorch (its pyproject lists no versions). Transformers 5 no longer has
/// the vision encoder's `vision_model` that NitroGen reaches for (CI, Dec 16), so it's held below 5.
/// Held below the next versions after the ones CI proved on Dec 16 (numpy 2.5, transformers 4.57, diffusers 0.39,
/// polars 2.2, pydantic 2.14, pillow 13, einops 0.8, PyYAML 6.0), so a later release can't stop it loading.
const NEEDS: [&str; 8] = ["numpy>=1.26,<2.6", "pyyaml>=6,<7", "einops>=0.8,<0.9", "transformers>=4.50,<4.58", "pydantic>=2,<2.15", "diffusers>=0.30,<0.40", "polars>=1,<2.3", "pillow>=10,<14"];
/// Free space it asks for before starting: the model, PyTorch for the card and room to unpack.
const NEEDS_FREE: u64 = 10 * 1024 * 1024 * 1024;
const UNIT: &str = "hearth-pilot-brain";
/// One planned move lasts this long (NitroGen's own player runs the game at 60 frames a second, one move a frame).
pub const MOVE_MS: f64 = 1000.0 / 60.0;
pub const SIDE: usize = 256;

pub fn dir() -> PathBuf {
    crate::voice::home().join("brain")
}
fn python() -> PathBuf {
    dir().join("env/bin/python")
}
fn ckpt() -> PathBuf {
    dir().join("ng.pt")
}
fn progress_file() -> PathBuf {
    dir().join("progress.json")
}

/// The NVIDIA graphics card, by name ("NVIDIA GeForce RTX 4070"), when NVIDIA's driver is running; else why not.
pub fn card() -> Result<String, String> {
    // CI's pictures only (it has no graphics card): the card the boards show, named by the picture script (_ for spaces)
    if let Some(c) = std::env::var("HEARTH_PILOT_SAMPLE_CARD").ok().filter(|c| !c.is_empty()) {
        return Ok(c.replace('_', " "));
    }
    if let Ok(rd) = std::fs::read_dir("/proc/driver/nvidia/gpus") {
        for e in rd.flatten() {
            if let Ok(t) = std::fs::read_to_string(e.path().join("information")) {
                if let Some(m) = t.lines().find_map(|l| l.strip_prefix("Model:")) {
                    let m = m.trim();
                    return Ok(if m.to_lowercase().starts_with("nvidia") { m.to_string() } else { format!("NVIDIA {m}") });
                }
            }
        }
    }
    let vendors: Vec<String> = std::fs::read_dir("/sys/class/drm")
        .map(|rd| rd.flatten().filter_map(|e| std::fs::read_to_string(e.path().join("device/vendor")).ok()).map(|v| v.trim().to_lowercase()).collect())
        .unwrap_or_default();
    Err(card_why(&vendors))
}

/// Why the game brain can't run here, from the graphics cards' vendor numbers.
pub fn card_why(vendors: &[String]) -> String {
    if vendors.iter().any(|v| v == "0x10de") {
        "This PC has an NVIDIA graphics card, but NVIDIA's own driver isn't running, and the game brain needs it. Turn it on in Settings \u{203a} Graphics, then try again.".into()
    } else if vendors.iter().any(|v| v == "0x1002") {
        "The game brain runs on NVIDIA graphics cards for now; this PC has an AMD one. Turn by turn still works.".into()
    } else {
        "The game brain needs an NVIDIA graphics card, and this PC has none. Turn by turn still works.".into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Have {
    /// downloaded and checked; the card's name
    Ready(String),
    NotDownloaded,
    /// downloading: what it's doing, and how far (0 to 1) when it knows
    Getting(String, Option<f32>),
    /// it can't run on this PC (why)
    NoCard(String),
    /// the last download stopped (why)
    Broken(String),
}

impl Have {
    /// One line for Settings, the Games page and the game panel.
    pub fn words(&self) -> String {
        match self {
            Have::Ready(c) => format!("Downloaded to this PC; runs on the {c}"),
            Have::NotDownloaded => "Not downloaded. Real-time play needs it.".into(),
            Have::Getting(s, Some(f)) => format!("{s} ({:.0}%)", f * 100.0),
            Have::Getting(s, None) => s.clone(),
            Have::NoCard(why) | Have::Broken(why) => why.clone(),
        }
    }
}

/// What both Settings apps show (hearth-pilot brain-state): the state's key, its line, how far a download is.
pub fn state_json(h: &Have) -> Value {
    let (state, frac, card) = match h {
        Have::Ready(c) => ("ready", None, Some(c.clone())),
        Have::NotDownloaded => ("not", None, None),
        Have::Getting(_, f) => ("getting", *f, None),
        Have::NoCard(_) => ("nocard", None, None),
        Have::Broken(_) => ("broken", None, None),
    };
    json!({"state": state, "words": h.words(), "frac": frac, "card": card})
}

fn read_progress() -> Value {
    hearth_ui::settings_file::read_json(&progress_file())
}

fn write_progress(v: Value) {
    let _ = std::fs::create_dir_all(dir());
    let _ = hearth_ui::settings_file::write_json(&progress_file(), &v);
}

fn running(pid: i64) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    pid > 0 && unsafe { libc::kill(pid as i32, 0) } == 0
}

/// Where the game brain stands now, checked live (the files, the download running, the card).
pub fn have() -> Have {
    let p = read_progress();
    let pid = p["pid"].as_i64().unwrap_or(0);
    let starting = pid == 0 && hearth_ui::time::now() - p["since"].as_i64().unwrap_or(0) < 20;
    if p["running"].as_bool() == Some(true) && (running(pid) || starting) {
        let got = std::fs::metadata(ckpt().with_extension("pt.part")).map(|m| m.len()).unwrap_or(0);
        let step = p["step"].as_str().unwrap_or("Getting the game brain").to_string();
        let f = (p["stage"].as_str() == Some("model")).then(|| (got as f64 / MODEL_BYTES as f64).min(1.0) as f32);
        return Have::Getting(step, f);
    }
    let card = card();
    if ckpt().is_file() && python().is_file() && dir().join("ready.json").is_file() {
        return match card {
            Ok(c) => Have::Ready(c),
            Err(why) => Have::NoCard(why),
        };
    }
    if let Some(e) = p["error"].as_str().filter(|e| !e.is_empty()) {
        return Have::Broken(e.to_string());
    }
    match card {
        Ok(_) => Have::NotDownloaded,
        Err(why) => Have::NoCard(why),
    }
}

/// Starts the download as a job of its own (it carries on if the app closes; Cancel stops it).
pub fn start_get() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(dir());
    write_progress(json!({"running": true, "step": "Starting", "pid": 0, "since": hearth_ui::time::now()}));
    let unit = format!("--unit={UNIT}");
    let ok = Command::new("systemd-run")
        .args(["--user", unit.as_str(), "--collect", "--property=Nice=10", "--property=IOSchedulingClass=idle"])
        .arg(&exe)
        .arg("brain-get")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        return Ok(());
    }
    // no user systemd (rare): a process of its own
    let mut c = Command::new(&exe);
    c.arg("brain-get").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    use std::os::unix::process::CommandExt;
    // SAFETY: setsid only starts a new session for the child; nothing else runs between fork and exec.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    c.spawn().map(|_| ()).map_err(|_| {
        write_progress(json!({"running": false, "error": "The download couldn't start. Try again."}));
        "The download couldn't start. Try again.".to_string()
    })
}

/// Stops a download (what's half done is removed, so the next one starts clean except the model, which resumes).
pub fn cancel() {
    let _ = Command::new("systemctl").args(["--user", "stop", UNIT]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let pid = read_progress()["pid"].as_i64().unwrap_or(0);
    if running(pid) {
        // SAFETY: stops the download this app started (its pid is in its own progress file and is checked alive).
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
    }
    write_progress(json!({"running": false, "error": ""}));
}

/// Removes everything the game brain downloaded.
pub fn remove() -> Result<(), String> {
    cancel();
    let d = dir();
    if d.is_dir() {
        std::fs::remove_dir_all(&d).map_err(|e| format!("couldn't remove the game brain: {e}"))?;
    }
    Ok(())
}

fn free_bytes(at: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(at.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: statvfs fills the struct it's given; the path lives until the call returns.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

fn run(step: &str, c: &mut Command) -> Result<String, String> {
    let o = c.stdin(Stdio::null()).output().map_err(|e| format!("{step}: {e}"))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&o.stderr);
    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let last: String = last.chars().take(200).collect();
    Err(if last.is_empty() { format!("{step} didn't work.") } else { format!("{step} didn't work: {last}") })
}

fn sha256(f: &Path) -> Result<String, String> {
    let o = Command::new("sha256sum").arg(f).output().map_err(|_| "sha256sum isn't on this PC".to_string())?;
    Ok(String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string())
}

/// Downloads and checks everything, step by step (`hearth-pilot brain-get`, run by start_get). `cpu` gets PyTorch for
/// the processor instead (only for the test that runs it where there's no graphics card).
pub fn get(cpu: bool) -> Result<(), String> {
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| format!("couldn't make the game brain's folder: {e}"))?;
    let pid = std::process::id();
    let say = |stage: &str, step: &str| {
        println!("{step}");
        write_progress(json!({"running": true, "stage": stage, "step": step, "pid": pid}));
    };
    let fail = |why: String| {
        write_progress(json!({"running": false, "error": why}));
        why
    };
    let r = (|| -> Result<(), String> {
        if !cpu {
            card()?;
        }
        let need = if ckpt().is_file() { NEEDS_FREE / 2 } else { NEEDS_FREE };
        if let Some(free) = free_bytes(&d) {
            if free < need {
                return Err(format!("The game brain needs about {} GB free, and this PC has {:.1} GB. Free some space, then try again.", need >> 30, free as f64 / (1u64 << 30) as f64));
            }
        }
        let _ = std::fs::remove_file(d.join("ready.json"));
        std::fs::write(d.join("nitro.py"), SCRIPT).map_err(|e| e.to_string())?;

        say("python", "Making its own Python");
        if !python().is_file() {
            run("Making its own Python", Command::new("python3").args(["-m", "venv"]).arg(d.join("env")))
                .map_err(|e| format!("{e} (Hearth needs python3-venv; it's part of Hearth OS)"))?;
        }
        let pip = |what: &str, args: &[&str]| -> Result<String, String> {
            run(what, Command::new(python()).args(["-I", "-m", "pip", "install", "--no-input", "--disable-pip-version-check", "--progress-bar", "off"]).args(args))
        };
        say("torch", if cpu { "Getting PyTorch for the processor" } else { "Getting PyTorch for the graphics card (about 3 GB)" });
        pip("Getting PyTorch", &["--index-url", if cpu { TORCH_CPU } else { TORCH_CARD }, "torch"])?;
        say("parts", "Getting NitroGen's other parts");
        pip("Getting NitroGen's other parts", &NEEDS)?;

        say("code", "Getting NitroGen's code");
        let tar = d.join("code.tar.gz");
        run("Getting NitroGen's code", Command::new("curl").args(["-fsSL", "--retry", "3", "--max-time", "600", "-o"]).arg(&tar).arg(CODE_URL))?;
        let new = d.join("code-new");
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
        run("Unpacking NitroGen's code", Command::new("tar").args(["-xzf"]).arg(&tar).arg("-C").arg(&new).args(["--strip-components=1", "--wildcards", "*/nitrogen/*", "*/LICENSE"]))?;
        let _ = std::fs::remove_file(&tar);
        for (f, want) in CODE_FILES {
            if sha256(&new.join(f))? != want {
                let _ = std::fs::remove_dir_all(&new);
                return Err("NitroGen's code didn't match the copy Hearth Pilot was made for, so it wasn't kept. Try again later.".into());
            }
        }
        let code = d.join("code");
        let _ = std::fs::remove_dir_all(&code);
        std::fs::rename(&new, &code).map_err(|e| e.to_string())?;
        let site = run("Finding its Python's folder", Command::new(python()).args(["-I", "-c", "import sysconfig; print(sysconfig.get_paths()['purelib'])"]))?;
        std::fs::write(Path::new(site.trim()).join("hearth-nitrogen.pth"), format!("{}\n", code.display())).map_err(|e| e.to_string())?;

        let part = ckpt().with_extension("pt.part");
        if !ckpt().is_file() {
            say("model", "Downloading the model (about 2 GB)");
            run("Downloading the model", Command::new("curl").args(["-fsSL", "--retry", "5", "--retry-delay", "3", "-C", "-", "-o"]).arg(&part).arg(MODEL_URL))?;
            say("check", "Checking the model");
            if sha256(&part)? != MODEL_SHA256 {
                let _ = std::fs::remove_file(&part);
                return Err("The downloaded model didn't match NVIDIA's own check, so it wasn't kept. Try again.".into());
            }
            std::fs::rename(&part, ckpt()).map_err(|e| e.to_string())?;
        }
        say("ready", "Getting it ready");
        let out = run(
            "Getting it ready",
            Command::new(python()).arg("-I").arg(d.join("nitro.py")).arg("ready").arg("--ckpt").arg(ckpt()).env("HF_HOME", d.join("hf")).current_dir(&d),
        )?;
        let v: Value = serde_json::from_str(out.lines().last().unwrap_or("{}")).unwrap_or(Value::Null);
        if v["ok"].as_bool() != Some(true) {
            return Err(v["why"].as_str().unwrap_or("The game brain didn't start.").to_string());
        }
        let freeze = run("Listing its parts", Command::new(python()).args(["-I", "-m", "pip", "freeze"])).unwrap_or_default();
        hearth_ui::settings_file::write_json(&d.join("ready.json"), &json!({"at": hearth_ui::time::now(), "cpu": cpu, "parts": freeze.lines().collect::<Vec<_>>()})).map_err(|e| e.to_string())?;
        Ok(())
    })();
    match r {
        Ok(()) => {
            write_progress(json!({"running": false, "error": ""}));
            Ok(())
        }
        Err(e) => Err(fail(e)),
    }
}

/// The game brain, running: one process on the graphics card, kept while the game is played.
pub struct Brain {
    child: Child,
    sock: UnixStream,
    pub card: String,
    names: Vec<String>,
}

impl Drop for Brain {
    fn drop(&mut self) {
        let _ = self.sock.write_all(b"{\"op\":\"bye\"}\n");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One look's plan: the moves in order, each MOVE_MS long.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub moves: Vec<State>,
}

impl Brain {
    /// Loads the model onto the card (about half a minute the first time). `device` "cpu" only for the test.
    pub fn start(device: &str) -> Result<Brain, String> {
        let d = dir();
        if !ckpt().is_file() || !python().is_file() {
            return Err("The game brain isn't downloaded. Get it in Settings \u{203a} Game brain.".into());
        }
        // the program's own copy of nitro.py is the one that runs
        std::fs::write(d.join("nitro.py"), SCRIPT).map_err(|e| e.to_string())?;
        let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| d.clone());
        let sock = rt.join(format!("hearth-pilot-brain-{}.sock", std::process::id()));
        // what the brain says on stderr while it loads, to tell you why if it stops
        let log = rt.join(format!("hearth-pilot-brain-{}.log", std::process::id()));
        let err = std::fs::File::create(&log).map(Stdio::from).unwrap_or_else(|_| Stdio::null());
        let mut child = Command::new(python())
            .arg("-I")
            .arg(d.join("nitro.py"))
            .args(["serve", "--once", "--device", device])
            .arg("--ckpt")
            .arg(ckpt())
            .arg("--sock")
            .arg(&sock)
            .env("HF_HOME", d.join("hf"))
            .env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .current_dir(&d)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(err)
            .spawn()
            .map_err(|_| "The game brain couldn't start. Get it again in Settings \u{203a} Game brain.".to_string())?;
        let out = child.stdout.take().ok_or("The game brain didn't answer.")?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // its first line of ours: {"ready": ...} (anything else on stdout is passed over)
            let mut r = BufReader::new(out);
            let mut l = String::new();
            loop {
                l.clear();
                if r.read_line(&mut l).unwrap_or(0) == 0 || ready_line(&l).is_some() {
                    break;
                }
            }
            let _ = tx.send(l);
        });
        let line = match rx.recv_timeout(Duration::from_secs(240)) {
            Ok(l) => l,
            Err(_) => {
                let _ = child.kill();
                return Err("The game brain took too long to load onto the graphics card. Try again.".into());
            }
        };
        let v = ready_line(&line).unwrap_or(Value::Null);
        if v["ready"].as_bool() != Some(true) {
            // it may still be closing: wait a moment for how it ended before stopping it
            let mut status = None;
            for _ in 0..30 {
                if let Ok(Some(st)) = child.try_wait() {
                    status = Some(st);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if status.is_none() {
                let _ = child.kill();
                let _ = child.wait();
            }
            let said = std::fs::read_to_string(&log).unwrap_or_default();
            let _ = std::fs::remove_file(&log);
            return Err(match v["why"].as_str() {
                Some(w) => w.to_string(),
                None => stopped_why(status, &said),
            });
        }
        let _ = std::fs::remove_file(&log);
        let sock = UnixStream::connect(&sock).map_err(|_| "Hearth Pilot couldn't reach the game brain.".to_string())?;
        let names = v["names"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default();
        Ok(Brain { child, sock, card: v["card"].as_str().unwrap_or("graphics card").to_string(), names })
    }

    /// The next moves from one 256 x 256 picture of the game.
    pub fn plan(&mut self, rgb: &[u8]) -> Result<Plan, String> {
        if rgb.len() != SIDE * SIDE * 3 {
            return Err("the picture isn't 256 x 256".into());
        }
        self.sock.write_all(b"{\"op\":\"plan\"}\n").and_then(|_| self.sock.write_all(rgb)).map_err(|_| "The game brain stopped.".to_string())?;
        let mut line = Vec::new();
        let mut b = [0u8; 1];
        loop {
            match self.sock.read(&mut b) {
                Ok(1) if b[0] == b'\n' => break,
                Ok(1) => line.push(b[0]),
                _ => return Err("The game brain stopped.".into()),
            }
        }
        let v: Value = serde_json::from_slice(&line).map_err(|_| "The game brain's answer couldn't be read.".to_string())?;
        if let Some(why) = v["why"].as_str() {
            return Err(why.to_string());
        }
        Ok(Plan { moves: to_moves(&v, &self.names) })
    }
}

/// NitroGen's moves (sticks -1 to 1 with down positive, 21 named buttons on or off) as the virtual controller's. Start,
/// Back and Guide are never pressed (NitroGen's own player leaves them out too: menus and pausing are yours); the
/// right-hand buttons it names RIGHT_* aren't a controller's and are left out, as upstream does.
pub fn to_moves(v: &Value, names: &[String]) -> Vec<State> {
    let pair = |key: &str, i: usize| -> (f32, f32) {
        let p = &v[key][i];
        (p[0].as_f64().unwrap_or(0.0) as f32, p[1].as_f64().unwrap_or(0.0) as f32)
    };
    let n = v["buttons"].as_array().map(|a| a.len()).unwrap_or(0);
    (0..n)
        .map(|i| {
            let (lx, ly) = pair("j_left", i);
            let (rx, ry) = pair("j_right", i);
            let mut s = State { lx: lx.clamp(-1.0, 1.0), ly: ly.clamp(-1.0, 1.0), rx: rx.clamp(-1.0, 1.0), ry: ry.clamp(-1.0, 1.0), ..Default::default() };
            let row = &v["buttons"][i];
            for (j, name) in names.iter().enumerate() {
                if row[j].as_f64().unwrap_or(0.0) < 0.5 {
                    continue;
                }
                match name.as_str() {
                    "SOUTH" => s.set(pad::BTN_A, true),
                    "EAST" => s.set(pad::BTN_B, true),
                    "WEST" => s.set(pad::BTN_X, true),
                    "NORTH" => s.set(pad::BTN_Y, true),
                    "LEFT_SHOULDER" => s.set(pad::BTN_LB, true),
                    "RIGHT_SHOULDER" => s.set(pad::BTN_RB, true),
                    "LEFT_THUMB" => s.set(pad::BTN_LS, true),
                    "RIGHT_THUMB" => s.set(pad::BTN_RS, true),
                    "LEFT_TRIGGER" => s.lt = 1.0,
                    "RIGHT_TRIGGER" => s.rt = 1.0,
                    "DPAD_UP" => s.dy = -1,
                    "DPAD_DOWN" => s.dy = 1,
                    "DPAD_LEFT" => s.dx = -1,
                    "DPAD_RIGHT" => s.dx = 1,
                    _ => {}
                }
            }
            s
        })
        .collect()
}

/// Parts of the screen Hearth Pilot's own overlays cover while it plays, in the screen's own points: the orange edge,
/// the chip on top, the steps panel on the right and the bar at the bottom (bar.rs). The brain sees the game without
/// them.
pub const COVERED: (u32, u32, u32, u32) = (8, 48, 404, 104); // left, top, right, bottom

/// A picture from grim (PPM: "P6", width, height, 255, then RGB): (width, height, pixels).
pub fn parse_ppm(b: &[u8]) -> Option<(usize, usize, &[u8])> {
    let mut i = 0;
    let mut fields = Vec::new();
    while fields.len() < 4 {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'#') {
            if b[i] == b'#' {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            i += 1;
        }
        let s = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        if s == i {
            return None;
        }
        fields.push(std::str::from_utf8(&b[s..i]).ok()?.to_string());
    }
    i += 1;
    if fields[0] != "P6" || fields[3] != "255" {
        return None;
    }
    let (w, h): (usize, usize) = (fields[1].parse().ok()?, fields[2].parse().ok()?);
    (b.len() >= i + w * h * 3).then(|| (w, h, &b[i..i + w * h * 3]))
}

/// The part (x, y, w, h) of a w x h picture, averaged down to SIDE x SIDE.
pub fn shrink(px: &[u8], w: usize, crop: (usize, usize, usize, usize)) -> Vec<u8> {
    let (cx, cy, cw, ch) = crop;
    let mut out = vec![0u8; SIDE * SIDE * 3];
    for oy in 0..SIDE {
        let y0 = cy + oy * ch / SIDE;
        let y1 = (cy + (oy + 1) * ch / SIDE).max(y0 + 1);
        for ox in 0..SIDE {
            let x0 = cx + ox * cw / SIDE;
            let x1 = (cx + (ox + 1) * cw / SIDE).max(x0 + 1);
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                let row = y * w * 3;
                for x in x0..x1 {
                    let p = row + x * 3;
                    sum[0] += px[p] as u32;
                    sum[1] += px[p + 1] as u32;
                    sum[2] += px[p + 2] as u32;
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let o = (oy * SIDE + ox) * 3;
            for c in 0..3 {
                out[o + c] = (sum[c] / n) as u8;
            }
        }
    }
    out
}

/// The part of a picture taken at `scale` (image pixels for each of the screen's points) the brain looks at.
pub fn crop(w: usize, h: usize, scale: f64) -> (usize, usize, usize, usize) {
    let (l, t, r, b) = COVERED;
    let px = |v: u32| (v as f64 * scale).round() as usize;
    let (x, y) = (px(l).min(w.saturating_sub(1)), px(t).min(h.saturating_sub(1)));
    let cw = w.saturating_sub(x + px(r)).max(1);
    let ch = h.saturating_sub(y + px(b)).max(1);
    (x, y, cw, ch)
}

/// Looks at the game: the screen as small as it can be taken while the part the brain sees stays at least 256 across,
/// cropped and shrunk to 256 x 256. Desktop Mode only (in Game Mode the screen can't be read).
pub struct Eyes {
    scale: f64,
}

impl Eyes {
    pub fn new() -> Result<Eyes, String> {
        let (w, h, _) = grab_at(0.25)?;
        let (lw, lh) = (w as f64 / 0.25, h as f64 / 0.25);
        let (l, t, r, b) = COVERED;
        let short = (lw - (l + r) as f64).min(lh - (t + b) as f64).max(64.0);
        Ok(Eyes { scale: (SIDE as f64 / short).clamp(0.1, 1.0) })
    }

    pub fn look(&self) -> Result<Vec<u8>, String> {
        let (w, h, px) = grab_at(self.scale)?;
        Ok(shrink(&px, w, crop(w, h, self.scale)))
    }
}

fn grab_at(scale: f64) -> Result<(usize, usize, Vec<u8>), String> {
    let o = Command::new("grim")
        .args(["-t", "ppm", "-s", format!("{scale:.3}").as_str(), "-"])
        .envs(hearth_helper::tools::session::env())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "The game can't be seen: grim isn't on this PC.".to_string())?;
    if !o.status.success() {
        return Err("The game can't be seen here. Real-time play works in Desktop Mode; in Game Mode the screen can't be read.".into());
    }
    let (w, h, px) = parse_ppm(&o.stdout).ok_or("The picture of the game couldn't be read.")?;
    Ok((w, h, px.to_vec()))
}

/// The brain's {"ready": ...} line, or None for anything else it printed.
fn ready_line(l: &str) -> Option<Value> {
    serde_json::from_str::<Value>(l.trim()).ok().filter(|v| v.get("ready").is_some())
}

/// Why the brain stopped while loading without saying so, in words: out of memory when the system ended it, else its
/// own last error line.
fn stopped_why(status: Option<std::process::ExitStatus>, said: &str) -> String {
    use std::os::unix::process::ExitStatusExt;
    if status.and_then(|s| s.signal()) == Some(9) {
        return "The game brain ran out of memory while loading: close other games or apps, then try again.".into();
    }
    match said.lines().rev().map(str::trim).find(|l| !l.is_empty()) {
        Some(l) => format!("The game brain stopped while loading: {}", l.chars().take(300).collect::<String>()),
        None => "The game brain stopped while loading. Try again.".into(),
    }
}

/// `hearth-pilot brain-check [N]`: loads the model and plans moves from a test picture N times; prints the timings.
pub fn check(device: &str, n: usize) -> Result<String, String> {
    let o = Command::new(python())
        .arg("-I")
        .arg(dir().join("nitro.py"))
        .args(["check", "--device", device, "--n", n.max(1).to_string().as_str()])
        .arg("--ckpt")
        .arg(ckpt())
        .env("HF_HOME", dir().join("hf"))
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .current_dir(dir())
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "The game brain isn't downloaded.".to_string())?;
    let out = String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("").to_string();
    let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    if v["ok"].as_bool() != Some(true) {
        let err = String::from_utf8_lossy(&o.stderr);
        let tail: String = err.lines().rev().take(3).collect::<Vec<_>>().join(" | ");
        return Err(v["why"].as_str().map(String::from).unwrap_or(format!("the check didn't run: {tail}")));
    }
    // the moves it planned, as the controller would press them, so the names line up end to end
    let names: Vec<String> = v["names"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default();
    let first = json!({"j_left": [v["first_move"]["j_left"]], "j_right": [v["first_move"]["j_right"]], "buttons": [v["first_move"]["buttons"]]});
    let press = to_moves(&first, &names).first().map(|s| s.words()).unwrap_or_default();
    // then the way a game is played: the server on its socket, a picture from Rust, the moves back
    let started = Instant::now();
    // (what the check above found stays in the answer if this part fails)
    let mut b = Brain::start(device).map_err(|e| format!("{out}\nthrough the socket: {e}"))?;
    let loaded = started.elapsed().as_secs_f64();
    let pic: Vec<u8> = (0..SIDE * SIDE).flat_map(|i| [(i % SIDE) as u8, (i / SIDE) as u8, 128]).collect();
    let t = Instant::now();
    let plan = b.plan(&pic)?;
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    Ok(format!(
        "{out}\nfirst move on the controller: {}\nthrough the socket: loaded in {loaded:.0} s, {} moves planned in {ms:.0} ms on {}",
        if press.is_empty() { "nothing held".into() } else { press },
        plan.moves.len(),
        b.card
    ))
}

/// How a real-time game is going, for the panel (board "Playing"), measured as it plays: "on the NVIDIA GeForce RTX
/// 4070 · 30 moves a second · sees the game 9 times a second".
pub fn speed_words(card: &str, moves_a_second: f64, looks_a_second: f64) -> String {
    format!("on the {card} \u{b7} {moves_a_second:.0} moves a second \u{b7} sees the game {looks_a_second:.0} times a second")
}

/// When a look was taken and the moves planned from it: the move to press now, `at` later (None once they run out).
pub fn move_at(plan_started: Instant, now: Instant, moves: &[State]) -> Option<State> {
    let i = (now.saturating_duration_since(plan_started).as_secs_f64() * 1000.0 / MOVE_MS) as usize;
    moves.get(i).copied()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_ready_line_counts_and_a_stop_says_why() {
        assert!(ready_line("Loading weights...\n").is_none());
        assert!(ready_line("{\"other\": 1}").is_none());
        assert_eq!(ready_line("{\"ready\": true, \"card\": \"x\"}\n").unwrap()["ready"], true);
        use std::os::unix::process::ExitStatusExt;
        let killed = std::process::ExitStatus::from_raw(9);
        assert!(stopped_why(Some(killed), "").contains("ran out of memory"));
        let failed = std::process::ExitStatus::from_raw(1 << 8);
        assert_eq!(stopped_why(Some(failed), "Traceback\n  File x\nOSError: no room\n\n"), "The game brain stopped while loading: OSError: no room");
        assert_eq!(stopped_why(None, ""), "The game brain stopped while loading. Try again.");
    }

    use super::*;

    fn names() -> Vec<String> {
        ["BACK", "DPAD_DOWN", "DPAD_LEFT", "DPAD_RIGHT", "DPAD_UP", "EAST", "GUIDE", "LEFT_SHOULDER", "LEFT_THUMB", "LEFT_TRIGGER", "NORTH", "RIGHT_BOTTOM", "RIGHT_LEFT", "RIGHT_RIGHT", "RIGHT_SHOULDER", "RIGHT_THUMB", "RIGHT_TRIGGER", "RIGHT_UP", "SOUTH", "START", "WEST"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    fn row(on: &[&str]) -> Vec<u8> {
        names().iter().map(|n| on.contains(&n.as_str()) as u8).collect()
    }

    #[test]
    fn nitrogens_buttons_land_on_the_right_controller_buttons() {
        let v = json!({"j_left": [[0.5, 1.0], [0.0, 0.0]], "j_right": [[-1.0, 0.0], [0.0, 0.0]],
            "buttons": [row(&["SOUTH", "RIGHT_TRIGGER", "DPAD_UP"]), row(&["EAST", "WEST", "NORTH", "LEFT_SHOULDER"])]});
        let m = to_moves(&v, &names());
        assert_eq!(m.len(), 2);
        assert!(m[0].is(pad::BTN_A) && !m[0].is(pad::BTN_B));
        assert_eq!((m[0].rt, m[0].dy, m[0].lx, m[0].ly, m[0].rx), (1.0, -1, 0.5, 1.0, -1.0), "down stays positive, as the pad's");
        assert!(m[1].is(pad::BTN_B) && m[1].is(pad::BTN_X) && m[1].is(pad::BTN_Y) && m[1].is(pad::BTN_LB));
    }

    #[test]
    fn menus_are_never_pressed() {
        let v = json!({"j_left": [[0.0, 0.0]], "j_right": [[0.0, 0.0]], "buttons": [row(&["START", "BACK", "GUIDE", "RIGHT_UP"])]});
        let m = to_moves(&v, &names());
        assert_eq!(m[0], State::default());
    }

    #[test]
    fn a_short_or_wrong_answer_presses_nothing_odd() {
        assert!(to_moves(&json!({}), &names()).is_empty());
        let v = json!({"j_left": [[9.0, -9.0]], "j_right": [], "buttons": [[1]]});
        let m = to_moves(&v, &names());
        assert_eq!((m[0].lx, m[0].ly, m[0].rx), (1.0, -1.0, 0.0));
        assert!(!m[0].is(pad::BTN_A), "button 0 is Back, never pressed");
    }

    #[test]
    fn grims_pictures_are_read() {
        let mut b = b"P6\n# grim\n3 2\n255\n".to_vec();
        b.extend((0..18).map(|i| i as u8));
        let (w, h, px) = parse_ppm(&b).unwrap();
        assert_eq!((w, h, px.len(), px[0], px[17]), (3, 2, 18, 0, 17));
        assert!(parse_ppm(b"P6\n3 2\n255\n\x01").is_none(), "too short");
        assert!(parse_ppm(b"P5\n1 1\n255\n\x01").is_none(), "grey isn't RGB");
    }

    #[test]
    fn the_picture_is_cropped_and_shrunk_to_256() {
        // a 600 x 400 picture: left half red, right half blue
        let (w, h) = (600, 400);
        let mut px = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 3;
                if x < w / 2 { px[p] = 200 } else { px[p + 2] = 200 }
            }
        }
        let out = shrink(&px, w, (0, 0, w, h));
        assert_eq!(out.len(), SIDE * SIDE * 3);
        assert_eq!(&out[..3], &[200, 0, 0]);
        let last = (SIDE * SIDE - 1) * 3;
        assert_eq!(&out[last..last + 3], &[0, 0, 200]);
        // only the left half: all red
        let red = shrink(&px, w, (0, 0, 300, 400));
        assert!(red.chunks(3).all(|c| c == [200, 0, 0]));
    }

    #[test]
    fn pilots_own_overlays_are_cropped_out() {
        // a 1920 x 1080 screen taken at half size
        let (x, y, cw, ch) = crop(960, 540, 0.5);
        assert_eq!((x, y), (4, 24));
        assert_eq!(cw, 960 - 4 - 202);
        assert_eq!(ch, 540 - 24 - 52);
        assert!(cw >= SIDE && ch >= SIDE);
        assert_eq!(crop(10, 10, 1.0).2, 1, "a tiny picture still gives a part");
    }

    #[test]
    fn moves_follow_the_models_own_timing() {
        let t = Instant::now();
        let moves = vec![State { dx: 1, ..Default::default() }, State { dx: -1, ..Default::default() }];
        assert_eq!(move_at(t, t, &moves).map(|s| s.dx), Some(1));
        assert_eq!(move_at(t, t + Duration::from_millis(20), &moves).map(|s| s.dx), Some(-1));
        assert_eq!(move_at(t, t + Duration::from_millis(40), &moves), None, "16 moves last about a quarter second");
    }

    #[test]
    fn the_card_rules_are_plain() {
        assert!(card_why(&["0x1002".into()]).contains("AMD"));
        assert!(card_why(&["0x10de".into()]).contains("driver"));
        assert!(card_why(&[]).contains("none"));
        assert!(Have::Getting("Downloading the model".into(), Some(0.5)).words().ends_with("(50%)"));
        assert_eq!(speed_words("RTX 4070", 30.0, 9.4), "on the RTX 4070 \u{b7} 30 moves a second \u{b7} sees the game 9 times a second");
    }

    #[test]
    fn the_model_and_code_are_pinned() {
        assert!(MODEL_URL.contains("/resolve/584c8dded734d032f07a4bcc0ccb330e703298c4/"));
        assert_eq!(MODEL_SHA256.len(), 64);
        assert!(CODE_URL.ends_with("32608444660950ffda95e1e57c79632ad65bea10.tar.gz"));
        assert!(CODE_FILES.iter().all(|(_, h)| h.len() == 64));
        assert!(SCRIPT.contains("AF_UNIX") && !SCRIPT.contains("import pickle"), "the socket is local and nothing is unpickled from it");
    }

    #[test]
    fn settings_apps_read_every_state() {
        assert_eq!(state_json(&Have::Ready("RTX 5070".into()))["card"], "RTX 5070");
        assert_eq!(state_json(&Have::NotDownloaded)["state"], "not");
        let g = state_json(&Have::Getting("Downloading the model".into(), Some(0.5)));
        assert_eq!((g["state"].as_str(), g["frac"].as_f64()), (Some("getting"), Some(0.5)));
        assert_eq!(state_json(&Have::NoCard("no card".into()))["words"], "no card");
        assert_eq!(state_json(&Have::Broken("stopped".into()))["state"], "broken");
    }
}
