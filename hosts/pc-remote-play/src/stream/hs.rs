//! Playing with Hearth Stream (docs/HEARTH-STREAM.md), Hearth's own streaming, in place of Moonlight: no PIN and no
//! pairing step (Hearth Link already knows this device), the picture and sound over Hearth Link's own connection.
//! The picture is decoded the same way Moonlight's was (GStreamer, the graphics card when it can).

use super::*;
use gstreamer as gst;
use gstreamer::prelude::*;
use hearth_stream::clock::{self, Offset, Stage};
use hearth_stream::media::{self, Assembler};
use hearth_stream::proto::{self, Msg};
use std::io::BufReader;
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::mpsc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The control stream while a Hearth Stream session plays (keys, the mouse and text go on it).
static CTL: Mutex<Option<TcpStream>> = Mutex::new(None);
static DECODED: AtomicU32 = AtomicU32::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU32 = AtomicU32::new(0);
static GPU: AtomicBool = AtomicBool::new(false);
static RTT: AtomicU32 = AtomicU32::new(0);
/// Latency, stage by stage (Stats): the PC's own part from its Timing message (microseconds), the network (from the
/// frame going into the PC's encoder to its last datagram here, on the PC's clock lined up with this one's), decoding.
static HOST_CAPTURE: AtomicU32 = AtomicU32::new(0);
static HOST_ENCODE: AtomicU32 = AtomicU32::new(0);
static HOST_SEND: AtomicU32 = AtomicU32::new(0);
static ARRIVE: Stage = Stage::new();
static DECODE: Stage = Stage::new();
static OFFSET: Mutex<Offset> = Mutex::new(Offset::new());
/// The last Ping, to the microsecond (Ping carries milliseconds).
static PING_US: AtomicU64 = AtomicU64::new(0);

/// How a stream ended when nobody here pressed End. The first one counts: the PC's own reason was replaced by "ended the
/// stream" before, and a connection that broke was called the PC ending it.
#[derive(Debug, Clone, PartialEq)]
enum Over {
    /// The PC ended it (Bye).
    Bye,
    /// The connection closed with no word from the PC.
    Lost,
    /// The PC (or Hearth Link) said why, and at which step.
    Why(String, u8),
}

impl Over {
    fn words(self, pc: &str) -> (String, u8) {
        match self {
            Over::Bye => (format!("{pc} ended the stream"), 4),
            Over::Lost => (format!("The connection to {pc} closed (it was lost, or {pc} stopped it). Try again"), 4),
            Over::Why(why, step) => (why, step),
        }
    }
}

type Ended = Arc<Mutex<Option<Over>>>;

fn over(e: &Ended, how: Over) {
    e.lock().unwrap().get_or_insert(how);
}

/// Stops this stream's own threads however `run` ends.
struct StopAtEnd(Arc<AtomicBool>);
impl Drop for StopAtEnd {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// A socket that holds a big picture's burst of datagrams (Linux caps it at its own limit).
fn roomy(sock: &UdpSocket) {
    use std::os::fd::AsRawFd;
    let big: libc::c_int = 4 << 20;
    unsafe {
        libc::setsockopt(sock.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVBUF, &big as *const libc::c_int as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t);
    }
}

/// Sets a decoder's setting when it has it (names differ between GStreamer versions).
fn set_if(el: &gst::Element, name: &str, v: &str) -> bool {
    let Some(p) = el.find_property(name) else { return false };
    let Ok(val) = gst::glib::Value::deserialize(v, p.value_type()) else { return false };
    el.set_property_from_value(name, &val);
    true
}

/// The latency of the last second, stage by stage (milliseconds), from what was measured: a stage nobody measured
/// is None, never a guess. `rtt_ms`: the round trip, for the network when the PC can't tell its clock (an older one).
pub fn latency(host: (u32, u32, u32), arrive_us: Option<u32>, decode_us: Option<u32>, show_ms: Option<f32>, rtt_ms: Option<u32>) -> Lat {
    let ms = |us: u32| us as f32 / 1000.0;
    let known = |us: u32| (us > 0).then(|| ms(us));
    let (cap, enc, snd) = host;
    // From going into the encoder to arriving here, less encoding and sending: the network's part.
    let network = match arrive_us {
        Some(a) => Some((ms(a) - ms(enc) - ms(snd)).max(0.0)),
        None => rtt_ms.map(|r| r as f32 / 2.0),
    };
    Lat { capture: known(cap), encode: known(enc), send: known(snd), network, decode: decode_us.map(ms), show: show_ms }
}

pub fn playing() -> bool {
    CTL.lock().unwrap().is_some()
}

fn say(m: &Msg) -> bool {
    let mut g = CTL.lock().unwrap();
    match g.as_mut() {
        Some(s) => proto::write_msg(s, m).is_ok(),
        None => false,
    }
}

/// Keys, the mouse and text for the PC (Windows key codes become Linux ones there).
pub fn send(s: Send) {
    let m = match s {
        Send::Key { vk, down, .. } => match hearth_stream::keys::vk_to_linux(vk) {
            Some(code) => Msg::Key { code, down },
            None => return,
        },
        Send::MouseMove { dx, dy } => Msg::Move { dx: dx as i32, dy: dy as i32 },
        Send::MouseAt { x, y, w, h } => Msg::At { x: x as i32, y: y as i32, w: w as i32, h: h as i32 },
        Send::Button { b, down } => Msg::Button { b, down },
        Send::Scroll(n) => Msg::Scroll { v: n as i32 },
        Send::Text(t) => Msg::Text { s: t },
    };
    say(&m);
}

pub fn end() {
    say(&Msg::Bye);
    if let Some(s) = CTL.lock().unwrap().take() {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
}

/// What this device can decode, best first, in Hearth Stream's words.
pub fn decodable(want: &[&str]) -> (Vec<String>, bool) {
    let has = |n: &str| gst::ElementFactory::find(n).is_some();
    let mut out = Vec::new();
    let mut gpu = false;
    let can = |c: &str| match c {
        "hevc" => (has("vah265dec") || has("avdec_h265"), has("vah265dec")),
        "h264" => (has("vah264dec") || has("avdec_h264") || has("openh264dec"), has("vah264dec")),
        _ => (false, false),
    };
    let order: Vec<&str> = want.iter().copied().chain(["hevc", "h264"]).collect();
    for c in order {
        let (ok, g) = can(c);
        if ok && !out.iter().any(|x: &String| x == c) {
            out.push(c.to_string());
            gpu |= g;
        }
    }
    (out, gpu)
}

fn video_pipeline(codec: &str, out: (u32, u32), tx: &Tx, pic: Step, started: Arc<AtomicBool>) -> Result<(gst::Pipeline, gstreamer_app::AppSrc), String> {
    let (ow, oh) = out;
    // The player's pipeline (hearth_stream::player: no jitter buffer, no backlog, nothing waits for a clock), the same
    // one CI's latency benchmark times.
    let desc = hearth_stream::player::video_desc(codec, ow, oh, gst::ElementFactory::find("vapostproc").is_some());
    let el = gst::parse::launch(&desc).map_err(|e| format!("The player couldn't start ({e})"))?;
    let pipeline = el.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
    let src = pipeline.by_name("src").and_then(|e| e.downcast::<gstreamer_app::AppSrc>().ok()).ok_or("no source")?;
    let sink = pipeline.by_name("pic").and_then(|e| e.downcast::<gstreamer_app::AppSink>().ok()).ok_or("no sink")?;
    let tx = tx.clone();
    sink.set_callbacks(
        gstreamer_app::AppSinkCallbacks::builder()
            .new_sample(move |s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                let (w, h) = sample.caps().and_then(|c| c.structure(0).map(|st| (st.get::<i32>("width").unwrap_or(0), st.get::<i32>("height").unwrap_or(0)))).unwrap_or((0, 0));
                if let Some(buf) = sample.buffer() {
                    // Decoding: from going into the decoder (its time then) to now.
                    if let (Some(now), Some(pts)) = (s.current_running_time(), buf.pts()) {
                        if now >= pts {
                            DECODE.add((now - pts).useconds());
                        }
                    }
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
    if let Some(b) = pipeline.by_name("dec").and_then(|e| e.downcast::<gst::Bin>().ok()) {
        b.connect_element_added(|_, e| {
            if let Some(f) = e.factory() {
                let n = f.name().to_string();
                // The decoder decodebin picked, set for the lowest delay (a CPU decoder: one frame at a time).
                for (k, v) in hearth_stream::player::decoder_props(&n) {
                    set_if(e, k, v);
                }
                if hearth_stream::player::is_decoder(&n) {
                    GPU.store(n.starts_with("va") || n.starts_with("nv"), Ordering::Relaxed);
                    crate::log(&format!("Hearth Stream: decoding with {n}"));
                }
            }
        });
    }
    pipeline.set_state(gst::State::Playing).map_err(|e| format!("The player couldn't start ({e})"))?;
    Ok((pipeline, src))
}

fn audio_pipeline(channels: u32) -> Result<(gst::Pipeline, gstreamer_app::AppSrc), String> {
    let el = gst::parse::launch("appsrc name=src is-live=true format=time do-timestamp=true ! opusparse ! opusdec ! audioconvert ! audioresample ! autoaudiosink sync=false")
        .map_err(|e| e.to_string())?;
    let pipeline = el.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
    let src = pipeline.by_name("src").and_then(|e| e.downcast::<gstreamer_app::AppSrc>().ok()).ok_or("no source")?;
    let ch = if channels >= 6 { 6 } else { 2 };
    let caps = gst::Caps::builder("audio/x-opus").field("rate", 48000i32).field("channels", ch).field("channel-mapping-family", if ch > 2 { 1i32 } else { 0i32 }).build();
    src.set_caps(Some(&caps));
    pipeline.set_state(gst::State::Playing).map_err(|e| e.to_string())?;
    Ok((pipeline, src))
}

/// One Hearth Stream session, from Hearth Link's connection to the end.
pub fn run(ask: &Ask, tx: &Tx, ctl: &Arc<Control>, r: &crate::link::Remote) -> Result<(), (String, u8)> {
    gst::init().map_err(|e| (format!("The player couldn't start ({e})"), 4))?;
    let ended: Ended = Arc::default();
    let at: SocketAddr = r.host.parse().map_err(|_| (format!("Hearth Link gave an address that isn't one ({})", r.host), 1))?;
    let mut s = None;
    // (Hearth Link's own port on this device: it answers at once or not at all.)
    for _ in 0..30 {
        if ctl.stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match TcpStream::connect_timeout(&at, Duration::from_millis(500)) {
            Ok(c) => {
                s = Some(c);
                break;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(300)),
        }
    }
    let mut s = s.ok_or_else(|| (format!("{} didn't start its Hearth Stream", ask.pc), 3))?;
    let _ = s.set_nodelay(true);
    let (codecs, gpu) = decodable(&ask.want.codecs);
    if codecs.is_empty() {
        return Err(("This device can't decode a picture (no H.264 or HEVC decoder)".into(), 4));
    }
    GPU.store(gpu, Ordering::Relaxed);
    proto::write_msg(&mut s, &Msg::Hello {
        v: proto::VERSION,
        name: ask.me.clone(),
        width: ask.want.width,
        height: ask.want.height,
        fps: ask.want.fps,
        kbps: ask.want.kbps,
        codecs: codecs.clone(),
        channels: ask.want.channels as u32,
    })
    .map_err(|e| (format!("{} stopped answering ({e})", ask.pc), 3))?;
    tx.send(Event::Step(Step::Paired { now: false }));
    tx.send(Event::Step(Step::Starting(30)));
    // From here End (and a new quality) closes it at once; it waited up to 40 seconds for the PC before.
    *CTL.lock().unwrap() = Some(s.try_clone().map_err(|e| (e.to_string(), 3))?);
    if ctl.stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let _ = s.set_read_timeout(Some(Duration::from_secs(40)));
    let mut reader = BufReader::new(s.try_clone().map_err(|e| (e.to_string(), 3))?);
    let (codec, w, h, fps) = loop {
        match proto::read_msg(&mut reader) {
            Ok(Some(Msg::Ready { codec, width, height, fps, screen, encoder, .. })) => {
                crate::log(&format!("Hearth Stream from {}: {codec} {width}x{height} at {fps} ({screen}, {encoder})", ask.pc));
                break (codec, width, height, fps);
            }
            Ok(Some(Msg::Fail { step, why })) => return Err((why, step.min(5))),
            Ok(_) => continue,
            Err(_) if ctl.stop.load(Ordering::Relaxed) => return Ok(()),
            Err(e) => return Err((format!("{} didn't start the picture ({e})", ask.pc), 3)),
        }
    };
    if let What::Game(g) = &ask.what {
        tx.send(Event::Step(Step::Starting(50)));
        // While the picture starts, not before it: a game that takes a while to answer (up to 65 seconds) kept this side
        // quiet, and the PC gives up on a player it hasn't heard from in 15 ("ended the stream" at step 4).
        let (id, g, pc, game, ended) = (ask.id.clone(), g.clone(), ask.pc.clone(), ask.game.clone(), ended.clone());
        let _ = std::thread::Builder::new().name("hs-launch".into()).spawn(move || {
            if let Err(e) = crate::link::launch(&id, &g) {
                over(&ended, Over::Why(format!("{pc} couldn't start {game}: {e}"), 3));
            }
        });
    }
    tx.send(Event::Step(Step::Starting(70)));
    DECODED.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    LOST.store(0, Ordering::Relaxed);
    RTT.store(0, Ordering::Relaxed);
    for a in [&HOST_CAPTURE, &HOST_ENCODE, &HOST_SEND] {
        a.store(0, Ordering::Relaxed);
    }
    let _ = (ARRIVE.take(), DECODE.take(), super::take_shown());
    *OFFSET.lock().unwrap() = Offset::default();
    let codec_word: &'static str = if codec == "hevc" { "HEVC" } else { "H.264" };
    let started = Arc::new(AtomicBool::new(false));
    let (vpipe, vsrc) = video_pipeline(&codec, ask.out, tx, Step::Picture { w, h, fps, codec: codec_word }, started.clone()).map_err(|e| (e, 4))?;
    let audio = audio_pipeline(ask.want.channels as u32).ok();
    let ip = at.ip();
    let vsock = UdpSocket::bind("127.0.0.1:0").map_err(|e| (e.to_string(), 4))?;
    roomy(&vsock);
    let asock = UdpSocket::bind("127.0.0.1:0").map_err(|e| (e.to_string(), 4))?;
    let vto = SocketAddr::new(ip, at.port() + hearth_stream::VIDEO_OFF);
    let ato = SocketAddr::new(ip, at.port() + hearth_stream::AUDIO_OFF);
    let stop = Arc::new(AtomicBool::new(false));
    let _stop = StopAtEnd(stop.clone());
    // The way back for the picture and the sound, kept open.
    {
        let (v, a, stop) = (vsock.try_clone().map_err(|e| (e.to_string(), 4))?, asock.try_clone().map_err(|e| (e.to_string(), 4))?, stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let _ = v.send_to(&media::hello(), vto);
                let _ = a.send_to(&media::hello(), ato);
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }
    // The picture in.
    {
        let (sock, stop, src) = (vsock.try_clone().map_err(|e| (e.to_string(), 4))?, stop.clone(), vsrc.clone());
        std::thread::Builder::new().name("hs-video".into()).spawn(move || {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
            let mut asm = Assembler::default();
            let mut buf = vec![0u8; 4096];
            let mut lost_seen = 0u32;
            let mut need_key = true;
            let mut asked = Instant::now() - Duration::from_secs(5);
            while !stop.load(Ordering::Relaxed) {
                let Ok(n) = sock.recv(&mut buf) else { continue };
                BYTES.fetch_add(n as u64, Ordering::Relaxed);
                let Some(f) = asm.push(&buf[..n]) else { continue };
                // The network: from the frame going into the PC's encoder (its clock, lined up with this one's) to here.
                if let Some(t) = OFFSET.lock().unwrap().to_local(f.pts_us) {
                    ARRIVE.add(clock::now_us().saturating_sub(t));
                }
                if asm.lost > lost_seen {
                    LOST.fetch_add(asm.lost - lost_seen, Ordering::Relaxed);
                    lost_seen = asm.lost;
                    need_key = true;
                }
                // After a lost picture, wait for a whole one (and ask for it, at most every half second).
                if need_key && !f.key {
                    if asked.elapsed() > Duration::from_millis(500) {
                        say(&Msg::Keyframe);
                        asked = Instant::now();
                    }
                    continue;
                }
                need_key = false;
                if src.push_buffer(gst::Buffer::from_mut_slice(f.data)).is_err() {
                    break;
                }
            }
        }).map_err(|e| (e.to_string(), 4))?;
    }
    // The sound in.
    if let Some((_, asrc)) = &audio {
        let (sock, stop, src) = (asock.try_clone().map_err(|e| (e.to_string(), 5))?, stop.clone(), asrc.clone());
        std::thread::Builder::new().name("hs-audio".into()).spawn(move || {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
            let mut asm = Assembler::default();
            let mut buf = vec![0u8; 4096];
            while !stop.load(Ordering::Relaxed) {
                let Ok(n) = sock.recv(&mut buf) else { continue };
                if let Some(f) = asm.push(&buf[..n]) {
                    let _ = src.push_buffer(gst::Buffer::from_mut_slice(f.data));
                }
            }
        }).map_err(|e| (e.to_string(), 5))?;
    }
    // What the PC says while playing.
    {
        let ended = ended.clone();
        let ptx = tx.clone();
        std::thread::Builder::new().name("hs-control".into()).spawn(move || {
            let _ = reader.get_ref().set_read_timeout(None);
            loop {
                match proto::read_msg(&mut reader) {
                    Ok(Some(Msg::Pong { ms: t, us })) => {
                        let now_us = clock::now_us();
                        RTT.store((now_us / 1000).saturating_sub(t) as u32, Ordering::Relaxed);
                        // The PC's clock, lined up with this one's (only from the Ping it answers).
                        let sent = PING_US.load(Ordering::Relaxed);
                        if let (Some(host), true) = (us, sent / 1000 == t) {
                            OFFSET.lock().unwrap().add(sent, now_us, host);
                        }
                    }
                    Ok(Some(Msg::Timing { capture_us, encode_us, send_us, .. })) => {
                        HOST_CAPTURE.store(capture_us, Ordering::Relaxed);
                        HOST_ENCODE.store(encode_us, Ordering::Relaxed);
                        HOST_SEND.store(send_us, Ordering::Relaxed);
                    }
                    Ok(Some(Msg::Fail { step, why })) => {
                        crate::log(&format!("Hearth Stream: {why} (step {step})"));
                        // The controls not working isn't the end of the picture: said, and it plays on.
                        if step < 6 {
                            over(&ended, Over::Why(why, step.min(5)));
                            break;
                        }
                    }
                    Ok(Some(Msg::Pointer { game })) => ptx.send(Event::Pointer(game)),
                    Ok(Some(Msg::Bitrate { kbps })) => crate::log(&format!("Hearth Stream: the PC moved to {kbps} kbps")),
                    Ok(Some(Msg::Bye)) => {
                        over(&ended, Over::Bye);
                        break;
                    }
                    Err(e) => {
                        crate::log(&format!("Hearth Stream: the connection closed ({e})"));
                        over(&ended, Over::Lost);
                        break;
                    }
                    Ok(_) => {}
                }
            }
        }).map_err(|e| (e.to_string(), 4))?;
    }
    // The controller, straight to the PC; Guide held opens the quick menu instead.
    if ask.controller {
        let (nav_tx, nav_rx) = mpsc::channel::<crate::spad::Nav>();
        let (_rum_tx, rum_rx) = mpsc::channel::<(f32, f32, u16)>();
        crate::spad::run(ask.prefer_builtin, ctl.flags.clone(), |p| {
            let (b, lt, rt, lx, ly, rx, ry) = crate::input::moonlight(&p);
            say(&Msg::Pad { buttons: b, lt, rt, lx, ly, rx, ry });
        }, nav_tx, rum_rx);
        let tx2 = tx.clone();
        let _ = std::thread::Builder::new().name("hs-nav".into()).spawn(move || {
            while let Ok(n) = nav_rx.recv() {
                tx2.send(Event::Nav(n));
            }
        });
    }
    // Once a second: what arrived, to the PC (it sets the bitrate from it) and to the window.
    let (mut last_d, mut last_b, mut last_l) = (0u32, 0u64, 0u32);
    let mut waited = 0u32;
    let going = || !ctl.stop.load(Ordering::Relaxed) && ended.lock().unwrap().is_none();
    while going() {
        // A second, but over at once when it ends (the next stream may be waiting for this one).
        let next = Instant::now() + Duration::from_secs(1);
        while going() && Instant::now() < next {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !going() {
            break;
        }
        let (d, b, l) = (DECODED.load(Ordering::Relaxed), BYTES.load(Ordering::Relaxed), LOST.load(Ordering::Relaxed));
        let kbps = (b.saturating_sub(last_b) * 8 / 1000) as u32;
        let ping_us = clock::now_us();
        PING_US.store(ping_us, Ordering::Relaxed);
        if !say(&Msg::Stats { frames: d.saturating_sub(last_d), lost: l.saturating_sub(last_l), kbps }) || !say(&Msg::Ping { ms: ping_us / 1000 }) {
            // (Said by the control thread when it knows why.)
            std::thread::sleep(Duration::from_millis(200));
            over(&ended, Over::Lost);
            break;
        }
        // No picture after 20 seconds: said plainly, not a spinner forever.
        if !started.load(Ordering::Relaxed) {
            waited += 1;
            if waited >= 20 {
                let _ = vpipe.set_state(gst::State::Null);
                return Err((format!("No picture came from {} in 20 seconds. Check it's in Desktop Mode, then Try again", ask.pc), 4));
            }
        }
        let rtt = RTT.load(Ordering::Relaxed);
        let host = (HOST_CAPTURE.load(Ordering::Relaxed), HOST_ENCODE.load(Ordering::Relaxed), HOST_SEND.load(Ordering::Relaxed));
        let arrive = ARRIVE.take();
        let dec = DECODE.take();
        let lat = latency(host, (arrive.1 > 0).then_some(arrive.0), (dec.1 > 0).then_some(dec.0), super::take_shown(), (rtt > 0).then_some(rtt));
        super::note_latency(&lat);
        tx.send(Event::Stats(Stats {
            rtt_ms: (rtt > 0).then_some(rtt),
            w,
            h,
            fps: d.saturating_sub(last_d),
            kbps,
            dropped: l,
            gpu: GPU.load(Ordering::Relaxed),
            codec: codec_word,
            lan: ask.lan,
            relay: r.relay,
            poor: l.saturating_sub(last_l) > 2,
            lat,
        }));
        last_d = d;
        last_b = b;
        last_l = l;
    }
    let how = if ctl.stop.load(Ordering::Relaxed) { None } else { ended.lock().unwrap().clone() };
    stop.store(true, Ordering::Relaxed);
    let _ = vpipe.set_state(gst::State::Null);
    if let Some((p, _)) = audio {
        let _ = p.set_state(gst::State::Null);
    }
    if let Some(how) = how {
        return Err(how.words(&ask.pc));
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::super::Lat;

    #[test]
    fn latency_is_what_was_measured() {
        // A PC that tells its clock and its own timing: every stage.
        let l = super::latency((2100, 3300, 200), Some(9500), Some(1800), Some(4.0), Some(6));
        assert_eq!((l.capture, l.encode, l.send, l.decode, l.show), (Some(2.1), Some(3.3), Some(0.2), Some(1.8), Some(4.0)));
        assert!((l.network.unwrap() - 6.0).abs() < 0.01, "9.5 from the encoder to here, less 3.3 encoding and 0.2 sending: {:?}", l.network);
        // An older PC (no clock, no Timing): the network is half the round trip, the PC's part unknown.
        let o = super::latency((0, 0, 0), None, Some(2000), None, Some(10));
        assert_eq!(o, Lat { network: Some(5.0), decode: Some(2.0), ..Lat::default() });
        assert_eq!(super::latency((0, 0, 0), None, None, None, None), Lat::default());
    }

    #[test]
    fn the_first_reason_is_the_one_shown() {
        use super::{over, Ended, Over};
        let e: Ended = Default::default();
        over(&e, Over::Why("No screen to show".into(), 4));
        over(&e, Over::Lost);
        let how = e.lock().unwrap().clone().unwrap();
        assert_eq!(how.words("chris-hearth"), ("No screen to show".to_string(), 4));
        assert!(Over::Lost.words("chris-hearth").0.starts_with("The connection to chris-hearth closed"));
        assert_eq!(Over::Bye.words("chris-hearth").0, "chris-hearth ended the stream");
    }

    #[test]
    fn keys_go_as_linux_keys() {
        assert_eq!(hearth_stream::keys::vk_to_linux(0x41), Some(30));
    }
}
