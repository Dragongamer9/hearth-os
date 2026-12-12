//! hearth-stream-bench: CI's latency benchmark (hearth-stream.yml, the e2e job; the owner, Dec 12, 2026: "ours needs
//! to be on par or be better than" Moonlight and Sunshine). A player against the real hearth-stream-host on a headless
//! desktop: the same picture pipeline PC Remote Play decodes with (hearth_stream::player), timing every frame:
//!
//! - the PC's part, from the host's own Timing message: reading the screen, encoding, cutting up and sending;
//! - the network: from the frame going into the encoder (the host's clock, in every datagram) to its last datagram
//!   arriving here, less encoding and sending (here the same PC's loopback: CI has no real network);
//! - decoding (and scaling to RGBA, as PC Remote Play does): from the frame going into the decoder to its picture;
//! - end to end: from the frame going into the encoder to its picture here, plus reading the screen;
//! - pacing: how evenly the pictures come out (the spread of the gaps between them), and the frames lost or late.
//!
//! `hearth-stream-bench PORT SECONDS [--loss PERCENT] [--label NAME] [--json FILE]`: prints ::notice annotations and
//! writes the numbers as JSON. `--loss` drops that share of datagrams on purpose (a weak Wi-Fi), to see the parity
//! and the whole-picture requests at work.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use hearth_stream::clock;
use hearth_stream::media::{self, Assembler};
use hearth_stream::proto::{self, Msg};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::BufReader;
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn set_if(el: &gst::Element, name: &str, v: &str) -> bool {
    let Some(p) = el.find_property(name) else { return false };
    let Ok(val) = gst::glib::Value::deserialize(v, p.value_type()) else { return false };
    el.set_property_from_value(name, &val);
    true
}

fn say(c: &Mutex<TcpStream>, m: &Msg) {
    let _ = proto::write_msg(&mut *c.lock().unwrap(), m);
}

#[derive(Default)]
struct Seen {
    /// Pipeline time (ns) a frame went into the decoder → the host's clock when it went into the encoder.
    pushed: BTreeMap<u64, u64>,
    decode_us: Vec<f64>,
    e2e_us: Vec<f64>,
    decoded_at: Vec<f64>,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() { 0.0 } else { v.iter().sum::<f64>() / v.len() as f64 }
}

fn pct(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    s[((s.len() - 1) as f64 * p).round() as usize]
}

fn spread(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = mean(v);
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

fn ms(us: f64) -> f64 {
    (us / 100.0).round() / 10.0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(hearth_stream::BASE);
    let secs: u64 = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(10);
    let loss: f64 = arg(&args, "--loss").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let label = arg(&args, "--label").unwrap_or_else(|| "now".into());
    match run(port, secs, loss, &label) {
        Ok(v) => {
            if let Some(f) = arg(&args, "--json") {
                let _ = std::fs::write(f, v.to_string());
            }
        }
        Err(e) => {
            println!("::error title=bench {label}::{e}");
            std::process::exit(1);
        }
    }
}

fn run(port: u16, secs: u64, loss: f64, label: &str) -> Result<serde_json::Value, String> {
    gst::init().map_err(|e| e.to_string())?;
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    let mut ctl = None;
    for _ in 0..100 {
        match TcpStream::connect_timeout(&at, Duration::from_secs(2)) {
            Ok(s) => {
                ctl = Some(s);
                break;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    let mut ctl = ctl.ok_or("the host never listened")?;
    let _ = ctl.set_nodelay(true);
    proto::write_msg(&mut ctl, &Msg::Hello {
        v: proto::VERSION,
        name: "ci-bench".into(),
        width: 1920,
        height: 1080,
        fps: 60,
        kbps: 20_000,
        codecs: vec!["hevc".into(), "h264".into()],
        channels: 2,
    })
    .map_err(|e| e.to_string())?;
    let _ = ctl.set_read_timeout(Some(Duration::from_secs(30)));
    let mut reader = BufReader::new(ctl.try_clone().map_err(|e| e.to_string())?);
    let (codec, w, h, fps, encoder) = loop {
        match proto::read_msg(&mut reader) {
            Ok(Some(Msg::Ready { codec, width, height, fps, encoder, .. })) => break (codec, width, height, fps, encoder),
            Ok(Some(Msg::Fail { why, .. })) => return Err(why),
            Ok(_) => continue,
            Err(e) => return Err(format!("no Ready from the host ({e})")),
        }
    };
    let ctl = Arc::new(Mutex::new(ctl));

    // The player's own pipeline.
    let va = gst::ElementFactory::find("vapostproc").is_some();
    let desc = hearth_stream::player::video_desc(&codec, w, h, va);
    let pipeline = gst::parse::launch(&desc).map_err(|e| e.to_string())?.downcast::<gst::Pipeline>().map_err(|_| "not a pipeline".to_string())?;
    let src = pipeline.by_name("src").and_then(|e| e.downcast::<gst_app::AppSrc>().ok()).ok_or("no source")?;
    let sink = pipeline.by_name("pic").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or("no sink")?;
    let decoder = Arc::new(Mutex::new(String::new()));
    if let Some(bin) = pipeline.by_name("dec").and_then(|e| e.downcast::<gst::Bin>().ok()) {
        let d = decoder.clone();
        bin.connect_element_added(move |_, e| {
            if let Some(f) = e.factory() {
                let n = f.name().to_string();
                for (k, v) in hearth_stream::player::decoder_props(&n) {
                    set_if(e, k, v);
                }
                if hearth_stream::player::is_decoder(&n) {
                    *d.lock().unwrap() = n;
                }
            }
        });
    }
    let seen = Arc::new(Mutex::new(Seen::default()));
    {
        let seen = seen.clone();
        sink.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |s| {
                    let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    let now_run = s.current_running_time();
                    let wall = clock::now_us();
                    let mut g = seen.lock().unwrap();
                    if let Some(pts) = sample.buffer().and_then(|b| b.pts()) {
                        let p = pts.nseconds();
                        let hit = g.pushed.range(..=p).next_back().map(|(k, v)| (*k, *v));
                        if let Some((k, host_in)) = hit {
                            if let Some(nr) = now_run {
                                g.decode_us.push(nr.nseconds().saturating_sub(k) as f64 / 1000.0);
                            }
                            g.e2e_us.push(wall.saturating_sub(host_in) as f64);
                            g.pushed = g.pushed.split_off(&(k + 1));
                        }
                    }
                    g.decoded_at.push(wall as f64);
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
    }
    pipeline.set_state(gst::State::Playing).map_err(|e| e.to_string())?;

    let vsock = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let big: libc::c_int = 4 << 20;
    unsafe {
        libc::setsockopt(vsock.as_raw_fd(), libc::SOL_SOCKET, libc::SO_RCVBUF, &big as *const _ as *const libc::c_void, std::mem::size_of::<libc::c_int>() as libc::socklen_t);
    }
    let _ = vsock.set_read_timeout(Some(Duration::from_millis(50)));
    let vto = SocketAddr::from(([127, 0, 0, 1], port + hearth_stream::VIDEO_OFF));
    // What the host says: its Timing once a second.
    let timing: Arc<Mutex<Vec<(u32, u32, u32)>>> = Arc::new(Mutex::new(Vec::new()));
    {
        let timing = timing.clone();
        std::thread::spawn(move || {
            let _ = reader.get_ref().set_read_timeout(None);
            loop {
                match proto::read_msg(&mut reader) {
                    Ok(Some(Msg::Timing { capture_us, encode_us, send_us, frames })) if frames > 0 => timing.lock().unwrap().push((capture_us, encode_us, send_us)),
                    Ok(Some(Msg::Bye)) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        });
    }

    let mut asm = Assembler::default();
    let mut buf = vec![0u8; 4096];
    let (mut need_key, mut asked) = (true, Instant::now() - Duration::from_secs(5));
    let (mut lost_seen, mut lost_told) = (0u32, 0u32);
    let (mut datagrams, mut dropped, mut pushed_n, mut keys) = (0u64, 0u64, 0u64, 0u32);
    let mut net_us: Vec<f64> = Vec::new();
    let mut rng: u64 = 0x2545_F491_4F6C_DD1D;
    let start = Instant::now();
    let (mut last_hello, mut last_stats) = (start - Duration::from_secs(1), start);
    let mut first_at: Option<Instant> = None;
    while start.elapsed() < Duration::from_secs(secs) {
        if last_hello.elapsed() >= Duration::from_millis(500) {
            let _ = vsock.send_to(&media::hello(), vto);
            last_hello = Instant::now();
        }
        if last_stats.elapsed() >= Duration::from_secs(1) {
            say(&ctl, &Msg::Stats { frames: 0, lost: asm.lost - lost_told, kbps: 0 });
            say(&ctl, &Msg::Ping { ms: clock::now_us() / 1000 });
            lost_told = asm.lost;
            last_stats = Instant::now();
        }
        let Ok(n) = vsock.recv(&mut buf) else { continue };
        datagrams += 1;
        if loss > 0.0 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            if ((rng % 100_000) as f64) < loss * 1000.0 {
                dropped += 1;
                continue;
            }
        }
        let Some(f) = asm.push(&buf[..n]) else { continue };
        let arrived = clock::now_us();
        first_at.get_or_insert_with(Instant::now);
        if asm.lost > lost_seen {
            lost_seen = asm.lost;
            need_key = true;
        }
        if need_key && !f.key {
            if asked.elapsed() > Duration::from_millis(500) {
                say(&ctl, &Msg::Keyframe);
                asked = Instant::now();
            }
            continue;
        }
        need_key = false;
        keys += u32::from(f.key);
        net_us.push(arrived.saturating_sub(f.pts_us) as f64);
        if let Some(t) = pipeline.current_running_time() {
            seen.lock().unwrap().pushed.insert(t.nseconds(), f.pts_us);
        }
        if src.push_buffer(gst::Buffer::from_mut_slice(f.data)).is_err() {
            break;
        }
        pushed_n += 1;
    }
    say(&ctl, &Msg::Bye);
    std::thread::sleep(Duration::from_millis(200));
    let _ = pipeline.set_state(gst::State::Null);

    let g = seen.lock().unwrap();
    let t = timing.lock().unwrap().clone();
    let avg = |i: usize| mean(&t.iter().map(|x| [x.0, x.1, x.2][i] as f64).collect::<Vec<_>>());
    let (cap, enc, snd) = (avg(0), avg(1), avg(2));
    let gaps: Vec<f64> = g.decoded_at.windows(2).map(|p| p[1] - p[0]).collect();
    let playing = first_at.map(|f| f.elapsed().as_secs_f64()).unwrap_or(0.0);
    let expected = (playing * fps as f64).round();
    let decoded = g.decoded_at.len() as f64;
    let net = (mean(&net_us) - enc - snd).max(0.0);
    let total: Vec<f64> = g.e2e_us.iter().map(|x| x + cap).collect();
    let r = json!({
        "label": label, "encoder": encoder, "decoder": decoder.lock().unwrap().clone(), "codec": codec, "width": w, "height": h, "fps": fps, "lossPct": loss,
        "captureMs": ms(cap), "encodeMs": ms(enc), "sendMs": ms(snd), "networkMs": ms(net),
        "decodeMs": ms(mean(&g.decode_us)), "decodeP95Ms": ms(pct(&g.decode_us, 0.95)),
        "totalMs": ms(mean(&total)), "totalP50Ms": ms(pct(&total, 0.5)), "totalP95Ms": ms(pct(&total, 0.95)),
        "latencySpreadMs": ms(spread(&total)),
        "frameGapMs": ms(mean(&gaps)), "frameGapSpreadMs": ms(spread(&gaps)), "frameGapP95Ms": ms(pct(&gaps, 0.95)),
        "decoded": decoded, "expected": expected, "pushed": pushed_n, "lostFrames": asm.lost, "rebuilt": asm.rebuilt, "keyframes": keys,
        "datagrams": datagrams, "droppedOnPurpose": dropped,
    });
    println!(
        "::notice title=bench {label} ({encoder} → {}, {codec} {w}x{h} at {fps}{})::end to end {} ms (p50 {}, p95 {}) = reading the screen {} + encoding {} + sending {} + network {} + decoding {} · frames {decoded}/{expected} decoded, {} lost, {} rebuilt from parity · gaps between pictures {} ms ± {}",
        r["decoder"].as_str().unwrap_or("?"), if loss > 0.0 { format!(", {loss}% of datagrams dropped") } else { String::new() },
        r["totalMs"], r["totalP50Ms"], r["totalP95Ms"], r["captureMs"], r["encodeMs"], r["sendMs"], r["networkMs"], r["decodeMs"],
        asm.lost, asm.rebuilt, r["frameGapMs"], r["frameGapSpreadMs"]
    );
    if decoded < 10.0 {
        return Err(format!("only {decoded} pictures were decoded in {secs} s ({datagrams} datagrams)"));
    }
    Ok(r)
}
