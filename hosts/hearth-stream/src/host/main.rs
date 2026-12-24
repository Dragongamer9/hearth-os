//! hearth-stream-host: one Hearth Stream session on this PC (docs/HEARTH-STREAM.md). Hearth Link starts it when one of
//! your devices (or family, if this PC allows it) wants to play here, and stops it when the session ends. It listens
//! only on this PC (127.0.0.1): Hearth Link's own encrypted connection is the only way in.
//!
//! `hearth-stream-host serve --port 47789 [--for NAME] [--screen NAME]`
//! `hearth-stream-host check`  (what this PC can stream with, as JSON: Settings and CI read it)

mod capture;
mod desk_socket;
mod encode;
mod gpu;
mod input;
mod pointer;

use gstreamer as gst;
use gstreamer::prelude::*;
use hearth_stream::clock::{self, Stage};
use hearth_stream::media::{self, KIND_AUDIO, KIND_HELLO, KIND_VIDEO};
use hearth_stream::proto::{self, Msg};
use std::io::BufReader;
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn log(s: &str) {
    eprintln!("hearth-stream-host: {s}");
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("serve") => {
            let port: u16 = arg(&args, "--port").and_then(|p| p.parse().ok()).unwrap_or(hearth_stream::BASE);
            let who = arg(&args, "--for").unwrap_or_else(|| "a device".into());
            let screen = arg(&args, "--screen").or_else(saved_screen);
            let code = match serve(port, &who, screen.as_deref()) {
                Ok(()) => 0,
                Err(e) => {
                    log(&e);
                    1
                }
            };
            std::process::exit(code);
        }
        Some("check") => {
            let ok = gst::init().is_ok();
            let present = |n: &str| ok && encode::has(n);
            let codecs = encode::codecs(&present);
            let enc: Vec<&str> = codecs.iter().filter_map(|c| encode::encoder_for(c, &present).map(|e| e.element)).collect();
            let screen = capture::Capture::open(None).map(|c| c.info.name.clone());
            println!(
                "{}",
                serde_json::json!({"gstreamer": ok, "codecs": codecs, "encoders": enc, "opus": present("opusenc"),
                    "screen": screen.as_ref().ok(), "screenProblem": screen.as_ref().err(), "uinput": std::path::Path::new("/dev/uinput").exists()})
            );
        }
        _ => {
            eprintln!("hearth-stream-host serve --port PORT [--for NAME] [--screen NAME] | check");
            std::process::exit(2);
        }
    }
}

/// The screen Settings › Remote play & desktop names for streaming (~/.config/hearth/stream.json "screen").
fn saved_screen() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{home}/.config/hearth/stream.json")).ok()?).ok()?;
    v["screen"].as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

/// Where the player's datagrams come from (Hearth Link's socket on this PC): learned from its hello, kept current.
#[derive(Default)]
struct Peer(Mutex<Option<SocketAddr>>);

/// `first`: called when the player's first hello arrives (the picture's: a whole picture is made right then, so the
/// first one the player gets is whole and it never waits to ask for one; pictures made before it knew where to send
/// were never sent).
fn listen_hellos(sock: UdpSocket, peer: Arc<Peer>, stop: Arc<AtomicBool>, first: Option<Box<dyn Fn() + Send>>) {
    let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
    let mut buf = [0u8; 2048];
    while !stop.load(Ordering::Relaxed) {
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            if media::head(&buf[..n]).map(|h| h.kind == KIND_HELLO).unwrap_or(false) {
                let was = peer.0.lock().unwrap().replace(from);
                if was.is_none() {
                    if let Some(f) = &first {
                        f();
                    }
                }
            }
        }
    }
}

/// The PC's part of each frame, averaged once a second and sent to the player (Msg::Timing): reading the screen,
/// encoding (from the frame going into the encoder to it coming out), and cutting it up and sending it.
static CAPTURE: Stage = Stage::new();
static ENCODE: Stage = Stage::new();
static SEND: Stage = Stage::new();

/// Datagrams sent back to back before a short pause: Hearth Link reads them from a socket that holds about a hundred
/// (Linux's default buffer), so a big frame sent all at once lost its last datagrams there before they ever left this
/// PC (and a lost frame costs a whole new picture). A pause of a tenth of a millisecond lets it catch up.
pub const BURST: usize = 48;
pub const BURST_PAUSE_US: u64 = 100;

/// Where the pauses go for `n` datagrams: after every BURST of them, never after the last.
pub fn pauses(n: usize) -> usize {
    n.saturating_sub(1) / BURST
}

fn send_all(sock: &UdpSocket, peer: &Peer, ds: &[Vec<u8>]) -> usize {
    let Some(to) = *peer.0.lock().unwrap() else { return 0 };
    let mut sent = 0;
    for (i, d) in ds.iter().enumerate() {
        if i > 0 && i % BURST == 0 && !encode::before() {
            std::thread::sleep(Duration::from_micros(BURST_PAUSE_US));
        }
        if sock.send_to(d, to).is_ok() {
            sent += d.len();
        }
    }
    sent
}

fn fail(ctl: &mut TcpStream, step: u8, why: &str) -> String {
    let _ = proto::write_msg(ctl, &Msg::Fail { step, why: why.to_string() });
    why.to_string()
}

/// A port of ours: the last session's host was stopped a moment ago and may still hold it (Try again, a new quality), so
/// it's asked for again for up to 5 seconds instead of giving up at once.
fn soon<T>(mut open: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match open() {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            r => return r,
        }
    }
}

fn serve(port: u16, who: &str, screen: Option<&str>) -> Result<(), String> {
    let listener = soon(|| TcpListener::bind(("127.0.0.1", port))).map_err(|e| format!("Couldn't open port {port} on this PC ({e})"))?;
    let _ = listener.set_nonblocking(true);
    let vsock = soon(|| UdpSocket::bind(("127.0.0.1", port + hearth_stream::VIDEO_OFF))).map_err(|e| format!("Couldn't open the picture's port ({e})"))?;
    let asock = soon(|| UdpSocket::bind(("127.0.0.1", port + hearth_stream::AUDIO_OFF))).map_err(|e| format!("Couldn't open the sound's port ({e})"))?;
    log(&format!("waiting for {who} on 127.0.0.1:{port}"));
    // Only one player, and only for two minutes: an unused session ends by itself.
    let until = Instant::now() + Duration::from_secs(120);
    let mut ctl = loop {
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return Err(format!("{who} never connected")),
        }
    };
    drop(listener);
    let _ = ctl.set_nonblocking(false);
    let _ = ctl.set_nodelay(true);
    let _ = ctl.set_read_timeout(Some(Duration::from_secs(20)));
    let mut reader = BufReader::new(ctl.try_clone().map_err(|e| e.to_string())?);
    let hello = loop {
        match proto::read_msg(&mut reader) {
            Ok(Some(m @ Msg::Hello { .. })) => break m,
            Ok(_) => continue,
            Err(e) => return Err(format!("{who} didn't say hello ({e})")),
        }
    };
    let Msg::Hello { v, name, width, height, fps, kbps, codecs, channels } = hello else { unreachable!() };
    log(&format!("{name}: wants {width}x{height} at {fps} fps, {kbps} kbps, {codecs:?}"));
    if v != proto::VERSION {
        return Err(fail(&mut ctl, 3, &format!("This PC's Hearth Stream speaks version {} and {name}'s speaks {v}: update both in the Hearth Store", proto::VERSION)));
    }
    gst::init().map_err(|e| fail(&mut ctl, 3, &format!("GStreamer couldn't start on this PC ({e})")))?;
    let present = |n: &str| encode::has(n);
    let ours = encode::codecs(&present);
    let tries = encode::candidates(&codecs, &present);
    if tries.is_empty() {
        return Err(fail(&mut ctl, 4, &format!("This PC can't make a picture {name} can show (this PC: {}; {name}: {})", ours.join(", "), codecs.join(", "))));
    }
    // The screen: Desktop Mode's (labwc's screen copy; its first picture tells its size and form), else Game Mode's
    // (gamescope's own stream). Each encoder is tried in turn until one sets up (HEVC's, then H.264's).
    let fps = fps.clamp(10, 240);
    let kbps_max = kbps.clamp(500, 150_000);  // Low signal asks for about 1 Mbps (the owner, Dec 11, 2026)
    // A nearly full graphics card: idle AI tools are asked to let go of their memory first (gpu.rs).
    if let Some((u, total)) = gpu::nvidia_memory().filter(|(u, t)| gpu::tight(*u, *t)) {
        let did = gpu::free_idle_ai();
        log(&format!("the graphics card had {u} of {total} MiB in use; {}", if did.is_empty() { "nothing idle to free".to_string() } else { did.join("; ") }));
        if !did.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
    }
    let build = |enc: &encode::Enc, desc: &str| -> Result<encode::Video, String> { encode::video(desc, enc.kind, kbps_max, fps) };
    let (video, screen_name, desk, first_sample, w, h, enc) = match capture::Capture::open(screen) {
        Ok(mut cap) => {
            // A screen turned off or on just now (the owner's PC, Dec 11, 2026: the cooler's LCD went off and the first
            // picture failed): the screens are looked at again and the picture asked once more.
            let (shape, first) = match cap.grab() {
                Ok(x) => x,
                Err(e) => {
                    log(&format!("first picture: {e}; looking at the screens again"));
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    cap = capture::Capture::open(screen).map_err(|e| fail(&mut ctl, 4, &e))?;
                    cap.grab().map_err(|e| fail(&mut ctl, 4, &e))?
                }
            };
            let (w, h) = fit(shape.w, shape.h, width, height);
            let mut last = String::new();
            let mut got = None;
            for enc in &tries {
                let desc = encode::video_desc(enc, shape.format, shape.w, shape.h, w, h, fps, shape.flipped, &present);
                match build(enc, &desc) {
                    Ok(v) => { got = Some((v, enc.clone())); break; }
                    Err(e) => { log(&format!("{}: {e}; trying the next encoder", enc.element)); last = e; }
                }
            }
            let (video, enc) = got.ok_or_else(|| fail(&mut ctl, 4, &gpu::explain(&last, gpu::nvidia_memory())))?;
            log(&format!("picture: {} {}x{} → {w}x{h}, {}", cap.info.name, shape.w, shape.h, enc.element));
            let name = cap.info.name.clone();
            (video, name, Some((cap, first)), None, w, h, enc)
        }
        Err(desk_err) if gamescope_running() => {
            if !encode::has("pipewiresrc") {
                return Err(fail(&mut ctl, 4, "Game Mode's picture needs GStreamer's PipeWire plugin on this PC (gstreamer1.0-pipewire)"));
            }
            let (w, h) = ((width.max(320)) & !1, (height.max(240)) & !1);
            let mut last = String::new();
            let mut got = None;
            for enc in &tries {
                let desc = encode::gamescope_desc(enc, w, h, &present);
                match build(enc, &desc) {
                    Ok(v) => { got = Some((v, enc.clone())); break; }
                    Err(e) => { log(&format!("{}: {e}; trying the next encoder", enc.element)); last = e; }
                }
            }
            let (video, enc) = got.ok_or_else(|| fail(&mut ctl, 4, &gpu::explain(&last, gpu::nvidia_memory())))?;
            log(&format!("picture: Game Mode (gamescope) → {w}x{h}, {} (the desktop: {desk_err})", enc.element));
            // The first picture within 8 seconds, or it's said plainly.
            let first = video.sink.try_pull_sample(gst::ClockTime::from_seconds(8));
            if first.is_none() {
                let _ = video.pipeline.set_state(gst::State::Null);
                return Err(fail(&mut ctl, 4, "Game Mode didn't give a picture (gamescope's PipeWire stream isn't there). Switch this PC to Desktop Mode and Try again"));
            }
            (video, "Game Mode".to_string(), None, first, w, h, enc)
        }
        Err(e) => return Err(fail(&mut ctl, 4, &e)),
    };
    let codec = enc.codec.to_string();
    let kind = enc.kind;
    // The sound (a PC with no sound still streams its picture).
    let audio = if encode::has("opusenc") {
        match encode::audio(&encode::audio_desc(encode::default_monitor().as_deref(), channels)) {
            Ok(a) => Some(a),
            Err(e) => {
                log(&e);
                None
            }
        }
    } else {
        None
    };
    proto::write_msg(&mut ctl, &Msg::Ready { codec: codec.clone(), width: w, height: h, fps, kbps: kbps_max, screen: screen_name.clone(), encoder: enc.element.into() })
        .map_err(|e| e.to_string())?;

    let stop = Arc::new(AtomicBool::new(false));
    let vpeer = Arc::new(Peer::default());
    let apeer = Arc::new(Peer::default());
    {
        let (s, p, st) = (vsock.try_clone().map_err(|e| e.to_string())?, vpeer.clone(), stop.clone());
        let sink = video.sink.clone();
        let key: Box<dyn Fn() + Send> = Box::new(move || encode::force_key(&sink));
        std::thread::spawn(move || listen_hellos(s, p, st, Some(key)));
        let (s, p, st) = (asock.try_clone().map_err(|e| e.to_string())?, apeer.clone(), stop.clone());
        std::thread::spawn(move || listen_hellos(s, p, st, None));
    }
    // The screen, fps times a second, into the encoder (Desktop Mode; Game Mode's stream feeds itself).
    if let (Some((mut cap, first)), Some(src)) = (desk, video.src.clone()) {
        let stop = stop.clone();
        std::thread::Builder::new().name("capture".into()).spawn(move || {
            let step = Duration::from_secs_f64(1.0 / fps as f64);
            let mut next = Instant::now();
            let mut px = Some(first);
            let mut fails = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let t0 = Instant::now();
                let frame = match px.take() {
                    Some(p) => Ok(p),
                    None => cap.grab().map(|(_, p)| p),
                };
                CAPTURE.add(t0.elapsed().as_micros() as u64);
                match frame {
                    Ok(p) => {
                        fails = 0;
                        if src.push_buffer(gst::Buffer::from_mut_slice(p)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        fails += 1;
                        if fails == 1 || fails % 100 == 0 {
                            log(&e);
                        }
                        if fails > 300 {
                            break;
                        }
                    }
                }
                next += step;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    next = now;
                }
            }
            let _ = src.end_of_stream();
        }).map_err(|e| e.to_string())?;
    }
    // Encoded pictures out, as datagrams. `no_picture`: they stopped coming on their own (the screen or the encoder).
    let no_picture = Arc::new(AtomicBool::new(false));
    let sent_bytes = Arc::new(AtomicU32::new(0));
    {
        let (sink, sock, peer, stop, sent) = (video.sink.clone(), vsock.try_clone().map_err(|e| e.to_string())?, vpeer.clone(), stop.clone(), sent_bytes.clone());
        // When each frame leaves the source for the encoder (this PC's clock), in order: the encoder gives every frame
        // back in the same order (no B-frames, nothing dropped after the source), so the first one waiting is the
        // frame that just came out. (A frame's own time can't be used for this: encoders and parsers may change it.)
        let entered: Arc<Mutex<std::collections::VecDeque<u64>>> = Arc::new(Mutex::new(std::collections::VecDeque::new()));
        if let Some(pad) = video.pipeline.by_name("src").or_else(|| video.pipeline.by_name("pw")).and_then(|e| e.static_pad("src")) {
            let entered = entered.clone();
            let _ = pad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
                let mut q = entered.lock().unwrap();
                q.push_back(clock::now_us());
                while q.len() > 16 {
                    q.pop_front();
                }
                gst::PadProbeReturn::Ok
            });
        }
        let mut first = first_sample;
        let no_picture = no_picture.clone();
        std::thread::Builder::new().name("video-out".into()).spawn(move || {
            let mut n = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let sample = match first.take() {
                    Some(s) => s,
                    None => match sink.pull_sample() {
                        Ok(s) => s,
                        Err(_) => {
                            no_picture.store(true, Ordering::Relaxed);
                            break;
                        }
                    },
                };
                let Some(buf) = sample.buffer() else { continue };
                let Ok(map) = buf.map_readable() else { continue };
                let key = !buf.flags().contains(gst::BufferFlags::DELTA_UNIT);
                // How long since it went into the encoder (its time is the pipeline's when it was pushed in), and
                // so this PC's clock then: the datagrams carry that, so the player can time the frame end to end.
                let now_us = clock::now_us();
                let went_in = entered.lock().unwrap().pop_front().filter(|t| *t <= now_us).unwrap_or(now_us);
                ENCODE.add(now_us - went_in);
                let t_send = Instant::now();
                n = n.wrapping_add(1);
                let ds = media::packetize(&map, KIND_VIDEO, if key { media::FLAG_KEY } else { 0 }, n, went_in, 20);
                sent.fetch_add(send_all(&sock, &peer, &ds) as u32, Ordering::Relaxed);
                SEND.add(t_send.elapsed().as_micros() as u64);
            }
        }).map_err(|e| e.to_string())?;
    }
    if let Some(a) = &audio {
        let (sink, sock, peer, stop) = (a.sink.clone(), asock.try_clone().map_err(|e| e.to_string())?, apeer.clone(), stop.clone());
        std::thread::Builder::new().name("audio-out".into()).spawn(move || {
            let mut n = 0u32;
            while !stop.load(Ordering::Relaxed) {
                let Ok(sample) = sink.pull_sample() else { break };
                let Some(buf) = sample.buffer() else { continue };
                let Ok(map) = buf.map_readable() else { continue };
                n = n.wrapping_add(1);
                let pts = buf.pts().map(|t| t.useconds()).unwrap_or(0);
                send_all(&sock, &peer, &media::packetize(&map, KIND_AUDIO, 0, n, pts, 0));
            }
        }).map_err(|e| e.to_string())?;
    }
    log(&format!("{name}: streaming"));

    // The control stream until the player leaves.
    // An older player says nothing until the game it asked for has started there (up to 65 seconds): the 15 seconds count
    // from its first word, or this PC ended the stream while the game was still starting.
    let _ = ctl.set_read_timeout(Some(Duration::from_secs(75)));
    let mut heard = false;
    let mut inp = input::Input::default();
    let mut said_input = false;
    let mut rate = hearth_stream::rate::Rate::new(kbps_max);
    let mut last_key = Instant::now() - Duration::from_secs(10);
    // Whether a game has the mouse here, for the player's Auto (each message is one small write, so they never mix).
    if let Ok(mut c) = ctl.try_clone() {
        pointer::watch(stop.clone(), move |m| {
            log(&format!("the mouse: {m:?}"));
            let _ = proto::write_msg(&mut c, &m);
        });
    }
    let end = loop {
        let m = match proto::read_msg(&mut reader) {
            Ok(Some(m)) => m,
            Ok(None) => continue,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break format!("{name} stopped answering"),
            Err(_) => break format!("{name} left"),
        };
        if !heard {
            heard = true;
            let _ = ctl.set_read_timeout(Some(Duration::from_secs(15)));
        }
        if no_picture.load(Ordering::Relaxed) {
            // Said, not a frozen picture (the player's Stats bring us here every second).
            let _ = proto::write_msg(&mut ctl, &Msg::Fail { step: 4, why: "The picture stopped on that PC (its screen turned off or changed). Try again".into() });
            break "the picture stopped".to_string();
        }
        match m {
            Msg::Bye => break format!("{name} ended it"),
            Msg::Keyframe => {
                // At most twice a second (a burst of losses asks many times).
                if last_key.elapsed() > Duration::from_millis(500) {
                    encode::force_key(&video.sink);
                    last_key = Instant::now();
                }
            }
            Msg::Ping { ms } => {
                let _ = proto::write_msg(&mut ctl, &Msg::Pong { ms, us: Some(clock::now_us()) });
            }
            Msg::Stats { frames: shown, lost, .. } => {
                // This PC's part of each frame over the last second, for the player's Stats › Latency.
                let (capture_us, _) = CAPTURE.take();
                let (encode_us, frames) = ENCODE.take();
                let (send_us, _) = SEND.take();
                let _ = proto::write_msg(&mut ctl, &Msg::Timing { capture_us, encode_us, send_us, frames });
                if let Some(kbps) = rate.second(shown, lost) {
                    log(&format!("{kbps} kbps ({lost} pictures lost, {shown} shown in the last second)"));
                    encode::set_kbps(&video.enc, kind, kbps, fps);
                    let _ = proto::write_msg(&mut ctl, &Msg::Bitrate { kbps });
                }
            }
            Msg::Key { code, down } => inp.key(code, down),
            Msg::Text { s } => inp.text(&s),
            Msg::Move { dx, dy } => inp.moved(dx, dy),
            Msg::At { x, y, w, h } => inp.at(x, y, w, h),
            Msg::Button { b, down } => inp.button(b, down),
            Msg::Scroll { v } => inp.scroll(v),
            Msg::Pad { buttons, lt, rt, lx, ly, rx, ry } => inp.pad(buttons, lt, rt, lx, ly, rx, ry),
            _ => {}
        }
        if !said_input {
            if let Some(p) = &inp.problem {
                said_input = true;
                let _ = proto::write_msg(&mut ctl, &Msg::Fail { step: 6, why: p.clone() });
            }
        }
    };
    log(&end);
    stop.store(true, Ordering::Relaxed);
    let _ = video.pipeline.set_state(gst::State::Null);
    if let Some(a) = audio {
        let _ = a.pipeline.set_state(gst::State::Null);
    }
    Ok(())
}

/// gamescope (Game Mode) is running on this PC.
fn gamescope_running() -> bool {
    ["gamescope", "gamescope-wl"].iter().any(|n| {
        std::process::Command::new("pgrep").args(["-x", n]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
    })
}

/// The stream's size: the screen's, made smaller to fit what the player asked for (never bigger, keeping its shape,
/// even numbers for the encoder).
pub fn fit(sw: u32, sh: u32, want_w: u32, want_h: u32) -> (u32, u32) {
    let (ww, wh) = (want_w.max(320), want_h.max(240));
    let s = (ww as f64 / sw.max(1) as f64).min(wh as f64 / sh.max(1) as f64).min(1.0);
    let even = |v: f64| ((v.round() as u32) & !1).max(2);
    (even(sw as f64 * s), even(sh as f64 * s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_frame_is_sent_in_bursts_hearth_link_can_take() {
        assert_eq!(pauses(1), 0);
        assert_eq!(pauses(BURST), 0, "one burst: no pause");
        assert_eq!(pauses(BURST + 1), 1);
        assert_eq!(pauses(250), 5);
        // A big keyframe (about 300 datagrams) waits well under a millisecond in all.
        assert!(pauses(300) as u64 * BURST_PAUSE_US <= 1000);
    }

    #[test]
    fn the_picture_fits_what_the_player_asked_for() {
        assert_eq!(fit(2560, 1440, 1920, 1080), (1920, 1080));
        assert_eq!(fit(1920, 1080, 3840, 2160), (1920, 1080));
        assert_eq!(fit(2560, 1600, 1280, 800), (1280, 800));
        assert_eq!(fit(3440, 1440, 1920, 1080), (1920, 804));
        assert_eq!(fit(1366, 768, 1280, 720), (1280, 720));
    }
}
