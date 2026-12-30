//! Talks to service.py, Cadence's long-running YouTube Music helper, over
//! JSON lines. Also installs the helper's Python environment and fetches art.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use serde_json::{Value, json};

use crate::library::{cache_dir, data_dir};

const SCRIPT: &str = include_str!("../service.py");

pub type Reply = Result<Value, String>;
type Done = Box<dyn FnOnce(Reply) + Send>;
type Progress = Box<dyn Fn(f32) + Send>;

#[derive(Default)]
struct Waiting {
    done: HashMap<u64, Done>,
    progress: HashMap<u64, Progress>,
}

struct Running {
    child: Child,
    stdin: ChildStdin,
}

pub struct Service {
    running: Mutex<Option<Running>>,
    waiting: Arc<Mutex<Waiting>>,
    next: AtomicU64,
    /// Sent again whenever the helper restarts.
    cookies: Mutex<Option<String>>,
}

pub fn venv() -> PathBuf {
    data_dir().join("venv")
}

pub fn python() -> PathBuf {
    venv().join("bin/python")
}

/// Whether the Python environment has what the helper imports.
pub fn installed() -> bool {
    let site = venv().join("lib");
    let has = |name: &str| {
        std::fs::read_dir(&site).ok().into_iter().flatten().flatten().any(|py| py.path().join("site-packages").join(name).is_dir())
    };
    python().is_file() && has("ytmusicapi") && has("yt_dlp")
}

fn script_path() -> PathBuf {
    data_dir().join("service.py")
}

impl Service {
    pub fn new() -> Arc<Service> {
        Arc::new(Service {
            running: Mutex::new(None),
            waiting: Arc::new(Mutex::new(Waiting::default())),
            next: AtomicU64::new(1),
            cookies: Mutex::new(None),
        })
    }

    fn spawn(&self) -> Result<Running, String> {
        let path = script_path();
        if std::fs::read_to_string(&path).ok().as_deref() != Some(SCRIPT) {
            let _ = std::fs::create_dir_all(data_dir());
            std::fs::write(&path, SCRIPT).map_err(|e| format!("Couldn't write the helper: {e}"))?;
        }
        let mut child = Command::new(python())
            .arg("-I")
            .arg(&path)
            .env("PYTHONUNBUFFERED", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Couldn't start the music service: {e}"))?;
        let stdout = child.stdout.take().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        if let Some(spec) = self.cookies.lock().unwrap().clone() {
            let _ = writeln!(stdin, "{}", json!({"id": 0, "op": "cookies", "spec": spec}));
        }
        let waiting = self.waiting.clone();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(value) = serde_json::from_str::<Value>(&line) else { continue };
                let id = value["id"].as_u64().unwrap_or(0);
                if let Some(fraction) = value["progress"].as_f64() {
                    if let Some(progress) = waiting.lock().unwrap().progress.get(&id) {
                        progress(fraction as f32);
                    }
                    continue;
                }
                let done = {
                    let mut w = waiting.lock().unwrap();
                    w.progress.remove(&id);
                    w.done.remove(&id)
                };
                if let Some(done) = done {
                    if value["ok"].as_bool() == Some(true) {
                        done(Ok(value["data"].clone()));
                    } else {
                        done(Err(value["error"].as_str().unwrap_or("Something went wrong").to_string()));
                    }
                }
            }
            // The helper exited: fail whatever was still waiting.
            let waiting = std::mem::take(&mut *waiting.lock().unwrap());
            for (_, done) in waiting.done {
                done(Err("The music service stopped".into()));
            }
        });
        Ok(Running { child, stdin })
    }

    fn write(&self, request: &Value) -> Result<(), String> {
        let mut running = self.running.lock().unwrap();
        for _ in 0..2 {
            let alive = running.as_mut().is_some_and(|r| matches!(r.child.try_wait(), Ok(None)));
            if !alive {
                *running = Some(self.spawn()?);
            }
            let r = running.as_mut().unwrap();
            if writeln!(r.stdin, "{request}").and_then(|_| r.stdin.flush()).is_ok() {
                return Ok(());
            }
            *running = None;
        }
        Err("The music service isn't responding".into())
    }

    pub fn request(&self, request: Value, done: impl FnOnce(Reply) + Send + 'static) -> u64 {
        self.request_with_progress(request, None::<fn(f32)>, done)
    }

    pub fn request_with_progress(
        &self,
        mut request: Value,
        progress: Option<impl Fn(f32) + Send + 'static>,
        done: impl FnOnce(Reply) + Send + 'static,
    ) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        request["id"] = id.into();
        {
            let mut w = self.waiting.lock().unwrap();
            w.done.insert(id, Box::new(done));
            if let Some(progress) = progress {
                w.progress.insert(id, Box::new(progress));
            }
        }
        if let Err(error) = self.write(&request) {
            let done = self.waiting.lock().unwrap().done.remove(&id);
            if let Some(done) = done {
                done(Err(error));
            }
        }
        id
    }

    /// A request nobody waits for the answer to.
    pub fn tell(&self, request: Value) {
        self.request(request, |_| {});
    }

    pub fn set_cookies(&self, spec: Option<String>) {
        *self.cookies.lock().unwrap() = spec.clone();
        self.tell(json!({"op": "cookies", "spec": spec}));
    }

    /// Starts the helper ahead of the first request, so that one is fast too.
    pub fn warm_up(&self) {
        let _ = self.write(&json!({"id": 0, "op": "prefetch", "videos": []}));
    }

    pub fn stop(&self) {
        if let Some(mut r) = self.running.lock().unwrap().take() {
            let _ = r.child.kill();
            let _ = r.child.wait();
        }
    }
}

/// Creates the Python environment with ytmusicapi and yt-dlp.
pub fn install(done: impl FnOnce(Result<(), String>) + Send + 'static) {
    thread::spawn(move || {
        let venv = venv();
        let step = |program: &Path, args: &[&str], what: &str| -> Result<(), String> {
            let output = Command::new(program)
                .args(args)
                .stdin(Stdio::null())
                .output()
                .map_err(|e| format!("Couldn't {what}: {e}"))?;
            if output.status.success() {
                return Ok(());
            }
            let err = String::from_utf8_lossy(&output.stderr);
            let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error");
            Err(format!("Couldn't {what}: {}", last.trim()))
        };
        let result = (|| {
            step(Path::new("python3"), &["-m", "venv", &venv.to_string_lossy()], "create a Python environment")?;
            step(
                &venv.join("bin/pip"),
                &["install", "--quiet", "--upgrade", "yt-dlp[default]", "ytmusicapi", "mutagen", "deno"],
                "download the YouTube Music libraries",
            )
        })();
        done(result);
    });
}

/// Browsers yt-dlp can borrow a YouTube sign-in from: (label, spec).
pub fn browsers() -> Vec<(String, String)> {
    let home = crate::library::home();
    let candidates = [
        ("Chromium", ".var/app/org.chromium.Chromium/config/chromium", "chromium"),
        ("Chromium", ".config/chromium", "chromium"),
        ("Chrome", ".var/app/com.google.Chrome/config/google-chrome", "chrome"),
        ("Chrome", ".config/google-chrome", "chrome"),
        ("Brave", ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser", "brave"),
        ("Brave", ".config/BraveSoftware/Brave-Browser", "brave"),
        ("Firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox", "firefox"),
        ("Firefox", ".mozilla/firefox", "firefox"),
    ];
    let mut found: Vec<(String, String)> = Vec::new();
    for (label, dir, browser) in candidates {
        let path = home.join(dir);
        if path.is_dir() && !found.iter().any(|(l, _)| l == label) {
            found.push((label.into(), format!("{browser}:{}", path.display())));
        }
    }
    found
}

// ------------------------------------------------------------------- art

/// Side of the square covers are decoded to.
pub const ART_PX: u32 = 256;

fn art_cache() -> PathBuf {
    cache_dir().join("art")
}

/// Downloads and decodes a cover, cropped square, as RGBA. Cached on disk.
///
/// The helper downloads over a shared keep-alive session (a fresh TLS
/// handshake per cover was most of the wait) and the image is decoded here.
/// ffmpeg is the fallback when the helper can't be used.
pub fn fetch_art(service: &Service, url: &str) -> Option<Vec<u8>> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    let dir = art_cache();
    let key = format!("{:016x}", hasher.finish());
    let cached = dir.join(format!("{key}.rgba"));
    let size = (ART_PX * ART_PX * 4) as usize;
    if let Ok(data) = std::fs::read(&cached)
        && data.len() == size
    {
        return Some(data);
    }
    let _ = std::fs::create_dir_all(&dir);
    let rgba = download_art(service, url, &dir.join(format!("{key}.img"))).or_else(|| ffmpeg_art(url))?;
    if rgba.len() != size {
        return None;
    }
    let _ = std::fs::write(&cached, &rgba);
    Some(rgba)
}

fn download_art(service: &Service, url: &str, path: &Path) -> Option<Vec<u8>> {
    if !installed() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    service.request(json!({"op": "art", "url": url, "path": path.to_string_lossy()}), move |reply| {
        let _ = tx.send(reply.is_ok());
    });
    let ok = rx.recv_timeout(std::time::Duration::from_secs(20)).unwrap_or(false);
    let bytes = std::fs::read(path).ok();
    let _ = std::fs::remove_file(path);
    if !ok {
        return None;
    }
    let image = image::load_from_memory(&bytes?).ok()?;
    let square = image.resize_to_fill(ART_PX, ART_PX, image::imageops::FilterType::Lanczos3);
    Some(square.to_rgba8().into_raw())
}

fn ffmpeg_art(url: &str) -> Option<Vec<u8>> {
    let filter = format!(
        "scale={ART_PX}:{ART_PX}:force_original_aspect_ratio=increase:flags=lanczos,crop={ART_PX}:{ART_PX}"
    );
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-rw_timeout", "15000000", "-i", url, "-vf", &filter])
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(output.stdout)
}

/// Keeps the art cache from growing without bound: past 2000 covers, the
/// least recently written half goes.
pub fn prune_art() {
    thread::spawn(|| {
        let Ok(entries) = std::fs::read_dir(art_cache()) else { return };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> =
            entries.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        if files.len() <= 2000 {
            return;
        }
        files.sort();
        for (_, path) in &files[..files.len() / 2] {
            let _ = std::fs::remove_file(path);
        }
    });
}

/// A stack of art requests served newest first, so what's on screen now
/// loads before what scrolled past.
#[derive(Default)]
pub struct ArtQueue {
    stack: Mutex<Vec<String>>,
    ready: Condvar,
}

impl ArtQueue {
    pub fn push(&self, url: String) {
        self.stack.lock().unwrap().push(url);
        self.ready.notify_one();
    }

    pub fn pop(&self) -> String {
        let mut stack = self.stack.lock().unwrap();
        loop {
            if let Some(url) = stack.pop() {
                return url;
            }
            stack = self.ready.wait(stack).unwrap();
        }
    }
}
