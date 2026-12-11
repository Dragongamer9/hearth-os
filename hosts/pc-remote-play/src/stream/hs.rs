//! Playing with Hearth Stream (docs/HEARTH-STREAM.md), Hearth's own streaming, in place of Moonlight: no PIN and no
//! pairing step (Hearth Link already knows this device), the picture and sound over Hearth Link's own connection.
//! The picture is decoded the same way Moonlight's was (GStreamer, the graphics card when it can).

use super::*;
use gstreamer as gst;
use gstreamer::prelude::*;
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
static ENDED: AtomicBool = AtomicBool::new(false);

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
    let (caps, parse) = if codec == "hevc" {
        ("video/x-h265,stream-format=byte-stream,alignment=au", "h265parse")
    } else {
        ("video/x-h264,stream-format=byte-stream,alignment=au", "h264parse")
    };
    let (ow, oh) = out;
    let scale = if gst::ElementFactory::find("vapostproc").is_some() { "vapostproc" } else { "videoconvertscale" };
    let desc = format!(
        "appsrc name=src is-live=true format=time do-timestamp=true caps=\"{caps}\" ! {parse} ! decodebin ! queue max-size-buffers=1 leaky=downstream ! {scale} ! videoconvert ! video/x-raw,format=RGBA,width={ow},height={oh},pixel-aspect-ratio=1/1 ! appsink name=pic sync=false max-buffers=1 drop=true"
    );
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
                    if let Ok(map) = buf.map_readable() {
                        let n = (w * h * 4) as usize;
                        if w > 0 && h > 0 && map.len() >= n {
                            DECODED.fetch_add(1, Ordering::Relaxed);
                            if !started.swap(true, Ordering::Relaxed) {
                                tx.send(Event::Step(pic.clone()));
                                tx.send(Event::Started);
                            }
                            put_frame(Frame { w: w as u32, h: h as u32, rgba: map[..n].to_vec() }, &tx);
                        }
                    }
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );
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
    ENDED.store(false, Ordering::Relaxed);
    let at: SocketAddr = r.host.parse().map_err(|_| (format!("Hearth Link gave an address that isn't one ({})", r.host), 1))?;
    let mut s = None;
    for _ in 0..30 {
        match TcpStream::connect_timeout(&at, Duration::from_secs(3)) {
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
            Err(e) => return Err((format!("{} didn't start the picture ({e})", ask.pc), 3)),
        }
    };
    if let What::Game(g) = &ask.what {
        tx.send(Event::Step(Step::Starting(50)));
        crate::link::launch(&ask.id, g).map_err(|e| (format!("{} couldn't start {}: {e}", ask.pc, ask.game), 3))?;
    }
    tx.send(Event::Step(Step::Starting(70)));
    *CTL.lock().unwrap() = Some(s.try_clone().map_err(|e| (e.to_string(), 3))?);
    DECODED.store(0, Ordering::Relaxed);
    BYTES.store(0, Ordering::Relaxed);
    LOST.store(0, Ordering::Relaxed);
    RTT.store(0, Ordering::Relaxed);
    let codec_word: &'static str = if codec == "hevc" { "HEVC" } else { "H.264" };
    let started = Arc::new(AtomicBool::new(false));
    let (vpipe, vsrc) = video_pipeline(&codec, ask.out, tx, Step::Picture { w, h, fps, codec: codec_word }, started.clone()).map_err(|e| (e, 4))?;
    let audio = audio_pipeline(ask.want.channels as u32).ok();
    let ip = at.ip();
    let vsock = UdpSocket::bind("127.0.0.1:0").map_err(|e| (e.to_string(), 4))?;
    let asock = UdpSocket::bind("127.0.0.1:0").map_err(|e| (e.to_string(), 4))?;
    let vto = SocketAddr::new(ip, at.port() + hearth_stream::VIDEO_OFF);
    let ato = SocketAddr::new(ip, at.port() + hearth_stream::AUDIO_OFF);
    let stop = Arc::new(AtomicBool::new(false));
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
        let tx = tx.clone();
        std::thread::Builder::new().name("hs-control".into()).spawn(move || {
            let _ = reader.get_ref().set_read_timeout(None);
            loop {
                match proto::read_msg(&mut reader) {
                    Ok(Some(Msg::Pong { ms: t })) => {
                        let now = now_ms();
                        RTT.store(now.saturating_sub(t) as u32, Ordering::Relaxed);
                    }
                    Ok(Some(Msg::Fail { step, why })) => {
                        crate::log(&format!("Hearth Stream: {why} (step {step})"));
                        // The controls not working isn't the end of the picture: said, and it plays on.
                        if step < 6 {
                            tx.send(Event::Failed { why, step: step.min(5) });
                            break;
                        }
                    }
                    Ok(Some(Msg::Bitrate { kbps })) => crate::log(&format!("Hearth Stream: the PC moved to {kbps} kbps")),
                    Ok(Some(Msg::Bye)) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            ENDED.store(true, Ordering::Relaxed);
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
    while !ctl.stop.load(Ordering::Relaxed) && !ENDED.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_secs(1));
        let (d, b, l) = (DECODED.load(Ordering::Relaxed), BYTES.load(Ordering::Relaxed), LOST.load(Ordering::Relaxed));
        let kbps = (b.saturating_sub(last_b) * 8 / 1000) as u32;
        if !say(&Msg::Stats { frames: d.saturating_sub(last_d), lost: l.saturating_sub(last_l), kbps }) || !say(&Msg::Ping { ms: now_ms() }) {
            break;
        }
        // No picture after 20 seconds: said plainly, not a spinner forever.
        if !started.load(Ordering::Relaxed) {
            waited += 1;
            if waited >= 20 {
                end();
                stop.store(true, Ordering::Relaxed);
                let _ = vpipe.set_state(gst::State::Null);
                return Err((format!("No picture came from {} in 20 seconds. Check it's in Desktop Mode, then Try again", ask.pc), 4));
            }
        }
        let rtt = RTT.load(Ordering::Relaxed);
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
        }));
        last_d = d;
        last_b = b;
        last_l = l;
    }
    let ended_there = ENDED.load(Ordering::Relaxed) && !ctl.stop.load(Ordering::Relaxed);
    end();
    stop.store(true, Ordering::Relaxed);
    let _ = vpipe.set_state(gst::State::Null);
    if let Some((p, _)) = audio {
        let _ = p.set_state(gst::State::Null);
    }
    if ended_there {
        return Err((format!("{} ended the stream", ask.pc), 4));
    }
    Ok(())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_go_as_linux_keys() {
        assert_eq!(hearth_stream::keys::vk_to_linux(0x41), Some(30));
    }
}
