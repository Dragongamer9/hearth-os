//! Desktop capture at a fixed cadence. A bounded queue keeps encoding and disk
//! writes off the compositor; timestamps preserve playback speed under load.
use crate::state::Lumen;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen, TextureMapping, damage::OutputDamageTracker,
            gles::GlesTexture,
        },
    },
    output::Output,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Physical, Rectangle, Size, Transform},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub fn request_path(socket: &std::ffi::OsStr) -> PathBuf {
    let path = crate::screenshot::request_path(socket);
    path.with_file_name(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .replace("screenshot-request-", "recorder-request-"),
    )
}
fn status_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".status.json");
    name.into()
}
fn status(path: &Path, value: serde_json::Value) {
    let dst = status_path(path);
    let temp = dst.with_extension("json.tmp");
    if std::fs::write(&temp, value.to_string()).is_ok() {
        let _ = std::fs::rename(temp, dst);
    }
}

#[derive(Default)]
pub struct RecordingState {
    active: Option<Capture>,
    indicator: Option<(
        u32,
        smithay::backend::renderer::element::memory::MemoryRenderBuffer,
    )>,
}
struct Capture {
    output: Output,
    size: Size<i32, Physical>,
    scale: f64,
    texture: GlesTexture,
    tracker: OutputDamageTracker,
    frames: mpsc::SyncSender<Frame>,
    done: mpsc::Receiver<Result<u64, String>>,
    dropped: Arc<AtomicU64>,
    pending: Arc<AtomicU64>,
    stopped_at: Arc<Mutex<Option<Instant>>>,
    path: PathBuf,
    token: String,
    owner: u32,
    fps: u32,
    started: Instant,
    next: Instant,
    last_status: Instant,
    stopping: bool,
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.stopped_at
            .lock()
            .unwrap()
            .get_or_insert_with(Instant::now);
    }
}
struct Frame {
    pixels: Vec<u8>,
    at: Instant,
}

fn validate(path: &Path, fps: u32, quality: &str, audio: &str, token: &str) -> Result<(), String> {
    if !path.is_absolute() || path.extension().and_then(|s| s.to_str()) != Some("webm") {
        return Err("Choose an absolute .webm output path".into());
    }
    if path.exists() {
        return Err("The output file already exists; choose a new name".into());
    }
    if ![30, 60, 120].contains(&fps) {
        return Err("Choose 30, 60 or 120 fps".into());
    }
    if !["high", "ultra"].contains(&quality) || !["off", "desktop", "microphone"].contains(&audio) {
        return Err("Invalid recording settings".into());
    }
    if token.is_empty()
        || token.len() > 128
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("Invalid recording identifier".into());
    }
    Ok(())
}

impl Lumen {
    pub fn stop_recording(&mut self) {
        if let Some(capture) = self.recording.active.as_mut() {
            if capture.stopping {
                return;
            }
            capture.stopping = true;
            *capture.stopped_at.lock().unwrap() = Some(Instant::now());
            // Disconnect the frame producer. The worker closes stdin and lets
            // FFmpeg write WebM's index; never kill a healthy encoder on Stop.
            let (dummy, _) = mpsc::sync_channel(1);
            capture.frames = dummy;
            status(&capture.path, serde_json::json!({"state":"saving"}));
            self.queue_redraw_all();
        }
    }

    fn start_recording(&mut self, request: &serde_json::Value) -> Result<(), String> {
        if self.recording.active.is_some() {
            return Err("A recording is already active or saving".into());
        }
        if self.locked || self.greeter.is_some() || self.auth.is_some() {
            return Err("Unlock the desktop before recording".into());
        }
        let path = PathBuf::from(request["path"].as_str().unwrap_or_default());
        let fps = request["fps"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        let quality = request["quality"].as_str().unwrap_or_default();
        let audio = request["audio"].as_str().unwrap_or_default();
        let token = request["token"].as_str().unwrap_or_default().to_string();
        validate(&path, fps, quality, audio, &token)?;
        let owner = request["pid"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 1)
            .ok_or("Invalid recorder process")?;
        let output = self
            .output_under(self.pointer.current_location())
            .ok_or("No display available")?;
        let size = output
            .current_transform()
            .transform_size(output.current_mode().ok_or("Display is inactive")?.size);
        if size.w < 2 || size.h < 2 {
            return Err("Display size is too small".into());
        }
        let scale = output.current_scale().fractional_scale();
        std::fs::create_dir_all(path.parent().ok_or("Invalid recordings folder")?)
            .map_err(|e| e.to_string())?;
        let texture = self
            .backend
            .renderer()
            .create_buffer(
                Fourcc::Abgr8888,
                size.to_logical(1).to_buffer(1, Transform::Normal),
            )
            .map_err(|e| e.to_string())?;
        let (frames, rx) = mpsc::sync_channel(2);
        let (done_tx, done) = mpsc::channel();
        let dropped = Arc::new(AtomicU64::new(0));
        let stopped_at = Arc::new(Mutex::new(None));
        let worker_stop = stopped_at.clone();
        let pending = Arc::new(AtomicU64::new(0));
        let worker_pending = pending.clone();
        let now = Instant::now();
        let worker_path = path.clone();
        let quality = quality.to_string();
        let audio = audio.to_string();
        let log_path = crate::config::state_dir().join(format!("recorder-{token}.log"));
        std::thread::Builder::new()
            .name("lumen-webm-encoder".into())
            .spawn(move || {
                let result = encode(
                    rx,
                    &worker_path,
                    size.w,
                    size.h,
                    fps,
                    &quality,
                    &audio,
                    &log_path,
                    worker_stop,
                    worker_pending,
                );
                let _ = done_tx.send(result);
            })
            .map_err(|e| e.to_string())?;
        self.recording.active = Some(Capture {
            output,
            size,
            scale,
            texture,
            tracker: OutputDamageTracker::new(size, scale, Transform::Normal),
            frames,
            done,
            dropped,
            pending,
            stopped_at,
            path,
            token,
            owner,
            fps,
            started: now,
            next: now,
            last_status: now - Duration::from_secs(2),
            stopping: false,
        });
        self.queue_redraw_all();
        Ok(())
    }

    pub fn recording_overlay(&mut self, output: &Output) -> Vec<crate::render::LumenElement> {
        use lumen_ui::{
            Color,
            canvas::{Align, Canvas, Weight},
        };
        use smithay::backend::renderer::element::{
            Kind,
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
        };
        let Some(capture) = self.recording.active.as_ref() else {
            return Vec::new();
        };
        if capture.stopping
            || &capture.output != output
            || self.locked
            || self.auth.is_some()
            || self.greeter.is_some()
        {
            return Vec::new();
        }
        let scale = output.current_scale().fractional_scale();
        let key = (scale * 1000.0).round() as u32;
        let size = (286, 32);
        let pixels = (
            (size.0 as f64 * scale).round() as i32,
            (size.1 as f64 * scale).round() as i32,
        );
        if self
            .recording
            .indicator
            .as_ref()
            .is_none_or(|(old, _)| *old != key)
        {
            let mut canvas = Canvas::new(size.0 as f32, size.1 as f32, scale as f32);
            canvas.rounded_rect(
                0.0,
                0.0,
                size.0 as f32,
                size.1 as f32,
                8.0,
                Color::from_u8(0xc4, 0x2b, 0x1c),
            );
            canvas.circle(14.0, 16.0, 4.0, Color::from_u8(255, 255, 255));
            canvas.text(
                &self.ui.fonts,
                "Recording · Ctrl+Shift+R to stop",
                28.0,
                16.0,
                13.0,
                Weight::Medium,
                Align::Start,
                Color::from_u8(255, 255, 255),
            );
            let buffer = MemoryRenderBuffer::from_slice(
                canvas.pixmap.data(),
                Fourcc::Abgr8888,
                pixels,
                1,
                Transform::Normal,
                None,
            );
            self.recording.indicator = Some((key, buffer));
        }
        let Some(geo) = self.output_geometry(output) else {
            return Vec::new();
        };
        let loc: smithay::utils::Point<f64, smithay::utils::Logical> =
            ((geo.size.w - size.0 - 12).max(0) as f64, 12.0).into();
        let source = Rectangle::from_size((pixels.0 as f64, pixels.1 as f64).into());
        let buffer = &self.recording.indicator.as_ref().unwrap().1;
        MemoryRenderBufferRenderElement::from_buffer(
            self.backend.renderer(),
            loc.to_physical(scale),
            buffer,
            None,
            Some(source),
            Some(size.into()),
            Kind::Unspecified,
        )
        .map(|element| vec![crate::render::LumenElement::Memory(element)])
        .unwrap_or_default()
    }

    fn recording_tick(&mut self) {
        let Some(mut capture) = self.recording.active.take() else {
            return;
        };
        let finished = match capture.done.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("The encoder stopped unexpectedly".into()))
            }
            Err(mpsc::TryRecvError::Empty) => None,
        };
        if let Some(result) = finished {
            match result {
                Ok(frames) => status(
                    &capture.path,
                    serde_json::json!({"state":"saved","frames":frames,"dropped":capture.dropped.load(Ordering::Relaxed)}),
                ),
                Err(message) => status(
                    &capture.path,
                    serde_json::json!({"state":"error","message":message}),
                ),
            }
            self.ui
                .show_osd(lumen_ui::canvas::Symbol::Apps, "Recording finished", None);
            self.queue_redraw_all();
            return;
        }
        if capture.stopping {
            self.recording.active = Some(capture);
            return;
        }
        let mode_size = capture
            .output
            .current_mode()
            .map(|m| capture.output.current_transform().transform_size(m.size));
        if self.locked
            || self.greeter.is_some()
            || self.auth.is_some()
            || !Path::new(&format!("/proc/{}", capture.owner)).exists()
            || mode_size != Some(capture.size)
            || (capture.output.current_scale().fractional_scale() - capture.scale).abs() > 0.001
            || !self.space().outputs().any(|o| o == &capture.output)
        {
            self.recording.active = Some(capture);
            self.stop_recording();
            return;
        }
        let now = Instant::now();
        if now >= capture.next {
            let period = Duration::from_secs_f64(1.0 / capture.fps as f64);
            let missed = (now.saturating_duration_since(capture.next).as_secs_f64()
                / period.as_secs_f64())
            .floor() as u32;
            capture.dropped.fetch_add(missed as u64, Ordering::Relaxed);
            capture.next += period * (missed + 1);
            // Avoid GPU readback entirely while the encoder queue is full.
            if capture.pending.load(Ordering::Relaxed) >= 2 {
                capture.dropped.fetch_add(1, Ordering::Relaxed);
                self.recording.active = Some(capture);
                return;
            }
            crate::ui::begin_frame(now);
            let scene = crate::render::output_elements(self, &capture.output);
            let result = capture_pixels(self.backend.renderer(), &mut capture, &scene.elements);
            match result {
                Ok(pixels) => {
                    capture.pending.fetch_add(1, Ordering::Relaxed);
                    match capture.frames.try_send(Frame { pixels, at: now }) {
                        Ok(()) => {}
                        Err(mpsc::TrySendError::Full(_)) => {
                            capture.pending.fetch_sub(1, Ordering::Relaxed);
                            capture.dropped.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(mpsc::TrySendError::Disconnected(_)) => {
                            capture.pending.fetch_sub(1, Ordering::Relaxed);
                        }
                    }
                }
                Err(message) => {
                    status(
                        &capture.path,
                        serde_json::json!({"state":"error","message":message}),
                    );
                    // Disconnect and allow the existing video to finalize.
                    return;
                }
            }
        }
        if capture.last_status.elapsed() >= Duration::from_millis(500) {
            capture.last_status = now;
            status(
                &capture.path,
                serde_json::json!({"state":"recording","seconds":capture.started.elapsed().as_secs_f64(),"fps":capture.fps,"width":capture.size.w,"height":capture.size.h,"dropped":capture.dropped.load(Ordering::Relaxed)}),
            );
        }
        self.recording.active = Some(capture);
    }
}

fn capture_pixels(
    renderer: &mut smithay::backend::renderer::gles::GlesRenderer,
    capture: &mut Capture,
    elements: &[crate::render::LumenElement],
) -> Result<Vec<u8>, String> {
    let buffer = capture.size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut fb = renderer
        .bind(&mut capture.texture)
        .map_err(|e| e.to_string())?;
    capture
        .tracker
        .render_output(renderer, &mut fb, 1, elements, [0.0, 0.0, 0.0, 1.0])
        .map_err(|e| format!("{e:?}"))?;
    let mapping = renderer
        .copy_framebuffer(&fb, Rectangle::from_size(buffer), Fourcc::Abgr8888)
        .map_err(|e| e.to_string())?;
    let flipped = mapping.flipped();
    let mut pixels = renderer
        .map_texture(&mapping)
        .map_err(|e| e.to_string())?
        .to_vec();
    if !flipped {
        let stride = capture.size.w as usize * 4;
        for y in 0..capture.size.h as usize / 2 {
            let (top, bottom) = pixels.split_at_mut((capture.size.h as usize - 1 - y) * stride);
            top[y * stride..(y + 1) * stride].swap_with_slice(&mut bottom[..stride]);
        }
    }
    Ok(pixels)
}

/// Convert elapsed capture time into a fixed-rate frame index. The encoder
/// repeats the previous image for gaps, instead of accelerating the recording.
fn frame_index(elapsed: Duration, fps: u32) -> u64 {
    (elapsed.as_secs_f64() * fps as f64).round() as u64
}

fn encode(
    rx: mpsc::Receiver<Frame>,
    path: &Path,
    width: i32,
    height: i32,
    fps: u32,
    quality: &str,
    audio: &str,
    log_path: &Path,
    stopped_at: Arc<Mutex<Option<Instant>>>,
    pending: Arc<AtomicU64>,
) -> Result<u64, String> {
    let first = rx
        .recv()
        .map_err(|_| "Recording ended before the first frame")?;
    pending.fetch_sub(1, Ordering::Relaxed);
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "warning",
        "-n",
        "-thread_queue_size",
        "8",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &format!("{width}x{height}"),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
    ]);
    if audio != "off" {
        let source = if audio == "desktop" {
            let sink = Command::new("pactl")
                .arg("get-default-sink")
                .output()
                .map_err(|e| format!("Desktop audio needs pactl: {e}"))?;
            let success = sink.status.success();
            let sink = String::from_utf8_lossy(&sink.stdout).trim().to_string();
            if !success || sink.is_empty() {
                return Err("No desktop audio output is available".into());
            }
            format!("{sink}.monitor")
        } else {
            "default".into()
        };
        cmd.args([
            "-thread_queue_size",
            "512",
            "-f",
            "pulse",
            "-i",
            &source,
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:a",
            "libopus",
            "-b:a",
            "192k",
            "-af",
            "aresample=async=1:first_pts=0",
            "-shortest",
        ]);
    } else {
        cmd.arg("-an");
    }
    let threads =
        std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).clamp(2, 12));
    cmd.args([
        "-vf",
        "pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p",
        "-c:v",
        "libvpx-vp9",
        "-deadline",
        "realtime",
        "-cpu-used",
        "6",
        "-row-mt",
        "1",
        "-tile-columns",
        "2",
        "-threads",
        &threads.to_string(),
        "-lag-in-frames",
        "0",
        "-crf",
        if quality == "ultra" { "18" } else { "22" },
        "-b:v",
        "0",
        "-g",
        &(fps * 2).to_string(),
        "-cluster_time_limit",
        "1000",
        "-f",
        "webm",
    ]);
    let log = std::fs::File::create(log_path).map_err(|e| e.to_string())?;
    let mut child = cmd
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| format!("Cannot start FFmpeg: {e}"))?;
    let mut input = child.stdin.take().ok_or("Encoder input unavailable")?;
    let origin = first.at;
    let mut last = first.pixels;
    let mut written = 0u64;
    let result = (|| -> std::io::Result<()> {
        input.write_all(&last)?;
        written += 1;
        while let Ok(frame) = rx.recv() {
            pending.fetch_sub(1, Ordering::Relaxed);
            let target = frame_index(frame.at.duration_since(origin), fps);
            while written < target {
                input.write_all(&last)?;
                written += 1;
            }
            if target >= written {
                input.write_all(&frame.pixels)?;
                written += 1;
            }
            last = frame.pixels;
        }
        let end_time = stopped_at.lock().unwrap().unwrap_or_else(Instant::now);
        let end = frame_index(end_time.saturating_duration_since(origin), fps).max(1);
        while written < end {
            input.write_all(&last)?;
            written += 1;
        }
        Ok(())
    })();
    drop(input);
    let exit = child.wait().map_err(|e| e.to_string())?;
    if !exit.success() || result.is_err() {
        let log = std::fs::read_to_string(log_path).unwrap_or_default();
        return Err(format!(
            "Recording failed: {}",
            log.lines().rev().take(3).collect::<Vec<_>>().join(" ")
        ));
    }
    Ok(written)
}

pub fn install(state: &mut Lumen) {
    let request = request_path(&state.socket_name);
    let mut next_request = Instant::now();
    let _ = state.loop_handle.insert_source(Timer::immediate(), move |_, _, state| {
        if Instant::now() >= next_request {
            next_request = Instant::now() + Duration::from_millis(50);
            if let Ok(text) = std::fs::read_to_string(&request) {
                let _ = std::fs::remove_file(&request);
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                    match value["command"].as_str() {
                        Some("start") => if let Err(message) = state.start_recording(&value) {
                            if let Some(path) = value["path"].as_str().filter(|p| Path::new(p).is_absolute()) {
                                // Do not overwrite an active recording's status.
                                if !state.recording.active.as_ref().is_some_and(|c| c.path == Path::new(path)) {
                                    status(Path::new(path), serde_json::json!({"state":"error","message":message}));
                                }
                            }
                        },
                        Some("stop") => if state.recording.active.as_ref().is_some_and(|c| value["token"].as_str() == Some(c.token.as_str())) { state.stop_recording(); },
                        _ => {},
                    }
                }
            }
        }
        state.recording_tick();
        let delay = state.recording.active.as_ref().filter(|c| !c.stopping)
            .map_or(Duration::from_millis(50), |c| c.next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
        TimeoutAction::ToDuration(delay)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline_preserves_elapsed_time_across_missing_frames() {
        assert_eq!(frame_index(Duration::from_millis(500), 60), 30);
        assert_eq!(frame_index(Duration::from_secs(5), 120), 600);
        assert_eq!(frame_index(Duration::ZERO, 30), 0);
    }
    #[test]
    fn rejects_invalid_settings_and_overwrites() {
        let path = Path::new("/tmp/new-lumen-recording.webm");
        assert!(validate(path, 60, "high", "off", "test").is_ok());
        assert!(validate(path, 240, "high", "off", "test").is_err());
        assert!(validate(path, 60, "high", "off", "../escape").is_err());
        assert!(validate(Path::new("relative.webm"), 60, "high", "off", "test").is_err());
        assert!(validate(Path::new("/etc/passwd"), 60, "high", "off", "test").is_err());
    }
    #[test]
    #[ignore = "encodes a synthetic moving pattern and probes the resulting WebM"]
    fn webm_round_trip() {
        let dir = std::env::temp_dir().join(format!("lumen-recorder-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.webm");
        let log = dir.join("encoder.log");
        let (tx, rx) = mpsc::sync_channel(2);
        let base = Instant::now();
        let worker_path = path.clone();
        let stop = Arc::new(Mutex::new(Some(base + Duration::from_millis(500))));
        let pending = Arc::new(AtomicU64::new(0));
        let worker_pending = pending.clone();
        let worker = std::thread::spawn(move || {
            encode(
                rx,
                &worker_path,
                320,
                180,
                60,
                "high",
                "off",
                &log,
                stop,
                worker_pending,
            )
        });
        for i in (0..30).filter(|i| i % 5 != 3) {
            let mut pixels = vec![255u8; 320 * 180 * 4];
            for y in 0..180 {
                for x in 0..320 {
                    let o = (y * 320 + x) * 4;
                    pixels[o] = ((x + i * 5) % 256) as u8;
                    pixels[o + 1] = (y % 256) as u8;
                    pixels[o + 2] = 30;
                }
            }
            pending.fetch_add(1, Ordering::Relaxed);
            tx.send(Frame {
                pixels,
                at: base + Duration::from_secs_f64(i as f64 / 60.0),
            })
            .unwrap();
        }
        drop(tx);
        let count = worker.join().unwrap().unwrap();
        assert_eq!(count, 30);
        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name,width,height,r_frame_rate",
                "-of",
                "json",
            ])
            .arg(&path)
            .output()
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        assert_eq!(value["streams"][0]["codec_name"], "vp9");
        assert_eq!(value["streams"][0]["width"], 320);
        assert_eq!(value["streams"][0]["r_frame_rate"], "60/1");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
