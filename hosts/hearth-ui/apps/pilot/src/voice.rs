//! Hearing (board "Talking" and Settings › Hearing): your voice is recorded while you hold the talk key and written down
//! on this PC by whisper.cpp, the same engine Hearth Listen installs (~/.local/share/hearth/listen/bin/whisper-cli, or
//! the system's), with an English model of its own: Quick = tiny.en (75 MB), Most accurate = base.en (142 MB), each
//! checked against whisper.cpp's own SHA-1 before it's used. Your voice is never uploaded. While you talk, the words
//! so far are written down every second or so, so the bar shows them as you speak.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// (model, file part, size, SHA-1 from whisper.cpp's models/README.md)
pub const MODELS: [(&str, &str, &str, &str); 2] = [
    ("quick", "tiny.en", "75 MB", "c78c86eb1a8faa21b369bcd33207cc90d64ae9df"),
    ("accurate", "base.en", "142 MB", "137c40403d78fd54d454da0f9bd998f78703390c"),
];

pub fn home() -> PathBuf {
    hearth_ui::paths::home().join(".local/share/hearth/pilot")
}

fn model_for(hearing: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    MODELS.iter().copied().find(|m| m.0 == hearing).unwrap_or(MODELS[1])
}

pub fn model_file(hearing: &str) -> PathBuf {
    home().join("models").join(format!("ggml-{}.bin", model_for(hearing).1))
}

/// The model file to use, if there is one: Hearth Pilot's own, or the same one Hearth Listen already has.
pub fn have_model(hearing: &str) -> Option<PathBuf> {
    let own = model_file(hearing);
    if own.is_file() {
        return Some(own);
    }
    let listen = hearth_ui::paths::home().join(format!(".local/share/hearth/listen/models/ggml-{}.bin", model_for(hearing).1));
    listen.is_file().then_some(listen)
}

/// whisper-cli: the one Hearth Listen built for this PC, else the system's.
pub fn engine() -> Option<PathBuf> {
    let listen = hearth_ui::paths::home().join(".local/share/hearth/listen/bin/whisper-cli");
    if listen.is_file() {
        return Some(listen);
    }
    for n in ["whisper-cli", "whisper-cpp"] {
        for d in std::env::var("PATH").unwrap_or_default().split(':') {
            let p = Path::new(d).join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// What hearing still needs, in plain words, or None when it's ready.
pub fn missing(hearing: &str) -> Option<String> {
    if engine().is_none() {
        return Some("Hearing needs the speech engine (whisper.cpp). Get it once; it's built on this PC.".into());
    }
    if have_model(hearing).is_none() {
        let m = model_for(hearing);
        return Some(format!("Hearing needs its {} model ({}). Get it once.", if m.0 == "quick" { "Quick" } else { "Most accurate" }, m.2));
    }
    None
}

/// Starts building the engine the way Hearth Listen does (its own script, in a transient unit of your own, low
/// priority, nothing of the system changes). Progress: ~/.local/share/hearth/listen/install.json.
pub fn get_engine() -> Result<(), String> {
    let script = hearth_ui::run::shell_helper("hearth-listen-install");
    if !Path::new(&script).is_file() {
        return Err("The speech engine's installer isn't on this PC. Update Mantel from the Hearth Store.".into());
    }
    let unit = format!("--unit=hearth-pilot-hearing-{}", hearth_ui::time::now());
    let ok = Command::new("systemd-run")
        .args(["--user", unit.as_str(), "--collect", "--property=Nice=10", "--property=IOSchedulingClass=idle", "/bin/bash", script.as_str()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok { Ok(()) } else { Err("The speech engine's install couldn't start.".into()) }
}

/// The engine install's progress line ("getting whisper.cpp v1.8.7"), its error, and whether it's running.
pub fn engine_progress() -> (bool, String, String) {
    let v = hearth_ui::settings_file::read_json(&hearth_ui::paths::home().join(".local/share/hearth/listen/install.json"));
    (v.get("running").and_then(serde_json::Value::as_bool).unwrap_or(false), v.get("step").and_then(serde_json::Value::as_str).unwrap_or("").to_string(), v.get("error").and_then(serde_json::Value::as_str).unwrap_or("").to_string())
}

/// Downloads the model and checks it; Err in plain words. Blocking (run on a worker).
pub fn get_model(hearing: &str) -> Result<(), String> {
    let (_, part, _, sha1) = model_for(hearing);
    let dir = home().join("models");
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't make the models folder: {e}"))?;
    let dest = model_file(hearing);
    let tmp = dest.with_extension("part");
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{part}.bin");
    let ok = Command::new("curl").args(["-fsSL", "--retry", "3", "--max-time", "1800", "-o"]).arg(&tmp).arg(&url).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("The model couldn't be downloaded. Is the internet on?".into());
    }
    let o = Command::new("sha1sum").arg(&tmp).output().map_err(|_| "sha1sum isn't on this PC".to_string())?;
    let got = String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap_or("").to_string();
    if got != sha1 {
        let _ = std::fs::remove_file(&tmp);
        return Err("The downloaded model didn't match whisper.cpp's own check, so it wasn't kept. Try again.".into());
    }
    std::fs::rename(&tmp, &dest).map_err(|e| format!("couldn't keep the model: {e}"))
}

/// Bytes downloaded so far, for the progress bar.
pub fn model_progress(hearing: &str) -> u64 {
    std::fs::metadata(model_file(hearing).with_extension("part")).map(|m| m.len()).unwrap_or(0)
}

/// A recording in progress.
pub struct Rec {
    child: Child,
    pub file: PathBuf,
    pub started: std::time::Instant,
}

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// Starts listening (16 kHz mono, as whisper.cpp wants it).
pub fn start() -> Result<Rec, String> {
    start_named("talk")
}

/// A recording of its own (the wake word listens in one file, talking in another).
pub fn start_named(name: &str) -> Result<Rec, String> {
    let file = runtime().join(format!("hearth-pilot-{}-{name}.wav", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let child = Command::new("pw-record")
        .args(["--rate", "16000", "--channels", "1", "--format", "s16"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The microphone couldn't be opened (pw-record isn't on this PC).".to_string())?;
    Ok(Rec { child, file, started: std::time::Instant::now() })
}

/// Stops listening (Ctrl+C, so the recording is closed properly) and returns the file.
pub fn stop(mut r: Rec) -> PathBuf {
    // SAFETY: kill only sends a signal to the recorder this program started.
    unsafe {
        libc::kill(r.child.id() as i32, libc::SIGINT);
    }
    for _ in 0..50 {
        if let Ok(Some(_)) = r.child.try_wait() {
            return r.file;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = r.child.kill();
    let _ = r.child.wait();
    r.file
}

/// The samples in a WAV file (its "data" part), wherever the header puts them.
pub fn samples(bytes: &[u8]) -> &[u8] {
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = u32::from_le_bytes([bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]]) as usize;
        if id == b"data" {
            let from = i + 8;
            // a file still being written says 0 (or too much): everything after the header is the sound so far
            let to = if len == 0 || from + len > bytes.len() { bytes.len() } else { from + len };
            return &bytes[from..to - (to - from) % 2];
        }
        i += 8 + len + (len % 2);
    }
    &[]
}

/// A 16 kHz mono 16-bit WAV of these samples.
pub fn wav(pcm: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(44 + pcm.len());
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + pcm.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&16000u32.to_le_bytes());
    b.extend_from_slice(&32000u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    b.extend_from_slice(pcm);
    b
}

/// How loud the last bit was (0 to 1), for the bar's wave.
pub fn level(pcm: &[u8]) -> f32 {
    let tail = &pcm[pcm.len().saturating_sub(3200)..];
    let n = tail.len() / 2;
    if n == 0 {
        return 0.0;
    }
    let sum: f64 = tail.chunks_exact(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0).powi(2)).sum();
    ((sum / n as f64).sqrt() * 4.0).min(1.0) as f32
}

/// whisper.cpp's text, tidied: no "[BLANK_AUDIO]", "(music)" or line breaks.
pub fn tidy(out: &str) -> String {
    let mut t = String::new();
    for l in out.lines() {
        let mut l = l.trim().to_string();
        while let (Some(a), Some(b)) = (l.find(['[', '(']), l.find([']', ')'])) {
            if b < a {
                break;
            }
            l.replace_range(a..=b, "");
        }
        let l = l.trim();
        if !l.is_empty() {
            if !t.is_empty() {
                t.push(' ');
            }
            t.push_str(l);
        }
    }
    t.trim().to_string()
}

/// Writes down what was said in this recording (a copy of the sound so far is used, so it can be called while
/// recording). "" when nothing was heard.
pub fn hear(file: &Path, hearing: &str, partial: bool) -> Result<String, String> {
    let engine = engine().ok_or_else(|| missing(hearing).unwrap_or_default())?;
    // while talking, the quick model keeps up; the final words use the chosen one
    let model = if partial { have_model("quick").or_else(|| have_model(hearing)) } else { have_model(hearing).or_else(|| have_model("quick")) };
    let model = model.ok_or_else(|| missing(hearing).unwrap_or_default())?;
    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|mut f| f.read_to_end(&mut bytes)).map_err(|_| "Nothing was recorded. Is a microphone plugged in?".to_string())?;
    let pcm = samples(&bytes);
    if pcm.len() < 16000 / 4 * 2 {
        return Ok(String::new());
    }
    let copy = file.with_extension(if partial { "now.wav" } else { "all.wav" });
    std::fs::write(&copy, wav(pcm)).map_err(|e| e.to_string())?;
    let threads = std::thread::available_parallelism().map(|n| n.get().min(8)).unwrap_or(4).to_string();
    let o = Command::new(engine)
        .arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&copy)
        .args(["-nt", "-np", "-l", "en", "-t", threads.as_str()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "The speech engine couldn't start.".to_string())?;
    let _ = std::fs::remove_file(&copy);
    Ok(tidy(&String::from_utf8_lossy(&o.stdout)))
}

/// A short "done" out loud (Settings › Say a short "done" out loud).
pub fn say(words: &str) {
    let w = words.to_string();
    std::thread::spawn(move || {
        if Command::new("spd-say").args(["-w", w.as_str()]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_err() {
            let _ = Command::new("espeak-ng").arg(w.as_str()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_still_being_written_is_read() {
        let pcm: Vec<u8> = (0..4000u32).flat_map(|i| ((i as i16).wrapping_mul(7)).to_le_bytes()).collect();
        let mut w = wav(&pcm);
        assert_eq!(samples(&w), &pcm[..]);
        w[40..44].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(samples(&w).len(), pcm.len(), "a size of 0 means all that's there");
        assert!(samples(b"RIFF....WAVE").is_empty());
    }

    #[test]
    fn whisper_noise_marks_are_left_out() {
        assert_eq!(tidy(" [BLANK_AUDIO]\n Install Discord.\n (music) please\n"), "Install Discord. please");
    }

    #[test]
    fn quiet_is_quiet() {
        assert_eq!(level(&[0u8; 400]), 0.0);
        let loud: Vec<u8> = (0..1600).flat_map(|i| if i % 2 == 0 { 20000i16 } else { -20000 }.to_le_bytes()).collect();
        assert!(level(&loud) > 0.9);
    }

    #[test]
    fn the_models_are_whisper_cpps_english_ones() {
        assert!(model_file("quick").ends_with("ggml-tiny.en.bin"));
        assert!(model_file("accurate").ends_with("ggml-base.en.bin"));
        assert!(model_file("nonsense").ends_with("ggml-base.en.bin"));
    }
}
