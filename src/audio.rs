//! PipeWire controls and live microphone levels off the compositor thread.
use std::{io::Read, process::{Child, Command, Stdio}, sync::mpsc, thread::JoinHandle, time::{Duration, Instant}};
use smithay::reexports::calloop::{LoopHandle, channel, timer::{Timer, TimeoutAction}};
use crate::{state::Lumen, ui::settings::{Page, SliderId}};

const SINK: &str = "@DEFAULT_AUDIO_SINK@";
const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";
const SETTLE: Duration = Duration::from_millis(350);
pub const MIC_MAX: f32 = 1.5;
// 200 mono s16 samples at 48 kHz: one measurement per 240 Hz frame.
const METER_SAMPLES: usize = 200;
const METER_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 240);
const METER_FULL: f32 = 10_000.0;

#[derive(Default)]
struct LevelEnvelope { target: u16, displayed: f32, sampled: Option<Instant>, ticked: Option<Instant> }
impl LevelEnvelope {
    fn sample(&mut self, level: u16, now: Instant) { self.target = level; self.sampled = Some(now); }
    fn tick(&mut self, now: Instant) -> u16 {
        let dt = self.ticked.replace(now).map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let target = if self.sampled.is_some_and(|t| now.duration_since(t) < Duration::from_millis(25)) {
            self.target as f32
        } else { 0.0 };
        // Immediate attack, time-based release: 160 percentage points/second.
        self.displayed = target.max(self.displayed - 16_000.0 * dt).clamp(0.0, METER_FULL);
        self.displayed.round() as u16
    }
}

pub enum AudioCmd {
    Set(f32), Step(i32), ToggleMute,
    SetMicrophone(f32), ToggleMicrophoneMute,
    Monitor(bool), Refresh,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MonitorStatus { #[default] Off, Starting, Listening, Unavailable }

struct Device { volume: f32, muted: bool, name: String }
enum AudioEvent {
    Devices { output: Option<Device>, input: Option<Device> },
    Level(u16), Monitor(MonitorStatus),
}

pub struct Audio {
    tx: Option<mpsc::Sender<AudioCmd>>,
    worker: Option<JoinHandle<()>>,
    last_local: Option<Instant>,
    last_microphone: Option<Instant>,
    monitoring: bool,
    envelope: LevelEnvelope,
}

impl Audio {
    pub fn start(handle: &LoopHandle<'static, Lumen>) -> Audio {
        let (tx, rx) = mpsc::channel();
        let (reply, replies) = channel::channel();
        let _ = handle.insert_source(replies, |event, _, state| {
            let channel::Event::Msg(event) = event else { return };
            match event {
                AudioEvent::Devices { output, input } => {
                    let drag = state.ui.settings.as_ref().and_then(|s| s.drag);
                    let fresh = |last: Option<Instant>| last.is_none_or(|t| t.elapsed() > SETTLE);
                    let output_fresh = state.audio.as_ref().is_none_or(|a| fresh(a.last_local));
                    let input_fresh = state.audio.as_ref().is_none_or(|a| fresh(a.last_microphone));
                    if output_fresh && !state.ui.volume_drag && drag != Some(SliderId::OutputVolume) {
                        state.ui.volume = output.as_ref().map(|d| (d.volume, d.muted));
                        state.ui.update_volume_osd();
                    }
                    if input_fresh && drag != Some(SliderId::MicrophoneVolume) {
                        state.ui.microphone = input.as_ref().map(|d| (d.volume, d.muted));
                    }
                    state.ui.audio_output_name = output.map(|d| d.name).unwrap_or_default();
                    state.ui.audio_input_name = input.map(|d| d.name).unwrap_or_default();
                }
                AudioEvent::Level(level) => {
                    if !state.audio.as_ref().is_some_and(|a| a.monitoring) { return; }
                    let changed = state.ui.microphone_monitor != MonitorStatus::Listening;
                    state.ui.microphone_monitor = MonitorStatus::Listening;
                    if let Some(audio) = state.audio.as_mut() { audio.envelope.sample(level, Instant::now()); }
                    if !changed { return; }
                }
                AudioEvent::Monitor(status) => {
                    if !state.audio.as_ref().is_some_and(|a| a.monitoring) { return; }
                    state.ui.microphone_monitor = status;
                    if status != MonitorStatus::Listening { state.ui.microphone_level = 0; }
                }
            }
            state.ui.mark_dirty();
            state.queue_redraw_all();
        });
        // Closing or leaving Audio releases the microphone, including when
        // Settings is dismissed through a shortcut instead of its close button.
        let _ = handle.insert_source(Timer::from_duration(Duration::from_millis(100)), |deadline, _, state| {
            let active = state.ui.settings.as_ref().is_some_and(|s| s.page == Page::Audio);
            if let Some(audio) = state.audio.as_mut() && audio.monitoring != active {
                audio.send(AudioCmd::Monitor(active));
                audio.envelope = LevelEnvelope::default();
                state.ui.microphone_level = 0;
                state.ui.microphone_monitor = if active { MonitorStatus::Starting } else { MonitorStatus::Off };
                state.ui.mark_dirty();
                state.queue_redraw_all();
            }
            if active {
                let muted = state.ui.microphone.is_none_or(|(_, muted)| muted);
                let level = state.audio.as_mut().map_or(0, |audio| audio.envelope.tick(Instant::now()));
                let level = if muted || state.ui.microphone_monitor != MonitorStatus::Listening { 0 } else { level };
                if state.ui.microphone_level != level {
                    state.ui.microphone_level = level;
                    state.ui.mark_dirty();
                    state.queue_redraw_all();
                }
            }
            let interval = if active { METER_FRAME } else { Duration::from_millis(100) };
            let next = deadline + interval;
            let now = Instant::now();
            TimeoutAction::ToInstant(if next > now { next } else { now + interval })
        });
        let worker = std::thread::Builder::new().name("lumen-audio".into()).spawn(move || worker(rx, reply)).ok();
        Audio { tx: Some(tx), worker, last_local: None, last_microphone: None, monitoring: false, envelope: LevelEnvelope::default() }
    }

    pub fn send(&mut self, cmd: AudioCmd) {
        match cmd {
            AudioCmd::Set(_) | AudioCmd::Step(_) | AudioCmd::ToggleMute => self.last_local = Some(Instant::now()),
            AudioCmd::SetMicrophone(_) | AudioCmd::ToggleMicrophoneMute => self.last_microphone = Some(Instant::now()),
            AudioCmd::Monitor(active) => self.monitoring = active,
            AudioCmd::Refresh => {}
        }
        if let Some(tx) = &self.tx { let _ = tx.send(cmd); }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        // Main must wait for the worker to reap pw-record before exiting;
        // detached threads do not get to finish once the process terminates.
        self.tx.take();
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}

#[derive(Default)]
struct Changes { set: Option<f32>, step: i32, toggles: u32 }

impl Changes {
    fn set(&mut self, value: f32) {
        self.set = Some(value);
        self.step = 0;
        if value > 0.0 { self.toggles = 0; }
    }
    fn apply(&self, target: &str) {
        let run = |args: &[&str]| {
            let _ = Command::new("wpctl").args(args).stdin(Stdio::null())
                .stdout(Stdio::null()).stderr(Stdio::null()).status();
        };
        if let Some(value) = self.set {
            run(&["set-volume", target, &format!("{value:.2}")]);
            if value > 0.0 { run(&["set-mute", target, "0"]); }
        }
        if self.step != 0 {
            let arg = if self.step > 0 { format!("{}%+", self.step) } else { format!("{}%-", -self.step) };
            run(&["set-volume", "-l", "1.0", target, &arg]);
        }
        if self.toggles % 2 == 1 { run(&["set-mute", target, "toggle"]); }
    }
}

fn parse_volume(text: &str) -> Option<(f32, bool)> {
    let volume = text.strip_prefix("Volume:")?.split_whitespace().next()?.parse::<f32>().ok()?;
    (volume.is_finite() && volume >= 0.0).then_some((volume, text.contains("[MUTED]")))
}

fn read_device(target: &str, previous_name: &str, refresh_name: bool) -> Option<Device> {
    let out = Command::new("wpctl").args(["get-volume", target]).output().ok()?;
    if !out.status.success() { return None; }
    let (volume, muted) = parse_volume(&String::from_utf8_lossy(&out.stdout))?;
    let name = if refresh_name || previous_name.is_empty() {
        Command::new("wpctl").args(["inspect", target]).output().ok().and_then(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            ["node.description", "node.nick", "node.name"].iter().find_map(|key| {
                text.lines().filter_map(|l| l.trim().trim_start_matches('*').trim().split_once('='))
                    .find(|(k, _)| k.trim() == *key).map(|(_, v)| v.trim().trim_matches('"').to_string())
            })
        }).unwrap_or_else(|| if target == SOURCE { "Default microphone" } else { "Default speakers" }.into())
    } else { previous_name.to_string() };
    Some(Device { volume, muted, name })
}

/// Real sample peaks mapped to -60..0 dBFS. Silence and absent samples are zero.
fn pcm_level(bytes: &[u8]) -> u16 {
    let peak = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
        .max().unwrap_or(0) as f32 / 32768.0;
    if peak <= 0.001 { return 0; }
    (((20.0 * peak.log10() + 60.0) / 60.0).clamp(0.0, 1.0) * METER_FULL).round() as u16
}

struct Meter { child: Child, reader: JoinHandle<()> }
impl Meter {
    fn start(reply: channel::Sender<AudioEvent>) -> Option<Self> {
        // pw-record uses stdio buffering for stdout; without stdbuf, its
        // 4096-byte flush adds ~43 ms even with a low PipeWire latency.
        let mut command = Command::new("stdbuf");
        command.args(["-o0", "pw-record", "--raw", "--format", "s16", "--rate", "48000", "--channels", "1", "--latency", "200",
                "--media-role", "Communication", "--properties", "application.name=Lumen-Microphone-Test", "-"]);
        Self::spawn(command, reply)
    }
    fn spawn(mut command: Command, reply: channel::Sender<AudioEvent>) -> Option<Self> {
        let mut child = command
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::Builder::new().name("lumen-mic-meter".into()).spawn(move || {
            let mut bytes = [0u8; METER_SAMPLES * 2];
            while stdout.read_exact(&mut bytes).is_ok() {
                let level = pcm_level(&bytes);
                if reply.send(AudioEvent::Level(level)).is_err() { return; }
            }
            let _ = reply.send(AudioEvent::Monitor(MonitorStatus::Unavailable));
        });
        match reader {
            Ok(reader) => Some(Self { child, reader }),
            Err(_) => { let _ = child.kill(); let _ = child.wait(); None }
        }
    }
    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = self.reader.join();
    }
}

fn worker(rx: mpsc::Receiver<AudioCmd>, reply: channel::Sender<AudioEvent>) {
    let mut monitoring = false;
    let mut meter: Option<Meter> = None;
    let mut last_poll = Instant::now() - Duration::from_secs(5);
    let mut last_names = last_poll;
    let mut last_meter_attempt = last_poll;
    let (mut output_name, mut input_name) = (String::new(), String::new());
    let mut input_available = false;
    loop {
        let first = match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(cmd) => Some(cmd),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let mut output = Changes::default();
        let mut input = Changes::default();
        let mut refresh = first.is_some();
        if let Some(first) = first {
            let mut apply = |cmd| match cmd {
                AudioCmd::Set(v) => output.set(v.clamp(0.0, 1.0)),
                AudioCmd::Step(step) => output.step += step,
                AudioCmd::ToggleMute => output.toggles += 1,
                AudioCmd::SetMicrophone(v) => input.set(v.clamp(0.0, MIC_MAX)),
                AudioCmd::ToggleMicrophoneMute => input.toggles += 1,
                AudioCmd::Monitor(active) => monitoring = active,
                AudioCmd::Refresh => {}
            };
            apply(first);
            std::thread::sleep(Duration::from_millis(8));
            while let Ok(cmd) = rx.try_recv() { apply(cmd); }
            output.apply(SINK);
            input.apply(SOURCE);
        }
        refresh |= last_poll.elapsed() >= Duration::from_millis(if monitoring { 500 } else { 2000 });
        if refresh {
            let names = last_names.elapsed() >= Duration::from_secs(5);
            let output = read_device(SINK, &output_name, names);
            let input = read_device(SOURCE, &input_name, names);
            output_name = output.as_ref().map(|d| d.name.clone()).unwrap_or_default();
            input_name = input.as_ref().map(|d| d.name.clone()).unwrap_or_default();
            input_available = input.is_some();
            if reply.send(AudioEvent::Devices { output, input }).is_err() { break; }
            last_poll = Instant::now();
            if names { last_names = last_poll; }
        }
        if meter.as_ref().is_some_and(|m| m.reader.is_finished())
            || ((!monitoring || !input_available) && meter.is_some()) {
            meter.take().unwrap().stop();
        }
        if monitoring && meter.is_none() && last_meter_attempt.elapsed() >= Duration::from_secs(2) {
            last_meter_attempt = Instant::now();
            meter = input_available.then(|| Meter::start(reply.clone())).flatten();
            let status = if meter.is_some() { MonitorStatus::Starting } else { MonitorStatus::Unavailable };
            if reply.send(AudioEvent::Monitor(status)).is_err() { break; }
        }
    }
    if let Some(meter) = meter { meter.stop(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volume_replies_distinguish_missing_devices_mute_and_boost() {
        assert_eq!(parse_volume("Volume: 0.64 [MUTED]\n"), Some((0.64, true)));
        assert_eq!(parse_volume("Volume: 1.50\n"), Some((1.5, false)));
        for bad in ["", "Error: no source", "Volume: NaN", "Volume: inf", "Volume: -1"] {
            assert_eq!(parse_volume(bad), None);
        }
    }
    #[test]
    fn microphone_meter_tracks_pcm_including_negative_peaks() {
        assert_eq!(pcm_level(&[0; 1600]), 0);
        assert_eq!(pcm_level(&i16::MIN.to_le_bytes()), 10_000);
        let low = pcm_level(&100i16.to_le_bytes());
        let normal = pcm_level(&3000i16.to_le_bytes());
        let loud = pcm_level(&30000i16.to_le_bytes());
        assert!(low > 0 && low < normal && normal < loud && loud <= 10_000);
        assert_eq!(pcm_level(&[]), 0);
    }
    #[test]
    fn meter_has_240_hz_samples_and_time_based_smooth_release() {
        assert_eq!(48_000 / METER_SAMPLES, 240);
        assert!(METER_FRAME.as_secs_f64() <= 1.0 / 240.0);
        let now = Instant::now();
        let mut envelope = LevelEnvelope::default();
        envelope.sample(8_000, now);
        assert_eq!(envelope.tick(now), 8_000);
        envelope.sample(0, now);
        let next = envelope.tick(now + METER_FRAME);
        assert!((7_930..7_940).contains(&next));
        assert_eq!(envelope.tick(now + Duration::from_secs(1)), 0);
        envelope.sample(10_000, now + Duration::from_secs(1));
        assert_eq!(envelope.tick(now + Duration::from_secs(1)), 10_000);
    }

    #[test]
    fn absolute_changes_replace_old_drag_and_scroll_requests() {
        let mut changes = Changes::default();
        changes.step = 10;
        changes.toggles = 1;
        changes.set(0.4);
        changes.step += 5;
        changes.set(0.7);
        assert_eq!(changes.set, Some(0.7));
        assert_eq!(changes.step, 0);
        assert_eq!(changes.toggles, 0);
    }

    #[test]
    fn stopping_the_meter_reaps_its_capture_process_and_unblocks_the_reader() {
        let (tx, rx) = channel::channel();
        let mut command = Command::new("sh");
        command.args(["-c", "dd if=/dev/zero bs=1600 count=1 2>/dev/null; exec sleep 30"]);
        let meter = Meter::spawn(command, tx).unwrap();
        let pid = meter.child.id();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut received = false;
        while Instant::now() < deadline {
            if let Ok(AudioEvent::Level(0)) = rx.try_recv() { received = true; break; }
            std::thread::sleep(Duration::from_millis(5));
        }
        let start = Instant::now();
        meter.stop();
        assert!(received, "expected real PCM from the test pipe");
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
    #[test]
    fn dropping_audio_waits_for_capture_cleanup_before_main_can_exit() {
        let (tx, rx) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let (reply, _replies) = channel::channel();
            let mut command = Command::new("sh");
            command.args(["-c", "exec sleep 30"]);
            let meter = Meter::spawn(command, reply).unwrap();
            ready.send(meter.child.id()).unwrap();
            let _ = rx.recv();
            meter.stop();
        });
        let audio = Audio { tx: Some(tx), worker: Some(worker), last_local: None,
            last_microphone: None, monitoring: true, envelope: LevelEnvelope::default() };
        let pid = started.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(audio);
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}
