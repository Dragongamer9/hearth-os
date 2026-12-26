//! The stream (boards 3 and 4): one worker thread that does the steps in order (wake the PC if it sleeps, find it,
//! pair with no PIN if this device is new to it, start the game) and then Moonlight's own streaming core
//! (moonlight-common-c) for the picture, the sound and your controls. The picture goes through GStreamer: parsed,
//! decoded on the graphics card (VA-API through decodebin, a CPU decoder only when there's none), scaled to the
//! window there (vapostproc) and handed over one frame at a time (a late frame is dropped, never queued). The sound
//! goes to PipeWire. Nothing of this runs until Play is pressed, and it all stops at End.
//!
//! The window hears from it through `events()` (the steps, the first picture, stats once a second, the end) and takes
//! frames from `frame()` when told one is ready. Its keys, mouse and the controller go to the PC through `send()`.

use crate::plan::Want;
use crate::spad;
use futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// This stream goes through a connection Hearth Link opened for it (link::tunnel): closed when the stream ends.
static TUNNELED: AtomicBool = AtomicBool::new(false);

/// The stream that has the connection (its number): what it leaves behind is only cleaned up while it's still this one.
#[cfg(feature = "stream")]
static OWNER: AtomicU64 = AtomicU64::new(0);
/// Held while a stream runs, so the next one starts when the last has let go of its connection.
#[cfg(feature = "stream")]
static TURN: Mutex<()> = Mutex::new(());

/// Waits for the stream before to be over (Try again, a new quality), at most `limit`: one that's stuck asking a PC that
/// doesn't answer never holds up the next.
#[cfg(feature = "stream")]
fn turn(limit: Duration) -> Option<std::sync::MutexGuard<'static, ()>> {
    let until = std::time::Instant::now() + limit;
    loop {
        match TURN.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        }
    }
}

/// The stream going now runs through Hearth Link's own connection (not straight to the PC's address).
pub fn tunneled() -> bool {
    TUNNELED.load(Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The PC was asleep: Wake was sent, waiting for it.
    Waking,
    /// Found it: home network or over the internet, direct or through a relay, and how long a round trip takes.
    Found { lan: bool, relay: bool, ms: u32 },
    /// Your own device: no PIN (paired by Hearth Link, now or before).
    Paired { now: bool },
    /// The PIN couldn't be handed over through Hearth Link (a PC it isn't paired with yet, like a family member's on
    /// your Tailscale): it's shown here to be typed on that PC (Settings › Remote play › Type Moonlight's PIN).
    Pin(String),
    /// Starting the game (0..100).
    Starting(u8),
    /// The picture's on: its size, rate and format.
    Picture { w: u32, h: u32, fps: u32, codec: &'static str },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub rtt_ms: Option<u32>,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    pub kbps: u32,
    pub dropped: u32,
    /// Decoded on the graphics card (else the CPU).
    pub gpu: bool,
    pub codec: &'static str,
    pub lan: bool,
    pub relay: bool,
    /// The PC said the connection is poor.
    pub poor: bool,
    /// How long a frame takes from the PC's screen to this one, stage by stage (Hearth Stream).
    pub lat: Lat,
}

/// Latency, stage by stage: each one's average over the last second in milliseconds (None: not known, as with
/// Moonlight's core or a PC whose Hearth Stream is older than Dec 12, 2026).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lat {
    /// On the PC: reading its screen, encoding, cutting up and sending.
    pub capture: Option<f32>,
    pub encode: Option<f32>,
    pub send: Option<f32>,
    /// From the PC to here (Hearth Link's connection), until the frame's last datagram arrived.
    pub network: Option<f32>,
    /// Here: decoding (and scaling), then until it was drawn.
    pub decode: Option<f32>,
    pub show: Option<f32>,
}

/// A time in milliseconds as words: one decimal under 10 ms.
pub fn ms_words(v: f32) -> String {
    if v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") }
}

impl Lat {
    /// End to end: every stage known added up (None until the network and decoding are both known).
    pub fn total(&self) -> Option<f32> {
        if self.network.is_none() || self.decode.is_none() {
            return None;
        }
        Some([self.capture, self.encode, self.send, self.network, self.decode, self.show].iter().flatten().sum())
    }
    /// The PC's part, the network's and this device's, in words ("PC 6.1 · network 3.0 · here 4.2 ms").
    pub fn parts(&self) -> Option<String> {
        let pc: Option<f32> = if self.capture.is_some() || self.encode.is_some() { Some([self.capture, self.encode, self.send].iter().flatten().sum()) } else { None };
        let here: Option<f32> = self.decode.map(|d| d + self.show.unwrap_or(0.0));
        let mut out = Vec::new();
        if let Some(v) = pc { out.push(format!("PC {}", ms_words(v))); }
        if let Some(v) = self.network { out.push(format!("network {}", ms_words(v))); }
        if let Some(v) = here { out.push(format!("here {}", ms_words(v))); }
        if out.is_empty() { None } else { Some(format!("{} ms", out.join(" · "))) }
    }
    /// Every stage in words, for Stats ("capture 2.1 · encode 3.0 · send 0.2 · network 3.0 · decode 1.9 · show 2.3 ms").
    pub fn stages(&self) -> Option<String> {
        let all = [("capture", self.capture), ("encode", self.encode), ("send", self.send), ("network", self.network), ("decode", self.decode), ("show", self.show)];
        let v: Vec<String> = all.iter().filter_map(|(k, v)| v.map(|v| format!("{k} {}", ms_words(v)))).collect();
        if v.is_empty() { None } else { Some(format!("{} ms", v.join(" · "))) }
    }
}

/// The latency of the last stream that measured it (Settings shows it beside Lowest latency): this run only, never
/// saved, so it's always one this device really measured.
static LAST_LATENCY: Mutex<Option<f32>> = Mutex::new(None);

pub fn last_latency() -> Option<f32> {
    *LAST_LATENCY.lock().unwrap()
}

pub fn note_latency(l: &Lat) {
    if let Some(t) = l.total() {
        *LAST_LATENCY.lock().unwrap() = Some(t);
    }
}

/// Showing: from a frame being handed to the window to it being drawn (the window says when it drew one).
static SHOW_SUM: AtomicU64 = AtomicU64::new(0);
static SHOW_N: AtomicU32 = AtomicU32::new(0);

pub fn shown(made: std::time::Instant) {
    let us = made.elapsed().as_micros() as u64;
    if us < 2_000_000 {
        SHOW_SUM.fetch_add(us, Ordering::Relaxed);
        SHOW_N.fetch_add(1, Ordering::Relaxed);
    }
}

/// The average time to show a frame since the last call (milliseconds), then starts again.
pub fn take_shown() -> Option<f32> {
    let (s, n) = (SHOW_SUM.swap(0, Ordering::Relaxed), SHOW_N.swap(0, Ordering::Relaxed));
    (n > 0).then(|| s as f32 / n as f32 / 1000.0)
}

impl Stats {
    /// How many of the four signal bars.
    pub fn bars(&self) -> u8 {
        let d = self.rtt_ms.unwrap_or(0);
        if self.poor || d > 120 { 1 } else if d > 60 || self.dropped > 30 { 2 } else if d > 25 { 3 } else { 4 }
    }
    /// "1440p", "4K", …
    pub fn size(&self) -> String {
        if self.h == 0 { return "…".into(); }
        crate::plan::size_words(self.w, self.h)
    }
    /// "Direct", "Relay" or "Home network".
    pub fn path(&self) -> &'static str {
        if self.lan { "Home network" } else if self.relay { "Relay" } else { "Direct" }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Step(Step),
    /// The first picture: streaming.
    Started,
    Frame,
    Stats(Stats),
    /// It couldn't start (what happened, in plain words, and which step: 1 found, 2 paired, 3 the game, 4 picture).
    Failed { why: String, step: u8 },
    /// The controller's presses for the quick menu (Guide held, then the menu's buttons).
    Nav(spad::Nav),
    /// On the PC a game has the mouse (its pointer is hidden), the pointer shows, or it can't tell.
    Pointer(Option<bool>),
    Ended,
}

pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// When it was handed over (Stats › Latency's "show").
    pub made: std::time::Instant,
}

/// What Play asks for.
#[derive(Debug, Clone)]
pub struct Ask {
    /// The PC's Hearth Link id and name.
    pub id: String,
    pub pc: String,
    /// What to play, and its name for the steps ("Lanternfall", "Desktop").
    pub what: What,
    pub game: String,
    pub want: Want,
    /// This device's name (the one the PC lists).
    pub me: String,
    /// It's asleep: wake it first.
    pub wake: bool,
    pub lan: bool,
    /// The window's size (the picture is scaled to it on the graphics card).
    pub out: (u32, u32),
    pub controller: bool,
    pub prefer_builtin: bool,
}

/// What Play starts on the PC.
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    /// The PC's desktop (Sunshine's Desktop).
    Desktop,
    /// Steam Big Picture (Sunshine's own entry; the desktop if the PC has none).
    BigPicture,
    /// One of its games ("steam:620"): the desktop is streamed and Hearth Link starts the game there.
    Game(String),
}

/// Something for the PC: a key, the mouse, scrolling or text.
#[derive(Debug, Clone, PartialEq)]
pub enum Send {
    /// A Windows virtual-key code (what Sunshine reads), down or up, with Shift / Ctrl / Alt / Super.
    Key { vk: i16, down: bool, mods: u8 },
    MouseMove { dx: i16, dy: i16 },
    /// Where the pointer is in the picture (x, y of w, h): the desktop's own pointer follows.
    MouseAt { x: i16, y: i16, w: i16, h: i16 },
    /// 1 left, 2 middle, 3 right, 4 and 5 the side buttons.
    Button { b: u8, down: bool },
    Scroll(i8),
    Text(String),
}

static EVENTS: OnceLock<(UnboundedSender<(u64, Event)>, Mutex<Option<UnboundedReceiver<(u64, Event)>>>)> = OnceLock::new();
static GEN: AtomicU64 = AtomicU64::new(0);
static FRAME: Mutex<Option<Frame>> = Mutex::new(None);
static FRAME_PENDING: AtomicBool = AtomicBool::new(false);
static RUNNING: Mutex<Option<Arc<Control>>> = Mutex::new(None);
/// How many frames the stand-in has made (CI's check that frames keep coming).
pub static STAND_IN_FRAMES: AtomicU32 = AtomicU32::new(0);

fn bus() -> &'static (UnboundedSender<(u64, Event)>, Mutex<Option<UnboundedReceiver<(u64, Event)>>>) {
    EVENTS.get_or_init(|| {
        let (tx, rx) = unbounded();
        (tx, Mutex::new(Some(rx)))
    })
}

/// A stream's way to tell the window (each stream's events carry its number).
#[derive(Clone)]
pub struct Tx {
    gen: u64,
}

impl Tx {
    fn new() -> Tx {
        Tx { gen: GEN.fetch_add(1, Ordering::Relaxed) + 1 }
    }
    pub fn send(&self, e: Event) {
        let _ = bus().0.unbounded_send((self.gen, e));
    }
}

/// The number of the stream started last (the window ignores events from others).
pub fn current() -> u64 {
    GEN.load(Ordering::Relaxed)
}

/// The window's one subscription: the streams' events (nothing at rest).
pub fn events() -> impl futures::Stream<Item = (u64, Event)> {
    let rx = bus().1.lock().unwrap().take();
    match rx {
        Some(r) => futures::stream::StreamExt::boxed(r),
        None => futures::stream::StreamExt::boxed(futures::stream::pending()),
    }
}

/// The newest frame (the window shows it, then waits for the next Frame event).
pub fn frame() -> Option<Frame> {
    FRAME_PENDING.store(false, Ordering::Release);
    FRAME.lock().unwrap().take()
}

fn put_frame(f: Frame, tx: &Tx) {
    *FRAME.lock().unwrap() = Some(f);
    if !FRAME_PENDING.swap(true, Ordering::AcqRel) {
        tx.send(Event::Frame);
    }
}

struct Control {
    stop: AtomicBool,
    flags: Arc<spad::Flags>,
}

pub fn running() -> bool {
    RUNNING.lock().unwrap().is_some()
}

/// End: the stream stops (the game keeps running on the PC).
pub fn stop() {
    if let Some(c) = RUNNING.lock().unwrap().take() {
        c.stop.store(true, Ordering::Relaxed);
        c.flags.stop.store(true, Ordering::Relaxed);
    }
    #[cfg(feature = "stream")]
    real::end();
}

/// The quick menu is open: the controller moves it, the PC gets nothing from it.
pub fn set_menu_open(open: bool) {
    if let Some(c) = RUNNING.lock().unwrap().as_ref() {
        c.flags.menu_open.store(open, Ordering::Relaxed);
    }
}

/// Keys, the mouse and text for the PC.
pub fn send(s: Send) {
    #[cfg(feature = "stream")]
    real::send(s);
    #[cfg(not(feature = "stream"))]
    let _ = s;
}

/// Play: the steps, then the picture. The window hears about each.
pub fn start(ask: Ask) {
    stop();
    let tx = Tx::new();
    let flags = Arc::new(spad::Flags::default());
    flags.vibration.store(true, Ordering::Relaxed);
    let ctl = Arc::new(Control { stop: AtomicBool::new(false), flags });
    *RUNNING.lock().unwrap() = Some(ctl.clone());
    if crate::fixture().is_some() {
        return stand_in(ask, tx, ctl);
    }
    #[cfg(feature = "stream")]
    {
        let _ = std::thread::Builder::new().name("prp-stream".into()).spawn(move || {
            // The one before is let go first: it used to close its connection up to a second later, which by then was
            // this one's ("ended the stream" right after a new quality or Try again).
            let _turn = turn(Duration::from_secs(4));
            OWNER.store(tx.gen, Ordering::SeqCst);
            let r = if ctl.stop.load(Ordering::Relaxed) { Ok(()) } else { real::run(&ask, &tx, &ctl) };
            // Hearth Link's connection for this stream, if it opened one: closed with it, however it ended.
            if OWNER.load(Ordering::SeqCst) == tx.gen {
                real::end();
                if TUNNELED.swap(false, Ordering::Relaxed) {
                    crate::link::tunnel_close();
                }
            }
            drop(_turn);
            if let Err((why, step)) = r {
                // Which step (1 finding it, 2 pairing, 3 starting the game, 4 the picture) and why, for Send logs.
                crate::log(&format!("couldn't play on {} at step {step}: {why}", ask.pc));
                tx.send(Event::Failed { why, step });
            }
            tx.send(Event::Ended);
            let mut g = RUNNING.lock().unwrap();
            if g.as_ref().map(|c| Arc::ptr_eq(c, &ctl)).unwrap_or(false) {
                *g = None;
            }
        });
    }
    #[cfg(not(feature = "stream"))]
    {
        tx.send(Event::Failed { why: "This copy of the app was built without its player".into(), step: 4 });
        tx.send(Event::Ended);
        *RUNNING.lock().unwrap() = None;
    }
}

/// CI's stand-in (HEARTH_PRP_FIXTURE): the steps in turn, then a picture made from the fixture's still with made-up
/// stats, so every page is pictured. HEARTH_PRP_STEP=connecting stops at "starting the game", =failed fails there.
fn stand_in(ask: Ask, tx: Tx, ctl: Arc<Control>) {
    let _ = std::thread::Builder::new().name("prp-stand-in".into()).spawn(move || {
        let only = std::env::var("HEARTH_PRP_STEP").unwrap_or_default();
        if ask.wake {
            tx.send(Event::Step(Step::Waking));
        }
        tx.send(Event::Step(Step::Found { lan: ask.lan, relay: false, ms: if ask.lan { 3 } else { 18 } }));
        tx.send(Event::Step(Step::Paired { now: false }));
        tx.send(Event::Step(Step::Starting(64)));
        if only == "connecting" {
            while !ctl.stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(200));
            }
            tx.send(Event::Ended);
            return;
        }
        if only == "failed" {
            tx.send(Event::Failed { why: format!("{} didn't answer", ask.pc), step: 1 });
            tx.send(Event::Ended);
            *RUNNING.lock().unwrap() = None;
            return;
        }
        let w = &ask.want;
        tx.send(Event::Step(Step::Picture { w: w.width, h: w.height, fps: w.fps, codec: "AV1" }));
        tx.send(Event::Started);
        tx.send(Event::Stats(Stats { rtt_ms: Some(if ask.lan { 3 } else { 18 }), w: w.width, h: w.height, fps: w.fps, kbps: w.kbps.min(42_000), dropped: 0, gpu: true, codec: "AV1", lan: ask.lan, relay: false, poor: false,
            lat: Lat { capture: Some(1.8), encode: Some(2.4), send: Some(0.2), network: Some(if ask.lan { 1.6 } else { 9.0 }), decode: Some(1.9), show: Some(2.1) } }));
        let still = crate::fixture()
            .and_then(|f| f.parent().map(|d| d.join("stream-frame.jpg")))
            .and_then(|p| image::open(p).ok())
            .map(|i| i.resize_exact(ask.out.0, ask.out.1, image::imageops::FilterType::Triangle).to_rgba8());
        let mut n: u32 = 0;
        while !ctl.stop.load(Ordering::Relaxed) {
            if let Some(b) = &still {
                let mut px = b.as_raw().clone();
                let shade = (n % 64) as u8 * 2;
                for y in 0..6usize {
                    for x in 0..6usize {
                        let i = (y * ask.out.0 as usize + x) * 4;
                        px[i..i + 3].copy_from_slice(&[shade, shade, shade]);
                    }
                }
                put_frame(Frame { w: ask.out.0, h: ask.out.1, rgba: px, made: std::time::Instant::now() }, &tx);
                STAND_IN_FRAMES.fetch_add(1, Ordering::Relaxed);
                n += 1;
            }
            std::thread::sleep(Duration::from_millis(33));
        }
        tx.send(Event::Ended);
    });
}

/// Windows' virtual-key code for a key iced names (what Sunshine reads), or None.
pub fn vk(named: Option<&str>, ch: Option<char>) -> Option<i16> {
    if let Some(c) = ch {
        let c = c.to_ascii_uppercase();
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(c as i16);
        }
        return Some(match c {
            ' ' => 0x20,
            ';' | ':' => 0xBA,
            '=' | '+' => 0xBB,
            ',' | '<' => 0xBC,
            '-' | '_' => 0xBD,
            '.' | '>' => 0xBE,
            '/' | '?' => 0xBF,
            '`' | '~' => 0xC0,
            '[' | '{' => 0xDB,
            '\\' | '|' => 0xDC,
            ']' | '}' => 0xDD,
            '\'' | '"' => 0xDE,
            _ => return None,
        });
    }
    let n = named?;
    if let Some(f) = n.strip_prefix('F').and_then(|x| x.parse::<i16>().ok()) {
        if (1..=24).contains(&f) {
            return Some(0x6F + f);
        }
    }
    Some(match n {
        "Backspace" => 0x08,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "Shift" => 0x10,
        "Control" => 0x11,
        "Alt" => 0x12,
        "Pause" => 0x13,
        "CapsLock" => 0x14,
        "Escape" => 0x1B,
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "ArrowLeft" => 0x25,
        "ArrowUp" => 0x26,
        "ArrowRight" => 0x27,
        "ArrowDown" => 0x28,
        "PrintScreen" => 0x2C,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Super" | "Meta" => 0x5B,
        "ContextMenu" => 0x5D,
        "NumLock" => 0x90,
        "ScrollLock" => 0x91,
        _ => return None,
    })
}

/// Hearth Stream, Hearth's own streaming (docs/HEARTH-STREAM.md): tried first; Sunshine and Moonlight only when that
/// PC doesn't have it yet.
#[cfg(feature = "stream")]
mod hs;

#[cfg(feature = "stream")]
mod real {
    use super::*;
    use crate::{host, link};
    use gstreamer as gst;
    use gstreamer::prelude::*;
    use moonlight_common::crypto::rustcrypto::RustCryptoBackend;
    use moonlight_common::stream::audio::{AudioConfig, AudioDecoder, AudioFrame, OpusMultistreamConfig};
    use moonlight_common::stream::c::bindings::{ConnectionStatus, Stage};
    use moonlight_common::stream::c::connection::ConnectionListenerC;
    use moonlight_common::stream::c::{MoonlightInstance, MoonlightStream};
    use moonlight_common::stream::connection::ConnectionListener;
    use moonlight_common::stream::control::{ActiveGamepads, ControllerButtons, KeyAction, KeyCode, KeyModifiers, MouseButton, MouseButtonAction};
    use moonlight_common::stream::video::{ColorRange, ColorSpace, DecodeResult, VideoDecodeUnit, VideoDecoder, VideoFormat, VideoFormats, VideoSetup};
    use moonlight_common::stream::{AesIv, AesKey, EncryptionFlags, MoonlightStreamSettings, StreamingConfig};
    use std::sync::mpsc;

    static STREAM: Mutex<Option<MoonlightStream>> = Mutex::new(None);
    static DECODED: AtomicU32 = AtomicU32::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);
    static DROPPED: AtomicU32 = AtomicU32::new(0);
    static POOR: AtomicBool = AtomicBool::new(false);
    static GPU: AtomicBool = AtomicBool::new(false);

    pub fn end() {
        super::hs::end();
        if let Some(s) = STREAM.lock().unwrap().take() {
            s.stop();
        }
    }

    pub fn send(s: Send) {
        if super::hs::playing() {
            return super::hs::send(s);
        }
        let g = STREAM.lock().unwrap();
        let Some(st) = g.as_ref() else { return };
        let _ = match s {
            Send::Key { vk, down, mods } => st.send_keyboard_event(KeyCode(vk), if down { KeyAction::Down } else { KeyAction::Up }, KeyModifiers::from_bits_truncate(mods as i8)),
            Send::MouseMove { dx, dy } => st.send_mouse_move(dx, dy),
            Send::MouseAt { x, y, w, h } => st.send_mouse_position(x, y, w, h),
            Send::Button { b, down } => {
                let btn = match b { 2 => MouseButton::Middle, 3 => MouseButton::Right, 4 => MouseButton::X1, 5 => MouseButton::X2, _ => MouseButton::Left };
                st.send_mouse_button(if down { MouseButtonAction::Press } else { MouseButtonAction::Release }, btn)
            }
            Send::Scroll(n) => st.send_scroll(n),
            Send::Text(t) => st.send_text(&t),
        };
    }

    /// Which formats this device can decode on its graphics card (else on the CPU), in Moonlight's terms.
    fn decodable() -> (VideoFormats, bool) {
        let has = |n: &str| gst::ElementFactory::find(n).is_some();
        let mut f = VideoFormats::empty();
        let mut gpu = false;
        if has("vah264dec") || has("avdec_h264") || has("openh264dec") {
            f |= VideoFormats::H264;
            gpu |= has("vah264dec");
        }
        if has("vah265dec") || has("avdec_h265") {
            f |= VideoFormats::H265;
            gpu |= has("vah265dec");
        }
        if has("vaav1dec") || has("dav1ddec") || has("av1dec") {
            f |= VideoFormats::AV1_MAIN8;
            gpu |= has("vaav1dec");
        }
        (f, gpu)
    }

    pub fn run(ask: &Ask, tx: &Tx, ctl: &Arc<Control>) -> Result<(), (String, u8)> {
        // OpenSSL's libcrypto, which Moonlight's core encrypts the stream with (this also links it in).
        openssl_sys::init();
        gst::init().map_err(|e| (format!("The player couldn't start ({e})"), 4))?;
        // A Hearth PC on your Tailscale that Hearth Link hasn't paired yet: paired now, as you chose it (yours, family's),
        // so its PIN goes over Hearth Link and nobody types one (the owner, Dec 3: "the entire goal is not to type any
        // pins"). Only a PC with no Hearth on it at all still shows a PIN here.
        let paired_now = ask.id.strip_prefix("ts:").and_then(link::pair_now);
        let owned;
        let ask = match paired_now {
            Some(id) => {
                owned = Ask { id, ..ask.clone() };
                &owned
            }
            None => ask,
        };
        // 1. Wake it, and find it.
        if ask.wake {
            tx.send(Event::Step(Step::Waking));
            link::wake(&ask.id).map_err(|e| (format!("Couldn't wake {}: {e}", ask.pc), 1))?;
        }
        let t0 = std::time::Instant::now();
        // Hearth Stream first: Hearth's own streaming, no PIN, no Sunshine (docs/HEARTH-STREAM.md). A PC that doesn't
        // have it yet is played the old way below.
        if !ask.id.starts_with("ts:") {
            loop {
                if ctl.stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                match link::tunnel_stream(&ask.id) {
                    Ok(r) => {
                        TUNNELED.store(true, Ordering::Relaxed);
                        crate::log(&format!("to {}: Hearth Stream, through Hearth Link's own connection after {} ms", ask.pc, t0.elapsed().as_millis()));
                        tx.send(Event::Step(Step::Found { lan: ask.lan, relay: r.relay, ms: (t0.elapsed().as_millis() as u32 / 8).max(1) }));
                        return super::hs::run(ask, tx, ctl, &r);
                    }
                    Err(e) if link::no_stream_there(&e) => {
                        crate::log(&format!("{} has no Hearth Stream yet ({e}): Sunshine instead", ask.pc));
                        break;
                    }
                    Err(e) if ask.wake && t0.elapsed() < Duration::from_secs(120) && (e.contains("didn't answer") || e.contains("Couldn't reach")) => std::thread::sleep(Duration::from_secs(3)),
                    Err(e) => return Err((e, 1)),
                }
            }
        }
        // Through Hearth Link's own connection to that PC first (no Tailscale, no router port). Only when Hearth Link
        // can't open it (an older one on either PC) is the PC reached the old way, at the address it gives.
        let via = if ask.id.starts_with("ts:") {
            None
        } else {
            loop {
                if ctl.stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                match link::tunnel(&ask.id) {
                    Ok(r) => {
                        TUNNELED.store(true, Ordering::Relaxed);
                        break Some(r);
                    }
                    Err(e) if link::tunnel_unavailable(&e) => {
                        crate::log(&format!("Hearth Link's own connection isn't there ({e}); to the PC's address instead"));
                        break None;
                    }
                    // A PC being woken takes a while to answer.
                    Err(e) if ask.wake && t0.elapsed() < Duration::from_secs(120) && (e.contains("didn't answer") || e.contains("Couldn't reach")) => std::thread::sleep(Duration::from_secs(3)),
                    Err(e) => return Err((e, 1)),
                }
            }
        };
        let tunneled = via.is_some();
        crate::log(&format!("to {}: {} after {} ms", ask.pc, if tunneled { "through Hearth Link's own connection" } else { "at the address it gives (no Hearth Link connection)" }, t0.elapsed().as_millis()));
        let r = if let Some(r) = via { r } else { loop {
            if ctl.stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            match link::remote(&ask.id) {
                Ok(r) if r.running && !r.host.is_empty() => break r,
                Ok(r) if !r.on => return Err((format!("{} doesn't let your devices play on it yet (Settings › Remote play on that PC)", ask.pc), 1)),
                _ if t0.elapsed() > Duration::from_secs(if ask.wake { 120 } else { 20 }) => {
                    return Err((format!("{} didn't answer", ask.pc), 1));
                }
                _ => std::thread::sleep(Duration::from_secs(3)),
            }
        } };
        let ping = std::time::Instant::now();
        // 2. Your own device: no PIN (Hearth Link hands it over if this device is new to that PC).
        let had = host::load_identity(&host::dir_for(&ask.id)).is_some();
        let txp = tx.clone();
        let h = host::connect(&ask.id, &r.host, &ask.me, move |pin| { txp.send(Event::Step(Step::Pin(pin))); }).map_err(|e| (e, 2))?;
        crate::log(&format!("{} answered and knows this device after {} ms ({})", ask.pc, ping.elapsed().as_millis(), if had { "paired before" } else { "paired now" }));
        let ms = (ping.elapsed().as_millis() as u32 / 8).max(1); // a few round trips; replaced by the stream's own
        tx.send(Event::Step(Step::Found { lan: ask.lan, relay: r.relay, ms }));
        tx.send(Event::Step(Step::Paired { now: !had }));
        // 3. Start the game.
        tx.send(Event::Step(Step::Starting(10)));
        let (can, gpu) = decodable();
        GPU.store(gpu, Ordering::Relaxed);
        let mut want_f = VideoFormats::empty();
        for c in &ask.want.codecs {
            want_f |= match *c { "av1" => VideoFormats::AV1_MAIN8, "hevc" => VideoFormats::H265, _ => VideoFormats::H264 };
        }
        let mut formats = can & want_f;
        if formats.is_empty() {
            formats = can & VideoFormats::H264;
        }
        if formats.is_empty() {
            return Err(("This device can't decode the PC's picture (no H.264 decoder)".into(), 4));
        }
        let instance = MoonlightInstance::global().map_err(|e| (format!("{e:?}"), 3))?;
        let mut settings = MoonlightStreamSettings {
            width: ask.want.width,
            height: ask.want.height,
            fps: ask.want.fps,
            fps_x100: ask.want.fps * 100,
            bitrate: ask.want.kbps,
            packet_size: if ask.lan && !tunneled { 1392 } else { 1024 },
            encryption_flags: EncryptionFlags::all(),
            streaming_remotely: if ask.lan && !tunneled { StreamingConfig::Local } else { StreamingConfig::Remote },
            sops: true,
            // The window shows an SDR picture: HDR is asked for only once the window can show it.
            hdr: false,
            supported_video_formats: formats,
            color_space: ColorSpace::Rec709,
            color_range: ColorRange::Limited,
            local_audio_play_mode: false,
            audio_config: if ask.want.channels >= 6 { AudioConfig::SURROUND_51 } else { AudioConfig::STEREO },
            gamepads_attached: if ask.controller { ActiveGamepads::GAMEPAD_1 } else { ActiveGamepads::empty() },
            gamepads_persist_after_disconnect: false,
            enable_mic: ask.want.mic,
        };
        let ver = h.version().map_err(|e| (format!("{e:?}"), 3))?;
        let gfe = h.gfe_version().map_err(|e| (format!("{e:?}"), 3))?;
        let modes = h.server_codec_mode_support().map_err(|e| (format!("{e:?}"), 3))?;
        settings.adjust_for_server(ver, &gfe, modes).map_err(|e| (format!("{e:?}"), 3))?;
        let crypto = RustCryptoBackend;
        let key = AesKey::new_random(&crypto).map_err(|e| (format!("{e:?}"), 3))?;
        let iv = AesIv::new_random(&crypto).map_err(|e| (format!("{e:?}"), 3))?;
        // Sunshine's entry to stream: its Desktop (a game is started on it by Hearth Link), or Steam Big Picture.
        let apps = host::games(&h).map_err(|e| (e, 3))?;
        let desktop = apps.iter().find(|a| a.is_desktop()).or(apps.first()).map(|a| a.id).ok_or(("That PC's remote play offers nothing to play".to_string(), 3))?;
        let app = match &ask.what {
            What::BigPicture => apps.iter().find(|a| a.is_big_picture()).map(|a| a.id).unwrap_or(desktop),
            _ => desktop,
        };
        tx.send(Event::Step(Step::Starting(30)));
        let config = h
            .start_stream(moonlight_common::AppId(app), &settings, key, iv, instance.launch_query_parameters())
            .map_err(|e| (format!("{} couldn't start {} ({e:?})", ask.pc, ask.game), 3))?;
        if let What::Game(g) = &ask.what {
            tx.send(Event::Step(Step::Starting(50)));
            link::launch(&ask.id, g).map_err(|e| (format!("{} couldn't start {}: {e}", ask.pc, ask.game), 3))?;
        }
        tx.send(Event::Step(Step::Starting(70)));
        // 4. The picture.
        DECODED.store(0, Ordering::Relaxed);
        BYTES.store(0, Ordering::Relaxed);
        DROPPED.store(0, Ordering::Relaxed);
        POOR.store(false, Ordering::Relaxed);
        let (rum_tx, rum_rx) = mpsc::channel::<(f32, f32, u16)>();
        let started = Arc::new(AtomicBool::new(false));
        let listen = Listen { tx: tx.clone(), rumble: rum_tx, started: started.clone() };
        let video = Video { tx: tx.clone(), out: ask.out, pipeline: None, src: None, last: None, started: started.clone(), codec: "H.264" };
        let audio = Audio::new().map_err(|e| (format!("The sound couldn't start ({e})"), 4))?;
        let stream = instance
            .start_connection(config, settings.clone(), listen.clone(), listen, video, audio)
            .map_err(|e| (format!("The picture couldn't get through ({e:?})"), 4))?;
        *STREAM.lock().unwrap() = Some(stream);
        // The controller, straight to the PC; Guide held opens the quick menu instead.
        if ask.controller {
            let (nav_tx, nav_rx) = mpsc::channel::<spad::Nav>();
            spad::run(ask.prefer_builtin, ctl.flags.clone(), |p| {
                let (b, lt, rt, lx, ly, rx, ry) = crate::input::moonlight(&p);
                if let Some(s) = STREAM.lock().unwrap().as_ref() {
                    let _ = s.send_multi_controller(0, ActiveGamepads::GAMEPAD_1, ControllerButtons::from_bits_truncate(b), lt, rt, lx, ly, rx, ry);
                }
            }, nav_tx, rum_rx);
            let tx2 = tx.clone();
            let _ = std::thread::Builder::new().name("prp-nav".into()).spawn(move || {
                while let Ok(n) = nav_rx.recv() {
                    tx2.send(Event::Nav(n));
                }
            });
        }
        // Stats once a second, until End.
        let (mut last_d, mut last_b) = (0u32, 0u64);
        let codec = match () {
            _ if (formats & VideoFormats::MASK_AV1) == formats => "AV1",
            _ if (formats & VideoFormats::MASK_H265) == formats => "HEVC",
            _ => "H.264",
        };
        while !ctl.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(1));
            let d = DECODED.load(Ordering::Relaxed);
            let b = BYTES.load(Ordering::Relaxed);
            let rtt = STREAM.lock().unwrap().as_ref().and_then(|s| s.estimated_rtt_info().ok()).map(|r| r.rtt.as_millis() as u32);
            tx.send(Event::Stats(Stats {
                rtt_ms: rtt,
                w: settings.width,
                h: settings.height,
                fps: d.saturating_sub(last_d),
                kbps: (b.saturating_sub(last_b) * 8 / 1000) as u32,
                dropped: DROPPED.load(Ordering::Relaxed),
                gpu: GPU.load(Ordering::Relaxed),
                codec,
                lan: ask.lan,
                relay: r.relay,
                poor: POOR.load(Ordering::Relaxed),
                lat: Lat { show: take_shown(), ..Lat::default() },
            }));
            last_d = d;
            last_b = b;
            if STREAM.lock().unwrap().is_none() {
                break; // the connection ended (connection_terminated)
            }
        }
        end();
        Ok(())
    }

    #[derive(Clone)]
    struct Listen {
        tx: Tx,
        rumble: mpsc::Sender<(f32, f32, u16)>,
        started: Arc<AtomicBool>,
    }

    impl ConnectionListener for Listen {
        fn controller_rumble(&mut self, _n: u16, low: u16, high: u16) {
            let _ = self.rumble.send((low as f32 / 65535.0, high as f32 / 65535.0, if low == 0 && high == 0 { 0 } else { 5000 }));
        }
        fn connection_terminated(&mut self, error_code: i32) {
            if error_code != 0 {
                let why = if self.started.load(Ordering::Relaxed) { "The connection to the PC dropped" } else { "The picture couldn't get through" };
                self.tx.send(Event::Failed { why: format!("{why} (code {error_code})"), step: 4 });
            }
            if let Some(s) = STREAM.lock().unwrap().take() {
                std::thread::spawn(move || s.stop());
            }
        }
    }

    impl ConnectionListenerC for Listen {
        fn stage_starting(&mut self, stage: Stage) {
            let p = match stage { Stage::RtspHandshake => 80, Stage::VideoStreamInit => 88, Stage::VideoStreamStart => 95, _ => return };
            self.tx.send(Event::Step(Step::Starting(p)));
        }
        fn stage_complete(&mut self, _stage: Stage) {}
        fn stage_failed(&mut self, stage: Stage, error_code: i32) {
            crate::log(&format!("stage {stage:?} failed ({error_code})"));
        }
        fn connection_started(&mut self) {}
        fn log_message(&mut self, message: &str) {
            log::debug!("moonlight: {}", message.trim_end());
        }
        fn connection_status_update(&mut self, status: ConnectionStatus) {
            POOR.store(matches!(status, ConnectionStatus::Poor), Ordering::Relaxed);
        }
    }

    struct Video {
        tx: Tx,
        out: (u32, u32),
        pipeline: Option<gst::Pipeline>,
        src: Option<gstreamer_app::AppSrc>,
        last: Option<u64>,
        started: Arc<AtomicBool>,
        codec: &'static str,
    }

    impl VideoDecoder for Video {
        fn setup(&mut self, setup: VideoSetup) -> i32 {
            let (caps, parse, codec) = match setup.format {
                VideoFormat::H264 | VideoFormat::H264High8_444 => ("video/x-h264,stream-format=byte-stream,alignment=au", "h264parse", "H.264"),
                VideoFormat::H265 | VideoFormat::H265Main10 | VideoFormat::H265Rext8_444 | VideoFormat::H265Rext10_444 => ("video/x-h265,stream-format=byte-stream,alignment=au", "h265parse", "HEVC"),
                _ => ("video/x-av1,stream-format=obu-stream,alignment=tu", "av1parse", "AV1"),
            };
            self.codec = codec;
            let (ow, oh) = self.out;
            let scale = if gst::ElementFactory::find("vapostproc").is_some() { "vapostproc" } else { "videoconvertscale" };
            let desc = format!(
                "appsrc name=src is-live=true format=time do-timestamp=true caps=\"{caps}\" ! {parse} ! decodebin ! queue max-size-buffers=1 leaky=downstream ! {scale} ! videoconvert ! video/x-raw,format=RGBA,width={ow},height={oh},pixel-aspect-ratio=1/1 ! appsink name=pic sync=false max-buffers=1 drop=true"
            );
            let Ok(el) = gst::parse::launch(&desc) else { return -1 };
            let Ok(pipeline) = el.downcast::<gst::Pipeline>() else { return -1 };
            let Some(src) = pipeline.by_name("src").and_then(|e| e.downcast::<gstreamer_app::AppSrc>().ok()) else { return -1 };
            let Some(sink) = pipeline.by_name("pic").and_then(|e| e.downcast::<gstreamer_app::AppSink>().ok()) else { return -1 };
            let tx = self.tx.clone();
            let started = self.started.clone();
            let pic = Step::Picture { w: setup.width, h: setup.height, fps: setup.redraw_rate, codec };
            sink.set_callbacks(
                gstreamer_app::AppSinkCallbacks::builder()
                    .new_sample(move |s| {
                        let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                        let (w, h) = sample.caps().and_then(|c| c.structure(0).map(|st| (st.get::<i32>("width").unwrap_or(0), st.get::<i32>("height").unwrap_or(0)))).unwrap_or((0, 0));
                        if let Some(buf) = sample.buffer() {
                            if let Ok(map) = buf.map_readable() {
                                let n = (w * h * 4) as usize;
                                if w > 0 && h > 0 && map.len() >= n {
                                    DECODED.fetch_add(1, Ordering::Relaxed);
                                    if !started.swap(true, Ordering::Relaxed) {
                                        tx.send(Event::Step(pic.clone()));
                                        tx.send(Event::Started);
                                    }
                                    put_frame(Frame { w: w as u32, h: h as u32, rgba: map[..n].to_vec(), made: std::time::Instant::now() }, &tx);
                                }
                            }
                        }
                        Ok(gst::FlowSuccess::Ok)
                    })
                    .build(),
            );
            // Which decoder decodebin picked: the graphics card's (va…) or the CPU's.
            if let Some(bin) = pipeline.iterate_recurse().into_iter().flatten().find(|e| e.factory().map(|f| f.name().starts_with("decodebin")).unwrap_or(false)) {
                if let Ok(b) = bin.downcast::<gst::Bin>() {
                    b.connect_element_added(|_, e| {
                        if let Some(f) = e.factory() {
                            let n = f.name();
                            if n.ends_with("dec") {
                                GPU.store(n.starts_with("va"), Ordering::Relaxed);
                            }
                        }
                    });
                }
            }
            self.src = Some(src);
            self.pipeline = Some(pipeline);
            0
        }
        fn start(&mut self) {
            if let Some(p) = &self.pipeline {
                let _ = p.set_state(gst::State::Playing);
            }
        }
        fn submit_decode_unit(&mut self, unit: VideoDecodeUnit<&[u8]>) -> DecodeResult {
            let n: u64 = unit.frame_number.0 as u64;
            if let Some(l) = self.last {
                if n > l + 1 {
                    DROPPED.fetch_add((n - l - 1) as u32, Ordering::Relaxed);
                }
            }
            self.last = Some(n);
            let len: usize = unit.buffers.iter().map(|b| b.data.len()).sum();
            BYTES.fetch_add(len as u64, Ordering::Relaxed);
            let mut v = Vec::with_capacity(len);
            for b in unit.buffers.iter() {
                v.extend_from_slice(b.data);
            }
            let mut buf = gst::Buffer::from_slice(v);
            if let Some(m) = buf.get_mut() {
                m.set_pts(gst::ClockTime::from_nseconds(unit.timestamp.as_nanos() as u64));
            }
            match &self.src {
                Some(s) if s.push_buffer(buf).is_ok() => DecodeResult::Ok,
                _ => DecodeResult::NeedIdr,
            }
        }
        fn stop(&mut self) {
            if let Some(p) = self.pipeline.take() {
                let _ = p.set_state(gst::State::Null);
            }
            self.src = None;
        }
        fn supported_formats(&self) -> VideoFormats {
            decodable().0
        }
    }

    struct Audio {
        pipeline: gst::Pipeline,
        src: gstreamer_app::AppSrc,
        config: AudioConfig,
    }

    impl Audio {
        fn new() -> Result<Audio, String> {
            let el = gst::parse::launch("appsrc name=src is-live=true format=time do-timestamp=true ! opusparse ! opusdec ! audioconvert ! audioresample ! autoaudiosink sync=false")
                .map_err(|e| e.to_string())?;
            let pipeline = el.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
            let src = pipeline.by_name("src").and_then(|e| e.downcast::<gstreamer_app::AppSrc>().ok()).ok_or("no source")?;
            Ok(Audio { pipeline, src, config: AudioConfig::STEREO })
        }
    }

    impl AudioDecoder for Audio {
        fn setup(&mut self, audio_config: AudioConfig, c: OpusMultistreamConfig) -> i32 {
            self.config = audio_config;
            let map = &c.mapping[..c.channel_count as usize];
            let caps = gst::Caps::builder("audio/x-opus")
                .field("rate", c.sample_rate as i32)
                .field("channels", c.channel_count as i32)
                .field("stream-count", c.streams as i32)
                .field("coupled-count", c.coupled_streams as i32)
                .field("channel-mapping-family", if c.channel_count > 2 { 1i32 } else { 0i32 })
                .field("channel-mapping", gst::Array::from_iter(map.iter().map(|x| (*x as i32).to_send_value())))
                .build();
            self.src.set_caps(Some(&caps));
            0
        }
        fn start(&mut self) {
            let _ = self.pipeline.set_state(gst::State::Playing);
        }
        fn decode_and_play_sample(&mut self, f: AudioFrame<&[u8]>) {
            let _ = self.src.push_buffer(gst::Buffer::from_slice(f.buffer.to_vec()));
        }
        fn stop(&mut self) {
            let _ = self.pipeline.set_state(gst::State::Null);
        }
        fn config(&self) -> AudioConfig {
            self.config
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "stream")]
    #[test]
    fn the_next_stream_waits_for_the_last_but_not_forever() {
        let first = turn(Duration::ZERO).expect("nothing runs");
        assert!(std::thread::spawn(|| turn(Duration::from_millis(60)).is_none()).join().unwrap(), "given up on, not waited for forever");
        let next = std::thread::spawn(|| turn(Duration::from_secs(5)).is_some());
        std::thread::sleep(Duration::from_millis(50));
        drop(first);
        assert!(next.join().unwrap());
    }

    #[test]
    fn keys_for_the_pc() {
        assert_eq!(vk(None, Some('a')), Some(0x41));
        assert_eq!(vk(None, Some('7')), Some(0x37));
        assert_eq!(vk(Some("Enter"), None), Some(0x0D));
        assert_eq!(vk(Some("F5"), None), Some(0x74));
        assert_eq!(vk(Some("ArrowUp"), None), Some(0x26));
        assert_eq!(vk(Some("Nonsense"), None), None);
    }

    #[test]
    fn stats_in_words() {
        let s = Stats { rtt_ms: Some(18), w: 2560, h: 1440, ..Stats::default() };
        assert_eq!((s.size(), s.path(), s.bars()), ("1440p".to_string(), "Direct", 4));
        let p = Stats { rtt_ms: Some(140), lan: true, ..Stats::default() };
        assert_eq!((p.path(), p.bars()), ("Home network", 1));
    }

    #[test]
    fn latency_in_words() {
        let l = Lat { capture: Some(2.0), encode: Some(3.0), send: Some(0.2), network: Some(4.0), decode: Some(1.8), show: Some(12.0) };
        assert!((l.total().unwrap() - 23.0).abs() < 0.01, "{:?}", l.total());
        assert_eq!(l.parts().as_deref(), Some("PC 5.2 · network 4.0 · here 14 ms"));
        assert_eq!(l.stages().as_deref(), Some("capture 2.0 · encode 3.0 · send 0.2 · network 4.0 · decode 1.8 · show 12 ms"));
        // Moonlight's core (or an older PC): only what this device measured, and no end-to-end number made up.
        let m = Lat { show: Some(3.0), ..Lat::default() };
        assert_eq!(m.total(), None);
        assert_eq!(m.stages().as_deref(), Some("show 3.0 ms"));
        assert_eq!(Lat::default().parts(), None);
        note_latency(&m);
        assert_eq!(last_latency(), None, "nothing measured end to end: nothing shown");
        note_latency(&l);
        assert!((last_latency().unwrap() - 23.0).abs() < 0.01);
        assert_eq!(ms_words(9.96), "10");
    }

    #[test]
    fn showing_is_timed_from_handing_over_to_drawn() {
        let _ = take_shown();
        assert_eq!(take_shown(), None);
        shown(std::time::Instant::now() - std::time::Duration::from_millis(8));
        let v = take_shown().unwrap();
        assert!((7.9..30.0).contains(&v), "{v}");
    }
}
